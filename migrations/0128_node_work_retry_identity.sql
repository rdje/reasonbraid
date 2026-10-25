-- R0770 / PEER-COLLAB.4.3.2.2.2.3.6.2.3.1.1: a risky retry is a new
-- physical command with its own immutable reservation, but one logical answer.
-- NULL root means this command is its own root (including pre-upgrade rows).
ALTER TABLE node_inbox ADD COLUMN work_root_command_id TEXT;
ALTER TABLE node_inbox ADD COLUMN superseded_by_command_id TEXT;

-- Deliberately leave node_inbox_state unchanged. Its previously expanded i.*
-- retains the existing columns/order, and these are private control metadata,
-- not new delivery states or fields in a polled command's payload.
-- No historical retry generations can be reconstructed from overwritten JSON.
