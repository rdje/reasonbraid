-- A fresh content read may share a receipt for a previously private message.
-- Publish only the first shared time, leaving older private times undisclosed.
-- The original trigger handles rows that have no prior opening time.
CREATE TRIGGER role_message_private_read_receipt_notify
AFTER UPDATE OF opened_at ON role_messages
FOR EACH ROW
WHEN (OLD.opened_at IS NOT NULL AND NOT OLD.read_receipt_shared
      AND NEW.opened_at IS NOT NULL AND NEW.read_receipt_shared)
EXECUTE FUNCTION signal_mailbox_read_receipt();
