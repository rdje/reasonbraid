-- R1079 / PEER-COLLAB.4.4.3.2.2.3.3.1: original claim correlation DATA.
-- No rows/grants/endpoint activation. A receipt is not dispatch permission;
-- body replay still needs original site binding/issuing epoch and live proof.
CREATE TABLE mailbox_claim_receipts (
    request_id          TEXT        NOT NULL PRIMARY KEY CHECK (octet_length(request_id) BETWEEN 1 AND 128),
    tenant_id           TEXT        NOT NULL,
    recipient_role      TEXT        NOT NULL,
    node_id             TEXT        NOT NULL CHECK (octet_length(node_id) BETWEEN 1 AND 128),
    issuing_lease_epoch BIGINT      NOT NULL CHECK (issuing_lease_epoch > 0),
    channel_version     BIGINT      NOT NULL CHECK (channel_version > 0),
    request_fingerprint BYTEA       NOT NULL CHECK (octet_length(request_fingerprint) = 32),
    authz_ref           TEXT        NOT NULL,
    result              TEXT        NOT NULL,
    -- One original claim owns one physical command. Multiple empty claims
    -- have NULL command_id; a lost response reuses the same request, not a hold.
    command_id          TEXT        UNIQUE,
    decided_at          TIMESTAMPTZ NOT NULL CHECK (isfinite(decided_at)),
    FOREIGN KEY (recipient_role, tenant_id)
        REFERENCES agent_roles (role_id, tenant_id),
    FOREIGN KEY (authz_ref, tenant_id)
        REFERENCES authorization_records (record_id, tenant_id),
    FOREIGN KEY (tenant_id, command_id)
        REFERENCES mailbox_commands (tenant_id, command_id),
    CHECK ((result = 'offered' AND command_id IS NOT NULL)
        OR (result = 'empty' AND command_id IS NULL))
);
CREATE INDEX mailbox_claim_receipts_recipient
    ON mailbox_claim_receipts (tenant_id, recipient_role, decided_at, request_id);

CREATE FUNCTION mailbox_claim_receipt_original_valid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    original RECORD;
BEGIN
    IF NEW.command_id IS NOT NULL THEN
        SELECT recipient_role,node_id,lease_epoch,issued_at,expires_at INTO original
          FROM public.mailbox_commands
         WHERE tenant_id = NEW.tenant_id AND command_id = NEW.command_id;
        IF FOUND AND (NEW.recipient_role IS DISTINCT FROM original.recipient_role
            OR NEW.node_id IS DISTINCT FROM original.node_id
            OR NEW.issuing_lease_epoch IS DISTINCT FROM original.lease_epoch
            OR NEW.decided_at < original.issued_at OR NEW.decided_at >= original.expires_at) THEN
            RAISE EXCEPTION 'mailbox claim receipt must retain its original command binding'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW; -- missing/foreign command is owned by the scoped FK
END;
$$;
CREATE TRIGGER mailbox_claim_receipt_original_valid BEFORE INSERT ON mailbox_claim_receipts
FOR EACH ROW EXECUTE FUNCTION mailbox_claim_receipt_original_valid();

-- Future guarded replay compares the stored fingerprint before any effect.
-- An empty receipt cannot later become an offer when the queue changes. Neither
-- receipt history nor version metadata reconstructs a local binding/owner.
CREATE FUNCTION mailbox_claim_receipt_immutable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'mailbox claim receipt is immutable' USING ERRCODE = '23514';
END;
$$;
CREATE TRIGGER mailbox_claim_receipt_immutable BEFORE UPDATE ON mailbox_claim_receipts
FOR EACH ROW EXECUTE FUNCTION mailbox_claim_receipt_immutable();
