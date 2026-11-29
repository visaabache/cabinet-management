//! P1: firm profile (name and logo) for the Mizan product.

use cabinet_core::{create, unlock, DataDir, Error, KdfParams, MAX_LOGO_BYTES};

const PW: &str = "correct horse battery";
const PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

#[test]
fn firm_profile_is_saved_encrypted_and_audited() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = DataDir::new(tmp.path().join("data"));
    let (mut s, _) = create(&dir, PW, "PC", "Me Abache", KdfParams::TEST).unwrap();
    assert_eq!(s.firm_profile().unwrap().name, "");

    let p = s.set_firm_profile("  مكتب عباش وصديق للمحاماة ", Some(PNG)).unwrap();
    assert_eq!(p.name, "مكتب عباش وصديق للمحاماة");
    assert_eq!(p.logo.as_deref(), Some(PNG));
    let last: String = s.conn.query_row("SELECT action FROM audit_event ORDER BY device_seq DESC LIMIT 1", [], |r| r.get(0)).unwrap();
    assert_eq!(last, "firm.profile_updated");

    // Removing the logo keeps the name.
    assert_eq!(s.set_firm_profile("Cabinet Test", None).unwrap().logo, None);
    drop(s);
    let s = unlock(&dir, PW).unwrap();
    assert_eq!(s.firm_profile().unwrap().name, "Cabinet Test");
    assert!(s.verify_audit().unwrap().ok);
}

#[test]
fn firm_profile_rejects_bad_input() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = DataDir::new(tmp.path().join("data"));
    let (mut s, _) = create(&dir, PW, "PC", "Me", KdfParams::TEST).unwrap();
    let code = |r: cabinet_core::Result<_>| match r { Err(Error::Validation { code, .. }) => code, _ => "ok" };
    assert_eq!(code(s.set_firm_profile("   ", None)), "required");
    assert_eq!(code(s.set_firm_profile(&"x".repeat(121), None)), "too_long");
    assert_eq!(code(s.set_firm_profile("Firm", Some("data:image/svg+xml;base64,PHN2Zz4="))), "invalid", "SVG can carry scripts");
    assert_eq!(code(s.set_firm_profile("Firm", Some("https://example.com/logo.png"))), "invalid");
    let big = format!("data:image/png;base64,{}", "A".repeat(MAX_LOGO_BYTES));
    assert_eq!(code(s.set_firm_profile("Firm", Some(&big))), "too_long");
}
