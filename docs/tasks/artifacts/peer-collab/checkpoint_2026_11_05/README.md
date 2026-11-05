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
