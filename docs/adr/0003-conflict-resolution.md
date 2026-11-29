# ADR-0003: Conflict resolution per entity type

- Status: Accepted (implementation in M9; schemas follow it from M1)
- Date: 2026-11-27

Nothing is ever resolved silently by "last write wins".

| Entity | Rule |
|---|---|
| Matters, clients, contacts, tasks, events | Field-level versioning: each field carries `(HLC, device)`. Push includes `base_rev`. A field changed on one side only merges automatically. A field changed on both sides to different values creates a `sync_conflict`; the field keeps the server value until a person resolves it in the merge screen. |
| Time entries | As above while `draft`. Immutable once `billed`; corrections are new entries. |
| Invoices | Field-level while `draft`. Immutable once `posted`; cancelled only by a credit note. |
| Client-funds ledger, payments | Insert-only, server-authoritative. Offline entries are `provisional` until the server confirms them. The server checks balance (Σdebit = Σcredit), no client overdraw, period not closed. On failure the entry is `rejected` and goes to a human review queue. Never adjusted or merged automatically. |
| Audit log | Per-device hash chain (`device_seq`, `prev_hash`, `hash`); the server appends into a global chain without rewriting. Both chains verifiable after merge. |
| Documents | Blobs content-addressed and immutable; metadata versioned. Check-out is advisory offline, so concurrent edits produce two versions plus a conflict flag. No overwrite. |
| Conflict-of-interest index | Replicated whole. Server publishes `(index_version, checksum)`. On mismatch the device resyncs fully and blocks conflict checks until whole. Each check records the index version used and is re-run after the next sync, alerting on new hits. |

**Audit chain limit:** a local chain detects edited, reordered or removed events, but
not the newest events being cut off the end. That is detected against the server's copy
once the device has synced (M9); until then the risk is limited to unsynced events.

Deletes are tombstones (`deleted_at`), never hard deletes, so they sync and audit.
