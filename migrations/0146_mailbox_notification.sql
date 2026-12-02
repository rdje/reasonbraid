-- PEER-COLLAB.4.6.2.6.1: PostgreSQL publishes each notice only at the
-- transaction commit. The durable mailbox remains the source of the message.
CREATE FUNCTION signal_mailbox_message() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('rb_mailbox_changed', NEW.recipient_role);
    RETURN NULL;
END;
$$;

CREATE TRIGGER role_message_notify
AFTER INSERT ON role_messages
FOR EACH ROW EXECUTE FUNCTION signal_mailbox_message();
