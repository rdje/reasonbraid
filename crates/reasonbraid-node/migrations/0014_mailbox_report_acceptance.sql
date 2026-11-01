-- Fixed server receipt DATA. No constraint is added to an older table.
CREATE TABLE mailbox_report_acceptances (
    event_id TEXT NOT NULL PRIMARY KEY REFERENCES mailbox_outgoing_reports (event_id),
    command_id TEXT NOT NULL REFERENCES mailbox_commands (command_id),
    channel_version INTEGER NOT NULL CHECK (channel_version = 9),
    accepted_lease_epoch INTEGER NOT NULL CHECK (accepted_lease_epoch > 0),
    state TEXT NOT NULL CHECK (state IN ('answered', 'closed_no_reply', 'outcome_unknown')),
    accepted_at TEXT NOT NULL,
    recorded_at TEXT NOT NULL
);
CREATE TRIGGER mailbox_report_acceptance_immutable BEFORE UPDATE ON mailbox_report_acceptances
BEGIN SELECT RAISE(ABORT, 'mailbox report acceptance is immutable'); END;

PRAGMA user_version = 14;
