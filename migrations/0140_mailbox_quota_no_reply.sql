-- R1102 / PEER-COLLAB.4.4.3.4.6.2: one explicit known no-reply reason.
-- expand-safe: retain every prior validity/time/charge rule; append only
-- reply_quota_unavailable. No rows, grants, endpoint or execution is created.
-- Replace the SAME function identity so its existing trigger and effective view
-- both recognize this reason. Applied0135 and immutable history stay untouched.
CREATE OR REPLACE FUNCTION mailbox_accounting_row_valid(
    accounting public.mailbox_command_accounting, original public.mailbox_commands
) RETURNS BOOLEAN
LANGUAGE plpgsql IMMUTABLE SET search_path = pg_catalog AS $$
BEGIN
    IF accounting.command_id IS NULL OR original.command_id IS NULL
       OR accounting.command_id IS DISTINCT FROM original.command_id
       OR accounting.tenant_id IS DISTINCT FROM original.tenant_id THEN
        RETURN FALSE;
    END IF;
    IF (isfinite(accounting.recorded_at)
        AND accounting.recorded_at >= original.issued_at
        AND accounting.recorded_at < original.expires_at) IS NOT TRUE THEN
        RETURN FALSE;
    END IF;
    IF accounting.exposed_at IS NOT NULL AND
       (isfinite(accounting.exposed_at) AND accounting.exposed_at >= accounting.recorded_at
        AND accounting.exposed_at < original.expires_at) IS NOT TRUE THEN
        RETURN FALSE;
    END IF;
    IF accounting.received_at IS NOT NULL AND
       (isfinite(accounting.received_at) AND accounting.exposed_at IS NOT NULL
        AND accounting.received_at >= accounting.exposed_at) IS NOT TRUE THEN
        RETURN FALSE;
    END IF;
    IF accounting.closed_at IS NOT NULL AND
       (isfinite(accounting.closed_at) AND accounting.closed_at >= accounting.recorded_at
        AND (accounting.exposed_at IS NULL OR accounting.closed_at >= accounting.exposed_at)
        AND (accounting.received_at IS NULL OR accounting.closed_at >= accounting.received_at))
        IS NOT TRUE THEN
        RETURN FALSE;
    END IF;
    IF accounting.attempt_id IS NOT NULL
       AND octet_length(accounting.attempt_id) NOT BETWEEN 1 AND 128 THEN
        RETURN FALSE;
    END IF;
    IF accounting.observed_usage IS NOT NULL
       AND public.mailbox_usage_finite(accounting.observed_usage) IS NOT TRUE THEN
        RETURN FALSE;
    END IF;
    IF accounting.state IN ('reserved','offered','received') THEN
        RETURN (accounting.closed_at IS NULL AND accounting.attempt_id IS NULL
            AND accounting.no_reply_reason IS NULL AND accounting.observed_usage IS NULL
            AND accounting.charged_dimensions IS NULL
            AND ((accounting.state = 'reserved' AND accounting.exposed_at IS NULL
                  AND accounting.received_at IS NULL)
              OR (accounting.state = 'offered' AND accounting.exposed_at IS NOT NULL
                  AND accounting.received_at IS NULL)
              OR (accounting.state = 'received' AND accounting.exposed_at IS NOT NULL
                  AND accounting.received_at IS NOT NULL))) IS TRUE;
    END IF;
    IF accounting.state = 'released_unexposed' THEN
        RETURN (accounting.closed_at IS NOT NULL AND accounting.exposed_at IS NULL
            AND accounting.received_at IS NULL AND accounting.attempt_id IS NULL
            AND accounting.no_reply_reason IS NULL AND accounting.observed_usage IS NULL
            AND accounting.charged_dimensions IS NULL) IS TRUE;
    END IF;
    IF accounting.exposed_at IS NULL OR accounting.closed_at IS NULL THEN
        RETURN FALSE;
    END IF;
    IF accounting.state = 'outcome_unknown' THEN
        RETURN (accounting.charged_dimensions IS NULL
            AND accounting.no_reply_reason IS NULL) IS TRUE;
    END IF;
    IF accounting.state IN ('answered','closed_no_reply') THEN
        RETURN (accounting.attempt_id IS NOT NULL
            AND public.mailbox_resources_finite(accounting.charged_dimensions)
            AND accounting.charged_dimensions =
                public.mailbox_known_charge(original.held, accounting.observed_usage)
            AND ((accounting.state = 'answered' AND accounting.no_reply_reason IS NULL)
              OR (accounting.state = 'closed_no_reply' AND accounting.no_reply_reason IN
                  ('known_failure','nonpublishable','input_expired','authority_revoked',
                   'policy_changed','role_retired','reply_refused','input_acknowledged',
                   'reply_quota_unavailable')))) IS TRUE;
    END IF;
    RETURN FALSE;
END;
$$;
