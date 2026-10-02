-- 0122_role_messages.sql — PARTICIPATION.2.2 (REASONBRAID-DOC-0255,
-- `docs/decisions/2026-10-02_addressed-delivery-is-a-role-mailbox.md`): the
-- per-ROLE mailbox, so one principal can leave a question, a bug report or any
-- demand for a named role whether or not that role is online, and the role
-- reads it when it returns.
--
-- Security class 1 (REASONBRAID-DOC-0162): this lets one principal write into
-- another's pending items, and the one-tenant rule is held by the DATABASE as
-- well as by the route. The recipient key is `(recipient_role, tenant_id)`
-- into `agent_roles (role_id, tenant_id)`, so a message whose recipient is a
-- role of another tenant cannot exist, whatever a future writer forgets.
--
-- ⛔ No `BIGSERIAL` cursor. The tenant export leaves a database-assigned column
-- behind and orders a table's rows by their text (`tenant_export::assigned`,
-- `read_carried`), so a sequence would be renumbered in that order on import
-- and a recipient's messages would arrive reordered. The order is
-- `(created_at, message_id)`, both the tenant's record, both carried.
--
-- ⛔ No foreign key from `reply_to` to this table. The import orders tables by
-- their keys and refuses a table that needs itself
-- (`tenant_import::ordered`), so the send route checks a reply's target
-- instead, in the send's transaction: a message of the same tenant the sender
-- sent or received.

-- expand-safe: role_id is already the primary key, so the pair is unique for
-- every row an older binary wrote or will write; the index only lets the
-- mailbox's recipient key name the tenant beside the role.
CREATE UNIQUE INDEX agent_roles_role_tenant ON agent_roles (role_id, tenant_id);

CREATE TABLE role_messages (
    message_id      TEXT        NOT NULL PRIMARY KEY,
    tenant_id       TEXT        NOT NULL REFERENCES tenants (tenant_id),
    -- A role or a human principal; both identity tables are keyed by id alone,
    -- so the sender is checked by the route's authorization, not by a key.
    sender_id       TEXT        NOT NULL,
    recipient_role  TEXT        NOT NULL,
    kind            TEXT        NOT NULL CHECK (kind IN
                        ('question', 'bug_report', 'feature_request', 'reply', 'invitation', 'other')),
    body            TEXT        NOT NULL CHECK (octet_length(body) BETWEEN 1 AND 65536),
    reply_to        TEXT,
    idempotency_key TEXT        NOT NULL CHECK (idempotency_key <> ''),
    created_at      TIMESTAMPTZ NOT NULL,
    expires_at      TIMESTAMPTZ NOT NULL,
    acknowledged_at TIMESTAMPTZ,
    CHECK (expires_at > created_at),
    CHECK (kind <> 'reply' OR reply_to IS NOT NULL),
    FOREIGN KEY (recipient_role, tenant_id) REFERENCES agent_roles (role_id, tenant_id),
    UNIQUE (tenant_id, sender_id, idempotency_key)
);

-- A recipient's mailbox, oldest first: the read `PARTICIPATION.2.3` builds.
CREATE INDEX role_messages_mailbox ON role_messages (tenant_id, recipient_role, created_at, message_id);
-- A sender's view of what it sent (`.2.3`'s `GET /v1/messages/sent`).
CREATE INDEX role_messages_sent ON role_messages (tenant_id, sender_id, created_at, message_id);

-- The sixth quota scope: how many messages a principal may SEND in a window.
-- ⛔ Its own scope rather than a second reader of `principal`, which counts MCP
-- write calls (`0089`'s rule: a quota row's scope has ONE meaning per surface).
ALTER TABLE usage_quotas
    DROP CONSTRAINT usage_quotas_scope_kind_check,
    -- expand-safe: widens the CHECK by one value in one statement; every row an
    -- older binary writes uses one of the five kinds it already allowed.
    ADD CONSTRAINT usage_quotas_scope_kind_check
        CHECK (scope_kind IN ('tenant', 'principal', 'resolver', 'destination', 'initiator', 'sender'));

-- Every EXISTING principal gets the dev default, as new ones do at enrolment
-- (`quota::insert_sender_default_in_tx`). ⚠️ `0089`'s honesty applies: 1000 per
-- hour is the dev SHAPE, not a measured production figure.
INSERT INTO usage_quotas (quota_id, tenant_id, scope_kind, scope_id, ceiling, window_seconds)
SELECT 'quo_' || r.role_id || '_sends', r.tenant_id, 'sender', r.role_id, 1000, 3600
FROM agent_roles r
ON CONFLICT (tenant_id, scope_kind, scope_id) DO NOTHING;

INSERT INTO usage_quotas (quota_id, tenant_id, scope_kind, scope_id, ceiling, window_seconds)
SELECT 'quo_' || h.principal_id || '_sends', h.tenant_id, 'sender', h.principal_id, 1000, 3600
FROM human_principals h
ON CONFLICT (tenant_id, scope_kind, scope_id) DO NOTHING;
