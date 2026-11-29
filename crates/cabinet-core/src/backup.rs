//! M10: backups and restore.
//!
//! A backup is one `.mizanbak` file: a short header, a JSON manifest, the vault file and
//! a copy of the database made with `VACUUM INTO` (a consistent snapshot, still
//! encrypted with the same key). Opening a backup needs the password that was in use
//! when it was made, or the recovery key.
//!
//! Layout: `MIZANBK1` | manifest length (u32 LE) | manifest JSON | vault | database |
//! the document files, as stored (each still encrypted; format 2, M5).

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::vault::VaultFile;
use crate::{db, now_ms, DataDir};

const MAGIC: &[u8; 8] = b"MIZANBK1";
pub const EXTENSION: &str = "mizanbak";
/// Backups kept in the folder unless the firm chooses another number.
pub const DEFAULT_KEEP: u32 = 14;
/// Automatic backups run when the last one is older than this.
pub const AUTO_INTERVAL_MS: i64 = 24 * 3_600_000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub format: u32,
    pub created_at: i64,
    pub db_id: String,
    pub device_name: String,
    pub firm_name: String,
    pub schema_version: i64,
    pub vault_len: u64,
    pub db_len: u64,
    pub db_sha256: String,
    /// Document files that follow the database, in order (format 2).
    #[serde(default)]
    pub blobs: Vec<BlobEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlobEntry {
    pub sha256: String,
    pub len: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct BackupInfo {
    pub path: String,
    pub file_name: String,
    pub bytes: u64,
    pub created_at: i64,
}

fn bad(code: &'static str) -> Error {
    Error::Validation { field: "backup".into(), code }
}

/// File name for a backup taken at `ms`: sorts by date, and the database id keeps
/// backups of different installations apart in a shared folder.
pub fn file_name(ms: i64, db_id: &str) -> String {
    let day = ms.div_euclid(86_400_000);
    let secs = ms.rem_euclid(86_400_000) / 1000;
    let short: String = db_id.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
    format!(
        "Mizan-{}_{:02}{:02}{:02}{:03}-{short}.{EXTENSION}",
        crate::calendar::date_from_day(day), secs / 3600, secs / 60 % 60, secs % 60, ms.rem_euclid(1000)
    )
}

/// Writes a backup of the open database, and the document files it refers to, into
/// `dest_dir`. Files are copied as stored (encrypted) and streamed, never all held in
/// memory. The backup appears under its final name only once complete and checked.
pub fn write(conn: &Connection, vault: &VaultFile, dest_dir: &Path, device_name: &str, firm_name: &str, files_dir: &Path, blobs: &[String]) -> Result<BackupInfo> {
    use std::io::Write;
    std::fs::create_dir_all(dest_dir)?;
    let created_at = now_ms();
    let name = file_name(created_at, &vault.db_id);
    let snapshot = dest_dir.join(format!(".{name}.db.partial"));
    let partial = dest_dir.join(format!(".{name}.partial"));
    let _ = std::fs::remove_file(&snapshot);
    let result = (|| {
        conn.execute("VACUUM INTO ?1", [snapshot.to_string_lossy().as_ref()])?;
        // The snapshot must open with the same key and be intact before it counts.
        check_snapshot(conn, &snapshot, &vault.db_id)?;
        let db_bytes = std::fs::read(&snapshot)?;
        let vault_bytes = serde_json::to_vec(vault)?;
        let schema_version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let mut entries = Vec::new();
        for sha in blobs {
            let path = crate::documents::blob_path(files_dir, sha)?;
            // A file not yet received from another computer is not on this one.
            if let Ok(meta) = std::fs::metadata(&path) {
                entries.push((BlobEntry { sha256: sha.clone(), len: meta.len() }, path));
            }
        }
        let manifest = Manifest {
            format: 2,
            created_at,
            db_id: vault.db_id.clone(),
            device_name: device_name.to_string(),
            firm_name: firm_name.to_string(),
            schema_version,
            vault_len: vault_bytes.len() as u64,
            db_len: db_bytes.len() as u64,
            db_sha256: hex::encode(Sha256::digest(&db_bytes)),
            blobs: entries.iter().map(|(e, _)| e.clone()).collect(),
        };
        let manifest_bytes = serde_json::to_vec(&manifest)?;
        let mut total = 12 + manifest_bytes.len() as u64 + vault_bytes.len() as u64 + db_bytes.len() as u64;
        {
            let mut f = std::io::BufWriter::new(std::fs::File::create(&partial)?);
            f.write_all(MAGIC)?;
            f.write_all(&(manifest_bytes.len() as u32).to_le_bytes())?;
            f.write_all(&manifest_bytes)?;
            f.write_all(&vault_bytes)?;
            f.write_all(&db_bytes)?;
            for (entry, path) in &entries {
                let mut src = std::fs::File::open(path)?;
                let copied = std::io::copy(&mut std::io::Read::take(&mut src, entry.len), &mut f)?;
                if copied != entry.len {
                    return Err(bad("damaged"));
                }
                total += copied;
            }
            f.flush()?;
            f.into_inner().map_err(|e| Error::Io(e.into_error()))?.sync_all()?;
        }
        let path = dest_dir.join(&name);
        std::fs::rename(&partial, &path)?;
        // Read it back from disk: what counts is what the backup drive holds.
        read(&path)?;
        Ok(BackupInfo { path: path.to_string_lossy().to_string(), file_name: name, bytes: total, created_at })
    })();
    let _ = std::fs::remove_file(&snapshot);
    let _ = std::fs::remove_file(&partial);
    result
}

/// Opens a database copy through the live connection (an attached database without a
/// KEY clause uses the main database's key) and checks it.
pub(crate) fn check_snapshot(conn: &Connection, path: &Path, db_id: &str) -> Result<()> {
    conn.execute("ATTACH DATABASE ?1 AS bk", [path.to_string_lossy().as_ref()])?;
    let check = (|| -> Result<()> {
        let ok: String = conn.query_row("PRAGMA bk.quick_check", [], |r| r.get(0))?;
        let id: String = conn.query_row("SELECT value FROM bk.app_meta WHERE key = 'db_id'", [], |r| r.get(0))?;
        if ok != "ok" || id != db_id { Err(bad("damaged")) } else { Ok(()) }
    })();
    conn.execute("DETACH DATABASE bk", [])?;
    check
}

/// A backup file split into its parts, with the database checksum verified. Document
/// files are not loaded: `blobs_at` is where they start in the file.
pub struct Parsed {
    pub manifest: Manifest,
    pub vault: VaultFile,
    pub db: Vec<u8>,
    pub blobs_at: u64,
}

pub fn read(path: &Path) -> Result<Parsed> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let file_len = f.metadata()?.len();
    let mut head = [0u8; 12];
    if file_len < 12 || f.read_exact(&mut head).is_err() || &head[..8] != MAGIC {
        return Err(bad("not_backup"));
    }
    let mlen = u32::from_le_bytes(head[8..12].try_into().expect("4 bytes")) as u64;
    if mlen > 64 * 1024 * 1024 || 12 + mlen > file_len {
        return Err(bad("damaged"));
    }
    let mut mbytes = vec![0u8; mlen as usize];
    f.read_exact(&mut mbytes).map_err(|_| bad("damaged"))?;
    let manifest: Manifest = serde_json::from_slice(&mbytes).map_err(|_| bad("damaged"))?;
    let blobs_len: u64 = manifest.blobs.iter().map(|b| b.len).sum();
    let blobs_at = 12 + mlen + manifest.vault_len + manifest.db_len;
    if blobs_at + blobs_len != file_len {
        return Err(bad("damaged"));
    }
    let mut vbytes = vec![0u8; manifest.vault_len as usize];
    f.read_exact(&mut vbytes).map_err(|_| bad("damaged"))?;
    let vault: VaultFile = serde_json::from_slice(&vbytes).map_err(|_| bad("damaged"))?;
    let mut db = vec![0u8; manifest.db_len as usize];
    f.read_exact(&mut db).map_err(|_| bad("damaged"))?;
    if hex::encode(Sha256::digest(&db)) != manifest.db_sha256 || vault.db_id != manifest.db_id {
        return Err(bad("damaged"));
    }
    Ok(Parsed { manifest, vault, db, blobs_at })
}

/// Calls `each(sha, sealed bytes)` for every document file in a backup, one at a time.
pub fn for_each_blob(path: &Path, parsed: &Parsed, mut each: impl FnMut(&str, &[u8]) -> Result<()>) -> Result<()> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    f.seek(SeekFrom::Start(parsed.blobs_at))?;
    for entry in &parsed.manifest.blobs {
        let mut buf = vec![0u8; entry.len as usize];
        f.read_exact(&mut buf).map_err(|_| bad("damaged"))?;
        each(&entry.sha256, &buf)?;
    }
    Ok(())
}

/// What a backup file says about itself, without opening it (no password needed).
pub fn inspect(path: &Path) -> Result<Manifest> {
    Ok(read(path)?.manifest)
}

/// Deletes the oldest backups of this database in `dir` beyond `keep`. Other files are
/// never touched.
pub fn prune(dir: &Path, db_id: &str, keep: u32) -> Result<Vec<String>> {
    let short: String = db_id.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
    let suffix = format!("-{short}.{EXTENSION}");
    let mut ours: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("Mizan-") && n.ends_with(&suffix)))
        .collect();
    ours.sort();
    let mut removed = Vec::new();
    while ours.len() > keep.max(1) as usize {
        let old = ours.remove(0);
        std::fs::remove_file(&old)?;
        removed.push(old.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    }
    Ok(removed)
}

/// Restores a backup into `dir`. The password is the one in use when the backup was
/// made (forgotten: restore, then use the recovery key on the unlock screen). Data
/// already in `dir` is kept aside in a sibling folder, never deleted. Returns that
/// folder, if there was one.
pub fn restore(dir: &DataDir, backup: &Path, password: &str) -> Result<Option<PathBuf>> {
    let parsed = read(backup)?;
    let dek = parsed.vault.unlock_with_password(password)?;
    let root = dir.vault_path().parent().map(Path::to_path_buf).ok_or(bad("invalid"))?;
    let parent = root.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&parent)?;

    // Check the database opens with this key before touching anything.
    let staging = parent.join(format!(".mizan-restore-{}", now_ms()));
    std::fs::create_dir_all(&staging)?;
    let staged = DataDir::new(&staging);
    let check = (|| -> Result<()> {
        std::fs::write(staged.db_path(), &parsed.db)?;
        let conn = db::open_encrypted(&staged.db_path(), &dek)?;
        let id: String = conn.query_row("SELECT value FROM app_meta WHERE key = 'db_id'", [], |r| r.get(0))?;
        let ok: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if id != parsed.vault.db_id || ok != "ok" {
            return Err(bad("damaged"));
        }
        let files_key: Option<String> = conn.query_row("SELECT value FROM app_meta WHERE key = 'files_key'", [], |r| r.get(0)).ok();
        drop(conn);
        if !parsed.manifest.blobs.is_empty() {
            let key: [u8; 32] = files_key.and_then(|k| hex::decode(k).ok()).and_then(|b| b.try_into().ok()).ok_or(bad("damaged"))?;
            let files = staging.join("files");
            for_each_blob(backup, &parsed, |sha, sealed| crate::documents::write_sealed(&files, &key, sha, sealed))?;
        }
        parsed.vault.save(&staged.vault_path())?;
        Ok(())
    })();
    if let Err(e) = check {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }

    let set_aside = if root.exists() && std::fs::read_dir(&root)?.next().is_some() {
        let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "data".into());
        let aside = parent.join(format!("{name}.before-restore-{}", now_ms()));
        std::fs::rename(&root, &aside)?;
        Some(aside)
    } else {
        let _ = std::fs::remove_dir(&root);
        None
    };
    std::fs::rename(&staging, &root)?;
    Ok(set_aside)
}
