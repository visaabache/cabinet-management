-- M2: conflict-of-interest checks. Each check keeps the parties searched, the hits found
-- at that moment and the lawyer's decision, so the firm can show its diligence later.
-- Checks are never edited or deleted, only decided (the decision changes are audited).
CREATE TABLE conflict_check (
  id             TEXT PRIMARY KEY,
  subject        TEXT NOT NULL,
  parties        TEXT NOT NULL,
  results        TEXT NOT NULL,
  hit_count      INTEGER NOT NULL DEFAULT 0,
  conflict_count INTEGER NOT NULL DEFAULT 0,
  decision       TEXT NOT NULL DEFAULT 'pending'
                 CHECK (decision IN ('pending', 'clear', 'proceed', 'declined')),
  decision_note  TEXT,
  matter_id      TEXT REFERENCES matter (id),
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

CREATE INDEX conflict_check_created ON conflict_check (created_at);
