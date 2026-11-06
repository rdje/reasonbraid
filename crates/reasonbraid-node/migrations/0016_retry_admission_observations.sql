-- Additive retry-window evidence. Existing attempt and receipt dates stay intact.
-- A prior binary does not advance retry_write_serial. Its cache updates must
-- invalidate the modern writer's attribution, even when the values are equal.
ALTER TABLE commands ADD COLUMN retry_write_serial INTEGER NOT NULL DEFAULT 0
    CHECK (typeof(retry_write_serial) = 'integer' AND retry_write_serial >= 0);
ALTER TABLE commands ADD COLUMN retry_unobserved_serial INTEGER NOT NULL DEFAULT 1
    CHECK (typeof(retry_unobserved_serial) = 'integer' AND retry_unobserved_serial >= 0);
CREATE TRIGGER retry_detect_unobserved_cache_write
    AFTER UPDATE OF authz_ref, policy_digest, decided_at, revocation_epoch, payload ON commands
    WHEN NEW.retry_write_serial = OLD.retry_write_serial
    BEGIN
        UPDATE commands SET retry_unobserved_serial = retry_unobserved_serial + 1
        WHERE command_id = NEW.command_id;
    END;

CREATE TABLE retry_admission_observations (
    command_id TEXT NOT NULL REFERENCES commands(command_id),
    observation_key TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('initial', 'delivery', 'renewal', 'legacy_floor')),
    unobserved_serial INTEGER NOT NULL CHECK
        (typeof(unobserved_serial) = 'integer' AND unobserved_serial >= 0),
    cursor INTEGER CHECK (cursor IS NULL OR (typeof(cursor) = 'integer' AND cursor >= 0)),
    cursor_floor INTEGER CHECK (cursor_floor IS NULL OR
        (typeof(cursor_floor) = 'integer' AND cursor_floor >= 0)),
    source_cursor TEXT,
    server_high_water INTEGER CHECK (server_high_water IS NULL OR
        (typeof(server_high_water) = 'integer' AND server_high_water >= 0)),
    durable_ack_floor INTEGER CHECK (durable_ack_floor IS NULL OR
        (typeof(durable_ack_floor) = 'integer' AND durable_ack_floor >= 0)),
    authz_ref TEXT,
    policy_digest TEXT,
    decided_at TEXT,
    revocation_epoch INTEGER CHECK (revocation_epoch IS NULL OR
        typeof(revocation_epoch) = 'integer'),
    authorization_payload TEXT NOT NULL CHECK (
        json_valid(authorization_payload) AND json_type(authorization_payload) = 'object'),
    recorded_at TEXT NOT NULL,
    PRIMARY KEY (command_id, observation_key),
    CHECK (
        (kind = 'initial' AND
            ((cursor IS NULL AND cursor_floor IS NULL) OR
             (cursor IS NOT NULL AND cursor_floor IS NOT NULL AND cursor_floor = cursor)))
        OR (kind IN ('delivery', 'renewal') AND cursor IS NOT NULL
            AND cursor_floor IS NOT NULL AND cursor_floor = cursor)
        OR (kind = 'legacy_floor' AND cursor IS NULL AND cursor_floor IS NOT NULL
            AND server_high_water IS NOT NULL AND durable_ack_floor IS NOT NULL)
    ),
    CHECK (kind != 'renewal' OR
        (policy_digest IS NOT NULL AND decided_at IS NOT NULL
         AND revocation_epoch IS NOT NULL AND revocation_epoch >= 0))
);
CREATE UNIQUE INDEX retry_admission_delivery_cursor
    ON retry_admission_observations(command_id, cursor) WHERE cursor IS NOT NULL;
CREATE TRIGGER retry_admission_observation_no_update
    BEFORE UPDATE ON retry_admission_observations
    BEGIN SELECT RAISE(ABORT, 'retry admission observation is immutable'); END;
CREATE TRIGGER retry_admission_observation_no_delete
    BEFORE DELETE ON retry_admission_observations
    BEGIN SELECT RAISE(ABORT, 'retry admission observation is immutable'); END;

CREATE TABLE retry_refusal_retirements (
    attempt_id TEXT NOT NULL PRIMARY KEY REFERENCES attempts(attempt_id),
    command_id TEXT NOT NULL,
    observation_key TEXT NOT NULL,
    recorded_at TEXT NOT NULL,
    FOREIGN KEY (command_id, observation_key)
        REFERENCES retry_admission_observations(command_id, observation_key)
);
CREATE TRIGGER retry_refusal_retirement_no_update
    BEFORE UPDATE ON retry_refusal_retirements
    BEGIN SELECT RAISE(ABORT, 'retry refusal retirement is immutable'); END;
CREATE TRIGGER retry_refusal_retirement_no_delete
    BEFORE DELETE ON retry_refusal_retirements
    BEGIN SELECT RAISE(ABORT, 'retry refusal retirement is immutable'); END;

PRAGMA user_version = 16;
