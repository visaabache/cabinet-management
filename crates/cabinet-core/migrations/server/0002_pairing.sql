-- M9 stage 2: pairing. The office computer issues one-time pairing codes; each
-- carries a random secret that becomes that computer's key for all its messages.
ALTER TABLE srv_device ADD COLUMN key TEXT;

CREATE TABLE srv_pairing (
  token      TEXT PRIMARY KEY,
  key        TEXT NOT NULL,          -- hex, 32 bytes
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_by    TEXT                    -- device id once used
) STRICT;
