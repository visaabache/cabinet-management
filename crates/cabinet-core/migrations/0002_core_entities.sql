-- M1: contacts (clients and other parties), matters, matter parties, tasks, time entries.
--
-- Every syncable table carries the same bookkeeping columns (PLAN.md, ADR-0003):
--   created_at, created_by, device_id  who created the row, where
--   updated_hlc                        hybrid logical clock of the last change
--   rev                                revision assigned by the sync server (M9)
--   field_versions                     JSON {field: hlc} for field-level merge
--   deleted_at                         tombstone; rows are never hard-deleted
--   sync_state                         pending | synced | conflict | rejected

CREATE TABLE contact (
  id             TEXT PRIMARY KEY,
  kind           TEXT NOT NULL CHECK (kind IN ('person', 'organization')),
  name_ar        TEXT,
  name_latin     TEXT,
  id_type        TEXT,
  id_number      TEXT,
  phone          TEXT,
  email          TEXT,
  address        TEXT,
  city           TEXT,
  notes          TEXT,
  is_client      INTEGER NOT NULL DEFAULT 0 CHECK (is_client IN (0, 1)),
  search_text    TEXT NOT NULL DEFAULT '',
  created_at     INTEGER NOT NULL,
  created_by     TEXT NOT NULL,
  device_id      TEXT NOT NULL,
  updated_hlc    TEXT NOT NULL,
  rev            INTEGER,
  field_versions TEXT NOT NULL DEFAULT '{}',
  deleted_at     INTEGER,
  sync_state     TEXT NOT NULL DEFAULT 'pending',
  CHECK (name_ar IS NOT NULL OR name_latin IS NOT NULL)
) STRICT;

CREATE TABLE matter (
  id             TEXT PRIMARY KEY,
  reference      TEXT,
  title          TEXT NOT NULL,
  client_id      TEXT REFERENCES contact (id),
  practice_area  TEXT,
  court          TEXT,
  court_file_no  TEXT,
  status         TEXT NOT NULL DEFAULT 'open',
  lead_lawyer    TEXT,
  opened_on      TEXT,
  closed_on      TEXT,
  notes          TEXT,
  search_text    TEXT NOT NULL DEFAULT '',
  created_at     INTEGER NOT NULL,
  created_by     TEXT NOT NULL,
  device_id      TEXT NOT NULL,
  updated_hlc    TEXT NOT NULL,
  rev            INTEGER,
  field_versions TEXT NOT NULL DEFAULT '{}',
  deleted_at     INTEGER,
  sync_state     TEXT NOT NULL DEFAULT 'pending'
) STRICT;

CREATE TABLE matter_party (
  id             TEXT PRIMARY KEY,
  matter_id      TEXT NOT NULL REFERENCES matter (id),
  contact_id     TEXT NOT NULL REFERENCES contact (id),
  role           TEXT NOT NULL,
  notes          TEXT,
  search_text    TEXT NOT NULL DEFAULT '',
  created_at     INTEGER NOT NULL,
  created_by     TEXT NOT NULL,
  device_id      TEXT NOT NULL,
  updated_hlc    TEXT NOT NULL,
  rev            INTEGER,
  field_versions TEXT NOT NULL DEFAULT '{}',
  deleted_at     INTEGER,
  sync_state     TEXT NOT NULL DEFAULT 'pending'
) STRICT;

CREATE TABLE task (
  id             TEXT PRIMARY KEY,
  matter_id      TEXT REFERENCES matter (id),
  title          TEXT NOT NULL,
  due_on         TEXT,
  status         TEXT NOT NULL DEFAULT 'todo',
  assignee       TEXT,
  notes          TEXT,
  search_text    TEXT NOT NULL DEFAULT '',
  created_at     INTEGER NOT NULL,
  created_by     TEXT NOT NULL,
  device_id      TEXT NOT NULL,
  updated_hlc    TEXT NOT NULL,
  rev            INTEGER,
  field_versions TEXT NOT NULL DEFAULT '{}',
  deleted_at     INTEGER,
  sync_state     TEXT NOT NULL DEFAULT 'pending'
) STRICT;

CREATE TABLE time_entry (
  id             TEXT PRIMARY KEY,
  matter_id      TEXT NOT NULL REFERENCES matter (id),
  work_date      TEXT NOT NULL,
  minutes        INTEGER NOT NULL CHECK (minutes > 0),
  description    TEXT,
  status         TEXT NOT NULL DEFAULT 'draft',
  search_text    TEXT NOT NULL DEFAULT '',
  created_at     INTEGER NOT NULL,
  created_by     TEXT NOT NULL,
  device_id      TEXT NOT NULL,
  updated_hlc    TEXT NOT NULL,
  rev            INTEGER,
  field_versions TEXT NOT NULL DEFAULT '{}',
  deleted_at     INTEGER,
  sync_state     TEXT NOT NULL DEFAULT 'pending'
) STRICT;

CREATE INDEX matter_client ON matter (client_id);
CREATE INDEX matter_party_matter ON matter_party (matter_id);
CREATE INDEX matter_party_contact ON matter_party (contact_id);
CREATE INDEX task_matter ON task (matter_id);
CREATE INDEX time_entry_matter ON time_entry (matter_id);
