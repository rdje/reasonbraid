-- R1132 / PEER-COLLAB.4.4.4.2.2.2.2.2.1: server-selected ordering DATA.
-- This is neither an empty/claim result nor authority, local binding or an
-- execution owner. Missing progress starts at the beginning without repairing
-- any paid history. Carry it with the tenant, independently of node credentials.
CREATE TABLE mailbox_scan_positions (
    tenant_id          TEXT NOT NULL,
    recipient_role     TEXT NOT NULL,
    cursor_created_at  TIMESTAMPTZ CHECK (cursor_created_at IS NULL OR isfinite(cursor_created_at)),
    cursor_message_id  TEXT CHECK (cursor_message_id IS NULL OR octet_length(cursor_message_id) BETWEEN 1 AND 1024),
    authz_ref          TEXT NOT NULL,
    PRIMARY KEY (tenant_id, recipient_role),
    FOREIGN KEY (recipient_role, tenant_id) REFERENCES agent_roles (role_id, tenant_id),
    FOREIGN KEY (authz_ref, tenant_id) REFERENCES authorization_records (record_id, tenant_id),
    CHECK ((cursor_created_at IS NULL) = (cursor_message_id IS NULL))
);
