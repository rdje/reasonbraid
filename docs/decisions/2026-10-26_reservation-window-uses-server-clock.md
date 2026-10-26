---
answers:
  - Does the supervisor evaluate reservation expiry in server or local time?
  - What happens when a node clock is ahead of or behind the issuer?
  - Are journal timestamps rebased by the reservation clock correction?
  - Does dispatch-window expiry prove the server released a potentially consumed hold?
  - Which focused baseline and final controls qualify the clock correction?
---
# Reservation dispatch window uses server time

Owner: PEER-COLLAB.4.3.2.2.2.3.3.1; REASONBRAID-REPAIR-0780.

During aggregate host-budget contract recovery, source review found Supervisor
checking server-issued expires_at against plain local Utc::now. Worker already
corrected cached admission via the journal's measured server offset, but passed
the reservation reference unchanged. The issuing ledger returns its actual
stored expiry in the reference. Those clocks must not be compared uncorrected.

One selected native baseline ba188a returns101:0 pass/1 fail/10 filtered after
44.24s compilation,0.01s runtime. A driven+120000ms server offset with expiry
60s ahead of local time is expired at the issuer, but the adapter is invoked1
versus desired0. Full output/receipt and failed journal remain under
target/reservation_clock_2026-10-26/baseline-1 and the named retained fixture.
This is actual public supervisor/fake-adapter/SQLite behavior, not a real two-host
network or deployed provider observation. The production fix follows that result.

Supervisor now reads the same journal offset and evaluates applicability at
local now plus its checked correction. All journal writer timestamps continue to
use local now, and elapsed time remains monotonic. Missing offset defaults to0,
retaining standalone/development behavior. Unrepresentable duration/date addition
returns JournalError::CorruptState for clock_offset_ms before local reservation
or provider contact; it is not silently treated as zero. No SDK1 type, channel
version, server reservation field, charging arithmetic or retry rule changes.

The expiry error and relevant source/test comments now describe a lapsed
**dispatch window**. Offered/unknown potentially consumed allowance can remain
held after expiry, so expiry cannot prove the ceiling released or re-lent it.
The core method still refuses equality and later instants with the same typed
NotApplicable variant; the server returns the same stored expiry. This also
removes a false financial-state assertion from the user-visible diagnostic.

The selected final control drives server-ahead expired/live, server-behind
expired/live, missing-offset live/expired, unchanged local timestamps, correct
local call charging and corrupt i64 boundary offsets with zero provider calls.
Final command cargo test -p reasonbraid-node --test supervisor_budget
reservation_clock_domain --locked returns0 in693eed/full output consumed:
1 selected test passed/0 failed/10 filtered, compile3m38s/test0.05s. All six
skew/default cases and two corrupt offset cases execute in that control. Receipt
and log: target/reservation_clock_2026-10-26/final-1. No Rust source changed
after launch. The earlier native101 baseline remains separate. The source adds no real provider,
HTTP/PG/VM launch or production opt-in. Broader server/version/RLS/billing and
full CI38.3 remain deferred; aggregate host limits/ledger3.3.2 follows the clean
commit. The offset remains the existing measured estimate from authenticated
channel data, not a secure clock or a stronger time qualification. Macro status
and G6/G7/G8 evidence remain unchanged.

A source-derived availability follow-up3.3.5 covers the older Worker's unchecked
offset/date arithmetic for corrupt extreme journal values (89b2f6). The selected
supervisor control does not qualify that separate path. Actual reproduction and
checked shared handling are scheduled P2 before host allowance issuance3.3.3
and live admission; this finding is owned rather than silently broadened into a
whole-node corruption-handling claim.

R0781 subsequently reproduces and fixes that Worker path, sharing the checked
clock snapshot with Supervisor. Six selected clock controls pass with their
actual final-source receipt consumed; scope and retained first-final compile
failure are in docs/decisions/2026-10-26_checked-node-clock-snapshots.md.
