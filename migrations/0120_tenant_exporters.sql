-- 0120_tenant_exporters.sql — PHASE-8.5.4.4.1 (REASONBRAID-DOC-0214): the
-- exporters THIS site trusts, rung 3 of the tenant import ladder.
--
-- A bundle's signature proves which key sealed it. Whether to accept that key is
-- the importing site's own decision, made by an audited operator act and never by
-- anything the bundle carries. One row per key, holding its present status and
-- the act that set it; the site audit holds every act. Revoking keeps the row, and
-- trusting a revoked key again returns it to `trusted`.
--
-- The key is the manifest's `exporter_key` spelling: `ed25519:` and the 32-byte
-- public key in lowercase hex, so the import compares text with text.
CREATE TABLE public.tenant_exporters (
    exporter_key TEXT        PRIMARY KEY CHECK (exporter_key ~ '^ed25519:[0-9a-f]{64}$'),
    status       TEXT        NOT NULL CHECK (status IN ('trusted', 'revoked')),
    decided_by   TEXT        NOT NULL,
    decided_at   TIMESTAMPTZ NOT NULL,
    reason       TEXT        NOT NULL CHECK (octet_length(reason) BETWEEN 1 AND 1024)
);
