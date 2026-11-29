-- M5: documents attached to matters. Each upload is a version; the file itself is
-- stored once, encrypted, under the SHA-256 of its content (files/ab/abcd....bin).
CREATE TABLE document (
  id              TEXT PRIMARY KEY,
  matter_id       TEXT NOT NULL REFERENCES matter (id),
  title           TEXT NOT NULL,
  kind            TEXT NOT NULL DEFAULT 'other',
  doc_date        TEXT,
  notes           TEXT,
  current_version INTEGER NOT NULL DEFAULT 1,
  file_name       TEXT NOT NULL,
  mime            TEXT,
  size            INTEGER NOT NULL DEFAULT 0,
  sha256          TEXT NOT NULL,
  search_text     TEXT NOT NULL DEFAULT '',
  created_at      INTEGER NOT NULL,
  created_by      TEXT NOT NULL,
  device_id       TEXT NOT NULL,
  updated_hlc     TEXT NOT NULL,
  rev             INTEGER,
  field_versions  TEXT NOT NULL DEFAULT '{}',
  deleted_at      INTEGER,
  sync_state      TEXT NOT NULL DEFAULT 'pending'
) STRICT;

CREATE TABLE document_version (
  id             TEXT PRIMARY KEY,
  document_id    TEXT NOT NULL REFERENCES document (id),
  version_no     INTEGER NOT NULL,
  file_name      TEXT NOT NULL,
  mime           TEXT,
  size           INTEGER NOT NULL,
  sha256         TEXT NOT NULL,
  note           TEXT,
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

CREATE INDEX document_matter ON document (matter_id);
CREATE INDEX document_version_doc ON document_version (document_id);
CREATE INDEX document_version_sha ON document_version (sha256);
