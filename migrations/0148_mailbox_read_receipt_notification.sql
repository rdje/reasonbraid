-- Publish the first shared open when its transaction commits. Older writers
-- can still insert mail and acknowledge it without producing a read receipt.
CREATE FUNCTION signal_mailbox_read_receipt() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM agent_roles
        WHERE role_id = NEW.sender_id AND tenant_id = NEW.tenant_id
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

CREATE TRIGGER role_message_read_receipt_notify
AFTER UPDATE OF opened_at ON role_messages
FOR EACH ROW
WHEN (OLD.opened_at IS NULL AND NEW.opened_at IS NOT NULL AND NEW.read_receipt_shared)
EXECUTE FUNCTION signal_mailbox_read_receipt();
