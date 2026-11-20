-- Old writers leave this nullable marker alone. A report row by itself never
-- certifies original completion and must not retroactively release a hold.
ALTER TABLE mailbox_attempts ADD COLUMN local_settlement_recorded INTEGER;
CREATE TRIGGER mailbox_local_settlement_marker_immutable BEFORE UPDATE ON mailbox_attempts
WHEN OLD.local_settlement_recorded IS NOT NULL
 AND NEW.local_settlement_recorded IS NOT OLD.local_settlement_recorded
BEGIN SELECT RAISE(ABORT, 'mailbox local settlement marker is immutable'); END;

CREATE TABLE mailbox_local_settlements (
    command_id TEXT NOT NULL PRIMARY KEY REFERENCES mailbox_local_holds (command_id),
    attempt_id TEXT NOT NULL UNIQUE REFERENCES mailbox_local_holds (attempt_id),
    event_id TEXT NOT NULL UNIQUE,
    charged TEXT NOT NULL CHECK (json_valid(charged)
        AND length(CAST(charged AS BLOB)) <= 8192),
    recorded_at TEXT NOT NULL,
    FOREIGN KEY (command_id, attempt_id, event_id)
        REFERENCES mailbox_report_bindings (command_id, attempt_id, event_id)
);
CREATE TRIGGER mailbox_local_settlement_fresh BEFORE INSERT ON mailbox_local_settlements
WHEN EXISTS (SELECT 1 FROM mailbox_local_settlements WHERE command_id = NEW.command_id
 OR attempt_id = NEW.attempt_id OR event_id = NEW.event_id)
BEGIN SELECT RAISE(ABORT, 'mailbox local settlement already exists'); END;
CREATE TRIGGER mailbox_local_settlement_immutable BEFORE UPDATE ON mailbox_local_settlements
BEGIN SELECT RAISE(ABORT, 'mailbox local settlement is immutable'); END;
CREATE TRIGGER mailbox_local_settlement_retained BEFORE DELETE ON mailbox_local_settlements
BEGIN SELECT RAISE(ABORT, 'mailbox local settlement must remain retained'); END;

PRAGMA user_version = 18;
