-- M9: conflicts reported by the sync server, shown in the merge screen until a person
-- chooses the value (ADR-0003). Replaced from the server's list on every sync.
CREATE TABLE sync_conflict (
  id            INTEGER PRIMARY KEY,   -- the server's conflict id
  entity        TEXT NOT NULL,
  entity_id     TEXT NOT NULL,
  field         TEXT NOT NULL,
  server_value  TEXT,                  -- JSON
  client_value  TEXT,                  -- JSON: the value that did not win
  device_id     TEXT NOT NULL,         -- computer whose change clashed
  created_at    INTEGER NOT NULL
) STRICT;
