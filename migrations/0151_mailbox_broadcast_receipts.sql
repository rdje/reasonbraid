-- PEER-COLLAB.4.6.2.7.5.4.1: keep ordinary peer broadcast participation and
-- the original outcome across reconnect, roster changes and tenant restore.
-- expand-safe: the default keeps earlier role writers compatible.
ALTER TABLE agent_roles
    ADD COLUMN mailbox_broadcasts_enabled BOOLEAN NOT NULL DEFAULT TRUE;

-- Write a finished receipt with its mailbox sends in one transaction.
-- The body belongs to the individual messages. The fingerprint lets a retry
-- compare its request without keeping a second copy of the message text here.
CREATE TABLE mailbox_broadcast_receipts (
    tenant_id            TEXT  NOT NULL REFERENCES tenants (tenant_id),
    sender_role          TEXT  NOT NULL,
    request_key          TEXT  NOT NULL CHECK (octet_length(request_key) BETWEEN 1 AND 255),
    request_fingerprint BYTEA NOT NULL CHECK (octet_length(request_fingerprint) = 32),
    receipt              JSONB NOT NULL CHECK (jsonb_typeof(receipt) = 'object'),
    PRIMARY KEY (tenant_id, sender_role, request_key),
    FOREIGN KEY (sender_role, tenant_id) REFERENCES agent_roles (role_id, tenant_id)
);

CREATE FUNCTION mailbox_broadcast_receipt_immutable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'mailbox broadcast receipt is immutable' USING ERRCODE = '23514';
END;
$$;

CREATE TRIGGER mailbox_broadcast_receipt_immutable BEFORE UPDATE ON mailbox_broadcast_receipts
FOR EACH ROW EXECUTE FUNCTION mailbox_broadcast_receipt_immutable();
