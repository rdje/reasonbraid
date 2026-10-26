---
answers:
  - Why must local settlement follow the durable terminal journal write?
  - What happens to the local hold when a completed event collides with an existing id?
  - How does an execution report preserve independent measured dimensions?
  - Does adding counted usage require changing SDK1?
  - How are host-call totals converted without substituting inner duration for elapsed time?
---
# Metered terminal reports and durable local settlement

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.3.3.1; REASONBRAID-REPAIR-0789.

Source2c97ad/813a0b shows ExecutionReport kept normalized SDK1 tokens and elapsed
but no independent call dimension. Local terminal paths rebuilt the one-dispatch
charge. The direct completion path also settled before land_completed; the
other three direct/proven terminal paths already landed durably first. An
event collision therefore left the journal dispatched while reducing the local
hold, potentially reopening local headroom without a durable terminal fact.
This P1 accounting defect is owned and fixed here, not merely deferred.

Baseline selected cargo test -p reasonbraid-node --test supervisor_budget
metered_terminal_report --locked: ccba90 actual101/full,0pass/1fail/11filtered,
compile31.84s/test0.01s. A genuine duplicate event id causes the terminal write
to fail, preserving the original pending payload. Local accounting incorrectly
becomes calls1/input4/output0/seconds1 instead of the full3/20/20/3600 hold.
The native log/process/receipt is retained at
target/metered_terminal_2026-10-26/baseline-1; the failing journal fixture under
target/journal-tests is retained, named by that log. Production code was unchanged
through baseline completion. No real provider was invoked.

ExecutionReport now adds measured_usage: BudgetDimensions. An ordinary SDK1
dispatch retains its existing one-call accounting rule; each whole nonnegative
normalized token count is preserved and missing/negative counts stay unknown.
Whole-turn elapsed remains the supervisor's own measurement. Before dispatch
all four fields are None. Original normalized usage stays intact; SDK1 is not
changed. All four terminal paths derive local charges from the same report
dimensions, filling unknowns only at the own-hold accounting boundary.

Direct completion now commits the terminal state/event before local settlement,
matching the other paths. A failed durable write retains the full local hold.
Measurements, zeros and overruns are not clamped. This repair does not change
event identity, original payloads, terminal builders or journal atomicity.

HostMeasuredUsage::turn_dimensions is a pure conversion preserving independent
calls/input/output and using separately supplied whole-turn elapsed. It ignores
the inner duration sum and byte counts for this four-dimensional projection.
It validates neither receipt origin, closure nor actual producer cleanup and
grants no issuer/reporting authority. Actual closed-host accounting/report
binding stays sibling .1.3.3.3; receipt compatibility .2 precedes worker8 .4.

Final selected command is the same filter as baseline: 925756 actual rc=0/full,
1pass/0fail/11filtered, compile1m35s/test0.04s; native log/process/receipt at
target/metered_terminal_2026-10-26/final-1. No Rust source changed after launch. The final control retains the collision refusal
and dispatched journal state, and covers all four direct/proven terminal paths,
partial/invalid token counts and host count/unknown/elapsed conversion. No full
suite/lint, server/HTTP/PG, real provider/VM or fresh Rustdoc is run. Native3.3.4
and full CI38.3 remain later. Node7/SDK1/server source8/7/journal8 and macro
statuses are unchanged.
