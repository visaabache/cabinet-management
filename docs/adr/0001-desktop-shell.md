# ADR-0001: Desktop shell — Tauri 2

- Status: Accepted
- Date: 2026-11-27

## Context
The system must run fully offline on the firm's computers (Windows first), keep
confidential client data encrypted at rest, and later reach lawyers on the move.

## Decision
Tauri 2 (Rust) with a React + TypeScript + Tailwind front end.

- Database access, encryption and key handling live in Rust (`crates/core`), never in
  the web view. The UI calls a small set of Tauri commands.
- SQLite through `rusqlite` with SQLCipher compiled in (`bundled-sqlcipher-vendored-openssl`),
  so Windows builds need no system OpenSSL.
- Tauri 2 can target iOS/Android later from the same core.

## Alternatives
- **Electron**: larger installer (~150 MB vs ~10 MB), a Node runtime next to the UI
  (bigger attack surface for privileged data), and SQLCipher bindings for Node are a
  known source of build problems. Its larger ecosystem does not outweigh this here.

## Consequences
- Some Rust in the codebase. Kept to the core crate and thin command layer.
- On Windows the app relies on WebView2 (preinstalled on Windows 10/11; the installer
  bootstraps it otherwise).
