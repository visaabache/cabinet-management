//! M9 stage 1: sync engine. Several computers and one server, connected directly
//! (every message still goes through JSON, as it will over the network).

use cabinet_core::server::Server;
use cabinet_core::sync::{PullRequest, PullResponse, PushRequest, PushResponse, Transport};
use cabinet_core::{create, entities::ENTITIES, DataDir, Error, KdfParams, Session};
use rand::{rngs::StdRng, Rng, SeedableRng};
use serde_json::{json, Map, Value};

const PW: &str = "correct horse battery";

struct Direct<'a>(&'a mut Server);

fn wire<T: serde::Serialize + serde::de::DeserializeOwned>(v: &T) -> T {
    serde_json::from_str(&serde_json::to_string(v).unwrap()).unwrap()
}

impl Transport for Direct<'_> {
    fn push(&mut self, req: &PushRequest) -> cabinet_core::Result<PushResponse> {
        self.0.push(&wire(req)).map(|r| wire(&r))
    }
    fn pull(&mut self, req: &PullRequest) -> cabinet_core::Result<PullResponse> {
        self.0.pull(&wire(req)).map(|r| wire(&r))
    }
    fn blobs_missing(&mut self, device_id: &str, shas: &[String]) -> cabinet_core::Result<Vec<String>> {
        self.0.blobs_missing(device_id, shas)
    }
    fn put_blob(&mut self, device_id: &str, sha: &str, content: &[u8]) -> cabinet_core::Result<()> {
        self.0.put_blob(device_id, sha, content)
    }
    fn get_blob(&mut self, device_id: &str, sha: &str) -> cabinet_core::Result<Option<Vec<u8>>> {
        self.0.get_blob(device_id, sha)
    }
}

struct Office {
    _tmp: tempfile::TempDir,
    server: Server,
    pcs: Vec<Session>,
}

fn office(n: usize) -> Office {
    let tmp = tempfile::tempdir().unwrap();
    let server = Server::open(&tmp.path().join("server.db"), &zeroize::Zeroizing::new([7u8; 32])).unwrap();
    let mut pcs = Vec::new();
    for i in 0..n {
        let dir = DataDir::new(tmp.path().join(format!("pc{i}")));
        let (s, _) = create(&dir, PW, &format!("PC {i}"), &format!("Lawyer {i}"), KdfParams::TEST).unwrap();
        server.add_device(&s.device_id, &format!("PC {i}")).unwrap();
        pcs.push(s);
    }
    Office { _tmp: tmp, server, pcs }
}

impl Office {
    fn sync(&mut self, i: usize) -> cabinet_core::sync::SyncReport {
        self.pcs[i].sync(&mut Direct(&mut self.server)).unwrap()
    }
    fn sync_all(&mut self) {
        for _ in 0..2 {
            for i in 0..self.pcs.len() {
                self.sync(i);
            }
        }
    }
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn add(s: &mut Session, entity: &str, v: Value) -> String {
    s.create(entity, &obj(v)).unwrap()["id"].as_str().unwrap().to_string()
}

/// Every synced record on a computer, without empty fields, as the server stores it.
fn snapshot(s: &Session) -> Map<String, Value> {
    let mut out = Map::new();
    for e in ENTITIES {
        let mut cols: Vec<&str> = e.fields.iter().map(|f| f.name).collect();
        cols.push("deleted_at");
        let sql = format!("SELECT id, {} FROM {}", cols.join(", "), e.name);
        let mut stmt = s.conn.prepare(&sql).unwrap();
        let rows = stmt.query_map([], |r| {
            let id: String = r.get(0)?;
            let mut m = Map::new();
            for (i, c) in cols.iter().enumerate() {
                let v: rusqlite::types::Value = r.get(i + 1)?;
                let kind = e.fields.iter().find(|f| f.name == *c).map(|f| format!("{:?}", f.kind));
                let j = match v {
                    rusqlite::types::Value::Null => continue,
                    rusqlite::types::Value::Integer(n) if kind.as_deref() == Some("Bool") => json!(n != 0),
                    rusqlite::types::Value::Integer(n) => json!(n),
                    rusqlite::types::Value::Text(t) => json!(t),
                    rusqlite::types::Value::Real(f) => json!(f),
                    rusqlite::types::Value::Blob(_) => continue,
                };
                m.insert(c.to_string(), j);
            }
            Ok((id, Value::Object(m)))
        }).unwrap();
        let rows: Map<String, Value> = rows.map(Result::unwrap).collect();
        if !rows.is_empty() {
            out.insert(e.name.to_string(), Value::Object(rows));
        }
    }
    out
}

fn without_nulls(mut snap: Map<String, Value>) -> Map<String, Value> {
    for table in snap.values_mut() {
        for row in table.as_object_mut().unwrap().values_mut() {
            row.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        }
    }
    snap
}

#[test]
fn computers_see_each_others_changes_and_who_made_them() {
    let mut o = office(2);
    let c = add(&mut o.pcs[0], "contact", json!({ "name_ar": "محمد العلمي", "is_client": true }));
    let m = add(&mut o.pcs[0], "matter", json!({ "title": "العلمي ضد أطلس", "client_id": c }));
    assert_eq!(o.pcs[0].pending_changes().unwrap(), 2);
    let r = o.sync(0);
    assert_eq!((r.pushed, o.pcs[0].pending_changes().unwrap()), (2, 0));
    o.sync(1);
    let got = o.pcs[1].get("matter", &m).unwrap().unwrap();
    assert_eq!(got["title"], "العلمي ضد أطلس");
    assert_eq!(got["client_name"], "محمد العلمي");
    // Changes received are not queued again, so they do not bounce back.
    assert_eq!(o.pcs[1].pending_changes().unwrap(), 0);

    o.pcs[1].update("matter", &m, &obj(json!({ "status": "closed" }))).unwrap();
    o.sync(1);
    o.sync(0);
    assert_eq!(o.pcs[0].get("matter", &m).unwrap().unwrap()["status"], "closed");
    // PC 0's activity log names Lawyer 1 on PC 1 for that change.
    let log = o.pcs[0].activity(&Default::default()).unwrap();
    let e = log.iter().find(|e| e.action == "matter.update").unwrap();
    assert_eq!((e.actor_name.as_deref(), e.device_name.as_deref()), (Some("Lawyer 1"), Some("PC 1")));
    assert!(o.pcs[0].verify_audit().unwrap().ok);
    assert_eq!(o.pcs[0].verify_audit().unwrap().devices, 2);
}

#[test]
fn different_fields_changed_on_two_computers_merge() {
    let mut o = office(2);
    let m = add(&mut o.pcs[0], "matter", json!({ "title": "A" }));
    o.sync_all();
    o.pcs[0].update("matter", &m, &obj(json!({ "court": "Rabat" }))).unwrap();
    o.pcs[1].update("matter", &m, &obj(json!({ "lead_lawyer": "Me Sadik" }))).unwrap();
    o.sync_all();
    for pc in &o.pcs {
        let r = pc.get("matter", &m).unwrap().unwrap();
        assert_eq!((r["court"].as_str(), r["lead_lawyer"].as_str()), (Some("Rabat"), Some("Me Sadik")));
        assert!(pc.sync_conflicts().unwrap().is_empty());
    }
}

#[test]
fn the_same_field_changed_on_two_computers_is_a_conflict_not_a_silent_overwrite() {
    let mut o = office(2);
    let m = add(&mut o.pcs[0], "matter", json!({ "title": "A", "court": "Rabat" }));
    o.sync_all();
    o.pcs[0].update("matter", &m, &obj(json!({ "court": "Casablanca" }))).unwrap();
    o.pcs[1].update("matter", &m, &obj(json!({ "court": "Fès" }))).unwrap();
    o.sync(0);
    let r = o.sync(1);
    assert_eq!(r.conflicts, 1);
    o.sync_all();
    // Everyone shows the value the server had first; the other is kept for a person.
    for pc in &o.pcs {
        assert_eq!(pc.get("matter", &m).unwrap().unwrap()["court"], "Casablanca");
        let k = pc.sync_conflicts().unwrap();
        assert_eq!(k.len(), 1);
        assert_eq!((k[0].field.as_str(), &k[0].client_value), ("court", &json!("Fès")));
        assert_eq!(k[0].device_id, o.pcs[1].device_id);
    }
    // The same value on both sides is not a conflict.
    o.pcs[0].update("matter", &m, &obj(json!({ "lead_lawyer": "X" }))).unwrap();
    o.pcs[1].update("matter", &m, &obj(json!({ "lead_lawyer": "X" }))).unwrap();
    o.sync_all();
    assert_eq!(o.server.open_conflicts().unwrap().len(), 1);
}

#[test]
fn a_record_deleted_on_one_computer_is_deleted_everywhere() {
    let mut o = office(2);
    let c = add(&mut o.pcs[0], "contact", json!({ "name_latin": "Karim" }));
    o.sync_all();
    o.pcs[0].delete("contact", &c).unwrap();
    o.pcs[1].update("contact", &c, &obj(json!({ "city": "Tanger" }))).unwrap();
    o.sync_all();
    for pc in &o.pcs {
        assert!(pc.get("contact", &c).unwrap().is_none());
    }
    assert_eq!(snapshot(&o.pcs[0]), snapshot(&o.pcs[1]));
}

#[test]
fn a_push_repeated_after_a_lost_answer_changes_nothing() {
    let mut o = office(1);
    add(&mut o.pcs[0], "contact", json!({ "name_latin": "Karim" }));
    // Push, but pretend the answer never arrived: the outbox still holds the operation.
    let ops: Vec<(String, String, String, String, String)> = o.pcs[0].conn
        .prepare("SELECT op_id, entity, entity_id, changes_json, created_hlc FROM sync_outbox").unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).unwrap().map(Result::unwrap).collect();
    assert_eq!(ops.len(), 1);
    o.sync(0); // pushes it
    // Put it back in the outbox as if the delete had not happened, then sync again.
    o.pcs[0].conn.execute("INSERT INTO sync_outbox (op_id, entity, entity_id, changes_json, created_hlc) VALUES (?1, ?2, ?3, ?4, ?5)",
        (&ops[0].0, &ops[0].1, &ops[0].2, &ops[0].3, &ops[0].4)).unwrap();
    let r = o.sync(0);
    assert_eq!(r.pushed, 1);
    let log: i64 = o.server.conn.query_row("SELECT count(*) FROM srv_log", [], |r| r.get(0)).unwrap();
    assert_eq!(log, 1);
}

#[test]
fn unpaired_or_revoked_computers_and_forged_audit_are_refused() {
    let mut o = office(2);
    o.server.revoke_device(&o.pcs[1].device_id.clone()).unwrap();
    let err = o.pcs[1].sync(&mut Direct(&mut o.server)).unwrap_err();
    assert!(matches!(err, Error::Validation { code: "device_revoked", .. }), "{err:?}");

    let tmp = tempfile::tempdir().unwrap();
    let (mut stranger, _) = create(&DataDir::new(tmp.path().join("x")), PW, "Stranger", "X", KdfParams::TEST).unwrap();
    let err = stranger.sync(&mut Direct(&mut o.server)).unwrap_err();
    assert!(matches!(err, Error::Validation { code: "not_paired", .. }));

    // An edited audit event (here: a forged action) breaks the chain and is refused.
    o.pcs[0].conn.execute_batch("DROP TRIGGER audit_event_no_update").unwrap();
    o.pcs[0].conn.execute("UPDATE audit_event SET action = 'nothing.happened' WHERE device_seq = 1", []).unwrap();
    let err = o.pcs[0].sync(&mut Direct(&mut o.server)).unwrap_err();
    assert!(matches!(err, Error::Validation { code: "audit_chain", .. }), "{err:?}");
}

/// Four computers make random changes while offline and sync at random moments; in
/// the end all hold exactly the server's data, and every audit chain checks out.
#[test]
fn random_offline_work_on_four_computers_converges() {
    let (mut total_conflicts, mut total_records, mut total_deleted) = (0, 0, 0);
    for seed in 0..8u64 {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut o = office(4);
        let mut contacts: Vec<String> = Vec::new();
        let mut matters: Vec<String> = Vec::new();
        let cities = ["Rabat", "Casablanca", "Fès", "Tanger", "Agadir"];
        for _ in 0..150 {
            let pc = rng.gen_range(0..4);
            match rng.gen_range(0..10) {
                0 | 1 => contacts.push(add(&mut o.pcs[pc], "contact", json!({ "name_latin": format!("C{}", rng.gen::<u16>()), "is_client": rng.gen_bool(0.5) }))),
                2 => {
                    let client = if contacts.is_empty() || rng.gen_bool(0.3) { Value::Null } else { json!(contacts[rng.gen_range(0..contacts.len())]) };
                    // Only reference a contact this computer already has.
                    let client = match client.as_str() { Some(id) if o.pcs[pc].get("contact", id).unwrap().is_some() => client, _ => Value::Null };
                    matters.push(add(&mut o.pcs[pc], "matter", json!({ "title": format!("M{}", rng.gen::<u16>()), "client_id": client })));
                }
                3..=5 if !contacts.is_empty() => {
                    let id = &contacts[rng.gen_range(0..contacts.len())];
                    let _ = o.pcs[pc].update("contact", id, &obj(json!({ "city": cities[rng.gen_range(0..cities.len())] })));
                }
                6 if !matters.is_empty() => {
                    let id = &matters[rng.gen_range(0..matters.len())];
                    let status = ["open", "pending", "closed"][rng.gen_range(0..3)];
                    let _ = o.pcs[pc].update("matter", id, &obj(json!({ "status": status })));
                }
                7 if !matters.is_empty() => {
                    let id = &matters[rng.gen_range(0..matters.len())];
                    if o.pcs[pc].get("matter", id).unwrap().is_some() {
                        let _ = o.pcs[pc].create("task", &obj(json!({ "matter_id": id, "title": "T" })));
                    }
                }
                8 if !matters.is_empty() && rng.gen_bool(0.3) => {
                    let id = &matters[rng.gen_range(0..matters.len())];
                    let _ = o.pcs[pc].delete("matter", id);
                }
                _ => {
                    o.sync(pc);
                }
            }
        }
        o.sync_all();
        let server = without_nulls(o.server.snapshot().unwrap());
        total_conflicts += o.server.open_conflicts().unwrap().len();
        total_records += server.values().map(|t| t.as_object().unwrap().len()).sum::<usize>();
        total_deleted += server.values().flat_map(|t| t.as_object().unwrap().values()).filter(|r| r.get("deleted_at").is_some()).count();
        let server_audit: i64 = o.server.conn.query_row("SELECT count(*) FROM srv_audit", [], |r| r.get(0)).unwrap();
        for (i, pc) in o.pcs.iter().enumerate() {
            assert_eq!(without_nulls(snapshot(pc)), server, "seed {seed}: PC {i} differs from the server");
            assert_eq!(pc.pending_changes().unwrap(), 0);
            let report = pc.verify_audit().unwrap();
            assert!(report.ok, "seed {seed}: {report:?}");
            let unsynced: i64 = pc.conn.query_row("SELECT count(*) FROM audit_event WHERE server_seq IS NULL", [], |r| r.get(0)).unwrap();
            // The last pull's own unlock-free run leaves nothing unsynced except events
            // written after the final push (none here).
            assert_eq!(unsynced, 0, "seed {seed}");
            assert_eq!(report.events as i64, server_audit, "seed {seed}");
        }
    }
    // The run must really have exercised the hard cases.
    eprintln!("records {total_records}, deleted {total_deleted}, conflicts {total_conflicts}");
    assert!(total_records > 200 && total_deleted > 5 && total_conflicts > 5);
}

#[test]
fn a_person_settles_a_conflict_once_for_every_computer() {
    let mut o = office(3);
    let m = add(&mut o.pcs[0], "matter", json!({ "title": "A", "court": "Rabat" }));
    let m2 = add(&mut o.pcs[0], "matter", json!({ "title": "B", "court": "Rabat" }));
    o.sync_all();
    for (id, a, b) in [(&m, "Casablanca", "Fès"), (&m2, "Oujda", "Meknès")] {
        o.pcs[0].update("matter", id, &obj(json!({ "court": a }))).unwrap();
        o.pcs[1].update("matter", id, &obj(json!({ "court": b }))).unwrap();
    }
    o.sync(0);
    o.sync(1);
    o.sync_all();
    let k = o.pcs[2].sync_conflicts().unwrap();
    assert_eq!(k.len(), 2);
    // On a third computer: keep the other value for the first, the current for the second.
    let first = k.iter().find(|c| c.entity_id == m).unwrap().id;
    let second = k.iter().find(|c| c.entity_id == m2).unwrap().id;
    o.pcs[2].resolve_conflict(first, true).unwrap();
    o.pcs[2].resolve_conflict(second, false).unwrap();
    o.sync_all();
    for pc in &o.pcs {
        assert_eq!(pc.get("matter", &m).unwrap().unwrap()["court"], "Fès");
        assert_eq!(pc.get("matter", &m2).unwrap().unwrap()["court"], "Oujda");
        assert!(pc.sync_conflicts().unwrap().is_empty());
    }
    assert!(o.server.open_conflicts().unwrap().is_empty());
    assert!(o.pcs[2].activity(&Default::default()).unwrap().iter().any(|e| e.action == "sync.conflict_resolved"));
}

#[test]
fn document_files_reach_every_computer() {
    let mut o = office(3);
    let m = add(&mut o.pcs[0], "matter", json!({ "title": "A" }));
    let doc = o.pcs[0].add_document(&m, "Jugement", "judgment", None, "jugement.pdf", b"%PDF the judgment").unwrap();
    let id = doc["id"].as_str().unwrap().to_string();
    let r = o.sync(0);
    assert_eq!(r.files_sent, 1);
    let r = o.sync(1);
    assert_eq!(r.files_received, 1);
    assert_eq!(o.pcs[1].document_content(&id, None).unwrap().unwrap().1, b"%PDF the judgment");
    // A new version made on PC 1 reaches PC 2, and PC 0 gets it back.
    o.pcs[1].add_document_version(&id, "jugement-v2.pdf", b"%PDF corrected", None).unwrap();
    o.sync_all();
    for pc in &o.pcs {
        assert_eq!(pc.document_content(&id, None).unwrap().unwrap().1, b"%PDF corrected");
        assert!(pc.missing_blobs().unwrap().is_empty());
    }
    // Each computer stores files under its own key: the same content, different bytes.
    let p0 = std::fs::read(cabinet_core::documents::blob_path(&o.pcs[0].files_dir(), doc["sha256"].as_str().unwrap()).unwrap()).unwrap();
    let p1 = std::fs::read(cabinet_core::documents::blob_path(&o.pcs[1].files_dir(), doc["sha256"].as_str().unwrap()).unwrap()).unwrap();
    assert_ne!(p0, p1);
}
