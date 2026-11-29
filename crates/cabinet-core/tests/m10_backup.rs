//! M10: backups and restore.

use cabinet_core::{backup, create, recover, restore_backup, unlock, DataDir, Error, KdfParams, Session};
use serde_json::json;

const PW: &str = "correct horse battery";
const DAY: i64 = 86_400_000;

fn open(tmp: &tempfile::TempDir) -> (DataDir, Session, String) {
    let dir = DataDir::new(tmp.path().join("app").join("data"));
    let (mut s, rk) = create(&dir, PW, "Office PC", "Me", KdfParams::TEST).unwrap();
    s.create("contact", json!({ "name_latin": "Karim Secretclient", "is_client": true }).as_object().unwrap()).unwrap();
    (dir, s, rk.as_str().to_string())
}

fn code<T: std::fmt::Debug>(r: cabinet_core::Result<T>) -> String {
    match r {
        Err(Error::Validation { field, code }) => format!("{field}:{code}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_backup_restores_on_a_new_computer() {
    let tmp = tempfile::tempdir().unwrap();
    let (_dir, mut s, _) = open(&tmp);
    let usb = tmp.path().join("usb");
    let info = s.backup_now(Some(usb.to_str().unwrap())).unwrap();
    assert!(info.file_name.ends_with(".mizanbak"));
    // The file is encrypted: the client's name is not in it.
    let bytes = std::fs::read(&info.path).unwrap();
    assert!(!bytes.windows(12).any(|w| w == b"Secretclient"));
    // The backup is recorded in the activity log (after the snapshot, so not inside it).
    assert!(s.activity(&Default::default()).unwrap().iter().any(|e| e.action == "backup.created"));
    drop(s);

    let new_pc = DataDir::new(tmp.path().join("other-pc").join("data"));
    assert_eq!(restore_backup(&new_pc, info.path.as_ref(), PW).unwrap(), None);
    let s = unlock(&new_pc, PW).unwrap();
    let c = s.list("contact", &Default::default()).unwrap();
    assert_eq!(c[0]["name_latin"], "Karim Secretclient");
    assert!(s.verify_audit().unwrap().ok);
}

#[test]
fn restoring_over_existing_data_keeps_it_aside() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, mut s, _) = open(&tmp);
    let usb = tmp.path().join("usb");
    let info = s.backup_now(Some(usb.to_str().unwrap())).unwrap();
    s.create("contact", json!({ "name_latin": "Added after backup" }).as_object().unwrap()).unwrap();
    drop(s);

    let aside = restore_backup(&dir, info.path.as_ref(), PW).unwrap().expect("old data set aside");
    assert!(aside.join("cabinet.db").exists() && aside.join("vault.json").exists());
    let s = unlock(&dir, PW).unwrap();
    assert_eq!(s.list("contact", &Default::default()).unwrap().len(), 1); // as at backup time
    // The set-aside folder is a complete installation that still opens.
    let old = unlock(&DataDir::new(&aside), PW).unwrap();
    assert_eq!(old.list("contact", &Default::default()).unwrap().len(), 2);
}

#[test]
fn wrong_password_or_damaged_files_change_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, mut s, _) = open(&tmp);
    let usb = tmp.path().join("usb");
    let info = s.backup_now(Some(usb.to_str().unwrap())).unwrap();
    drop(s);
    assert!(matches!(restore_backup(&dir, info.path.as_ref(), "wrong password!!"), Err(Error::WrongPassword)));

    let mut bytes = std::fs::read(&info.path).unwrap();
    let n = bytes.len();
    bytes[n - 100] ^= 0xFF;
    let broken = tmp.path().join("broken.mizanbak");
    std::fs::write(&broken, &bytes).unwrap();
    assert_eq!(code(restore_backup(&dir, &broken, PW)), "backup:damaged");
    let notes = tmp.path().join("notes.mizanbak");
    std::fs::write(&notes, b"hello").unwrap();
    assert_eq!(code(restore_backup(&dir, &notes, PW)), "backup:not_backup");
    // Nothing was set aside or replaced.
    let parent = tmp.path().join("app");
    assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 1);
    unlock(&dir, PW).unwrap();
}

#[test]
fn forgotten_password_restore_then_recovery_key() {
    let tmp = tempfile::tempdir().unwrap();
    let (_dir, mut s, rk) = open(&tmp);
    let info = s.backup_now(Some(tmp.path().join("usb").to_str().unwrap())).unwrap();
    drop(s);
    // Restoring needs the backup's password; without it, the vault inside still has
    // the recovery key: restore with the password if known, else recover after.
    let new_pc = DataDir::new(tmp.path().join("pc2"));
    restore_backup(&new_pc, info.path.as_ref(), PW).unwrap();
    let s = recover(&new_pc, &rk, "a brand new password").unwrap();
    assert_eq!(s.list("contact", &Default::default()).unwrap().len(), 1);
}

#[test]
fn old_backups_are_pruned_and_other_files_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let (_dir, mut s, _) = open(&tmp);
    let usb = tmp.path().join("usb");
    std::fs::create_dir_all(&usb).unwrap();
    std::fs::write(usb.join("my-notes.txt"), b"x").unwrap();
    std::fs::write(usb.join("Mizan-2020-01-01_000000000-otherdb0.mizanbak"), b"x").unwrap();
    s.set_backup_settings(Some(usb.to_str().unwrap()), 3, true).unwrap();
    for _ in 0..5 {
        s.backup_now(None).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let names: Vec<String> = std::fs::read_dir(&usb).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert_eq!(names.iter().filter(|n| n.ends_with(".mizanbak")).count(), 4, "{names:?}"); // 3 ours + other db
    assert!(names.contains(&"my-notes.txt".to_string()));
    assert!(!names.iter().any(|n| n.contains("partial")));
}

#[test]
fn automatic_backups_run_once_a_day_even_when_read_only() {
    let tmp = tempfile::tempdir().unwrap();
    let (_dir, mut s, _) = open(&tmp);
    assert!(!s.backup_settings().unwrap().due); // no folder chosen yet
    assert!(s.auto_backup_if_due().unwrap().is_none());
    let usb = tmp.path().join("usb");
    s.set_backup_settings(Some(usb.to_str().unwrap()), 14, true).unwrap();
    assert!(s.backup_settings().unwrap().due);
    // Trial over: changes are refused but backups still run.
    s.conn.execute("UPDATE device SET created_at = created_at - ?1", [40 * DAY]).unwrap();
    assert!(s.create("contact", json!({ "name_ar": "x" }).as_object().unwrap()).is_err());
    assert!(s.auto_backup_if_due().unwrap().is_some());
    assert!(s.auto_backup_if_due().unwrap().is_none()); // not due again today
    s.conn.execute("UPDATE app_meta SET value = value - ?1 WHERE key = 'backup_last_at'", [DAY]).unwrap();
    assert!(s.auto_backup_if_due().unwrap().is_some());
}

#[test]
fn backups_can_be_checked_and_settings_validated() {
    let tmp = tempfile::tempdir().unwrap();
    let (_dir, mut s, _) = open(&tmp);
    let info = s.backup_now(Some(tmp.path().join("usb").to_str().unwrap())).unwrap();
    let m = s.verify_backup(&info.path).unwrap();
    assert_eq!((m.device_name.as_str(), m.format), ("Office PC", 1));
    assert_eq!(backup::inspect(info.path.as_ref()).unwrap(), m);

    let tmp2 = tempfile::tempdir().unwrap();
    let (_d2, mut other, _) = open(&tmp2);
    let foreign = other.backup_now(Some(tmp2.path().join("usb").to_str().unwrap())).unwrap();
    assert_eq!(code(s.verify_backup(&foreign.path)), "backup:other_database");
    assert_eq!(code(s.set_backup_settings(Some("relative/folder"), 5, true)), "backup_dir:invalid");
    assert_eq!(code(s.set_backup_settings(None, 0, true)), "backup_keep:out_of_range");
    assert_eq!(code(s.backup_now(None)), "backup_dir:required");
}
