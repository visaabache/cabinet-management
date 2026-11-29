-- Sync server database (office computer, ADR-0002 amendment). Encrypted like any
-- other Mizan database. It holds the firm's shared state as fields with versions, the
-- ordered change log every computer pulls from, conflicts, and every computer's
-- audit chain.

CREATE TABLE srv_meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT;

CREATE TABLE srv_user (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  created_at INTEGER NOT NULL
) STRICT;

-- Computers allowed to sync (paired). Revoked ones are refused.
CREATE TABLE srv_device (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  user_id    TEXT,
  status     TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'revoked')),
  created_at INTEGER NOT NULL,
  last_seen  INTEGER
) STRICT;

CREATE TABLE srv_row (
  entity     TEXT NOT NULL,
  entity_id  TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  created_by TEXT NOT NULL,
  device_id  TEXT NOT NULL,
  PRIMARY KEY (entity, entity_id)
) STRICT;

CREATE TABLE srv_field (
  entity    TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  field     TEXT NOT NULL,
  value     TEXT NOT NULL,   -- JSON
  hlc       TEXT NOT NULL,
  PRIMARY KEY (entity, entity_id, field)
) STRICT;

-- Operations already processed, with their result: pushes are idempotent.
CREATE TABLE srv_op (
  op_id       TEXT PRIMARY KEY,
  device_id   TEXT NOT NULL,
  received_at INTEGER NOT NULL,
  result      TEXT NOT NULL   -- JSON
) STRICT;

-- What every computer pulls, in order.
CREATE TABLE srv_log (
  seq       INTEGER PRIMARY KEY AUTOINCREMENT,
  entity    TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  fields    TEXT NOT NULL,   -- JSON {field: {value, hlc}}
  device_id TEXT NOT NULL,
  op_id     TEXT NOT NULL
) STRICT;

CREATE TABLE srv_conflict (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  entity       TEXT NOT NULL,
  entity_id    TEXT NOT NULL,
  field        TEXT NOT NULL,
  server_value TEXT NOT NULL,
  client_value TEXT NOT NULL,
  device_id    TEXT NOT NULL,
  op_id        TEXT NOT NULL,
  created_at   INTEGER NOT NULL,
  status       TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved')),
  resolved_by  TEXT,
  resolved_at  INTEGER
) STRICT;

CREATE TABLE srv_audit (
  seq          INTEGER PRIMARY KEY AUTOINCREMENT,
  device_id    TEXT NOT NULL,
  device_seq   INTEGER NOT NULL,
  at           INTEGER NOT NULL,
  actor        TEXT NOT NULL,
  action       TEXT NOT NULL,
  entity       TEXT,
  entity_id    TEXT,
  payload_hash TEXT,
  prev_hash    TEXT NOT NULL,
  hash         TEXT NOT NULL UNIQUE,
  UNIQUE (device_id, device_seq)
) STRICT;

CREATE TRIGGER srv_audit_no_delete BEFORE DELETE ON srv_audit
BEGIN SELECT RAISE(ABORT, 'srv_audit is append-only'); END;
CREATE TRIGGER srv_audit_no_update BEFORE UPDATE ON srv_audit
BEGIN SELECT RAISE(ABORT, 'srv_audit is append-only'); END;

CREATE INDEX srv_log_entity ON srv_log (entity, entity_id);
CREATE INDEX srv_conflict_open ON srv_conflict (status);
