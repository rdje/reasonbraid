---
answers:
  - How can a composite host finalization share the canonical journal transition transaction?
  - Does the inner transition writer commit before later accounting records are written?
  - Can a later caller failure roll back an already-written transition and event?
  - Did transaction reuse change the public SDK1 journal boundary or current event version?
---
# Shared journal transition transaction

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.3.3.3.2.1; REASONBRAID-REPAIR-0793.

Source5b19dc/ce3bee/52343b shows the canonical transition wrapper owns its
transaction. Composite host accounting and a terminal event must share that
boundary without recursively acquiring the single-connection pool, duplicating
state-machine SQL or committing a terminal state before its accounting record.
This is a composition foundation; no existing transaction defect is asserted.

Private journal::transition::write accepts a borrowed SQLite Transaction plus
grouped change data. It preserves the same core transition validation, guarded
status/evidence/provider-handle UPDATE, history sequence/row and plain event
INSERT. The inner writer does not begin/commit. Its caller retains the
transaction and must propagate a later error or explicitly roll back. The
private event tuple carries its intended version; existing public wrappers
still supply CHANNEL_VERSION7 and commit at their original boundary. No public
API, schema, wire, SDK1 or dispatch-authority change is introduced.

Focused command cargo test -p reasonbraid-node --lib atomic_known_failure
--locked: c7de6b actual rc=0/full output consumed,2pass/0fail/51filtered,
compile35.50s/test0.03s. No source changed after launch. Native process/log/
receipt retained at target/journal_transaction_2026-10-26/run-1. The existing
control covers direct/proven failure collision rollback and successful receipt
landing. The new control first writes state/history/event with private version8
inside an outer transaction, then encounters a genuine later foreign-key error
and rolls back. Original status/evidence/handle/time/history are unchanged and
the event is absent. The ordinary public retry then commits at current7.

The version8 row in that control was synthetic and rolled back; it is not an
enabled publisher or actual node8 qualification. Counted host terminal snapshot/
idempotent receipt and unresolved/late-proof handling follow in sibling .2.
No provider/network/HTTP/PG/whole collection/lint or fresh Rustdoc is run. Actual
issuer/custody and native3.3.4/full CI38.3 remain later before live use.
Node7/SDK1/server source8/7/journal9 and macro statuses remain unchanged.
