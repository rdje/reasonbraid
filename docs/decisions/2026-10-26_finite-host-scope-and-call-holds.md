---
answers:
  - How are finite aggregate host scopes bound to actual physical node attempts?
  - Can concurrent hosts spend the same remaining call or byte allowance?
  - What happens to inner-call holds after restart, expiry or an unknown outcome?
  - Does a recorded host scope or SDK budget hint authorize provider dispatch?
  - Can current SDK1 and channel7 settlement conserve multiple inner model calls?
---
# Finite host scopes and conservative call holds

Owner: PEER-COLLAB.4.3.2.2.2.3.3.2.1; REASONBRAID-REPAIR-0782.

Additive node migration0006 introduces host_budget_scopes and host_call_holds
in the existing WAL/FULL SQLite journal. No historical scope is backfilled and
there is no second Python authority/accounting database. HostBudgetLimits
requires all four metered dimensions plus finite request/response bytes, bounded
to i64::MAX. Missing dimensions refuse rather than become zero/unlimited.

Scope registration derives operation/command/tenant/thread/authz/policy/decision/
epoch/reservation from the existing prepared attempt's rows. It records one
immutable binding per physical attempt, a finite envelope covered by all metered
parent dimensions and a positive local deadline bounded by the parent window
and active seconds. Clock conversion uses the checked measured estimate inside
the transaction, without reentering the single-connection Journal pool. Byte
caps are extra host restrictions, not inferred central permission. The record
checks binding/window/metadata shape, not fresh policy admission or a local hold.

One generated call hold covers exactly1 plus finite maxima. BEGIN IMMEDIATE
serializes parent-state/window/deadline and aggregate remaining-room checks with
its insert, including across independent pools. Nonnegative exact counters and
checked remaining-room subtraction prevent wraparound. Original hold rows are
append-only; no release/settlement/update/delete API is introduced. Missing
receipts, expiry, cancellation and restart retain maxima, and an outer attempt
recovered to outcome_unknown cannot acquire new holds. Inspection distinguishes
reserved maxima from actual usage; mutable returned snapshots confer no power.
The real trusted issuer must still acquire both budget gates and authenticate
the exact producer before child dispatch. SDK budget_hint/Python lease/profile/
guest data do not establish authority; no network/provider route is enabled.

Initial selected command cargo test -p reasonbraid-node --test host_budget
host_budget_holds --locked returns0/8a2d46 with complete output consumed:
1pass/0fail, compile1m47s/test0.03s. Final review then replaced a millisecond-
truncated deadline comparison with exact seconds/remainder, adding a+1ns refusal
and exact boundary control. Only that selected command is repeated on final
source; initial run-1 remains separate. Final da095e actual0/full output
consumed:1pass/0fail, compile1m42s/test0.04s. No Rust source changed after launch.
target/host_budget_2026-10-26/run-2 retains process/complete log/actual receipt.

The control covers unknown/unrepresentable limits, parent subset/window bounds,
all six independent aggregate limits, exact i64 byte accounting without allocation,
prepared refusal with no debit, frozen binding after command refresh/no renewal,
absolute deadline equality, competing pools with exactly one success/one typed
cap refusal, reopen and unknown recovery retaining holds despite otherwise free
room. It starts no provider/channel/VM. CLI schema expectation and book example
advance to local schema6; native CLI/whole migration rollback/host-central and
full CI38.3 qualification remain later3.3.4. Measured usage/compensating
settlement3.3.2.2 follows the clean commit. No generic lesson or macro/G6/G7/G8
status change is claimed.

## Integration requirement before multiple real provider calls

Scoped source verification9e6754/b1bdfc/c66272/d73195 finds SDK1 NormalizedUsage
and channel7 WorkUsageV7 have no call-count field. BudgetDimensions::attempt_usage
hardcodes calls1, and both Supervisor dispatched_charge and central work
settlement use it. Feeding a two-inner-call host completion through those
unchanged outer-attempt paths would settle1 and release the remainder. This is
a source-derived integration hazard; no enabled host route or observed live
undercharge is claimed. P1 PEER-COLLAB.4.3.2.2.2.3.3.3.1 owns compatible
aggregate call/usage conservation before the actual issuer/producer .3.3.3.2,
with explicit SDK/wire compatibility and a selected multi-call conservation
control. No synthetic receipt, silent frozen-schema extension or caller hint
may bypass that prerequisite. This foundation continues safely without enabling
that path. Final native integration remains separately owned3.3.4.

The first normal commit hooke117c5 returned1 solely because STORAGE-LOCALITY
matches every subsec_nanos call as a clock-derived path name. Sourcec19904/
ecf6a9 confirms this occurrence only compares a Duration remainder; it creates
no name or path. The existing authority/transaction.rs exception already covers
this exact legitimate precision use. The published reasoned-exception mechanism
now names this journal module and its duration-only rationale. Scanner, rules
and hooks remain active, with no filesystem storage exception or Rust change;
the selected runtime result remains final-source evidence. Retry normal hooks.

R0783 subsequently adds separate append-only call facts and conservative
measured/unknown effective charges while retaining these original scope/hold
records. Actual issuer/producer and aggregate call conservation remain gated.
See docs/decisions/2026-10-26_host-call-facts-and-conservative-settlement.md
for exact focused results, legacy tracking and replay/overrun limits.
