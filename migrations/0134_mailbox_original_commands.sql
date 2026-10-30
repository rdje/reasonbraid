-- R1076 / PEER-COLLAB.4.4.3.2.2.3.2.1: immutable physical bindings.
-- No rows/grants/dispatch activation. Carried history never creates a local
-- binding or original host custody. Mutable accounting is a separate child;
-- absent/invalid accounting MUST retain this full hold and deny new execution.
CREATE TABLE mailbox_commands (
    command_id        TEXT        NOT NULL PRIMARY KEY CHECK (octet_length(command_id) BETWEEN 1 AND 128),
    tenant_id         TEXT        NOT NULL,
    input_message_id  TEXT        NOT NULL,
    recipient_role    TEXT        NOT NULL,
    policy_version    BIGINT      NOT NULL,
    authz_ref         TEXT        NOT NULL,
    -- History only: no carried FK into excluded nodes/leases/credentials.
    node_id           TEXT        NOT NULL CHECK (octet_length(node_id) BETWEEN 1 AND 128),
    lease_epoch       BIGINT      NOT NULL CHECK (lease_epoch > 0),
    reservation_id    TEXT        NOT NULL UNIQUE CHECK (octet_length(reservation_id) BETWEEN 1 AND 128),
    held              JSONB       NOT NULL CHECK (public.mailbox_resources_finite(held)),
    input_body_sha256 BYTEA       NOT NULL CHECK (octet_length(input_body_sha256) = 32),
    issued_at         TIMESTAMPTZ NOT NULL CHECK (isfinite(issued_at)),
    expires_at        TIMESTAMPTZ NOT NULL CHECK (isfinite(expires_at)),
    UNIQUE (tenant_id, command_id),
    FOREIGN KEY (tenant_id, input_message_id, recipient_role)
        REFERENCES mailbox_handlings (tenant_id, input_message_id, recipient_role),
    FOREIGN KEY (tenant_id, recipient_role, policy_version)
        REFERENCES mailbox_policy_versions (tenant_id, recipient_role, policy_version),
    FOREIGN KEY (authz_ref, tenant_id)
        REFERENCES authorization_records (record_id, tenant_id),
    CHECK (expires_at > issued_at),
    CHECK (public.mailbox_resources_cover(held,
        '{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1}'::JSONB))
);
CREATE INDEX mailbox_commands_recipient
    ON mailbox_commands (tenant_id, recipient_role, issued_at, command_id);

-- Structural original data checks. Actual live permission, current allocation,
-- local opt-in, checked aggregate headroom and current lease are separate gates.
CREATE FUNCTION mailbox_command_original_valid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    original RECORD;
    recipient_policy RECORD;
BEGIN
    SELECT m.created_at AS source_created, m.expires_at AS source_expires,
           sha256(convert_to(m.body, 'UTF8')) AS source_hash,
           h.admitted_at, l.input_depth, r.issued_at AS root_issued,
           r.expires_at AS root_expires, p.per_root, p.max_reply_depth
      INTO original
      FROM public.mailbox_handlings h
      JOIN public.mailbox_message_lineage l
        ON (l.tenant_id,l.message_id,l.recipient_role) =
           (h.tenant_id,h.input_message_id,h.recipient_role)
      JOIN public.role_messages m
        ON (m.message_id,m.tenant_id,m.recipient_role) =
           (l.message_id,l.tenant_id,l.recipient_role)
      JOIN public.mailbox_roots r
        ON (r.tenant_id,r.root_message_id) = (l.tenant_id,l.root_message_id)
      JOIN public.mailbox_policy_versions p
        ON (p.tenant_id,p.recipient_role,p.policy_version) =
           (r.tenant_id,r.founder_role,r.policy_version)
     WHERE h.tenant_id = NEW.tenant_id AND h.input_message_id = NEW.input_message_id
       AND h.recipient_role = NEW.recipient_role;
    IF FOUND AND (NEW.issued_at < original.source_created
        OR NEW.expires_at > original.source_expires
        OR NEW.issued_at < original.root_issued OR NEW.expires_at > original.root_expires
        OR NEW.issued_at < original.admitted_at
        OR original.input_depth IS NULL OR original.input_depth >= original.max_reply_depth
        OR NEW.input_body_sha256 IS DISTINCT FROM original.source_hash
        OR NOT public.mailbox_resources_cover(original.per_root, NEW.held)) THEN
        RAISE EXCEPTION 'mailbox command differs from its original source/root/admission'
            USING ERRCODE = '23514';
    END IF;
    SELECT issued_at, expires_at, per_attempt INTO recipient_policy
      FROM public.mailbox_policy_versions
     WHERE tenant_id = NEW.tenant_id AND recipient_role = NEW.recipient_role
       AND policy_version = NEW.policy_version;
    IF FOUND AND (NEW.issued_at < recipient_policy.issued_at
        OR NEW.expires_at > recipient_policy.expires_at
        OR NOT public.mailbox_resources_cover(recipient_policy.per_attempt, NEW.held)) THEN
        RAISE EXCEPTION 'mailbox command exceeds its original recipient policy'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_command_original_valid BEFORE INSERT ON mailbox_commands
FOR EACH ROW EXECUTE FUNCTION mailbox_command_original_valid();

-- expand-safe: node_id is already globally primary. This pair adds no
-- restriction to old rows/writers; it scopes the excluded local child.
CREATE UNIQUE INDEX nodes_node_tenant ON nodes (node_id, tenant_id);

CREATE TABLE mailbox_local_bindings (
    command_id  TEXT        NOT NULL PRIMARY KEY,
    tenant_id   TEXT        NOT NULL,
    node_id     TEXT        NOT NULL,
    lease_epoch BIGINT      NOT NULL CHECK (lease_epoch > 0),
    bound_at    TIMESTAMPTZ NOT NULL CHECK (isfinite(bound_at)),
    FOREIGN KEY (tenant_id, command_id)
        REFERENCES mailbox_commands (tenant_id, command_id),
    FOREIGN KEY (node_id, tenant_id)
        REFERENCES nodes (node_id, tenant_id)
);

-- Excluded from tenant transfer. Only the future guarded ORIGINAL claim may
-- insert it; delivery never repairs a missing row from portable command data.
-- This row is neither current fencing/credential proof nor a host-turn owner.
CREATE FUNCTION mailbox_local_binding_valid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    original RECORD;
BEGIN
    SELECT node_id, lease_epoch, issued_at, expires_at INTO original
      FROM public.mailbox_commands
     WHERE command_id = NEW.command_id AND tenant_id = NEW.tenant_id;
    IF FOUND AND (NEW.node_id IS DISTINCT FROM original.node_id
        OR NEW.lease_epoch IS DISTINCT FROM original.lease_epoch
        OR NEW.bound_at < original.issued_at OR NEW.bound_at >= original.expires_at) THEN
        RAISE EXCEPTION 'local mailbox binding must match the original command'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_local_binding_valid BEFORE INSERT ON mailbox_local_bindings
FOR EACH ROW EXECUTE FUNCTION mailbox_local_binding_valid();

-- Identity, reservation amounts/windows and site provenance are never replaced.
-- Legitimate tenant/owned-fixture cleanup can DELETE in child-before-parent order.
CREATE FUNCTION mailbox_command_binding_immutable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'mailbox command and local binding are immutable'
        USING ERRCODE = '23514';
END;
$$;
CREATE TRIGGER mailbox_command_immutable BEFORE UPDATE ON mailbox_commands
FOR EACH ROW EXECUTE FUNCTION mailbox_command_binding_immutable();
CREATE TRIGGER mailbox_local_binding_immutable BEFORE UPDATE ON mailbox_local_bindings
FOR EACH ROW EXECUTE FUNCTION mailbox_command_binding_immutable();
