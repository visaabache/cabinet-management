# ADR-0004: Encryption at rest and key management

- Status: Accepted (database and keys implemented in M0)
- Date: 2026-11-27

## Decision
- **Database**: SQLCipher 4 (AES-256, page HMAC) with a random 256-bit data
  encryption key (DEK) per device database, passed as a raw key (no SQLCipher KDF on
  every open).
- **Key wrapping** (`vault.json` next to the database): the DEK is stored only wrapped
  with AES-256-GCM, twice:
  1. by a key derived from the user's password with **Argon2id** (random salt,
     memory-hard parameters stored with the vault);
  2. by a random **recovery key**, shown once at setup as groups of characters, to be
     printed and kept offline (e.g. the office safe).
  Changing the password re-wraps the DEK; the database is not re-encrypted.
- **OS keystore** (Windows Credential Manager / macOS Keychain) for quick unlock:
  planned, optional, after M0.
- **Files (M5)**: AES-256-GCM, random key per file, streamed in chunks; file key wrapped
  by the DEK. Blob address = HMAC-SHA256(firm key, plaintext) for dedup without
  revealing content.
- **Transport (M9)**: TLS 1.3. The server stores document blobs as ciphertext.
- **Lock & wipe (M10)**: auto-lock on inactivity; remote wipe at next connection; an
  optional maximum offline period set by the admin.

## Consequences
- Losing both the password and the recovery key means the local data cannot be
  recovered. This is intended; encrypted backups (M10) and the printed recovery key
  are the safeguards.
- Key material is zeroised in memory after use where the libraries allow it.
