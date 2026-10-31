-- R1117 / PEER-COLLAB.4.4.3.7.3.2.1: stable grant-request effect DATA.
-- No actual Handle grant/issuer/route. Existing carried effect history is the
-- receipt; actual service must require matching grant and current admissions.
ALTER TABLE administrative_effects
    DROP CONSTRAINT administrative_effects_operation_check,
    -- expand-safe: append one kind; preserve every previously allowed operation.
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
                'role_retire', 'mailbox_saved_answer_adjudicate',
                'mailbox_policy_provision', 'mailbox_handle_grant_issue'
            ),
            false
        )
    );

-- expand-safe: this kind was forbidden before this migration; existing effects
-- are unchanged. Reconciliation NoOp/refusal attempts are separate history.
CREATE UNIQUE INDEX administrative_effects_mailbox_grant_request_applied
    ON administrative_effects (tenant_id, (operation->>'request_id'))
    WHERE operation->>'kind' = 'mailbox_handle_grant_issue'
      AND outcome->>'kind' = 'applied';
