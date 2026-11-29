-- M0 foundation: device identity, append-only audit log, sync bookkeeping.

CREATE TABLE app_meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT;

CREATE TABLE device (
  id         TEXT PRIMARY KEY,          -- UUIDv7
  name       TEXT NOT NULL,
  created_at INTEGER NOT NULL           -- unix milliseconds
) STRICT;

-- Tamper-evident audit log (ADR-0003). Each device keeps its own hash chain:
-- hash = SHA-256 over the canonical encoding of the row including prev_hash.
CREATE TABLE audit_event (
  device_id    TEXT    NOT NULL,
  device_seq   INTEGER NOT NULL,        -- 1, 2, 3 ... per device, no gaps
  server_seq   INTEGER,                 -- assigned by the sync server (M9)
  at           INTEGER NOT NULL,        -- unix milliseconds
  actor        TEXT    NOT NULL,
  action       TEXT    NOT NULL,
  entity       TEXT,
  entity_id    TEXT,
  payload_hash TEXT,                    -- SHA-256 of the canonical payload, if any
  prev_hash    TEXT    NOT NULL,
  hash         TEXT    NOT NULL UNIQUE,
  PRIMARY KEY (device_id, device_seq)
) STRICT;

-- Append-only: rows can never be deleted, and the only allowed update is the sync
-- server stamping server_seq once.
CREATE TRIGGER audit_event_no_delete BEFORE DELETE ON audit_event
BEGIN
  SELECT RAISE(ABORT, 'audit_event is append-only');
END;

CREATE TRIGGER audit_event_no_update BEFORE UPDATE ON audit_event
WHEN NOT (
  OLD.server_seq IS NULL AND NEW.server_seq IS NOT NULL
  AND NEW.device_id = OLD.device_id AND NEW.device_seq = OLD.device_seq
  AND NEW.at = OLD.at AND NEW.actor = OLD.actor AND NEW.action = OLD.action
  AND NEW.entity IS OLD.entity AND NEW.entity_id IS OLD.entity_id
  AND NEW.payload_hash IS OLD.payload_hash
  AND NEW.prev_hash = OLD.prev_hash AND NEW.hash = OLD.hash
)
BEGIN
  SELECT RAISE(ABORT, 'audit_event is append-only');
END;

-- Every local change is queued here in the same transaction (ADR-0002).
CREATE TABLE sync_outbox (
  op_id        TEXT PRIMARY KEY,        -- UUIDv7, makes pushes idempotent
  entity       TEXT NOT NULL,
  entity_id    TEXT NOT NULL,
  base_rev     INTEGER,
  changes_json TEXT NOT NULL,
  created_hlc  TEXT NOT NULL
) STRICT;

CREATE TABLE sync_cursor (
  stream          TEXT PRIMARY KEY,
  last_server_seq INTEGER NOT NULL DEFAULT 0
) STRICT;
