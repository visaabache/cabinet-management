//! M6: hearings, deadlines from approved rules, holidays, agenda.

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

fn code<T: std::fmt::Debug>(r: cabinet_core::Result<T>) -> String {
    match r {
        Err(Error::Validation { field, code }) => format!("{field}:{code}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rule_needs_an_approving_lawyer() {
    let (_t, mut s) = open();
    assert_eq!(code(s.create("deadline_rule", &obj(json!({ "name": "Appeal", "amount": 30 })))), "approved_by:required");
    let id = add(&mut s, "deadline_rule", json!({ "name": "Appeal", "amount": 30, "approved_by": "Me Sadik", "legal_basis": "CPC" }));
    let r = s.get("deadline_rule", &id).unwrap().unwrap();
    assert_eq!((r["unit"].as_str(), r["working_days"].as_bool()), (Some("days"), Some(false)));
}

#[test]
fn deadlines_use_the_firms_holidays() {
    let (_t, mut s) = open();
    let rule = add(&mut s, "deadline_rule", json!({ "name": "Five days", "amount": 5, "approved_by": "Me Sadik" }));
    // Mon 2026-11-30 + 5 = Sat 2026-12-05 -> Mon 12-07, or Tue 12-08 if Monday is a holiday.
    assert_eq!(s.compute_deadline(&rule, "2026-11-30").unwrap().due_on, "2026-12-07");
    add(&mut s, "holiday", json!({ "day": "2026-12-07", "name": "Test holiday" }));
    let c = s.compute_deadline(&rule, "2026-11-30").unwrap();
    assert_eq!((c.due_on.as_str(), c.moved_from.as_deref()), ("2026-12-08", Some("2026-12-05")));
    assert_eq!(code(s.create("holiday", &obj(json!({ "day": "2026-12-07", "name": "again" })))), "day:duplicate");
    assert_eq!(code(s.compute_deadline("nope", "2026-11-30")), "rule_id:not_found");
    assert_eq!(code(s.compute_deadline(&rule, "30/11/2026")), "starts_on:invalid_date");
}

#[test]
fn agenda_shows_hearings_deadlines_and_overdue() {
    let (_t, mut s) = open();
    let m = add(&mut s, "matter", json!({ "title": "Dossier A", "court": "Tribunal de première instance de Rabat" }));
    add(&mut s, "hearing", json!({ "matter_id": m, "held_on": "2026-12-03", "at_time": "09:30" }));
    add(&mut s, "hearing", json!({ "matter_id": m, "held_on": "2027-01-20" })); // outside
    add(&mut s, "deadline", json!({ "matter_id": m, "title": "Mémoire en réponse", "due_on": "2026-12-01" }));
    add(&mut s, "deadline", json!({ "matter_id": m, "title": "Late", "due_on": "2026-11-20" })); // overdue, open
    add(&mut s, "deadline", json!({ "matter_id": m, "title": "Old", "due_on": "2026-11-10", "status": "done" }));
    let a = s.agenda("2026-11-29", "2026-12-31", "2026-11-29").unwrap();
    let got: Vec<(&str, &str, bool)> = a.iter().map(|i| (i.kind.as_str(), i.day.as_str(), i.overdue)).collect();
    assert_eq!(got, vec![("deadline", "2026-11-20", true), ("deadline", "2026-12-01", false), ("hearing", "2026-12-03", false)]);
    assert_eq!(a[2].court.as_deref(), Some("Tribunal de première instance de Rabat")); // from the matter
    assert_eq!(a[2].at_time.as_deref(), Some("09:30"));
    assert_eq!(a[2].matter_title, "Dossier A");
}

#[test]
fn bad_values_are_refused() {
    let (_t, mut s) = open();
    let m = add(&mut s, "matter", json!({ "title": "A" }));
    assert_eq!(code(s.create("hearing", &obj(json!({ "matter_id": m, "held_on": "2026-12-03", "at_time": "25:00" })))), "at_time:invalid");
    assert_eq!(code(s.create("deadline", &obj(json!({ "matter_id": m, "title": "x", "due_on": "2026-12-01", "starts_on": "2026-12-05" })))), "due_on:before_start");
    assert_eq!(code(s.create("deadline_rule", &obj(json!({ "name": "x", "amount": 0, "approved_by": "y" })))), "amount:out_of_range");
}

#[test]
fn deleting_a_matter_removes_its_hearings_and_deadlines_and_used_rules_stay() {
    let (_t, mut s) = open();
    let m = add(&mut s, "matter", json!({ "title": "A" }));
    let rule = add(&mut s, "deadline_rule", json!({ "name": "R", "amount": 10, "approved_by": "Me X" }));
    add(&mut s, "hearing", json!({ "matter_id": m, "held_on": "2026-12-03" }));
    add(&mut s, "deadline", json!({ "matter_id": m, "title": "D", "due_on": "2026-12-10", "rule_id": rule, "starts_on": "2026-11-30" }));
    assert!(matches!(s.delete("deadline_rule", &rule), Err(Error::InUse { .. })));
    s.delete("matter", &m).unwrap();
    assert!(s.agenda("2026-01-01", "2027-12-31", "2026-11-29").unwrap().is_empty());
    s.delete("deadline_rule", &rule).unwrap(); // no live deadline uses it any more
}
