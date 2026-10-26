---
answers:
  - How does the node convert between local and server evaluation time safely?
  - What happens when a stored clock offset or corrected date is out of range?
  - Does a clock snapshot change persisted timestamps or grant dispatch authority?
  - Which native controls qualify Worker and Supervisor clock conversion?
---
# Checked node clock snapshots

Owner: PEER-COLLAB.4.3.2.2.2.3.3.5; REASONBRAID-REPAIR-0781.

The selected native baseline47965f returns101 with its full log consumed:
0 pass/1 fail/11 filtered,48.12s compile/0.01s test. A valid cached command
with a manually corrupted i64::MIN clock_offset_ms unwinds Worker::process
inside Chrono Duration::milliseconds. This happens before adapter invocation.
The failed journal fixture, log and actual receipt are retained under
target/checked_clock_2026-10-26/baseline-1 and the named failed fixture.
No production fix preceded that actual result. The second extreme is included
in the final control; the baseline stops at the first panic.

Journal::clock_correction returns an immutable ClockCorrection from one stored
offset read. The raw clock_offset_ms API remains available. Missing metadata
retains the existing zero default, while malformed/unrepresentable metadata
returns JournalError::CorruptState with key clock_offset_ms. server_time_at
uses checked addition; local_time_at uses checked subtraction. An out-of-range
converted date also refuses as that typed error. The constructor is private to
the crate; public snapshots come from the journal and expose the measured
millisecond offset and checked conversions.

Worker uses one snapshot for cached decision-to-local retry comparisons and
local-to-server freshness evaluation. Supervisor uses the same implementation
for server-issued reservation expiry. Persisted attempt/history times remain
local and elapsed provider measurements remain monotonic. No budget limits,
charging, duplicate-risk permission, SDK1 types or channel7 fields change.
The offset remains a measured estimate, not a secure clock, freshness renewal
or spending permission. A missing offset does not waive the independent cached
admission/tenant epoch gates.

The skew fixture now issues reservation dates in its simulated server clock,
rather than giving a +600-second-server fixture a locally dated window that
has already closed at that issuer. The existing successful dispatch assertions
are retained. The new pure journal control checks default zero, both ordinary
skew directions, round trips, snapshot immutability and both date boundaries.
The Worker control checks both i64 extrema as typed refusals without unwind or
adapter calls; the existing Supervisor control retains six skew/default and
two corrupt-value contexts.

The first final command returned101/ba35f2 at compilation: date-boundary
control constants needed an explicit Utc type (E0283); no test runtime passed.
That control annotation is corrected; final-1 log/receipt remain retained.

Final focused command: cargo test -p reasonbraid-node --test
worker_cached_decision --test supervisor_budget clock --locked. Actual result
48d8df returns0/full output consumed: Supervisor1pass/10filtered (0.05s),
Worker5pass/8filtered (0.02s), compilation1m28s. No Rust source changed after
that launch. target/checked_clock_2026-10-26/final-2 retains its command/process/
complete log and native receipt; no pass is inferred from formatting. No broad
suite/lint/PG/live-provider/VM run is part of this slice; actual issuer/native
integration3.3.3/3.3.4 and full CI38.3 remain later.

Scoped follow-through also corrects a residual Supervisor comment that claimed
automatic release at expiry. Only dispatch-window closure follows from expiry;
potentially consumed allowance may still be held, as R0780's diagnostic already
states. Finite host scope/call records3.3.2 follow the clean commit.
