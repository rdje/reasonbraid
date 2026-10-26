---
answers:
  - What supports monitored workers on macOS 27.0.1 arm64?
  - Can an untested macOS patch inherit resource-counter qualification?
  - Does current-host calibration qualify VM or provider workloads?
---
# Exact macOS patch monitored calibration

Owner: PEER-COLLAB.4.3.2.2.2.3.3.4.1; REASONBRAID-REPAIR-0813.

Clean1be30824/c46759 precedes selection. R0812 configured readiness8c1c68
failed because exact27.0 support correctly refused actual27.0.1, before key or
dispatch (dd3597/d65e2a). The policy was kept unchanged during calibration.

Public native probe af6e8e exit=0/full records actual27.0.1,53samples,125/3 Mach
timebase, observed CPU0.404743834s versus worker process0.404258s and independent
rusage0.404247s. Living footprint rises67240008B against67108864B touched.
The original child exits0 and is reaped, no refusal/stderr/provider/VM. Receipt:
target/harness-gateway-probes/process-metrics/4fe03346b2914630821a72a9f017ee8e.

Candidate native probe9a5f6e exit=0/full runs all8 existing cases with only an
exact27.0.1 admission seam patched within that diagnostic. Raw public metrics,
owned child/cleanup, limits and judgments remain intact; production admission is
false before and after. Positive/CPU/footprint/deadline/cancel/unknown-metric/
output/nonzero outcomes all match, direct children reaped/group signals confirmed.
CPU guard observes0.203807958s against0.2s; footprint89768512B against50331648B.
Deadline/cancel TERM-ignore children exit-9. Metric refusal has no fabricated
observation. Output observes129B against128 retained cap. Work receipt:
target/harness-gateway-probes/monitored-worker/31cfd5cf8fd64e23aaef7e9eaaa1b638.
Its candidate-host.json explicitly distinguishes actual27.0.1 from the original
probe's hardcoded27.0 schema label. That label never qualifies another host.

Only after these actual results, harness_monitored_worker adds exact profiles
for27.0 and27.0.1 on Darwin/arm64. host_profile publishes the actual admitted
profile or None; unsupported patch/platform/architecture still refuse. The
monitored probe now writes that exact label and accepts only these explicit
historical/current profiles, refusing malformed/nonstring or unsupported labels.
No version-prefix or OS-family widening is allowed without new native proof.

Focused fb83bf exit=0/full: python3 -B -m unittest discover -s scripts/tests -p
test_harness_monitored_worker.py;9tests/0fail,0.918s. Includes exact old/current/
unsupported platform controls, historical/current receipt validation and malformed
labels, forged outcomes, actual synthetic child cleanup/output/deadline/cancel
with synthetic metrics, and retained CleanupPending owner. This does not create
whole-tree or hard-cap qualification. a49ada exit=0/full actual guard retry: cargo test -p reasonbraid-node --test
worker_delivery bound_host_fixture_process --locked -- --include-ignored
--nocapture;2pass/0fail/0ignored/16filtered,35.67s compile/0.29s test, zero
warnings. No source changed after launch. Native process/check/result retained
at target/host_fixture_process_2026-10-26/run-3. The actual fixed worker sends
original readiness, parent EOF/reap exits0, private files stay exact, original
hold/facts/events/local root stay unchanged; missing-profile and prestart refusal
also pass. Synthetic profile/key/body/CA only; public runtime queries are actual,
no provider POST or dispatch API is used. This completes selected configured
preparation/origin, not fresh policy/grant/model execution or broad native faults.

Other native diagnostics retain historical hardcoded27.0 labels. P1 sibling
PEER-COLLAB.4.3.2.2.2.3.3.4.2 owns truthful publication/validation before their
use or current-host claims, including38.3. Current counter/monitored calibration
qualifies no unrun guest/VM/image/TLS/model/provider/PG/server workload. Full CI,
fresh Rustdoc, old binary replay and broad fault qualification remain later.

Book pages9f9a23/buildd10c37 and labelled cached API07e11b exit=0, sequential.
README objective/layout/standard commands, Rust8/Python7/SDK1/server8/7/journal10
and macro statuses unchanged; no generic lesson or live grant route promoted.

## Hook diagnostic limit retained

Commit retryc0be70 exits1 but displays a passing SCRIPT-CONTROLS rerun. Read-only
8a140f/fbfca8 show the project wrapper discards the first failing output, executes
again for diagnostics, then exits1 regardless of that rerun. P1 owner
PEER-COLLAB.4.3.2.2.2.3.3.4.3 must retain the actual first result and identify any
captured intermittent failure before full checkpoint or on another recurrence.
Captured direct6a5400 exit=0/full passes all14 requested modules and retains
check.log/result.json in target/host_patch_controls_2026-10-26. This does not
recover or explain the discarded first failure; no specific flaky module or
production defect is inferred. Gates/tests are unchanged.
