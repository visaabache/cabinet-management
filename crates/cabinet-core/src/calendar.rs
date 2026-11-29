//! M6: deadlines computed from the firm's rules, and the agenda.
//!
//! Non-working days are Saturdays, Sundays and the holidays entered by the firm.
//! A rule counts either calendar days or months (and then a deadline that falls on a
//! non-working day moves to the next working day) or working days only. No rule is
//! built in: each one is entered with its legal basis and approving lawyer (ADR-0005).

use std::collections::HashSet;

use rusqlite::Connection;
use serde::Serialize;

use crate::error::{Error, Result};
use crate::license::day_number;

/// YYYY-MM-DD for a day number (days since 1970-01-01).
pub fn date_from_day(days: i64) -> String {
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// 0 = Sunday ... 6 = Saturday.
pub fn weekday(days: i64) -> i64 {
    (days + 4).rem_euclid(7)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Computed {
    /// The deadline.
    pub due_on: String,
    /// The date before moving off a weekend or holiday, when it moved.
    pub moved_from: Option<String>,
}

pub struct Rule<'a> {
    pub amount: i64,
    /// "days" or "months".
    pub unit: &'a str,
    pub working_days: bool,
}

/// Computes a deadline from its starting date (the starting day itself is not counted).
pub fn compute(starts_on: &str, rule: &Rule, holidays: &HashSet<i64>) -> Result<Computed> {
    let start = day_number(starts_on).ok_or(Error::Validation { field: "starts_on".into(), code: "invalid_date" })?;
    let off = |d: i64| matches!(weekday(d), 0 | 6) || holidays.contains(&d);
    let raw = match (rule.unit, rule.working_days) {
        ("days", true) => {
            let (mut d, mut counted) = (start, 0);
            while counted < rule.amount {
                d += 1;
                if !off(d) {
                    counted += 1;
                }
            }
            return Ok(Computed { due_on: date_from_day(d), moved_from: None });
        }
        ("days", false) => start + rule.amount,
        ("months", _) => {
            let (y, m, d): (i64, i64, i64) = (starts_on[0..4].parse().unwrap_or(0), starts_on[5..7].parse().unwrap_or(1), starts_on[8..10].parse().unwrap_or(1));
            let months = y * 12 + (m - 1) + rule.amount;
            let (ny, nm) = (months.div_euclid(12), months.rem_euclid(12) + 1);
            let nd = d.min(days_in_month(ny, nm));
            day_number(&format!("{ny:04}-{nm:02}-{nd:02}")).expect("valid date")
        }
        _ => return Err(Error::Validation { field: "unit".into(), code: "invalid_choice" }),
    };
    let mut due = raw;
    while off(due) {
        due += 1;
    }
    Ok(Computed { due_on: date_from_day(due), moved_from: (due != raw).then(|| date_from_day(raw)) })
}

/// The firm's holidays as day numbers.
pub fn holidays(conn: &Connection) -> Result<HashSet<i64>> {
    let mut stmt = conn.prepare("SELECT day FROM holiday WHERE deleted_at IS NULL")?;
    let days = stmt.query_map([], |r| r.get::<_, String>(0))?
        .filter_map(|d| d.ok().and_then(|d| day_number(&d)))
        .collect();
    Ok(days)
}

/// Computes a deadline with a stored rule.
pub fn compute_with_rule(conn: &Connection, rule_id: &str, starts_on: &str) -> Result<Computed> {
    let (amount, unit, working): (i64, String, i64) = conn
        .query_row("SELECT amount, unit, working_days FROM deadline_rule WHERE id = ?1 AND deleted_at IS NULL", [rule_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .map_err(|_| Error::Validation { field: "rule_id".into(), code: "not_found" })?;
    compute(starts_on, &Rule { amount, unit: &unit, working_days: working != 0 }, &holidays(conn)?)
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct AgendaItem {
    /// "hearing" or "deadline".
    pub kind: String,
    pub id: String,
    pub day: String,
    pub at_time: Option<String>,
    /// Hearing kind ("hearing", "expertise", ...) or the deadline's title.
    pub title: String,
    pub matter_id: String,
    pub matter_title: String,
    pub status: String,
    pub court: Option<String>,
    pub assignee: Option<String>,
    /// An open deadline whose date has passed.
    pub overdue: bool,
}

/// Hearings and deadlines between two dates (inclusive), plus every open deadline
/// already past, in date order.
pub fn agenda(conn: &Connection, from: &str, to: &str, today: &str) -> Result<Vec<AgendaItem>> {
    for (f, v) in [("from", from), ("to", to), ("today", today)] {
        day_number(v).ok_or(Error::Validation { field: f.into(), code: "invalid_date" })?;
    }
    let mut stmt = conn.prepare(
        "SELECT 'hearing', h.id, h.held_on, h.at_time, h.kind, h.matter_id, m.title, h.status, coalesce(h.court, m.court), NULL
           FROM hearing h JOIN matter m ON m.id = h.matter_id
          WHERE h.deleted_at IS NULL AND m.deleted_at IS NULL AND h.held_on BETWEEN ?1 AND ?2
         UNION ALL
         SELECT 'deadline', d.id, d.due_on, NULL, d.title, d.matter_id, m.title, d.status, NULL, d.assignee
           FROM deadline d JOIN matter m ON m.id = d.matter_id
          WHERE d.deleted_at IS NULL AND m.deleted_at IS NULL
            AND (d.due_on BETWEEN ?1 AND ?2 OR (d.status = 'open' AND d.due_on < ?3))
         ORDER BY 3, 4",
    )?;
    let rows = stmt.query_map((from, to, today), |r| {
        let kind: String = r.get(0)?;
        let day: String = r.get(2)?;
        let status: String = r.get(7)?;
        Ok(AgendaItem {
            overdue: kind == "deadline" && status == "open" && day.as_str() < today,
            kind,
            id: r.get(1)?,
            day,
            at_time: r.get(3)?,
            title: r.get(4)?,
            matter_id: r.get(5)?,
            matter_title: r.get(6)?,
            status,
            court: r.get(8)?,
            assignee: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(amount: i64, unit: &str, working_days: bool) -> Rule<'_> {
        Rule { amount, unit, working_days }
    }

    #[test]
    fn dates_round_trip_and_weekdays() {
        for d in [0, 20_786, -1, 40_000] {
            assert_eq!(day_number(&date_from_day(d)), Some(d));
        }
        assert_eq!(weekday(day_number("2026-11-29").unwrap()), 0); // a Sunday
        assert_eq!(weekday(day_number("2026-12-05").unwrap()), 6); // a Saturday
    }

    #[test]
    fn calendar_days_move_off_weekends_and_holidays() {
        let none = HashSet::new();
        // Mon 2026-11-30 + 10 days = Thu 2026-12-10.
        assert_eq!(compute("2026-11-30", &rule(10, "days", false), &none).unwrap(), Computed { due_on: "2026-12-10".into(), moved_from: None });
        // Mon + 5 = Sat 2026-12-05 -> Mon 2026-12-07.
        let c = compute("2026-11-30", &rule(5, "days", false), &none).unwrap();
        assert_eq!((c.due_on.as_str(), c.moved_from.as_deref()), ("2026-12-07", Some("2026-12-05")));
        // ... and if that Monday is a holiday, Tuesday.
        let hol: HashSet<i64> = [day_number("2026-12-07").unwrap()].into();
        assert_eq!(compute("2026-11-30", &rule(5, "days", false), &hol).unwrap().due_on, "2026-12-08");
    }

    #[test]
    fn working_days_skip_weekends_and_holidays() {
        // Fri 2026-12-04 + 3 working days = Wed 2026-12-09.
        assert_eq!(compute("2026-12-04", &rule(3, "days", true), &HashSet::new()).unwrap().due_on, "2026-12-09");
        let hol: HashSet<i64> = [day_number("2026-12-08").unwrap()].into();
        assert_eq!(compute("2026-12-04", &rule(3, "days", true), &hol).unwrap().due_on, "2026-12-10");
    }

    #[test]
    fn months_keep_the_day_or_the_end_of_month() {
        let none = HashSet::new();
        assert_eq!(compute("2026-01-15", &rule(1, "months", false), &none).unwrap().due_on, "2026-02-16"); // 15th is a Sunday
        assert_eq!(compute("2026-01-31", &rule(1, "months", false), &none).unwrap().due_on, "2026-03-02"); // Feb 28 is a Saturday
        assert_eq!(compute("2027-11-30", &rule(3, "months", false), &none).unwrap().due_on, "2028-02-29"); // leap year, a Tuesday
        assert_eq!(compute("2026-12-15", &rule(2, "months", false), &none).unwrap().due_on, "2027-02-15");
    }
}
