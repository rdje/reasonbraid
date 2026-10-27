# Source clock origin qualification

Owner: PEER-COLLAB.4.3.2.2.2.4.4; priority P1 before trusted source/compiled
adapter opt-in. Raised during R0874; actual broker VM execution/reply is a
prerequisite for positive full-path qualification, not a reason to guess a pass.

2026-10-27 follow-through: PEER-COLLAB.4.3.2.2.2.4.4.3 owns R0898's actual
original Node/VM/Call/source measurement and repair. Native baseline-2 consumes
one authenticated TLS1.3 POST after the original at-most3s source cut; the
in-cut arm passes. Original source/guest/TLS waits and Dispatch/OutcomeUnknown
facts are consumed with the full outer charge retained. Raw logs/status:
`target/native_source_clock_2026-10-27/baseline-2/`. The fixed source now sends
a bounded clock-started preface before any preparation read. Node consumes it
within original cuts before deriving remaining time, so the source's earlier
local origin cannot renew time. Final verification and limits live once in the
owning leaf's attached change record. The paragraphs below retain the original
question and the earlier evidence boundary, rather than relabeling those runs.

Scoped source inspection a8f661 reads the two current producer time boundaries:
Rust input/prepared/frame.rs derives remaining config from original absolute
cut and sends lifetime_ms. harness_source_fixture_worker.py lines26/34 captures
Python entry monotonic time and adds received lifetime. Both sources are project
code; no submodule implementation was read. Node's corrected grant predicate
still enforces its own original absolute cut before grant publication.

Question to qualify: can startup or delayed grant consumption shift the consumer
local timeout beyond original Node time? Relative remaining data and a later
receiver origin can differ by transport/startup delay. This is a concrete timing
qualification risk, not evidence that a current actual Node provider violated a
budget or permission. R0893/R0894 now wire fixed broker execution and bounded
observations; their controlled VM checks do not establish this clock contract.

Before end-to-end deadline claims/opt-in, run an actual owned source fixture with
controlled startup and post-readiness grant-consumption delays. Observe original
Node cut, frame publication, consumer entry/grant redemption and provider boundary,
including cancellation and cleanup. Require no renewed spending permission from
queue/startup delay; keep late immutable receipt collection distinct from work.
Use actual original Node/call/producer, no forged readiness or copied permit.
R0895 repairs exact native-profile label publication/readback. Affected workloads
still need actual current-host receipts; labels alone do not qualify a run.

If the actual contract/control fails, own and repair its root cause before opt-in
(for example a fixed authenticated clock/cancellation mechanism, selected only
after the native evidence and published cross-process clock contracts). Preserve
raw receipts; do not change limits, relabel earlier receipts or promote private
clock-helper tests to actual cross-process/provider proof.
