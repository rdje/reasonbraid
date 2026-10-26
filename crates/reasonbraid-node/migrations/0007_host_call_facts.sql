-- Original holds remain immutable. Effective charge is the latest append-only
-- fact, or the original maximum when no fact exists. No historical refund is inferred.
-- Old writers cannot prove a missing per-call marker meant no child started.
ALTER TABLE host_call_holds ADD COLUMN boundary_tracked INTEGER NOT NULL DEFAULT 0
    CHECK(boundary_tracked IN (0,1));

CREATE TABLE host_call_facts (
    call_id TEXT NOT NULL REFERENCES host_call_holds(call_id),
    seq INTEGER NOT NULL CHECK(seq >= 0),
    kind TEXT NOT NULL CHECK(kind IN ('dispatch','outcome_unknown','completed','failed_known','unused')),
    event_json TEXT NOT NULL,
    calls INTEGER CHECK(calls >= 0),
    input_tokens INTEGER CHECK(input_tokens >= 0),
    output_tokens INTEGER CHECK(output_tokens >= 0),
    wall_clock_seconds INTEGER CHECK(wall_clock_seconds >= 0),
    request_bytes INTEGER CHECK(request_bytes >= 0),
    response_bytes INTEGER CHECK(response_bytes >= 0),
    uncountable INTEGER NOT NULL CHECK(uncountable IN (0,1)),
    recorded_at TEXT NOT NULL,
    PRIMARY KEY(call_id,seq),
    UNIQUE(call_id,kind),
    CHECK(uncountable=1 OR (calls IS NOT NULL AND input_tokens IS NOT NULL AND
        output_tokens IS NOT NULL AND wall_clock_seconds IS NOT NULL AND
        request_bytes IS NOT NULL AND response_bytes IS NOT NULL))
);

PRAGMA user_version = 7;
