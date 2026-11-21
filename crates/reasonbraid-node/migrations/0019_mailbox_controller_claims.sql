-- Durable scheduling DATA, never original receive or execution custody.
CREATE TABLE mailbox_controller_claims (
    request_id TEXT NOT NULL PRIMARY KEY REFERENCES mailbox_claims(request_id),
    empty_authorization_id TEXT,
    empty_decided_at TEXT,
    empty_replayed INTEGER CHECK (empty_replayed IN (0, 1)),
    empty_recorded_at TEXT,
    CHECK ((empty_authorization_id IS NULL AND empty_decided_at IS NULL
        AND empty_replayed IS NULL AND empty_recorded_at IS NULL)
      OR (empty_authorization_id IS NOT NULL AND empty_decided_at IS NOT NULL
        AND empty_replayed IS NOT NULL AND empty_recorded_at IS NOT NULL))
);
CREATE UNIQUE INDEX mailbox_controller_one_active
    ON mailbox_controller_claims((1)) WHERE empty_recorded_at IS NULL;
CREATE TRIGGER mailbox_controller_decision_immutable BEFORE UPDATE ON mailbox_controller_claims
WHEN NEW.request_id IS NOT OLD.request_id OR OLD.empty_recorded_at IS NOT NULL
    OR NEW.empty_recorded_at IS NULL
BEGIN SELECT RAISE(ABORT, 'mailbox controller decision is immutable'); END;
PRAGMA user_version = 19;
