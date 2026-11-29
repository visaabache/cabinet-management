//! M1 acceptance tests: offline CRUD on contacts, matters, parties, tasks and time
//! entries; every change queued for sync and audited in the same transaction; search.

use cabinet_core::entities::ListQuery;
use cabinet_core::hlc::Hlc;
use cabinet_core::{create, unlock, DataDir, Error, KdfParams, Session};
use serde_json::{json, Map, Value};

const PW: &str = "correct horse battery";

fn open() -> (tempfile::TempDir, DataDir, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = DataDir::new(tmp.path().join("data"));
    let (s, _) = create(&dir, PW, "Office PC", "Me Abache", KdfParams::TEST).unwrap();
    (tmp, dir, s)
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn count(s: &Session, table: &str) -> i64 {
    s.conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap()
}

fn client(s: &mut Session, name: &str) -> String {
    s.create("contact", &obj(json!({ "name_ar": name, "is_client": true })))
        .unwrap()["id"].as_str().unwrap().to_string()
}

#[test]
fn create_queues_an_operation_and_audits_it() {
    let (_t, _d, mut s) = open();
    let (ops, events) = (count(&s, "sync_outbox"), count(&s, "audit_event"));

    let c = s.create("contact", &obj(json!({ "name_ar": "أحمد بنعلي", "phone": "0661000000", "is_client": true }))).unwrap();
    assert_eq!(c["kind"], "person"); // default
    assert_eq!(c["is_client"], true);
    assert_eq!(c["sync_state"], "pending");
    assert_eq!(c["created_by"], s.user_id.as_str());
    let versions = c["field_versions"].as_object().unwrap();
    assert!(versions.contains_key("name_ar") && versions.contains_key("phone"));
    assert!(!versions.contains_key("email"), "unset fields get no version");

    assert_eq!(count(&s, "sync_outbox"), ops + 1);
    assert_eq!(count(&s, "audit_event"), events + 1);
    let (action, actor, entity_id): (String, String, String) = s.conn.query_row(
        "SELECT action, actor, entity_id FROM audit_event ORDER BY device_seq DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).unwrap();
    assert_eq!((action.as_str(), actor.as_str(), entity_id.as_str()), ("contact.create", s.user_id.as_str(), c["id"].as_str().unwrap()));
    let op: String = s.conn.query_row("SELECT changes_json FROM sync_outbox ORDER BY rowid DESC LIMIT 1", [], |r| r.get(0)).unwrap();
    let op: Value = serde_json::from_str(&op).unwrap();
    assert_eq!(op["op"], "create");
    assert_eq!(op["fields"]["name_ar"], "أحمد بنعلي");
    assert!(s.verify_audit().unwrap().ok);
}

#[test]
fn client_values_never_appear_in_the_audit_log() {
    let (_t, _d, mut s) = open();
    s.create("contact", &obj(json!({ "name_latin": "Secret Client SARL", "kind": "organization" }))).unwrap();
    let rows: Vec<String> = s.conn.prepare("SELECT actor || action || ifnull(entity,'') || ifnull(payload_hash,'') FROM audit_event").unwrap()
        .query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
    assert!(rows.iter().all(|r| !r.contains("Secret")));
}

#[test]
fn validation_rejects_bad_input_and_writes_nothing() {
    let (_t, _d, mut s) = open();
    let (ops, events) = (count(&s, "sync_outbox"), count(&s, "audit_event"));
    let cases = [
        (json!({ "name_ar": "x", "colour": "red" }), "colour", "unknown_field"),
        (json!({ "phone": "0661" }), "name_ar", "required"),
        (json!({ "name_ar": "x", "kind": "robot" }), "kind", "invalid_choice"),
        (json!({ "name_ar": "x", "email": "not-an-email" }), "email", "invalid"),
        (json!({ "name_ar": "x".repeat(201) }), "name_ar", "too_long"),
        (json!({ "name_ar": "x", "is_client": "yes" }), "is_client", "invalid"),
    ];
    for (input, field, code) in cases {
        match s.create("contact", &obj(input.clone())) {
            Err(Error::Validation { field: f, code: c }) => assert_eq!((f.as_str(), c), (field, code), "{input}"),
            other => panic!("{input}: expected validation error, got {other:?}"),
        }
    }
    let mut m = |v: Value| s.create("matter", &obj(v)).err();
    assert!(matches!(m(json!({ "title": "x", "opened_on": "2026-02-30" })), Some(Error::Validation { code: "invalid_date", .. })));
    assert!(matches!(m(json!({ "title": "x", "client_id": "no-such-id" })), Some(Error::Validation { code: "not_found", .. })));
    assert!(matches!(m(json!({ "title": "x", "opened_on": "2026-05-02", "closed_on": "2026-05-01" })), Some(Error::Validation { code: "before_opened", .. })));
    assert!(matches!(m(json!({ "title": "  " })), Some(Error::Validation { code: "required", .. })));
    assert!(matches!(s.create("nope", &Map::new()), Err(Error::Validation { code: "unknown_entity", .. })));

    assert_eq!(count(&s, "sync_outbox"), ops, "failed writes must not queue anything");
    assert_eq!(count(&s, "audit_event"), events, "failed writes must not be audited");
    assert_eq!(count(&s, "contact") + count(&s, "matter"), 0);
}

#[test]
fn update_records_only_changed_fields() {
    let (_t, _d, mut s) = open();
    let c = s.create("contact", &obj(json!({ "name_ar": "سعيد", "city": "سلا" }))).unwrap();
    let id = c["id"].as_str().unwrap();
    let v0 = c["field_versions"].clone();

    let (ops, events) = (count(&s, "sync_outbox"), count(&s, "audit_event"));
    let same = s.update("contact", id, &obj(json!({ "city": "سلا" }))).unwrap();
    assert_eq!(same["updated_hlc"], c["updated_hlc"]);
    assert_eq!((count(&s, "sync_outbox"), count(&s, "audit_event")), (ops, events), "a no-op update writes nothing");

    let u = s.update("contact", id, &obj(json!({ "city": "الرباط", "name_ar": "سعيد" }))).unwrap();
    assert_eq!(u["city"], "الرباط");
    assert_ne!(u["field_versions"]["city"], v0["city"]);
    assert_eq!(u["field_versions"]["name_ar"], v0["name_ar"], "unchanged field keeps its version");
    assert!(u["updated_hlc"].as_str().unwrap() > c["updated_hlc"].as_str().unwrap());
    let op: String = s.conn.query_row("SELECT changes_json FROM sync_outbox ORDER BY rowid DESC LIMIT 1", [], |r| r.get(0)).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&op).unwrap()["fields"], json!({ "city": "الرباط" }));

    // Clearing an optional field is a change; clearing a required one is refused.
    let cleared = s.update("contact", id, &obj(json!({ "city": "" }))).unwrap();
    assert!(cleared["city"].is_null());
    assert!(matches!(s.update("contact", id, &obj(json!({ "name_ar": "" }))), Err(Error::Validation { code: "required", .. })));
}

/// Groundwork for M9's field-level merge: concurrent edits to different fields of the
/// same record carry separate versions, so the server can merge them without loss.
#[test]
fn edits_to_different_fields_carry_separate_versions() {
    let (_t, _d, mut s) = open();
    let id = client(&mut s, "مريم");
    let a = s.update("contact", &id, &obj(json!({ "phone": "0600000001" }))).unwrap();
    let b = s.update("contact", &id, &obj(json!({ "city": "طنجة" }))).unwrap();
    let (phone_v, city_v) = (b["field_versions"]["phone"].as_str().unwrap(), b["field_versions"]["city"].as_str().unwrap());
    assert_eq!(phone_v, a["field_versions"]["phone"].as_str().unwrap());
    assert!(city_v > phone_v);
    let ops: Vec<String> = s.conn.prepare("SELECT changes_json FROM sync_outbox WHERE entity_id = ?1 ORDER BY rowid").unwrap()
        .query_map([&id], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
    assert_eq!(ops.len(), 3); // create, phone, city — each op carries only its own field
}

#[test]
fn delete_is_a_tombstone_and_respects_references() {
    let (_t, _d, mut s) = open();
    let cid = client(&mut s, "شركة الأمل");
    let other = s.create("contact", &obj(json!({ "name_ar": "خالد" }))).unwrap()["id"].as_str().unwrap().to_string();
    let m = s.create("matter", &obj(json!({ "title": "أداء دين", "client_id": cid, "practice_area": "commercial", "opened_on": "2026-11-01" }))).unwrap();
    let mid = m["id"].as_str().unwrap().to_string();
    s.create("matter_party", &obj(json!({ "matter_id": mid, "contact_id": other, "role": "adverse" }))).unwrap();
    s.create("task", &obj(json!({ "matter_id": mid, "title": "إيداع المقال", "due_on": "2026-12-01" }))).unwrap();
    s.create("time_entry", &obj(json!({ "matter_id": mid, "work_date": "2026-11-02", "minutes": 90 }))).unwrap();

    assert!(matches!(s.delete("contact", &cid), Err(Error::InUse { by: "matter" })));
    assert!(matches!(s.delete("contact", &other), Err(Error::InUse { by: "matter_party" })));

    s.delete("matter", &mid).unwrap();
    assert!(s.get("matter", &mid).unwrap().is_none());
    for e in ["matter_party", "task", "time_entry"] {
        assert!(s.list(e, &ListQuery::default()).unwrap().is_empty(), "{e} should be tombstoned with its matter");
    }
    // Rows remain in the database as tombstones, each with its own delete operation.
    assert_eq!(count(&s, "matter"), 1);
    let deletes: i64 = s.conn.query_row("SELECT count(*) FROM sync_outbox WHERE changes_json LIKE '{\"fields\":{\"deleted_at\"%' OR changes_json LIKE '%\"op\":\"delete\"%'", [], |r| r.get(0)).unwrap();
    assert_eq!(deletes, 4);

    s.delete("contact", &cid).unwrap();
    assert!(matches!(s.delete("contact", &cid), Err(Error::NotFound)));
    assert!(matches!(s.update("contact", &cid, &obj(json!({ "city": "x" }))), Err(Error::NotFound)));
    assert!(s.verify_audit().unwrap().ok);
}

#[test]
fn a_party_cannot_be_added_twice_with_the_same_role() {
    let (_t, _d, mut s) = open();
    let cid = client(&mut s, "ليلى");
    let mid = s.create("matter", &obj(json!({ "title": "نفقة" }))).unwrap()["id"].as_str().unwrap().to_string();
    let p = obj(json!({ "matter_id": mid, "contact_id": cid, "role": "client" }));
    s.create("matter_party", &p).unwrap();
    assert!(matches!(s.create("matter_party", &p), Err(Error::Validation { code: "duplicate", .. })));
    let mut witness = p.clone();
    witness.insert("role".into(), json!("witness"));
    s.create("matter_party", &witness).unwrap();
}

#[test]
fn search_ignores_arabic_spelling_variants() {
    let (_t, _d, mut s) = open();
    s.create("contact", &obj(json!({ "name_ar": "أَحْمَد بنعلي", "city": "سلا" }))).unwrap();
    s.create("contact", &obj(json!({ "name_latin": "Société Générale Maroc", "kind": "organization" }))).unwrap();
    s.create("contact", &obj(json!({ "name_ar": "فاطمة الزهراء", "id_number": "AB123456" }))).unwrap();

    let find = |q: &str| -> Vec<String> {
        s.list("contact", &ListQuery { search: Some(q.into()), ..Default::default() }).unwrap()
            .into_iter().map(|r| r["name_ar"].as_str().or(r["name_latin"].as_str()).unwrap().to_string()).collect()
    };
    assert_eq!(find("احمد"), vec!["أَحْمَد بنعلي"]);
    assert_eq!(find("احمد سلا"), vec!["أَحْمَد بنعلي"], "every word must match");
    assert_eq!(find("فاطمه"), vec!["فاطمة الزهراء"]);
    assert_eq!(find("ab123"), vec!["فاطمة الزهراء"]);
    assert_eq!(find("societe generale"), vec!["Société Générale Maroc"]);
    assert!(find("%").is_empty(), "LIKE wildcards are matched literally");
    assert!(find("_").is_empty());
    assert_eq!(find("").len(), 3);
}

#[test]
fn lists_filter_and_show_related_names() {
    let (_t, _d, mut s) = open();
    let cid = client(&mut s, "مكتب النور");
    let m1 = s.create("matter", &obj(json!({ "title": "ملف أول", "client_id": cid }))).unwrap();
    s.create("matter", &obj(json!({ "title": "ملف ثان" }))).unwrap();
    let mid = m1["id"].as_str().unwrap();
    s.create("task", &obj(json!({ "matter_id": mid, "title": "الاتصال بالموكل" }))).unwrap();
    s.create("task", &obj(json!({ "title": "مهمة عامة" }))).unwrap();

    let by_client = s.list("matter", &ListQuery { filter: Some(("client_id".into(), json!(cid))), ..Default::default() }).unwrap();
    assert_eq!(by_client.len(), 1);
    assert_eq!(by_client[0]["client_name"], "مكتب النور");
    let tasks = s.list("task", &ListQuery { filter: Some(("matter_id".into(), json!(mid))), ..Default::default() }).unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["matter_title"], "ملف أول");
    let clients = s.list("contact", &ListQuery { filter: Some(("is_client".into(), json!(true))), ..Default::default() }).unwrap();
    assert_eq!(clients.len(), 1);
    // Newest change first.
    let all = s.list("matter", &ListQuery::default()).unwrap();
    assert_eq!(all[0]["title"], "ملف ثان");
}

#[test]
fn data_survives_lock_and_stays_encrypted() {
    let (_t, dir, mut s) = open();
    client(&mut s, "Unique Client Name 9931");
    drop(s);
    for f in ["cabinet.db", "cabinet.db-wal"] {
        if let Ok(bytes) = std::fs::read(dir.db_path().with_file_name(f)) {
            assert!(!String::from_utf8_lossy(&bytes).contains("Unique Client Name"), "{f} leaks clear text");
        }
    }
    let s = unlock(&dir, PW).unwrap();
    assert_eq!(s.user_name, "Me Abache");
    let found = s.list("contact", &ListQuery { search: Some("9931".into()), ..Default::default() }).unwrap();
    assert_eq!(found.len(), 1);
}

#[test]
fn clock_never_goes_backwards() {
    let a = Hlc::next(None, 1_000);
    let b = Hlc::next(Some(a), 1_000);
    let c = Hlc::next(Some(b), 500); // wall clock moved back
    let d = Hlc::next(Some(c), 2_000);
    assert!(a < b && b < c && c < d);
    assert!(c.encode("dev") > b.encode("dev"));
    assert_eq!(Hlc::parse(&d.encode("dev-1")), Some(d));
}

#[test]
fn activity_log_shows_who_when_and_which_computer() {
    let (_t, _d, mut s) = open();
    let cid = client(&mut s, "حسن");
    let mid = s.create("matter", &obj(json!({ "title": "ملف الكراء", "client_id": cid }))).unwrap()["id"].as_str().unwrap().to_string();
    let tid = s.create("task", &obj(json!({ "matter_id": mid, "title": "إنذار" }))).unwrap()["id"].as_str().unwrap().to_string();
    s.update("matter", &mid, &obj(json!({ "court": "ابتدائية سلا" }))).unwrap();

    let log = s.activity(&Default::default()).unwrap();
    let newest = &log[0];
    assert_eq!(newest.action, "matter.update");
    assert_eq!(newest.actor_name.as_deref(), Some("Me Abache"));
    assert_eq!(newest.device_name.as_deref(), Some("Office PC"));
    assert_eq!(newest.device_id, s.device_id);
    assert_eq!(newest.record_label.as_deref(), Some("ملف الكراء"));
    assert!(newest.at > 0);
    assert!(log.windows(2).all(|w| w[0].at >= w[1].at), "newest first");
    let setup = log.iter().find(|e| e.action == "vault.created").unwrap();
    assert_eq!(setup.record_label.as_deref(), Some("Office PC"));

    // A matter's history includes its tasks, parties and time.
    let history = s.activity(&cabinet_core::audit::LogQuery { entity_id: Some(mid.clone()), ..Default::default() }).unwrap();
    let actions: Vec<&str> = history.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(actions, vec!["matter.update", "task.create", "matter.create"]);
    assert_eq!(history[1].entity_id.as_deref(), Some(tid.as_str()));
    assert_eq!(history[1].record_label.as_deref(), Some("إنذار"));

    let page = s.activity(&cabinet_core::audit::LogQuery { limit: Some(2), ..Default::default() }).unwrap();
    assert_eq!(page.len(), 2);
}
