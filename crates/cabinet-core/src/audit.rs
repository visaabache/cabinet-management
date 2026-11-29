//! Append-only, hash-chained audit log (ADR-0003).

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::Result;

pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct AuditEvent {
    pub device_id: String,
    pub device_seq: i64,
    pub at: i64,
    pub actor: String,
    pub action: String,
    pub entity: Option<String>,
    pub entity_id: Option<String>,
    pub payload_hash: Option<String>,
    pub prev_hash: String,
    pub hash: String,
}

pub struct NewEvent<'a> {
    pub actor: &'a str,
    pub action: &'a str,
    pub entity: Option<&'a str>,
    pub entity_id: Option<&'a str>,
    pub payload: Option<&'a serde_json::Value>,
}

/// Appends an event to this device's chain. Call inside the same transaction as the
/// change it records, so the change and its audit row commit together.
pub fn append(conn: &Connection, device_id: &str, at: i64, ev: NewEvent) -> Result<AuditEvent> {
    let last: Option<(i64, String)> = conn
        .query_row(
            "SELECT device_seq, hash FROM audit_event WHERE device_id = ?1
             ORDER BY device_seq DESC LIMIT 1",
            [device_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (device_seq, prev_hash) = match last {
        Some((seq, hash)) => (seq + 1, hash),
        None => (1, GENESIS_HASH.to_string()),
    };
    let payload_hash = ev.payload.map(|p| hex::encode(Sha256::digest(canonical_json(p))));
    let mut event = AuditEvent {
        device_id: device_id.to_string(),
        device_seq,
        at,
        actor: ev.actor.to_string(),
        action: ev.action.to_string(),
        entity: ev.entity.map(str::to_string),
        entity_id: ev.entity_id.map(str::to_string),
        payload_hash,
        prev_hash,
        hash: String::new(),
    };
    event.hash = compute_hash(&event);
    conn.execute(
        "INSERT INTO audit_event (device_id, device_seq, at, actor, action, entity, entity_id,
                                  payload_hash, prev_hash, hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            event.device_id, event.device_seq, event.at, event.actor, event.action,
            event.entity, event.entity_id, event.payload_hash, event.prev_hash, event.hash
        ],
    )?;
    Ok(event)
}

/// The hash covers every field except `hash` itself (and `server_seq`, which the server
/// assigns later). Encoded as a JSON array so field boundaries are unambiguous.
pub fn compute_hash(e: &AuditEvent) -> String {
    let fields = serde_json::json!([
        "audit-v1", e.device_id, e.device_seq, e.at, e.actor, e.action,
        e.entity, e.entity_id, e.payload_hash, e.prev_hash
    ]);
    hex::encode(Sha256::digest(fields.to_string().as_bytes()))
}

/// JSON with object keys sorted, so the same payload always hashes the same.
pub fn canonical_json(v: &serde_json::Value) -> Vec<u8> {
    fn sort(v: &serde_json::Value) -> serde_json::Value {
        match v {
            serde_json::Value::Object(m) => {
                let mut keys: Vec<_> = m.keys().collect();
                keys.sort();
                let mut out = serde_json::Map::new();
                for k in keys {
                    out.insert(k.clone(), sort(&m[k]));
                }
                serde_json::Value::Object(out)
            }
            serde_json::Value::Array(a) => serde_json::Value::Array(a.iter().map(sort).collect()),
            other => other.clone(),
        }
    }
    sort(v).to_string().into_bytes()
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct VerifyReport {
    pub events: i64,
    pub devices: i64,
    pub ok: bool,
    /// First broken link, as (device_id, device_seq, reason).
    pub problem: Option<(String, i64, String)>,
}

/// Walks every device chain and checks sequence continuity, links and hashes.
pub fn verify(conn: &Connection) -> Result<VerifyReport> {
    let mut stmt = conn.prepare(
        "SELECT device_id, device_seq, at, actor, action, entity, entity_id, payload_hash,
                prev_hash, hash
         FROM audit_event ORDER BY device_id, device_seq",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(AuditEvent {
            device_id: r.get(0)?,
            device_seq: r.get(1)?,
            at: r.get(2)?,
            actor: r.get(3)?,
            action: r.get(4)?,
            entity: r.get(5)?,
            entity_id: r.get(6)?,
            payload_hash: r.get(7)?,
            prev_hash: r.get(8)?,
            hash: r.get(9)?,
        })
    })?;

    let mut report = VerifyReport { events: 0, devices: 0, ok: true, problem: None };
    let mut current_device: Option<String> = None;
    let mut expected_seq = 1;
    let mut expected_prev = GENESIS_HASH.to_string();
    for row in rows {
        let e = row?;
        report.events += 1;
        if current_device.as_deref() != Some(e.device_id.as_str()) {
            current_device = Some(e.device_id.clone());
            report.devices += 1;
            expected_seq = 1;
            expected_prev = GENESIS_HASH.to_string();
        }
        let problem = if e.device_seq != expected_seq {
            Some(format!("expected sequence {expected_seq}"))
        } else if e.prev_hash != expected_prev {
            Some("link to previous event is broken".to_string())
        } else if compute_hash(&e) != e.hash {
            Some("event content does not match its hash".to_string())
        } else {
            None
        };
        if let Some(reason) = problem {
            report.ok = false;
            report.problem = Some((e.device_id, e.device_seq, reason));
            break;
        }
        expected_seq += 1;
        expected_prev = e.hash;
    }
    Ok(report)
}
