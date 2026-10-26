-- One immutable terminal accounting/receipt per closed physical host scope.
-- No historical finalization, provenance or unused work is inferred.
CREATE TABLE host_turn_finalizations (
    scope_id TEXT PRIMARY KEY REFERENCES host_budget_closures(scope_id),
    event_id TEXT NOT NULL UNIQUE REFERENCES outgoing_events(event_id),
    whole_turn_seconds INTEGER NOT NULL CHECK(whole_turn_seconds > 0),
    outcome_json TEXT NOT NULL,
    recorded_at TEXT NOT NULL
);

PRAGMA user_version = 10;
