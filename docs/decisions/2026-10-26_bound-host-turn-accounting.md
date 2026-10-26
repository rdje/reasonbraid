---
answers:
  - How are closed host measurements bound to their original physical command and parent reservation?
  - Why is an inner held maximum different from the parent's conservative charge?
  - Does counted report usage contain estimates charged at a hold?
  - Can a later accounting read silently refund or rewrite a prior terminal report?
  - Does a closed-host accounting view authorize settlement or publication?
---
# Bound host turn accounting

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.3.3.3.1; REASONBRAID-REPAIR-0792.

Recovery7759c0/a97f27/2ab068 reads the independent measured getter, original
frozen scope/parent, closure and core unknown-charge policy. Inner effective
charges cannot supply observed report dimensions or replace the original
parent's own hold. The single-connection journal pool also requires a shared
connection-level reader rather than recursively calling a public getter inside
another transaction. Measured arithmetic/query semantics stay unchanged.

Journal::host_turn_accounting requires saved closure, reads scope/parent and
latest facts in one SQLite snapshot, and returns private-field HostTurnAccounting
data. The physical command and reservation come only from the immutable stored
binding; the original parent must still cover the frozen host limits. The
caller supplies its own separately observed whole-turn seconds, never an inner
duration sum. Expiry cannot strand a read-only accounting observation.

measured() keeps independent calls/input/output/elapsed. charge() applies the
parent's own unknown-charge policy, not smaller inner maxima. report_usage()
projects only observations into WorkUsageV8. Example: two terminal calls measure
input7/output unknown/inner seconds3, with inner output charge10 and parent
output hold100. A whole-turn observation5 yields measured2/7/unknown/5 and
candidate parent charge2/7/100/5. It must not publish output10 or use seconds3.
Known overruns remain full. u64 aggregate overflow still errors with raw facts
retained; no measurement is replaced with a hold to make it representable.

No budget mutation, event write, dispatch permission or final-report factory is
created. The view is as-of, not proof of producer cleanup or authenticated
origin. Late facts may refine a later view without changing an earlier view or
automatically refunding any ledger. Outcome-aware final-event/late-proof work is
owned by sibling .1.3.3.3.2 before actual host activation; worker8 remains .4 and
the actual issuer remains3.3.3.2 after conservation. Scope closure alone cannot
resolve these independent requirements. SDK1/node7/server source8/7/schema9 stay.

Selected cargo test -p reasonbraid-node --test host_budget host_turn_accounting
--locked: b366d8 actual rc=0/full,1pass/0fail/4filtered, compile1m51s/test0.03s.
Native process/complete log/receipt retained at
target/host_turn_accounting_2026-10-26/run-1. The control checks closure/missing gates, original parent despite altered returned-copy
metadata, mixed terminal usage versus inner charges, typed8 roundtrip, actual
LocalBudget unknown/overrun behavior, late proof without implicit refunds,
overflow and reopen. No Rust source changes after launch. LocalBudget calls in
the control are explicit test actions, not an automatic settlement API. No actual
provider/server/HTTP/PG/full collection/lint or fresh Rustdoc; native3.3.4/full
CI38.3 remains later before live use. Macro statuses unchanged.
