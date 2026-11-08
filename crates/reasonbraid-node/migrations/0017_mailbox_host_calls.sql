-- Mailbox-only call maximum/possible-dispatch DATA under an existing full hold.
-- No generic host scope, new root reservation, producer or completion authority.
CREATE TABLE mailbox_host_call_holds (
    call_id TEXT NOT NULL PRIMARY KEY CHECK (
        typeof(call_id) = 'text' AND length(CAST(call_id AS BLOB)) BETWEEN 1 AND 128),
    command_id TEXT NOT NULL REFERENCES mailbox_local_holds (command_id),
    attempt_id TEXT NOT NULL REFERENCES mailbox_local_holds (attempt_id),
    calls INTEGER NOT NULL CHECK (typeof(calls) = 'integer' AND calls = 1),
    input_tokens INTEGER NOT NULL CHECK (typeof(input_tokens) = 'integer' AND input_tokens >= 0),
    output_tokens INTEGER NOT NULL CHECK (typeof(output_tokens) = 'integer' AND output_tokens >= 0),
    wall_clock_seconds INTEGER NOT NULL CHECK (
        typeof(wall_clock_seconds) = 'integer' AND wall_clock_seconds > 0),
    request_bytes INTEGER NOT NULL CHECK (typeof(request_bytes) = 'integer' AND request_bytes >= 0),
    response_bytes INTEGER NOT NULL CHECK (typeof(response_bytes) = 'integer' AND response_bytes >= 0),
    recorded_at TEXT NOT NULL,
    FOREIGN KEY (command_id, attempt_id) REFERENCES mailbox_operations (command_id, attempt_id)
);
CREATE INDEX mailbox_host_call_original ON mailbox_host_call_holds (command_id, attempt_id);
CREATE TRIGGER mailbox_host_call_original_bound BEFORE INSERT ON mailbox_host_call_holds
WHEN NOT EXISTS (SELECT 1 FROM mailbox_local_holds
                 WHERE command_id = NEW.command_id AND attempt_id = NEW.attempt_id)
BEGIN SELECT RAISE(ABORT, 'mailbox host call has no matching original local hold'); END;
-- REPLACE can suppress delete triggers when recursive_triggers is off. Refuse
-- an existing key before conflict handling, without changing connection policy.
CREATE TRIGGER mailbox_host_call_hold_fresh BEFORE INSERT ON mailbox_host_call_holds
WHEN EXISTS (SELECT 1 FROM mailbox_host_call_holds WHERE call_id = NEW.call_id)
BEGIN SELECT RAISE(ABORT, 'mailbox host call hold already exists'); END;
CREATE TRIGGER mailbox_host_call_hold_immutable BEFORE UPDATE ON mailbox_host_call_holds
BEGIN SELECT RAISE(ABORT, 'mailbox host call hold is immutable'); END;
CREATE TRIGGER mailbox_host_call_hold_retained BEFORE DELETE ON mailbox_host_call_holds
BEGIN SELECT RAISE(ABORT, 'mailbox host call hold must remain retained'); END;

-- A single durable intent, not evidence that the provider ran or was joined.
-- Separate insertion lets a transaction bind the exact original hold once;
-- future admission code must enforce fresh original/policy/headroom checks.
CREATE TABLE mailbox_host_call_dispatches (
    call_id TEXT NOT NULL PRIMARY KEY REFERENCES mailbox_host_call_holds (call_id),
    recorded_at TEXT NOT NULL
);
CREATE TRIGGER mailbox_host_call_dispatch_fresh BEFORE INSERT ON mailbox_host_call_dispatches
WHEN EXISTS (SELECT 1 FROM mailbox_host_call_dispatches WHERE call_id = NEW.call_id)
BEGIN SELECT RAISE(ABORT, 'mailbox host call dispatch already exists'); END;
CREATE TRIGGER mailbox_host_call_dispatch_immutable BEFORE UPDATE ON mailbox_host_call_dispatches
BEGIN SELECT RAISE(ABORT, 'mailbox host call dispatch is immutable'); END;
CREATE TRIGGER mailbox_host_call_dispatch_retained BEFORE DELETE ON mailbox_host_call_dispatches
BEGIN SELECT RAISE(ABORT, 'mailbox host call dispatch must remain retained'); END;

PRAGMA user_version = 17;
