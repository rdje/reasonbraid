---
answers:
  - How does a known failure commit with its outgoing node receipt?
  - Which supervisor API supports separate completion and failure callbacks?
  - Does adding failure reports change completion-only or SDK1 behavior?
  - Are the Rust worker and old failed journals already upgraded?
  - What verification currently covers atomic known-failure journaling?
---
# Atomic known-failure journal and reports

Owner: PEER-COLLAB.4.3.2.2.2.3.6.2.4.1; REASONBRAID-REPAIR-0773.

Known failure previously used a journal-only terminal writer. Completion already
paired its terminal state with the outgoing event in apply_transition_emitting.
Reusing the completion-only callback for a failure would incorrectly build an
answer, so the new path has a separate failure builder and explicit opt-in.

Journal.record_failed_known_with_event uses the existing FailKnown transition
and emitting transaction. Both dispatched and outcome_unknown are valid source
states; state validation, evidence, provider-handle preservation, history and
plain outgoing INSERT share the transaction. An event-id collision must undo
the state/history update, rather than leave a terminal failure with no receipt.
There is no journal schema or durability-profile change.

TerminalEventBuilders contains optional completed and failed callbacks. The new
execute_attempt_reporting drives both. FailureEventBuilder receives the report
and definitive reason; no SDK1 field or extra ExecutionReport reason field is
needed. Existing execute_attempt uses no builders, and execute_attempt_emitting
keeps only its completion builder. The report's existing result_event can now
carry the selected terminal event, ready for its caller to deliver.

Direct failed_known and lookup-proven failure share land_failed_known. The old
prove_result failed branch mapped to the same FailKnown transition with no new
provider handle and the same reason evidence; this path retains that mapping.
Measured elapsed time is captured before the atomic write, consistent with
completion; SDK1 supplies no token counts for failure and conservative local
charging is unchanged. Unknown/predispatch outcomes produce no invented terminal
receipt, and no new provider invocation or retry policy is introduced.

Current authored controls inject an actual SQLite event-id collision from both
source states, require state/evidence/provider/history rollback, then commit a
fresh pending receipt. A selected supervisor control covers direct/proven failure
and the legacy completion-only API, requiring one invocation, failed_known,
unknown tokens, measured elapsed time and the right reason/event association.
The single library/supervisor_fake command is still rebuilding cold dependencies
under target/atomic_failure_2026-10-26/run-1. It is owned confirmation/warm-cache
work; consume the actual result.json and tool session86774. Later source changes
make it non-final-source qualification. Do not infer a native pass while pending.
The small cargo fmt syntax/format check finalc3b7a8 returns0 after matching new assertions to the journal
API's JSON-text event bodies.

R0773 is an implementation-only journal/supervisor slice. Rust worker6 still
uses the completion-only entry point. Worker7 receipt construction/delivery and
retired-secret-flag cleanup are next6.2.4.2; historical terminal recovery is
6.2.4.3. Full actual worker/server/replay/expiry qualification remains6.2.4.4/38.3.
No PG, transport, real provider, billing or operational release claim is promoted.
The labelled prior API snapshot remains until the later reference refresh; source
rustdoc and the book describe the new API. Macro statuses remain unchanged.

Follow-through in R0774: selected run86774 completed actual0, full output consumed
7994dc. Journal collision rollback and supervisor direct/proven/legacy controls
each1 passed/0 failed,51/8 filtered; compile24m58s. Receipt:
target/atomic_failure_2026-10-26/run-1/result.json. Source changed during the run,
so this is bounded confirmation and warmed diagnostics, not final worker7/server
qualification. R0774 wires worker7; old-journal recovery remains6.2.4.3.
