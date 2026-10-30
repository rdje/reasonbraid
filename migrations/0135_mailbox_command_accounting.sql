-- R1078 / PEER-COLLAB.4.4.3.2.2.3.2.2.2: accounting DATA, no activation.
-- No rows/backfill/grants. Missing accounting is unknown/full-held, never a
-- reason to fabricate a reserved state or reconstruct dispatch/host custody.
CREATE FUNCTION mailbox_usage_finite(payload JSONB) RETURNS BOOLEAN
LANGUAGE plpgsql IMMUTABLE STRICT SET search_path = pg_catalog AS $$
BEGIN
    IF jsonb_typeof(payload) IS DISTINCT FROM 'object' THEN
        RETURN FALSE;
    END IF;
    -- Check keys BEFORE stripping nulls: even an unknown:null key refuses.
    IF EXISTS (SELECT 1 FROM jsonb_object_keys(payload) AS entry(dimension)
               WHERE dimension NOT IN
                 ('calls','input_tokens','output_tokens','wall_clock_seconds')) THEN
        RETURN FALSE;
    END IF;
    RETURN public.mailbox_resources_finite(
        '{"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0}'::JSONB
        || jsonb_strip_nulls(payload));
END;
$$;

CREATE FUNCTION mailbox_known_charge(held JSONB, observed JSONB) RETURNS JSONB
LANGUAGE plpgsql IMMUTABLE SET search_path = pg_catalog AS $$
BEGIN
    IF public.mailbox_resources_finite(held) IS NOT TRUE
       OR (observed IS NOT NULL AND public.mailbox_usage_finite(observed) IS NOT TRUE) THEN
        RETURN NULL;
    END IF;
    -- Zero and over-hold observations replace only their own dimension.
    -- Absent/null observations keep that dimension's original held amount.
    RETURN held || COALESCE(jsonb_strip_nulls(observed), '{}'::JSONB);
END;
$$;

CREATE TABLE mailbox_command_accounting (
    command_id         TEXT        NOT NULL PRIMARY KEY,
    tenant_id          TEXT        NOT NULL,
    recorded_at        TIMESTAMPTZ NOT NULL,
    state              TEXT        NOT NULL DEFAULT 'reserved',
    exposed_at         TIMESTAMPTZ,
    received_at        TIMESTAMPTZ,
    closed_at          TIMESTAMPTZ,
    attempt_id         TEXT,
    no_reply_reason    TEXT,
    observed_usage     JSONB,
    charged_dimensions JSONB,
    FOREIGN KEY (tenant_id, command_id)
        REFERENCES mailbox_commands (tenant_id, command_id)
);

-- Pure structural validator, reused on writes AND by the fail-closed view.
-- Typed composites avoid JSON timestamp coercion or an independent validator.
-- A valid row is DATA, not live authority, measured usage or host proof.
CREATE FUNCTION mailbox_accounting_row_valid(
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
                   'policy_changed','role_retired','reply_refused','input_acknowledged')))) IS TRUE;
    END IF;
    RETURN FALSE;
END;
$$;

CREATE FUNCTION mailbox_accounting_guard() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    original public.mailbox_commands%ROWTYPE;
BEGIN
    IF TG_OP = 'UPDATE' THEN
        IF ROW(NEW.command_id,NEW.tenant_id,NEW.recorded_at)
           IS DISTINCT FROM ROW(OLD.command_id,OLD.tenant_id,OLD.recorded_at) THEN
            RAISE EXCEPTION 'mailbox accounting identity and creation time are fixed'
                USING ERRCODE = '23514';
        END IF;
        IF NOT ((OLD.state = 'reserved' AND NEW.state IN ('offered','released_unexposed'))
             OR (OLD.state = 'offered' AND NEW.state = 'received')
             OR (OLD.state IN ('offered','received')
                 AND NEW.state IN ('outcome_unknown','answered','closed_no_reply'))) THEN
            RAISE EXCEPTION 'mailbox accounting has no such ordinary transition'
                USING ERRCODE = '23514';
        END IF;
        IF OLD.exposed_at IS NOT NULL AND NEW.exposed_at IS DISTINCT FROM OLD.exposed_at THEN
            RAISE EXCEPTION 'mailbox first exposure is fixed' USING ERRCODE = '23514';
        END IF;
        IF NEW.received_at IS DISTINCT FROM OLD.received_at
           AND NOT (OLD.state = 'offered' AND NEW.state = 'received'
                    AND OLD.received_at IS NULL) THEN
            RAISE EXCEPTION 'mailbox first receipt changes only at receipt'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    SELECT * INTO original FROM public.mailbox_commands
     WHERE command_id = NEW.command_id AND tenant_id = NEW.tenant_id;
    IF NOT FOUND THEN
        RETURN NEW; -- the scoped FK owns a missing/foreign command refusal
    END IF;
    IF public.mailbox_accounting_row_valid(NEW, original) IS NOT TRUE THEN
        RAISE EXCEPTION 'mailbox accounting state, time, observation or charge is invalid'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_accounting_guard BEFORE INSERT OR UPDATE ON mailbox_command_accounting
FOR EACH ROW EXECUTE FUNCTION mailbox_accounting_guard();

-- No clock/expiry shortcut. Even absent or structurally invalid child data
-- counts the immutable full hold. Known charge is conservative, not a bill.
CREATE VIEW mailbox_accounting_effective AS
SELECT c.tenant_id, c.command_id, c.input_message_id, c.recipient_role,
       a.state, (a.command_id IS NOT NULL) AS accounting_present,
       v.valid AS accounting_valid, c.held AS held_dimensions,
       CASE
         WHEN v.valid AND a.state IN ('answered','closed_no_reply') THEN a.charged_dimensions
         WHEN v.valid AND a.state = 'released_unexposed' THEN
           '{"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0}'::JSONB
         ELSE c.held
       END AS effective_dimensions,
       a.observed_usage, a.charged_dimensions, a.exposed_at, a.received_at, a.closed_at
  FROM mailbox_commands c
  LEFT JOIN mailbox_command_accounting a
    ON (a.tenant_id,a.command_id) = (c.tenant_id,c.command_id)
  CROSS JOIN LATERAL (SELECT public.mailbox_accounting_row_valid(a,c) AS valid) v;
