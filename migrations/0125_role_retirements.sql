-- 0125_role_retirements.sql — PARTICIPATION.3.2.1 (REASONBRAID-DOC-0257,
-- `docs/decisions/2026-10-02_gone-is-a-retired-role-declared-by-its-tenant.md`):
-- a role that is GONE, not away. Its tenant's administrator retires it, with a
-- reason, and nothing undoes it: no route deletes from this table, so a
-- retired role stays retired whatever enrols afterwards.
--
-- One row per retired role, keyed into `agent_roles (role_id, tenant_id)` so a
-- retirement names a role of its own tenant, and into the admission that
-- permitted it, as an administrative effect is (`0058`).

CREATE TABLE role_retirements (
    role_id    TEXT        NOT NULL PRIMARY KEY,
    tenant_id  TEXT        NOT NULL REFERENCES tenants (tenant_id),
    retired_at TIMESTAMPTZ NOT NULL,
    reason     TEXT        NOT NULL CHECK (octet_length(reason) BETWEEN 1 AND 1024),
    record_id  TEXT        NOT NULL,
    FOREIGN KEY (role_id, tenant_id) REFERENCES agent_roles (role_id, tenant_id),
    FOREIGN KEY (record_id, tenant_id) REFERENCES authorization_records (record_id, tenant_id)
);

-- The seventeenth administrative operation, `role_retire`. The vocabulary
-- mirrors `AdministrativeOperation::KINDS` (`0106`'s precedent), and the
-- control that pinned sixteen pins seventeen.
ALTER TABLE administrative_effects
    DROP CONSTRAINT administrative_effects_operation_check,
    -- expand-safe: widens the CHECK by one kind in one statement; every row an
    -- older binary writes names one of the sixteen kinds it already allowed.
    ADD CONSTRAINT administrative_effects_operation_check CHECK (
        COALESCE(
            jsonb_typeof(operation) = 'object'
            AND operation->>'kind' IN (
                'grant_revoke', 'boundary_revoke', 'breaker_arm',
                'breaker_reset', 'node_enroll_token_issue', 'node_revoke',
                'node_command_replay', 'node_command_replay_possible_duplicate',
                'node_command_quarantine', 'node_inbox_prune',
                'node_attempt_adjudicate',
                'profile_card_import', 'capability_claim_attest', 'federation_direction_propose',
                'federation_direction_accept', 'federation_direction_revoke',
                'role_retire'
            ),
            false
        )
    );
