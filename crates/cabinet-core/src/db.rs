//! Encrypted database (SQLCipher) and schema migrations.

use rusqlite::Connection;
use std::path::Path;

use crate::error::{Error, Result};
use crate::vault::Dek;

/// Ordered schema migrations. Never edit a migration that has shipped; add a new one.
const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_foundation.sql")),
    (2, include_str!("../migrations/0002_core_entities.sql")),
    (3, include_str!("../migrations/0003_people_on_audit.sql")),
    (4, include_str!("../migrations/0004_conflict_check.sql")),
    (5, include_str!("../migrations/0005_calendar.sql")),
    (6, include_str!("../migrations/0006_sync_client.sql")),
    (7, include_str!("../migrations/0007_documents.sql")),
    (8, include_str!("../migrations/0008_drafts.sql")),
    (9, include_str!("../migrations/0009_money.sql")),
];

/// Opens (or creates) the SQLCipher database with the raw 256-bit key and checks that
/// the key is right before returning.
pub fn open_encrypted(path: &Path, dek: &Dek) -> Result<Connection> {
    // SQLCipher's codec setup is not safe when several connections are keyed at the
    // same moment (seen as a spurious "PRAGMA key" error with parallel tests), so
    // keying and the first read are done one connection at a time.
    static KEYING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = KEYING.lock().unwrap_or_else(|e| e.into_inner());
    let conn = Connection::open(path)?;
    // Raw key form: x'<64 hex>' skips SQLCipher's own KDF; the DEK is already random.
    // The key is hex only, so formatting it into the pragma cannot inject SQL.
    let key_hex = zeroize::Zeroizing::new(hex::encode(dek.as_ref()));
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", key_hex.as_str()))?;
    // Reading the schema fails with "file is not a database" when the key is wrong.
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| Error::DatabaseKeyMismatch)?;
    drop(_guard);
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;
         PRAGMA secure_delete = ON;",
    )?;
    Ok(conn)
}

/// Applies pending migrations in order, each in its own transaction. Safe to call on
/// every start.
pub fn migrate(conn: &mut Connection) -> Result<i64> {
    migrate_list(conn, MIGRATIONS)
}

/// Applies a list of (version, SQL) migrations; used for the app and the sync server.
pub fn migrate_list(conn: &mut Connection, list: &[(i64, &str)]) -> Result<i64> {
    let mut current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (version, sql) in list {
        if *version <= current {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute_batch(&format!("PRAGMA user_version = {version};"))?;
        tx.commit()?;
        current = *version;
    }
    Ok(current)
}

pub fn latest_version() -> i64 {
    MIGRATIONS.last().map(|(v, _)| *v).unwrap_or(0)
}
