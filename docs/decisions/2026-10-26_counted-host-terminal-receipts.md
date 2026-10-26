---
answers:
  - How does a host terminal receipt commit atomically with state, history and its event?
  - When can an unresolved host scope finalize, and what happens to its holds?
  - How do exact replay and conflicting terminal outcomes behave?
  - Can recovery reconstruct a different report from later measurements or text rules?
  - Does counted terminal storage activate the current worker or authorize settlement?
---
# Counted host terminal receipts

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.3.3.3.2.2; REASONBRAID-REPAIR-0794.

R0792 supplies an as-of accounting view; R0793 supplies a borrowed transaction
writer. Recovery7447fb/d1725f and the prior scope/fact/core8 records establish
the remaining composition boundary and existing text rules. A terminal receipt
must not be recomputed, detached from its physical binding or committed before
its accounting linkage. No existing new-route defect is asserted: the actual
host issuer is still gated.

Additive migration0010 links one closed scope to one outgoing event, original
raw outcome, positive whole-turn duration and first local time. The new explicit
record_host_terminal_v8 begins IMMEDIATE, reads accounting on that transaction,
requires known call lifecycles and exact signed quantities, builds core8 success/
failure from original physical ids and measured usage, and writes state/history/
event8/link atomically. Known token unknowns retain the parent charge; overrun is
never clamped. Missing call lifecycle proof refuses without writes or refunds.
The caller/recovery must preserve honest outer uncertainty; no SDK1 count1/0
fallback occurs. Later call proof can permit finalization without new dispatch.

Known terminal facts are already immutable through the published journal API,
and the closed gate blocks new holds/dispatch. Exact same id/outcome/duration
returns the first stored receipt; a conflict refuses without new state/history.
The first time/payload are retained under concurrent exact replay. The recovery
getter reads the stored core8 report and original parent, not latest observations
or newly projected text. Original failed/complete outcome data remains in local
evidence, including full failure reason. The unchanged worker text normalization
was moved into a shared private module: NUL/scalar runs for content, bounded
UTF-8 reason text with full raw local evidence. Oversized content, empty failure
reason and unrepresentable/zero elapsed values refuse before terminal commit.

HostTurnFinalization is data, not admission, cleanup proof, receipt origin or a
local credit permit. It reports whether the first row already existed; the
runtime separately owns a local hold and settlement once after durable commit.
The method sends nothing and calls no provider. Its event explicitly carries8;
the current node7 cannot deliver it yet. No current worker/issuer calls this
prepared API. Worker8.4 and actual issuer3.3.3.2 after conservation/native gates
remain necessary. SDK1/node7/server source8/7 stay, journal schema becomes10.

Focused cargo test -p reasonbraid-node --test host_budget host_terminal_v8
--locked: 4fa68a actual rc=0/full,1pass/0fail/5filtered, compile1m58s/test0.04s.
No Rust source changed after launch. Native process/log/receipt retained at
target/host_terminal_2026-10-26/run-1. The selected SQLite control covers success/
failure, parent-vs-measured charge, normalized text/full raw reason, real local
settlement after commit, exact concurrent replay/conflicts, collision rollback,
unresolved refusal/outer uncertainty/late proof, range/content refusals and reopen.
Current health10 is verified; other health/CLI assertions are source-aligned10,
not independently executed here. No real HTTP/PG/server/provider/VM/full suite/
strict lint/fresh Rustdoc; actual actor/current8/7/old binary/rollback remains
native3.3.4/full CI38.3 before live use. Macro statuses unchanged.
