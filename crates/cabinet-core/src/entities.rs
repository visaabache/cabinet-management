//! M1 records: contacts, matters, matter parties, tasks, time entries.
//!
//! All writes go through `create`, `update` and `delete`, which in one transaction:
//! validate against the static field definitions below, stamp the hybrid logical clock
//! and per-field versions, queue a sync operation, and append an audit event. Table and
//! column names only ever come from these definitions; values are always bound.

use rusqlite::types::Value as SqlValue;
use rusqlite::{params_from_iter, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::error::{Error, Result};
use crate::{audit, hlc, normalize::normalize, now_ms};

pub const DOCUMENT_KINDS: &[&str] = &[
    "pleading", "judgment", "evidence", "contract", "correspondence", "power_of_attorney", "identity", "invoice", "other",
];

/// Largest file accepted as a document (50 MB).
pub const MAX_FILE_BYTES: i64 = 50 * 1024 * 1024;

pub const PRACTICE_AREAS: &[&str] = &[
    "family", "real-estate", "compensation", "criminal", "labor", "commercial", "corporate",
    "civil", "administrative", "arbitration", "digital", "diaspora",
];

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    Text { max: usize },
    LongText,
    /// JSON written by the app itself (e.g. a conflict check's results), stored as text.
    Json { max: usize },
    Int { min: i64, max: i64 },
    Bool,
    Date,
    Choice { options: &'static [&'static str] },
    /// An amount of money in centimes (MAD), 0 to `max`.
    Money { max: i64 },
    /// Reference to a live (not deleted) row of another entity.
    Ref { entity: &'static str },
}

#[derive(Debug, Serialize)]
pub struct Field {
    pub name: &'static str,
    #[serde(flatten)]
    pub kind: Kind,
    pub required: bool,
    #[serde(skip)]
    pub searchable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Entity {
    pub name: &'static str,
    pub fields: &'static [Field],
    /// Read-only columns computed when listing, e.g. the client's name on a matter.
    #[serde(skip)]
    pub extra: &'static [(&'static str, &'static str)],
    /// Child rows tombstoned together with this one.
    #[serde(skip)]
    pub children: &'static [(&'static str, &'static str)],
    /// Live rows elsewhere that prevent deleting this one: (entity, column).
    #[serde(skip)]
    pub blocked_by: &'static [(&'static str, &'static str)],
}

const fn f(name: &'static str, kind: Kind) -> Field {
    Field { name, kind, required: false, searchable: false, default: None }
}
const fn req(name: &'static str, kind: Kind) -> Field {
    Field { name, kind, required: true, searchable: false, default: None }
}
const fn search(mut field: Field) -> Field {
    field.searchable = true;
    field
}
const fn dflt(mut field: Field, value: &'static str) -> Field {
    field.default = Some(value);
    field
}
const T: Kind = Kind::Text { max: 200 };
/// Up to 100 million dirhams, in centimes.
const MONEY: Kind = Kind::Money { max: 10_000_000_000 };

pub const COURT_EXPENSES: &[&str] = &[
    "filing", "notification", "expertise", "bailiff", "copies", "stamps", "travel", "translation", "other",
];
pub const OFFICE_EXPENSES: &[&str] = &[
    "rent", "utilities", "secretary", "supplies", "phone", "taxes", "bar_dues", "maintenance", "other",
];
const SHORT: Kind = Kind::Text { max: 60 };

pub const ENTITIES: &[Entity] = &[
    Entity {
        name: "contact",
        fields: &[
            dflt(req("kind", Kind::Choice { options: &["person", "organization"] }), "person"),
            search(f("name_ar", T)),
            search(f("name_latin", T)),
            f("id_type", Kind::Choice { options: &["cin", "passport", "residence", "rc", "ice", "other"] }),
            search(f("id_number", SHORT)),
            search(f("phone", SHORT)),
            search(f("email", T)),
            f("address", T),
            search(f("city", SHORT)),
            f("notes", Kind::LongText),
            dflt(f("is_client", Kind::Bool), "0"),
        ],
        extra: &[],
        children: &[],
        blocked_by: &[("matter", "client_id"), ("matter_party", "contact_id")],
    },
    Entity {
        name: "matter",
        fields: &[
            search(f("reference", SHORT)),
            search(req("title", T)),
            f("client_id", Kind::Ref { entity: "contact" }),
            f("practice_area", Kind::Choice { options: PRACTICE_AREAS }),
            search(f("court", T)),
            search(f("court_file_no", SHORT)),
            dflt(req("status", Kind::Choice { options: &["open", "pending", "closed"] }), "open"),
            f("lead_lawyer", SHORT),
            f("opened_on", Kind::Date),
            f("closed_on", Kind::Date),
            f("notes", Kind::LongText),
        ],
        extra: &[(
            "client_name",
            "(SELECT coalesce(c.name_ar, c.name_latin) FROM contact c WHERE c.id = matter.client_id)",
        )],
        children: &[
            ("matter_party", "matter_id"), ("task", "matter_id"), ("time_entry", "matter_id"),
            ("hearing", "matter_id"), ("deadline", "matter_id"), ("document", "matter_id"), ("draft", "matter_id"),
            ("fee", "matter_id"), ("fee_payment", "matter_id"), ("court_expense", "matter_id"),
        ],
        blocked_by: &[],
    },
    Entity {
        name: "matter_party",
        fields: &[
            req("matter_id", Kind::Ref { entity: "matter" }),
            req("contact_id", Kind::Ref { entity: "contact" }),
            req("role", Kind::Choice {
                options: &["client", "adverse", "adverse_counsel", "third_party", "witness", "expert", "other"],
            }),
            f("notes", T),
        ],
        extra: &[(
            "contact_name",
            "(SELECT coalesce(c.name_ar, c.name_latin) FROM contact c WHERE c.id = matter_party.contact_id)",
        )],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "task",
        fields: &[
            f("matter_id", Kind::Ref { entity: "matter" }),
            search(req("title", T)),
            f("due_on", Kind::Date),
            dflt(req("status", Kind::Choice { options: &["todo", "done"] }), "todo"),
            search(f("assignee", SHORT)),
            f("notes", Kind::LongText),
        ],
        extra: &[("matter_title", "(SELECT m.title FROM matter m WHERE m.id = task.matter_id)")],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "time_entry",
        fields: &[
            req("matter_id", Kind::Ref { entity: "matter" }),
            req("work_date", Kind::Date),
            req("minutes", Kind::Int { min: 1, max: 24 * 60 }),
            search(f("description", T)),
        ],
        extra: &[],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "hearing",
        fields: &[
            req("matter_id", Kind::Ref { entity: "matter" }),
            dflt(req("kind", Kind::Choice { options: &["hearing", "expertise", "meeting", "other"] }), "hearing"),
            req("held_on", Kind::Date),
            f("at_time", Kind::Text { max: 5 }),
            search(f("court", T)),
            search(f("room", SHORT)),
            dflt(req("status", Kind::Choice { options: &["scheduled", "held", "postponed", "cancelled"] }), "scheduled"),
            search(f("outcome", Kind::LongText)),
            f("notes", Kind::LongText),
        ],
        extra: &[("matter_title", "(SELECT m.title FROM matter m WHERE m.id = hearing.matter_id)")],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "deadline_rule",
        fields: &[
            search(req("name", T)),
            search(f("legal_basis", T)),
            req("amount", Kind::Int { min: 1, max: 3650 }),
            dflt(req("unit", Kind::Choice { options: &["days", "months"] }), "days"),
            dflt(f("working_days", Kind::Bool), "0"),
            search(req("approved_by", SHORT)),
            f("notes", Kind::LongText),
        ],
        extra: &[],
        children: &[],
        blocked_by: &[("deadline", "rule_id")],
    },
    Entity {
        name: "deadline",
        fields: &[
            req("matter_id", Kind::Ref { entity: "matter" }),
            search(req("title", T)),
            req("due_on", Kind::Date),
            f("rule_id", Kind::Ref { entity: "deadline_rule" }),
            f("starts_on", Kind::Date),
            dflt(req("status", Kind::Choice { options: &["open", "done"] }), "open"),
            search(f("assignee", SHORT)),
            f("notes", Kind::LongText),
        ],
        extra: &[("matter_title", "(SELECT m.title FROM matter m WHERE m.id = deadline.matter_id)")],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "holiday",
        fields: &[req("day", Kind::Date), search(req("name", T))],
        extra: &[],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "document",
        fields: &[
            req("matter_id", Kind::Ref { entity: "matter" }),
            search(req("title", T)),
            dflt(req("kind", Kind::Choice { options: DOCUMENT_KINDS }), "other"),
            f("doc_date", Kind::Date),
            search(f("notes", Kind::LongText)),
            dflt(req("current_version", Kind::Int { min: 1, max: 100_000 }), "1"),
            search(req("file_name", T)),
            f("mime", Kind::Text { max: 120 }),
            dflt(req("size", Kind::Int { min: 0, max: MAX_FILE_BYTES }), "0"),
            req("sha256", Kind::Text { max: 64 }),
        ],
        extra: &[("matter_title", "(SELECT m.title FROM matter m WHERE m.id = document.matter_id)")],
        children: &[("document_version", "document_id")],
        blocked_by: &[],
    },
    Entity {
        name: "document_version",
        fields: &[
            req("document_id", Kind::Ref { entity: "document" }),
            req("version_no", Kind::Int { min: 1, max: 100_000 }),
            req("file_name", T),
            f("mime", Kind::Text { max: 120 }),
            req("size", Kind::Int { min: 0, max: MAX_FILE_BYTES }),
            req("sha256", Kind::Text { max: 64 }),
            f("note", T),
        ],
        extra: &[],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "fee",
        fields: &[
            req("matter_id", Kind::Ref { entity: "matter" }),
            search(req("label", T)),
            req("money", MONEY),
            f("agreed_on", Kind::Date),
            search(f("notes", Kind::LongText)),
        ],
        extra: &[("matter_title", "(SELECT m.title FROM matter m WHERE m.id = fee.matter_id)")],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "fee_payment",
        fields: &[
            req("matter_id", Kind::Ref { entity: "matter" }),
            req("money", MONEY),
            req("paid_on", Kind::Date),
            dflt(req("method", Kind::Choice { options: &["cash", "cheque", "transfer", "card", "other"] }), "cash"),
            search(f("payer", T)),
            search(f("notes", T)),
        ],
        extra: &[("matter_title", "(SELECT m.title FROM matter m WHERE m.id = fee_payment.matter_id)")],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "court_expense",
        fields: &[
            req("matter_id", Kind::Ref { entity: "matter" }),
            dflt(req("kind", Kind::Choice { options: COURT_EXPENSES }), "filing"),
            req("money", MONEY),
            req("spent_on", Kind::Date),
            dflt(f("billable", Kind::Bool), "1"),
            search(f("notes", T)),
        ],
        extra: &[("matter_title", "(SELECT m.title FROM matter m WHERE m.id = court_expense.matter_id)")],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "office_expense",
        fields: &[
            dflt(req("kind", Kind::Choice { options: OFFICE_EXPENSES }), "rent"),
            search(f("label", T)),
            req("money", MONEY),
            req("spent_on", Kind::Date),
            search(f("notes", T)),
        ],
        extra: &[],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "draft",
        fields: &[
            f("matter_id", Kind::Ref { entity: "matter" }),
            search(req("title", T)),
            f("template", SHORT),
            dflt(req("lang", Kind::Choice { options: &["ar", "fr"] }), "ar"),
            req("body", Kind::Json { max: 2_000_000 }),
            dflt(req("status", Kind::Choice { options: &["draft", "final"] }), "draft"),
            f("document_id", Kind::Ref { entity: "document" }),
        ],
        extra: &[("matter_title", "(SELECT m.title FROM matter m WHERE m.id = draft.matter_id)")],
        children: &[],
        blocked_by: &[],
    },
    Entity {
        name: "conflict_check",
        fields: &[
            search(req("subject", T)),
            req("parties", Kind::Json { max: 20_000 }),
            req("results", Kind::Json { max: 2_000_000 }),
            dflt(req("hit_count", Kind::Int { min: 0, max: 1_000_000 }), "0"),
            dflt(req("conflict_count", Kind::Int { min: 0, max: 1_000_000 }), "0"),
            dflt(req("decision", Kind::Choice { options: &["pending", "clear", "proceed", "declined"] }), "pending"),
            f("decision_note", Kind::LongText),
            f("matter_id", Kind::Ref { entity: "matter" }),
        ],
        extra: &[("matter_title", "(SELECT m.title FROM matter m WHERE m.id = conflict_check.matter_id)")],
        children: &[],
        blocked_by: &[],
    },
];

pub fn entity(name: &str) -> Result<&'static Entity> {
    ENTITIES.iter().find(|e| e.name == name).ok_or(Error::Validation { field: "entity".into(), code: "unknown_entity" })
}

/// Who and where a change comes from.
pub struct Ctx<'a> {
    pub device_id: &'a str,
    pub actor: &'a str,
}

fn invalid(field: &str, code: &'static str) -> Error {
    Error::Validation { field: field.to_string(), code }
}

fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let (Ok(y), Ok(m), Ok(d)) = (s[0..4].parse::<i32>(), s[5..7].parse::<u32>(), s[8..10].parse::<u32>()) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1900..=2200).contains(&y) && (1..=days).contains(&d)
}

/// HH:MM, 24-hour clock.
fn valid_time(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5 && b[2] == b':'
        && s[0..2].parse::<u32>().is_ok_and(|h| h < 24) && s[3..5].parse::<u32>().is_ok_and(|m| m < 60)
        && b[0].is_ascii_digit() && b[1].is_ascii_digit() && b[3].is_ascii_digit() && b[4].is_ascii_digit()
}

/// Converts one JSON input value to a checked SQL value. Empty strings mean "no value".
fn to_sql(conn: &Connection, field: &Field, v: &Value) -> Result<SqlValue> {
    if v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty()) {
        return if field.required { Err(invalid(field.name, "required")) } else { Ok(SqlValue::Null) };
    }
    Ok(match field.kind {
        Kind::Text { max } => {
            let s = v.as_str().ok_or_else(|| invalid(field.name, "invalid"))?.trim();
            if s.chars().count() > max {
                return Err(invalid(field.name, "too_long"));
            }
            if field.name == "email" && !s.contains('@') {
                return Err(invalid(field.name, "invalid"));
            }
            SqlValue::Text(s.to_string())
        }
        Kind::LongText => {
            let s = v.as_str().ok_or_else(|| invalid(field.name, "invalid"))?;
            if s.chars().count() > 20_000 {
                return Err(invalid(field.name, "too_long"));
            }
            SqlValue::Text(s.trim().to_string())
        }
        Kind::Json { max } => {
            let text = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            serde_json::from_str::<Value>(&text).map_err(|_| invalid(field.name, "invalid"))?;
            if text.len() > max {
                return Err(invalid(field.name, "too_long"));
            }
            SqlValue::Text(text)
        }
        Kind::Money { max } => {
            let n = v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
                .ok_or_else(|| invalid(field.name, "invalid"))?;
            if n < 0 || n > max {
                return Err(invalid(field.name, "out_of_range"));
            }
            SqlValue::Integer(n)
        }
        Kind::Int { min, max } => {
            let n = v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
                .ok_or_else(|| invalid(field.name, "invalid"))?;
            if n < min || n > max {
                return Err(invalid(field.name, "out_of_range"));
            }
            SqlValue::Integer(n)
        }
        Kind::Bool => SqlValue::Integer(match v {
            Value::Bool(b) => *b as i64,
            Value::Number(n) if n.as_i64() == Some(0) || n.as_i64() == Some(1) => n.as_i64().unwrap(),
            _ => return Err(invalid(field.name, "invalid")),
        }),
        Kind::Date => {
            let s = v.as_str().ok_or_else(|| invalid(field.name, "invalid"))?.trim();
            if !valid_date(s) {
                return Err(invalid(field.name, "invalid_date"));
            }
            SqlValue::Text(s.to_string())
        }
        Kind::Choice { options } => {
            let s = v.as_str().ok_or_else(|| invalid(field.name, "invalid"))?;
            if !options.contains(&s) {
                return Err(invalid(field.name, "invalid_choice"));
            }
            SqlValue::Text(s.to_string())
        }
        Kind::Ref { entity: target } => {
            let id = v.as_str().ok_or_else(|| invalid(field.name, "invalid"))?;
            let exists: bool = conn.query_row(
                &format!("SELECT EXISTS (SELECT 1 FROM {target} WHERE id = ?1 AND deleted_at IS NULL)"),
                [id],
                |r| r.get(0),
            )?;
            if !exists {
                return Err(invalid(field.name, "not_found"));
            }
            SqlValue::Text(id.to_string())
        }
    })
}

fn sql_to_json(v: SqlValue, kind: Option<Kind>) -> Value {
    match (v, kind) {
        (SqlValue::Null, _) => Value::Null,
        (SqlValue::Integer(i), Some(Kind::Bool)) => Value::Bool(i != 0),
        (SqlValue::Integer(i), _) => json!(i),
        (SqlValue::Real(r), _) => json!(r),
        (SqlValue::Text(s), _) => Value::String(s),
        (SqlValue::Blob(_), _) => Value::Null,
    }
}

/// Entity-specific rules that span several fields.
fn check_rules(tx: &Transaction, e: &Entity, id: &str, row: &Map<String, Value>) -> Result<()> {
    let text = |k: &str| row.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
    match e.name {
        "contact" if text("name_ar").is_none() && text("name_latin").is_none() => Err(invalid("name_ar", "required")),
        "matter" => match (text("opened_on"), text("closed_on")) {
            (Some(o), Some(c)) if c < o => Err(invalid("closed_on", "before_opened")),
            _ => Ok(()),
        },
        "draft" => crate::drafts::parse(text("body").unwrap_or("")).map(|_| ()),
        "hearing" => match text("at_time") {
            Some(t) if !valid_time(t) => Err(invalid("at_time", "invalid")),
            _ => Ok(()),
        },
        "deadline" => match (text("starts_on"), text("due_on")) {
            (Some(s), Some(d)) if d < s => Err(invalid("due_on", "before_start")),
            _ => Ok(()),
        },
        "holiday" => {
            let dup: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM holiday WHERE day = ?1 AND id != ?2 AND deleted_at IS NULL)",
                (text("day"), id),
                |r| r.get(0),
            )?;
            if dup { Err(invalid("day", "duplicate")) } else { Ok(()) }
        }
        "matter_party" => {
            let dup: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM matter_party WHERE matter_id = ?1 AND contact_id = ?2
                 AND role = ?3 AND id != ?4 AND deleted_at IS NULL)",
                (text("matter_id"), text("contact_id"), text("role"), id),
                |r| r.get(0),
            )?;
            if dup { Err(invalid("contact_id", "duplicate")) } else { Ok(()) }
        }
        _ => Ok(()),
    }
}

fn search_text(e: &Entity, row: &Map<String, Value>) -> String {
    let mut parts: Vec<String> = e.fields.iter().filter(|f| f.searchable)
        .filter_map(|f| row.get(f.name).and_then(Value::as_str).map(normalize))
        .collect();
    if e.name == "draft" {
        if let Some(body) = row.get("body").and_then(Value::as_str).and_then(|b| crate::drafts::parse(b).ok()) {
            parts.push(normalize(&crate::drafts::plain_text(&body)));
        }
    }
    parts.join(" ")
}

fn load_row(conn: &Connection, e: &Entity, id: &str) -> Result<Option<Map<String, Value>>> {
    let mut cols: Vec<String> = e.fields.iter().map(|f| f.name.to_string()).collect();
    cols.extend(["id", "created_at", "created_by", "updated_hlc", "rev", "field_versions", "deleted_at", "sync_state"].map(String::from));
    let extra: Vec<String> = e.extra.iter().map(|(alias, sql)| format!("{sql} AS {alias}")).collect();
    let select = cols.iter().cloned().chain(extra).collect::<Vec<_>>().join(", ");
    let sql = format!("SELECT {select} FROM {} WHERE id = ?1", e.name);
    let names: Vec<&str> = cols.iter().map(String::as_str).chain(e.extra.iter().map(|(a, _)| *a)).collect();
    conn.query_row(&sql, [id], |r| row_to_map(r, e, &names)).optional().map_err(Into::into)
}

fn row_to_map(r: &rusqlite::Row, e: &Entity, names: &[&str]) -> rusqlite::Result<Map<String, Value>> {
    let mut m = Map::new();
    for (i, name) in names.iter().enumerate() {
        let kind = e.fields.iter().find(|f| f.name == *name).map(|f| f.kind);
        let v: SqlValue = r.get(i)?;
        let mut json = sql_to_json(v, kind);
        if *name == "field_versions" {
            json = json.as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
        }
        m.insert(name.to_string(), json);
    }
    Ok(m)
}

/// Queues a change for sync. `base` holds, for each changed field, the version this
/// device had before the change (none for new records): the server uses it to tell a
/// later edit from a concurrent one (ADR-0003).
#[allow(clippy::too_many_arguments)]
fn write_op(tx: &Transaction, ctx: &Ctx, e: &Entity, id: &str, op: &str, base_rev: Option<i64>, changes: &Map<String, Value>, base: &Map<String, Value>, hlc: &str) -> Result<()> {
    let op_id = uuid::Uuid::now_v7().to_string();
    let meta = json!({ "created_at": now_ms(), "created_by": ctx.actor, "device_id": ctx.device_id });
    let body = json!({ "op": op, "fields": changes, "base": base, "meta": meta });
    tx.execute(
        "INSERT INTO sync_outbox (op_id, entity, entity_id, base_rev, changes_json, created_hlc)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (&op_id, e.name, id, base_rev, body.to_string(), hlc),
    )?;
    // The audit log records who changed what and when; the values themselves stay in
    // the encrypted tables and outbox, and only their hash enters the audit chain.
    let payload = json!({ "op_id": op_id, "fields": changes.keys().collect::<Vec<_>>(), "values": changes });
    audit::append(tx, ctx.device_id, now_ms(), audit::NewEvent {
        actor: ctx.actor,
        action: &format!("{}.{op}", e.name),
        entity: Some(e.name),
        entity_id: Some(id),
        payload: Some(&payload),
    })?;
    Ok(())
}

/// Creates a record. Missing optional fields take their default or stay empty.
pub fn create(conn: &mut Connection, ctx: &Ctx, entity_name: &str, input: &Map<String, Value>) -> Result<Map<String, Value>> {
    let e = entity(entity_name)?;
    reject_unknown(e, input)?;
    let tx = conn.transaction()?;
    let id = uuid::Uuid::now_v7().to_string();
    let hlc = hlc::tick(&tx, ctx.device_id, now_ms())?;

    let mut values: Vec<SqlValue> = Vec::new();
    let mut row = Map::new();
    let mut versions = Map::new();
    for field in e.fields {
        let raw = input.get(field.name).cloned()
            .or_else(|| field.default.map(|d| if matches!(field.kind, Kind::Bool) { json!(d == "1") } else { json!(d) }))
            .unwrap_or(Value::Null);
        let v = to_sql(&tx, field, &raw)?;
        let json_v = sql_to_json(v.clone(), Some(field.kind));
        if !json_v.is_null() {
            versions.insert(field.name.to_string(), json!(hlc));
        }
        row.insert(field.name.to_string(), json_v);
        values.push(v);
    }
    check_rules(&tx, e, &id, &row)?;

    let cols: Vec<&str> = e.fields.iter().map(|f| f.name).collect();
    let mut all_cols = cols.clone();
    all_cols.extend(["id", "search_text", "created_at", "created_by", "device_id", "updated_hlc", "field_versions"]);
    values.extend([
        SqlValue::Text(id.clone()),
        SqlValue::Text(search_text(e, &row)),
        SqlValue::Integer(now_ms()),
        SqlValue::Text(ctx.actor.to_string()),
        SqlValue::Text(ctx.device_id.to_string()),
        SqlValue::Text(hlc.clone()),
        SqlValue::Text(Value::Object(versions).to_string()),
    ]);
    let placeholders = (1..=all_cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
    tx.execute(&format!("INSERT INTO {} ({}) VALUES ({placeholders})", e.name, all_cols.join(", ")), params_from_iter(values))?;

    let changes: Map<String, Value> = row.into_iter().filter(|(_, v)| !v.is_null()).collect();
    write_op(&tx, ctx, e, &id, "create", None, &changes, &Map::new(), &hlc)?;
    let saved = load_row(&tx, e, &id)?.ok_or(Error::NotFound)?;
    tx.commit()?;
    Ok(saved)
}

/// Updates the given fields only. Fields whose value does not change are ignored; if
/// nothing changes, nothing is written, queued or audited.
pub fn update(conn: &mut Connection, ctx: &Ctx, entity_name: &str, id: &str, changes_in: &Map<String, Value>) -> Result<Map<String, Value>> {
    let e = entity(entity_name)?;
    reject_unknown(e, changes_in)?;
    let tx = conn.transaction()?;
    let current = load_row(&tx, e, id)?.filter(|r| r["deleted_at"].is_null()).ok_or(Error::NotFound)?;

    let mut changes = Map::new();
    let mut row = current.clone();
    let mut sets: Vec<(&str, SqlValue)> = Vec::new();
    for field in e.fields {
        let Some(raw) = changes_in.get(field.name) else { continue };
        let v = to_sql(&tx, field, raw)?;
        let json_v = sql_to_json(v.clone(), Some(field.kind));
        if current.get(field.name) == Some(&json_v) {
            continue;
        }
        row.insert(field.name.to_string(), json_v.clone());
        changes.insert(field.name.to_string(), json_v);
        sets.push((field.name, v));
    }
    if changes.is_empty() {
        tx.commit()?;
        return Ok(current);
    }
    check_rules(&tx, e, id, &row)?;

    let hlc = hlc::tick(&tx, ctx.device_id, now_ms())?;
    let mut versions = current["field_versions"].as_object().cloned().unwrap_or_default();
    let base: Map<String, Value> = changes.keys().map(|k| (k.clone(), versions.get(k).cloned().unwrap_or(Value::Null))).collect();
    for k in changes.keys() {
        versions.insert(k.clone(), json!(hlc));
    }
    let mut assignments: Vec<String> = sets.iter().enumerate().map(|(i, (c, _))| format!("{c} = ?{}", i + 1)).collect();
    let mut values: Vec<SqlValue> = sets.into_iter().map(|(_, v)| v).collect();
    for (col, v) in [
        ("search_text", SqlValue::Text(search_text(e, &row))),
        ("updated_hlc", SqlValue::Text(hlc.clone())),
        ("field_versions", SqlValue::Text(Value::Object(versions).to_string())),
        ("sync_state", SqlValue::Text("pending".into())),
    ] {
        values.push(v);
        assignments.push(format!("{col} = ?{}", values.len()));
    }
    values.push(SqlValue::Text(id.to_string()));
    tx.execute(&format!("UPDATE {} SET {} WHERE id = ?{}", e.name, assignments.join(", "), values.len()), params_from_iter(values))?;

    write_op(&tx, ctx, e, id, "update", current["rev"].as_i64(), &changes, &base, &hlc)?;
    let saved = load_row(&tx, e, id)?.ok_or(Error::NotFound)?;
    tx.commit()?;
    Ok(saved)
}

/// Tombstones a record, and its children (e.g. a matter's parties, tasks and time).
pub fn delete(conn: &mut Connection, ctx: &Ctx, entity_name: &str, id: &str) -> Result<()> {
    let e = entity(entity_name)?;
    let tx = conn.transaction()?;
    tombstone(&tx, ctx, e, id)?;
    tx.commit()?;
    Ok(())
}

fn tombstone(tx: &Transaction, ctx: &Ctx, e: &Entity, id: &str) -> Result<()> {
    let current = load_row(tx, e, id)?.filter(|r| r["deleted_at"].is_null()).ok_or(Error::NotFound)?;
    for (other, col) in e.blocked_by {
        let used: bool = tx.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM {other} WHERE {col} = ?1 AND deleted_at IS NULL)"),
            [id],
            |r| r.get(0),
        )?;
        if used {
            return Err(Error::InUse { by: other });
        }
    }
    for (child, col) in e.children {
        let ids: Vec<String> = tx
            .prepare(&format!("SELECT id FROM {child} WHERE {col} = ?1 AND deleted_at IS NULL"))?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for child_id in ids {
            tombstone(tx, ctx, entity(child)?, &child_id)?;
        }
    }
    let hlc = hlc::tick(tx, ctx.device_id, now_ms())?;
    let mut versions = current["field_versions"].as_object().cloned().unwrap_or_default();
    let mut base = Map::new();
    base.insert("deleted_at".into(), versions.get("deleted_at").cloned().unwrap_or(Value::Null));
    versions.insert("deleted_at".into(), json!(hlc));
    let at = now_ms();
    tx.execute(
        &format!("UPDATE {} SET deleted_at = ?1, updated_hlc = ?2, field_versions = ?3, sync_state = 'pending' WHERE id = ?4", e.name),
        (at, &hlc, Value::Object(versions).to_string(), id),
    )?;
    let mut changes = Map::new();
    changes.insert("deleted_at".into(), json!(at));
    write_op(tx, ctx, e, id, "delete", current["rev"].as_i64(), &changes, &base, &hlc)
}

fn reject_unknown(e: &Entity, input: &Map<String, Value>) -> Result<()> {
    match input.keys().find(|k| !e.fields.iter().any(|f| f.name == k.as_str())) {
        Some(k) => Err(invalid(k, "unknown_field")),
        None => Ok(()),
    }
}

pub fn get(conn: &Connection, entity_name: &str, id: &str) -> Result<Option<Map<String, Value>>> {
    let e = entity(entity_name)?;
    Ok(load_row(conn, e, id)?.filter(|r| r["deleted_at"].is_null()))
}

#[derive(Debug, Default, serde::Deserialize)]
pub struct ListQuery {
    /// Free text, matched against the entity's searchable fields after normalisation.
    pub search: Option<String>,
    /// Exact match on one field, e.g. ("matter_id", "...").
    pub filter: Option<(String, Value)>,
    pub limit: Option<u32>,
}

pub fn list(conn: &Connection, entity_name: &str, q: &ListQuery) -> Result<Vec<Map<String, Value>>> {
    let e = entity(entity_name)?;
    let mut cols: Vec<String> = e.fields.iter().map(|f| f.name.to_string()).collect();
    cols.extend(["id", "created_at", "created_by", "updated_hlc", "rev", "field_versions", "deleted_at", "sync_state"].map(String::from));
    let extra: Vec<String> = e.extra.iter().map(|(alias, sql)| format!("{sql} AS {alias}")).collect();
    let names: Vec<&str> = cols.iter().map(String::as_str).chain(e.extra.iter().map(|(a, _)| *a)).collect();

    let mut sql = format!("SELECT {} FROM {} WHERE deleted_at IS NULL", cols.iter().cloned().chain(extra).collect::<Vec<_>>().join(", "), e.name);
    let mut params: Vec<SqlValue> = Vec::new();
    if let Some(term) = q.search.as_deref().map(normalize).filter(|t| !t.is_empty()) {
        // Every word must appear somewhere in the searchable text.
        for word in term.split(' ') {
            let escaped = word.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            params.push(SqlValue::Text(format!("%{escaped}%")));
            sql.push_str(&format!(" AND search_text LIKE ?{} ESCAPE '\\'", params.len()));
        }
    }
    if let Some((field, value)) = &q.filter {
        let def = e.fields.iter().find(|f| f.name == field).ok_or_else(|| invalid(field, "unknown_field"))?;
        params.push(match (value, def.kind) {
            (Value::Bool(b), _) => SqlValue::Integer(*b as i64),
            (Value::Number(n), _) => SqlValue::Integer(n.as_i64().unwrap_or(0)),
            (Value::String(s), _) => SqlValue::Text(s.clone()),
            _ => return Err(invalid(field, "invalid")),
        });
        sql.push_str(&format!(" AND {} = ?{}", def.name, params.len()));
    }
    sql.push_str(&format!(" ORDER BY updated_hlc DESC LIMIT {}", q.limit.unwrap_or(500).min(2000)));

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(params), |r| row_to_map(r, e, &names))?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

/// Converts a synced JSON value back to SQL for a column.
fn json_to_sql(kind: Option<Kind>, v: &Value) -> SqlValue {
    match (v, kind) {
        (Value::Null, _) => SqlValue::Null,
        (Value::Bool(b), _) => SqlValue::Integer(i64::from(*b)),
        (Value::Number(n), _) => n.as_i64().map(SqlValue::Integer).unwrap_or_else(|| SqlValue::Real(n.as_f64().unwrap_or(0.0))),
        (Value::String(s), _) => SqlValue::Text(s.clone()),
        (other, _) => SqlValue::Text(other.to_string()),
    }
}

/// Who created a record, carried with synced changes so another computer can insert it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct RowMeta {
    pub created_at: i64,
    pub created_by: String,
    pub device_id: String,
}

/// Applies a change received from the sync server (M9): sets the given fields and
/// their versions, inserting the record when it is new here. Nothing is queued or
/// audited: the computer where the change was made already did both. Field names are
/// checked against the entity definition before they reach SQL.
pub(crate) fn apply_remote(tx: &Transaction, entity_name: &str, id: &str, meta: &RowMeta, fields: &Map<String, Value>, versions_in: &Map<String, Value>, rev: i64) -> Result<()> {
    let e = entity(entity_name)?;
    for k in fields.keys() {
        if k != "deleted_at" && !e.fields.iter().any(|f| f.name == k) {
            return Err(invalid(k, "unknown_field"));
        }
    }
    let kind_of = |k: &str| e.fields.iter().find(|f| f.name == k).map(|f| f.kind);
    let exists: bool = tx.query_row(&format!("SELECT EXISTS (SELECT 1 FROM {} WHERE id = ?1)", e.name), [id], |r| r.get(0))?;
    if !exists {
        let mut cols = vec!["id", "created_at", "created_by", "device_id", "updated_hlc"];
        let mut vals = vec![SqlValue::Text(id.into()), SqlValue::Integer(meta.created_at), SqlValue::Text(meta.created_by.clone()),
                            SqlValue::Text(meta.device_id.clone()), SqlValue::Text(String::new())];
        for (k, v) in fields {
            cols.push(k.as_str());
            vals.push(json_to_sql(kind_of(k), v));
        }
        let ph = (1..=cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
        tx.execute(&format!("INSERT INTO {} ({}) VALUES ({ph})", e.name, cols.join(", ")), params_from_iter(vals))?;
    } else if !fields.is_empty() {
        let sets: Vec<String> = fields.keys().enumerate().map(|(i, k)| format!("{k} = ?{}", i + 1)).collect();
        let mut vals: Vec<SqlValue> = fields.iter().map(|(k, v)| json_to_sql(kind_of(k), v)).collect();
        vals.push(SqlValue::Text(id.into()));
        tx.execute(&format!("UPDATE {} SET {} WHERE id = ?{}", e.name, sets.join(", "), vals.len()), params_from_iter(vals))?;
    }
    let row = load_row(tx, e, id)?.ok_or(Error::NotFound)?;
    let mut versions = row["field_versions"].as_object().cloned().unwrap_or_default();
    for (k, v) in versions_in {
        versions.insert(k.clone(), v.clone());
    }
    let updated = versions.values().filter_map(Value::as_str).max().unwrap_or("").to_string();
    tx.execute(
        &format!("UPDATE {} SET search_text = ?1, field_versions = ?2, updated_hlc = ?3, rev = ?4, sync_state = 'synced' WHERE id = ?5", e.name),
        (search_text(e, &row), Value::Object(versions).to_string(), updated, rev, id),
    )?;
    Ok(())
}
