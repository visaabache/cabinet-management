//! P2: offline licence — trial, activation, grace, read-only, tampering.

use cabinet_core::license::{self, License, Status, GRACE_DAYS, TRIAL_DAYS};
use cabinet_core::{audit, create, DataDir, Error, KdfParams, Session};
use ed25519_dalek::SigningKey;
use serde_json::json;

const PW: &str = "correct horse battery";
const DAY: i64 = 86_400_000;

fn open() -> (tempfile::TempDir, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = DataDir::new(tmp.path().join("data"));
    let (s, _) = create(&dir, PW, "PC", "Me", KdfParams::TEST).unwrap();
    (tmp, s)
}

fn vendor() -> (SigningKey, String) {
    let key = SigningKey::generate(&mut rand::rngs::OsRng);
    let public = hex::encode(key.verifying_key().to_bytes());
    (key, public)
}

fn lic(expires: &str) -> License {
    License { id: "L-0001".into(), licensee: "Cabinet Test".into(), seats: 4, edition: "firm".into(), issued: "2026-11-01".into(), expires: expires.into() }
}

fn date_in(days: i64) -> String {
    // YYYY-MM-DD for today + days (UTC), by searching day numbers.
    let target = cabinet_core::now_ms().div_euclid(DAY) + days;
    let mut y = 1970 + target / 366;
    loop {
        for m in 1..=12 {
            for d in 1..=31 {
                let s = format!("{y:04}-{m:02}-{d:02}");
                if license::day_number(&s) == Some(target) && license::day_number(&s).is_some() {
                    return s;
                }
            }
        }
        y += 1;
    }
}

fn age_install(s: &Session, days: i64) {
    s.conn.execute("UPDATE device SET created_at = created_at - ?1", [days * DAY]).unwrap();
}

fn try_write(s: &mut Session) -> cabinet_core::Result<()> {
    s.create("contact", json!({ "name_ar": "x" }).as_object().unwrap()).map(|_| ())
}

#[test]
fn new_installation_starts_a_30_day_trial() {
    let (_t, mut s) = open();
    assert_eq!(s.license_status().unwrap(), Status::Trial { days_left: TRIAL_DAYS });
    try_write(&mut s).unwrap();
}

#[test]
fn after_the_trial_everything_is_read_only_but_readable() {
    let (_t, mut s) = open();
    try_write(&mut s).unwrap();
    age_install(&s, TRIAL_DAYS);
    assert_eq!(s.license_status().unwrap(), Status::Expired { license: None });
    assert!(matches!(try_write(&mut s), Err(Error::ReadOnly)));
    let id = s.list("contact", &Default::default()).unwrap()[0]["id"].as_str().unwrap().to_string();
    assert!(matches!(s.update("contact", &id, json!({ "city": "y" }).as_object().unwrap()), Err(Error::ReadOnly)));
    assert!(matches!(s.delete("contact", &id), Err(Error::ReadOnly)));
    assert!(matches!(s.set_firm_profile("x", None), Err(Error::ReadOnly)));
    // Reading still works.
    assert_eq!(s.list("contact", &Default::default()).unwrap().len(), 1);
    assert!(s.get("contact", &id).unwrap().is_some());
    assert!(!s.activity(&Default::default()).unwrap().is_empty());
}

#[test]
fn a_valid_licence_unlocks_writing_and_shows_its_details() {
    let (_t, mut s) = open();
    age_install(&s, TRIAL_DAYS + 5);
    let (key, public) = vendor();
    let text = license::sign(&lic(&date_in(100)), &key);
    match s.activate_license_with_key(&text, &public).unwrap() {
        Status::Active { license, days_left } => {
            assert_eq!(license.licensee, "Cabinet Test");
            assert_eq!(license.seats, 4);
            assert_eq!(days_left, 100);
        }
        other => panic!("expected active, got {other:?}"),
    }
    try_write(&mut s).unwrap();
    let last: String = s.conn.query_row("SELECT action FROM audit_event ORDER BY device_seq DESC LIMIT 1", [], |r| r.get(0)).unwrap();
    assert_eq!(last, "contact.create");
    assert!(s.activity(&Default::default()).unwrap().iter().any(|e| e.action == "license.activated"));
}

#[test]
fn an_expired_licence_has_a_grace_period_then_read_only() {
    let (_t, mut s) = open();
    age_install(&s, 400);
    let (key, public) = vendor();
    let status = s.activate_license_with_key(&license::sign(&lic(&date_in(-3)), &key), &public).unwrap();
    assert!(matches!(status, Status::Grace { days_left, .. } if days_left == GRACE_DAYS - 3));
    try_write(&mut s).unwrap();

    let status = s.activate_license_with_key(&license::sign(&lic(&date_in(-(GRACE_DAYS + 1))), &key), &public).unwrap();
    assert!(matches!(status, Status::Expired { license: Some(_) }));
    assert!(matches!(try_write(&mut s), Err(Error::ReadOnly)));

    // Renewing works while read-only.
    let status = s.activate_license_with_key(&license::sign(&lic(&date_in(365)), &key), &public).unwrap();
    assert!(matches!(status, Status::Active { .. }));
    try_write(&mut s).unwrap();
}

#[test]
fn forged_or_damaged_licences_are_refused() {
    let (_t, mut s) = open();
    let (key, public) = vendor();
    let (other_key, _) = vendor();
    let code = |r: cabinet_core::Result<Status>| match r { Err(Error::Validation { code, .. }) => code, other => panic!("{other:?}") };

    // Signed by someone else.
    assert_eq!(code(s.activate_license_with_key(&license::sign(&lic("2099-01-01"), &other_key), &public)), "license_signature");
    // Payload edited after signing (more seats, later expiry).
    let good = license::sign(&lic("2027-01-01"), &key);
    let (head, sig) = good.rsplit_once('.').unwrap();
    let mut forged = lic("2099-12-31");
    forged.seats = 99;
    let forged_payload = data_encoding::BASE64URL_NOPAD.encode(&serde_json::to_vec(&forged).unwrap());
    let tampered = format!("MIZAN-1.{forged_payload}.{sig}");
    assert_ne!(head, format!("MIZAN-1.{forged_payload}"));
    assert_eq!(code(s.activate_license_with_key(&tampered, &public)), "license_signature");
    // Not a licence at all.
    assert_eq!(code(s.activate_license_with_key("hello", &public)), "invalid_license");
    // Real activation checks against the vendor's built-in key: a licence signed by
    // anyone else is refused.
    match license::VENDOR_PUBLIC_KEY {
        None => assert_eq!(code(s.activate_license(&good)), "no_vendor_key"),
        Some(_) => assert_eq!(code(s.activate_license(&good)), "license_signature"),
    }
    // None of this changed the status.
    assert!(matches!(s.license_status().unwrap(), Status::Trial { .. }));
}

#[test]
fn a_licence_edited_inside_the_database_is_not_trusted() {
    let (_t, mut s) = open();
    age_install(&s, TRIAL_DAYS + 1);
    let (key, public) = vendor();
    s.activate_license_with_key(&license::sign(&lic(&date_in(30)), &key), &public).unwrap();
    // Someone with the database password rewrites the stored licence.
    let mut forged = lic("2099-12-31");
    forged.seats = 50;
    let fake = format!("MIZAN-1.{}.{}", data_encoding::BASE64URL_NOPAD.encode(&serde_json::to_vec(&forged).unwrap()), "A".repeat(86));
    s.conn.execute("UPDATE app_meta SET value = ?1 WHERE key = 'license'", [&fake]).unwrap();
    assert_eq!(s.license_status().unwrap(), Status::Expired { license: None });
    assert!(matches!(try_write(&mut s), Err(Error::ReadOnly)));
}

#[test]
fn turning_the_clock_back_is_detected() {
    let (_t, mut s) = open();
    // Something was recorded ten days in the future of the current clock, i.e. the clock
    // has since been set back by ten days.
    audit::append(&s.conn, &s.device_id.clone(), cabinet_core::now_ms() + 10 * DAY, audit::NewEvent {
        actor: "x", action: "test.future", entity: None, entity_id: None, payload: None,
    }).unwrap();
    assert_eq!(s.license_status().unwrap(), Status::ClockProblem);
    assert!(matches!(try_write(&mut s), Err(Error::ReadOnly)));
    // A small difference (time zones, a slow clock) is tolerated.
    let now = cabinet_core::now_ms();
    assert!(matches!(s.license_status_at(now + 9 * DAY).unwrap(), Status::Trial { .. }));
}
