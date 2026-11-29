//! M9: sync protocol (ADR-0002) and the client side of it.
//!
//! Every local change already sits in `sync_outbox` (one operation per change, with
//! the version of each field it was based on). A sync pushes those operations and the
//! computer's new audit events, then pulls the server's change log from its cursor.
//! The transport (HTTPS on the office network, or a direct call in tests) is behind the
//! [`Transport`] trait.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::audit::AuditEvent;
use crate::entities::{self, RowMeta};
use crate::error::{Error, Result};
use crate::{now_ms, Session};

/// Operations sent per push request.
pub const PUSH_BATCH: usize = 200;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Op {
    pub op_id: String,
    pub entity: String,
    pub entity_id: String,
    /// "create", "update" or "delete".
    pub kind: String,
    pub hlc: String,
    pub meta: RowMeta,
    pub fields: Map<String, Value>,
    /// For each field, the version this computer had before the change.
    pub base: Map<String, Value>,
    /// Conflicts this change settles (a person chose the value in the merge screen).
    #[serde(default)]
    pub resolves: Vec<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PushRequest {
    pub device: Person,
    pub user: Person,
    pub ops: Vec<Op>,
    pub audit: Vec<AuditEvent>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpResult {
    pub op_id: String,
    /// "applied", "conflict" (some fields kept the server's value) or "duplicate".
    pub status: String,
    #[serde(default)]
    pub conflicts: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PushResponse {
    pub results: Vec<OpResult>,
    /// (device_seq, server_seq) for each audit event the server now holds.
    pub audit_acks: Vec<(i64, i64)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PullRequest {
    pub device_id: String,
    pub cursor: i64,
    pub audit_cursor: i64,
    pub limit: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Change {
    pub seq: i64,
    pub entity: String,
    pub entity_id: String,
    pub meta: RowMeta,
    /// {field: {"value": ..., "hlc": ...}}
    pub fields: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ConflictInfo {
    pub id: i64,
    pub entity: String,
    pub entity_id: String,
    pub field: String,
    pub server_value: Value,
    pub client_value: Value,
    pub device_id: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PullResponse {
    pub changes: Vec<Change>,
    pub audit: Vec<(i64, AuditEvent)>,
    pub conflicts: Vec<ConflictInfo>,
    pub devices: Vec<Person>,
    pub users: Vec<Person>,
    pub cursor: i64,
    pub audit_cursor: i64,
    pub more: bool,
}

/// How a computer reaches the sync server.
pub trait Transport {
    fn push(&mut self, req: &PushRequest) -> Result<PushResponse>;
    fn pull(&mut self, req: &PullRequest) -> Result<PullResponse>;
    /// Which of these document files the server does not have yet.
    fn blobs_missing(&mut self, device_id: &str, shas: &[String]) -> Result<Vec<String>>;
    /// Sends a document file's content (it travels inside the sealed message).
    fn put_blob(&mut self, device_id: &str, sha: &str, content: &[u8]) -> Result<()>;
    /// Fetches a document file's content; None if the server does not have it.
    fn get_blob(&mut self, device_id: &str, sha: &str) -> Result<Option<Vec<u8>>>;
}

/// Most bytes of document files moved per sync, so one sync never holds the app
/// for long; the rest follows at the next one.
pub const BLOB_BUDGET: u64 = 200 * 1024 * 1024;

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct SyncReport {
    pub pushed: usize,
    pub pulled: usize,
    pub conflicts: usize,
    pub files_sent: usize,
    pub files_received: usize,
    pub at: i64,
}

fn cursor(s: &Session, stream: &str) -> Result<i64> {
    Ok(s.conn.query_row("SELECT last_server_seq FROM sync_cursor WHERE stream = ?1", [stream], |r| r.get(0)).optional()?.unwrap_or(0))
}

fn pending_ops(s: &Session, limit: usize) -> Result<Vec<Op>> {
    let mut stmt = s.conn.prepare(
        "SELECT op_id, entity, entity_id, changes_json, created_hlc FROM sync_outbox ORDER BY rowid LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit as i64], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?))
    })?;
    let mut ops = Vec::new();
    for row in rows {
        let (op_id, entity, entity_id, body, hlc) = row?;
        let body: Value = serde_json::from_str(&body)?;
        let obj = |k: &str| body.get(k).and_then(Value::as_object).cloned().unwrap_or_default();
        // Operations queued before sync existed carry no meta: fall back to this computer.
        let meta = body.get("meta").cloned().and_then(|m| serde_json::from_value(m).ok()).unwrap_or(RowMeta {
            created_at: now_ms(), created_by: s.user_id.clone(), device_id: s.device_id.clone(),
        });
        ops.push(Op {
            op_id, entity, entity_id, hlc, meta,
            kind: body.get("op").and_then(Value::as_str).unwrap_or("update").to_string(),
            fields: obj("fields"),
            base: obj("base"),
            resolves: body.get("resolves").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(),
        });
    }
    Ok(ops)
}

fn own_unsynced_audit(s: &Session) -> Result<Vec<AuditEvent>> {
    let mut stmt = s.conn.prepare(
        "SELECT device_id, device_seq, at, actor, action, entity, entity_id, payload_hash, prev_hash, hash
         FROM audit_event WHERE device_id = ?1 AND server_seq IS NULL ORDER BY device_seq LIMIT 2000",
    )?;
    let rows = stmt.query_map([&s.device_id], |r| {
        Ok(AuditEvent {
            device_id: r.get(0)?, device_seq: r.get(1)?, at: r.get(2)?, actor: r.get(3)?, action: r.get(4)?,
            entity: r.get(5)?, entity_id: r.get(6)?, payload_hash: r.get(7)?, prev_hash: r.get(8)?, hash: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

impl Session {
    /// Pushes this computer's changes, then pulls everyone else's. Safe to repeat: a
    /// sync cut off half way resumes where it stopped.
    pub fn sync(&mut self, transport: &mut dyn Transport) -> Result<SyncReport> {
        let mut report = SyncReport { at: now_ms(), ..Default::default() };
        let device_name: String = self.conn.query_row("SELECT name FROM device WHERE id = ?1", [&self.device_id], |r| r.get(0))?;
        let device = Person { id: self.device_id.clone(), name: device_name };
        let user = Person { id: self.user_id.clone(), name: self.user_name.clone() };

        // Push until the outbox and the unsynced audit events are empty.
        loop {
            let ops = pending_ops(self, PUSH_BATCH)?;
            let audit = own_unsynced_audit(self)?;
            if ops.is_empty() && audit.is_empty() {
                break;
            }
            let resp = transport.push(&PushRequest { device: device.clone(), user: user.clone(), ops: ops.clone(), audit })?;
            let tx = self.conn.transaction()?;
            for r in &resp.results {
                if ops.iter().any(|o| o.op_id == r.op_id) {
                    tx.execute("DELETE FROM sync_outbox WHERE op_id = ?1", [&r.op_id])?;
                    report.pushed += 1;
                }
            }
            for (device_seq, server_seq) in &resp.audit_acks {
                tx.execute(
                    "UPDATE audit_event SET server_seq = ?1 WHERE device_id = ?2 AND device_seq = ?3 AND server_seq IS NULL",
                    params![server_seq, self.device_id, device_seq],
                )?;
            }
            tx.commit()?;
            if resp.results.is_empty() && resp.audit_acks.is_empty() {
                return Err(Error::Validation { field: "sync".into(), code: "no_progress" });
            }
        }

        // Pull pages of the change log in order.
        loop {
            let req = PullRequest { device_id: self.device_id.clone(), cursor: cursor(self, "changes")?, audit_cursor: cursor(self, "audit")?, limit: 500 };
            let resp = transport.pull(&req)?;
            let tx = self.conn.transaction()?;
            // Rows can arrive before rows they point to within one page.
            tx.execute_batch("PRAGMA defer_foreign_keys = ON;")?;
            for c in &resp.changes {
                let mut values = Map::new();
                let mut versions = Map::new();
                for (field, fv) in &c.fields {
                    values.insert(field.clone(), fv.get("value").cloned().unwrap_or(Value::Null));
                    versions.insert(field.clone(), fv.get("hlc").cloned().unwrap_or(Value::Null));
                }
                entities::apply_remote(&tx, &c.entity, &c.entity_id, &c.meta, &values, &versions, c.seq)?;
                report.pulled += 1;
            }
            for (server_seq, e) in &resp.audit {
                if e.device_id == self.device_id {
                    tx.execute(
                        "UPDATE audit_event SET server_seq = ?1 WHERE device_id = ?2 AND device_seq = ?3 AND server_seq IS NULL",
                        params![server_seq, e.device_id, e.device_seq],
                    )?;
                } else {
                    tx.execute(
                        "INSERT OR IGNORE INTO audit_event (device_id, device_seq, server_seq, at, actor, action, entity, entity_id, payload_hash, prev_hash, hash)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![e.device_id, e.device_seq, server_seq, e.at, e.actor, e.action, e.entity, e.entity_id, e.payload_hash, e.prev_hash, e.hash],
                    )?;
                }
            }
            for d in &resp.devices {
                tx.execute("INSERT INTO device (id, name, created_at) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET name = excluded.name",
                    params![d.id, d.name, now_ms()])?;
            }
            for u in &resp.users {
                tx.execute("INSERT INTO user_profile (id, name, created_at) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET name = excluded.name",
                    params![u.id, u.name, now_ms()])?;
            }
            tx.execute("DELETE FROM sync_conflict", [])?;
            for k in &resp.conflicts {
                tx.execute(
                    "INSERT INTO sync_conflict (id, entity, entity_id, field, server_value, client_value, device_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![k.id, k.entity, k.entity_id, k.field, k.server_value.to_string(), k.client_value.to_string(), k.device_id, k.created_at],
                )?;
            }
            report.conflicts = resp.conflicts.len();
            for (stream, value) in [("changes", resp.cursor), ("audit", resp.audit_cursor)] {
                tx.execute(
                    "INSERT INTO sync_cursor (stream, last_server_seq) VALUES (?1, ?2) ON CONFLICT (stream) DO UPDATE SET last_server_seq = excluded.last_server_seq",
                    params![stream, value],
                )?;
            }
            tx.execute(
                "INSERT INTO app_meta (key, value) VALUES ('sync_last_at', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                [report.at.to_string()],
            )?;
            tx.commit()?;
            if !resp.more {
                break;
            }
        }
        self.sync_files(transport, &mut report)?;
        Ok(report)
    }

    /// Sends document files the server lacks, then fetches the ones missing here.
    fn sync_files(&mut self, transport: &mut dyn Transport, report: &mut SyncReport) -> Result<()> {
        let dir = self.files_dir();
        let key = self.files_key()?;
        let mut budget = BLOB_BUDGET;
        let here: Vec<String> = self.referenced_blobs()?.into_iter()
            .filter(|s| crate::documents::blob_path(&dir, s).map(|p| p.exists()).unwrap_or(false))
            .collect();
        for chunk in here.chunks(500) {
            for sha in transport.blobs_missing(&self.device_id, chunk)? {
                let Some(content) = crate::documents::read_blob(&dir, &key, &sha)? else { continue };
                if content.len() as u64 > budget {
                    return Ok(());
                }
                budget -= content.len() as u64;
                transport.put_blob(&self.device_id, &sha, &content)?;
                report.files_sent += 1;
            }
        }
        for sha in self.missing_blobs()? {
            if let Some(content) = transport.get_blob(&self.device_id, &sha)? {
                if crate::documents::sha256_hex(&content) != sha {
                    return Err(Error::Validation { field: "file".into(), code: "damaged" });
                }
                crate::documents::store_blob(&dir, &key, &content)?;
                report.files_received += 1;
                budget = budget.saturating_sub(content.len() as u64);
                if budget == 0 {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Changes made here and not yet sent to the server.
    pub fn pending_changes(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT count(*) FROM sync_outbox", [], |r| r.get(0))?)
    }

    /// Conflicts waiting for a person to choose the value.
    pub fn sync_conflicts(&self) -> Result<Vec<ConflictInfo>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, entity, entity_id, field, server_value, client_value, device_id, created_at FROM sync_conflict ORDER BY created_at",
        )?;
        let rows = stmt.query_map([], |r| {
            let parse = |s: Option<String>| s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
            Ok(ConflictInfo {
                id: r.get(0)?, entity: r.get(1)?, entity_id: r.get(2)?, field: r.get(3)?,
                server_value: parse(r.get(4)?), client_value: parse(r.get(5)?), device_id: r.get(6)?, created_at: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

impl Session {
    /// Settles a sync conflict (merge screen). `keep_other` chooses the value that lost
    /// (the other computer's); otherwise the current value stays. Either way the choice
    /// is sent to the server, which closes the conflict for every computer.
    pub fn resolve_conflict(&mut self, conflict_id: i64, keep_other: bool) -> Result<()> {
        self.ensure_writable_pub()?;
        let k = self.sync_conflicts()?.into_iter().find(|k| k.id == conflict_id).ok_or(Error::NotFound)?;
        let before: i64 = self.conn.query_row("SELECT coalesce(max(rowid), 0) FROM sync_outbox", [], |r| r.get(0))?;
        if keep_other {
            let mut change = Map::new();
            change.insert(k.field.clone(), k.client_value.clone());
            // A deleted record or a value that is already current queues nothing.
            let _ = self.update(&k.entity, &k.entity_id, &change);
        }
        let tx = self.conn.transaction()?;
        let last: Option<(i64, String)> = tx
            .query_row("SELECT rowid, changes_json FROM sync_outbox WHERE rowid > ?1 ORDER BY rowid DESC LIMIT 1", [before], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        match last {
            Some((rowid, body)) => {
                let mut v: Value = serde_json::from_str(&body)?;
                v["resolves"] = serde_json::json!([conflict_id]);
                tx.execute("UPDATE sync_outbox SET changes_json = ?1 WHERE rowid = ?2", params![v.to_string(), rowid])?;
            }
            None => {
                let hlc = crate::hlc::tick(&tx, &self.device_id, now_ms())?;
                let meta = serde_json::json!({ "created_at": now_ms(), "created_by": self.user_id, "device_id": self.device_id });
                let body = serde_json::json!({ "op": "update", "fields": {}, "base": {}, "meta": meta, "resolves": [conflict_id] });
                tx.execute(
                    "INSERT INTO sync_outbox (op_id, entity, entity_id, changes_json, created_hlc) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![uuid::Uuid::now_v7().to_string(), k.entity, k.entity_id, body.to_string(), hlc],
                )?;
            }
        }
        tx.execute("DELETE FROM sync_conflict WHERE id = ?1", [conflict_id])?;
        crate::audit::append(&tx, &self.device_id, now_ms(), crate::audit::NewEvent {
            actor: &self.user_id, action: "sync.conflict_resolved", entity: Some(&k.entity), entity_id: Some(&k.entity_id),
            payload: Some(&serde_json::json!({ "conflict": conflict_id, "field": k.field, "kept": if keep_other { "other" } else { "current" } })),
        })?;
        tx.commit()?;
        Ok(())
    }

    /// "solo", "server" (this computer hosts the office server) or "member".
    pub fn office_mode(&self) -> Result<String> {
        Ok(self.conn.query_row("SELECT value FROM app_meta WHERE key = 'office_mode'", [], |r| r.get(0)).optional()?.unwrap_or_else(|| "solo".into()))
    }

    pub fn set_office_mode(&self, mode: &str) -> Result<()> {
        if !["solo", "server", "member"].contains(&mode) {
            return Err(Error::Validation { field: "office_mode".into(), code: "invalid_choice" });
        }
        self.conn.execute(
            "INSERT INTO app_meta (key, value) VALUES ('office_mode', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [mode],
        )?;
        Ok(())
    }

    pub fn last_sync_at(&self) -> Result<Option<i64>> {
        Ok(self.conn.query_row("SELECT value FROM app_meta WHERE key = 'sync_last_at'", [], |r| r.get::<_, String>(0)).optional()?.and_then(|v| v.parse().ok()))
    }
}

impl Session {
    /// Every computer this one knows (its own and those received by sync).
    pub fn known_devices(&self) -> Result<Vec<Person>> {
        let mut stmt = self.conn.prepare("SELECT id, name FROM device ORDER BY created_at")?;
        let rows = stmt.query_map([], |r| Ok(Person { id: r.get(0)?, name: r.get(1)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
