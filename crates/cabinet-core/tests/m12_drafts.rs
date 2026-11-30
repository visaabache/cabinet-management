//! M12: drafts (pleadings written in Mizan), Word export, filing in the matter.

use cabinet_core::entities::ListQuery;
use cabinet_core::{create, DataDir, KdfParams, Session};
use serde_json::{json, Map, Value};

fn open(tmp: &tempfile::TempDir) -> (Session, String) {
    let dir = DataDir::new(tmp.path().join("data"));
    let (mut s, _) = create(&dir, "correct horse battery", "PC", "Me", KdfParams::TEST).unwrap();
    let m = s.create("matter", json!({ "title": "العلمي ضد شركة أطلس" }).as_object().unwrap()).unwrap()["id"].as_str().unwrap().to_string();
    (s, m)
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn body() -> String {
    json!({ "v": 1, "blocks": [
        { "k": "h1", "a": "center", "r": [{ "t": "مقال افتتاحي" }] },
        { "k": "p", "a": "justify", "r": [{ "t": "لفائدة: ", "b": true }, { "t": "السيد محمد العلمي & شركاؤه <ش.م>" }] },
        { "k": "h2", "a": "start", "r": [{ "t": "في الوقائع" }] },
        { "k": "p", "a": "justify", "r": [{ "t": "سطر أول\nسطر ثان" }] },
    ]}).to_string()
}

#[test]
fn a_draft_is_saved_searched_and_exported_to_word() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut s, m) = open(&tmp);
    let d = s.create("draft", &obj(json!({ "matter_id": m, "title": "مقال افتتاحي", "template": "opening", "body": body() }))).unwrap();
    assert_eq!((d["lang"].as_str(), d["status"].as_str(), d["matter_title"].as_str()), (Some("ar"), Some("draft"), Some("العلمي ضد شركة أطلس")));

    // The body's text is searchable, not only the title.
    let found = s.list("draft", &ListQuery { search: Some("الوقائع".into()), ..Default::default() }).unwrap();
    assert_eq!(found.len(), 1);

    let (name, bytes) = s.draft_docx(d["id"].as_str().unwrap()).unwrap();
    assert_eq!(name, "مقال افتتاحي.docx");
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    let text = String::from_utf8_lossy(&bytes);
    for part in ["[Content_Types].xml", "word/document.xml", "word/styles.xml", "word/footer1.xml"] {
        assert!(text.contains(part), "{part}");
    }
    assert!(text.contains("&amp; شركاؤه &lt;ش.م&gt;"));
    assert!(text.contains("<w:bidi/>") && text.contains(">سطر ثان<"));
}

#[test]
fn bodies_that_are_not_drafts_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut s, m) = open(&tmp);
    for bad in [r#"{"v":1,"blocks":[{"k":"img","r":[]}]}"#, r#"{"html":"<script>x</script>"}"#, "not json"] {
        let err = s.create("draft", &obj(json!({ "matter_id": m, "title": "x", "body": bad }))).unwrap_err();
        assert!(matches!(err, cabinet_core::Error::Validation { .. }), "{bad}: {err:?}");
    }
    let d = s.create("draft", &obj(json!({ "matter_id": m, "title": "x", "body": body() }))).unwrap();
    assert!(s.update("draft", d["id"].as_str().unwrap(), &obj(json!({ "body": "{\"v\":1}" }))).is_err());
}

#[test]
fn filing_twice_adds_a_version_to_the_same_document() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut s, m) = open(&tmp);
    let d = s.create("draft", &obj(json!({ "matter_id": m, "title": "مذكرة جوابية", "body": body() }))).unwrap();
    let id = d["id"].as_str().unwrap();
    let doc = s.file_draft(id, "مذكرة جوابية.pdf", b"%PDF-1.7 one").unwrap();
    assert_eq!((doc["kind"].as_str(), doc["matter_id"].as_str()), (Some("pleading"), Some(m.as_str())));
    let doc2 = s.file_draft(id, "مذكرة جوابية.pdf", b"%PDF-1.7 two").unwrap();
    assert_eq!(doc2["id"], doc["id"]);
    assert_eq!(doc2["current_version"], 2);
    let (_, bytes) = s.document_content(doc["id"].as_str().unwrap(), None).unwrap().unwrap();
    assert_eq!(bytes, b"%PDF-1.7 two");
    assert_eq!(s.get("draft", id).unwrap().unwrap()["document_id"], doc["id"]);

    // A draft without a matter cannot be filed.
    let loose = s.create("draft", &obj(json!({ "title": "إنذار", "lang": "fr", "body": body() }))).unwrap();
    assert!(s.file_draft(loose["id"].as_str().unwrap(), "x.pdf", b"%PDF").is_err());
}

#[test]
fn deleting_the_matter_removes_its_drafts() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut s, m) = open(&tmp);
    s.create("draft", &obj(json!({ "matter_id": m, "title": "x", "body": body() }))).unwrap();
    s.delete("matter", &m).unwrap();
    assert!(s.list("draft", &ListQuery::default()).unwrap().is_empty());
}

/// Writes a sample Word file for a visual check: MIZAN_SAMPLE_DOCX=out.docx cargo test -- --ignored
#[test]
#[ignore]
fn write_sample_docx() {
    let Ok(out) = std::env::var("MIZAN_SAMPLE_DOCX") else { return };
    let body = cabinet_core::drafts::parse(&body()).unwrap();
    std::fs::write(out, cabinet_core::drafts::to_docx(&body, "عينة", true)).unwrap();
}
