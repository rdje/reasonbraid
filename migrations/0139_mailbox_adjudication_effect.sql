-- R1099 / PEER-COLLAB.4.4.3.4.5.2.1: saved-answer adjudication effect DATA.
-- No route, grant, rows or authority is created. Original report event is a
-- strict EventId in the core codec, not admission/publication or host proof.
-- This CHECK mirrors AdministrativeOperation::KINDS, retaining all old kinds.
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
                'role_retire', 'mailbox_saved_answer_adjudicate'
            ),
            false
        )
    );
