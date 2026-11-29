# Plan — Cabinet Abache & Sadik management system

Offline-first desktop application for a Moroccan law firm. Architecture decisions are in
[`docs/adr`](docs/adr). This file holds the data model, the phased task list with
acceptance criteria, the risks, and the decisions still waiting for the firm.

## Data model (ER outline)

**On every syncable row:** `id` (UUIDv7), `created_at`, `created_by`, `device_id`,
`updated_hlc`, `rev` (server-assigned), `field_versions` (JSON), `deleted_at`
(tombstone), `sync_state` (local | pending | synced | conflict | rejected).

**Insert-only tables** (ledger, audit, document versions, posted invoices) have no
`field_versions`; they carry `device_seq`, `server_seq`, `status`, and for audit
`prev_hash` / `hash`.

```
ADMINISTRATION
firm ─< user >─< user_role >─ role ─< role_permission
user ─< device (public_key, last_seen, offline_lease_until, revoked_at)

PEOPLE AND MATTERS
contact (person|organisation, names in Arabic and Latin script)
  ─< contact_alias
  ─< contact_identifier (CIN, RC, ICE, passport)
client ─ contact
matter (number, title, practice_area, court, file_no, status, lead_lawyer, opened_at, closed_at)
  ─< matter_party (contact, role: client|adverse|adverse_counsel|third_party|witness)
  ─< task
  ─< event (hearing/meeting) ─< deadline (rule_id, due_date, source_event, status) ─< reminder
deadline_rule (jurisdiction, procedure, offset, unit, business_days, approved_by)

CONFLICT CHECKS
conflict_index (normalised_name, phonetic_key, translit_key, source_type, source_id)
conflict_check (query, index_version, results_json, decision, decided_by, decided_at)

TIME AND BILLING
rate (scope: user|matter|client, amount, unit, valid_from)
time_entry (matter, user, minutes, rounded_minutes, rate_id, status: draft|billed)
expense (matter, amount, receipt_blob)
fee_agreement (matter, type: flat|hourly|mixed, amount, terms)
invoice (matter, number, status: draft|posted|cancelled) ─< invoice_line
payment (invoice, amount, method, received_at)

CLIENT FUNDS (insert-only, double entry)
ledger_account (type: client_funds_bank|client_ledger|operating, client_id?)
journal_entry (device_seq, server_seq, status: provisional|posted|rejected, reverses_id?)
  ─< journal_line (account, debit, credit)            [Σdebit = Σcredit]
reconciliation (period, bank_balance, book_balance, client_ledgers_sum, status, approved_by)
period_close (period, closed_by)

DOCUMENTS
document (matter, title, current_version) ─< document_version (n, blob_address, author, parent_version)
blob (address, size, wrapped_key, local_present)
checkout (document, user, since)          [advisory]

WORKFLOW
workflow_template ─< template_task
trigger (event_type, condition, template)

AUDIT AND SYNC
audit_event (device_id, device_seq, server_seq, prev_hash, hash, actor, action,
             entity, entity_id, payload_hash, at)
sync_outbox (op_id, entity, entity_id, base_rev, changes_json, created_hlc)
sync_cursor (stream, last_server_seq)
sync_conflict (entity, entity_id, field, local_value, server_value, status, resolved_by)
```

Money is stored as integer centimes, never floating point.

## Phased task list

Proposed **v1** for the firm: M0 + M1 + M2 + M6 + backups from M10.

### M0. Foundations
Tauri shell, SQLCipher database, key vault, migrations, audit log, Arabic/French RTL
shell, CI, Windows installer.
- [ ] Installs on Windows (installer built by CI). First run creates an encrypted database unreadable without the key: done and tested.
- [x] Unlock with the password; unlock with the recovery key and set a new password.
- [x] Wrong password or recovery key is refused and the database stays closed.
- [x] Migrations run forward and are idempotent.
- [x] Audit log is append-only (updates and deletes refused) and hash-chained; a verify
      command detects any tampering.
- [ ] CI runs the tests on Linux and Windows and produces a Windows installer.

### M1. Local core: matters, contacts, clients, tasks, time entries, audit
- [ ] Create, edit, delete (tombstone) with no network.
- [ ] Every change writes an outbox operation and an audit event in the same transaction.
- [ ] Search across clients and matters.

### M2. Conflict-of-interest check
- [ ] Matches across names, aliases and identifiers; fuzzy matching in Arabic and Latin
      script (normalisation, transliteration, phonetic keys).
- [ ] Each check stored with its index version and decision.
- [ ] Check blocked when the index checksum fails; re-run after sync with alerts on new hits.
- [ ] Tested against a fixture of known name variants.

### M3. Time and billing
- [ ] Timers survive restarts; rates resolved matter > client > user; billing increments.
- [ ] Flat-fee agreements; invoice PDF; posting makes an invoice immutable; credit notes.
- [ ] Totals tested to the centime.

### M4. Client-funds ledger ⚠️ money — plan approval required before coding
- [ ] Double entry enforced in the database; reversals only.
- [ ] Offline entries provisional; server rejects overdraws; review queue.
- [ ] Three-way reconciliation per period with approval and period close.
- [ ] Test: two offline devices draw on the same client; the second entry is rejected.

### M5. Documents
- [ ] Files encrypted; versions; advisory check-out/in; full-text search (FTS5).
- [ ] Download on first open; dedup; concurrent offline edits give two versions + a conflict flag.

### M6. Calendar and deadlines
- [ ] Hearings calendar; deadlines computed from the rules table, skipping weekends and
      configurable holidays; each rule shows who approved it.
- [ ] Multi-level reminders (e.g. 7 days, 1 day, same day), shown offline as OS notifications.

### M7. Workflow automation
- [ ] Task templates per practice area; triggers; each trigger runs once, also after sync.

### M8. Reports
- [ ] Utilisation, realisation, receivables ageing, matter profitability; figures reconcile
      with source data in tests; PDF and Excel export.

### M9. Sync engine
- [ ] Idempotent push/pull, resumable; field-level merge screen; per-table checksums.
- [ ] Simulation harness: N devices, random offline periods and conflicts, all converge.
- [ ] Money and audit rows never auto-resolved.

### M10. Administration
- [ ] RBAC checked locally and on the server; device list, revoke, remote wipe.
- [ ] Automatic encrypted backups (USB / second disk) with a tested restore.
- [ ] Optional maximum offline period.

### M11. Client portal (online only)
- [ ] Separate authentication; clients see only their own matters and documents; all access audited.

## Top risks

| # | Risk | Mitigation |
|---|---|---|
| 1 | Scope: M0–M11 is months of full-time work | Ship v1 (M0, M1, M2, M6, backups) and prioritise the rest on real use |
| 2 | Legal mismatch with the US-centric brief | ADR-0005 confirmed in writing by the lawyers before M4 and M6 |
| 3 | Offline money conflicts | Provisional entries, server validation, rejection not merge, review queue, period close |
| 4 | Lost key = lost data | Printed recovery key, encrypted backups, restore tested in CI and quarterly |
| 5 | Sync bugs causing divergence | Server-authoritative, idempotent ops, per-table checksums, multi-device simulation, in-app sync diagnostic |

## Decisions waiting for the firm

1. Confirm ADR-0005 (client funds via the bar account, deadline rules, CNDP).
2. Where the sync server lives: an office computer (data never leaves the office, no
   sync outside it) or a cloud server (sync anywhere, data stored encrypted).
3. Number of users and devices; all Windows?
4. Confirm the v1 scope.
5. Remote wipe and maximum offline period policy.
