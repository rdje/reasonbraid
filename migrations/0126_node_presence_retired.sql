-- 0126_node_presence_retired.sql — PARTICIPATION.3.2.2 (REASONBRAID-DOC-0257):
-- presence's eighth state, `retired`. A node whose role its tenant has retired
-- reads `retired`, whatever its certificates and lease say, so gone is told
-- apart from away in every presence answer.
--
-- The node's role is its own id under the dev rule (a node's id is its role's,
-- NODE-BINDING-001) or the role it runs (`role_execution`, migration 0100),
-- the same lookup the retirement and its refusals use.
--
-- ⚠️ `CREATE OR REPLACE VIEW` APPENDS one column and keeps every other column,
-- in order, exactly as `0079` wrote them: this view names its columns, so an
-- append is the one shape a replacement may take, and a binary that reads the
-- old columns reads them unchanged.

CREATE OR REPLACE VIEW node_presence AS
SELECT n.node_id,
       n.tenant_id,
       n.host_id,
       (l.lease_expires_at IS NOT NULL AND l.lease_expires_at > now()) AS online,
       l.last_seen_at,
       l.lease_expires_at,
       (EXISTS (SELECT 1 FROM node_certificates c
                WHERE c.node_id = n.node_id AND c.revoked_at IS NOT NULL)
        AND NOT EXISTS (SELECT 1 FROM node_certificates c
                        WHERE c.node_id = n.node_id AND c.revoked_at IS NULL))
       AS suspended,
       (SELECT count(*) FROM node_inbox_state i
         WHERE i.node_id = n.node_id
           AND i.delivery_state = 'transport_received') AS in_flight,
       EXISTS (SELECT 1 FROM role_retirements r
               WHERE r.tenant_id = n.tenant_id
                 AND (r.role_id = n.node_id
                      OR r.role_id IN (SELECT e.role_id FROM role_execution e
                                       WHERE e.node_id = n.node_id))) AS retired
FROM nodes n
LEFT JOIN node_leases l ON l.node_id = n.node_id;
