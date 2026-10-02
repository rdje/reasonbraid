-- 0123_message_refusals.sql — PARTICIPATION.2.4 (REASONBRAID-DOC-0255 §6,
-- `docs/decisions/2026-10-02_addressed-delivery-is-a-role-mailbox.md`): a
-- recipient refuses a named sender, or every sender, and a refused send is
-- answered `403 recipient_refuses` and written nowhere.
--
-- The list is the RECIPIENT's own: one row per role and the sender it refuses,
-- `*` standing for every sender. Its key into `agent_roles (role_id,
-- tenant_id)` holds it to a role of its tenant, as `role_messages`' does.
-- A sender is a role's or a person's id, so it is checked by the route, not by
-- a key (`0122`'s reason).

CREATE TABLE message_refusals (
    tenant_id      TEXT        NOT NULL REFERENCES tenants (tenant_id),
    recipient_role TEXT        NOT NULL,
    sender_id      TEXT        NOT NULL CHECK (sender_id <> ''),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, recipient_role, sender_id),
    FOREIGN KEY (recipient_role, tenant_id) REFERENCES agent_roles (role_id, tenant_id)
);
