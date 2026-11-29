//! Append-only, hash-chained audit log (ADR-0003).

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::Result;

pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Clone, Debug, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct AuditEvent {
    pub device_id: String,
    pub device_seq: i64,
    pub at: i64,
    pub actor: String,
    pub action: String,
    pub entity: Option<String>,
    pub entity_id: Option<String>,
    pub payload_hash: Option<String>,
    pub prev_hash: String,
    pub hash: String,
}

pub struct NewEvent<'a> {
    pub actor: &'a str,
    pub action: &'a str,
    pub entity: Option<&'a str>,
    pub entity_id: Option<&'a str>,
    pub payload: Option<&'a serde_json::Value>,
}

/// Appends an event to this device's chain. Call inside the same transaction as the
/// change it records, so the change and its audit row commit together.
pub fn append(conn: &Connection, device_id: &str, at: i64, ev: NewEvent) -> Result<AuditEvent> {
    let last: Option<(i64, String)> = conn
        .query_row(
            "SELECT device_seq, hash FROM audit_event WHERE device_id = ?1
             ORDER BY device_seq DESC LIMIT 1",
            [device_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (device_seq, prev_hash) = match last {
        Some((seq, hash)) => (seq + 1, hash),
        None => (1, GENESIS_HASH.to_string()),
    };
    let payload_hash = ev.payload.map(|p| hex::encode(Sha256::digest(canonical_json(p))));
    let mut event = AuditEvent {
        device_id: device_id.to_string(),
        device_seq,
        at,
        actor: ev.actor.to_string(),
        action: ev.action.to_string(),
        entity: ev.entity.map(str::to_string),
        entity_id: ev.entity_id.map(str::to_string),
        payload_hash,
        prev_hash,
        hash: String::new(),
    };
    event.hash = compute_hash(&event);
    conn.execute(
        "INSERT INTO audit_event (device_id, device_seq, at, actor, action, entity, entity_id,
                                  payload_hash, prev_hash, hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            event.device_id, event.device_seq, event.at, event.actor, event.action,
            event.entity, event.entity_id, event.payload_hash, event.prev_hash, event.hash
        ],
    )?;
    Ok(event)
}

/// The hash covers every field except `hash` itself (and `server_seq`, which the server
/// assigns later). Encoded as a JSON array so field boundaries are unambiguous.
pub fn compute_hash(e: &AuditEvent) -> String {
    let fields = serde_json::json!([
        "audit-v1", e.device_id, e.device_seq, e.at, e.actor, e.action,
        e.entity, e.entity_id, e.payload_hash, e.prev_hash
    ]);
    hex::encode(Sha256::digest(fields.to_string().as_bytes()))
}

/// JSON with object keys sorted, so the same payload always hashes the same.
pub fn canonical_json(v: &serde_json::Value) -> Vec<u8> {
    fn sort(v: &serde_json::Value) -> serde_json::Value {
        match v {
            serde_json::Value::Object(m) => {
                let mut keys: Vec<_> = m.keys().collect();
                keys.sort();
                let mut out = serde_json::Map::new();
                for k in keys {
                    out.insert(k.clone(), sort(&m[k]));
                }
                serde_json::Value::Object(out)
            }
            serde_json::Value::Array(a) => serde_json::Value::Array(a.iter().map(sort).collect()),
            other => other.clone(),
        }
    }
    sort(v).to_string().into_bytes()
}

/// One line of the activity log as shown to people: who, when, on which computer,
/// what, and on which record.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct LogEntry {
    pub at: i64,
    pub action: String,
    pub actor_id: String,
    pub actor_name: Option<String>,
    pub device_id: String,
    pub device_name: Option<String>,
    pub device_seq: i64,
    pub entity: Option<String>,
    pub entity_id: Option<String>,
    /// Current name or title of the record, if it still exists.
    pub record_label: Option<String>,
}

#[derive(Debug, Default, serde::Deserialize)]
pub struct LogQuery {
    /// Only events about this record.
    pub entity_id: Option<String>,
    pub limit: Option<u32>,
    /// Events strictly older than this time (for paging back).
    pub before: Option<i64>,
}

/// Newest first. Values of the change are not part of the log (only their hash), so the
/// record is shown by its current name.
pub fn list(conn: &Connection, q: &LogQuery) -> Result<Vec<LogEntry>> {
    let mut stmt = conn.prepare(
        "SELECT a.at, a.action, a.actor, u.name, a.device_id, d.name, a.device_seq, a.entity, a.entity_id,
                CASE a.entity
                  WHEN 'device' THEN (SELECT dv.name FROM device dv WHERE dv.id = a.entity_id)
                  WHEN 'contact' THEN (SELECT coalesce(c.name_ar, c.name_latin) FROM contact c WHERE c.id = a.entity_id)
                  WHEN 'matter' THEN (SELECT m.title FROM matter m WHERE m.id = a.entity_id)
                  WHEN 'task' THEN (SELECT t.title FROM task t WHERE t.id = a.entity_id)
                  WHEN 'matter_party' THEN (SELECT coalesce(c.name_ar, c.name_latin) FROM matter_party p
                                            JOIN contact c ON c.id = p.contact_id WHERE p.id = a.entity_id)
                  WHEN 'time_entry' THEN (SELECT m.title FROM time_entry e JOIN matter m ON m.id = e.matter_id
                                          WHERE e.id = a.entity_id)
                  WHEN 'conflict_check' THEN (SELECT k.subject FROM conflict_check k WHERE k.id = a.entity_id)
                END
         FROM audit_event a
         LEFT JOIN user_profile u ON u.id = a.actor
         LEFT JOIN device d ON d.id = a.device_id
         WHERE (?1 IS NULL OR a.entity_id = ?1 OR a.entity_id IN
                  (SELECT id FROM matter_party WHERE matter_id = ?1
                   UNION SELECT id FROM task WHERE matter_id = ?1
                   UNION SELECT id FROM time_entry WHERE matter_id = ?1))
           AND (?2 IS NULL OR a.at < ?2)
         ORDER BY a.at DESC, a.device_seq DESC
         LIMIT ?3",
    )?;
    let rows = stmt.query_map(
        rusqlite::params![q.entity_id, q.before, q.limit.unwrap_or(200).min(1000)],
        |r| {
            Ok(LogEntry {
                at: r.get(0)?,
                action: r.get(1)?,
                actor_id: r.get(2)?,
                actor_name: r.get(3)?,
                device_id: r.get(4)?,
                device_name: r.get(5)?,
                device_seq: r.get(6)?,
                entity: r.get(7)?,
                entity_id: r.get(8)?,
                record_label: r.get(9)?,
            })
        },
    )?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct VerifyReport {
    pub events: i64,
    pub devices: i64,
    pub ok: bool,
    /// First broken link, as (device_id, device_seq, reason).
    pub problem: Option<(String, i64, String)>,
}

/// Walks every device chain and checks sequence continuity, links and hashes.
pub fn verify(conn: &Connection) -> Result<VerifyReport> {
    let mut stmt = conn.prepare(
        "SELECT device_id, device_seq, at, actor, action, entity, entity_id, payload_hash,
                prev_hash, hash
         FROM audit_event ORDER BY device_id, device_seq",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(AuditEvent {
            device_id: r.get(0)?,
            device_seq: r.get(1)?,
            at: r.get(2)?,
            actor: r.get(3)?,
            action: r.get(4)?,
            entity: r.get(5)?,
            entity_id: r.get(6)?,
            payload_hash: r.get(7)?,
            prev_hash: r.get(8)?,
            hash: r.get(9)?,
        })
    })?;

    let mut report = VerifyReport { events: 0, devices: 0, ok: true, problem: None };
    let mut current_device: Option<String> = None;
    let mut expected_seq = 1;
    let mut expected_prev = GENESIS_HASH.to_string();
    for row in rows {
        let e = row?;
        report.events += 1;
        if current_device.as_deref() != Some(e.device_id.as_str()) {
            current_device = Some(e.device_id.clone());
            report.devices += 1;
            expected_seq = 1;
            expected_prev = GENESIS_HASH.to_string();
        }
        let problem = if e.device_seq != expected_seq {
            Some(format!("expected sequence {expected_seq}"))
        } else if e.prev_hash != expected_prev {
            Some("link to previous event is broken".to_string())
        } else if compute_hash(&e) != e.hash {
            Some("event content does not match its hash".to_string())
        } else {
            None
        };
        if let Some(reason) = problem {
            report.ok = false;
            report.problem = Some((e.device_id, e.device_seq, reason));
            break;
        }
        expected_seq += 1;
        expected_prev = e.hash;
    }
    Ok(report)
}
