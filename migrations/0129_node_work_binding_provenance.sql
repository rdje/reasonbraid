-- R0775 / PEER-COLLAB.4.3.2.2.2.3.6.2.4.3.1: old same-command retries
-- could overwrite the reservation. Do not infer missing generations from the
-- latest JSON. Only new commands start with prospective immutable bindings.
ALTER TABLE node_inbox
    ADD COLUMN work_binding_immutable BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE node_inbox
    ALTER COLUMN work_binding_immutable SET DEFAULT TRUE;

-- Keep node_inbox_state's previously expanded columns/order unchanged.
-- Historical reconciliation must establish old bindings independently; the
-- wire has no client-supplied reservation authority and no backfill is guessed.
