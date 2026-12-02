//! M3: fees, payments, court and office expenses.

use cabinet_core::{create, DataDir, KdfParams, Session};
use serde_json::{json, Map, Value};

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn open(tmp: &tempfile::TempDir) -> (Session, String) {
    let dir = DataDir::new(tmp.path().join("data"));
    let (mut s, _) = create(&dir, "correct horse battery", "PC", "Me", KdfParams::TEST).unwrap();
    let c = s.create("contact", &obj(json!({ "name_ar": "محمد العلمي", "is_client": true }))).unwrap();
    let m = s.create("matter", &obj(json!({ "title": "العلمي ضد أطلس", "client_id": c["id"], "lead_lawyer": "ذ. سلمى بنعلي" }))).unwrap();
    (s, m["id"].as_str().unwrap().to_string())
}

#[test]
fn a_matter_account_adds_fees_and_billable_expenses_minus_payments() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut s, m) = open(&tmp);
    s.create("fee", &obj(json!({ "matter_id": m, "label": "المرحلة الابتدائية", "money": 1_000_000 }))).unwrap(); // 10,000.00
    s.create("fee", &obj(json!({ "matter_id": m, "label": "الاستئناف", "money": 500_000 }))).unwrap();
    s.create("court_expense", &obj(json!({ "matter_id": m, "kind": "filing", "money": 45_000, "spent_on": "2026-11-02" }))).unwrap();
    s.create("court_expense", &obj(json!({ "matter_id": m, "kind": "notification", "money": 15_000, "spent_on": "2026-11-10", "billable": false }))).unwrap();
    s.create("fee_payment", &obj(json!({ "matter_id": m, "money": 600_000, "paid_on": "2026-11-05", "method": "cheque" }))).unwrap();
    let a = s.matter_account(&m).unwrap();
    assert_eq!((a.fees, a.expenses, a.billable, a.paid, a.remaining), (1_500_000, 60_000, 45_000, 600_000, 945_000));

    // A deleted payment no longer counts.
    let p = s.create("fee_payment", &obj(json!({ "matter_id": m, "money": 100_000, "paid_on": "2026-11-20" }))).unwrap();
    assert_eq!(s.matter_account(&m).unwrap().remaining, 845_000);
    s.delete("fee_payment", p["id"].as_str().unwrap()).unwrap();
    assert_eq!(s.matter_account(&m).unwrap().remaining, 945_000);
}

#[test]
fn amounts_are_whole_centimes_never_negative() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut s, m) = open(&tmp);
    for bad in [json!(-1), json!("abc"), json!(20_000_000_000i64)] {
        assert!(s.create("fee_payment", &obj(json!({ "matter_id": m, "money": bad, "paid_on": "2026-11-05" }))).is_err(), "{bad}");
    }
    assert!(s.create("fee_payment", &obj(json!({ "matter_id": m, "money": 0, "paid_on": "2026-11-05" }))).is_ok());
}

#[test]
fn the_overview_counts_the_period_and_lists_what_is_owed() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut s, m) = open(&tmp);
    s.create("fee", &obj(json!({ "matter_id": m, "label": "أتعاب", "money": 800_000 }))).unwrap();
    s.create("fee_payment", &obj(json!({ "matter_id": m, "money": 300_000, "paid_on": "2026-10-15" }))).unwrap();
    s.create("fee_payment", &obj(json!({ "matter_id": m, "money": 200_000, "paid_on": "2026-11-15" }))).unwrap();
    s.create("office_expense", &obj(json!({ "kind": "rent", "money": 400_000, "spent_on": "2026-11-01" }))).unwrap();
    s.create("office_expense", &obj(json!({ "kind": "secretary", "money": 350_000, "spent_on": "2026-11-30" }))).unwrap();
    s.create("office_expense", &obj(json!({ "kind": "utilities", "money": 60_000, "spent_on": "2026-12-01" }))).unwrap();
    s.create("court_expense", &obj(json!({ "matter_id": m, "kind": "expertise", "money": 150_000, "spent_on": "2026-11-20" }))).unwrap();

    let o = s.finance_overview("2026-11-01", "2026-11-30").unwrap();
    assert_eq!((o.received, o.office, o.court), (200_000, 750_000, 150_000));
    assert_eq!(o.office_by_kind, vec![("rent".to_string(), 400_000), ("secretary".to_string(), 350_000)]);
    assert_eq!(o.months.len(), 1);
    // Owed regardless of the period: 8,000 + 1,500 - 5,000.
    assert_eq!(o.outstanding.len(), 1);
    assert_eq!(o.outstanding[0].account.remaining, 450_000);
    assert_eq!((o.outstanding[0].client_name.as_deref(), o.outstanding[0].lead_lawyer.as_deref()), (Some("محمد العلمي"), Some("ذ. سلمى بنعلي")));
    assert_eq!(o.owed, 450_000);

    let year = s.finance_overview("2026-01-01", "2026-12-31").unwrap();
    assert_eq!(year.months.iter().map(|m| m.month.as_str()).collect::<Vec<_>>(), ["2026-10", "2026-11", "2026-12"]);
}

#[test]
fn deleting_a_matter_removes_its_money_rows() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut s, m) = open(&tmp);
    s.create("fee", &obj(json!({ "matter_id": m, "label": "أتعاب", "money": 100 }))).unwrap();
    s.delete("matter", &m).unwrap();
    assert!(s.list("fee", &Default::default()).unwrap().is_empty());
}
