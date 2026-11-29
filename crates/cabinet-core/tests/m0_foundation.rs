//! M0 acceptance tests: encryption at rest, vault unlock/recovery, migrations, audit chain.

use cabinet_core::{audit, create, db, recover, unlock, DataDir, Error, KdfParams, VaultStatus};
use rusqlite::Connection;

const PW: &str = "correct horse battery";

fn setup() -> (tempfile::TempDir, DataDir) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = DataDir::new(tmp.path().join("data"));
    (tmp, dir)
}

#[test]
fn first_run_creates_an_encrypted_database() {
    let (_t, dir) = setup();
    assert_eq!(dir.status(), VaultStatus::NotCreated);
    let (session, recovery) = create(&dir, PW, "Office PC", "Me Abache", KdfParams::TEST).unwrap();
    assert_eq!(dir.status(), VaultStatus::Locked);
    assert!(!recovery.as_str().is_empty());
    drop(session);

    // The file must not look like plain SQLite.
    let bytes = std::fs::read(dir.db_path()).unwrap();
    assert!(!bytes.starts_with(b"SQLite format 3"), "database header is in clear");

    // Opening it without a key must fail.
    let plain = Connection::open(dir.db_path()).unwrap();
    assert!(plain.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err());

    // Nothing readable about the device leaks into the file.
    assert!(!String::from_utf8_lossy(&bytes).contains("Office PC"));
}

#[test]
fn unlock_with_password_and_refuse_wrong_password() {
    let (_t, dir) = setup();
    let (s, _) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    let device = s.device_id.clone();
    drop(s);

    assert!(matches!(unlock(&dir, "wrong password!!"), Err(Error::WrongPassword)));
    let s = unlock(&dir, PW).unwrap();
    assert_eq!(s.device_id, device);
}

#[test]
fn weak_password_is_refused_and_nothing_is_created() {
    let (_t, dir) = setup();
    assert!(matches!(create(&dir, "short", "PC", "Me Abache", KdfParams::TEST), Err(Error::WeakPassword { .. })));
    assert_eq!(dir.status(), VaultStatus::NotCreated);
    assert!(!dir.db_path().exists());
}

#[test]
fn second_setup_in_same_folder_is_refused() {
    let (_t, dir) = setup();
    drop(create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap());
    assert!(matches!(create(&dir, PW, "PC", "Me Abache", KdfParams::TEST), Err(Error::VaultExists)));
}

#[test]
fn recovery_key_resets_the_password() {
    let (_t, dir) = setup();
    let (s, recovery) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    let key = recovery.as_str().to_string();
    drop(s);

    // Typed in lower case, without dashes, with spaces: still accepted.
    let typed = key.replace('-', " ").to_lowercase();
    let s = recover(&dir, &typed, "a brand new password").unwrap();
    drop(s);

    assert!(matches!(unlock(&dir, PW), Err(Error::WrongPassword)));
    unlock(&dir, "a brand new password").unwrap();
}

#[test]
fn bad_recovery_keys_are_refused() {
    let (_t, dir) = setup();
    let (s, recovery) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    drop(s);

    // A typo is caught by the check characters.
    let mut typo: Vec<char> = recovery.as_str().chars().collect();
    let i = typo.iter().position(|c| c.is_ascii_alphabetic()).unwrap();
    typo[i] = if typo[i] == 'A' { 'B' } else { 'A' };
    let typo: String = typo.into_iter().collect();
    assert!(matches!(recover(&dir, &typo, "a brand new password"), Err(Error::InvalidRecoveryKeyFormat)));
    assert!(matches!(recover(&dir, "not a key", "a brand new password"), Err(Error::InvalidRecoveryKeyFormat)));

    // A well-formed key from another vault is a wrong key, not a format error.
    let (_t2, other_dir) = setup();
    let (s2, other) = create(&other_dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    drop(s2);
    assert!(matches!(recover(&dir, other.as_str(), "a brand new password"), Err(Error::WrongRecoveryKey)));

    // The original password still works after failed attempts.
    unlock(&dir, PW).unwrap();
}

#[test]
fn change_password() {
    let (_t, dir) = setup();
    let (mut s, _) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    assert!(matches!(s.change_password("not the password", "another long password"), Err(Error::WrongPassword)));
    s.change_password(PW, "another long password").unwrap();
    drop(s);
    assert!(matches!(unlock(&dir, PW), Err(Error::WrongPassword)));
    unlock(&dir, "another long password").unwrap();
}

#[test]
fn migrations_are_idempotent() {
    let (_t, dir) = setup();
    let (mut s, _) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    assert_eq!(db::migrate(&mut s.conn).unwrap(), db::latest_version());
    assert_eq!(db::migrate(&mut s.conn).unwrap(), db::latest_version());
    let tables: i64 = s
        .conn
        .query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'audit_event'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(tables, 1);
}

#[test]
fn audit_log_is_chained_and_verifies() {
    let (_t, dir) = setup();
    let (s, _) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    s.audit("matter.viewed", Some(&serde_json::json!({ "b": 2, "a": 1 }))).unwrap();
    drop(s);
    let s = unlock(&dir, PW).unwrap(); // unlocking is itself audited

    let report = s.verify_audit().unwrap();
    assert!(report.ok, "{report:?}");
    assert_eq!(report.events, 3); // vault.created, matter.viewed, session.unlocked
    assert_eq!(report.devices, 1);
}

#[test]
fn audit_log_refuses_updates_and_deletes() {
    let (_t, dir) = setup();
    let (s, _) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    assert!(s.conn.execute("DELETE FROM audit_event", []).is_err());
    assert!(s.conn.execute("UPDATE audit_event SET actor = 'someone else'", []).is_err());
    // The one permitted update: the sync server stamping server_seq once.
    s.conn.execute("UPDATE audit_event SET server_seq = 1 WHERE device_seq = 1", []).unwrap();
    assert!(s.conn.execute("UPDATE audit_event SET server_seq = 2 WHERE device_seq = 1", []).is_err());
    assert!(s.verify_audit().unwrap().ok);
}

#[test]
fn tampering_is_detected() {
    let (_t, dir) = setup();
    let (s, _) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    for i in 0..5 {
        s.audit("document.opened", Some(&serde_json::json!({ "n": i }))).unwrap();
    }
    assert!(s.verify_audit().unwrap().ok);

    // Someone with the key bypasses the triggers and edits history.
    s.conn.execute_batch("DROP TRIGGER audit_event_no_update;").unwrap();
    s.conn.execute("UPDATE audit_event SET actor = 'intruder' WHERE device_seq = 3", []).unwrap();
    let report = s.verify_audit().unwrap();
    assert!(!report.ok);
    assert_eq!(report.problem.as_ref().unwrap().1, 3);

    // Recomputing that row's hash still breaks the link to the next one.
    let e: audit::AuditEvent = s
        .conn
        .query_row(
            "SELECT device_id, device_seq, at, actor, action, entity, entity_id, payload_hash, prev_hash, hash
             FROM audit_event WHERE device_seq = 3",
            [],
            |r| Ok(audit::AuditEvent {
                device_id: r.get(0)?, device_seq: r.get(1)?, at: r.get(2)?, actor: r.get(3)?,
                action: r.get(4)?, entity: r.get(5)?, entity_id: r.get(6)?, payload_hash: r.get(7)?,
                prev_hash: r.get(8)?, hash: r.get(9)?,
            }),
        )
        .unwrap();
    let rehashed = audit::compute_hash(&e);
    s.conn.execute("UPDATE audit_event SET hash = ?1 WHERE device_seq = 3", [&rehashed]).unwrap();
    let report = s.verify_audit().unwrap();
    assert!(!report.ok);
    assert_eq!(report.problem.unwrap().1, 4);

}

#[test]
fn deleting_an_event_is_detected() {
    let (_t, dir) = setup();
    let (s, _) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    for _ in 0..5 {
        s.audit("document.opened", None).unwrap();
    }
    s.conn.execute_batch("DROP TRIGGER audit_event_no_delete;").unwrap();
    s.conn.execute("DELETE FROM audit_event WHERE device_seq = 4", []).unwrap();
    let report = s.verify_audit().unwrap();
    assert!(!report.ok);
    assert_eq!(report.problem.unwrap().1, 5); // seq 5 found where 4 was expected
}

/// Known limit, documented in ADR-0003: cutting off the newest events of a chain cannot
/// be detected from the local copy alone. The server's copy of the chain (M9) detects it.
#[test]
fn truncating_the_tail_needs_the_server_copy_to_detect() {
    let (_t, dir) = setup();
    let (s, _) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    for _ in 0..3 {
        s.audit("document.opened", None).unwrap();
    }
    s.conn.execute_batch("DROP TRIGGER audit_event_no_delete;").unwrap();
    s.conn.execute("DELETE FROM audit_event WHERE device_seq >= 3", []).unwrap();
    assert!(s.verify_audit().unwrap().ok);
}

#[test]
fn payload_hash_ignores_key_order() {
    let a = serde_json::json!({ "x": 1, "y": { "b": 2, "a": 1 } });
    let b = serde_json::json!({ "y": { "a": 1, "b": 2 }, "x": 1 });
    assert_eq!(audit::canonical_json(&a), audit::canonical_json(&b));
}

#[test]
fn vault_belongs_to_its_database() {
    let (_t, dir_a) = setup();
    let (_t2, dir_b) = setup();
    drop(create(&dir_a, PW, "A", "Me Abache", KdfParams::TEST).unwrap());
    drop(create(&dir_b, PW, "B", "Me Abache", KdfParams::TEST).unwrap());
    // Swap in vault B next to database A: the key is wrong for this database.
    std::fs::copy(dir_b.vault_path(), dir_a.vault_path()).unwrap();
    assert!(matches!(unlock(&dir_a, PW), Err(Error::DatabaseKeyMismatch)));
}
