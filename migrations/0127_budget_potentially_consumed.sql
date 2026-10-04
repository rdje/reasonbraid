-- PEER-COLLAB.4.3.2.2.2.3.6.2.2: retain allowances that may have reached a node.
-- Expiry still frees never-offered holds. An offer is conservative exposure,
-- not proof of dispatch, measured usage, or an unknown provider outcome.
ALTER TABLE budget_reservations ADD COLUMN potentially_consumed_at TIMESTAMPTZ;

-- Older nodes may already have consumed an active hold without sending a
-- receipt. Preserve existing offers, including expired/quarantined ones.
-- offered_at is command-wide and possible-duplicate administration can replace
-- its reservation: this backfill conservatively protects the current reference;
-- it does not claim to date that reservation's first actual delivery. Never
-- date exposure before the currently referenced reservation existed.
UPDATE budget_reservations r
   SET potentially_consumed_at = offered.at
  FROM (
      SELECT r.reservation_id, GREATEST(r.created_at, min(i.offered_at)) AS at
        FROM budget_reservations r
        JOIN node_inbox i
          ON i.payload->'reservation'->>'reservation_id' = r.reservation_id
         AND i.tenant_id = r.tenant_id AND i.thread_id = r.thread_id
       WHERE r.status = 'active' AND i.offered_at IS NOT NULL
         AND i.payload->>'kind' IN ('contribute', 'revise')
       GROUP BY r.reservation_id, r.created_at
  ) offered
 WHERE r.reservation_id = offered.reservation_id;

-- A guarded offer waits after BEGIN. Resolve recruitment expiry at the
-- evaluating statement, retaining the ONE public resolver and its columns.
-- Other statement readers keep the same current-time behavior.
CREATE OR REPLACE VIEW role_execution AS
SELECT r.role_id,
       r.tenant_id,
       CASE
           WHEN ci.executes_on IS NULL THEN r.role_id
           WHEN EXISTS (SELECT 1 FROM federation_agreements fa
                        WHERE fa.tenant_id = ci.tenant_id
                          AND fa.remote_tenant_id = ci.origin_tenant_id
                          AND fa.status = 'accepted' AND fa.recruitment
                          AND (fa.expires_at IS NULL OR fa.expires_at > statement_timestamp()))
            AND EXISTS (SELECT 1 FROM federation_agreements fa
                        WHERE fa.tenant_id = ci.origin_tenant_id
                          AND fa.remote_tenant_id = ci.tenant_id
                          AND fa.status = 'accepted' AND fa.recruitment
                          AND (fa.expires_at IS NULL OR fa.expires_at > statement_timestamp()))
           THEN ci.executes_on
       END AS node_id
FROM agent_roles r
LEFT JOIN card_imports ci ON ci.role_id = r.role_id;
