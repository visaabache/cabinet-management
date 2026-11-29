//! Key vault (ADR-0004).
//!
//! The database is encrypted with a random 256-bit data encryption key (DEK). The DEK
//! is never stored in clear: `vault.json` holds it wrapped with AES-256-GCM twice, once
//! by a key derived from the user's password (Argon2id) and once by a random recovery
//! key that is shown to the user a single time.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use data_encoding::BASE32_NOPAD;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use zeroize::Zeroizing;

use crate::error::{Error, Result};

pub const MIN_PASSWORD_CHARS: usize = 10;
const VAULT_VERSION: u32 = 1;
const RECOVERY_SECRET_LEN: usize = 32;
const RECOVERY_CHECK_LEN: usize = 2;

/// The data encryption key. Zeroed from memory when dropped.
pub type Dek = Zeroizing<[u8; 32]>;

/// Argon2id cost parameters, stored with the vault so they can be raised later.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory in KiB.
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl KdfParams {
    /// Default for production: 64 MiB, 3 passes. Roughly half a second on an office PC.
    pub const DEFAULT: KdfParams = KdfParams { m_cost: 64 * 1024, t_cost: 3, p_cost: 1 };
    /// Cheap parameters for tests only.
    pub const TEST: KdfParams = KdfParams { m_cost: 1024, t_cost: 1, p_cost: 1 };
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Wrapped {
    nonce: String,
    ciphertext: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VaultFile {
    pub version: u32,
    /// Identifies this database; bound into the wrapping so wrapped keys cannot be
    /// swapped between vaults.
    pub db_id: String,
    pub kdf: KdfParams,
    salt: String,
    password_wrap: Wrapped,
    recovery_wrap: Wrapped,
}

/// The recovery key as shown to the user: base32 in groups of four characters.
pub struct RecoveryKey(Zeroizing<String>);

impl RecoveryKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl VaultFile {
    /// Creates a new vault for a fresh DEK. Returns the vault, the DEK and the recovery
    /// key to show to the user once.
    pub fn create(password: &str, kdf: KdfParams) -> Result<(VaultFile, Dek, RecoveryKey)> {
        check_password(password)?;
        let db_id = uuid::Uuid::now_v7().to_string();

        let mut dek: Dek = Zeroizing::new([0u8; 32]);
        OsRng.fill_bytes(dek.as_mut());

        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        let kek = derive_password_key(password, &salt, kdf)?;
        let password_wrap = wrap(&kek, &dek, &aad(&db_id, "password"))?;

        let mut secret = Zeroizing::new([0u8; RECOVERY_SECRET_LEN]);
        OsRng.fill_bytes(secret.as_mut());
        let recovery_wrap = wrap(&recovery_wrapping_key(&secret), &dek, &aad(&db_id, "recovery"))?;

        let vault = VaultFile {
            version: VAULT_VERSION,
            db_id,
            kdf,
            salt: hex::encode(salt),
            password_wrap,
            recovery_wrap,
        };
        Ok((vault, dek, encode_recovery(&secret)))
    }

    pub fn unlock_with_password(&self, password: &str) -> Result<Dek> {
        let kek = derive_password_key(password, &self.salt_bytes()?, self.kdf)?;
        unwrap(&kek, &self.password_wrap, &aad(&self.db_id, "password")).map_err(|e| match e {
            Error::CorruptVault(_) => Error::WrongPassword,
            other => other,
        })
    }

    pub fn unlock_with_recovery(&self, recovery: &str) -> Result<Dek> {
        let secret = decode_recovery(recovery)?;
        unwrap(&recovery_wrapping_key(&secret), &self.recovery_wrap, &aad(&self.db_id, "recovery"))
            .map_err(|e| match e {
                Error::CorruptVault(_) => Error::WrongRecoveryKey,
                other => other,
            })
    }

    /// Re-wraps the DEK under a new password (new salt). The database itself is untouched.
    pub fn set_password(&mut self, dek: &Dek, new_password: &str) -> Result<()> {
        check_password(new_password)?;
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        let kek = derive_password_key(new_password, &salt, self.kdf)?;
        self.password_wrap = wrap(&kek, dek, &aad(&self.db_id, "password"))?;
        self.salt = hex::encode(salt);
        Ok(())
    }

    pub fn load(path: &Path) -> Result<VaultFile> {
        if !path.exists() {
            return Err(Error::VaultMissing);
        }
        let vault: VaultFile = serde_json::from_slice(&std::fs::read(path)?)
            .map_err(|e| Error::CorruptVault(e.to_string()))?;
        if vault.version != VAULT_VERSION {
            return Err(Error::CorruptVault(format!("unsupported vault version {}", vault.version)));
        }
        Ok(vault)
    }

    /// Writes the vault atomically (temporary file, then rename) so a crash cannot
    /// leave a half-written vault and lock the user out.
    pub fn save(&self, path: &Path) -> Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    fn salt_bytes(&self) -> Result<Vec<u8>> {
        hex::decode(&self.salt).map_err(|e| Error::CorruptVault(e.to_string()))
    }
}

fn check_password(password: &str) -> Result<()> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(Error::WeakPassword { min: MIN_PASSWORD_CHARS });
    }
    Ok(())
}

fn aad(db_id: &str, purpose: &str) -> Vec<u8> {
    format!("cabinet-vault-v{VAULT_VERSION}|{db_id}|{purpose}").into_bytes()
}

fn derive_password_key(password: &str, salt: &[u8], kdf: KdfParams) -> Result<Zeroizing<[u8; 32]>> {
    let params = Params::new(kdf.m_cost, kdf.t_cost, kdf.p_cost, Some(32))
        .map_err(|e| Error::CorruptVault(e.to_string()))?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, out.as_mut())
        .map_err(|e| Error::CorruptVault(e.to_string()))?;
    Ok(out)
}

fn recovery_wrapping_key(secret: &[u8; RECOVERY_SECRET_LEN]) -> Zeroizing<[u8; 32]> {
    // The recovery secret is already 256 bits of randomness; a hash with a domain
    // label is enough to turn it into a key.
    let mut h = Sha256::new();
    h.update(b"cabinet-recovery-key-v1");
    h.update(secret);
    Zeroizing::new(h.finalize().into())
}

fn wrap(kek: &[u8; 32], dek: &[u8; 32], aad: &[u8]) -> Result<Wrapped> {
    let cipher = Aes256Gcm::new_from_slice(kek).expect("32-byte key");
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: dek, aad })
        .map_err(|_| Error::CorruptVault("encryption failed".into()))?;
    Ok(Wrapped { nonce: hex::encode(nonce), ciphertext: hex::encode(ciphertext) })
}

fn unwrap(kek: &[u8; 32], w: &Wrapped, aad: &[u8]) -> Result<Dek> {
    let cipher = Aes256Gcm::new_from_slice(kek).expect("32-byte key");
    let nonce = hex::decode(&w.nonce).map_err(|e| Error::CorruptVault(e.to_string()))?;
    let ct = hex::decode(&w.ciphertext).map_err(|e| Error::CorruptVault(e.to_string()))?;
    if nonce.len() != 12 {
        return Err(Error::CorruptVault("bad nonce".into()));
    }
    let plain = Zeroizing::new(
        cipher
            .decrypt(Nonce::from_slice(&nonce), Payload { msg: &ct, aad })
            .map_err(|_| Error::CorruptVault("authentication failed".into()))?,
    );
    if plain.len() != 32 {
        return Err(Error::CorruptVault("bad key length".into()));
    }
    let mut dek: Dek = Zeroizing::new([0u8; 32]);
    dek.copy_from_slice(&plain);
    Ok(dek)
}

/// Recovery key format: base32 of (secret || first 2 bytes of SHA-256(secret)), shown
/// in groups of four. The check bytes let the app tell a typo from a wrong key.
fn encode_recovery(secret: &[u8; RECOVERY_SECRET_LEN]) -> RecoveryKey {
    let mut bytes = Zeroizing::new(Vec::with_capacity(RECOVERY_SECRET_LEN + RECOVERY_CHECK_LEN));
    bytes.extend_from_slice(secret);
    bytes.extend_from_slice(&Sha256::digest(secret)[..RECOVERY_CHECK_LEN]);
    let raw = Zeroizing::new(BASE32_NOPAD.encode(&bytes));
    let grouped: String = raw
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).expect("ascii"))
        .collect::<Vec<_>>()
        .join("-");
    RecoveryKey(Zeroizing::new(grouped))
}

fn decode_recovery(input: &str) -> Result<Zeroizing<[u8; RECOVERY_SECRET_LEN]>> {
    let cleaned: Zeroizing<String> = Zeroizing::new(
        input
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| c.to_ascii_uppercase())
            // Common look-alikes when typing from paper.
            .map(|c| match c {
                '0' => 'O',
                '1' => 'I',
                '8' => 'B',
                other => other,
            })
            .collect(),
    );
    let bytes = Zeroizing::new(
        BASE32_NOPAD.decode(cleaned.as_bytes()).map_err(|_| Error::InvalidRecoveryKeyFormat)?,
    );
    if bytes.len() != RECOVERY_SECRET_LEN + RECOVERY_CHECK_LEN {
        return Err(Error::InvalidRecoveryKeyFormat);
    }
    let (secret, check) = bytes.split_at(RECOVERY_SECRET_LEN);
    if Sha256::digest(secret)[..RECOVERY_CHECK_LEN] != *check {
        return Err(Error::InvalidRecoveryKeyFormat);
    }
    let mut out = Zeroizing::new([0u8; RECOVERY_SECRET_LEN]);
    out.copy_from_slice(secret);
    Ok(out)
}
