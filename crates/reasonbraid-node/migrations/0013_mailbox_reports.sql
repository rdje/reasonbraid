-- One fixed outgoing report per original physical mailbox command. Marker plus
-- full payload and any terminal transition commit in the same write transaction.
CREATE TABLE mailbox_report_bindings (
    command_id TEXT NOT NULL PRIMARY KEY REFERENCES mailbox_commands (command_id),
    attempt_id TEXT NOT NULL UNIQUE REFERENCES mailbox_attempts (attempt_id),
    event_id TEXT NOT NULL UNIQUE,
    UNIQUE (command_id, attempt_id, event_id)
);
CREATE TRIGGER mailbox_report_binding_immutable BEFORE UPDATE ON mailbox_report_bindings
BEGIN SELECT RAISE(ABORT, 'mailbox report binding is immutable'); END;

CREATE TABLE mailbox_outgoing_reports (
    event_id TEXT NOT NULL PRIMARY KEY,
    command_id TEXT NOT NULL UNIQUE,
    attempt_id TEXT NOT NULL UNIQUE,
    channel_version INTEGER NOT NULL CHECK (channel_version = 9),
    disposition TEXT NOT NULL CHECK (disposition IN ('ordinary', 'completion_uncertain')),
    report_json TEXT NOT NULL CHECK (json_valid(report_json)
        AND length(CAST(report_json AS BLOB)) <= 393524),
    report_sha256 BLOB NOT NULL CHECK (length(report_sha256) = 32),
    recorded_at TEXT NOT NULL,
    FOREIGN KEY (command_id, attempt_id, event_id)
        REFERENCES mailbox_report_bindings (command_id, attempt_id, event_id),
    CHECK (COALESCE(json_extract(report_json, '$.command_id') = command_id, 0)),
    CHECK (COALESCE(json_extract(report_json, '$.attempt_id') = attempt_id, 0))
);
CREATE TRIGGER mailbox_outgoing_report_immutable BEFORE UPDATE ON mailbox_outgoing_reports
BEGIN SELECT RAISE(ABORT, 'mailbox outgoing report is immutable'); END;

PRAGMA user_version = 13;
