//! The vendor's register of customers and their subscriptions: `mizan-customers.csv`,
//! kept next to the tool (UTF-8 with a BOM so Excel shows Arabic names). One row per
//! code issued, newest last; a customer's current subscription is their latest row.

use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub licensee: String,
    pub edition: String,
    pub seats: u32,
    pub issued: String,
    pub expires: String,
    pub contact: String,
    pub licence: String,
}

const HEADER: [&str; 8] = ["id", "customer", "edition", "computers", "issued", "valid_until", "contact", "code"];

fn quote(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

/// Splits CSV text into records (quoted fields, doubled quotes, commas and newlines
/// inside quotes).
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let (mut row, mut field, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => { field.push('"'); chars.next(); }
            ('"', true) => quoted = false,
            ('"', false) if field.is_empty() => quoted = true,
            (',', false) => row.push(std::mem::take(&mut field)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut field));
                if row.iter().any(|f| !f.is_empty()) { rows.push(std::mem::take(&mut row)); } else { row.clear(); }
            }
            (c, _) => field.push(c),
        }
    }
    row.push(field);
    if row.iter().any(|f| !f.is_empty()) { rows.push(row); }
    rows
}

pub fn load(path: &Path) -> Result<Vec<Row>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut out = Vec::new();
    for (i, f) in parse_csv(&text).into_iter().enumerate() {
        if i == 0 && f.first().map(String::as_str) == Some("id") {
            continue;
        }
        if f.len() < 8 {
            return Err(format!("{}: line {} is incomplete", path.display(), i + 1));
        }
        out.push(Row {
            id: f[0].clone(), licensee: f[1].clone(), edition: f[2].clone(),
            seats: f[3].parse().map_err(|_| format!("{}: line {}: bad number of computers", path.display(), i + 1))?,
            issued: f[4].clone(), expires: f[5].clone(), contact: f[6].clone(), licence: f[7].clone(),
        });
    }
    Ok(out)
}

/// Rewrites the register (temporary file then rename, so a crash cannot truncate it).
pub fn save(path: &Path, rows: &[Row]) -> Result<(), String> {
    let mut text = String::from("\u{feff}");
    text.push_str(&HEADER.join(","));
    text.push_str("\r\n");
    for r in rows {
        let seats = r.seats.to_string();
        let fields = [&r.id, &r.licensee, &r.edition, &seats, &r.issued, &r.expires, &r.contact, &r.licence];
        text.push_str(&fields.iter().map(|f| quote(f)).collect::<Vec<_>>().join(","));
        text.push_str("\r\n");
    }
    let tmp = path.with_extension("csv.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot save {}: {e}. Is the file open in Excel? Close it and try again.", path.display()))
}

/// Each customer's latest subscription, ordered by end date (soonest first).
pub fn current(rows: &[Row]) -> Vec<Row> {
    let mut latest: Vec<Row> = Vec::new();
    for r in rows {
        let key = r.licensee.trim().to_lowercase();
        match latest.iter_mut().find(|x| x.licensee.trim().to_lowercase() == key) {
            Some(x) => *x = r.clone(),
            None => latest.push(r.clone()),
        }
    }
    latest.sort_by(|a, b| a.expires.cmp(&b.expires).then(a.licensee.cmp(&b.licensee)));
    latest
}

/// The same day one year later (29 February becomes 28 February).
pub fn plus_one_year(date: &str) -> Option<String> {
    let (y, rest) = date.split_once('-')?;
    let y: i64 = y.parse().ok()?;
    let rest = if rest == "02-29" { "02-28" } else { rest };
    let next = format!("{:04}-{rest}", y + 1);
    cabinet_core::license::day_number(&next).map(|_| next)
}

/// Renewal end date: one year after the current end, or after today if it has lapsed,
/// so paying early never loses days and paying late does not backdate.
pub fn renewal_end(current_end: &str, today: &str) -> Option<String> {
    let base = if current_end >= today { current_end } else { today };
    plus_one_year(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, expires: &str) -> Row {
        Row { id: "MZ-1".into(), licensee: name.into(), edition: "firm".into(), seats: 4, issued: "2026-11-29".into(),
              expires: expires.into(), contact: "0661, \"WhatsApp\"".into(), licence: "MIZAN-1.a.b".into() }
    }

    #[test]
    fn register_round_trips_with_arabic_commas_and_quotes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mizan-customers.csv");
        let rows = vec![row("مكتب العلمي للمحاماة", "2027-12-31"), row("Cabinet X, Rabat", "2027-06-30")];
        save(&path, &rows).unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with("\u{feff}id,customer".as_bytes()));
        assert_eq!(load(&path).unwrap(), rows);
        assert!(load(&dir.path().join("missing.csv")).unwrap().is_empty());
    }

    #[test]
    fn latest_row_per_customer_soonest_first() {
        let rows = vec![row("A", "2027-01-01"), row("B", "2026-12-15"), row("a ", "2028-01-01")];
        let cur = current(&rows);
        assert_eq!(cur.iter().map(|r| r.expires.as_str()).collect::<Vec<_>>(), vec!["2026-12-15", "2028-01-01"]);
    }

    #[test]
    fn renewals_add_a_year_without_losing_or_backdating_days() {
        assert_eq!(renewal_end("2027-12-31", "2027-11-01").as_deref(), Some("2028-12-31")); // early
        assert_eq!(renewal_end("2026-10-01", "2026-11-29").as_deref(), Some("2027-11-29")); // lapsed
        assert_eq!(plus_one_year("2028-02-29").as_deref(), Some("2029-02-28"));
    }
}
