//! Hybrid logical clock (ADR-0002).
//!
//! Timestamps are strings that sort in causal order across devices even when wall
//! clocks drift: `<unix ms, 13 digits>-<counter, 4 digits>-<device id>`. The last value
//! is persisted so a clock set backwards after a restart cannot go back in time.

use rusqlite::{Connection, OptionalExtension};

use crate::error::Result;

const META_KEY: &str = "hlc_last";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hlc {
    pub wall_ms: i64,
    pub counter: u32,
}

impl Hlc {
    pub fn encode(&self, device_id: &str) -> String {
        format!("{:013}-{:04}-{}", self.wall_ms, self.counter, device_id)
    }

    pub fn parse(s: &str) -> Option<Hlc> {
        let mut parts = s.splitn(3, '-');
        let wall_ms = parts.next()?.parse().ok()?;
        let counter = parts.next()?.parse().ok()?;
        Some(Hlc { wall_ms, counter })
    }

    /// Next timestamp after `last`, given the current wall clock.
    pub fn next(last: Option<Hlc>, now_ms: i64) -> Hlc {
        match last {
            Some(l) if l.wall_ms >= now_ms => Hlc { wall_ms: l.wall_ms, counter: l.counter + 1 },
            _ => Hlc { wall_ms: now_ms, counter: 0 },
        }
    }
}

/// Issues the next timestamp and stores it. Call inside the write transaction.
pub fn tick(conn: &Connection, device_id: &str, now_ms: i64) -> Result<String> {
    let last: Option<String> = conn
        .query_row("SELECT value FROM app_meta WHERE key = ?1", [META_KEY], |r| r.get(0))
        .optional()?;
    let next = Hlc::next(last.as_deref().and_then(Hlc::parse), now_ms);
    let encoded = next.encode(device_id);
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        (META_KEY, &encoded),
    )?;
    Ok(encoded)
}
