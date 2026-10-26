-- R0777 / PEER-COLLAB.4.3.2.2.2.3.6.2.3.2.3.1.1: a received event is
-- not proof of a validated work result. Malformed shapes are durably received
-- but refused before the physical result claim, and must not free capacity.
-- Valid typed results refused by the domain still have a finalized physical
-- result and remain consumed. JSON null is an unfinished claim, not a result.
--
-- Preserve the exact pre-0128 view columns/order. Expanding i.* here would
-- insert the newer private retry/binding metadata before delivery_state and
-- break CREATE OR REPLACE (and leak private metadata through this view).
CREATE OR REPLACE VIEW node_inbox_state AS
SELECT i.node_id, i.cursor, i.command_id, i.tenant_id, i.thread_id,
       i.payload, i.acknowledged_at, i.quarantined_at, i.quarantine_reason,
       i.authz_ref, i.policy_digest, i.decided_at, i.revocation_epoch, i.offered_at,
       CASE
         WHEN i.quarantined_at IS NOT NULL THEN 'dead_lettered'
         WHEN i.acknowledged_at IS NOT NULL
              AND EXISTS (SELECT 1 FROM node_events e
                          WHERE e.node_id = i.node_id
                            AND e.payload->>'kind' = 'work_result'
                            AND e.payload->>'command_id' = i.command_id)
              AND EXISTS (SELECT 1 FROM idempotency result
                          WHERE result.tenant_id = i.tenant_id
                            AND result.idempotency_key = i.node_id || ':' || i.command_id
                            AND result.response_result <> 'null'::jsonb) THEN 'consumed'
         WHEN EXISTS (SELECT 1 FROM authorization_records r
                        JOIN authority_grants g ON g.grant_id = r.grant_id
                       WHERE r.record_id = i.authz_ref
                         AND g.status <> 'active') THEN 'revoked'
         WHEN EXISTS (SELECT 1 FROM authorization_records r
                        JOIN authority_grants g ON g.grant_id = r.grant_id
                       WHERE r.record_id = i.authz_ref
                         AND g.expires_at <= now()) THEN 'expired'
         WHEN i.acknowledged_at IS NOT NULL THEN 'transport_received'
         WHEN i.offered_at IS NOT NULL THEN 'offered'
         ELSE 'queued'
       END AS delivery_state
FROM node_inbox i;
