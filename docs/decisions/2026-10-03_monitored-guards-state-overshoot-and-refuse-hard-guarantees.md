---
answers:
  - What preparation resource supervision is qualified on the current native host?
  - How do sampled guards report overshoot and unknown resource dimensions?
  - What happens when hard caps, whole-tree metering or cleanup guarantees are unavailable?
---
# Monitored guards state overshoot and refuse hard guarantees

- **Type:** `implementation + qualification`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.1.2.2.2`, REPAIR-0686.
- **Status:** explicit monitored trusted-worker candidate qualified locally; no launch.

## Contract and pre-child refusal

DOC-0270 refused equating native resource setters with enforcement. DOC-0271
calibrated public direct-child CPU/current footprint, and REPAIR-0685 retained
leader identity through final group signals. The replacement is an explicitly
selected monitored guard, not a hard OS ceiling. This implements truthful
capability/refusal before streaming preparation; it enables no production node.

`scripts/harness_monitored_worker.py` accepts mandatory strength `monitored` and
scope `trusted-direct-process`, finite CPU/footprint/deadline/interval/output
bounds and a caller-owned protected working directory. The trusted host supplies
fixed preparation worker arguments; this is not an arbitrary model-selected
command or credentialed inference runner. Hard strength, whole-tree scope,
unsupported host/API/ownership observer, invalid/expired limits, precancellation
or changed working-directory binding refuse before any child. Public metric API
loading now occurs before child creation. Private working/HOME/TMP derive from
the repository and only PATH/LANG/HOME/TMPDIR are supplied, never parent secrets.

This candidate admits only the measured Darwin27.0/arm64 host. Changed OS,
Linux/Intel/Windows and other unqualified hosts refuse, rather than inheriting a
Darwin result. Native OS/Python libraries are necessary read-only external
inputs; all writable evidence stays on the repository volume. The descriptor
checks/path binding do not protect against an authorized host owner replacing
files between calls; OS/toolchain/host administrators remain trusted.

Limits admission: CPU0.05–30 seconds, footprint16KiB–512MiB, remaining absolute
deadline at most60 seconds, sample interval0.01–0.05 seconds, combined retained
output1–16KiB for monitored_command, bounded arguments. These are accepted configuration ranges, not
hard scheduler/OS resource guarantees. No higher authority or node budget is
created by them. A caller requiring an unavailable hard resource bound receives
a refusal, not an implicit fallback to monitoring.

## Observation and truthful receipt

The parent samples public Mach-converted CPU/current footprint while the exact
owned PID remains unreaped, using stable start identity and monotone counters.
It checks cancellation/deadline during pipe handling and after metric calls;
normal completion requires pipe EOF and unreaped exit observation, with a final
CPU sample before signals/reaping. Closing pipes early cannot report completion.
CPU includes worker startup and is cumulative own-process usage. Known process
completion can carry final CPU; interrupted/unknown outcomes carry observed
lower bounds and final_cpu_observed false. No stopped-run total CPU settlement
is inferred: work between the last sample and termination remains unobserved.

Receipts name monitored strength, count/start token, maximum observed footprint,
maximum sample gap/query span and observed CPU/footprint overshoot. Lifetime peak
memory and process-tree CPU/memory are null/unknown, never zero. Footprint spikes
between samples may be missed. Native calls, scheduler latency and initial OS
process creation are not hard realtime bounds. A wall-time stop is followed by
bounded TERM/grace/KILL/direct-child cleanup, so receipt elapsed time can exceed
the execution deadline; this is reported rather than hidden.

Combined pipes are capped before retaining bytes. The one-byte oversize witness
is counted in output_observed_bytes separately from output_retained_bytes;
output_complete false means undrained bytes remain unknown. No partial output
is relabelled a complete byte charge. Observation/IO/ownership uncertainty yields
observation_unknown and refusal, rather than guessed CPU or zero usage. Raw
stdout/stderr from these fixed synthetic workers remain private local evidence,
never a provider/model response or a diagnostic from credentialed inference.

All group signals precede reaping. An uncertain group confirmation refuses.
If direct reaping remains unconfirmed, CleanupPending retains the actual child
handle and receipt for its caller to finish; normal return cannot strand that
ownership. The control recovers/consumes the real retained handle before ending.
Group signalling is not a claim that hostile descendants cannot escape it.

## Actual finite controls and falsification

`scripts/probe_harness_monitored_worker.py` runs eight fresh finite trusted
children: positive completion, CPU/footprint guard, deadline/cancel, deliberately
injected missing observation, output overflow and nonzero child exit. Admission
markers prove the CPU/allocation/TERM-ignore control bodies were reached. The
missing-metric case injects a missing sensor; it is not claimed as an actual OS
API failure. Unsupported hard/tree requests are intercepted and start zero
children. No VM, real provider, key or foreign Git write occurs.

Final native receipt: `target/peer_harness_monitored_worker_native_qualified.json`;
private producer:
`target/harness-gateway-probes/monitored-worker/c6afa9b8f6b940a1ba987c7810e8c852/receipt.json`.

| Control | Final actual observation |
| --- | --- |
| Positive | exit0, final CPU observed, all output complete |
| CPU threshold0.2 seconds | observed0.218550958 seconds; overshoot0.018550958; TERM exit-15 |
| Footprint threshold50,331,648 bytes | observed92,521,024 bytes; overshoot42,189,376; TERM exit-15 |
| Deadline and cancellation | TERM-ignore marker reached, KILL exit-9, child reaped |
| Injected missing metric | zero samples, usage/footprint unknown, child reaped |
| Combined output ceiling128 bytes | overflow witnessed at129, capped retention, child reaped |
| Failed worker | actual exit9, classified child_failed |

Largest observed gap across final rows: about0.022056 seconds for a requested
0.02-second interval. This is one local measurement, not a latency guarantee.
All eight actual direct results are consumed, group signals confirmed, strict
judge/CLI rc0. Earlier narrower/untagged diagnostic receipts remain retained.
The CPU/allocation overshoot is affirmative evidence of why monitoring cannot
fulfil an unqualified hard budget promise; the preflight rejects that promise.

Eight new portable controls plus six metric and six cleanup controls pass:
20 tests, zero fail/skip. They cover all pre-child refusals, typed/forged native
judge outcomes, actual bounded pipes/nonzero exits, fake-sensor denials, actual
TERM-ignore deadline/cancel escalation, and retained-handle cleanup recovery.
The simulated backend exercises control logic without claiming Linux counters.
`target/peer_harness_monitored_worker_controls_final.log`. Independent native
metric calibration still qualifies after API preloading:
`target/peer_harness_monitored_worker_metric_regression.json`, child exit0/reaped.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_monitored_worker.py
```

## Next owner and scope

`.4.3.2.2.2.1.3.2` owns streaming prepared images with explicit byte/member/storage
bounds, an explicitly selected monitored preparation guard and unavailable hard
bound refusal; never read whole public archives/packages into host memory.
`.1.3.3` then owns actual prepared guest regression/cancel/retention. Production
credential/spend/lifecycle/adapter/action/selection/mailbox/live prerequisites
remain open. No Rust/node path, security/release gate or overall status changes.

## 2026-10-04 — Private streamed-file sibling

REPAIR-0693 adds monitored_file_command to the same owned control loop. Its
held pinned stdin/private empty Writer are trusted caller inputs; stdout is
streamed into the file reservation, with limits.output_bytes applying to stderr
only. Ordinary monitored_command keeps the combined in-memory policy above.
Known file bytes, observed refused witnesses and null child-input byte totals
remain distinct. Thirteen new/157 controls and eight actual native guard regressions
pass; nine actual ISO reader results qualify the copy boundary, not image/launch.
The follow-on record is docs/decisions/2026-10-04_public-readers-stream-into-private-reserved-files.md.


## 2026-10-28 — Original cleanup causes stay with uncertain custody

R0912 retains actual observation/output/cleanup exceptions in the original
CleanupPending.errors tuple while child reaping remains unconfirmed. Causes are
private diagnostics, not receipt JSON or work/accounting authority. After direct
reaping, uncertain cleanup raises its original cause or BaseExceptionGroup;
there is no new pending handle or post-reap retry. Ordinary receipts with
confirmed cleanup keep their existing contract. This repairs lost causes without
changing signal/wait order or monitored strength. Focused evidence and remaining
coupled native owner: docs/tasks/PEER-COLLAB.md,5.5.1–.3 under4.3.2.2.2.4.4.

## 2026-11-02 — Private handled causes may outlive ordinary receipt return

R1185 / PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.1 adds an internal optional empty
_errors list to the fixed engine, retaining actual handled observation/output/
cleanup/late identity exceptions for the original caller. Invalid/nonempty
collections refuse before launch and no prior causes are cleared. Default public
receipt/exception/signal/wait behavior from R0912 remains unchanged, including
ordinary uncertain receipts after confirmed cleanup. Raised preflight errors
still propagate directly; copied collections create no original once-use or
work/accounting authority. Actual mailbox execution needs retained private first
causes, not exception strings or guest receipt fields. Focused real-child controls
and the precise narrow scope are recorded in the owning leaf; full qualification
and actual mailbox runtime integration remain separate.


## 2026-11-02 — Private final spawn boundary and frozen capture

R1186 / PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.2.1 adds optional private final
before-spawn and bounded capture seams. Original fixed mailbox checks run after
metric/work preflight waits. The fresh capture list retains raw bounded prefix
and first receipt even when pending or already-reaped cleanup raises. Public
default receipts, cleanup ownership and signal/wait order remain unchanged.
Neither callback/capture DATA nor an empty collector establishes once-use, outer
join, permission or accounting authority. Actual mailbox ownership supplies its
own claim, first cuts, original scopes and synchronous pending cleanup. Focused
native-child controls pass; physical mailbox QEMU/CLI measurement remains next.
