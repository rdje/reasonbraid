# November 5 fixed-startup inheritance diagnosis

Owner: PEER-COLLAB.4.4.13.4.2.2.2.2.1.1 / REASONBRAID-REPAIR-1215.
These are diagnostic sources, never a production launcher or qualification shim.

Clean d6057598 stops at checkpoint02: worker_delivery reports an unexpected EOF
while launching the original managed broker. The fixed child discards its error
text in that path. The original retained fixture has only its database.

The exact full-workspace test executable also fails outside Cargo in the second
concurrent repetition, in another original broker case. A package-only exact
case passes, which does not establish a fix. Public Cargo feature trees show
json-only reqwest for the package and native-root TLS in the workspace union.
TLS-client construction is a candidate producer, not a captured opening stack.
No private dependency implementation or submodule source was inspected.

## Actual observation and limits

The diagnostic host-PATH wrapper executes the unchanged fixed sources through
the installed Python and records exceptions from their original functions.
It changes the interpreter launch and timing, so its successes are not native
qualification. Every actual test-bank failure remains a failure in its receipt.

The original fixed-stdio predicate refuses a descriptor above the three fixed
stdio slots. Four captured refusals have a read-only regular file with flags0
(no close-on-exec), device16777234/inode1152921500312220812. F_GETPATH identifies
macOS's system trust-settings plist. Only OS descriptor metadata and its native
path were inspected; no file contents or credentials were read. This necessary
external, read-only OS observation identifies the failure and introduces no
project data or build dependency on another volume.

The inherited file causes the existing fail-closed predicate to refuse. Broker
startup then closes before the Node's clock preface, producing UnexpectedEof.
Raw helper failures already report the original inherited-descriptor refusal.
The native launch repair remains owned by sibling leaf1.2; no production fix,
complete checkpoint, Linux result, provider call or adapter opt-in is claimed.

## Reproduce carefully

Use a retained executable from the actual full-workspace build graph. The
original measured one is:
`target/cargo-build/debug/deps/worker_delivery-daa8fa51fe81f1da`.
Do not substitute a package-only build and label its result the same graph.
Run through the project environment, preserve each actual exit and full output,
and stop a bounded repetition at its first failure:

```bash
python3 -B scripts/project_env.py \
  target/cargo-build/debug/deps/worker_delivery-daa8fa51fe81f1da --nocapture
```

For diagnostic capture only, prepend the owned wrapper after entering the
project environment. The PATH is derived from the current root at runtime:

```bash
python3 -B scripts/project_env.py env \
  PATH="$PWD/docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/startup-trace-bin:$PATH" \
  target/cargo-build/debug/deps/worker_delivery-daa8fa51fe81f1da --nocapture
```

The wrapper strips its own leading PATH entry before finding installed Python.
Only argument-free fixed harness script launches are observed; other invocations
exec installed Python with their original arguments. The trace appends beneath
`target/ci-repair_2026-11-05/`. Preserve each reproduction's own receipts and
freeze a copy of the append log before binding its hash. The recorded frozen
copy below is never opened by the probe. AST-equivalent formatting retains the
executed probe semantics; the copied-location selected case also passes.

The queued-rights pipe probe tests an earlier hypothesis only. Its actual
native result is EAGAIN before and after adoption, then the expected byte and
EOF: queued pipe rights do not explain this failure on the observed host.
Its result must not be relabeled as production startup qualification.

## Retained evidence

All paths below are under `target/ci-repair_2026-11-05/`:

- `checkpoint-d6057598-review.json`: complete two-step stopped checkpoint review.
- `guest-control-loan-original-bank-results.json`: original graph0 then101.
- `guest-control-startup-trace-bank-results.json`: diagnostic0/0/0/101.
- `guest-control-fd-trace-bank-results.json`: diagnostic0/101, original refusals.
- `guest-control-path-trace-bank-results.json`: diagnostic0/0/101, native path.
- `broker-startup-trace-frozen.jsonl`: 40,572bytes/335events; SHA256
  237f5071f438b97724c8c3a18d112f5e5ba84febc900d3899aa7408fb26f643d.
- `startup-trace-durable-source-check.log`: selected case1passed/0failed/
  163filtered,0.65s; diagnostic execution only.
- `queued-writer-k1s4saf4/result.json`: refuted kernel-only hypothesis.


## Serial malformed-flags timeout diagnosis

R1220 owns diagnostic sources under
PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.1.1. Clean d2074a87 stops in the full Python
bank when the serial worker's original `python -B` malformed-flags child exceeds
its five-second communication timeout. Twelve direct original invocations and
the original three-test module subsequently pass. This does not reproduce or
resolve the failure; no scheduling/import cause is established.

`startup_refusal_probe.py` observes only the parent side of the original selected
refusal method. Child program, arguments, input, environment and stdio remain
those of the test. At two seconds it may sample the still-owned, unreaped child
with the installed read-only macOS `sample` tool; the sampler has its own
1.5-second timeout and consumed wait. The original five-second communication cut
still starts after Popen returns. Timeout kills and waits for the original child
and propagates the error. This is not a bound on OS process creation, hostile
descendants, or production scheduling. Sampling changes timing: success here is
diagnostic only, never qualification, a fixed timeout, or permission to push.
Only native stack metadata of the owned child is observed, not credential data.

```bash
python3 -B scripts/project_env.py python3 -B \
  docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/startup_refusal_probe.py --self-control
python3 -B scripts/project_env.py python3 -B \
  docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/startup_refusal_probe.py --bank
```

Self-control samples a deliberate sleeping child, preserves the five-second
error, consumes its killed wait, then requires the unchanged malformed-flags
child's exit2 and empty streams. Actual final native control exits0, prints
`probes: 2 pass / 0 fail`, records5.0036s/-9 and0.1908s/2, sampler0.
Evidence: `target/ci-repair_2026-11-05/serial-startup-timeout/capture-kpb4p49i/`;
its `children.json` and actual native stack are retained. The earlier controlled
sample also resolves Python `time_sleep` → native `nanosleep`.

The bank discovers the same full Python controls and temporarily observes only
`SerialBrokerWorkerControls.test_fixed_flags_args_and_wrong_null_roles_refuse`.
Every other subprocess method delegates unchanged; the selected method retains
all original return-code/output assertions. Unique `capture-*` directories hold
`children.json`, any `child-N.sample.txt`, and the final `bank.json`. Consume all
actual statuses and children before another run. Sibling1.2 owns the original
full-context cause and verified repair; it remains P1 before another checkpoint.

The isolated adapter wiring check limits discovery to the original three-test
serial-worker module:3 tests pass in1.232s, observed children2/2/1 with empty
streams and no sampler/timeout. Evidence `capture-4dtm7xnb` has `tests: 3`;
it is explicitly not a full discovery run. The director requests a pause at
this committed handoff, before activating the full-context capture leaf.

## Resumed negative capture and original-prefix follow-up

R1222 resumes PNT and closes only observation child1 under
PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.1.2. Native full discovery53131 exits0:
all1,158 tests pass in218.364s; original selected children return2/2/1 with
empty streams in0.1427–0.1465s. No sample/timeout occurs. A bounded native36197
repetition consumes200 exact original Python-B children, all exit2/empty streams,
0.1377–0.1528s each. Evidence beneath the serial-startup-timeout root above:
`capture-pqhcpf99`, `capture-a61s6uoj`, `full-context-1222.log`,
`repeated-original-1222.log` and `review-1222.json`. These are diagnostic successes;
the original five-second failure remains unattributed and no fix is claimed.
The previously requested pause is explicitly resumed by the director.

The repetition uses the committed Probe with the original failing command:

```python
probe = Probe()
for number in range(200):
    result = probe.run(
        [sys.executable, '-B', str(ROOT/'scripts/harness_serial_broker_worker.py')],
        cwd=ROOT, input=b'not bootstrap', capture_output=True, timeout=5)
    assert result.returncode == 2 and result.stdout == result.stderr == b''
```

The next owned diagnostic restores the known original preceding build/Rust
sequence before the parent-observed bank. Use a clean committed revision and
one owned run at a time. The existing driver retains each native status/full log,
stops at a failure and keeps the original unset-DATABASE_URL rule for02-check.
Its three-step success means only this diagnostic prefix completed; **it is never
the complete eight-step checkpoint**, and cannot authorize push. The observer
still changes timing. No cache deletion or wider host intervention is authorized.

```bash
python3 -B scripts/project_env.py python3 -B - <<'PY'
import json
from pathlib import Path
import sys
import tempfile
sys.path.insert(0, str(Path('scripts').resolve()))
from run_checkpoint import ROOT, STEPS, Step, run
base = ROOT/'target/ci-repair_2026-11-05/serial-startup-timeout'
base.mkdir(parents=True, exist_ok=True)
owned = Path(tempfile.mkdtemp(dir=base, prefix='diagnostic-prefix-'))
(owned/'scope.json').write_text(json.dumps({
    'scope': 'diagnostic original build/Rust prefix plus observed Python bank',
    'full_checkpoint': False, 'fix_or_push_authority': False,
}, indent=2)+'\n')
steps = (*STEPS[:2], Step('03-python-diagnostic', (
    'python3', '-B', 'scripts/project_env.py', 'python3', '-B',
    'docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/startup_refusal_probe.py',
    '--bank')))
result = run(steps, cwd=ROOT, runs=owned, start=None, allow_dirty=False)
print('DIAGNOSTIC ONLY: original prefix; no full checkpoint or fix claim', flush=True)
raise SystemExit(result)
PY
```


R1223 consumes that original-prefix diagnostic on clean 19002366. All three
steps complete without a stalled child; no sample is triggered. Exact native
outcomes and limits are in its owning task leaf. Receipts/full logs/scope:
`target/ci-repair_2026-11-05/serial-startup-timeout/diagnostic-prefix-cen6flrc/20261105T143034Z-19002366-yzzx2bpi`;
child/bank receipts: `capture-v5_wqcpt` beneath the same serial-startup-timeout
root, with `review-1223.json` alongside it. The original timeout cause is still
unknown. PNT stops at that owned P1 blocker; a recurrence and its attributable
stack are needed before selecting a causal repair. No product fix or complete
checkpoint/publication is claimed. The prefix used CARGO_BUILD_JOBS=2; native
parent ancestry and unrecorded host state are not reconstructed from the prior
failed run.

## Native capture prerequisites and RAM hold

R1224 attempts a bounded three-bank capture, stopping after the first actual
failure. Its first bank runs inside the execution sandbox and exits1:
1,155 tests, 126 failures, 135 errors. This is a failed diagnostic environment,
not a native product result. Tracebacks show denied localhost binds, held
`/dev/fd` opens and Git object writes. Secondary child exit120/early-EOF and
cleanup failures remain included in the failed log; their native full-bank
outcomes are still due. Do not clear those outcomes from small positive controls.
The selected original refusal method passes, with children 2/2/1, empty streams,
0.1443–0.1515 s and no sample/timeout. Evidence beneath the serial-startup-timeout
root: `bounded-banks-1224-iry7uzmb/scope.json`, its complete `bank-1.log`,
`capture-8jan1vyv/{bank,children}.json` and `review-1224-sandbox.json`.

Use a native host context that can perform the bank's existing localhost,
owned-process inspection, held-descriptor and project Git operations. Do not
change production guards or skip controls to make the sandbox pass. The native
small original worker module passes 3 tests in 1.455 s. Native loopback bind and
held-FD reopen controls pass. The native sampler self-control exits 0 with two
passing probes: controlled 5.0045 s/-9 timeout and sampler 0, followed by original
exit 2/empty streams in 0.1839 s. Its actual stack and child receipt are retained
in `capture-rokeee6s`. These establish diagnostic visibility at that scope,
not a full native bank, original timeout cause or product repair.

Before another full bank, obtain the requested 15-minute quiet window and verify
stable host headroom with native `top -l 1 -n 0`. At 2026-11-05T15:01:10Z it
reports 23 GiB used/88 MiB unused on this 24 GiB host. The bank is finished; no
further memory-intensive job starts. The director's RAM policy requires quiet
window confirmation and a fresh check at or below 80% before this resumed diagnostic.
Monitor during the run and reduce/stop only owned work at the stated 86%/90%
thresholds. At the R1224 handoff confirmation is still pending; elapsed time
is not consent. R1225's resumed outcome below supersedes that pending state.

After those prerequisites, the following uses the existing receipt driver to
bound capture to three serial banks and stop at its first failure. A clean
revision is required by this invocation. Its scope file explicitly refuses
full-checkpoint/fix/publication authority; the driver's generic success banner
does not change that. Read every native status, full log and child receipt.

```bash
python3 -B scripts/project_env.py python3 -B - <<'PY'
import json
from pathlib import Path
import sys
import tempfile
sys.path.insert(0, str(Path('scripts').resolve()))
from run_checkpoint import ROOT, Step, run
base = ROOT/'target/ci-repair_2026-11-05/serial-startup-timeout'
base.mkdir(parents=True, exist_ok=True)
owned = Path(tempfile.mkdtemp(dir=base, prefix='native-bounded-banks-'))
(owned/'scope.json').write_text(json.dumps({
    'scope': 'at most three serial native observed original Python banks',
    'full_checkpoint': False, 'fix_or_push_authority': False,
}, indent=2)+'\n')
command = ('python3', '-B', 'scripts/project_env.py', 'python3', '-B',
    'docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/startup_refusal_probe.py',
    '--bank')
steps = tuple(Step(f'{n:02}-python-diagnostic', command) for n in range(1, 4))
raise SystemExit(run(steps, cwd=ROOT, runs=owned, start=None, allow_dirty=False))
PY
```

Owner `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.1.2.3.3` consumes that native
capture and every actual new failure. Sibling3.2 retains original causal repair;
neither a sandbox refusal nor instrumented success qualifies that repair.

## Confirmed window, native RAM stop and untraced runtime error

R1225 accepts the director's report that most other projects stopped as quiet
window confirmation. Initial native samples show 18 GiB used, with 5475 MiB and
5732 MiB unused. The existing sampler self-control passes both probes; actual
controlled stack and child receipts are in `capture-ou1_n8ln`.

The bounded native driver starts on clean b3c9a0e3. During its first bank,
memory rises through 19 GiB/4946 MiB unused, 20 GiB/3942 MiB unused, then
22 GiB/1368 MiB unused at 2026-11-05T17:18:34Z, above the RAM policy hard ceiling.
The owned driver is stopped immediately after that measurement is consumed.
Its native receipt is rc=-2/155.0s; outer driver exits1 and starts no second
bank. Native process census reports `handoff: OK`. The director is told the
quiet window is no longer needed. No other project's process is stopped.
The cause of total host memory growth is not established.

Before interruption the actual bank reports ERROR in
`RuntimeDependencyControls.test_timeout_and_midflight_cancel_kill_and_reap_term_ignoring_child`.
Its deferred traceback has not printed before SIGINT; the probe's final
`bank.json` is not written. The selected malformed-flags method is not reached.
One isolated native execution of that exact runtime test passes in 0.722s,
which neither explains nor clears the original ERROR. Preserve both outcomes.

Evidence beneath the serial-startup-timeout root:
`native-bounded-banks-u_a1rhqo/20261105T171612Z-b3c9a0e3-lukkgg6a/` has complete
bank output, native receipts and stopped summary. Its parent has `scope.json`,
`review-1225.json`, memory snapshots and `runtime-focused-1225.log`.
Interrupted probe directory `capture-t_vx47oo` is empty, not a success receipt.

The next small leaf, `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.1.2.3.3.2.1`,
owns immediate failure/error/subtest trace persistence and controlled interrupted
runner checks. Its sibling2 owns original runtime cause/repair. Full native
bank follow-up stays separately owned and needs stable safe headroom; the
original malformed-flags cause is still unproved. No bank/checkpoint pass,
production repair, release rehearsal or publication is claimed.

## Immediate failure receipts

R1226's parent-only result recorder writes `failures.jsonl` before reporting
each original failure, error, failed/errored subtest or unexpected success.
Every entry carries its kind, full test identity and original formatted
traceback; unexpected success has no exception and records a null traceback.
Each append is flushed and fsynced before the original unittest result method
returns. A receipt-write error propagates with the original exception context.
Expected failures, skips and passing subtests keep their original verdicts.

The completed `bank.json` also reports actual unexpected-success,
expected-failure and skip counts. An interrupted bank still has no final
`bank.json`; earlier failure receipts remain readable. Do not classify a
partial journal or isolated control as a complete native bank or causal repair.
The added parent I/O changes diagnostic timing; production children, five-second
cut, assertions and cleanup are unchanged.

Portable controls use the actual diagnostic bank with a controlled unittest
suite, without native sampling or production calls. They check original verdict
classification per named case, persistence before a later KeyboardInterrupt,
and failed receipt writes preserving the original error and refusing a final
result. Run them through the normal Python control-bank entry point:

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_startup_refusal_probe.py -v
```

The old recorder fails all three controls (missing receipt, evidence absent
before interruption, no write failure). The final result passes all three;
`result-controls-1226-red.log` and `result-controls-1226-bank-final.log` under the
serial-startup-timeout root retain those actual outputs. `sampler-1226.log` and
`capture-s1x6f1ub` retain the separately passing native two-probe sampler control.
Those controls do not reproduce either original native error. Next ownership
is the automatic RAM-stop leaf before more full-bank capture; exact frontier
and cause/repair leaves are in `MEMORY.md` and the task tree.

## Automatic RAM stopping before more native capture

R1227 adds `scripts/guard_startup_diagnostic.py` for this diagnostic bank only.
Use a native host context on a clean revision:

```bash
python3 -B scripts/project_env.py python3 -B scripts/guard_startup_diagnostic.py --banks 3
```

Choose one to three banks. R1235 uses three preflight observations and the
above90-and-increasing rule documented below; the earlier80% hold is superseded. The original R1227 version read `sysctl hw.memsize` and top's
unused-memory display, subtracting a rounding step. R1231 supersedes that
cache-inclusive definition; the current meminfo/pressure contract and correction
are below. Missing, malformed or impossible readings still refuse. Query failures
retain actual output/status, and a query timeout consumes its own subprocess.

During a bank, one-second pauses separate observations; each OS query has its
own two-second communication timeout. Three consecutive above90% and increasing
readings stop only the held, unreaped session leader's group through the existing
owned-group kill/reap API, without a cooperative grace. There is no fixed86% or
pressure-flag-only stop. Observation failure/interruption retains the existing
cooperative grace of at most0.5s before final kill/reap.
Unavailable measurements and user interruption also stop the owned group.
Cleanup uncertainty never becomes success, even after later consumption. No
other project's PID or group is selected. This does not confine escaped hostile
descendants or bound OS process creation/cleanup latency; the native handoff
census remains required.

Unique `ram-guarded-*` directories under the serial-startup-timeout root hold
the revision/scope, per-bank `events.jsonl` with actual memory observations,
`bank.log`, and `receipt.json` with the original child status and stop reason.
Unsafe preflight records `unsafe_before_start` with no PID and null child exit.
Every nonzero bank, unsafe observation or unconfirmed outcome stops the batch.
The original probe still owns its `capture-*` failure/sample/child receipts.
Guarded diagnosis changes timing/session ancestry and is never a complete
checkpoint, original-cause repair or publication authority.

At R1227, nine focused controls passed in 1.830s, using synthetic readings and real tiny
children. They cover raw/rounded/impossible metrics, thresholds, native-query
failure details, no launch on unsafe/unknown preflight, actual nonzero status,
SIGINT/TERM-ignoring children at 86%/90%, missing readings/interruption and
cleanup interruption without a false success. An intermediate rounding control
caught acceptance of raw unused memory above physical capacity; raw bounds are
now checked before the rounding allowance. Run these controls with:

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_guard_startup_diagnostic.py -v
```

Actual output: `ram-controls-1227-final.log`. The native shadow input is
`ram-native-1227.json`, with conservative re-derivation in
`ram-native-1227-reviewed.json`. The old non-free metric classified that input
above90%, with `safe_to_start` false; it does not prove cache-excluding RAM use. The metadata-only shadow invokes no bank and makes no
native bank-pass claim. Fresh
guarded capture is separately owned by the current frontier.

## Three guarded native banks, no attributable recurrence

R1228 runs one bank, then the remaining two, on clean c7f2152e. Each completes
with original child exit0 and all 1,170 tests passing: no failures, errors,
unexpected successes, expected failures or skips. The two original named
methods each report `ok` in every log. Refusal children return 2/2/1 with empty
streams and 0.1325–0.1393s durations, with no timeout or sample. No failure
journal is created in these successful banks.

The first log reports 208.312s of tests; the next two report 210.290s and
210.219s. Observed conservative host-memory use ranges from 65.96% to 80.96%
across the three runs. No RAM stop is needed, all direct child/group cleanup
returns confirmed, and native process census reports `handoff: OK`.
These are diagnostic repetitions on the current graph, which now includes
the new result/RAM controls. They do not establish either original failure's
cause or a complete eight-step checkpoint. Both P1 causes remain owned; no
guessed repair, timeout change or publication waiver follows from success.

Evidence beneath the serial-startup-timeout root:

- `ram-guarded-uk7jstht/`: first scope, bank-1 log/events/receipt and review.json.
- `ram-guarded-vqw4s4du/`: next scope, bank-1/bank-2 logs/events/receipts and review.json.
- `capture-lj2_opd6`, `capture-51txchnr`, `capture-lpn1pbbn`: original child/bank receipts.

The byte-unit interpretation is also checked against the installed OS's public
formatter using the flags in Apple's published
[top formatter](https://github.com/apple-oss-distributions/top/blob/main/uinteger.c).
Actual outputs are 1,000,000 bytes→977K, 1,048,576→1024K and
1,073,741,824→1024M, consistent with binary scaling. The necessary read-only
OS-library metadata check is reproducible below; no external repository is
written and no project build depends on its source. Its dated receipt is
`native-top-units-1228.json` under the same evidence root.

```bash
python3 -B scripts/project_env.py python3 -B - <<'PY'
import ctypes
function = ctypes.CDLL('/usr/lib/libutil.dylib').humanize_number
function.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_int64,
                     ctypes.c_char_p, ctypes.c_int, ctypes.c_int]
function.restype = ctypes.c_int
for amount in (1000000, 1048576, 1073741824):
    output = ctypes.create_string_buffer(6)
    status = function(output, len(output), amount, b'', 32, 2 | 4)
    print(amount, status, output.value.decode())
PY
```

Original runtime ERROR repair remains
`PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.1.2.3.3.2.2`; malformed-flags cause/repair
remains `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.1.2.3.2`. Their trigger is an
attributable original failure or distinguishing new context, not another blind
passing repetition. All capture tools remain committed and ready; PNT stops
at those real failing-test blockers, with other work not exhausted.


## Evidence boundary and checkpoint-order decision

R1229 reviews the original retained outputs at clean `4b6ee78d`. The
malformed-flags checkpoint log retains the original `TimeoutExpired` from
`subprocess.communicate`, but no child stack. The interrupted native bank
retains the runtime method's `ERROR` marker, but no exception traceback.
The later successful banks cannot recover either missing observation. The
README and claim-policy source comparisons match their adopted bodies, and
the containment guide matches the adoption record's SHA-256. Cleanup is
still within its daily interval. No new bank or product change is made.

The current cause-before-checkpoint order remains binding. The concrete
request to the director is permission to run one NEW complete clean eight-step
checkpoint while retaining both original P1 cause leaves as open. Use the
normal checkpoint commands, no skips/resume/dirty override, consume every
native status and full log, enforce the host RAM thresholds on owned work,
and own any new failure. A successful run would establish only that run's
result; it would not establish a causal fix, close either original defect,
waive the cause-before-publication requirement or authorize publication.

This is a proposed diagnostic-order change, not an adopted policy. Until the
director answers, no additional bank/checkpoint starts. Original causal repair
owners and their attributable-evidence triggers remain unchanged. The native
handoff census succeeds; the normal commit and final census must also finish
before the decision handoff.


## Authorized complete checkpoint retry

The director's subsequent November 5 "Try again" accepts the preceding R1229
proposal for one NEW complete clean eight-step checkpoint with both original
cause leaves open. It changes diagnostic order only, with no causal fix,
defect closure or publication waiver. R1230 owns preparation; execution is
PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.

Native headroom reads at 19:23:40Z and 19:23:42Z show conservative used memory
82.97% and 83.75%, using the existing `native_memory` parser (4187M and 3994M
native unused, less its rounding allowance). No checkpoint starts. A quiet
window is requested from confirmation for up to 90 minutes, with at least 5 GiB
unused and stable use at or below 80%; elapsed time is not confirmation.
Release the window when the run completes or stops. Cleanup is still current.

After the preparation and guard-repair commits, use the existing guard with
the unchanged checkpoint entrypoint. The director authorizes immediate start
and supersedes earlier RAM holds. R1235 performs three preflight observations,
then monitors a rolling three-sample window. Three consecutive readings strictly
above90%, each increasing, refuse launch or promptly stop the held checkpoint
group; spikes, flat/falling readings and pressure flags alone do not. It does not confine independent nested
sessions or escaped descendants. Review the native process census and consume
any newly owned retained PostgreSQL/browser/test cleanup before handoff; a
stopped/uncertain run is not a checkpoint pass. No other project's jobs change.
The guard's outer `diagnostic only` receipt does not replace or promote the
checkpoint's own eight command receipts and full logs.

```bash
CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
python3 -B scripts/project_env.py python3 -B - <<'PY'
import json
from pathlib import Path
import sys
import tempfile
sys.path.insert(0, 'scripts')
from guard_startup_diagnostic import ROOT, git, run_guarded
revision = git('rev-parse', 'HEAD', cwd=ROOT)
assert not git('status', '--porcelain', cwd=ROOT), 'clean revision required'
base = ROOT/'target/checkpoint-retry_2026-11-05'
base.mkdir(parents=True, exist_ok=True)
owned = Path(tempfile.mkdtemp(dir=base, prefix='retry-'))
(owned/'scope.json').write_text(json.dumps({
    'revision': revision, 'clean_tree': True,
    'scope': 'one authorized complete checkpoint; both original causes open',
    'publication_authority': False,
    'cargo_build_jobs': 1, 'rust_test_threads': 1,
}, indent=2)+'\n')
print('Checkpoint guard evidence:', owned.relative_to(ROOT), flush=True)
receipt = run_guarded([sys.executable, '-B', 'scripts/run_checkpoint.py'], owned)
print(json.dumps(receipt), flush=True)
raise SystemExit(0 if receipt['reason'] == 'completed'
                 and receipt['child_exit'] == 0 else 1)
PY
```

No `--from`, skipped commands, dirty override, changed test assertions or
startup-probe/PATH shim is selected. A new failure stops the command sequence,
stays owned and precedes another repair slice. Passing this attempt does not
establish the causes of the two earlier intermittent failures.


A retained native follow-up at 19:27:55Z reports 95.85% conservative use and
safe_to_start false (native 1020M unused; 1019 MiB after rounding allowance).
Its full source and byte counts are in
`target/checkpoint-retry_2026-11-05/preparation-fpgod2ep/preflight.json`.
No checkpoint/build/test has started, and no owned such job is driving this
increase or available to stop. Defer memory-intensive work; leave other
projects untouched. Quiet-window confirmation is still pending. The documented
retry block passes shell/Python syntax checks; this is not execution evidence.


## Corrected macOS RAM accounting

R1231 owns the director's measurement challenge. The old 95.85% is the result
of subtracting rounded unused RAM from physical capacity, including file cache.
It is not an established Activity Monitor Memory Used value. Cache counters
were not captured at that original instant, so the historical correct value
cannot be reconstructed. Earlier native stops and raw receipts stay retained;
their claimed proof of a 90% RAM-ceiling breach is withdrawn. No cause is
assigned to either original test failure by this correction.

Current metric: `macos_cache_excluding_physical_v1` in
`scripts/guard_startup_diagnostic.py`. The installed Apple meminfo manual
specifies CSV byte units and distinguishes free, cached files, anonymous,
purgeable anonymous, compressor, wired, static carveouts and disk swap. Its
purgeable total overlaps anonymous; the tool's overlapping subtotals are not
summed. Physical capacity is independently read from sysctl, rather than using
the CSV aggregate total as installed capacity.

```text
available_bytes = free + cached_files + anonymous_purgeable
used_bytes = physical_capacity - available_bytes
```

Reserved/unaccounted physical memory and actual compressor storage remain
used. Anonymous inactive pages are not treated as reclaimable file cache.
Logical uncompressed size and disk swap are not extra physical RAM. The native
query uses `meminfo --csv /dev/stdout --quiet`: the device is its standard-output
pipe, not a persisted off-volume store. It never flushes caches, allocates test
memory, or simulates pressure. Missing meminfo or malformed/duplicate/multiple/
impossible samples refuse, without a top-only fallback.

The separate read-only `kern.memorystatus_vm_pressure_level` query returns
Apple's dispatch levels 1/2/4 (normal/warning/critical). Unknown/unavailable levels
refuse. R1235 supersedes the earlier80/86/90 and pressure-flag rules: only
three consecutive readings strictly above90%, each increasing, hold launch or
stop the owned group. Pressure remains evidence; exact current rule is below. Original cleanup ownership and status preservation are unchanged.
This is conservative cache-excluding physical use, not a byte-exact API for
Activity Monitor or a guarantee of instantaneous cache reclaim. The free
percentage from `memory_pressure -Q` is not inverted into a usage percentage.

The controlled host with 24 GiB physical, 1 GiB free, 9 GiB file cache and 1 GiB
purgeable leaves 13 GiB used. Its actual launch-decision control fails the old
guard and passes the repair. The final thirteen controls pass, including
malformed/ambiguous counters, logical-versus-physical compression and swap,
pressure states and the original real owned-child stop/reap behavior.

Independent native/UI observations are retained under
`target/checkpoint-retry_2026-11-05/memory-review-t5zwy45f/`:

- `native.jsonl`: original vm_stat snapshots, byte derivations and timestamps.
- `meminfo-native.jsonl`: original CSV/summary/native pressure command receipts.
- `meminfo-bracket.jsonl` and `ui-summaries.json`: overlapping native samples and
  independently observed Activity Monitor summaries, with separate timestamps.
- `metric-red.log`, `metric-green.log`, `metric-controls.log`: controlled before/
  after and the focused native control bank. Final script-control output follows.
- `repaired-native.jsonl`: fresh actual readings from the repaired guard, full
  source and its decision. Observations 41.489%, 41.745% and 42.786% report normal
  pressure and safe_to_start true. Activity Monitor's nearby 10.29 GB/24 GB is
  about 42.9%; readings of a changing host are not simultaneous atomic snapshots.

The earlier quiet-window request is withdrawn as premature. The authorized
complete checkpoint may proceed after the repair commit and a fresh safe
preflight. Neither original cause is closed, and publication remains subject
to its existing requirements. The canonical measurement decision is
`docs/decisions/2026-11-05_macos-memory-usage-excludes-reclaimable-cache.md`.


## Clean retry stopped at the corrected RAM threshold

R1232 consumes the authorized attempt on clean 965589a9. Both corrected
preflight readings are safe (70.2765% and 67.6541%, normal pressure). Original
01-build exits 0 in 1.0s. Formatting, strict lint and test compilation complete;
Rust test execution is interrupted when the guard observes 86.4000% at 20:04:16Z,
with normal pressure 1. Original 02-check records rc-2/405.2s and the checkpoint
returns 1. The guard records ram_limit/child_exit1 without a cleanup error.
There are no 03–08 commands or logs, and no complete checkpoint pass.

The native job census exits 0 with handoff: OK. No project-owned child remains.
A fresh corrected post-stop sample reports 89.85% with normal pressure; there
is no own intensive job left to stop, and no other project's job is signalled.
A new quiet window is requested for up to 90 minutes from confirmation, with at
least 5 GiB available and stable at or below 80% use. This new resource hold uses the repaired
metric; it does not reinstate the old 95.85% non-free claim. Both original test
causes and publication requirements remain open.

Raw roots:
`target/checkpoint-retry_2026-11-05/retry-ln5yz6nq/` and
`target/checkpoint/20261105T195730Z-965589a9-i_kf9vz7/`.
The guard root retains scope, all 401 observations, original receipt/outer log,
post-stop memory and review.json binding both full command logs' bytes/hashes.
The checkpoint root retains original command receipts and stopped summary.
The runtime execution pointer now says stopped_consumed. Complete 02-check log
classification leaves no unmatched text outside its command/build/target/per-
test/result protocol and interrupted final identity-publication test. That is
not a full Rust pass or proof about the methods not reached.

Next owner: PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3. No new run starts before
confirmed quiet context and fresh safe readings. Keep source unchanged during
that full clean run; consume every actual native receipt and child afterward.


## macOS 27 warning-only stop and correction

The director's next "try again" authorizes the fresh clean457d5c09 checkpoint.
Actual host tools identify macOS27.0.1/build26A434, Darwin27.0.0,24 GiB RAM.
Build passes rc0/1.1s;02-check is interrupted rc-2/330.6s during Rust testing;
03–08 do not run. The guard returns memory_pressure/child_exit1 with no error.
All326 usage samples stay below86%; the final one is82.1166% and raw pressure
"2\n", preceded only by normal1 samples. This establishes the guard's warning-
only abort, not sustained or user-visible Activity Monitor pressure. Both full
logs decode completely; their identities and actual receipts are in review.json.
Execution is stopped_consumed and the native census reports handoff: OK.

Raw roots:
`target/checkpoint-retry_2026-11-05/retry-4wk1qywg/` and
`target/checkpoint/20261105T215729Z-457d5c09-qaa6l_26/`.
Platform and five fresh raw samples are in platform.json/macos27-native.jsonl.
They show normal1 and63.728–68.980% use, not a reconstruction of the earlier peak.
The CUA native pipe fails to start for a fresh Activity Monitor observation;
there is no new independent visual reading. The published Apple kernel mapping
and installed dispatch constants support the normal/warn/critical interpretation,
but the masked sysctl is not a versioned GUI API or proof about exact27 internals.

R1233 fixes the extra warning-only abort: retain warnings below86% without
interrupting already running serial work. Normal/<=80% start,86% stop,90%
urgent stop and critical4 urgent stop remain. The controlled82% warning cases
fail the original rule (one test/two subcases); all14 focused controls pass
after repair, including warnings at the numeric limits and critical below86%.
warning-red.log/warning-green.log retain original focused output.
The director's retry authorization persists; no new quiet-window confirmation is
needed solely because of that warning. Commit this repair, recheck actual safe
headroom, then launch the unchanged complete command above under leaf
PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.2. Keep both original causes open.


## Clean retry reaches actual Rust failures

The director authorizes immediate start, and the complete clean72f7eed0 attempt
passes build (1.1s), then finishes make check with two failing Rust targets
(rc2/591.5s). Identity publication recovery times out at identity.rs:696;
replayed dead-letter delivery records three attempts where four are expected
at worker_dead_letter.rs:253. Both causes remain unknown and are owned as P1
repairs before another full checkpoint. Steps03–08 do not run. The guard does
not interrupt: all583 pressure samples are normal, maximum usage85.4273% and
final82.9835%. These observations do not attribute either failure to RAM.
All native waits and children are consumed, with census handoff: OK.

During that run the director supersedes the earlier RAM policy: observe the
trend and intervene when use crosses90% and keeps increasing; a single spike
is not a situation. Source stays unchanged during the live checkpoint, so this
trend rule is the next implementation task, not a feature of that run's guard.
Repair owners are PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.3–3.5, followed
by complete clean verification3.6. The two original P1 causes remain open.

Raw roots:
`target/checkpoint-retry_2026-11-05/retry-kef4r_4f/` and
`target/checkpoint/20261105T221801Z-72f7eed0-e7z32d05/`.
The original two command logs/receipts and stopped summary are retained;
review.json checks actual statuses, identities, all583 observations and exactly
two failure sections. execution.json is completed_failed_consumed. Identity
fixture: target/identity-recovery/kill-01a1add0-2992-7373-a97f-e7f317a968cf.
Replay fixture: target/dead-letter-tests/dead-letter-replay-01a1add1-c748-7062-8ad2-b50606c0f999.
These are failure evidence, not disposable compiler outputs or a full CI pass.


## Current trend policy — R1235

R1235 implements the current RAM policy. Three consecutive observations must
all be strictly above90%, each higher than the previous one, before launch is
refused or running work is stopped. The guard uses three preflight samples and
a rolling three-sample window during execution, nominally one second apart.
For example,91%,92%,93% triggers intervention;95%,94%,94% or92%,92%,92% does not.
A lone spike and pressure flags alone are retained without stopping or holding
launch. The previous80% start/86% stop/critical-flag stop no longer apply.
Usage still excludes reclaimable cache; pressure remains separate evidence.

The receipt names policy above90_three_increasing_v1 and the sampling interval.
A qualifying rise stops/reaps the held owned group promptly. Missing/invalid
observations, user interruption and uncertain cleanup still fail without a
false success; sampled monitoring does not promise an instantaneous RAM cap.
Sixteen focused controls pass after the former rule fails five non-rising
subcases. A tiny native child also completes with actual readings81.7–85.3%
and raw warning2, demonstrating that these observations alone cause no hold.
No host stress allocation or pressure simulation is used. Identity/replay
repairs3.4/3.5 and full clean verification3.6 remain due.

Evidence under retry-kef4r_4f above: trend-red.log records the former rule's
five failures in two focused controls; trend-green.log records16 passing tests
in2.257s. native-trend/ retains all raw samples and the actual completed/exit0
receipt with policy identity. Its readings81.725%,83.933%,85.272%,85.341% all
carry pressure2 and cause no hold/abort. All direct child waits are consumed.
The canonical decision states the exact comparison and sampling limits.


## Identity readiness repair — R1236

R1236 attributes the identity Timeout to test output framing: the one-thread
libtest prefix precedes IDENTITY_BOUNDARY_READY, so the parent never receives
an exact marker line. A verified copy of the retained fixture and original
public child helper reproduce that raw output; the source evidence remains
unchanged. A leading newline isolates the marker while preserving exact-line
matching. The focused one-thread test now passes all six publication kill/
restart boundaries in0.68s. Replay redispatch and the two original P1 causes
remain open, and complete clean verification is still due. Evidence:
`target/identity-repair_2026-11-05/readiness-r4ic4gte/`.

The diagnostic's review.json binds the five-file source/copy manifests,
original executable hash, explicit one-thread/IntentStaged invocation and
consumed child status. child.stdout contains:

```text
test identity::tests::identity_publication_child ... IDENTITY_BOUNDARY_READY
```

The marker is present but not a standalone line. The diagnostic deliberately
terminates/reaps that waiting child (rc-15) and never edits the retained source
fixture. The repaired focused test command is:

```bash
CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --lib --locked \
  identity::tests::killed_publications_restart_with_one_coherent_identity_at_every_boundary \
  -- --exact --test-threads=1
```

Actual execution uses the current trend guard; focused/bank.log and
focused/receipt.json retain test output and completed/exit0. It reports one
selected test passed,171 filtered, covering all six boundaries. No timeout
extension or weakened marker match is used. Full clean verification remains3.6.

The normal source-premise gate flags this whole Rust file, including its tests.
Explicit review proves the production prefix byte-identical and exactly the
marker/comment replacement; only this file's reviewed fingerprint changes.
The other401 source inputs and profile/qualification owners stay identical.
The402-input static premise check passes; source-premise-review.json retains
the review. This is no runtime/action permit or full checkpoint qualification.


## Controlled replay clocks; original estimate-boundary defect remains open

R1237 makes the replay/terminal test fixtures consistent with their configured
clock and adds an explicit positive30-second simulated offset. A targeted old-
model control fails with attempts3 versus4; the corrected three-test collection
passes. This is focused fixture qualification, not a fix of the original replay
failure: the same-host UTC stub's measured4ms offset can itself move the retry
cutoff across old attempts. The earlier fixture-only diagnosis is withdrawn.
Independent estimate-error reproduction and retry-window repair remain P1 under
PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.2; parent3.5 and full clean3.6
remain open. Raw controls and immutable original-database review:
`target/replay-repair_2026-11-05/clock-domain-u3msffm_/`.

retained-review.json opens the original node.db immutable/read-only and verifies
its source hash unchanged. The original decision22:26:09.191673 and offset4ms
produce cutoff.187673; old attempt updates.188143/.189670/.190820 are all counted.
The stub source also emits actual Utc::now, so the original failure cannot be
closed as an incorrectly stamped fixture alone. An independently controlled
same-clock/RTT-error case and robust retry-history repair remain the next owner.

The separate explicit+30-second-clock fixture first fails the selected native
replay control (red/receipt.json completed/101; left3/right4,0.03s). Its corrected
fixture helper uses checked server-domain conversion for synthetic decision
inputs and explicitly disclaims being an estimation-error oracle. Final native
three-test run reports3passed/0failed/0filtered in0.07s after2.94s compilation;
green-final/ retains actual completed/exit0 receipt, full log and RAM observations.
Dedup-once and clock-behind retry-bound controls pass in that focused scope.
No production clock/gate behavior, host clock or timeout is changed.

Explicit source review updates only worker_dead_letter.rs's integration-test
fingerprint;401 other inputs and profile/qualification owners stay unchanged.
The402-input static premise check passes; source-premise-review.json retains
its exact limits. These green controls do not close the original replay defect
or either original Python cause and do not authorize publication.


## Independent retry estimate counterexamples — R1238

R1238 independently confirms both directions with valid same-clock histories:
a+4ms estimate blocks a new replay, while a later-4ms estimate permits a fourth
attempt under the unchanged admission. The same histories pass with symmetric
zero-offset samples. These fake-adapter controls establish retry counting;
paid provider spending is not measured. Their applicable regression patch is
archived for Worker integration, and runtime source is restored exactly.

The selected repair records ordered admission observations and retires only
prior completed pre-dispatch refusals in the same journal transaction. Original
history stays intact; stale/duplicate delivery and clock changes cannot renew
the retry bound. Clock correction remains for TTL/reservation checks. Schema16/
API2.2 precedes Worker2.3; neither is implemented by this diagnostic slice.
The full contract and legacy/atomicity rules are in
`docs/decisions/2026-11-06_retry-window-uses-admission-receipts.md`.
Full clean3.6 and the original Python causes remain open.

The historical regression diff now regenerates from authored R1240 source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/retry_clock_regression_recipe.py target/FRESH-retry-clock/regression.patch
```

The recipe selects only the original helper/two controls before the separate
legacy-ingress test, restores guarded historical layout and inserts the exact
146-line/6478-byte program into the restored R1238 Worker source. It reproduces
all7136 diff bytes, SHA256
ef530e1835709ea97e30cbab183a68d83eed521d31d3af089c341ec2909e7ba4.
Both program forms pass Rust formatting and normalize identically; six complete
public Git source states verify bytes and file extent. Six current producer
fingerprints must remain unchanged, including loaded source-review helpers.
Patch, source images, parser streams and matching JSON receipt/stdout stay under
fresh ignored target custody. Existing patch or receipt refuses overwrite;
failed parsing, conservation, mechanics or producer identity stays unqualified.
The old generated archive is removed and ignored under
GENERATED-ARTIFACTS.3.2.3.6.2. Actual regeneration passes with permanent absence;
no tracked .patch remains in the current source tree. Old Git blobs still need
the separately owned history audit/repair before publication.

This runs no Rust compilation or regression test. It preserves the two original
counterexamples, independent command/receipt/decision/attempt dates and all
assertions, with no ignored test. Current integrated Worker tests already contain
these controls; do not apply the historical diff over that later implementation.
Source reproduction establishes no new RED/GREEN result or full checkpoint.

Final asymmetric run: independent-final-red/receipt.json completed/101;
0passed/2failed/3filtered,0.17s. Positive history requires4 but gets3; unchanged
admission requires3 but gets4 after the later opposite sample. Both original
full logs and retained failed fixtures remain local.

Falsification control: identical histories, replacing only the two RTT emission
instants with their symmetric midpoint and the expected observed offsets with0.
independent-symmetric-control/receipt.json is completed/0;2passed/0failed/
3filtered,0.14s after4.43s compile. symmetric-variant-review.json records the
four exact replacements and restoration. No host clock or production source
is changed by the experiment. The original asymmetric prototype is retained
under independent-prototype.rs; regression-artifact-review.json binds the
patch hash, exact restored source and successful git apply --check.

The source-variant restore flag is false and every diagnostic is consumed. Runtime Rust source is byte-
identical to committed60cf730d; Cargo will rebuild source when next needed.
The selected design is accepted for implementation, not a repair receipt.
Journal2.2 then Worker2.3 must complete before full clean3.6; both original
Python causes and publication requirements remain open.


## Causal retry repair — R1239/R1240

Schema16/API and Worker integration are implemented. The original regression
program reproduced above is activated as regular tests, formatted with the
existing suite. The historical diff preserves the original counterexample
inputs; its native RED results remain in their original logs. Apply no old diff
over the integrated controls. Worker uses
Journal::retry_context instead of cross-clock membership. Both ingress paths
establish conservative legacy/rollback floors before replay; initialization
never retires old refusals. Six journal controls and six Worker controls pass,
including both independent estimate-error histories and empty-tail legacy
handshake/poll. Full actual logs/receipts are under journal-schema-green/ and
worker-causal-green/ in the existing replay evidence root. Source-premise
reviews remain static review data, not inherited runtime qualification.
The original retry cause has a focused fix; full clean3.6 and the two original
Python cause obligations remain open. Original source restoration statements
above describe R1238 only, not the now-integrated current revision.


## Required Worker source review and new native cause owner

R1240's first normal commit is rejected by the existing ACTION-BOUNDARY
process/tick fingerprints. Exact source review proves changes limited to
causal retry context and pre-replay legacy floors, retaining all other gates
and original task ownership. Three original no-VM lifecycle controls pass;
the first success setup omits the explicit artifact selector and fails before
VM use. With the published task image5aff2e1d, the success control then returns
unverified completion/empty top-level errors. The failed fixture is
explicit-task-worker-01a1ae53-4ab2-7621-a4e5-97e86592154c under the existing
worker-delivery fixture root, with one dispatched attempt/no event. No
retrospective cause or RAM attribution follows.

Direct owning flow and three bounded post-join diagnostic repetitions pass;
original worker/task.rs is restored byte-exact, restore_required false. Exact
restored-source Worker success passes afterward. These results permit only the
explicit source review/selected-case scope, not a fix for the untraced failure.
Only two reviewed function hashes change; the unchanged production boundary
check and all negative self-controls pass. Four original lifecycle/success
controls have actual passes, with the first untraced failure still owned.
Immediate P1 task3.7 preserves nested cause diagnostics then attributes and
repairs that failure before full3.6/publication. Evidence is in the existing
replay root under task-worker-scope/, task-worker-qualified/,
task-owning-custody-diagnostic/, task-retained-cause/ and task-worker-restored/.


## Nested original preparation diagnostics — R1241

A controlled policy/certificate alias is accepted as parser data and refused by
protected broker preparation before any child, VM or provider. With ba771342's
formatter it reports unverified: []; repaired formatting includes the actual
retained original refusal. Original charge/attempt/no-event and conservative
recovery remain asserted. Valid RED/GREEN artifacts are task-preparation-cause-
red/ and task-preparation-cause-green/ under the replay root; the baseline source
variant is restored exactly with restore_required false. The adjacent original
canceled-tick control passes in task-existing-first-cause-control/.

The earlier exploratory ENOENT assertion was incorrect for a case that already
reported serial EOF. It is removed and that existing case is byte-exact HEAD;
those failed exploratory runs are not the valid cause-loss RED. No native success
cause is inferred from the controlled alias. Original P1 diagnosis7.2 precedes
full3.6 and publication; every pending original cause remains owned.


## Bounded original native cause capture — R1242

On clean b2e41e8a, the previously owned at-most20-case bank runs20 exact original
native Worker success controls sequentially. All20 have actual completed/0
receipts and1passed/0failed/0ignored/164filtered full logs. Source/revision/clean
state stay unchanged, every wait is consumed and native census reports handoff:
OK. Each log's bytes/SHA256 and actual result is retained in review.json under
`target/replay-repair_2026-11-05/clock-domain-u3msffm_/task-cause-bank-5f1yzvip/`.
execution.json is completed_unreproduced_consumed. No source/cut/load change,
RAM guard interruption, actual root cause, statistical reliability, complete
checkpoint or publication authority is inferred.

The original typed failure context was not captured before its in-memory
custody was dropped. New diagnostics preserve future preparation causes, but passing histories
cannot reconstruct the discarded state. Task3.7.2.1 closes only bank consumption;
P1 causal owner3.7.2.2 remains blocked pending attributable recurrence/new relevant
state. Both earlier Python causes also stay open. Capture the original retained
cause before Drop on recurrence, then repair/verify before full3.6/publication.

## November 6 diagnostic-order decision authorized

Startup on8fbacd6a finds the same blocked causal owner and no changed production,
test or dependency inputs. The due daily artifact review is completed separately
under PEER-COLLAB.4.4.11.7; its passing censuses establish no native failure cause.

Concrete proposal for the director: authorize one NEW complete clean checkpoint
as a diagnostic opportunity while all three original failures remain open. Use
the existing guarded command above with CARGO_BUILD_JOBS=1/RUST_TEST_THREADS=1,
the unchanged scripts/run_checkpoint.py entrypoint and fresh exclusive custody
under target/checkpoint-retry_2026-11-06/. The scope receipt must name all three
open causes. Retain current above90_three_increasing_v1 memory policy, native
execution, every actual checkpoint receipt/full log and child cleanup. No
--from, --allow-dirty, timeout increase, source shim or skipped assertion.

The director explicitly answers Granted on November6. This grants the proposed
single diagnostic checkpoint before native causal closure, superseding only
that ordering constraint. Even a later passing checkpoint would not repair the
missing original causes or authorize publication; those obligations stay open
and owned. Preparation owner3.6.1 commits before execution owner3.6.2 starts.

Exact authorized launch after the preparation commit and clean-tree check:

```bash
CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
python3 -B scripts/project_env.py python3 -B - <<'PY'
import json
from pathlib import Path
import sys
import tempfile
sys.path.insert(0, 'scripts')
from guard_startup_diagnostic import ROOT, git, run_guarded
revision = git('rev-parse', 'HEAD', cwd=ROOT)
assert not git('status', '--porcelain', cwd=ROOT), 'clean revision required'
base = ROOT/'target/checkpoint-retry_2026-11-06'
base.mkdir(parents=True, exist_ok=True)
owned = Path(tempfile.mkdtemp(dir=base, prefix='retry-'))
(owned/'scope.json').write_text(json.dumps({
    'revision': revision, 'clean_tree': True,
    'owner': 'PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.2',
    'scope': 'one director-granted complete checkpoint; all three original causes open',
    'open_causes': ['native Worker unverified success',
                    'original Python runtime ERROR', 'malformed-flags child timeout'],
    'publication_authority': False,
    'cargo_build_jobs': 1, 'rust_test_threads': 1,
}, indent=2)+'\n')
print('Checkpoint guard evidence:', owned.relative_to(ROOT), flush=True)
receipt = run_guarded([sys.executable, '-B', 'scripts/run_checkpoint.py'], owned)
print(json.dumps(receipt), flush=True)
raise SystemExit(0 if receipt['reason'] == 'completed'
                 and receipt['child_exit'] == 0 else 1)
PY
```

## November 6 granted attempt consumed — R1244

The exact authorized run is
target/checkpoint/20261106T054433Z-65419997-xvemgjqi/ on clean65419997.
Its guard is target/checkpoint-retry_2026-11-06/retry-eeghl58u/.
The run stops02 after two same-cursor fixture conflicts; steps03–08 do not run.
The guard completes/reaps with child_exit1 and no RAM interruption. Browser
setup and version verification succeed, and its test child is reaped101;
the retained browser receipt is target/ci-browser/mac-arm64-j_p5jqdd/browser.json.
Native census reports handoff: OK. This attempt consumes the single grant,
establishes no complete checkpoint pass and explains none of the original
three failures. The actual new fixture defects are owned by3.8.

Consume the frozen complete logs and receipts without relaunching anything:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/consume_november6.py
```

The tracked reader binds log lengths/hashes, native receipts, Rust summaries,
both exact failure names, all raw RAM samples and the browser/process outcomes
into consumed-review.json beneath the guard custody. Actual results are recorded
once in the task6.2 change record. Keep both original failing fixtures intact;
their full names and repair acceptance are in3.8.

## Fixture cursor alignment — R1245

Task3.8 changes only the two fixture builders/call sites: initial deliveries
retain cursor1, and refreshed replay/frozen-parent admission uses cursor2.
The independent server producer authority/node_admin.rs advances the cursor for
plain administrative replay. The production journal's same-cursor conflict gate,
all cached TTL/epoch/refusal checks and frozen host-scope assertions stay fixed.
The stale node-channel claim that Worker integration is pending is corrected.

Focused actual command, through the existing native RAM guard:

```bash
cargo test -p reasonbraid-node --locked --test worker_cached_decision --test host_budget -- --test-threads=1
```

Both directly affected targets pass (14+6), zero failures/ignored. Actual
completed/child_exit0 receipt, full log and scoped source review are under
target/fixture-cursor-repair_2026-11-06/focused-8ef6x78a/. The two input hashes
are updated only after GREEN and exact diff review;405 other input hashes,
profile and qualification owners agree. The public premise checker reports
407 inputs/static drift only/no runtime permit. This is a focused package
graph check, not a complete workspace-feature, Python, database or native-task
qualification. No additional full checkpoint or publication occurs.

## Further verification decision

The original single November6 checkpoint grant is consumed. After the committed
fixture repairs, the director explicitly answers Granted to the broader request:
rerun the complete clean checkpoint after each focused repair until it passes,
keeping all three original causes open. Task3.6.3 owns the authorized cycles.

Use the same eight-step entrypoint and native RAM guard shown above,
one worker/thread, current trend policy and a fresh exclusive custody directory
for every attempt. Consume each actual failure, own its narrow repair, run only
focused checks and commit before starting another complete clean checkpoint.
Do not repeat unchanged passing banks or bypass failures with resume/dirty/skip/
timeout changes. A passing checkpoint still does not establish any discarded
original cause or waive publication requirements. The grant persists through
these cycles; do not ask again after each repair. A real new blocker still
requires its own evidence and disposition.

First renewed cycle: preparation3.6.3.1 commits before execution3.6.3.2. Check
existing cycle custody for any active attempt before launching. Exact command:

```bash
CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
python3 -B scripts/project_env.py python3 -B - <<'PY'
import json
from pathlib import Path
import sys
import tempfile
sys.path.insert(0, 'scripts')
from guard_startup_diagnostic import ROOT, git, run_guarded
revision = git('rev-parse', 'HEAD', cwd=ROOT)
assert not git('status', '--porcelain', cwd=ROOT), 'clean revision required'
base = ROOT/'target/checkpoint-retry_2026-11-06'
base.mkdir(parents=True, exist_ok=True)
for previous in base.glob('cycle-*'):
    assert (previous/'receipt.json').is_file(), 'consume existing attempt first'
owned = Path(tempfile.mkdtemp(dir=base, prefix='cycle-'))
(owned/'scope.json').write_text(json.dumps({
    'revision': revision, 'clean_tree': True,
    'owner': 'PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.2',
    'authority': 'director-granted complete checkpoint/repair cycles until clean pass',
    'open_causes': ['native Worker unverified success',
                    'original Python runtime ERROR', 'malformed-flags child timeout'],
    'publication_authority': False,
    'cargo_build_jobs': 1, 'rust_test_threads': 1,
}, indent=2)+'\n')
print('Checkpoint cycle evidence:', owned.relative_to(ROOT), flush=True)
receipt = run_guarded([sys.executable, '-B', 'scripts/run_checkpoint.py'], owned)
print(json.dumps(receipt), flush=True)
raise SystemExit(0 if receipt['reason'] == 'completed'
                 and receipt['child_exit'] == 0 else 1)
PY
```

Later attempts name their next pre-owned task leaf in scope.json and retain
fresh custody; the guard and checkpoint entrypoint stay unchanged.

## RAM-interrupted cycle — R1247

The first renewed run is target/checkpoint/20261106T062546Z-a44e21ee-jem7b9ew/
on cleana44e21ee, guarded under
target/checkpoint-retry_2026-11-06/cycle-hxarlnwc/. The unchanged memory guard
stops its held group at06:27:04UTC after three strictly increasing readings
above90%. Actual guard receipt is ram_rising_above_90/child_exit-15.
Only01-build has a completion receipt.02 strict lint/test compilation finish,
then browser setup starts; no02 completion receipt or Rust test result is
captured. The driver's result/stopped_at remain null because it was terminated;
preserve that actual partial summary. Steps03–08 do not start.

The browser receipt target/ci-browser/mac-arm64-3x73tf__/browser.json retains
preflight/download-started without a terminal child status. It is not rewritten
as reaped or successful. Native handoff census exits0 with no project-owned job.
Post-stop native observations still rise88.75→89.72→90.83%; no owned workload
remains to reduce. No original test cause is attributed to this resource stop.

Read the frozen evidence without launching any test or checkpoint:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/consume_ram_cycle.py
```

The reader validates actual partial receipts and log hashes, independently
compares exact final RAM fractions, preserves absent status fields and consumes
the browser/post-stop/census records into consumed-review.json in guard custody.

Owner3.6.3.3 requests a quiet window starting after explicit confirmation, up to
90minutes, with at least5GiB unused and stable use at or below80%, per director
RAM§23. The director answers that they will arrange a later time, then says
they will let us know when to proceed. No time/window is confirmed. Wait for
that go-ahead; incidental free RAM or elapsed time is no authorization. The
checkpoint-cycle grant remains valid, and all original causes/publication
requirements stay open. When notified, verify fresh headroom before launch
and release the window when the attempt finishes or stops. No checkpoint or
test run starts during this resource hold.

## Quiet window reopened — R1248

At13:55:08UTC on November6 the director says try now, confirming the requested
up-to90minute quiet window. It ends15:25:08UTC or at earlier completion/stop.
Three native observations at13:55:12–16UTC meet both requirements: total
25769803776bytes, available9823387648/9446768640/9726377984bytes, used
61.88–63.35%, pressure1. The current quiet window and renewed cycle grant
authorize the next attempt; they establish no checkpoint result or old cause.

Preparation owner3.6.3.3.1 commits before execution owner3.6.3.3.2. Use the exact
cycle command in Further verification decision, changing only the scope owner
to PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.3.2 and recording this window
in scope.json. Preserve the unchanged guard/entrypoint, one worker/thread,
fresh exclusive custody and complete clean-run requirement. Verify no active
attempt and fresh headroom before launching. Release the window at completion/
stop; do not continue past15:25:08UTC without a director extension. All three
original causes and publication obligations remain separately open.

## Quiet-window cycle stopped at live result boundary — R1249

The run is target/checkpoint/20261106T140245Z-c092ae23-x6_wj66z/ on clean
c092ae23, guarded under target/checkpoint-retry_2026-11-06/cycle-3pmmwfzy/.
Build, strict lint/Rust and Python finish successfully;04 stops in node_work
at the_largest_result_a_node_can_produce_is_accepted. The raw failure is
target/pg-tests/run-eajwek0g/command-12.log; keep this stopped cluster and the
largest-01a1b13c-81d0-7490-b727-646fb49abdec node fixture intact.

The oversized negative gets client BodyWrite/BrokenPipe, not an observed413.
The same trace proves a distinct positive-control gap: obsolete work_kind is
semantically refused despite transport receipt acceptance. Repair3.9 owns a
valid positive domain-effect proof and an actual independent HTTP413 oracle;
arbitrary transport errors must not satisfy that negative assertion.

Native browser/PG/held-command cleanup is confirmed. The quiet window is
released after14:21:36UTC stop, announced14:22UTC. The existing cycle grant
continues; verify fresh headroom for the next memory-intensive command and
request a new quiet window only if needed. No demo, later PG target or05–08
ran. None of the three original causes is attributed to this failure.

Consume the frozen full logs and actual receipts without rerunning anything:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/consume_pg_cycle.py
```

The reader validates all four completed step receipts,12 complete PG logs and
their agreement with the combined output, browser/cluster/census status and
all memory samples. Actual totals and limits live in task3.3.2's single record.


## Focused maximum-result control repair — R1250

The single durable change record is task3.9. Three complete native focused logs
and receipts live under target/result-boundary-repair_2026-11-06/: red-ywlug0ef
proves the original false positive (transport receipt but zero contributions);
green-m751ye3m records an intermediate test-helper EOF; green-final-a89x1ngs
passes all29 node_work tests, including full maximum-output domain acceptance
and independently observed422/413. Each consumed-review.json records full log
length/hash and actual results. The failed PG workspaces remain retained; the
successful runner stopped/removed its own workspace.

Production bounds and dependencies are unchanged. Full clean verification still
belongs to3.6.3.4; this focused GREEN does not qualify an entire checkpoint.
All three original causes/publication remain open. The existing cycle grant
continues with fresh native headroom; the earlier quiet window remains released.


## Clean cycle stopped before PostgreSQL on browser acquisition — R1251

The run target/checkpoint/20261106T145342Z-2647bb38-lp5ea48u/ passes01–03,
then stops04 with three native curl28 DNS/connect timeouts. No PG/demo command
starts. Its actual four full logs/receipts, Rust/Python totals, memory samples
and both browser receipts are consumed in target/checkpoint-retry_2026-11-06/
cycle-df03rtl0/consumed-review.json. Native handoff is OK. Keep failed browser
mac-arm64-hss8iutp evidence; successful02 payload is retired by its own runner.

Task3.10 owns bounded acquisition readiness through the existing --verify-only
interface before another complete clean cycle. No browser pin, timeout, retry,
profile or source change is proposed from this network failure. All three old
causes/publication stay open and the cycle grant remains valid.


## Official acquisition readiness recovered — R1252

The unchanged public --verify-only interface passes on its first download
attempt, validating the191016009B pinned archive checksum/layout and exact
153.0.8010.36 version. Browser receipt target/ci-browser/mac-arm64-lgjvq86n/
browser.json records both children reaped0 and payload retired. Full native
probe log/guard receipt, raw memory and consumed review live in target/browser-
readiness_2026-11-06/probe-3v5ce9s1/. Native handoff is OK.

This is current acquisition readiness, not a repair attribution for historical
DNS/connect failures or a rendering/PG/full-checkpoint pass. Task3.6.3.5 owns the
next complete clean cycle after fresh headroom; all previous causal and
publication limits remain unchanged.


## Full cycle reaches two profile-control failures — R1253

The run target/checkpoint/20261106T154007Z-425b540b-8u9sbr8a/ passes01–03
and23 PostgreSQL targets, including node_work29/0/0. Profiles186/2/0 stops04;
retain target/pg-tests/run-2m1o3o8f/command-24.log and its stopped cluster.
Origin-bound work report has an obsolete field before a missing stored fold
outcome; hidden nine-scope close expects403 but receives404/no call. Task3.11
owns contract comparison and focused repair before another authorized cycle.

All four full logs/receipts and24 PG logs are consumed with matching combined
summaries in target/checkpoint-retry_2026-11-06/cycle-_j4td271/
consumed-review.json. Both pinned browser acquisitions pass; their children are
reaped and failed-test payload retained. Native handoff is OK. No demo/later PG
or05–08 ran, and none of the three original causes/publication is closed.


## Focused profile fixtures aligned — R1254

Task3.11 removes the origin result's obsolete work_kind and preserves the
receipt when a stored fold is missing. Existing imported-author success and
post-revocation refusal remain required. The scope-bound hidden-close fixture
now requires exact404/not_found/absent-call text and unchanged domain effects,
as the existing production/public contract specifies. Optional attempt_id
absence is not a demonstrated defect and is not changed.

Native run_pg_tests.py profiles passes188/0/0. Full focused log, actual receipt,
raw memory and consumed review: target/profile-fixture-repair_2026-11-06/focused-atmzyc6w/.
Successful run-28moe1sm is stopped/removed by its runner; previous failed cluster
run-2m1o3o8f stays retained. Native handoff is OK. Production and dependencies
are unchanged; full cycle3.6.3.6 is next after commit and fresh headroom.


## Captured partial-output cleanup error stops Python — R1255

Run target/checkpoint/20261106T161346Z-97db26ce-ts0pkm99/ passes01–02 and
stops03 with Python1177/errors1. The actual traceback retains intentional
partial-write OSError plus kill_and_reap Refused(owned group signals
unconfirmed). Diagnosis3.12 owns native TERM/KILL/held-child/group-census cause
capture before repair; no cause is inferred from passing repetitions or the
later no-jobs census. This method differs from the older untraced runtime error.

All three full logs/receipts, raw memory and browser/cleanup evidence are
consumed in target/checkpoint-retry_2026-11-06/cycle-z7fkg5tq/consumed-review.json.
Native handoff is OK, every tool wait consumed, no PG or04–08 launches. The three
original causes/publication stay open; checkpoint/repair-cycle authority persists.


## All PostgreSQL tests pass; demo retired frames fail — R1258

Run target/checkpoint/20261106T165807Z-6721d792-6ek7k78e/ passes Rust,
Python1178 and all PG tests864/0/0. All58 nested PG command logs are retained
and consumed;57 commands pass, then the demo has three acceptance failures.
The actual duplicate capture under target/demo/20261106-182703/evidence/
duplicate-delivery.json rejects retired channel6 and names supported7–8.
The demo restart poll separately hardcodes5. Task3.13 owns current8 manual
frame/evidence-label alignment with every acceptance assertion preserved.

Combined output agrees with all60 nested test summaries. Actual receipts/full
logs, lengths/hashes, both pinned browser receipts, raw memory and native cleanup
are consumed in target/checkpoint-retry_2026-11-06/cycle-7rtr0wrh/
consumed-review.json. Retain stopped run-26io16ql, failed demo and browser
mac-arm64-4w7cf_tc. Native handoff is OK.05–08 remain unrun; passing the original
partial-output test does not close cause12.3 or the three older causes/publication.


## Current-wire local demo passes; workspace custody owned next — R1259

Focused run_pg_tests.py node_channel --demo passes62 tests/0failed/0ignored
and all34 local-node demo acceptance points. Actual duplicate accepted:false,
authenticated restart poll, current8 label and repository-relative local bin/
node labels are consumed from target/demo/20261106-183942/evidence/.
Full raw log/guard receipt and consumed review live under
 target/demo-protocol-repair_2026-11-06/focused-ixaymjny/.
Native handoff is OK; successful PG workspace removed by its runner.

Task3.14 separately owns newly encountered unchecked --run-id traversal and
mkdir-p collision reuse. A pure no-write path witness proves the escape;
negative live probes must stay within project-owned storage. Fix that safe slice
after this commit, then continue already-authorized full3.6.3.8 with fresh RAM
headroom.05–08/full CI and every original causal/publication obligation stay open.


## Demo workspace custody repaired — R1260

The old unvalidated join's pure no-write escape witness and new refusal are
retained in target/demo-workspace-repair_2026-11-06/path-witness.json. Nine
focused controls pass, including concurrent one-owner reservation, unchanged
collision evidence, link/volume/Git-marker refusal and the real shell entrypoint
rejecting traversal before target data. Every fixture stays inside this project;
no other Git repo or outside-volume destination is written.

Live run_pg_tests.py cli_end_to_end --demo passes7 tests and all demo acceptance
checks (34 explicit PASS/0FAIL). Actual0700/same-volume reservation and root-
relative outputs are verified. Full raw log, receipt and consumed review are in
target/demo-workspace-repair_2026-11-06/focused-4m2k9o1c/; evidence bundle is
target/demo/20261106-185840/evidence/. Native handoff is OK and the successful PG
workspace is removed by its runner. Normal commit precedes the next authorized
complete clean3.6.3.8 after fresh RAM headroom; all causal/publication limits stay open.


## Actual TERM visibility transition captured — R1261

Run target/checkpoint/20261106T181430Z-fead0ded-4mz6ma9l/ passes01–02 and
stops03 with Python1187/errors1. The original mailbox execution control retains
TERM errno1/confirmedFalse/census leader_exitedFalse, then KILL errno1/
confirmedTrue/census count1, errno0, leader_exitedTrue, PIDs73550+0. The earlier
TERM false stays latched. Task3.15 owns narrow fresh strict confirmation before
PID release, preserving initial evidence and all refusal/time-budget rules.

All three complete logs/actual receipts and exact signal evidence are consumed
under target/checkpoint-retry_2026-11-06/cycle-77qw63nk/consumed-review.json.
No PG/04–08 launches; native handoff is OK. Initial low-headroom preflight starts
no child; one settle and three fresh65%/8.3GiB observations permit the attempt.
No RAM stop occurs. Historical partial-output12.3 and three older causes remain
open; this new control's witness is not a retrospective attribution or publication waiver.


## Attributed visibility transition repaired — R1262

Task3.15 is the authoritative change record. Controlled original-state RED,
owned-child14 and affected Python51 controls pass after fresh strict final
confirmation. Four existing explicit-image native task Worker cases pass.
Actual full logs/receipts and reviewed source identity are consumed under
 target/cleanup-visibility-repair_2026-11-06/consumed-review.json.
Only the helper premise changes;406 others/labels/roots stay fixed and407
premise/negative checks pass. Native handoff is OK. Full clean3.6.3.9 remains
next after commit/fresh headroom; no historical-cause closure or profile permit.


## Complete clean local checkpoint passes — R1263

Clean88a80d70 runs all eight unchanged commands with no skips/resume/dirty flags.
Actual receipts/full logs: target/checkpoint/20261106T190543Z-88a80d70-0olou902/.
Consumed lengths/hashes/counts, browser custody and guard result:
 target/checkpoint-retry_2026-11-06/cycle-wy75v92l/consumed-review.json.
The authoritative change record is task3.6.3.9, including exact step statuses,
observed RAM range and retained historical blockers. Every command returns0;
Rust1961/0/113ignored, Python1190/OK, PG864/0/0 and demo34PASS. The local result
qualifies exactly88a80d70. Native handoff OK; successful owned PG cluster removed,
browser children reaped/payloads retired. Four old causal owners remain blocked
on attributable original evidence; no unchanged blind bank or push is selected.
