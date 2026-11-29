# ADR-0006: Free and open-source tooling only

- Status: Accepted
- Date: 2026-11-27

## Decision
Every runtime dependency and tool is free and open source, with no licence fees:

| Need | Tool | Licence |
|---|---|---|
| Desktop shell | Tauri 2 | MIT / Apache-2.0 |
| UI | React, TypeScript, Vite, Tailwind CSS | MIT / Apache-2.0 |
| Local database | SQLite + SQLCipher community edition (via rusqlite) | Public domain / BSD-style / MIT |
| Crypto | RustCrypto `argon2`, `aes-gcm`, `sha2` | MIT / Apache-2.0 |
| Sync server (M9) | Proposed: Rust inside the app + SQLCipher on an office computer (ADR-0002 amendment); alternative Node.js, Fastify, PostgreSQL | MIT / BSD / PostgreSQL licence |
| PDF invoices (M3) | Generated in Rust or the web view, no paid service | MIT / Apache-2.0 |
| Full-text search (M5) | SQLite FTS5 (inside the encrypted database) | Public domain |
| CI and builds | GitHub Actions (free monthly minutes on private repos) | — |

Hosting the sync server costs nothing if it runs on a computer at the office; a
cloud server would be the only recurring cost, and is optional (decided in M9).

## Known limitation
Windows code-signing certificates are paid. Unsigned installers work but Windows
SmartScreen shows a warning on first install ("More info → Run anyway"). A certificate
can be added later without code changes.
