//! Fees, payments and expenses: totals per matter and for the office.
//!
//! Amounts are integer centimes. What a client owes on a matter is the agreed fees plus
//! the court expenses advanced on their behalf (marked billable), minus what they paid.
//! A negative balance is money paid in advance.

use rusqlite::params;
use serde::Serialize;

use crate::error::Result;

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct Account {
    /// Agreed fees.
    pub fees: i64,
    /// All court expenses, and those to be paid back by the client.
    pub expenses: i64,
    pub billable: i64,
    pub paid: i64,
    /// fees + billable - paid.
    pub remaining: i64,
}

#[derive(Debug, Serialize)]
pub struct Outstanding {
    pub matter_id: String,
    pub title: String,
    pub client_name: Option<String>,
    pub lead_lawyer: Option<String>,
    #[serde(flatten)]
    pub account: Account,
}

#[derive(Debug, Serialize)]
pub struct Month {
    /// YYYY-MM.
    pub month: String,
    pub received: i64,
    pub office: i64,
    pub court: i64,
}

#[derive(Debug, Serialize)]
pub struct Overview {
    pub received: i64,
    pub office: i64,
    pub court: i64,
    /// Office expenses by kind, largest first.
    pub office_by_kind: Vec<(String, i64)>,
    pub months: Vec<Month>,
    /// Matters with money still owed (or paid in advance), most owed first.
    pub outstanding: Vec<Outstanding>,
    pub owed: i64,
}

const SUMS: &str = "
    coalesce((SELECT sum(money) FROM fee WHERE matter_id = m.id AND deleted_at IS NULL), 0),
    coalesce((SELECT sum(money) FROM court_expense WHERE matter_id = m.id AND deleted_at IS NULL), 0),
    coalesce((SELECT sum(money) FROM court_expense WHERE matter_id = m.id AND billable = 1 AND deleted_at IS NULL), 0),
    coalesce((SELECT sum(money) FROM fee_payment WHERE matter_id = m.id AND deleted_at IS NULL), 0)";

fn account(fees: i64, expenses: i64, billable: i64, paid: i64) -> Account {
    Account { fees, expenses, billable, paid, remaining: fees + billable - paid }
}

impl crate::Session {
    /// The money of one matter.
    pub fn matter_account(&self, matter_id: &str) -> Result<Account> {
        let sql = format!("SELECT {SUMS} FROM matter m WHERE m.id = ?1");
        Ok(self.conn.query_row(&sql, [matter_id], |r| Ok(account(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?)
    }

    /// Money in and out between two dates (inclusive, YYYY-MM-DD), and what is owed now.
    pub fn finance_overview(&self, from: &str, to: &str) -> Result<Overview> {
        let total = |table: &str, day: &str| -> Result<i64> {
            Ok(self.conn.query_row(
                &format!("SELECT coalesce(sum(money), 0) FROM {table} WHERE deleted_at IS NULL AND {day} BETWEEN ?1 AND ?2"),
                params![from, to], |r| r.get(0),
            )?)
        };
        let received = total("fee_payment", "paid_on")?;
        let office = total("office_expense", "spent_on")?;
        let court = total("court_expense", "spent_on")?;

        let mut stmt = self.conn.prepare(
            "SELECT kind, sum(money) FROM office_expense WHERE deleted_at IS NULL AND spent_on BETWEEN ?1 AND ?2
             GROUP BY kind ORDER BY sum(money) DESC")?;
        let office_by_kind = stmt.query_map(params![from, to], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;

        let mut stmt = self.conn.prepare(
            "SELECT month, sum(received), sum(office), sum(court) FROM (
               SELECT substr(paid_on, 1, 7) AS month, money AS received, 0 AS office, 0 AS court FROM fee_payment WHERE deleted_at IS NULL AND paid_on BETWEEN ?1 AND ?2
               UNION ALL SELECT substr(spent_on, 1, 7), 0, money, 0 FROM office_expense WHERE deleted_at IS NULL AND spent_on BETWEEN ?1 AND ?2
               UNION ALL SELECT substr(spent_on, 1, 7), 0, 0, money FROM court_expense WHERE deleted_at IS NULL AND spent_on BETWEEN ?1 AND ?2
             ) GROUP BY month ORDER BY month")?;
        let months = stmt.query_map(params![from, to], |r| Ok(Month { month: r.get(0)?, received: r.get(1)?, office: r.get(2)?, court: r.get(3)? }))?
            .collect::<rusqlite::Result<_>>()?;

        let mut stmt = self.conn.prepare(&format!(
            "SELECT m.id, m.title, (SELECT coalesce(c.name_ar, c.name_latin) FROM contact c WHERE c.id = m.client_id), m.lead_lawyer, {SUMS}
             FROM matter m WHERE m.deleted_at IS NULL"))?;
        let mut outstanding: Vec<Outstanding> = stmt.query_map([], |r| Ok(Outstanding {
            matter_id: r.get(0)?, title: r.get(1)?, client_name: r.get(2)?, lead_lawyer: r.get(3)?,
            account: account(r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?),
        }))?.collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter().filter(|o| o.account.remaining != 0).collect();
        outstanding.sort_by(|a, b| b.account.remaining.cmp(&a.account.remaining));
        let owed = outstanding.iter().map(|o| o.account.remaining.max(0)).sum();
        Ok(Overview { received, office, court, office_by_kind, months, outstanding, owed })
    }
}
