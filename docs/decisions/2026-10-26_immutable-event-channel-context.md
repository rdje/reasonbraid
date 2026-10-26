---
answers:
  - How does a stored event retain its intended channel version across upgrades?
  - Can the current binary or a payload subset establish an older receipt's version?
  - What happens when an event id is reused with a different payload or operation?
  - Does exact replay change the original timestamp or delivery context?
  - Are event context metadata and version-aware transport already connected?
---
# Immutable event channel context

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.3.3.2.1; REASONBRAID-REPAIR-0790.

Source87bde9/143d42/f94b46/6d7c2c/385c76 shows outgoing rows lack wire context,
three writers persist bodies, and transport/reconcile sends the current version7.
That cannot preserve version semantics after counted8 activation without an
explicit compatibility path. Current version7 is retained until that path is
complete. Metadata is intended delivery context at the local write boundary,
not proof of a server receipt or provider consumption.

Related P1 defect: record_outgoing_event used INSERT OR IGNORE and accepted a
changed operation/body under an existing event id as an ordinary duplicate.
Node::emit_event then passed the supplied body to send. The journal baseline
f3cc14 actual101/full,0pass/1fail/0filtered, compile25.91s/test0.01s reproduces
silent acceptance of a changed body. The send consequence is source-derived,
not an actual HTTP-send observation. Native log/process/receipt is retained at
target/event_context_2026-10-26/baseline-1; its failing journal fixture is retained
under target/journal-tests, named by the log. No production code changed through
baseline completion. The journal collision defect is fixed here; the direct
deliver_journaled_event argument guard stays sibling .2 before node8.

Additive migration0009 adds nullable channel_version with nonzero u32 bounds.
No old rows are backfilled; an older writer which omits the field keeps None.
All three current writers bind channel7 in the same original event write. The
generic writer now uses BEGIN IMMEDIATE and conflicts only on event_id; an
existing id requires the same operation and JSON value, otherwise typed
EventConflict. Exact replay retains the first timestamp, original text, channel
context and acknowledgement, even if that context is unknown. Concurrent writers
serialize original selection without overwriting history.

Journal::outgoing_event reads one original record whether pending or acknowledged.
Pending/emitted summaries expose the same checked optional u32 context. Known
context is serialized in the CLI summary; unknown context is omitted. This API
is not version inference, accounting authority or a delivery permit. Journal
schema9/current health/CLI expectations and book example follow; node7/SDK1 and
server source8/7 remain unchanged.

Final selected command cargo test -p reasonbraid-node --test event_context
event_context --locked: 614f44 actual rc=0/full,1pass/0fail/0filtered,
compile1m46s/test0.02s; native process/log/receipt retained at
target/event_context_2026-10-26/final-1. No Rust source changed after launch. It covers generic replay/conflict, competing
writers, atomic completed/failed context, exact old SQL shape on expanded schema,
unknown provenance retained on replay, acknowledgement and reopen. The private
recovered-failure writer is source-aligned, compiled but not exercised through
recovery in this slice. Actual old-binary/HTTP/recovery and full collections stay
native3.3.4/full CI38.3; no fresh Rustdoc. Version-aware transport and unversioned
history handling are owned by .1.3.3.2.2 before worker8. Macro statuses unchanged.

Follow-through: R0791 implements actual saved-context delivery and mismatch
refusal with a selected HTTP-stub control. Unknown unsent provenance stays
pending, with an explicit drain-before-upgrade operator path. See
`2026-10-26_saved-context-event-delivery.md`; real server/old-binary qualification
remains later, and this does not promote R0790's earlier source-only transport.
