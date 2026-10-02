-- 0124_role_message_thread.sql — PARTICIPATION.2.5 (REASONBRAID-DOC-0255 §8): a
-- pending invitation reaches its invitee through the mailbox. Inviting a role
-- writes, in the invite's transaction, a message of kind `invitation` that
-- NAMES the thread, so an invitee that was offline learns of it when it reads
-- its mailbox, and can act on it by id.
--
-- The column is nullable and only the server writes it: a principal's send
-- names no thread.

ALTER TABLE role_messages ADD COLUMN thread_id TEXT;

ALTER TABLE role_messages
    -- expand-safe: no `invitation` row exists before this migration (nothing
    -- wrote the kind), and an older binary never writes it, so no row an older
    -- binary writes can violate the check.
    ADD CONSTRAINT role_messages_invitation_names_its_thread
        CHECK (kind <> 'invitation' OR thread_id IS NOT NULL);
