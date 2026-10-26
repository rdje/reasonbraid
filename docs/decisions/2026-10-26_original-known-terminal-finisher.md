---
answers:
  - How does an original active host turn finalize before local settlement?
  - Can a caller choose terminal usage, elapsed time, identity or a copied receipt?
  - What survives a failed or canceled finisher attempt?
  - Do unresolved calls or a model completion automatically finish an agent turn?
---
# Original known-terminal finisher

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.4.3.1; REASONBRAID-REPAIR-0819.

Cleanf458bc13/087151 precedes ownershipde0c68. Original terminal8/parent charge,
closure, private active clock and local mutex contracts read760508/69070b/
73bb2e. This slice implements known-terminal ownership/local once; unresolved
outer uncertainty, late-proof/restart recovery remains sibling.2 before an
aggregate/live completion claim.

ActiveHostTurn.prepare_finish consumes the exact original active owner into
private non-clone/non-serialized FinishingHostTurn. Calls borrowing that active
turn must end before the move. Only a bounded observed outer Completed content
or FailedKnown reason is supplied: no usage, duration, event id, scope, call,
parent/reservation, local ledger or receipt selector. Empty failure or text over
256KiB refuses before closure/storage and returns original active custody in
HostTurnFinishError. Source representations contain no outcome text.

Private elapsed time includes startup/collection/cleanup up to preparation.
It is rounded up once to whole seconds, minimum1, with checked signed-exact
range. A generated event id, raw bounded outcome and timestamp freeze alongside
original scope/parent/local Arc. Retry never recaptures the clock or changes the
outcome/id. This clock is local active-turn duration, not a provider token meter
or a model/agent completion inference.

FinishingHostTurn.finish borrows that owner for retries. Shared existing
closure/terminal code gains private original-snapshot checks inside its write
transactions; old public storage entrypoints retain their behavior. Admission
closure persists even if later terminal storage refuses. The canonical terminal8
path still requires measurable call lifecycles, retains independent unknown
measurements and raw overrun, and freezes original report/state/history/link
atomically. Missing/unresolved calls refuse and retain the full local root.
A model completion or exit label cannot choose an outer known outcome for it.

Only after the bound durable receipt returns does the finisher settle its same
original local root with the canonical charge. Unknown dimensions use the
original parent maximum; no smaller inner envelope substitutes for that parent.
The local mutex mutation and once flag complete in one poll without an
intervening suspension. A canceled future before that mutation retains the
same owner/intent/receipt for retry; after mutation its once flag prevents a
second subtraction. Cached receipt data alone cannot construct another owner
or settle another ledger. Drop never refunds an unfinished hold. This is
in-process ownership; actual interruption/restart qualification remains later.

First ca3890 exit101/full is test-only E0599: use existing public
Node.deliver_journaled_event with original operation/id/body (280300), not an
invented convenience method. Second5ff958 exit101/full reaches2pass/1fail:
existing canonical NUL encoding uses U+FFFD plus exact scalar-position runs,
not deletion. Source361794 confirms it; test now expects U+FFFD and [[4,1]].
Both failures remain under target/host_turn_finish_2026-10-26/run-1 and run-2;
production source is unchanged after the first launch. Final e72067 exit=0/full:
cargo test -p reasonbraid-node --test worker_delivery bound_host_turn_finish
--locked;3pass/0fail/0ignored/20filtered,36.51s compile/0.04s tests, zero warnings.
No code changed after launch. Native process/check/result retained under
target/host_turn_finish_2026-10-26/run-3. Actual counted8 delivery uses the
original operation/event/body through an owned HTTP stub, not the real issuer.

Known-terminal controls target actual Node/SQLite/local budget and owned HTTP
stub: late link-write fault rolls back terminal/outgoing work before settlement,
exact retry preserves clock/id/body/time, duplicate finish cannot consume an
unrelated local hold, unresolved call refuses before independent synthetic
unused proof, invalid outcome returns active before writes, and changed scope
snapshot refuses before closure. Actual producer/model/VM/server/PG/full CI/
fresh Rustdoc are outside this check. Native3.3.4/38.3 and outer uncertainty/
recovery sibling.2 precede activation. Book/live/tree/INDEX align; README
objective/layout/commands, Rust8/Python7/SDK1/server8/7/journal10/macros unchanged.
No generic lesson or live route promoted.

Final pagesd3a9d5/book9ab687/cached APId6ed69 exit=0, sequential; no fresh Rustdoc.

Commit hook2c0985/0a7728 exit1 flags line69 elapsed.subsec_nanos():
source492254 confirms a duration measurement, not a storage name. Adopt the
existing explicit duration-exception mechanism for finish.rs, as scope.rs and
server authority already do. No Rust/test or classifier change; final e72067
remains the focused behavior check.
