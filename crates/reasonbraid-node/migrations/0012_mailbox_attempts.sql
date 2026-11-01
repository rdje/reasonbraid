-- Mailbox-only local operation/attempt DATA. No thread or execution owner.
CREATE TABLE mailbox_operations (
    command_id TEXT NOT NULL PRIMARY KEY REFERENCES mailbox_commands (command_id),
    attempt_id TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    UNIQUE (command_id, attempt_id)
);
CREATE TRIGGER mailbox_operation_immutable BEFORE UPDATE ON mailbox_operations
BEGIN SELECT RAISE(ABORT, 'mailbox operation binding is immutable'); END;

CREATE TABLE mailbox_attempts (
    attempt_id TEXT NOT NULL PRIMARY KEY,
    command_id TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('prepared', 'dispatched', 'completed',
        'failed_before_dispatch', 'failed_known', 'outcome_unknown', 'reconciled')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (command_id, attempt_id) REFERENCES mailbox_operations (command_id, attempt_id)
);
CREATE TRIGGER mailbox_attempt_identity_immutable BEFORE UPDATE ON mailbox_attempts
WHEN NEW.attempt_id IS NOT OLD.attempt_id OR NEW.command_id IS NOT OLD.command_id
  OR NEW.created_at IS NOT OLD.created_at
BEGIN SELECT RAISE(ABORT, 'mailbox attempt identity is immutable'); END;

CREATE TABLE mailbox_attempt_transitions (
    attempt_id TEXT NOT NULL REFERENCES mailbox_attempts (attempt_id),
    seq INTEGER NOT NULL CHECK (seq > 0),
    from_status TEXT,
    event TEXT,
    to_status TEXT NOT NULL,
    at TEXT NOT NULL,
    PRIMARY KEY (attempt_id, seq)
);
CREATE TRIGGER mailbox_attempt_transition_immutable BEFORE UPDATE ON mailbox_attempt_transitions
BEGIN SELECT RAISE(ABORT, 'mailbox attempt history is immutable'); END;

PRAGMA user_version = 12;
