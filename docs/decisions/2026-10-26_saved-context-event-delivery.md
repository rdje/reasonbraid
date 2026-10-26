---
answers:
  - Does event delivery validate the saved operation and payload before sending?
  - How is a saved channel version preserved through actual HTTP delivery?
  - What happens when the local or peer version window excludes a receipt?
  - How are unsent unversioned receipts handled without guessing their provenance?
  - Can server-known receipts be acknowledged without a saved version?
  - What must operators drain before upgrading the context-aware component?
---
# Saved-context event delivery

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.3.3.2.2; REASONBRAID-REPAIR-0791.

R0790 fixes conflicting generic journal writes and records original context, but
deliver_journaled_event still accepted a caller's changed body or operation.
Selected baseline7eb4b5 actual101/full,0pass/1fail/6filtered, compile41.42s/
test0.02s proves the real client sent the changed body under the saved id to an
HTTP stub and returned Delivered. Native log/process/receipt is retained at
target/saved_context_delivery_2026-10-26/baseline-1, with the failed journal
fixture under target/worker-delivery-tests named by the log. No production code
changed through baseline completion. This P1 delivery-identity defect is fixed
here; it is distinct from the earlier journal-only collision baseline.

Node validates the saved operation and JSON value before sending or deferring.
A mismatch returns the existing EventConflict; missing events refuse too. All
actual facade sends use the original id/operation/body and saved channel context.
The channel's explicit send_event_at_version checks both its current/previous
window and the latest peer-advertised window before HTTP. The peer range is kept
inside the same lease snapshot as token/epoch, preventing mixed handshake data.
A legacy peer without a range permits only the current version already accepted
at handshake. A response receipt must echo the submitted version. The ordinary
send_event API remains a current-version wrapper. No wire vocabulary changes.

Unsupported version/context errors do not mark a payload permanently refused or
acknowledged. Unversioned unsent receipts produce specific UnversionedEvent and
remain pending; reconciliation remains offline. This is an explicit refusal
policy, not a guess that an old body meant7/8 or an accounting migration. A valid
event offered while already offline still defers. Existing server-known receipt
acknowledgement happens before context lookup, keeps original ids and leaves
missing metadata unchanged. A receipt ack is not domain acceptance/consumption.

Operator decision, owned before implementation and surfaced in commentary:
quiesce/drain unversioned pending receipts using their original supported writer
before upgrading the context-aware component, while its peer still supports that
version. Stop that writer and re-inspect the pending queue before replacement.
If missed, retain the journal for
PEER-COLLAB.4.3.2.2.2.3.6.2.3.1.3; this P1 owner now explicitly includes
undrainable unversioned receipt evidence/adjudication before that actual upgrade.
It is scheduled work, not an already-qualified migration tool. Never
manually relabel/delete history or infer unused work. The book gives the existing
read-only rb-journal pending --json interface. No production process or external
app was stopped, no actual deployment was performed. Actual old-binary/rollback
qualification remains3.3.4, including the preexisting older-binding work.

Final selected cargo test -p reasonbraid-node --test worker_delivery
saved_context_delivery --locked: 12e17d actual rc=0/full,1pass/0fail/6filtered,
compile1m41s/test0.03s; native log/process/receipt retained at
target/saved_context_delivery_2026-10-26/final-1. No Rust source changed after launch.
Synthetic SQL contexts6/99 and older-writer
NULL exercise client behavior, not proof of an old binary or provenance recovery.
The stub records actual submitted version/body and returns the corresponding
receipt; it checks the issued token but performs no real certificate/fencing
database, authorization/domain fold or PG work. Selected coverage includes
identity checks, current/previous transmission, local/peer/no-range refusals,
pending/offline retention, known-receipt acknowledgement and unknown metadata
remaining unknown. Real server, actual8/7/current-node upgrade, old binaries,
whole collections/full CI38.3 and fresh Rustdoc remain later. Node7/SDK1/server
source8/7/journal9 and macro statuses remain unchanged.
