-- Additive local accounting foundation; these records grant no dispatch authority.
-- The trusted issuer/bridge is integrated separately. No historical scope is inferred.
CREATE TABLE host_budget_scopes (
    scope_id TEXT PRIMARY KEY,
    attempt_id TEXT NOT NULL UNIQUE REFERENCES attempts(attempt_id),
    binding_json TEXT NOT NULL,
    calls INTEGER NOT NULL CHECK(calls >= 0),
    input_tokens INTEGER NOT NULL CHECK(input_tokens >= 0),
    output_tokens INTEGER NOT NULL CHECK(output_tokens >= 0),
    wall_clock_seconds INTEGER NOT NULL CHECK(wall_clock_seconds >= 0),
    request_bytes INTEGER NOT NULL CHECK(request_bytes >= 0),
    response_bytes INTEGER NOT NULL CHECK(response_bytes >= 0),
    deadline TEXT NOT NULL,
    created_at TEXT NOT NULL
);

-- Every original maximum remains durable. No expiry, restart, cancellation or
-- missing receipt deletes a hold or turns potentially consumed work into zero.
-- Later settlement uses compensating facts, never overwrites these originals.
CREATE TABLE host_call_holds (
    call_id TEXT PRIMARY KEY,
    scope_id TEXT NOT NULL REFERENCES host_budget_scopes(scope_id),
    calls INTEGER NOT NULL CHECK(calls = 1),
    input_tokens INTEGER NOT NULL CHECK(input_tokens >= 0),
    output_tokens INTEGER NOT NULL CHECK(output_tokens >= 0),
    wall_clock_seconds INTEGER NOT NULL CHECK(wall_clock_seconds >= 0),
    request_bytes INTEGER NOT NULL CHECK(request_bytes >= 0),
    response_bytes INTEGER NOT NULL CHECK(response_bytes >= 0),
    recorded_at TEXT NOT NULL
);
CREATE INDEX host_call_holds_scope ON host_call_holds(scope_id);

PRAGMA user_version = 6;
