# Plan — Mizan / ميزان

Offline-first practice-management software for Moroccan lawyers, sold as a yearly
subscription to solo lawyers and firms (ADR-0007). Cabinet Abache & Sadik (4 users,
office server) is the first customer. Architecture decisions are in
[`docs/adr`](docs/adr). This file holds the data model, the phased task list with
acceptance criteria, the risks, and the open decisions.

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

**v1 (confirmed by the firm, 2026-11-29):** M0 + M1 + M2 + M9 (office-network sync) +
M6 + backups and user accounts from M10, built in that order. The firm has 4 users
sharing one office server, so sync moves into v1: without it each computer would hold
separate data and the conflict check could not see the whole firm.

### M0. Foundations
Tauri shell, SQLCipher database, key vault, migrations, audit log, Arabic/French RTL
shell, CI, Windows installer.
- [x] Windows installer built by CI (NSIS .exe and MSI). First run creates an encrypted database unreadable without the key.
- [x] Unlock with the password; unlock with the recovery key and set a new password.
- [x] Wrong password or recovery key is refused and the database stays closed.
- [x] Migrations run forward and are idempotent.
- [x] Audit log is append-only (updates and deletes refused) and hash-chained; a verify
      command detects any tampering.
- [x] CI runs the tests on Linux and Windows and produces a Windows installer.

### M1. Local core: matters, contacts, clients, tasks, time entries, audit
- [x] Create, edit, delete (tombstone) with no network: contacts/clients, matters,
      matter parties, tasks, time entries.
- [x] Every change writes an outbox operation and an audit event in the same transaction;
      failed validation writes neither. Client data stays out of the audit log (hash only).
- [x] Field-level versions on every change (hybrid logical clock), ready for M9 merge.
- [x] Search across clients and matters, ignoring Arabic spelling variants and French accents.
- Note: real sync-conflict tests come with M9; M1 tests that concurrent edits to
  different fields carry separate versions.
- Each installation has one owner (named at setup), recorded as the actor of every change.
  Per-person logins on shared computers come with M10 user accounts if needed.

### P1. Product: Mizan branding and firm profile
- [x] App named Mizan; the firm's name entered at setup, its logo in Settings, shown in the app.
- [x] Data from installations made before the rename moves to the new folder automatically.

### P2. Offline licence
- [x] Ed25519-signed licence verified offline; vendor tool issues licences; private key never in the repository.
- [x] 30-day trial; expired licence = read-only (records readable and exportable, no changes).
- [x] Clock set backwards is detected.
- [x] Vendor key created on the vendor's own computer and its public key embedded (docs/LICENSING.md).

### P3. Editions and updates (with M9)
- [x] Solo, Office server or Join (in Settings > Office network); seats enforced by the office server.
- [ ] Signed automatic updates; Windows code signing before the first sale.

### M2. Conflict-of-interest check
- [x] Every party compared with all live contacts: same identity number, or a similar
      name in Arabic or Latin script (phonetic skeleton shared by both scripts, small
      spelling differences, any word order; companies also on part of their name).
- [x] Role clashes flagged as conflicts: prospective client already an adverse party,
      prospective adverse party already a client.
- [x] Each check kept with its parties, results and the lawyer's decision (clear,
      proceed with written consent, declined); checks cannot be edited or deleted,
      decisions are audited and "proceed" or clearing a flagged check needs a reason.
- Decision: no separate index; the contact list is scanned on each check, so there is
  no index to go stale or checksum to verify. Revisit if a firm passes ~100k contacts.
- [ ] Re-run after sync with alerts on new hits (with M9).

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
- [x] Documents per matter (and one page for all): kind, date, title; files up to 50 MB
      encrypted at rest (AES-256-GCM, key inside the encrypted database), stored once by
      SHA-256 and checked on every read; versions kept (new version, open or save any
      older one); open in the usual program from a decrypted copy deleted on lock and
      at start; save a copy (audited); file records cannot be forged or edited.
- [x] Backups (format 2) carry the document files, streamed; restore and backup checks
      verify every file.
- [x] Files travel between office computers with sync: sent if the server lacks them, fetched when missing here, checked against their SHA-256 on arrival, stored under each computer's own key; at most 200 MB per sync so the app is never held long.
- [ ] Full-text search inside PDF/Word contents (FTS5); advisory check-out.

### M6. Calendar and deadlines
- [x] Hearings (date, time, court, room, status, outcome) per matter and in one agenda
      with overdue deadlines first; upcoming 14 days on the dashboard.
- [x] Deadlines computed from the firm's rules table: calendar days or months, moved to
      the next working day when the last day is a Saturday, Sunday or holiday, or
      working days only. No rule is built in; each records its legal basis and the
      lawyer who approved it (ADR-0005). Holidays are entered per year by the firm.
- [ ] Rules and holidays to enter: the firm's lawyers supply the list (ADR-0005 item 2).
- [ ] Reminders as OS notifications (7 days, 1 day, same day). For now the agenda,
      the dashboard card and the overdue list show them inside the app.

### M7. Workflow automation
- [ ] Task templates per practice area; triggers; each trigger runs once, also after sync.

### M8. Reports
- [ ] Utilisation, realisation, receivables ageing, matter profitability; figures reconcile
      with source data in tests; PDF and Excel export.

### M9. Sync engine
- [x] Stage 1, engine (transport-independent, `sync.rs` / `server.rs`): idempotent,
      resumable push of each computer's operations and audit events, paged pull of the
      server's ordered change log. A field changed after seeing the server's version is
      applied; changed concurrently to a different value it is a conflict: the server's
      value stays everywhere and the other is kept for a person (no last-write-wins).
      Audit chains are checked link by link on the server; a forged or edited event is
      refused. Unpaired or revoked computers are refused.
- [x] Simulation harness: 4 computers, random offline work and sync timing over 8 seeds
      (hundreds of records, deletions and conflicts); all converge to the server's data
      and every audit chain verifies.
- [x] Stage 2, network (`net.rs`, ADR-0008): the office server listens on the network;
      one-time pairing codes (24 h) carrying the server id, addresses and a per-computer
      key; every message sealed with AES-256-GCM and bound to its purpose, computer and
      request; old or replayed requests refused; seats from the licence cap pairing;
      revoked computers stop at once; a code from another office is refused; the address
      that answers is remembered. Tested over real HTTP on this machine.
- [x] Stage 3, in the app: Settings > Office network makes a computer the office server
      (starts again on each unlock, keeps serving while the app is locked) or joins one
      with a pairing code; "add a computer" shows a one-time code; paired computers
      listed with last sync and a block button; sync every minute with a status line in
      the sidebar (synced, waiting, server unreachable, conflicts); conflicts settled in
      one click (keep current / take the other) for every computer. Seats from the
      licence enforced by the server (P3).
- [ ] Try it on two real office computers (needs the firm).
- [ ] Per-table checksums and full resync on mismatch.
- [ ] Money and audit rows never auto-resolved (money tables arrive with M3).

### M3. Money (asked for by the firm, 2026-12-02)
- [x] Per matter: agreed fees (free amounts, several lines), payments with date and
      method, court expenses (petition, service, expert, bailiff, copies, stamps,
      travel, translation...) marked as recoverable from the client or not; balance =
      fees + recoverable expenses - payments (negative = advance). Integer centimes;
      one row per payment or expense, so offline computers never overwrite each other.
- [x] Office expenses (rent, water and electricity, secretary, supplies, phone and
      internet, taxes, bar dues, maintenance...) and a finance page: received, office
      expenses, net and court expenses for a period, by kind, and what each client
      still owes with the lawyer in charge.
- [x] Lawyer in charge chosen from the office's names, shown in the matters list;
      a reminder to answer a memorandum (a deadline on the agenda and home page).
- [ ] Receipts and invoices (needs the firm's VAT and invoice details).

### M10. Administration
- [ ] RBAC checked locally and on the server; device list, revoke, remote wipe.
- [x] Automatic encrypted backups (USB, second disk or a synced folder): one
      `.mizanbak` file per day (on unlock, hourly while open, and on lock), the last N
      kept, each checked after writing; a red banner when none is set up or the last
      is over 3 days old. Works while read-only.
- [x] Restore from the unlock or first-run screen with the backup's password (then the
      recovery key if forgotten); current data is kept aside, never deleted. Tested:
      restore on another computer, wrong password and damaged files change nothing.
- [ ] Optional maximum offline period.

### M11. Client portal (online only)
- [ ] Separate authentication; clients see only their own matters and documents; all access audited.

### M12. Writing pleadings (asked for by the firm, 2026-11-30)
- [x] Drafts (المقالات): templates for the usual writings (opening petition, reply,
      appeal, formal notice, request to the court, blank page) in Arabic and French,
      filled from the matter (client and identity, adverse parties, addresses, court,
      file number, next hearing, lawyer, firm, today's date); «……» marks each blank
      and «next blank» jumps to it. The body is a small structured document, never
      HTML, checked on every write and searchable.
- [x] Editor on a page that looks like the printed one: bold, italic, underline,
      title/heading/paragraph, alignment, undo; saved as you type.
- [x] Export to Word (.docx written by Mizan, right-to-left, A4, page numbers) and to
      PDF (printed by WebView2's own engine, so Arabic is shaped as on screen); filing
      in the matter's documents adds a new version each time.
- [x] Dictation without Internet: a microphone button in the editor; speech is cut at
      each pause and written at the cursor (whisper.cpp large-v3-turbo on the computer,
      Arabic or French by the draft's language; «سطر جديد» / «à la ligne» starts a
      paragraph). The model (550 MB) is downloaded once from Mizan's releases and
      checked by SHA-256; audio is never written to disk. Needs an AVX2 processor.
      Since 0.6 the microphone is read by the app itself (cpal/WASAPI) and sentences are
      transcribed by one long-lived worker thread; the page only receives the text
      (the earlier page-side capture stalled on a lawyer's laptop).
      A fast model (small, 181 MB, 3-4x faster) for slower computers; the time each
      sentence took is shown, and Mizan suggests the fast model when dictation lags.
- [x] Text from a photo or a PDF, handwriting included (decided 2026-11-30: Google,
      with consent before each file; Gemini free tier from AI Studio as no card is
      available, Cloud Vision also supported). The app sends the file to the
      vendor's worker (site/worker.js), which checks the licence signature and holds
      the Google key as a Cloudflare secret; nothing is stored. The text opens as a new
      draft or is inserted at the cursor, then exports to Word or PDF. Each sending is
      in the activity log (file name and pages). Requires an activated licence.
- [ ] Text from printed pages without Internet (Windows OCR) as an alternative.
- [ ] Firm settings for the bar (هيئة) and city, so the templates fill them too.

## Top risks

| # | Risk | Mitigation |
|---|---|---|
| 1 | Scope: M0–M11 is months of full-time work | Ship v1 (M0, M1, M2, M9 LAN sync, M6, backups) and prioritise the rest on real use |
| 2 | Legal mismatch with the US-centric brief | ADR-0005 accepted by the firm's lawyers; each deadline rule still records its approver |
| 3 | Offline money conflicts | Provisional entries, server validation, rejection not merge, review queue, period close |
| 4 | Lost key = lost data | Printed recovery key, encrypted backups, restore tested in CI and quarterly |
| 5 | Sync bugs causing divergence | Server-authoritative, idempotent ops, per-table checksums, multi-device simulation, in-app sync diagnostic |
| 6 | Selling software that holds client files: support, updates, liability | Read-only instead of lock-out on expiry; tested migrations before each release; signed updates; written terms of sale and support |

## Decisions

Answered by the firm on 2026-11-29:
- ADR-0005 (Moroccan legal context) accepted by the firm's lawyers.
- 4 users; the sync server runs on an office computer (data stays in the office).
- v1 scope as above.

- Server mode inside the same app on the office computer (ADR-0002 amendment) approved.
- Each user has their own computer and one login; the activity log shows who made each
  change, when, and on which computer (name and code). Geographic location is not
  recorded: an offline desktop has no reliable source for it and it would track lawyers'
  movements. After M9 the server also records the office-network address of each sync.

Still open:
1. Remote wipe and maximum offline period policy (M10).
