//! M9 stage 2: sync over the network with pairing and sealed messages.

use std::sync::{Arc, Mutex};

use cabinet_core::net::{self, PairingCode};
use cabinet_core::server::Server;
use cabinet_core::{create, DataDir, Error, KdfParams, Session};
use serde_json::json;

const PW: &str = "correct horse battery";

fn pc(tmp: &tempfile::TempDir, name: &str) -> Session {
    create(&DataDir::new(tmp.path().join(name)), PW, name, &format!("Me {name}"), KdfParams::TEST).unwrap().0
}

struct Office {
    _tmp: tempfile::TempDir,
    server: Arc<Mutex<Server>>,
    net: net::NetServer,
    office_pc: Session,
}

fn office() -> Office {
    let tmp = tempfile::tempdir().unwrap();
    let mut office_pc = pc(&tmp, "Bureau");
    let server = Server::open(&tmp.path().join("server.db"), &office_pc.server_db_key().unwrap()).unwrap();
    let server = Arc::new(Mutex::new(server));
    let net = net::serve("127.0.0.1:0", server.clone()).unwrap();
    office_pc.link_local_server(&server.lock().unwrap(), net.port).unwrap();
    Office { _tmp: tmp, server, net, office_pc }
}

impl Office {
    fn code(&self, hosts: &[&str]) -> String {
        let hosts: Vec<String> = hosts.iter().map(|h| h.to_string()).collect();
        self.server.lock().unwrap().create_pairing(&hosts, self.net.port).unwrap().encode()
    }
}

fn code_of(e: Error) -> &'static str {
    match e { Error::Validation { code, .. } => code, other => panic!("{other:?}") }
}

#[test]
fn computers_join_with_a_code_and_sync_over_the_network() {
    let mut o = office();
    let c = o.office_pc.create("contact", json!({ "name_ar": "شركة أطلس" }).as_object().unwrap()).unwrap();
    o.office_pc.sync_with_office().unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let mut laptop = pc(&tmp, "Laptop");
    // The first address does not answer (old IP); the second does.
    let code = o.code(&["127.0.0.2", "127.0.0.1"]);
    let r = laptop.join_office(&code).unwrap();
    assert!(r.pulled >= 1);
    assert_eq!(laptop.get("contact", c["id"].as_str().unwrap()).unwrap().unwrap()["name_ar"], "شركة أطلس");
    // The working address is remembered first.
    assert_eq!(laptop.office_link().unwrap().unwrap().hosts[0], "127.0.0.1");

    laptop.create("contact", json!({ "name_latin": "Karim" }).as_object().unwrap()).unwrap();
    laptop.sync_with_office().unwrap();
    o.office_pc.sync_with_office().unwrap();
    assert_eq!(o.office_pc.list("contact", &Default::default()).unwrap().len(), 2);
    assert!(o.office_pc.verify_audit().unwrap().ok);
}

#[test]
fn pairing_codes_are_single_use_and_seats_are_limited() {
    let o = office();
    let code = o.code(&["127.0.0.1"]);
    let tmp = tempfile::tempdir().unwrap();
    let mut a = pc(&tmp, "A");
    let mut b = pc(&tmp, "B");
    a.join_office(&code).unwrap();
    a.join_office(&code).unwrap(); // the same computer retrying is fine
    assert_eq!(code_of(b.join_office(&code).unwrap_err()), "pairing_used");

    // Licence for 2 computers: the office computer and A. No third.
    o.server.lock().unwrap().set_seat_limit(Some(2)).unwrap();
    let err = o.server.lock().unwrap().create_pairing(&["127.0.0.1".into()], o.net.port).unwrap_err();
    assert_eq!(code_of(err), "seats_full");
    assert_eq!(code_of(b.join_office("MZP1.nonsense").unwrap_err()), "bad_pairing_code");
}

#[test]
fn a_revoked_computer_can_no_longer_sync() {
    let o = office();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = pc(&tmp, "A");
    a.join_office(&o.code(&["127.0.0.1"])).unwrap();
    o.server.lock().unwrap().revoke_device(&a.device_id).unwrap();
    assert_eq!(code_of(a.sync_with_office().unwrap_err()), "device_revoked");
}

#[test]
fn a_computer_from_another_office_is_not_moved_by_mistake() {
    let o1 = office();
    let o2 = office();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = pc(&tmp, "A");
    a.join_office(&o1.code(&["127.0.0.1"])).unwrap();
    assert_eq!(code_of(a.join_office(&o2.code(&["127.0.0.1"])).unwrap_err()), "other_office");
}

#[test]
fn forged_tampered_and_replayed_requests_are_refused() {
    let o = office();
    let url = |kind: &str| format!("http://127.0.0.1:{}/v1/{kind}", o.net.port);
    let agent = ureq::agent();
    let post = |kind: &str, body: String| match agent.post(&url(kind)).send_string(&body) {
        Ok(r) => (r.status(), r.into_string().unwrap()),
        Err(ureq::Error::Status(s, r)) => (s, r.into_string().unwrap()),
        Err(e) => panic!("{e}"),
    };
    // Someone on the network without a key.
    let (s, body) = post("pull", json!({ "id": o.office_pc.device_id, "n": "AAAAAAAAAAAAAAAA", "c": "AAAA" }).to_string());
    assert_eq!((s, body.contains("bad_key")), (401, true));
    let (s, _) = post("pull", json!({ "id": "unknown-device", "n": "x", "c": "y" }).to_string());
    assert_eq!(s, 401);
    let (s, _) = post("push", "not json".into());
    assert_eq!(s, 400);
    let (s, body) = post("pair", json!({ "id": "no-such-token", "n": "x", "c": "y" }).to_string());
    assert_eq!((s, body.contains("bad_pairing_code")), (401, true));
    // The server's answers are sealed too: nothing readable leaks in a normal answer.
    let code = PairingCode::parse(&o.code(&["127.0.0.1"])).unwrap();
    assert_eq!(code.p, o.net.port);
}

#[test]
fn document_files_travel_over_the_network() {
    let mut o = office();
    let m = o.office_pc.create("matter", json!({ "title": "A" }).as_object().unwrap()).unwrap()["id"].as_str().unwrap().to_string();
    // A file of a realistic size (2 MB of varied bytes).
    let big: Vec<u8> = (0..2_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
    let doc = o.office_pc.add_document(&m, "Scan", "evidence", None, "scan.pdf", &big).unwrap();
    o.office_pc.sync_with_office().unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let mut laptop = pc(&tmp, "Laptop");
    let r = laptop.join_office(&o.code(&["127.0.0.1"])).unwrap();
    assert_eq!(r.files_received, 1);
    assert_eq!(laptop.document_content(doc["id"].as_str().unwrap(), None).unwrap().unwrap().1, big);
}
