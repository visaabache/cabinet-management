-- M6: hearings, deadlines, deadline rules and non-working days.
-- No deadline rule is built in (ADR-0005): the firm's lawyers enter each rule with its
-- legal basis and the name of the lawyer who approved it.

CREATE TABLE hearing (
  id             TEXT PRIMARY KEY,
  matter_id      TEXT NOT NULL REFERENCES matter (id),
  kind           TEXT NOT NULL DEFAULT 'hearing',
  held_on        TEXT NOT NULL,
  at_time        TEXT,
  court          TEXT,
  room           TEXT,
  status         TEXT NOT NULL DEFAULT 'scheduled',
  outcome        TEXT,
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

CREATE TABLE deadline_rule (
  id             TEXT PRIMARY KEY,
  name           TEXT NOT NULL,
  legal_basis    TEXT,
  amount         INTEGER NOT NULL,
  unit           TEXT NOT NULL DEFAULT 'days',
  working_days   INTEGER NOT NULL DEFAULT 0,
  approved_by    TEXT NOT NULL,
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

CREATE TABLE deadline (
  id             TEXT PRIMARY KEY,
  matter_id      TEXT NOT NULL REFERENCES matter (id),
  title          TEXT NOT NULL,
  due_on         TEXT NOT NULL,
  rule_id        TEXT REFERENCES deadline_rule (id),
  starts_on      TEXT,
  status         TEXT NOT NULL DEFAULT 'open',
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

CREATE TABLE holiday (
  id             TEXT PRIMARY KEY,
  day            TEXT NOT NULL,
  name           TEXT NOT NULL,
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

CREATE INDEX hearing_matter ON hearing (matter_id);
CREATE INDEX hearing_day ON hearing (held_on);
CREATE INDEX deadline_matter ON deadline (matter_id);
CREATE INDEX deadline_due ON deadline (due_on);
CREATE INDEX holiday_day ON holiday (day);
