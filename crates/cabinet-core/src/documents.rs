//! M5: documents attached to matters.
//!
//! The content of every file is stored once, encrypted with AES-256-GCM under a key
//! kept inside the encrypted database, at `files/<2 hex>/<sha256>.bin`. The SHA-256 of
//! the plain content names the file, deduplicates identical uploads and is checked
//! again when the file is read, so a damaged or swapped file is refused. Records
//! (`document`, `document_version`) sync like any other; file contents travel
//! separately (see `net.rs`).

use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::RngCore;
use rusqlite::OptionalExtension;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::entities::MAX_FILE_BYTES;
use crate::error::{Error, Result};
use crate::Session;

const MAGIC: &[u8; 4] = b"MZB1";

fn bad(code: &'static str) -> Error {
    Error::Validation { field: "file".into(), code }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn valid_sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Where the encrypted content of a file lives.
pub fn blob_path(files_dir: &Path, sha: &str) -> Result<PathBuf> {
    if !valid_sha(sha) {
        return Err(bad("invalid"));
    }
    Ok(files_dir.join(&sha[..2]).join(format!("{sha}.bin")))
}

/// Encrypts and stores `bytes`; returns their SHA-256. Storing the same content twice
/// keeps one file.
pub fn store_blob(files_dir: &Path, key: &[u8; 32], bytes: &[u8]) -> Result<String> {
    let sha = sha256_hex(bytes);
    let path = blob_path(files_dir, &sha)?;
    if path.exists() {
        return Ok(sha);
    }
    std::fs::create_dir_all(path.parent().expect("has parent"))?;
    let mut nonce = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let ct = Aes256Gcm::new_from_slice(key).expect("32-byte key")
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: bytes, aad: sha.as_bytes() })
        .expect("encryption");
    let mut out = Vec::with_capacity(16 + ct.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    let tmp = path.with_extension("bin.partial");
    std::fs::write(&tmp, &out)?;
    std::fs::rename(&tmp, &path)?;
    Ok(sha)
}

/// The encrypted file as stored, for backups and sync (no decryption).
pub fn read_sealed(files_dir: &Path, sha: &str) -> Result<Option<Vec<u8>>> {
    let path = blob_path(files_dir, sha)?;
    if !path.exists() {
        return Ok(None);
    }
    Ok(Some(std::fs::read(path)?))
}

/// Stores an already encrypted file received from a backup or another computer, after
/// checking that it decrypts to content with that SHA-256.
pub fn write_sealed(files_dir: &Path, key: &[u8; 32], sha: &str, sealed: &[u8]) -> Result<()> {
    open_sealed(key, sha, sealed)?;
    let path = blob_path(files_dir, sha)?;
    if path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(path.parent().expect("has parent"))?;
    let tmp = path.with_extension("bin.partial");
    std::fs::write(&tmp, sealed)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

fn open_sealed(key: &[u8; 32], sha: &str, sealed: &[u8]) -> Result<Vec<u8>> {
    if sealed.len() < 16 + 16 || &sealed[..4] != MAGIC {
        return Err(bad("damaged"));
    }
    let plain = Aes256Gcm::new_from_slice(key).expect("32-byte key")
        .decrypt(Nonce::from_slice(&sealed[4..16]), Payload { msg: &sealed[16..], aad: sha.as_bytes() })
        .map_err(|_| bad("damaged"))?;
    if sha256_hex(&plain) != sha {
        return Err(bad("damaged"));
    }
    Ok(plain)
}

pub fn read_blob(files_dir: &Path, key: &[u8; 32], sha: &str) -> Result<Option<Vec<u8>>> {
    match read_sealed(files_dir, sha)? {
        Some(sealed) => open_sealed(key, sha, &sealed).map(Some),
        None => Ok(None),
    }
}

/// A content type from the file name, for opening with the right program.
pub fn mime_for(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "odt" => "application/vnd.oasis.opendocument.text",
        "txt" => "text/plain",
        "rtf" => "application/rtf",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "tif" | "tiff" => "image/tiff",
        "heic" => "image/heic",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "mp4" => "video/mp4",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

/// Keeps a file name safe to write to disk: no folders, no reserved characters.
pub fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let cleaned: String = base.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let cleaned = cleaned.trim_matches(|c: char| c == '.' || c.is_whitespace()).to_string();
    if cleaned.is_empty() { "document".into() } else { cleaned.chars().take(180).collect() }
}

impl Session {
    pub fn files_dir(&self) -> PathBuf {
        self.data_dir().join("files")
    }

    /// The key for stored files, kept inside this computer's encrypted database (and so
    /// inside its backups). Each computer has its own: between computers file contents
    /// travel decrypted inside sealed messages and are encrypted again on arrival.
    pub fn files_key(&self) -> Result<[u8; 32]> {
        let existing: Option<String> = self.conn.query_row("SELECT value FROM app_meta WHERE key = 'files_key'", [], |r| r.get(0)).optional()?;
        let hex_key = match existing {
            Some(k) => k,
            None => {
                let mut k = [0u8; 32];
                rand::rngs::OsRng.fill_bytes(&mut k);
                let h = hex::encode(k);
                self.conn.execute("INSERT INTO app_meta (key, value) VALUES ('files_key', ?1)", [&h])?;
                h
            }
        };
        hex::decode(&hex_key).ok().and_then(|b| b.try_into().ok()).ok_or(Error::CorruptVault("files key".into()))
    }

    fn check_file(bytes: &[u8]) -> Result<()> {
        if bytes.is_empty() {
            return Err(bad("empty"));
        }
        if bytes.len() as i64 > MAX_FILE_BYTES {
            return Err(bad("too_large"));
        }
        Ok(())
    }

    /// Adds a document to a matter with its first version.
    pub fn add_document(&mut self, matter_id: &str, title: &str, kind: &str, doc_date: Option<&str>, file_name: &str, bytes: &[u8]) -> Result<Map<String, Value>> {
        self.ensure_writable_pub()?;
        Self::check_file(bytes)?;
        let file_name = safe_file_name(file_name);
        let sha = store_blob(&self.files_dir(), &self.files_key()?, bytes)?;
        let title = if title.trim().is_empty() { file_name.rsplit_once('.').map(|(b, _)| b).unwrap_or(&file_name).to_string() } else { title.trim().to_string() };
        let input = json!({
            "matter_id": matter_id, "title": title, "kind": kind, "doc_date": doc_date,
            "current_version": 1, "file_name": file_name, "mime": mime_for(&file_name), "size": bytes.len(), "sha256": sha,
        });
        let ctx = crate::entities::Ctx { device_id: &self.device_id, actor: &self.user_id };
        let doc = crate::entities::create(&mut self.conn, &ctx, "document", input.as_object().expect("object"))?;
        let version = json!({
            "document_id": doc["id"], "version_no": 1, "file_name": file_name, "mime": mime_for(&file_name), "size": bytes.len(), "sha256": sha,
        });
        crate::entities::create(&mut self.conn, &ctx, "document_version", version.as_object().expect("object"))?;
        Ok(doc)
    }

    /// Adds a new version of a document (e.g. the file edited and saved again).
    pub fn add_document_version(&mut self, document_id: &str, file_name: &str, bytes: &[u8], note: Option<&str>) -> Result<Map<String, Value>> {
        self.ensure_writable_pub()?;
        Self::check_file(bytes)?;
        let doc = crate::entities::get(&self.conn, "document", document_id)?.ok_or(Error::NotFound)?;
        let file_name = safe_file_name(file_name);
        let sha = store_blob(&self.files_dir(), &self.files_key()?, bytes)?;
        let next: i64 = self.conn.query_row(
            "SELECT coalesce(max(version_no), 0) + 1 FROM document_version WHERE document_id = ?1", [document_id], |r| r.get(0),
        )?;
        let ctx = crate::entities::Ctx { device_id: &self.device_id, actor: &self.user_id };
        let version = json!({
            "document_id": document_id, "version_no": next, "file_name": file_name, "mime": mime_for(&file_name),
            "size": bytes.len(), "sha256": sha, "note": note,
        });
        crate::entities::create(&mut self.conn, &ctx, "document_version", version.as_object().expect("object"))?;
        let changes = json!({ "current_version": next, "file_name": file_name, "mime": mime_for(&file_name), "size": bytes.len(), "sha256": sha });
        let _ = doc;
        crate::entities::update(&mut self.conn, &ctx, "document", document_id, changes.as_object().expect("object"))
    }

    /// The content of a version (or of the current version when `version_id` is None).
    /// Returns None when the file has not reached this computer yet.
    pub fn document_content(&self, document_id: &str, version_id: Option<&str>) -> Result<Option<(String, Vec<u8>)>> {
        let (file_name, sha): (String, String) = match version_id {
            Some(v) => self.conn.query_row(
                "SELECT file_name, sha256 FROM document_version WHERE id = ?1 AND document_id = ?2 AND deleted_at IS NULL",
                [v, document_id], |r| Ok((r.get(0)?, r.get(1)?)),
            ).optional()?.ok_or(Error::NotFound)?,
            None => self.conn.query_row(
                "SELECT file_name, sha256 FROM document WHERE id = ?1 AND deleted_at IS NULL", [document_id], |r| Ok((r.get(0)?, r.get(1)?)),
            ).optional()?.ok_or(Error::NotFound)?,
        };
        Ok(read_blob(&self.files_dir(), &self.files_key()?, &sha)?.map(|b| (safe_file_name(&file_name), b)))
    }

    /// Every stored file this database refers to (for backups and sync).
    pub fn referenced_blobs(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT DISTINCT sha256 FROM document_version WHERE deleted_at IS NULL ORDER BY sha256")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Files referenced here but not yet on this computer.
    pub fn missing_blobs(&self) -> Result<Vec<String>> {
        let dir = self.files_dir();
        Ok(self.referenced_blobs()?.into_iter().filter(|s| blob_path(&dir, s).map(|p| !p.exists()).unwrap_or(false)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blobs_round_trip_dedupe_and_refuse_damage() {
        let dir = tempfile::tempdir().unwrap();
        let key = [9u8; 32];
        let sha = store_blob(dir.path(), &key, b"judgment text").unwrap();
        assert_eq!(store_blob(dir.path(), &key, b"judgment text").unwrap(), sha);
        assert_eq!(read_blob(dir.path(), &key, &sha).unwrap().unwrap(), b"judgment text");
        // The stored file is not readable as is.
        let raw = std::fs::read(blob_path(dir.path(), &sha).unwrap()).unwrap();
        assert!(!raw.windows(8).any(|w| w == b"judgment"));
        // A flipped byte or the wrong key is refused.
        let mut broken = raw.clone();
        let n = broken.len() - 1;
        broken[n] ^= 1;
        assert!(write_sealed(dir.path(), &key, &sha, &broken).is_err());
        assert!(read_blob(dir.path(), &[1u8; 32], &sha).is_err());
        assert!(blob_path(dir.path(), "../../etc/passwd").is_err());
    }

    #[test]
    fn file_names_are_made_safe() {
        assert_eq!(safe_file_name("C:\\Users\\x\\حكم ابتدائي.pdf"), "حكم ابتدائي.pdf");
        assert_eq!(safe_file_name("../../a<b>.docx"), "a_b_.docx");
        assert_eq!(safe_file_name("  ...  "), "document");
        assert_eq!(mime_for("Scan.PDF"), "application/pdf");
    }
}
