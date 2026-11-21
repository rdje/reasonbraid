-- Terminal scheduling history, not native custody or resource credit.
-- Existing schema19 index, Empty decisions and writer columns stay unchanged.
CREATE TABLE mailbox_controller_retirements (
    request_id TEXT NOT NULL PRIMARY KEY REFERENCES mailbox_claims(request_id),
    event_id TEXT NOT NULL UNIQUE REFERENCES mailbox_report_acceptances(event_id),
    retired_at TEXT NOT NULL
);
CREATE TRIGGER mailbox_controller_retirement_fresh BEFORE INSERT ON mailbox_controller_retirements
WHEN NOT EXISTS (
    SELECT 1 FROM mailbox_controller_claims c
    JOIN mailbox_claims q ON q.request_id=c.request_id
    JOIN mailbox_outgoing_reports r ON r.command_id=q.command_id
    JOIN mailbox_report_acceptances a ON a.event_id=r.event_id AND a.command_id=q.command_id
    WHERE c.request_id=NEW.request_id AND c.empty_recorded_at IS NULL
      AND r.event_id=NEW.event_id
)
BEGIN SELECT RAISE(ABORT, 'controller retirement requires its accepted original'); END;
CREATE TRIGGER mailbox_controller_retirement_immutable BEFORE UPDATE ON mailbox_controller_retirements
BEGIN SELECT RAISE(ABORT, 'controller retirement is immutable'); END;
CREATE TRIGGER mailbox_controller_retirement_retained BEFORE DELETE ON mailbox_controller_retirements
BEGIN SELECT RAISE(ABORT, 'controller retirement is retained'); END;
PRAGMA user_version = 20;
