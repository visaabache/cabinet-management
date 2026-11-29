//! M9: the sync server, run by the office computer (ADR-0002 amendment).
//!
//! Merge rules (ADR-0003): a field changed by a computer that had seen the server's
//! latest version of it is applied; a field changed concurrently on two computers to
//! different values is a conflict. The server keeps the value it already had, records
//! the conflict for a person to settle, and re-sends its value so the computer whose
//! change lost shows the same thing as everyone else. Nothing is decided by clock time.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::{json, Map, Value};

use crate::audit::{compute_hash, AuditEvent, GENESIS_HASH};
use crate::entities::{self, RowMeta};
use crate::error::{Error, Result};
use crate::sync::{Change, ConflictInfo, Op, OpResult, Person, PullRequest, PullResponse, PushRequest, PushResponse};
use crate::{db, now_ms, vault::Dek};

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/server/0001_server.sql")),
    (2, include_str!("../migrations/server/0002_pairing.sql")),
];

pub struct Server {
    pub conn: Connection,
}

fn refused(code: &'static str) -> Error {
    Error::Validation { field: "sync".into(), code }
}

impl Server {
    /// Opens (or creates) the encrypted server database.
    pub fn open(path: &Path, key: &Dek) -> Result<Server> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut conn = db::open_encrypted(path, key)?;
        db::migrate_list(&mut conn, MIGRATIONS)?;
        Ok(Server { conn })
    }

    /// Allows a computer to sync (pairing, M9 stage 2).
    pub fn add_device(&self, id: &str, name: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO srv_device (id, name, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, status = 'active'",
            params![id, name, now_ms()],
        )?;
        Ok(())
    }

    pub fn revoke_device(&self, id: &str) -> Result<()> {
        self.conn.execute("UPDATE srv_device SET status = 'revoked' WHERE id = ?1", [id])?;
        Ok(())
    }

    fn check_device(tx: &Transaction, id: &str) -> Result<()> {
        let status: Option<String> = tx.query_row("SELECT status FROM srv_device WHERE id = ?1", [id], |r| r.get(0)).optional()?;
        match status.as_deref() {
            Some("active") => {
                tx.execute("UPDATE srv_device SET last_seen = ?1 WHERE id = ?2", params![now_ms(), id])?;
                Ok(())
            }
            Some(_) => Err(refused("device_revoked")),
            None => Err(refused("not_paired")),
        }
    }

    pub fn push(&mut self, req: &PushRequest) -> Result<PushResponse> {
        let tx = self.conn.transaction()?;
        Self::check_device(&tx, &req.device.id)?;
        tx.execute("UPDATE srv_device SET name = ?1, user_id = ?2 WHERE id = ?3", params![req.device.name, req.user.id, req.device.id])?;
        tx.execute(
            "INSERT INTO srv_user (id, name, created_at) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET name = excluded.name",
            params![req.user.id, req.user.name, now_ms()],
        )?;
        let mut results = Vec::new();
        for op in &req.ops {
            results.push(apply_op(&tx, &req.device.id, op)?);
        }
        let mut audit_acks = Vec::new();
        for e in &req.audit {
            if e.device_id != req.device.id {
                return Err(refused("audit_device"));
            }
            audit_acks.push((e.device_seq, append_audit(&tx, e)?));
        }
        tx.commit()?;
        Ok(PushResponse { results, audit_acks })
    }

    pub fn pull(&mut self, req: &PullRequest) -> Result<PullResponse> {
        let tx = self.conn.transaction()?;
        Self::check_device(&tx, &req.device_id)?;
        let limit = req.limit.clamp(1, 2000) as i64;
        let mut changes = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT l.seq, l.entity, l.entity_id, l.fields, r.created_at, r.created_by, r.device_id
                 FROM srv_log l JOIN srv_row r ON r.entity = l.entity AND r.entity_id = l.entity_id
                 WHERE l.seq > ?1 ORDER BY l.seq LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![req.cursor, limit + 1], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?,
                    RowMeta { created_at: r.get(4)?, created_by: r.get(5)?, device_id: r.get(6)? }))
            })?;
            for row in rows {
                let (seq, entity, entity_id, fields, meta) = row?;
                let fields: Map<String, Value> = serde_json::from_str(&fields)?;
                changes.push(Change { seq, entity, entity_id, meta, fields });
            }
        }
        let more_changes = changes.len() as i64 > limit;
        changes.truncate(limit as usize);
        let cursor = changes.last().map(|c| c.seq).unwrap_or(req.cursor);

        let mut audit = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT seq, device_id, device_seq, at, actor, action, entity, entity_id, payload_hash, prev_hash, hash
                 FROM srv_audit WHERE seq > ?1 ORDER BY seq LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![req.audit_cursor, limit + 1], |r| {
                Ok((r.get::<_, i64>(0)?, AuditEvent {
                    device_id: r.get(1)?, device_seq: r.get(2)?, at: r.get(3)?, actor: r.get(4)?, action: r.get(5)?,
                    entity: r.get(6)?, entity_id: r.get(7)?, payload_hash: r.get(8)?, prev_hash: r.get(9)?, hash: r.get(10)?,
                }))
            })?;
            for row in rows {
                audit.push(row?);
            }
        }
        let more_audit = audit.len() as i64 > limit;
        audit.truncate(limit as usize);
        let audit_cursor = audit.last().map(|(s, _)| *s).unwrap_or(req.audit_cursor);

        let conflicts = open_conflicts(&tx)?;
        let people = |sql: &str| -> Result<Vec<Person>> {
            let mut stmt = tx.prepare(sql)?;
            let rows = stmt.query_map([], |r| Ok(Person { id: r.get(0)?, name: r.get(1)? }))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        let devices = people("SELECT id, name FROM srv_device ORDER BY created_at")?;
        let users = people("SELECT id, name FROM srv_user ORDER BY created_at")?;
        tx.commit()?;
        Ok(PullResponse { changes, audit, conflicts, devices, users, cursor, audit_cursor, more: more_changes || more_audit })
    }

    fn files_dir(&self) -> std::path::PathBuf {
        let db = self.conn.path().map(std::path::PathBuf::from).unwrap_or_default();
        db.parent().map(|d| d.join("server-files")).unwrap_or_else(|| "server-files".into())
    }

    fn files_key(&self) -> Result<[u8; 32]> {
        use rand::RngCore;
        let existing: Option<String> = self.conn.query_row("SELECT value FROM srv_meta WHERE key = 'files_key'", [], |r| r.get(0)).optional()?;
        let h = match existing {
            Some(h) => h,
            None => {
                let mut k = [0u8; 32];
                rand::rngs::OsRng.fill_bytes(&mut k);
                let h = hex::encode(k);
                self.conn.execute("INSERT INTO srv_meta (key, value) VALUES ('files_key', ?1)", [&h])?;
                h
            }
        };
        hex::decode(h).ok().and_then(|b| b.try_into().ok()).ok_or(Error::CorruptVault("server files key".into()))
    }

    pub fn blobs_missing(&self, device_id: &str, shas: &[String]) -> Result<Vec<String>> {
        Self::check_device(&self.conn.unchecked_transaction()?, device_id)?;
        let dir = self.files_dir();
        Ok(shas.iter().filter(|s| crate::documents::blob_path(&dir, s).map(|p| !p.exists()).unwrap_or(false)).cloned().collect())
    }

    /// Stores a document file sent by a computer, after checking its fingerprint.
    pub fn put_blob(&self, device_id: &str, sha: &str, content: &[u8]) -> Result<()> {
        Self::check_device(&self.conn.unchecked_transaction()?, device_id)?;
        if crate::documents::sha256_hex(content) != sha {
            return Err(refused("blob_mismatch"));
        }
        if content.len() as i64 > crate::entities::MAX_FILE_BYTES {
            return Err(refused("too_large"));
        }
        crate::documents::store_blob(&self.files_dir(), &self.files_key()?, content)?;
        Ok(())
    }

    pub fn get_blob(&self, device_id: &str, sha: &str) -> Result<Option<Vec<u8>>> {
        Self::check_device(&self.conn.unchecked_transaction()?, device_id)?;
        crate::documents::read_blob(&self.files_dir(), &self.files_key()?, sha)
    }

    /// The firm's current data as {entity: {id: {field: value}}}, for checks and tests.
    pub fn snapshot(&self) -> Result<Map<String, Value>> {
        let mut out = Map::new();
        let mut stmt = self.conn.prepare("SELECT entity, entity_id, field, value FROM srv_field ORDER BY entity, entity_id, field")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?;
        for row in rows {
            let (entity, id, field, value) = row?;
            let e = out.entry(entity).or_insert_with(|| json!({})).as_object_mut().expect("object");
            let r = e.entry(id).or_insert_with(|| json!({})).as_object_mut().expect("object");
            r.insert(field, serde_json::from_str(&value)?);
        }
        Ok(out)
    }

    pub fn open_conflicts(&self) -> Result<Vec<ConflictInfo>> {
        let tx = self.conn.unchecked_transaction()?;
        open_conflicts(&tx)
    }
}

fn open_conflicts(tx: &Transaction) -> Result<Vec<ConflictInfo>> {
    let mut stmt = tx.prepare(
        "SELECT id, entity, entity_id, field, server_value, client_value, device_id, created_at
         FROM srv_conflict WHERE status = 'open' ORDER BY id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?,
            r.get::<_, String>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(6)?, r.get::<_, i64>(7)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, entity, entity_id, field, sv, cv, device_id, created_at) = row?;
        out.push(ConflictInfo {
            id, entity, entity_id, field, device_id, created_at,
            server_value: serde_json::from_str(&sv)?, client_value: serde_json::from_str(&cv)?,
        });
    }
    Ok(out)
}

fn apply_op(tx: &Transaction, device_id: &str, op: &Op) -> Result<OpResult> {
    if let Some(stored) = tx.query_row("SELECT result FROM srv_op WHERE op_id = ?1", [&op.op_id], |r| r.get::<_, String>(0)).optional()? {
        let mut r: OpResult = serde_json::from_str(&stored)?;
        r.status = "duplicate".into();
        return Ok(r);
    }
    // Entity and field names end up in SQL on every computer: only known ones pass.
    let e = entities::entity(&op.entity)?;
    for k in op.fields.keys() {
        if k != "deleted_at" && !e.fields.iter().any(|f| f.name == k) {
            return Err(Error::Validation { field: k.clone(), code: "unknown_field" });
        }
    }
    tx.execute(
        "INSERT OR IGNORE INTO srv_row (entity, entity_id, created_at, created_by, device_id) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![op.entity, op.entity_id, op.meta.created_at, op.meta.created_by, op.meta.device_id],
    )?;
    let mut log = Map::new();
    let mut conflicts = Vec::new();
    for (field, value) in &op.fields {
        let base = op.base.get(field).and_then(Value::as_str);
        let current: Option<(String, String)> = tx
            .query_row(
                "SELECT value, hlc FROM srv_field WHERE entity = ?1 AND entity_id = ?2 AND field = ?3",
                params![op.entity, op.entity_id, field],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let accept = match &current {
            None => true,
            Some((_, hlc)) => base == Some(hlc.as_str()),
        };
        if accept {
            tx.execute(
                "INSERT INTO srv_field (entity, entity_id, field, value, hlc) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (entity, entity_id, field) DO UPDATE SET value = excluded.value, hlc = excluded.hlc",
                params![op.entity, op.entity_id, field, value.to_string(), op.hlc],
            )?;
            log.insert(field.clone(), json!({ "value": value, "hlc": op.hlc }));
            continue;
        }
        let (cur_value, cur_hlc) = current.expect("checked above");
        let cur: Value = serde_json::from_str(&cur_value)?;
        if &cur == value {
            continue; // both computers made the same change
        }
        tx.execute(
            "INSERT INTO srv_conflict (entity, entity_id, field, server_value, client_value, device_id, op_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![op.entity, op.entity_id, field, cur_value, value.to_string(), device_id, op.op_id, now_ms()],
        )?;
        // Re-send the server's value so the computer whose change lost converges.
        log.insert(field.clone(), json!({ "value": cur, "hlc": cur_hlc }));
        conflicts.push(field.clone());
    }
    for id in &op.resolves {
        tx.execute(
            "UPDATE srv_conflict SET status = 'resolved', resolved_by = ?1, resolved_at = ?2 WHERE id = ?3 AND status = 'open'",
            params![device_id, now_ms(), id],
        )?;
    }
    if !log.is_empty() {
        tx.execute(
            "INSERT INTO srv_log (entity, entity_id, fields, device_id, op_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![op.entity, op.entity_id, Value::Object(log).to_string(), device_id, op.op_id],
        )?;
    }
    let result = OpResult { op_id: op.op_id.clone(), status: if conflicts.is_empty() { "applied" } else { "conflict" }.into(), conflicts };
    tx.execute(
        "INSERT INTO srv_op (op_id, device_id, received_at, result) VALUES (?1, ?2, ?3, ?4)",
        params![op.op_id, device_id, now_ms(), serde_json::to_string(&result)?],
    )?;
    Ok(result)
}

/// Appends one audit event to the server's copy of that computer's chain. The chain
/// must continue exactly (next number, previous hash, correct hash); an event already
/// held is acknowledged again, a different event with the same number is refused.
fn append_audit(tx: &Transaction, e: &AuditEvent) -> Result<i64> {
    if let Some((seq, hash)) = tx
        .query_row("SELECT seq, hash FROM srv_audit WHERE device_id = ?1 AND device_seq = ?2", params![e.device_id, e.device_seq], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .optional()?
    {
        return if hash == e.hash { Ok(seq) } else { Err(refused("audit_mismatch")) };
    }
    let last: Option<(i64, String)> = tx
        .query_row("SELECT device_seq, hash FROM srv_audit WHERE device_id = ?1 ORDER BY device_seq DESC LIMIT 1", [&e.device_id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    let (expected_seq, expected_prev) = match last {
        Some((s, h)) => (s + 1, h),
        None => (1, GENESIS_HASH.to_string()),
    };
    if e.device_seq != expected_seq || e.prev_hash != expected_prev || compute_hash(e) != e.hash {
        return Err(refused("audit_chain"));
    }
    tx.execute(
        "INSERT INTO srv_audit (device_id, device_seq, at, actor, action, entity, entity_id, payload_hash, prev_hash, hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![e.device_id, e.device_seq, e.at, e.actor, e.action, e.entity, e.entity_id, e.payload_hash, e.prev_hash, e.hash],
    )?;
    Ok(tx.last_insert_rowid())
}
