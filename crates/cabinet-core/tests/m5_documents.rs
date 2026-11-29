//! M5: documents, their versions, encryption at rest, backups.

use cabinet_core::{create, restore_backup, unlock, DataDir, Error, KdfParams, Session};
use serde_json::json;

const PW: &str = "correct horse battery";
const PDF: &[u8] = b"%PDF-1.4 jugement du tribunal de premiere instance de Rabat";

fn open(tmp: &tempfile::TempDir) -> (DataDir, Session, String) {
    let dir = DataDir::new(tmp.path().join("data"));
    let (mut s, _) = create(&dir, PW, "PC", "Me", KdfParams::TEST).unwrap();
    let m = s.create("matter", json!({ "title": "Dossier A" }).as_object().unwrap()).unwrap()["id"].as_str().unwrap().to_string();
    (dir, s, m)
}

#[test]
fn a_document_is_stored_encrypted_and_reads_back() {
    let tmp = tempfile::tempdir().unwrap();
    let (_d, mut s, m) = open(&tmp);
    let doc = s.add_document(&m, "", "judgment", Some("2026-11-20"), "C:\\scans\\حكم ابتدائي.pdf", PDF).unwrap();
    assert_eq!((doc["title"].as_str(), doc["file_name"].as_str(), doc["mime"].as_str()), (Some("حكم ابتدائي"), Some("حكم ابتدائي.pdf"), Some("application/pdf")));
    assert_eq!(doc["matter_title"], "Dossier A");
    let (name, bytes) = s.document_content(doc["id"].as_str().unwrap(), None).unwrap().unwrap();
    assert_eq!((name.as_str(), bytes.as_slice()), ("حكم ابتدائي.pdf", PDF));
    // Nothing readable on disk.
    for entry in walk(&s.files_dir()) {
        let raw = std::fs::read(entry).unwrap();
        assert!(!raw.windows(8).any(|w| w == b"jugement"));
    }
    // Searchable by title and file name.
    let found = s.list("document", &cabinet_core::entities::ListQuery { search: Some("حكم".into()), ..Default::default() }).unwrap();
    assert_eq!(found.len(), 1);
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() { out.extend(walk(&p)); } else { out.push(p); }
    }
    out
}

#[test]
fn new_versions_keep_the_old_ones() {
    let tmp = tempfile::tempdir().unwrap();
    let (_d, mut s, m) = open(&tmp);
    let doc = s.add_document(&m, "Mémoire", "pleading", None, "memoire.docx", b"v1").unwrap();
    let id = doc["id"].as_str().unwrap();
    let updated = s.add_document_version(id, "memoire-final.docx", b"v2 final", Some("après relecture")).unwrap();
    assert_eq!((updated["current_version"].as_i64(), updated["file_name"].as_str()), (Some(2), Some("memoire-final.docx")));
    assert_eq!(s.document_content(id, None).unwrap().unwrap().1, b"v2 final");
    let versions = s.list("document_version", &cabinet_core::entities::ListQuery { filter: Some(("document_id".into(), json!(id))), ..Default::default() }).unwrap();
    assert_eq!(versions.len(), 2);
    let v1 = versions.iter().find(|v| v["version_no"] == 1).unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(s.document_content(id, Some(&v1)).unwrap().unwrap().1, b"v1");
    // The same content uploaded twice is stored once.
    s.add_document(&m, "copy", "other", None, "again.docx", b"v1").unwrap();
    assert_eq!(walk(&s.files_dir()).len(), 2);
}

#[test]
fn file_records_cannot_be_forged_or_edited_directly() {
    let tmp = tempfile::tempdir().unwrap();
    let (_d, mut s, m) = open(&tmp);
    let doc = s.add_document(&m, "A", "other", None, "a.pdf", PDF).unwrap();
    let id = doc["id"].as_str().unwrap();
    let protected = |r: cabinet_core::Result<serde_json::Map<String, serde_json::Value>>| matches!(r, Err(Error::Validation { code: "protected", .. }));
    assert!(protected(s.create("document", json!({ "matter_id": m, "title": "x", "file_name": "x", "sha256": "00" }).as_object().unwrap())));
    assert!(protected(s.update("document", id, json!({ "sha256": "0".repeat(64) }).as_object().unwrap())));
    // The description can be edited.
    s.update("document", id, json!({ "title": "Jugement", "kind": "judgment" }).as_object().unwrap()).unwrap();
    let code = |r: cabinet_core::Result<serde_json::Map<String, serde_json::Value>>| match r { Err(Error::Validation { code, .. }) => code, o => panic!("{o:?}") };
    assert_eq!(code(s.add_document(&m, "e", "other", None, "e.pdf", b"")), "empty");
    assert_eq!(code(s.add_document(&m, "k", "nonsense", None, "k.pdf", b"x")), "invalid_choice");
}

#[test]
fn deleting_the_matter_removes_its_documents() {
    let tmp = tempfile::tempdir().unwrap();
    let (_d, mut s, m) = open(&tmp);
    let doc = s.add_document(&m, "A", "other", None, "a.pdf", PDF).unwrap();
    s.delete("matter", &m).unwrap();
    assert!(s.get("document", doc["id"].as_str().unwrap()).unwrap().is_none());
    assert!(s.referenced_blobs().unwrap().is_empty());
}

#[test]
fn documents_travel_inside_backups() {
    let tmp = tempfile::tempdir().unwrap();
    let (_d, mut s, m) = open(&tmp);
    let doc = s.add_document(&m, "A", "evidence", None, "photo.jpg", b"\xff\xd8 a photo of the contract").unwrap();
    let info = s.backup_now(Some(tmp.path().join("usb").to_str().unwrap())).unwrap();
    let manifest = s.verify_backup(&info.path).unwrap();
    assert_eq!(manifest.blobs.len(), 1);
    drop(s);

    let other = DataDir::new(tmp.path().join("new-pc").join("data"));
    restore_backup(&other, info.path.as_ref(), PW).unwrap();
    let s2 = unlock(&other, PW).unwrap();
    let (_, bytes) = s2.document_content(doc["id"].as_str().unwrap(), None).unwrap().unwrap();
    assert_eq!(bytes, b"\xff\xd8 a photo of the contract");
}
