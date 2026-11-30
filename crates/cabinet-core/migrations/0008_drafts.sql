-- Drafts (المقالات): pleadings and letters written in Mizan. The body is a small
-- structured document (JSON, see drafts.rs), exported to Word or PDF and filed in the
-- matter's documents.
CREATE TABLE draft (
  id             TEXT PRIMARY KEY,
  matter_id      TEXT REFERENCES matter (id),
  title          TEXT NOT NULL,
  template       TEXT,
  lang           TEXT NOT NULL DEFAULT 'ar',
  body           TEXT NOT NULL,
  status         TEXT NOT NULL DEFAULT 'draft',
  document_id    TEXT REFERENCES document (id),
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

CREATE INDEX draft_matter ON draft (matter_id);
