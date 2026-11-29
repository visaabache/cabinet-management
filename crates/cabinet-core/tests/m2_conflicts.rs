//! M2: conflict-of-interest check.

use cabinet_core::conflicts::{Party, PartyResult};
use cabinet_core::{create, DataDir, Error, KdfParams, Session};
use serde_json::{json, Map, Value};

const PW: &str = "correct horse battery";

fn open() -> (tempfile::TempDir, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = DataDir::new(tmp.path().join("data"));
    let (s, _) = create(&dir, PW, "PC", "Me", KdfParams::TEST).unwrap();
    (tmp, s)
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn add(s: &mut Session, entity: &str, v: Value) -> String {
    s.create(entity, &obj(v)).unwrap()["id"].as_str().unwrap().to_string()
}

fn party(name: &str, role: &str) -> Party {
    Party { name: name.into(), id_number: None, role: role.into() }
}

fn results(check: &Map<String, Value>) -> Vec<PartyResult> {
    serde_json::from_str(check["results"].as_str().unwrap()).unwrap()
}

/// The firm acts for Mohamed El Alami against Société Atlas Immobilier.
fn firm(s: &mut Session) -> (String, String, String) {
    let client = add(s, "contact", json!({ "name_ar": "محمد العلمي", "name_latin": "Mohamed El Alami", "id_type": "cin", "id_number": "AB123456", "is_client": true }));
    let adverse = add(s, "contact", json!({ "kind": "organization", "name_latin": "Société Atlas Immobilier" }));
    let matter = add(s, "matter", json!({ "title": "العلمي ضد أطلس", "client_id": client }));
    add(s, "matter_party", json!({ "matter_id": matter, "contact_id": adverse, "role": "adverse" }));
    (client, adverse, matter)
}

#[test]
fn acting_against_an_existing_client_is_a_conflict() {
    let (_t, mut s) = open();
    let (client, _, matter) = firm(&mut s);
    let check = s.run_conflict_check("New case against Alami", &[party("Atlas", "client"), party("Mohammed Alami", "adverse")]).unwrap();
    assert_eq!(check["decision"], "pending");
    assert!(check["conflict_count"].as_i64().unwrap() >= 1);
    let r = results(&check);
    let hit = &r[1].hits[0];
    assert_eq!(hit.contact_id, client);
    assert!(hit.conflict && hit.is_client);
    assert_eq!(hit.matters[0].matter_id, matter);
    assert_eq!(hit.matters[0].role, "client");
}

#[test]
fn taking_on_an_adverse_party_as_client_is_a_conflict() {
    let (_t, mut s) = open();
    let (_, adverse, _) = firm(&mut s);
    let check = s.run_conflict_check("Atlas wants us", &[party("societe atlas immobilier", "client")]).unwrap();
    let hit = &results(&check)[0].hits[0];
    assert_eq!(hit.contact_id, adverse);
    assert_eq!(hit.reason, "name_exact");
    assert!(hit.conflict);
    assert_eq!(hit.matters[0].role, "adverse");
}

#[test]
fn same_identity_number_matches_whatever_the_name() {
    let (_t, mut s) = open();
    let (client, _, _) = firm(&mut s);
    let p = Party { name: "M. Alaoui".into(), id_number: Some("ab 123 456".into()), role: "other".into() };
    let check = s.run_conflict_check("Check by ID", &[p]).unwrap();
    let hit = &results(&check)[0].hits[0];
    assert_eq!((hit.contact_id.as_str(), hit.reason.as_str(), hit.conflict), (client.as_str(), "id", false));
}

#[test]
fn a_client_again_as_client_is_shown_but_not_a_conflict() {
    let (_t, mut s) = open();
    firm(&mut s);
    let check = s.run_conflict_check("Second case for Alami", &[party("محمد العلمي", "client")]).unwrap();
    assert_eq!(check["conflict_count"], 0);
    assert_eq!(check["hit_count"], 1);
}

#[test]
fn deleted_contacts_and_unrelated_names_are_not_hits() {
    let (_t, mut s) = open();
    firm(&mut s);
    let gone = add(&mut s, "contact", json!({ "name_latin": "Karim Tazi" }));
    s.delete("contact", &gone).unwrap();
    let check = s.run_conflict_check("x", &[party("Karim Tazi", "adverse"), party("Mohamed Bennani", "adverse")]).unwrap();
    assert_eq!(check["hit_count"], 0);
}

#[test]
fn decisions_are_recorded_and_audited() {
    let (_t, mut s) = open();
    let (_, _, matter) = firm(&mut s);
    let check = s.run_conflict_check("Against Alami", &[party("Mohamed Alami", "adverse")]).unwrap();
    let id = check["id"].as_str().unwrap();
    let code = |r: cabinet_core::Result<Map<String, Value>>| match r { Err(Error::Validation { field, code }) => format!("{field}:{code}"), o => panic!("{o:?}") };
    // A flagged check needs a reason to be called clear, and going ahead needs a note.
    assert_eq!(code(s.decide_conflict_check(id, "clear", " ", None)), "decision_note:required");
    assert_eq!(code(s.decide_conflict_check(id, "proceed", "", None)), "decision_note:required");
    assert_eq!(code(s.decide_conflict_check(id, "pending", "x", None)), "decision:required");
    let d = s.decide_conflict_check(id, "declined", "Existing client.", None).unwrap();
    assert_eq!(d["decision"], "declined");
    let d = s.decide_conflict_check(id, "proceed", "Written consent of both clients, 2026-11-29.", Some(&matter)).unwrap();
    assert_eq!((d["decision"].as_str(), d["matter_id"].as_str()), (Some("proceed"), Some(matter.as_str())));
    let actions: Vec<String> = s.activity(&Default::default()).unwrap().into_iter()
        .filter(|e| e.entity_id.as_deref() == Some(id)).map(|e| e.action).collect();
    assert_eq!(actions.len(), 3, "{actions:?}"); // run + two decisions
    assert!(s.verify_audit().unwrap().ok);
}

#[test]
fn checks_cannot_be_edited_deleted_or_forged() {
    let (_t, mut s) = open();
    firm(&mut s);
    let check = s.run_conflict_check("x", &[party("Atlas", "client")]).unwrap();
    let id = check["id"].as_str().unwrap();
    let protected = |r: Result<(), Error>| matches!(r, Err(Error::Validation { code: "protected", .. }));
    assert!(protected(s.update("conflict_check", id, &obj(json!({ "results": "[]" }))).map(|_| ())));
    assert!(protected(s.delete("conflict_check", id)));
    assert!(protected(s.create("conflict_check", &obj(json!({ "subject": "x", "parties": "[]", "results": "[]" }))).map(|_| ())));
    assert_eq!(s.list("conflict_check", &Default::default()).unwrap().len(), 1);
}

#[test]
fn bad_input_is_refused() {
    let (_t, mut s) = open();
    let code = |r: cabinet_core::Result<Map<String, Value>>| match r { Err(Error::Validation { field, code }) => format!("{field}:{code}"), o => panic!("{o:?}") };
    assert_eq!(code(s.run_conflict_check("x", &[party("  ", "client")])), "parties:required");
    assert_eq!(code(s.run_conflict_check("x", &[party("A B", "judge")])), "role:invalid");
    assert_eq!(code(s.run_conflict_check("", &[party("A B", "client")])), "subject:required");
}

#[test]
fn part_of_a_company_name_is_enough() {
    let (_t, mut s) = open();
    let (_, adverse, _) = firm(&mut s);
    let check = s.run_conflict_check("x", &[party("أطلس", "client")]).unwrap();
    let hit = &results(&check)[0].hits[0];
    assert_eq!(hit.contact_id, adverse);
    assert!(hit.conflict);
}
