-- Additive stop gate, independent of potentially uncountable measured totals.
-- Existing holds/facts remain intact; late evidence may refine unknown usage.
CREATE TABLE host_budget_closures (
    scope_id TEXT PRIMARY KEY REFERENCES host_budget_scopes(scope_id),
    closed_at TEXT NOT NULL
);

-- The supported rollback window can leave an older writer on expanded schema.
-- Guard its INSERTs too; application-only checks would silently reopen spending.
CREATE TRIGGER host_budget_closed_hold
BEFORE INSERT ON host_call_holds
WHEN EXISTS(SELECT 1 FROM host_budget_closures WHERE scope_id=NEW.scope_id)
BEGIN
    SELECT RAISE(ABORT, 'host budget scope is closed');
END;

CREATE TRIGGER host_budget_closed_dispatch
BEFORE INSERT ON host_call_facts
WHEN NEW.kind='dispatch' AND EXISTS(
    SELECT 1 FROM host_call_holds h JOIN host_budget_closures c ON c.scope_id=h.scope_id
    WHERE h.call_id=NEW.call_id
)
BEGIN
    SELECT RAISE(ABORT, 'host budget scope is closed');
END;

PRAGMA user_version = 8;
