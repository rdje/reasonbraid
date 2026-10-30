-- R1074 / PEER-COLLAB.4.4.3.2.2.2: immutable original mailbox roots.
-- Configuration/history data only, no rows, grants, reservations or activation.
-- Carried DAG: original message + immutable founding policy + audit -> root.

-- expand-safe: message_id is already the global primary key. The triple is
-- unique for old rows/writers and lets the new FK bind tenant and recipient.
CREATE UNIQUE INDEX role_messages_message_tenant_recipient
    ON role_messages (message_id, tenant_id, recipient_role);

CREATE TABLE mailbox_roots (
    tenant_id       TEXT        NOT NULL,
    root_message_id TEXT        NOT NULL CHECK (octet_length(root_message_id) BETWEEN 1 AND 1024),
    founder_role    TEXT        NOT NULL,
    policy_version  BIGINT      NOT NULL,
    -- The original policy FK is the immutable aggregate/depth/concurrency cap
    -- authority. Never resolve these through the changing allocation pointer.
    issued_at       TIMESTAMPTZ NOT NULL CHECK (isfinite(issued_at)),
    expires_at      TIMESTAMPTZ NOT NULL CHECK (isfinite(expires_at)),
    authz_ref       TEXT        NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL CHECK (isfinite(created_at)),
    PRIMARY KEY (tenant_id, root_message_id),
    FOREIGN KEY (root_message_id, tenant_id, founder_role)
        REFERENCES role_messages (message_id, tenant_id, recipient_role),
    FOREIGN KEY (tenant_id, founder_role, policy_version)
        REFERENCES mailbox_policy_versions (tenant_id, recipient_role, policy_version),
    FOREIGN KEY (authz_ref, tenant_id)
        REFERENCES authorization_records (record_id, tenant_id),
    CHECK (expires_at > issued_at)
);

-- Source message windows have no public update path (ACK is separate), and
-- policy versions are immutable. Check the fixed root against both originals.
-- Missing parents are left to the composite foreign keys, not mistaken for
-- authority. This is stored-data validation, not live admission or clock proof.
CREATE FUNCTION mailbox_root_window_valid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    parent_issued TIMESTAMPTZ;
    parent_expires TIMESTAMPTZ;
BEGIN
    SELECT created_at, expires_at INTO parent_issued, parent_expires
      FROM public.role_messages
     WHERE message_id = NEW.root_message_id AND tenant_id = NEW.tenant_id
       AND recipient_role = NEW.founder_role;
    IF FOUND AND (NEW.issued_at < parent_issued OR NEW.expires_at > parent_expires) THEN
        RAISE EXCEPTION 'mailbox root window exceeds its original message'
            USING ERRCODE = '23514';
    END IF;
    SELECT issued_at, expires_at INTO parent_issued, parent_expires
      FROM public.mailbox_policy_versions
     WHERE tenant_id = NEW.tenant_id AND recipient_role = NEW.founder_role
       AND policy_version = NEW.policy_version;
    IF FOUND AND (NEW.issued_at < parent_issued OR NEW.expires_at > parent_expires) THEN
        RAISE EXCEPTION 'mailbox root window exceeds its founding policy'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_root_window_valid BEFORE INSERT ON mailbox_roots
FOR EACH ROW EXECUTE FUNCTION mailbox_root_window_valid();

-- No UPDATE can change root identity, cap provenance or its finite window.
-- DELETE remains available to legitimate tenant/owned-fixture cleanup.
CREATE FUNCTION mailbox_root_immutable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'a mailbox root is immutable' USING ERRCODE = '23514';
END;
$$;
CREATE TRIGGER mailbox_root_immutable BEFORE UPDATE ON mailbox_roots
FOR EACH ROW EXECUTE FUNCTION mailbox_root_immutable();
