---
answers:
  - How can measured host usage be inspected separately from conservative charges?
  - Does a missing measurement become a reserved maximum or an inferred zero?
  - Is the sum of inner call durations the supervisor's whole-turn elapsed time?
  - What happens when known measured subtotals overflow despite unknown calls?
  - Does reading an empty host scope authorize terminal reporting?
---
# Measured host usage snapshots

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.3.1; REASONBRAID-REPAIR-0787.

The existing host_budget_charged getter serves conservative admission accounting:
unknown dimensions retain original maxima. It cannot supply measured telemetry
without falsely representing reserved allowance as observed consumption. Latest
raw host facts already retain the independent measurements needed for a separate
view. Recovery e8d374/2efd76/14dde1 reads the active owner, original facts/holds,
mixed charge controls and book; prior parent activation records the roadmap and
supervisor/report contracts. No actual producer route or measurement authority is
created by this data API.

Journal::host_budget_measured reads the scope and latest facts in one SQLite
transaction snapshot. Public HostMeasuredUsage has independent optional u64
calls, input/output tokens, request/response bytes and call_wall_clock_seconds.
Terminal completion or known failure contributes one call plus each recorded
dimension. Proven unused contributes six zeros. Pending/dispatch/unknown and
legacy untracked holds contribute six unknowns. Any missing dimension keeps that
aggregate unknown; an empty set totals zero as of that read, without claiming
that a running producer cannot open another call. The getter neither seals the
scope nor grants permission to dispatch or report it.

Call-wall seconds sum inner call durations. Supervisor elapsed includes startup,
execution and cleanup, and calls may overlap; it is a separate measurement. No
conversion silently substitutes the call sum for whole-turn elapsed time.

Known values and overruns retain their full u64 range. Known partial sums are
checked even if another call makes the aggregate unknown. A subtotal beyond
u64::MAX errors rather than wraps, clamps or becomes ordinary None. Conservative
SQLite charge arithmetic has its own narrower exact range: a raw measurement
may be inspectable here while charge inspection refuses. Original holds and fact
history are never rewritten by the getter. A fact kind/body mismatch refuses.

Validation: cargo test -p reasonbraid-node --test host_budget
host_budget_measured --locked: 676f12 actual rc=0/full output consumed,1pass,
0fail,2filtered; compile3m22s/test0.03s. Native process/log/result retained at
target/host_measurement_2026-10-26/run-1. The control covers empty/missing scope,
hold/dispatch/unknown, mixed partial completion/known failure/unused, unchanged
charges/holds/facts, old-writer defaults, full u64 measurement, overflow even
with an unknown call and reopening. No Rust source changed after launch. No child/channel/HTTP/PG/provider/VM,
whole-suite/lint, fresh Rustdoc or production opt-in is part of this slice.
Scope closure is owned by sibling .1.3.2, local counted reporting and stored
receipt compatibility by .1.3.3, focused conservation by .1.4, actual issuer by
3.3.3.2 and later native/full CI by3.3.4/38.3. Node7, SDK1, journal schema7 and
server source8/7 remain unchanged. Macro statuses are unchanged.
