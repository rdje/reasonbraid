-- Explicit opens are independent of processing ACKs. Existing and older
-- writers leave messages unopened. Read-receipt sharing defaults on for roles.
ALTER TABLE agent_roles
    ADD COLUMN mailbox_read_receipts BOOLEAN NOT NULL DEFAULT TRUE;

ALTER TABLE role_messages
    ADD COLUMN opened_at TIMESTAMPTZ,
    ADD COLUMN read_receipt_shared BOOLEAN NOT NULL DEFAULT FALSE,
    -- expand-safe: the check covers only new columns. Older message writers
    -- leave opened_at NULL and read_receipt_shared FALSE.
    ADD CONSTRAINT role_message_receipt_requires_open
        CHECK (NOT read_receipt_shared OR opened_at IS NOT NULL);
