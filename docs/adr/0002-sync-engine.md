# ADR-0002: Sync engine — custom outbox protocol

- Status: Accepted (implementation in M9)
- Date: 2026-11-27

## Context
Offline is the default state. Devices must converge with a central server without
last-write-wins on money or audit data, keep a verifiable audit chain across merges,
and always hold the complete conflict-of-interest index.

## Options
| Option | Fit | Problem here |
|---|---|---|
| PowerSync | Postgres → SQLite sync, custom write path | No official Tauri/Rust SDK; SQLCipher support varies by SDK; nothing built in for append-only ledgers, hash chains or whole-index checksums |
| ElectricSQL (current) | Read path ("shapes" over HTTP) | Writes and conflicts are entirely ours; no local SQLCipher client |
| Custom | Full control | More code and tests to own |

## Decision
A custom protocol on a well-understood pattern:
- Client-generated UUIDv7 ids; hybrid logical clock (HLC) on every change.
- Every local change writes an operation to `sync_outbox` in the same transaction.
- **Push**: idempotent by `op_id`; the server applies, assigns a global `server_seq`,
  or returns a conflict/rejection per operation.
- **Pull**: by cursor (`last_server_seq`) per stream.
- Per-table checksums after each sync; mismatch triggers a full resync of that table.

Server: Fastify + TypeScript + PostgreSQL (all free and open source).

## Consequences
The protocol, its conflict rules (ADR-0003) and a multi-device simulation harness are
ours to build and test. M1–M8 write to the outbox from day one so M9 adds transport
and merge without schema changes.
