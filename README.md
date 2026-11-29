# Mizan — ميزان

Offline-first practice-management software for Moroccan lawyers and law firms:
clients, matters, hearings, deadlines, documents and fees. It works with no internet
connection; all data on the computer is encrypted. Sold as a yearly subscription
(ADR-0007); Cabinet Abache & Sadik is the first customer.

- **Plan, data model, milestones:** [PLAN.md](PLAN.md)
- **Architecture decisions:** [docs/adr](docs/adr)
- **Office installation and requirements:** [docs/INSTALL-OFFICE.md](docs/INSTALL-OFFICE.md)

## Status

**M0 — Foundations** (done): encrypted database, password and recovery key,
tamper-evident audit log, Arabic interface shell.

**M1 — Clients, matters, tasks** (done): contacts and clients, matters with parties,
tasks and time spent, search; every change queued for sync and audited.

Next: M2 conflict-of-interest check, then M9 office-network sync.

## Stack (all free and open source — see ADR-0006)

- Tauri 2 (Rust) desktop shell
- React + TypeScript + Tailwind CSS interface (Arabic RTL, French)
- SQLite with SQLCipher (AES-256) for local storage

## Repository layout

```
crates/cabinet-core   Rust core: key vault, encrypted database, migrations, audit log (no UI)
src-tauri     Tauri app: thin command layer over the core
ui            React interface
docs/adr      Architecture decision records
```

## Development

Requirements: Rust (stable), Node.js 20+, and on Linux the Tauri system packages
(`libwebkit2gtk-4.1-dev`, `librsvg2-dev`, `libxdo-dev`, `libssl-dev`).

```bash
npm install            # installs UI and Tauri CLI
cargo test -p cabinet-core   # core tests (encryption, vault, audit chain)
npm run tauri dev      # run the app
npm run tauri build    # build the installer for the current OS
```

Windows installers are built by GitHub Actions (see `.github/workflows`).
