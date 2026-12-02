-- Fees, payments, court expenses (per matter) and office expenses. Every amount is an
-- integer number of centimes (MAD), never a float; each payment or expense is its own
-- row, so two computers adding payments at the same time never overwrite each other.
CREATE TABLE fee (
  id TEXT PRIMARY KEY, matter_id TEXT NOT NULL REFERENCES matter (id),
  label TEXT NOT NULL, money INTEGER NOT NULL, agreed_on TEXT, notes TEXT,
  search_text TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL, created_by TEXT NOT NULL, device_id TEXT NOT NULL,
  updated_hlc TEXT NOT NULL, rev INTEGER, field_versions TEXT NOT NULL DEFAULT '{}', deleted_at INTEGER, sync_state TEXT NOT NULL DEFAULT 'pending'
) STRICT;

CREATE TABLE fee_payment (
  id TEXT PRIMARY KEY, matter_id TEXT NOT NULL REFERENCES matter (id),
  money INTEGER NOT NULL, paid_on TEXT NOT NULL, method TEXT NOT NULL DEFAULT 'cash', payer TEXT, notes TEXT,
  search_text TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL, created_by TEXT NOT NULL, device_id TEXT NOT NULL,
  updated_hlc TEXT NOT NULL, rev INTEGER, field_versions TEXT NOT NULL DEFAULT '{}', deleted_at INTEGER, sync_state TEXT NOT NULL DEFAULT 'pending'
) STRICT;

CREATE TABLE court_expense (
  id TEXT PRIMARY KEY, matter_id TEXT NOT NULL REFERENCES matter (id),
  kind TEXT NOT NULL DEFAULT 'other', money INTEGER NOT NULL, spent_on TEXT NOT NULL, billable INTEGER NOT NULL DEFAULT 1, notes TEXT,
  search_text TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL, created_by TEXT NOT NULL, device_id TEXT NOT NULL,
  updated_hlc TEXT NOT NULL, rev INTEGER, field_versions TEXT NOT NULL DEFAULT '{}', deleted_at INTEGER, sync_state TEXT NOT NULL DEFAULT 'pending'
) STRICT;

CREATE TABLE office_expense (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL DEFAULT 'other', label TEXT, money INTEGER NOT NULL, spent_on TEXT NOT NULL, notes TEXT,
  search_text TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL, created_by TEXT NOT NULL, device_id TEXT NOT NULL,
  updated_hlc TEXT NOT NULL, rev INTEGER, field_versions TEXT NOT NULL DEFAULT '{}', deleted_at INTEGER, sync_state TEXT NOT NULL DEFAULT 'pending'
) STRICT;

CREATE INDEX fee_matter ON fee (matter_id);
CREATE INDEX fee_payment_matter ON fee_payment (matter_id);
CREATE INDEX court_expense_matter ON court_expense (matter_id);
CREATE INDEX office_expense_day ON office_expense (spent_on);
