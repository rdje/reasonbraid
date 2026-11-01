-- Nullable marker is new vocabulary: older writers leave it NULL or unchanged.
-- No old field is narrowed and no unique index is added to an older table.
ALTER TABLE mailbox_attempts ADD COLUMN local_budget_recorded INTEGER;
CREATE TRIGGER mailbox_local_budget_marker_immutable BEFORE UPDATE ON mailbox_attempts
WHEN OLD.local_budget_recorded IS NOT NULL
 AND NEW.local_budget_recorded IS NOT OLD.local_budget_recorded
BEGIN SELECT RAISE(ABORT, 'mailbox local budget marker is immutable'); END;

CREATE TABLE mailbox_local_roots (
    tenant_id TEXT NOT NULL,
    recipient_role TEXT NOT NULL,
    root_message_id TEXT NOT NULL,
    first_command_id TEXT NOT NULL REFERENCES mailbox_commands (command_id),
    original_limits TEXT NOT NULL CHECK (json_valid(original_limits)
        AND length(CAST(original_limits AS BLOB)) <= 8192),
    founding_policy TEXT NOT NULL CHECK (json_valid(founding_policy)
        AND length(CAST(founding_policy AS BLOB)) <= 8192),
    policy_sha256 BLOB NOT NULL CHECK (length(policy_sha256) = 32),
    clock_offset_ms INTEGER NOT NULL,
    local_cut TEXT NOT NULL,
    created_at TEXT NOT NULL,
    admission_count INTEGER NOT NULL CHECK (admission_count > 0),
    PRIMARY KEY (tenant_id, recipient_role, root_message_id)
);
CREATE TRIGGER mailbox_local_root_immutable BEFORE UPDATE ON mailbox_local_roots
WHEN NEW.tenant_id IS NOT OLD.tenant_id OR NEW.recipient_role IS NOT OLD.recipient_role
 OR NEW.root_message_id IS NOT OLD.root_message_id OR NEW.original_limits IS NOT OLD.original_limits
 OR NEW.first_command_id IS NOT OLD.first_command_id
 OR NEW.founding_policy IS NOT OLD.founding_policy OR NEW.policy_sha256 IS NOT OLD.policy_sha256
 OR NEW.clock_offset_ms IS NOT OLD.clock_offset_ms OR NEW.local_cut IS NOT OLD.local_cut
 OR NEW.created_at IS NOT OLD.created_at OR NEW.admission_count != OLD.admission_count + 1
BEGIN SELECT RAISE(ABORT, 'mailbox local root identity or count is immutable'); END;

CREATE TABLE mailbox_local_holds (
    command_id TEXT NOT NULL PRIMARY KEY REFERENCES mailbox_attempts (command_id),
    attempt_id TEXT NOT NULL UNIQUE REFERENCES mailbox_attempts (attempt_id),
    tenant_id TEXT NOT NULL,
    recipient_role TEXT NOT NULL,
    root_message_id TEXT NOT NULL,
    held TEXT NOT NULL CHECK (json_valid(held) AND length(CAST(held AS BLOB)) <= 8192),
    policy_json TEXT NOT NULL CHECK (json_valid(policy_json)
        AND length(CAST(policy_json AS BLOB)) <= 8192),
    policy_sha256 BLOB NOT NULL CHECK (length(policy_sha256) = 32),
    command_sha256 BLOB NOT NULL CHECK (length(command_sha256) = 32),
    clock_offset_ms INTEGER NOT NULL,
    admitted_at TEXT NOT NULL,
    deadline TEXT NOT NULL,
    FOREIGN KEY (tenant_id, recipient_role, root_message_id)
        REFERENCES mailbox_local_roots (tenant_id, recipient_role, root_message_id)
);
CREATE TRIGGER mailbox_local_hold_immutable BEFORE UPDATE ON mailbox_local_holds
BEGIN SELECT RAISE(ABORT, 'mailbox local hold is immutable'); END;

PRAGMA user_version = 15;
