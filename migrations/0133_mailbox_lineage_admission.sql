-- R1075 / PEER-COLLAB.4.4.3.2.2.3.1: original lineage/logical identity.
-- Stored history only. Actual guarded derivation/admission/dispatch is separate.
-- DAG: source + root -> lineage -> logical handling; audit -> handling.
CREATE TABLE mailbox_message_lineage (
    tenant_id       TEXT        NOT NULL,
    message_id      TEXT        NOT NULL CHECK (octet_length(message_id) BETWEEN 1 AND 1024),
    recipient_role  TEXT        NOT NULL,
    root_message_id TEXT        NOT NULL,
    -- NULL is an explicit automation stop after representable reply depth is
    -- exhausted. Manual descendants retain their root, never wrap/reset depth.
    input_depth     BIGINT      CHECK (input_depth BETWEEN 0 AND 4294967295),
    created_at      TIMESTAMPTZ NOT NULL CHECK (isfinite(created_at)),
    PRIMARY KEY (tenant_id, message_id),
    UNIQUE (tenant_id, message_id, recipient_role),
    FOREIGN KEY (message_id, tenant_id, recipient_role)
        REFERENCES role_messages (message_id, tenant_id, recipient_role),
    FOREIGN KEY (tenant_id, root_message_id)
        REFERENCES mailbox_roots (tenant_id, root_message_id),
    CHECK ((message_id = root_message_id AND input_depth IS NOT NULL AND input_depth = 0)
        OR (message_id <> root_message_id AND (input_depth IS NULL OR input_depth > 0)))
);

CREATE FUNCTION mailbox_lineage_kind_valid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    source_kind TEXT;
BEGIN
    IF NEW.message_id <> NEW.root_message_id THEN
        SELECT kind INTO source_kind FROM public.role_messages
         WHERE message_id = NEW.message_id AND tenant_id = NEW.tenant_id
           AND recipient_role = NEW.recipient_role;
        IF FOUND AND source_kind <> 'reply' THEN
            RAISE EXCEPTION 'inherited mailbox lineage requires a reply'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_lineage_kind_valid BEFORE INSERT ON mailbox_message_lineage
FOR EACH ROW EXECUTE FUNCTION mailbox_lineage_kind_valid();

-- Unique immutable logical admission. Physical commands retain their own
-- original policy/lease/reservation/lifecycle. No execution state is a message
-- ACK, and no marker is evidence of live authority or original host custody.
CREATE TABLE mailbox_handlings (
    tenant_id          TEXT        NOT NULL,
    input_message_id   TEXT        NOT NULL,
    recipient_role     TEXT        NOT NULL,
    initial_authz_ref  TEXT        NOT NULL,
    admitted_at        TIMESTAMPTZ NOT NULL CHECK (isfinite(admitted_at)),
    PRIMARY KEY (tenant_id, input_message_id, recipient_role),
    FOREIGN KEY (tenant_id, input_message_id, recipient_role)
        REFERENCES mailbox_message_lineage (tenant_id, message_id, recipient_role),
    FOREIGN KEY (initial_authz_ref, tenant_id)
        REFERENCES authorization_records (record_id, tenant_id)
);

-- Structural time/depth validation, not a live clock/issuer/policy/lease check.
-- The future claim creates lineage/admission/reservation/command atomically.
CREATE FUNCTION mailbox_handling_window_valid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    source_created TIMESTAMPTZ;
    source_expires TIMESTAMPTZ;
    root_issued TIMESTAMPTZ;
    root_expires TIMESTAMPTZ;
    depth BIGINT;
    max_depth BIGINT;
BEGIN
    SELECT m.created_at, m.expires_at, r.issued_at, r.expires_at,
           l.input_depth, p.max_reply_depth
      INTO source_created, source_expires, root_issued, root_expires, depth, max_depth
      FROM public.mailbox_message_lineage l
      JOIN public.role_messages m
        ON (m.message_id,m.tenant_id,m.recipient_role) =
           (l.message_id,l.tenant_id,l.recipient_role)
      JOIN public.mailbox_roots r
        ON (r.tenant_id,r.root_message_id) = (l.tenant_id,l.root_message_id)
      JOIN public.mailbox_policy_versions p
        ON (p.tenant_id,p.recipient_role,p.policy_version) =
           (r.tenant_id,r.founder_role,r.policy_version)
     WHERE l.tenant_id = NEW.tenant_id AND l.message_id = NEW.input_message_id
       AND l.recipient_role = NEW.recipient_role;
    IF FOUND AND (depth IS NULL OR depth >= max_depth
        OR NEW.admitted_at < source_created OR NEW.admitted_at >= source_expires
        OR NEW.admitted_at < root_issued OR NEW.admitted_at >= root_expires) THEN
        RAISE EXCEPTION 'mailbox logical admission is outside its source/root window or depth'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_handling_window_valid BEFORE INSERT ON mailbox_handlings
FOR EACH ROW EXECUTE FUNCTION mailbox_handling_window_valid();

-- DELETE remains for legitimate tenant/owned-fixture cleanup. No public update
-- can turn imported history into a new admission, change root or reopen depth.
CREATE FUNCTION mailbox_lineage_admission_immutable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'mailbox lineage and logical admission are immutable'
        USING ERRCODE = '23514';
END;
$$;
CREATE TRIGGER mailbox_lineage_immutable BEFORE UPDATE ON mailbox_message_lineage
FOR EACH ROW EXECUTE FUNCTION mailbox_lineage_admission_immutable();
CREATE TRIGGER mailbox_handling_identity_immutable BEFORE UPDATE ON mailbox_handlings
FOR EACH ROW EXECUTE FUNCTION mailbox_lineage_admission_immutable();
