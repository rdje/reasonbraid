ALTER TABLE agent_roles
    ADD COLUMN mailbox_read_receipt_events BOOLEAN NOT NULL DEFAULT TRUE;

-- expand-safe: existing roles keep the previous default. An explicit opt-out
-- suppresses an optional notice while durable sent receipts are preserved.
-- Filtering here also honors saved choices during a compatible binary fallback.
CREATE OR REPLACE FUNCTION signal_mailbox_read_receipt() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM agent_roles
        WHERE role_id = NEW.sender_id AND tenant_id = NEW.tenant_id
          AND mailbox_read_receipt_events
    ) THEN
        PERFORM pg_notify('rb_mailbox_read_receipt', json_build_object(
            'sender_role', NEW.sender_id,
            'message_id', NEW.message_id,
            'opened_at', NEW.opened_at
        )::text);
    END IF;
    RETURN NULL;
END;
$$;
