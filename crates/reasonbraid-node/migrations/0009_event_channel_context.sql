-- Existing and older-writer emissions have unknown original wire context.
-- Never infer a version from timestamps, current binaries or payload subsets.
ALTER TABLE outgoing_events ADD COLUMN channel_version INTEGER
    CHECK(channel_version >= 1 AND channel_version <= 4294967295);

PRAGMA user_version = 9;
