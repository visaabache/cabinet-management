//! Offline core of the cabinet management system: key vault, encrypted database,
//! migrations and audit log. No UI code lives here; the Tauri app calls this crate.

pub mod audit;
pub mod calendar;
pub mod conflicts;
pub mod db;
pub mod entities;
pub mod error;
pub mod hlc;
pub mod license;
pub mod normalize;
pub mod vault;

use rusqlite::{Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub use error::{Error, Result};
pub use vault::{KdfParams, RecoveryKey, VaultFile};

const VAULT_FILE: &str = "vault.json";
const DB_FILE: &str = "cabinet.db";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VaultStatus {
    /// First run: nothing has been set up in this folder.
    NotCreated,
    /// A vault exists and must be unlocked.
    Locked,
}

/// Where the vault and database live (the app passes its data directory).
#[derive(Clone, Debug)]
pub struct DataDir(PathBuf);

impl DataDir {
    pub fn new(dir: impl Into<PathBuf>) -> DataDir {
        DataDir(dir.into())
    }
    pub fn vault_path(&self) -> PathBuf {
        self.0.join(VAULT_FILE)
    }
    pub fn db_path(&self) -> PathBuf {
        self.0.join(DB_FILE)
    }
    pub fn status(&self) -> VaultStatus {
        if self.vault_path().exists() {
            VaultStatus::Locked
        } else {
            VaultStatus::NotCreated
        }
    }
}

/// Largest logo accepted, as a data URL (about 220 KB of image).
pub const MAX_LOGO_BYTES: usize = 300_000;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct FirmProfile {
    pub name: String,
    pub logo: Option<String>,
}

/// An unlocked database. Dropping it closes the connection (locks the app).
pub struct Session {
    pub conn: Connection,
    pub device_id: String,
    /// The person this installation belongs to; recorded as the actor of every change.
    pub user_id: String,
    pub user_name: String,
    vault: VaultFile,
    dir: DataDir,
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// First run: creates the vault and the encrypted database. Returns the session and the
/// recovery key, which must be shown to the user exactly once.
pub fn create(dir: &DataDir, password: &str, device_name: &str, owner_name: &str, kdf: KdfParams) -> Result<(Session, RecoveryKey)> {
    if dir.vault_path().exists() || dir.db_path().exists() {
        return Err(Error::VaultExists);
    }
    std::fs::create_dir_all(&dir.0)?;
    let (vault, dek, recovery) = VaultFile::create(password, kdf)?;
    let result = create_database(dir, vault, &dek, device_name, owner_name);
    if result.is_err() {
        // Do not leave a half-created database behind: it would block a retry.
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", dir.db_path().display()));
        }
    }
    result.map(|session| (session, recovery))
}

fn create_database(dir: &DataDir, vault: VaultFile, dek: &vault::Dek, device_name: &str, owner_name: &str) -> Result<Session> {
    let mut conn = db::open_encrypted(&dir.db_path(), dek)?;
    db::migrate(&mut conn)?;
    let device_id = uuid::Uuid::now_v7().to_string();
    let user_id = uuid::Uuid::now_v7().to_string();
    let owner_name = owner_name.trim();
    let owner_name = if owner_name.is_empty() { "Owner" } else { owner_name };
    let now = now_ms();
    {
        let tx = conn.transaction()?;
        tx.execute("INSERT INTO device (id, name, created_at) VALUES (?1, ?2, ?3)", (&device_id, device_name, now))?;
        tx.execute("INSERT INTO user_profile (id, name, created_at) VALUES (?1, ?2, ?3)", (&user_id, owner_name, now))?;
        tx.execute(
            "INSERT INTO app_meta (key, value) VALUES ('device_id', ?1), ('db_id', ?2), ('user_id', ?3), ('user_name', ?4)",
            (&device_id, &vault.db_id, &user_id, owner_name),
        )?;
        audit::append(&tx, &device_id, now, audit::NewEvent {
            actor: &user_id,
            action: "vault.created",
            entity: Some("device"),
            entity_id: Some(&device_id),
            payload: Some(&serde_json::json!({ "device_name": device_name })),
        })?;
        tx.commit()?;
    }
    // Save the vault only once the database exists, so a failure leaves no vault
    // pointing at a missing database.
    vault.save(&dir.vault_path())?;
    Ok(Session { conn, device_id, user_id, user_name: owner_name.to_string(), vault, dir: dir.clone() })
}

pub fn unlock(dir: &DataDir, password: &str) -> Result<Session> {
    let vault = VaultFile::load(&dir.vault_path())?;
    let dek = vault.unlock_with_password(password)?;
    let session = open_session(dir, vault, &dek)?;
    session.audit("session.unlocked", None)?;
    Ok(session)
}

/// Unlocks with the recovery key and sets a new password in the same step.
pub fn recover(dir: &DataDir, recovery_key: &str, new_password: &str) -> Result<Session> {
    let mut vault = VaultFile::load(&dir.vault_path())?;
    let dek = vault.unlock_with_recovery(recovery_key)?;
    vault.set_password(&dek, new_password)?;
    let session = open_session(dir, vault, &dek)?;
    session.vault.save(&dir.vault_path())?;
    session.audit("vault.recovered", None)?;
    Ok(session)
}

fn open_session(dir: &DataDir, vault: VaultFile, dek: &vault::Dek) -> Result<Session> {
    let mut conn = db::open_encrypted(&dir.db_path(), dek)?;
    db::migrate(&mut conn)?;
    let db_id: String = conn.query_row("SELECT value FROM app_meta WHERE key = 'db_id'", [], |r| r.get(0))?;
    if db_id != vault.db_id {
        return Err(Error::CorruptVault("vault does not belong to this database".into()));
    }
    let meta = |key: &str| -> Result<Option<String>> {
        Ok(conn.query_row("SELECT value FROM app_meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    };
    let device_id = meta("device_id")?.ok_or_else(|| Error::CorruptVault("device id missing".into()))?;
    let user_id = meta("user_id")?.unwrap_or_else(|| "owner".to_string());
    let user_name = meta("user_name")?.unwrap_or_else(|| "Owner".to_string());
    Ok(Session { conn, device_id, user_id, user_name, vault, dir: dir.clone() })
}

impl Session {
    pub fn change_password(&mut self, current: &str, new_password: &str) -> Result<()> {
        let dek = self.vault.unlock_with_password(current)?;
        let mut vault = self.vault.clone();
        vault.set_password(&dek, new_password)?;
        vault.save(&self.dir.vault_path())?;
        self.vault = vault;
        self.audit("vault.password_changed", None)?;
        Ok(())
    }

    /// Records an event by this installation's owner.
    pub fn audit(&self, action: &str, payload: Option<&serde_json::Value>) -> Result<audit::AuditEvent> {
        audit::append(&self.conn, &self.device_id, now_ms(), audit::NewEvent {
            actor: &self.user_id, action, entity: None, entity_id: None, payload,
        })
    }

    pub fn create(&mut self, entity: &str, input: &serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Map<String, serde_json::Value>> {
        self.ensure_writable()?;
        protected(entity)?;
        let ctx = entities::Ctx { device_id: &self.device_id, actor: &self.user_id };
        entities::create(&mut self.conn, &ctx, entity, input)
    }

    pub fn update(&mut self, entity: &str, id: &str, changes: &serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Map<String, serde_json::Value>> {
        self.ensure_writable()?;
        protected(entity)?;
        let ctx = entities::Ctx { device_id: &self.device_id, actor: &self.user_id };
        entities::update(&mut self.conn, &ctx, entity, id, changes)
    }

    pub fn delete(&mut self, entity: &str, id: &str) -> Result<()> {
        self.ensure_writable()?;
        protected(entity)?;
        let ctx = entities::Ctx { device_id: &self.device_id, actor: &self.user_id };
        entities::delete(&mut self.conn, &ctx, entity, id)
    }

    pub fn get(&self, entity: &str, id: &str) -> Result<Option<serde_json::Map<String, serde_json::Value>>> {
        entities::get(&self.conn, entity, id)
    }

    pub fn list(&self, entity: &str, query: &entities::ListQuery) -> Result<Vec<serde_json::Map<String, serde_json::Value>>> {
        entities::list(&self.conn, entity, query)
    }

    /// The firm's name and logo, shown inside the app (ADR-0007).
    pub fn firm_profile(&self) -> Result<FirmProfile> {
        let get = |key: &str| -> Result<Option<String>> {
            Ok(self.conn.query_row("SELECT value FROM app_meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
        };
        Ok(FirmProfile { name: get("firm_name")?.unwrap_or_default(), logo: get("firm_logo")? })
    }

    /// Updates the firm profile. The logo is a small PNG, JPEG or WebP image as a data URL.
    pub fn set_firm_profile(&mut self, name: &str, logo: Option<&str>) -> Result<FirmProfile> {
        self.ensure_writable()?;
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Validation { field: "firm_name".into(), code: "required" });
        }
        if name.chars().count() > 120 {
            return Err(Error::Validation { field: "firm_name".into(), code: "too_long" });
        }
        if let Some(logo) = logo {
            let ok_type = ["data:image/png;base64,", "data:image/jpeg;base64,", "data:image/webp;base64,"]
                .iter()
                .any(|p| logo.starts_with(p));
            if !ok_type {
                return Err(Error::Validation { field: "firm_logo".into(), code: "invalid" });
            }
            if logo.len() > MAX_LOGO_BYTES {
                return Err(Error::Validation { field: "firm_logo".into(), code: "too_long" });
            }
        }
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO app_meta (key, value) VALUES ('firm_name', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [name],
        )?;
        match logo {
            Some(l) => tx.execute(
                "INSERT INTO app_meta (key, value) VALUES ('firm_logo', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                [l],
            )?,
            None => tx.execute("DELETE FROM app_meta WHERE key = 'firm_logo'", [])?,
        };
        audit::append(&tx, &self.device_id, now_ms(), audit::NewEvent {
            actor: &self.user_id,
            action: "firm.profile_updated",
            entity: None,
            entity_id: None,
            payload: Some(&serde_json::json!({ "name": name, "logo_bytes": logo.map(str::len) })),
        })?;
        tx.commit()?;
        self.firm_profile()
    }

    fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM app_meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    /// Licence status at a given time (ADR-0007).
    pub fn license_status_at(&self, now: i64) -> Result<license::Status> {
        let installed: i64 = self.conn.query_row("SELECT created_at FROM device WHERE id = ?1", [&self.device_id], |r| r.get(0))?;
        let latest: i64 = self.conn.query_row("SELECT coalesce(max(at), 0) FROM audit_event", [], |r| r.get(0))?;
        let stored = self.meta("license")?;
        // A stored licence was verified when it was activated; it is re-checked against
        // the built-in key here so a licence edited in the database is not accepted.
        let lic = match (stored, license::VENDOR_PUBLIC_KEY, self.meta("license_key")?) {
            (Some(text), Some(key), _) => license::verify(&text, key).ok(),
            (Some(text), None, Some(test_key)) if cfg!(debug_assertions) => license::verify(&text, &test_key).ok(),
            _ => None,
        };
        Ok(license::status(lic, installed, now, latest))
    }

    pub fn license_status(&self) -> Result<license::Status> {
        self.license_status_at(now_ms())
    }

    fn ensure_writable(&self) -> Result<()> {
        if self.license_status()?.writable() { Ok(()) } else { Err(Error::ReadOnly) }
    }

    /// Checks and stores a licence. Allowed even when read-only, so a lapsed
    /// subscription can be renewed.
    pub fn activate_license(&mut self, text: &str) -> Result<license::Status> {
        let key = license::VENDOR_PUBLIC_KEY
            .ok_or(Error::Validation { field: "license".into(), code: "no_vendor_key" })?;
        self.store_license(text, key, None)
    }

    /// Test builds only: activates against a given public key instead of the built-in one.
    #[cfg(debug_assertions)]
    pub fn activate_license_with_key(&mut self, text: &str, public_key_hex: &str) -> Result<license::Status> {
        self.store_license(text, public_key_hex, Some(public_key_hex))
    }

    fn store_license(&mut self, text: &str, key: &str, test_key: Option<&str>) -> Result<license::Status> {
        let lic = license::verify(text, key)?;
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO app_meta (key, value) VALUES ('license', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value", [text.trim()])?;
        if let Some(k) = test_key {
            tx.execute("INSERT INTO app_meta (key, value) VALUES ('license_key', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value", [k])?;
        }
        audit::append(&tx, &self.device_id, now_ms(), audit::NewEvent {
            actor: &self.user_id,
            action: "license.activated",
            entity: None,
            entity_id: None,
            payload: Some(&serde_json::json!({ "license_id": lic.id, "expires": lic.expires, "seats": lic.seats })),
        })?;
        tx.commit()?;
        self.license_status()
    }

    /// Runs a conflict-of-interest check (M2) and keeps it, with its results, as a
    /// record of the firm's diligence. It starts undecided.
    pub fn run_conflict_check(&mut self, subject: &str, parties: &[conflicts::Party]) -> Result<serde_json::Map<String, serde_json::Value>> {
        self.ensure_writable()?;
        let parties = conflicts::clean_parties(parties)?;
        let results = conflicts::search(&self.conn, &parties)?;
        let hit_count: usize = results.iter().map(|r| r.hits.len()).sum();
        let conflict_count: usize = results.iter().map(|r| r.hits.iter().filter(|h| h.conflict).count()).sum();
        let input = serde_json::json!({
            "subject": subject,
            "parties": serde_json::to_string(&parties)?,
            "results": serde_json::to_string(&results)?,
            "hit_count": hit_count,
            "conflict_count": conflict_count,
        });
        let ctx = entities::Ctx { device_id: &self.device_id, actor: &self.user_id };
        entities::create(&mut self.conn, &ctx, "conflict_check", input.as_object().expect("object"))
    }

    /// Records the lawyer's decision on a check. Going ahead despite a conflict
    /// ("proceed") needs a note, e.g. the client's written consent.
    pub fn decide_conflict_check(&mut self, id: &str, decision: &str, note: &str, matter_id: Option<&str>) -> Result<serde_json::Map<String, serde_json::Value>> {
        self.ensure_writable()?;
        let check = entities::get(&self.conn, "conflict_check", id)?.ok_or(Error::NotFound)?;
        if decision == "pending" {
            return Err(Error::Validation { field: "decision".into(), code: "required" });
        }
        let conflicts = check.get("conflict_count").and_then(serde_json::Value::as_i64).unwrap_or(0);
        if decision == "proceed" && note.trim().is_empty() {
            return Err(Error::Validation { field: "decision_note".into(), code: "required" });
        }
        if decision == "clear" && conflicts > 0 && note.trim().is_empty() {
            // Calling a flagged check clear means the lawyer judged the hits unrelated:
            // say why.
            return Err(Error::Validation { field: "decision_note".into(), code: "required" });
        }
        let changes = serde_json::json!({ "decision": decision, "decision_note": note, "matter_id": matter_id });
        let ctx = entities::Ctx { device_id: &self.device_id, actor: &self.user_id };
        entities::update(&mut self.conn, &ctx, "conflict_check", id, changes.as_object().expect("object"))
    }

    /// Due date for a deadline rule from a starting date (M6). Reads only.
    pub fn compute_deadline(&self, rule_id: &str, starts_on: &str) -> Result<calendar::Computed> {
        calendar::compute_with_rule(&self.conn, rule_id, starts_on)
    }

    /// Hearings and deadlines between two dates, plus open deadlines already past.
    pub fn agenda(&self, from: &str, to: &str, today: &str) -> Result<Vec<calendar::AgendaItem>> {
        calendar::agenda(&self.conn, from, to, today)
    }

    /// Activity log: who changed what, when, on which computer.
    pub fn activity(&self, q: &audit::LogQuery) -> Result<Vec<audit::LogEntry>> {
        audit::list(&self.conn, q)
    }

    pub fn verify_audit(&self) -> Result<audit::VerifyReport> {
        audit::verify(&self.conn)
    }

    pub fn data_dir(&self) -> &Path {
        &self.dir.0
    }
}

/// Records written only through their own methods (conflict checks are run and decided,
/// never edited or deleted).
fn protected(entity: &str) -> Result<()> {
    if entity == "conflict_check" {
        return Err(Error::Validation { field: "entity".into(), code: "protected" });
    }
    Ok(())
}
