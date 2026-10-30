-- R1073 / PEER-COLLAB.4.4.3.2.2.1: explicit finite mailbox policy records.
-- No default rows or grants, no thread-table weakening, no execution activation.
-- Every policy change is a new immutable version; the allocation selects one.
-- Carried DAG: identities/audit -> versions -> allocation. No assigned sequences.

-- Fixed four-dimensional finite data, never optional/unmetered/unlimited.
-- Validate type/width before numeric casts. JSONB exponent spellings can
-- canonicalize to whole numbers; no value is rounded or clamped here.
CREATE FUNCTION mailbox_resources_finite(payload JSONB) RETURNS BOOLEAN
LANGUAGE plpgsql IMMUTABLE STRICT SET search_path = pg_catalog AS $$
DECLARE
    dimension_name TEXT;
    amount_text TEXT;
    field_count INTEGER;
BEGIN
    IF jsonb_typeof(payload) IS DISTINCT FROM 'object' THEN
        RETURN FALSE;
    END IF;
    SELECT count(*) INTO field_count FROM jsonb_object_keys(payload);
    IF field_count <> 4 THEN
        RETURN FALSE;
    END IF;
    FOREACH dimension_name IN ARRAY
        ARRAY['calls', 'input_tokens', 'output_tokens', 'wall_clock_seconds']
    LOOP
        IF jsonb_typeof(payload -> dimension_name) IS DISTINCT FROM 'number' THEN
            RETURN FALSE;
        END IF;
        amount_text := payload ->> dimension_name;
        IF length(amount_text) > 20 OR amount_text !~ '^[0-9]+$' THEN
            RETURN FALSE;
        END IF;
        IF amount_text::NUMERIC > 18446744073709551615 THEN
            RETURN FALSE;
        END IF;
    END LOOP;
    RETURN TRUE;
END;
$$;

CREATE FUNCTION mailbox_resources_cover(ceiling JSONB, requested JSONB) RETURNS BOOLEAN
LANGUAGE plpgsql IMMUTABLE STRICT SET search_path = pg_catalog AS $$
DECLARE
    dimension_name TEXT;
BEGIN
    IF NOT public.mailbox_resources_finite(ceiling)
       OR NOT public.mailbox_resources_finite(requested) THEN
        RETURN FALSE;
    END IF;
    FOREACH dimension_name IN ARRAY
        ARRAY['calls', 'input_tokens', 'output_tokens', 'wall_clock_seconds']
    LOOP
        IF (ceiling ->> dimension_name)::NUMERIC
            < (requested ->> dimension_name)::NUMERIC THEN
            RETURN FALSE;
        END IF;
    END LOOP;
    RETURN TRUE;
END;
$$;

-- expand-safe: record_id is already globally primary/unique. This pair adds no
-- restriction to existing rows/writers; it lets the new FK hold tenant scope.
CREATE UNIQUE INDEX authorization_records_record_tenant
    ON authorization_records (record_id, tenant_id);

CREATE TABLE mailbox_policy_versions (
    tenant_id        TEXT        NOT NULL REFERENCES tenants (tenant_id),
    recipient_role   TEXT        NOT NULL,
    policy_version   BIGINT      NOT NULL CHECK (policy_version > 0),
    enabled          BOOLEAN     NOT NULL DEFAULT FALSE,
    -- Recipient total across ALL versions: a new version never resets spent
    -- or unknown holds. The guarded ledger, not this row alone, enforces that.
    total_dimensions JSONB       NOT NULL CHECK (public.mailbox_resources_finite(total_dimensions)),
    per_attempt      JSONB       NOT NULL CHECK (public.mailbox_resources_finite(per_attempt)),
    per_root         JSONB       NOT NULL CHECK (public.mailbox_resources_finite(per_root)),
    max_reply_depth  BIGINT      NOT NULL CHECK (max_reply_depth BETWEEN 0 AND 4294967295),
    max_concurrent   BIGINT      NOT NULL CHECK (max_concurrent BETWEEN 1 AND 4294967295),
    issued_at        TIMESTAMPTZ NOT NULL CHECK (isfinite(issued_at)),
    expires_at       TIMESTAMPTZ NOT NULL CHECK (isfinite(expires_at)),
    authz_ref        TEXT        NOT NULL,
    created_at       TIMESTAMPTZ NOT NULL CHECK (isfinite(created_at)),
    PRIMARY KEY (tenant_id, recipient_role, policy_version),
    FOREIGN KEY (recipient_role, tenant_id) REFERENCES agent_roles (role_id, tenant_id),
    FOREIGN KEY (authz_ref, tenant_id) REFERENCES authorization_records (record_id, tenant_id),
    CHECK (expires_at > issued_at),
    CHECK (public.mailbox_resources_cover(per_root, per_attempt)),
    CHECK (public.mailbox_resources_cover(per_attempt,
        '{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1}'::JSONB))
);

-- Versions are not overwritten. DELETE remains for legitimate tenant/owned-
-- fixture cleanup; no product policy-update path deletes history.
CREATE FUNCTION mailbox_policy_version_immutable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'a mailbox policy version is immutable' USING ERRCODE = '23514';
END;
$$;
CREATE TRIGGER mailbox_policy_version_immutable BEFORE UPDATE ON mailbox_policy_versions
FOR EACH ROW EXECUTE FUNCTION mailbox_policy_version_immutable();

CREATE TABLE mailbox_allocations (
    tenant_id      TEXT        NOT NULL,
    recipient_role TEXT        NOT NULL,
    policy_version BIGINT      NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL CHECK (isfinite(created_at)),
    updated_at     TIMESTAMPTZ NOT NULL CHECK (isfinite(updated_at) AND updated_at >= created_at),
    PRIMARY KEY (tenant_id, recipient_role),
    FOREIGN KEY (tenant_id, recipient_role, policy_version)
        REFERENCES mailbox_policy_versions (tenant_id, recipient_role, policy_version)
);

-- A changed/disabled policy needs a fresh version. Advancing its pointer does
-- not authorize, reserve, release a hold or install protected local opt-in.
CREATE FUNCTION mailbox_allocation_monotonic() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    IF NEW.tenant_id IS DISTINCT FROM OLD.tenant_id
       OR NEW.recipient_role IS DISTINCT FROM OLD.recipient_role
       OR NEW.created_at IS DISTINCT FROM OLD.created_at
       OR NEW.policy_version < OLD.policy_version THEN
        RAISE EXCEPTION 'mailbox allocation identity is fixed and version cannot go backwards'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_allocation_monotonic BEFORE UPDATE ON mailbox_allocations
FOR EACH ROW EXECUTE FUNCTION mailbox_allocation_monotonic();
