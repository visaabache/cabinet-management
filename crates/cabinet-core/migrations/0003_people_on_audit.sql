-- Names shown in the activity log. Each installation has one owner (PLAN.md); when
-- computers sync (M9) every owner and computer appears here, so any change can be
-- shown as "who, when, on which computer".
CREATE TABLE user_profile (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  created_at INTEGER NOT NULL
) STRICT;

INSERT INTO user_profile (id, name, created_at)
SELECT u.value, n.value, 0
FROM app_meta u JOIN app_meta n ON n.key = 'user_name'
WHERE u.key = 'user_id';

CREATE INDEX audit_event_entity ON audit_event (entity_id);
CREATE INDEX audit_event_at ON audit_event (at);
