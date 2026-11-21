-- Preserve the signed handshake's protocol as metadata of one issued lease.
-- Historical/older writers leave it unknown. An older writer may rotate the
-- token/epoch without touching these columns; readers must match BOTH bound
-- values to the actual lease, never trust the version column by itself.
ALTER TABLE node_leases
    ADD COLUMN handshake_channel_version BIGINT,
    ADD COLUMN handshake_token_sha256 BYTEA,
    ADD COLUMN handshake_lease_epoch BIGINT,
    -- expand-safe: CHECK covers only these three new nullable columns; older writers leave all NULL or preserve the complete tuple, including after token/epoch rotation.
    ADD CONSTRAINT node_leases_handshake_context_complete CHECK (
        (handshake_channel_version IS NULL
         AND handshake_token_sha256 IS NULL AND handshake_lease_epoch IS NULL)
        OR
        (handshake_channel_version IS NOT NULL
         AND handshake_token_sha256 IS NOT NULL AND handshake_lease_epoch IS NOT NULL
         AND handshake_channel_version BETWEEN 0 AND 4294967295
         AND octet_length(handshake_token_sha256) = 32
         AND handshake_lease_epoch > 0)
    );
