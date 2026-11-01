-- Prepared mailbox DATA, independent of thread commands/operations/events.
-- WAL/FULL profile and the existing rollback/expansion policy stay unchanged.
CREATE TABLE mailbox_claims (
    request_id TEXT NOT NULL PRIMARY KEY,
    tenant_id TEXT NOT NULL,
    recipient_role TEXT NOT NULL,
    node_id TEXT NOT NULL,
    lease_epoch INTEGER NOT NULL CHECK (lease_epoch > 0),
    channel_version INTEGER NOT NULL CHECK (channel_version = 9),
    created_at TEXT NOT NULL,
    -- Once a complete original was recorded, a missing child is corruption,
    -- never a fresh pending request that metadata can repair into an owner.
    command_id TEXT UNIQUE,
    UNIQUE (request_id, command_id)
);
CREATE TRIGGER mailbox_claim_binding_immutable BEFORE UPDATE ON mailbox_claims
WHEN NEW.request_id IS NOT OLD.request_id OR NEW.tenant_id IS NOT OLD.tenant_id
  OR NEW.recipient_role IS NOT OLD.recipient_role OR NEW.node_id IS NOT OLD.node_id
  OR NEW.lease_epoch IS NOT OLD.lease_epoch OR NEW.channel_version IS NOT OLD.channel_version
  OR NEW.created_at IS NOT OLD.created_at OR OLD.command_id IS NOT NULL OR NEW.command_id IS NULL
BEGIN SELECT RAISE(ABORT, 'mailbox claim binding is immutable'); END;

CREATE TABLE mailbox_commands (
    command_id TEXT NOT NULL PRIMARY KEY,
    request_id TEXT NOT NULL UNIQUE,
    tenant_id TEXT NOT NULL,
    recipient_role TEXT NOT NULL,
    input_message_id TEXT NOT NULL,
    root_message_id TEXT NOT NULL,
    reservation_id TEXT NOT NULL,
    lease_epoch INTEGER NOT NULL CHECK (lease_epoch > 0),
    command_json TEXT NOT NULL CHECK (json_valid(command_json)
        AND length(CAST(command_json AS BLOB)) <= 413049),
    command_sha256 BLOB NOT NULL CHECK (length(command_sha256) = 32),
    body_sha256 BLOB NOT NULL CHECK (length(body_sha256) = 32),
    recorded_at TEXT NOT NULL,
    FOREIGN KEY (request_id, command_id) REFERENCES mailbox_claims (request_id, command_id),
    CHECK (COALESCE(json_extract(command_json, '$.command_id') = command_id, 0)),
    CHECK (COALESCE(json_extract(command_json, '$.input.tenant_id') = tenant_id, 0)),
    CHECK (COALESCE(json_extract(command_json, '$.input.recipient_role') = recipient_role, 0)),
    CHECK (COALESCE(json_extract(command_json, '$.input.message_id') = input_message_id, 0)),
    CHECK (COALESCE(json_extract(command_json, '$.root.root_message_id') = root_message_id, 0)),
    CHECK (COALESCE(json_extract(command_json, '$.reservation.reservation_id') = reservation_id, 0)),
    CHECK (COALESCE(json_extract(command_json, '$.lease_epoch') = lease_epoch, 0))
);
CREATE INDEX mailbox_commands_root ON mailbox_commands (tenant_id, recipient_role, root_message_id);
CREATE TRIGGER mailbox_command_immutable BEFORE UPDATE ON mailbox_commands
BEGIN SELECT RAISE(ABORT, 'original mailbox command is immutable'); END;

-- Original-only BODY frame has no exposed_at. These instants come only from
-- a later actual server transport-receipt result, never from issued_at guesses.
CREATE TABLE mailbox_transport_receipts (
    command_id TEXT NOT NULL PRIMARY KEY REFERENCES mailbox_commands (command_id),
    exposed_at TEXT NOT NULL,
    received_at TEXT NOT NULL,
    recorded_at TEXT NOT NULL
);
CREATE TRIGGER mailbox_transport_receipt_immutable BEFORE UPDATE ON mailbox_transport_receipts
BEGIN SELECT RAISE(ABORT, 'mailbox transport receipt is immutable'); END;

PRAGMA user_version = 11;
