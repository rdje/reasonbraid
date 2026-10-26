---
answers:
  - When can a host call release unused reserved allowance safely?
  - How do missing usage dimensions and unknown outcomes remain charged?
  - Are measured overruns or uncountable provider usage clamped?
  - Can a repeated dispatch marker authorize another provider call?
  - How are old-writer holds without per-call boundary tracking treated?
---
# Host call facts and conservative settlement

Owner: PEER-COLLAB.4.3.2.2.2.3.3.2.2; REASONBRAID-REPAIR-0783.

Additive node migration0007 preserves all scope/hold rows and appends per-call
facts: dispatch, outcome_unknown, completed, failed_known or unused. Each fact
keeps its own sequence, raw typed event/usage, effective exact-range charge and
local timestamp. No original hold/fact update or deletion API is introduced.
This is trusted-host storage, not receipt-origin authentication or a producer
route. Exact source attribution and real issuer admission remain3.3.3, with P1
aggregate call conservation before any multi-call host integration. SDK1 and
channel7 remain unchanged; the local journal schema becomes7 and CLI expectation/
book examples follow. Native CLI/whole rollback and real integration remain later.

A dispatch marker must commit before the real child boundary. The writer again
checks active outer attempt, frozen parent window/deadline and effective charges.
Another call's measured overrun can stop already-reserved work before it starts.
Replaying Dispatch refuses rather than implicitly authorizing another start.
Unknown after dispatch retains all maxima, including one call. Known completion
or failure charges1 and the independently measured dimensions; omitted dimensions
retain original maxima. An unknown fact may later gain a known terminal fact.
A different terminal result cannot overwrite the earlier one. Identical receipt
replay, including a stale unknown receipt after completion, returns its original
sequence/time and cannot change the latest charge. BEGIN IMMEDIATE serializes
receipt replay, charge effects, reserve and dispatch admission across pools.

Unused compensation requires a tracked hold with no dispatch marker and a
bounded nonempty host rationale. Dispatched/unknown work cannot become unused.
The current reserve writer explicitly records boundary_tracked1; migration7
leaves older rows/default old-writer inserts at0. All events for an untracked
legacy hold refuse until independent reconciliation, keeping the maximum.
Absence of a newly introduced marker is not retroactive proof of non-dispatch.
The control emulates an old writer INSERT omitting the marker on current schema;
it is not a full old-binary migration/rollback qualification. Later3.3.4 owns
actual custody/history/rollback qualification before importing old receipts.

Known overruns are recorded in full. Values outside SQLite's signed exact range
remain raw u64 usage facts with an uncountable marker; inspection/new work errors
instead of substituting the original smaller maximum. Aggregate integer overflow
also fails closed. Current conservative charges use the latest fact per hold,
with original maxima as the default; one snapshot includes the uncountable flag.
host_budget_held still sums original maxima, while host_budget_charged reports
current charges. Large cumulative original maxima can exceed the exact reporting
range even after valid compensation; inspection errors rather than wraps. The journal
retains individual original hold rows and actual observations in its fact history.

Focused command cargo test -p reasonbraid-node --test host_budget --locked:
784747 actual rc=0/full output consumed,2pass/0fail, compile2m03s/test0.04s.
No Rust source changed after launch. target/host_settlement_2026-10-26/run-1
retains process/complete log/native receipt. Two tiny SQLite controls cover prior finite/atomic/frozen
holds plus partial/unknown usage, unused compensation, exact concurrent receipt
replay, stale receipt replay, dispatch retry/terminal conflict refusals, overrun
stopping already-held work, u64::MAX raw facts, absolute dispatch deadline,
old-writer default and reopen/recovery. No actual child, HTTP/PG/provider/VM,
full suite/lint or fresh Rustdoc is part of this slice. Full CI38.3 and actual
host/central3.3.4 remain later. No generic lesson or macro status promotion.
