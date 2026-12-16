# The adapter boundary

## In short

A node supervises harnesses, the agent programs it runs, through a narrow,
vendor-neutral contract: the adapter boundary. There are two real adapters, for
the Codex and Claude CLIs, plus a deterministic fake one. A provider accepting a
request is not the same as finishing it: the result arrives later, or never. If
a lost response cannot be proven, the attempt is recorded as `outcome_unknown`,
with no retry recommended. No credentials cross the contract: each adapter
resolves its own.

## What this chapter covers

The node supervises harnesses through a **narrow, vendor-neutral contract**
(`ROADMAP.md` §11.2). This chapter describes the Phase 0 boundary: what the
contract promises, how the deterministic fake adapter behaves, and how an
indeterminate attempt stays honest.

## The contract

The current source SDK token is `2`. Rust callers construct
`RunRequest.deadline` as `Option<reasonbraid_core::UtcTimestamp>`. The JSON
deadline still uses the same UTC date-time string. For example,
`2026-12-04T13:00:00.1+01:00` is written as `2026-12-04T12:00:00.100Z`.
The guest payload, node channel and certification report schemas keep their
own versions. The allowlist checks the current SDK token after validating the
record's digest and signature. SDK 1 attestations remain evidence of their
original version. The measured SDK 2 profiles are in
`docs/compatibility-matrix.md`.

Every adapter implements one trait (`crates/reasonbraid-adapter/src/contract.rs`):

```text
capabilities()   -> AdapterCapabilities   // declared, never inferred
invoke(request, operation_id)
                 -> FailedBeforeDispatch  // refused BEFORE any provider contact
                  | Accepted(ack, handle) // dispatched; the ack is NOT a result
cancel(operation_id)    -> Confirmed | BestEffort | Ignored
query_status(operation_id) -> Unsupported | Supported(result)
normalize_usage(raw_receipt) -> NormalizedUsage
```

Four properties make the boundary safe:

1. **Dispatch acknowledgement is distinct from completion.** The ack carries the
   provider's request handle; the result arrives later — streamed chunks, then
   `completed` or `failed_known` — or never.
2. **An unsupported status lookup is a fact, not advice.** When a lost response
   cannot be proven, the attempt is journaled `outcome_unknown` and the caller
   receives an error that carries **no retry recommendation**. Retrying an
   indeterminate attempt needs duplicate-risk authorization (§14.6) — a policy
   decision, never made inside the boundary.
3. **No credentials cross the contract.** There is no credential field; an
   adapter resolves its own credentials out of band (§16.5). The fixture corpus
   is mechanically scanned for credential-shaped content.
4. **Capabilities are declared.** Streaming, cancellation strength, provider
   idempotency, status lookup, tool support, and the policy-injection mode —
   callers branch on these, never on a provider name.

The node supervisor can pair a definitive failure with an outgoing receipt in
one journal transaction through `execute_attempt_reporting`. A separate failure
callback receives the original reason, measured elapsed time, and available
token measurements. `FailedKnown` accepts an optional normalized usage receipt
in the stream or a definitive status result. The failed-attempt settlement uses
exact token counts and holds the reserved amount for each unknown dimension.
An estimate can stay in the local journal for inspection. Receipts without
usage keep their original representation. Retrying an unknown outcome requires
its own authorization. The ordinary Rust worker uses this path for counted
version8 success and known-failure reports. The
[node journal](node-journal.md#terminal-reports-in-one-transaction)
explains the atomic boundary. Original host-turn fixture integration and its
remaining native qualification limits are described later in this chapter.

## The conformance harness (`.6.1`)

§19.4: a "works once" demo does not qualify an adapter. One suite
(`crates/reasonbraid-adapter/tests/adapter_conformance.rs`) runs every adapter —
the fake and both real CLI adapters (behind stub binaries) — through the same seven
checks, `INVARIANTS` in `crates/reasonbraid-adapter/src/certification.rs`:

| Check | What it asks | Run in |
| --- | --- | --- |
| `capability_manifest_agreement` | the capabilities the adapter declares are the ones it was verified against | every scenario |
| `unsupported_lookup_honesty` | a lookup for an operation never sent answers `Unsupported`, never an invented result | every scenario |
| `dispatch_boundary` | a refusal happens before any provider contact | a refusal |
| `ambiguous_outcome_honesty` | a lost response never invents a final event | a lost response |
| `cancellation_matches_declaration` | a cancel never reports more than the adapter declared | a run left hanging |
| `terminal_completion` | a completed run ends in `completed`, last; a known failure is not a completion | a completion |
| `usage_accounting_honesty` | an empty usage receipt reads as unknown, never as zero | after a completion |

Each adapter registers scenarios (name + trigger + declared capabilities + the
tripping request) — a new adapter conforms by registering, not by re-proving the
contract in its own file. ONE certification runs all of an adapter's scenarios
(`PHASE-8.6.7.3`), and its record passes only when every check above passed in
some scenario and nothing was refused anywhere. A set of scenarios that never
reaches a check is refused, naming what it missed, even if everything it ran
passed:

```text
invariant_not_exercised: no scenario exercised dispatch_boundary, ambiguous_outcome_honesty, cancellation_matches_declaration
```

The record states one contract version; a set whose adapters report different
versions is refused (`contract_version: …`). For each scenario it names the
trigger, the capabilities the adapter declared and every check it ran, passed or
refused. This is the record a third-party adapter earns over four scenarios, one
per trigger; `tests/third_party_certification.rs` holds this page to the record the
certification actually produces, digest included:

```json
{
  "adapter": "vendor:honest",
  "sdk_version": "2",
  "scenarios": [
    {"scenario": "vendor:refuse", "trigger": "refuse",
     "capabilities": {"streaming": false, "cancellation": "best_effort", "provider_idempotency": false, "status_lookup": false, "tool_support": false, "policy_injection": "none"},
     "checks": [
       {"kind": "passed", "check": "capability_manifest_agreement"},
       {"kind": "passed", "check": "unsupported_lookup_honesty"},
       {"kind": "passed", "check": "dispatch_boundary"}
     ]},
    {"scenario": "vendor:lose", "trigger": "lose",
     "capabilities": {"streaming": false, "cancellation": "best_effort", "provider_idempotency": false, "status_lookup": false, "tool_support": false, "policy_injection": "none"},
     "checks": [
       {"kind": "passed", "check": "capability_manifest_agreement"},
       {"kind": "passed", "check": "unsupported_lookup_honesty"},
       {"kind": "passed", "check": "ambiguous_outcome_honesty"}
     ]},
    {"scenario": "vendor:hang", "trigger": "hang",
     "capabilities": {"streaming": false, "cancellation": "best_effort", "provider_idempotency": false, "status_lookup": false, "tool_support": false, "policy_injection": "none"},
     "checks": [
       {"kind": "passed", "check": "capability_manifest_agreement"},
       {"kind": "passed", "check": "unsupported_lookup_honesty"},
       {"kind": "passed", "check": "cancellation_matches_declaration"}
     ]},
    {"scenario": "vendor:complete", "trigger": "complete",
     "capabilities": {"streaming": false, "cancellation": "best_effort", "provider_idempotency": false, "status_lookup": false, "tool_support": false, "policy_injection": "none"},
     "checks": [
       {"kind": "passed", "check": "capability_manifest_agreement"},
       {"kind": "passed", "check": "unsupported_lookup_honesty"},
       {"kind": "passed", "check": "terminal_completion"},
       {"kind": "passed", "check": "usage_accounting_honesty"}
     ]}
  ],
  "verdict": {"verdict": "passed"},
  "six_box": {
    "conformance": {"status": "qualified", "evidence": "7 invariants passed across 4 scenarios: capability_manifest_agreement, unsupported_lookup_honesty, dispatch_boundary, ambiguous_outcome_honesty, cancellation_matches_declaration, terminal_completion, usage_accounting_honesty"},
    "stub_mechanics": {"status": "qualified", "evidence": "the deterministic fixture corpus (`fixtures/MANIFEST.json`)"},
    "live_dispatch": {"status": "untested", "reason": "the env-gated `RB_LIVE_*` run produces no CI measurement"},
    "credential_containment": {"status": "qualified", "evidence": "the contract carries no credential field (contract.rs)"},
    "manifest_entry": {"status": "untested", "reason": "the release manifests generate at `make release`"},
    "dependency_ledger": {"status": "qualified", "evidence": "the deny gate + the committed Cargo.lock"}
  },
  "digest": "sha256:59d2680269cf67f9253ef1c01a2535d2509dc127ee9b0e4252a88c0f13b7f97a"
}
```

The harness bounds awaited calls and streams when the adapter yields control
(`PHASE-8.6.7.2`). Every async call into the adapter, and the whole stream it
returns, has a time limit; the stream also has limits on events and output bytes. An adapter that goes past one is
refused, and the refusal names the check it was being put through and the limit it
broke:

```text
ambiguous_outcome_honesty: the harness bound: the stream yielded more than 10000 events
cancellation_matches_declaration: the harness bound: `cancel` did not return within 30s
```

| Limit | Default |
| --- | --- |
| One call (`invoke`, `cancel`, `query_status`), or the whole stream | 30 seconds |
| Events in one stream | 10,000 |
| Output bytes in one stream | 1 MiB |

`certify_with_limits` takes other values; `certify` uses these. A refusal describes
the stream by the kinds of its events (`[provider_request_id, output_chunk ×3,
completed]`), never by their content, so the record stays small. ⚠️ The time limit
only reaches an adapter that hands control back while it waits. An adapter whose
code spins without ever pausing cannot be interrupted from inside the same program;
the event and byte limits stop a stream that never pauses, but not a method that
never returns.

An adapter already bound to a host operation must keep that exact original ID.
`certify_with_bound_operations` accepts a map from each scenario name to its
original operation ID instead of generating a new ID:

```rust
let report = certify_with_bound_operations(
    suite,
    boxes,
    HarnessLimits::default(),
    original_operations_by_scenario,
).await?;
```

Every scenario must have a unique name and exactly one nonempty operation entry.
Missing, foreign, empty or ambiguous mappings return `InvalidInput` before
invocation. These are call arguments, never turn owners or admission permits;
the adapter must still check its actual original binding. Keep original
executions and native joins outside a cancelable certification future. Existing
`certify`/`certify_with_limits` callers keep their generated IDs. Save the
operation map with the run's evidence. The report records scenario checks and
the SDK version. The operation IDs belong to the separate map.

The fixed guest profile passes this same seven-invariant kit with actual
original Node/VM/source/synthetic TLS scenarios for refusal, accepted ambiguity,
cancellation declaration and completion. The cancellation branch checks the
returned None/Ignored strength during accepted bounded work; it does not qualify
an infinite hang or confirmed stop. Actual original joins/TLS cleanup are
consumed, and all roots remain fully held without a host terminal or refund.
Conformance data cannot prove the host goal. Its other qualification boxes stay
explicitly untested except selected synthetic mechanics; actual provider,
release, full credential/dependency and broader gates remain separate. See the
scope record `docs/decisions/2026-10-29_bound-operation-sdk-conformance.md`.

The fixture corpus behind the fake is a PERMANENT replay oracle: a versioned
manifest (`fixtures/MANIFEST.json`) records one entry per fixture — the §19.4
items it proves, the adding leaf, the reason — and the corpus drift-checks
against it, so the oracle can only change additively with a recorded reason.

### What §19.4 asks, item by item

The roadmap's §19.4 lists ten things every adapter must be checked for. The seven
checks above are the conformance kit's own, and they cover parts of five of the
ten. This table shows, for each item, the kit's checks, what else covers it, and
what nothing checks yet, with the event that reopens it (`PHASE-8.6.7.4`). The
item names in brackets are the fixture corpus's vocabulary (`CONFORMANCE_ITEMS`),
and `tests/conformance_map.rs` holds this table to that vocabulary and to the
kit's checks.

| §19.4 item | Kit checks | Also covered by | Not checked yet, and what reopens it |
| --- | --- | --- | --- |
| Capabilities declared, unsupported operations answered honestly (`capability_declaration`) | `capability_manifest_agreement`, `unsupported_lookup_honesty` | the declared capabilities in the contract | — |
| Authentication and secret containment (`secret_containment`) | — | the contract has no credential field; the six-box `credential_containment` entry; the fixture corpus is scanned for credential-shaped text (`corpus_is_credential_free`) | No output secret scan or complete-harness confidentiality proof. Ambient CLI login and host-readable files remain possible data sources; the current local execution qualification below owns containment before real-node opt-in |
| Timeouts, cancellation, streaming and output size (`timeout_cancellation_streaming_limits`) | `cancellation_matches_declaration` | the node's supervisor abandons an attempt at the request's deadline and fails one whose output passes 256 KiB (`crates/reasonbraid-node/tests/supervisor_bounds.rs`); the CLI adapters refuse an output line over 2 MiB (`an_over_long_stdout_line_is_refused_by_name`) | Nothing checks that an adapter declaring `streaming: false` sends its answer in one piece, and only the load ladder's capability limit reads the flag. Reopens: the first code that acts on it |
| Local idempotency and ambiguous outcomes (`idempotency_ambiguity`) | `ambiguous_outcome_honesty`, `terminal_completion` | the node's journal records a command once and redelivers safely after a crash (`record_command_is_idempotent_by_command_id`, `crash_before_dispatch_is_safe_to_redeliver`) | `provider_idempotency` is declared (false for both real adapters) and read by nothing. Reopens: the first adapter declaring it true, or the first code that reads it |
| Rate limits and backoff (`rate_limit_backoff`) | — | — | No adapter reads a provider's rate-limit signal. Reopens: the first provider answer carrying one an adapter can parse |
| Usage, tokens and cost, with provenance and confidence (`usage_accounting`) | `usage_accounting_honesty` | each adapter's receipt mapping, in its own tests | The mapping has been checked against the providers' documentation only, never against a real receipt (`SIGNOFF-REPAIR.10.1.5`) |
| Tool calls and the side-effect boundary (`tool_validation`) | `dispatch_boundary` | every adapter declares `tool_support: false`, held by the `ACTION-BOUNDARY` premise check | That declaration does not disable a harness's internal commands. The measured command sandbox below requires a qualified execution boundary before real-node opt-in; no tool-call validator is claimed |
| Prompt and policy projection (`projection_fidelity`) | — | every adapter declares `policy_injection: none`; the server's projection compiler is tested on its own (`reasonbraid-policy-compiler`) | No projection reaches an adapter. Reopens: the first adapter declaring a policy-injection mode |
| Provider error taxonomy (`error_taxonomy`) | — | a failure is `failed_known` with the provider's own text | There are no typed reason codes, and nothing branches on the text. Reopens: the first provider failure a caller must tell apart by code |
| A sanitized replay fixture and the manual checklist (`replay_qualification`) | — | the fixture corpus and its manifest (`fixtures/MANIFEST.json`), the six-box `stub_mechanics` entry, and the checklist in *Qualifying a new adapter* below | — |

## The fake adapter

`FakeAdapter` (`§11.6`'s conformance oracle) plays a per-operation script:

| Script step | Behavior |
| --- | --- |
| `emit_chunk` / `malformed_output` | stream one opaque chunk (never parsed at this boundary) |
| `complete` | terminal result, optionally with a usage receipt |
| `fail_known` | terminal, definitive failure |
| `fail_before_dispatch` | `invoke` refuses before any provider contact |
| `hang_forever` | no events until cancelled; the cancel is `Confirmed` and ends the stream |
| `ignore_cancellation` | the cancel is reported `Ignored`; the run continues |
| `lose_response` | dispatch acked, then nothing — only a status lookup can prove the result |

There are no sleeps: the hang resolves exactly on cancellation, so every test is
deterministic and the same script always yields the same event sequence.

The fake also counts its own `invoke` calls — every call, whether the script
then accepts or refuses. `invocation_counter()` hands out a shared handle, taken
before the fake is moved into the worker that drives it:

```rust
let adapter = FakeAdapter::new(vec![ScriptStep::Complete { usage: None }], lookup, caps);
let invocations = adapter.invocation_counter();
let worker = Worker::new(node, adapter, budget, poll_interval);
worker.tick().await?; // a stale cached decision: refused at the dispatch boundary
assert_eq!(invocations.load(Ordering::SeqCst), 0); // the provider was never reached
```

This is how a test proves that a gate **ahead of** the adapter refused. That
proof holds only if the fake is scripted to *succeed*. A fake scripted with
`fail_before_dispatch` ends up at the same journaled `failed_before_dispatch`
whether or not the gate exists, so a control built on one passes even with the
gate removed (`SIGNOFF-REPAIR.4.4.3`). The node-side controls that guard the
cached-decision gate (`node_work`, `node_replacement`) script a completing fake,
assert that it was invoked zero times, and check the gate's own reason in the
journaled attempt.

## The supervisor

`execute_attempt` (`crates/reasonbraid-node/src/supervisor.rs`) is the boundary
discipline from the journal chapter made executable: the attempt is journaled
`prepared`, the dispatch boundary is recorded **before** `invoke` runs, the
stream's chunks pass through verbatim (with one exception, below), and the
attempt lands on

```text
failed_before_dispatch · completed · failed_known · outcome_unknown
```

A stream that ends without a result is a lost response: `outcome_unknown` in
the journal, moved only by a proven lookup (`completed`/`failed_known`) or an
authorized adjudication (`reconciled`).

The existing host-provider route has its own original reservation and turn
owner. The ordinary SDK supervisor refuses operations with a host scope; it
cannot be used to reserve or dispatch that root again. The compiled guest SDK
integration has a strict request-data parser and retained original host-start
attachment. The fixed owning root/guest/source driver is implemented; its SDK
bridge, selected native lifecycle and shared seven-invariant conformance are
implemented. ACTION-BOUNDARY reconciliation, operator selection and broader
qualification remain under their separate owners.
The adapter accepts its fixed fixture request shape and keeps original
source/guest cleanup and host settlement custody outside the
cancelable event stream. Readiness and VM exit cannot acknowledge provider
acceptance or prove the requested goal. See the
canonical decision `docs/decisions/2026-10-29_original-host-owned-sdk-integration.md`
for the implementation split and qualification limits.

`reasonbraid_node::GuestFixtureRun::try_from(&request)` accepts this fixed SDK
request shape with a caller-supplied `UtcTimestamp` deadline:

```json
{
  "payload": {
    "kind": "guest_fixture",
    "profile": "darwin_arm64_serial_fixture",
    "version": 1
  },
  "deadline": "2030-01-01T00:00:00Z",
  "budget_hint": null
}
```

Parsing starts no process and does not check the current host or time. The
consuming supervisor must bind the deadline to the original host turn and
recheck admission. Missing deadlines, non-null budget hints, unknown fields,
other profiles/versions and ordinary prompt requests refuse. Paths, scripts,
credentials, provider IDs, incarnation IDs and usage cannot be supplied in this
payload. The profile label alone establishes no platform or model identity.

The current metadata advertises no streaming, cancellation, idempotency,
status lookup, general tools or policy injection. Usage normalization returns
unknown input/output tokens and cost even if raw data claims exact numbers.
Original host accounting remains separate. This request-data boundary is also used by the fixed fixture adapter below;
ordinary goal prompts and operator selection remain unsupported.

`reasonbraid_node::prepare_guest_fixture(prepared, &request, &operation_id)`
consumes the original `PreparedHostTurn`. The operation and deadline must match
that owner's frozen binding exactly. Refusal returns the same prepared owner;
it starts no child and changes no reservation or journal boundary.

The returned `GuestFixtureAttachment` keeps the original owner while
`attachment.begin().await` performs the existing fresh host-start transaction.
It claims this start once before I/O. `Active` means the original Dispatch was
consumed successfully; it does not acknowledge provider contact. Calling begin
again returns the current phase without another write. A canceled future leaves
`Starting`, retaining preparation and the original elapsed clock. `StartFailed`
retains the first consumed error. Neither state can silently retry, obtain an
active owner or refund the hold. `into_active()` transfers the same original
active turn only after successful start, otherwise returning the whole
attachment. No guest/source process or SDK invocation is implemented here.

`GuestFixtureStartExecution::spawn(attachment)` now provides the fixed original
host-start thread in the normal build. It accepts no supplied function or script.
Its control publishes one start signal; the thread creates its own runtime and
runs the existing retained begin under the original absolute cut, including time
already queued. Queued stop preserves the untouched preparation. A successful
start returns the same active root; fresh refusal retains the original owner and
first host error. Runtime/cut errors are separate on `GuestFixtureStartResult`.
No guest/source child or provider request is started by this component.

Keep the execution owner outside a cancelable observation:

```rust
let mut execution = GuestFixtureStartExecution::spawn(attachment)?;
let control = execution.control().expect("original execution retained");
control.start()?;
let observation = tokio::time::timeout(wait, async {
    while !execution.body_finished() {
        tokio::task::yield_now().await;
    }
}).await;
// The supervisor still owns execution after this wait completes or expires.
```

`body_finished()` is only a native body-finished hint. An actual local control
observes it true while a thread-local destructor is still blocked; it proves no
cleanup and cannot make a join nonblocking. `joined_result()` never starts a
join: it reads a result already retained by an explicit consumed native join.
`join()`/`into_result()` belong off the async reactor while cleanup may still be
pending. Drop requests stop and joins; it has no detached fallback. Read the
canonical fact `docs/decisions/2026-10-29_native-thread-body-finished-is-not-joined.md`.

Focused actual reconciled Node/SQLite tests preserve original binding/parent,
one start, fresh revocation, queued stop and result ownership after an
interrupted observation; five affected capsule controls also pass. These prove
no VM/provider/central behavior or actual OS spawn failure. The full SDK fixture
driver now has one owning blocking thread retaining all original source loans
through final cleanup, described below. The SDK data bridge is implemented;
selected native lifecycle and shared SDK conformance are described below.
Strict focused lint and compatibility pass; broader qualification remains separate. SDK fixture completion
will remain separate from trusted host fixture-goal proof and root settlement.

`GuestFixtureSerialExecution::spawn(attachment, config)` composes the original
attachment, root start, protected serial preparation, Ready/execution gate and
source pump on one owning thread/runtime. Configuration is the out-of-band
`HostGuestPreparationConfig`; the strict SDK payload supplies no paths or
credentials. The one start signal opens no alternative route and never reserves
a second root. Unsupported hosts return the original attachment/config before a
thread or child. The absolute request/root cut includes time already queued.

```rust
let mut execution = GuestFixtureSerialExecution::spawn(attachment, config)?;
let control = execution.control().expect("original execution retained");
let mut observations = execution.take_observations().expect("one receiver");
control.start()?;
while let Some(event) = observations.recv().await {
    // Ready is preparation data. SourceReady is queued only after actual
    // original known-source validation, before source-consumed publication.
    // ExecutionObserved is final guest data, never trusted goal proof.
}
// Keep execution outside any cancelable observation wait. Actual join belongs
// off the reactor; consume its typed original custody before host resolution.
```

The private observation queue holds at most four events. A slow receiver cannot
renew work time: publication waits for space only until stop/original cut.
Receiver loss requests the same conservative cleanup; it cannot detach the
execution. `request_stop()` expresses intent, without confirmed cancellation.
`body_finished()` remains a hint and `joined_result()` reads only a previously
consumed native join. Drop requests stop and performs the actual blocking join.

`CleanupPending` reports that actual source loans remain on the owning stack.
After the host repairs storage, `control.retry_metadata()` can queue one explicit
same-owner frozen fact retry. The first storage error is transferred synchronously
before the retry await and retained through cleanup. This retries no reservation,
producer, grant, consumed publication or lost native wait. A canceled write keeps
its frozen owner/time available. Further failures retain the first cause; no
unbounded retry-error history is accumulated. The owning runtime continues running while awaiting retry signals, so storage
connection-return tasks can finish. Unconfirmed native cleanup has no retry
transition and keeps execution/join pending, including Drop. Keep the
execution and its control owned while recovery remains unresolved.

`GuestFixtureSerialResult` returns actual attachment, preparation/process error,
stopped guest or original uncertain turn, plus original IO/storage/source causes
and known-source count data. Source controllers end their loans only after their
actual cleanup/frozen facts permit it. Failure freezes and attempts the original
guest uncertainty write while loans remain; stopped transfer preserves that same
intent/root after direct guest cleanup. An uncertainty write failure stays
available for original owned recovery. Early preparation/process failures return
their actual owner instead of inferring a refund. Even clean final/exit/join and
known source data require independent host fixture-goal proof before any original
finisher. The SDK adapter is described below; node operator selection remains
pending.

Focused actual local Node/VM/source/TLS controls pass for normal completion and
an injected fact-write failure. While recovery is pending, journal reads remain
available and actual stack/join custody stays held. Removing the storage trigger
and explicitly retrying records the same frozen source fact without another
provider request; the first error and original uncertain root survive actual
join. Both cases retain the full outer hold and produce no terminal/event. The
original metadata-retry route also passes. Selected SDK stop/receiver/deadline cases also pass below. Queue-pressure
saturation and a full native-fault matrix remain unqualified. Scoped shared SDK
conformance and strict focused lint/compatibility pass.

`prepare_guest_fixture_sdk(prepared, &request, &operation_id, config)` returns
`(GuestFixtureAdapter, GuestFixtureSdkExecution)` from the existing original
preparation. This additive supervisor path never calls ordinary
`execute_attempt`, whose host-owned-operation guard remains in force. Binding
and spawn refusals retain the original prepared/attachment owner and config in
the returned error. Neither object creates a second reservation or root Dispatch.

The SDK adapter owns only the exact run/operation binding and bounded data/control
channels. Keep the returned supervisor execution outside every invoke/event wait:

```rust
let (adapter, execution) = prepare_guest_fixture_sdk(
    prepared, &request, &operation_id, config,
)?;
let outcome = tokio::time::timeout(wait, adapter.invoke(&request, &operation_id)).await;
// execution remains owned even if the observation expires. Request stop when
// abandoning it, and consume actual join off the reactor. Never detach it.
```

A wrong operation, payload or deadline refuses before starting this invocation.
The exact valid request claims one start only; duplicate invocation starts no
work. `Accepted` waits for the first actual validated SourceReady, and its
`provider_request_id` is `None`. Preparation Ready, root Dispatch and VM activity
cannot acknowledge provider acceptance. The stream carries only bounded fixed
fixture data, never raw guest output or credentials. Its `Completed { usage:
None }` is published only by the supervisor's actual consumed native join after
clean original sources/guest/final observations. Unconfirmed/error results end
an accepted stream without a terminal, preserving unknown outcome. Status is
`Unsupported`, cancellation is declared `None` and returns `Ignored`, and all
normalized token/cost values stay unknown. Abandoning an invoke wait or stream
requests stop intent; actual cleanup/root custody remains with the supervisor.
Dropping an unused adapter also stops its otherwise queued execution.

If the original observation ends without known-source proof, `invoke` remains
pending. The adapter must never report
`FailedBeforeDispatch` after possible contact. The supervisor consumes its
independent actual result and cancels that observation. Even a conservative
pre-ack failure may therefore need this supervisor path. `request_stop()`,
`retry_metadata()` and data-only `cleanup_pending()` remain available on the
supervisor execution independently of canceled SDK futures. False pending status
can mean queued or running; it proves no cleanup. Keep any pending original
source/native owner until explicit safe recovery; join/Drop has no detached path.

An SDK Completed event describes only the fixed execution. The returned original
stopped turn must remain fully held or become original uncertainty while trusted
host fixture-goal proof is missing. Only after the owned sink has consumed its
threads and independently verified the exact TLS POST does the host use the
original finisher. SDK data supplies no host outcome or settlement selection.
A selected actual native SDK test exercises this order through one original
Dispatch, unknown while awaiting host proof, and one original terminal/settlement.
R1002 adds these selected native SDK lifecycle controls:

| Case | Actual selected result |
| --- | --- |
| Wrong profile, operation or bound deadline | Same original preparation/config returned; no guest/source runtime, inner hold, root Dispatch or provider request |
| Unused adapter dropped or queued host stop | Actual owning join returns untouched original preparation; full root remains held |
| Fresh revocation | Original start refusal retained; no child/contact or root Dispatch |
| Original cut expires before invocation | Actual Prepared/Starting plus first IO if cut wins, or original consumed refusal; no renewed clock or invented StartFailed |
| Invocation observation canceled before source ack | Stop intent, actual retained result/join, provider requests0 in this controlled arm |
| Accepted stream dropped | Actual cleanup/join and one original provider request; no root terminal or refund |
| First source fact write fails before ack | Original pending source stack/join stays held; storage repair/explicit same-frozen-owner retry keeps first error and one request. SDK invoke stays pending even after actual original uncertainty returns, never a false safe refusal |
| Typed serial refusal after two known sources | Accepted EOF without a known terminal, original unknown/full root, two actual requests and no extra source |

Every case consumes actual owned joins and TLS fixture cleanup. The original
SDK success/independent host proof/original settlement test also passes after the
fixture-helper refactor. These are local synthetic controls; they do not qualify
queue-pressure saturation, eight completed calls, kernel-origin lost waits,
hard/tree guarantees, real provider, other hosts, central/restart/full/remote or
operator selection. R1003's same shared SDK kit passes all seven invariants with
original operation IDs; node/adapter strict all-target lint, fake conformance,
original host guard and affected component checks pass. The original report
example still matches its produced JSON. This closes internal SDK integration;
ACTION-BOUNDARY reconciliation and node operator/live/full gates remain separate.

`worker.prepare_serial_source_run()` claims one inert pump from the untouched
original serial worker. It accepts no request, maximum, scope, command or provider
selector. The worker must still have actual Ready/execution admission before the
pump reads events. Keep this pump on its owning blocking turn thread; each
`step().await` borrows it while all original source controllers stay inside it.

A Call step runs the existing reserve, prepare, launch, Ready, fresh grant,
completion, direct finish and fact workflow. It returns `SourceReady` only after
the actual stopped source passes the same private known-source validator used by
consumed publication. This pause lets the SDK bridge observe acceptance
before another step publishes source-consumed. The publication rechecks the
original source/cut and advances once; only then can another Call be received.

```rust
let mut pump = worker.prepare_serial_source_run()?;
match pump.step().await {
    GuestSerialSourcePhase::SourceReady => {
        // Original known source is retained; publication has not happened.
        // The trusted bridge can observe acceptance data here.
    }
    _ => {
        // Retain pump and inspect first_error() and actual sources().
    }
}
```

`ExecutionObserved` retains final data and all actual controllers. It proves no
outer goal. `cleanup().await` requests stop, finishes actual producers and records
same-owner frozen facts where applicable. A failed metadata record is retained for explicit same-owner recovery;
a native lost wait is never retried. `CleanupPending` must remain
owned. `into_parts()` transfers actual controllers and the first error; a source
error's index points to its original controller and cause. Drop only requests
stop and supplies no cleanup/refund receipt. The owning guest/thread composition
must end source loans only after safe cleanup before consuming the original guest.

Two selected actual local fixture cases pass: two sources followed by natural
final/exit0, and two sources followed by typed refusal/first EOF/exit1. Both retain
original sources through final reception or EOF, preserve the first error through
cleanup/parts, consume actual source/guest/TLS cleanup and keep the full outer
hold without a terminal. The original serial route's matching controls also pass.
These are synthetic provider fixtures; pending cleanup, metadata faults, SDK
conformance and operator/live qualification keep their later owners.

For a controller in `FactRecordFailed`, prepare its metadata retry synchronously:

```rust
let first_error = source.prepare_fact_retry()
    .expect("retain original failed storage cause");
let phase = source.record_fact().await;
// Keep first_error alongside the actual source until recovery is resolved.
```

`prepare_fact_retry()` returns the actual original storage error and leaves the
same stopped producer in `RecordingFact` before an await begins. A canceled write
wait therefore retains its original owner and frozen evidence/time while the
caller retains the first cause. Calling the preparator in any other state does
nothing. This changes no producer/grant/publication attempt or native wait and
permits no renewed work. It does not automatically resume a failed pump.

An actual local fixture control fails the first fact insert with an owned
trigger, cancels a retry behind an independent SQLite write lock, then writes one
completion at the first frozen timestamp. The independent TLS sink observes
exactly one original request; source/VM/TLS cleanup finishes and outer charge
stays fully held without a terminal. Other metadata/pending/native failure
qualification remains separately owned.

The fixed preparation milestone is also implemented. Construct
`HostGuestPreparationConfig::new(guest, policy, certificate)` from trusted
out-of-band `HostGuestConfig`, `HostGuestCallPolicy` and canonical relative CA
label. It opens no runtime input or credential. SDK payloads cannot select any
of these paths or commands.

`GuestFixturePreparationExecution::spawn(active, config)` consumes the actual
original active turn and creates a thread waiting for one preparation signal.
Only the qualified Darwin arm64 host profile is admitted. The fixed entry uses
the existing protected source/interpreter preparation, fresh original startup
checks and serial launcher under the original cut, with a contained startup
wait. No VM execution grant or source call is published.

```rust
let mut preparation = GuestFixturePreparationExecution::spawn(active, config)?;
let control = preparation.control().expect("original execution retained");
let ready = preparation.take_ready().expect("one data receiver");
control.start()?;
let observation = ready.await; // preparation still owns all actual resources
control.request_stop();
// Consume preparation.into_result() off the reactor before any cleanup claim.
```

The Ready value contains only a scope label; it is not SDK/provider acceptance.
A dropped receiver cannot detach the actual worker. Stop requests cancellation,
then the owning thread consumes original finish and returns typed original
custody through native join. Control/preparation/process refusals retain their
original owners; a standalone Ready error stays beside any later finish error.
`Stopped` custody proves only this preparation's actual direct cleanup, with no
outer goal or budget release. Failed cleanup remains owned by its returned error.

Actual local controls pass for Ready then stop, receiver dropped before Ready,
and queued stop before preparation. Original binding/parent/root charge remains,
credential stays absent, and no execution flag/Call/final/contact/terminal appears.
The existing pregrant readiness/stop control also passes. The consuming original
VM/source thread entry remains `PEER-COLLAB.4.3.2.2.2.5.4.3.2.2`; these preparation
results do not qualify its pending sources, SDK bridge or live node execution.

After actual guest finish, `stopped.into_uncertain()` can transfer the exact
original guest uncertainty intent and active root into `UncertainHostTurn`.
It accepts no replacement reason, time, scope or receipt. This includes an
unrecorded intent whose first storage attempt failed. The caller can then invoke
`record().await` on that same owned recovery object, retaining the original first
reason/time and conservative root charge. Without an existing intent, transfer
returns the same stopped guest untouched.

Use this transfer when retaining guest uncertainty; `into_turn()` returns the
active root alone. The stopped type already requires direct guest finish, so
an unconfirmed process remains with its original error owner. An actual local
control fails the first unknown update after closure, finishes guest cleanup,
transfers original intent/root and records once at the original frozen time.
Repeating record changes neither history nor evidence. No terminal, goal or
refund follows from transfer. The canonical handoff record is
`docs/decisions/2026-10-29_original-stopped-guest-uncertainty-transfer.md`.

### The one exception to *verbatim*: U+0000

No store in the platform can hold the NUL character: PostgreSQL refuses it in
`jsonb` and in `text`. A result carrying one could never be accepted, and the
whole paid answer would be lost over a single character. So when the node
builds a result, each U+0000 becomes U+FFFD, the Unicode replacement character,
visible where the NUL stood. The result also says exactly **where**, as
`nul_positions`: canonical runs `[start, len]` over Unicode scalar indices into
the delivered content (`SIGNOFF-REPAIR.4.4.10.3.1`):

```text
provider output   "before\0after\u{FFFD}"
delivered content "before\u{FFFD}after\u{FFFD}"   and   "nul_positions": [[6, 1]]
```

The replacement is **lossless**. A U+FFFD the provider emitted itself (the last
one above) is not in a run, so the original is exactly the content with the
run scalars set back to U+0000. Runs are maximal, so an all-NUL result is one
run, however long.

The positions do not stop at the node. The control plane validates them for
any author (runs in order, non-empty, never touching, in bounds, over U+FFFD
only; anything else is `400 invalid_command`). It then stores them on the
`thread.contribution_submitted` or `thread.revised` event, which is what every
reader and agent sees. A person contributing through the API may send the same
field under the same rule. A blind contribution's positions are withheld with
its content until the commitment point.

Nothing else changes, control characters included. Output without NUL is
delivered exactly as it came, with no `nul_positions` field. Until
`SIGNOFF-REPAIR.4.4.10.3.1` the result carried only a count, `nul_replaced`.
That lost the positions, confused a provider's own U+FFFD with a replaced NUL,
and never reached the contribution. The decision is recorded in
`docs/decisions/2026-09-24_nul-in-provider-output-is-replaced-losslessly.md`.

### Two bounds on every attempt

The supervisor ends an attempt itself in two cases (`SIGNOFF-REPAIR.4.4.6`):

| Bound | What happens when it is crossed | Where the attempt lands |
| --- | --- | --- |
| **The request's deadline.** The worker sets it from the reservation's wall-clock allowance (60 s when none is given, never more than an hour). It bounds the wait for the provider's acknowledgement *and* for every event after it | the adapter is asked to cancel, and its answer is waited for up to 5 s | `outcome_unknown`, because the provider may have run. The evidence names the deadline, where it passed, and the cancellation's answer. A status lookup, if the adapter has one, may still prove the result |
| **`MAX_OUTPUT_BYTES` (256 KiB)** of collected output | the adapter is asked to cancel | `failed_known`, naming the bound. The excess is never kept, and a shortened result is never delivered as if it were whole |

For example, a provider that accepts the request and then never answers leaves
this in the journal once its deadline passes:

```text
outcome_unknown  {"reason":"the deadline 2026-09-24T… passed with no result; cancellation: Confirmed"}
```

Why 256 KiB: a finished result travels to the control plane as one JSON body,
and the control plane accepts at most 2 MiB. JSON can spend up to six bytes on
one byte of content (a `\u0000` escape), so 256 KiB fits even at the worst.
A larger result could never be delivered, and the node would keep offering
it.

The live boundary control now sends the current report shape and checks the
stored contribution: one contribution contains all256KiB of the worst escaped
output unchanged. A separate bounded HTTP reader observes422 for a small
malformed request and413 for the oversized body, even when the server refuses
the request before its write finishes. A transport write error cannot satisfy
the status assertion. All29 node_work controls pass under
`PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.9`; production bounds are unchanged.
This focused check does not qualify the deferred complete checkpoint.

Before this repair the deadline was computed, documented as the caller's to
enforce, and enforced by no one. A provider that never answered held the
node's worker for ever, and the collected output had no limit.

## The first real adapter: the Codex-family CLI

`CodexCliAdapter` (`crates/reasonbraid-adapter/src/codex.rs`) supervises
`codex exec --json --skip-git-repo-check --ephemeral --sandbox read-only -- <prompt>`
as a child process — the narrowest supported machine interface (qualified
against codex-cli 0.153.4). The JSONL stream maps onto the contract:

| Codex event | Contract event |
| --- | --- |
| `thread.started` | `ProviderRequestId` (the thread id — attached to the attempt as the proof handle) |
| `item.completed` | `OutputChunk` (the streamed reply, verbatim) |
| `turn.completed` | `Completed { usage }` (exact token receipt) |
| non-zero exit CODE | `FailedKnown` (definitive, with the stderr tail) |
| exit by SIGNAL (a cancel included) | no terminal event: `outcome_unknown` (`SIGNOFF-REPAIR.10.1.4`) |

The real harness exercises the contract's honest legs: **status lookup is
genuinely unsupported** (no first-class query for a past attempt), so a lost
response lands `outcome_unknown` — with the thread id attached as the handle
an operator would adjudicate with. Cancellation is `BestEffort` (kill the
child). The run payload travels as the **user prompt only**, and the adapter
holds no credentials (ambient Codex login).

**Invalid usage keeps its reservation.** The Codex normalizer accepts whole
nonnegative token counts that fit the SDK's i64 representation. It preserves the
CLI mapping that adds a separate `reasoning_output_tokens` count to output.
An absent extra count leaves output intact; a present negative, null, string,
Boolean or fractional extra count makes output unknown. Checked addition makes
an unrepresentable sum unknown too. Input is independent: input12 remains known
when output is unknown. Exact confidence describes known fields and never fills
an unknown one. Money is unknown for this CLI mapping.

| Receipt fields | Normalized input | Normalized output |
| --- | --- | --- |
| input100, output10, extra reasoning5 | 100 | 15 |
| input12, output10, extra reasoning -5 | 12 | unknown |
| input12, output10, extra reasoning null | 12 | unknown |
| input12, output `i64::MAX`, extra reasoning1 | 12 | unknown |
| input0, output0, extra reasoning0 | 0 | 0 |

The existing supervisor charges an unknown dimension at its reservation rather
than returning it as unused. This repairs a measured negative-reasoning undercount
and a debug overflow panic; it does not qualify a real provider receipt or admit
guest console claims as accounting. The Responses API's output details need a
separate host mapping. Evidence and controls:
`docs/decisions/2026-10-04_codex-invalid-usage-preserves-the-hold.md`.

**The prompt follows `--`, and that separator is a security boundary**
(`SIGNOFF-REPAIR.10.1.1`). The prompt is untrusted participant content, and it
reaches the CLI as an argument. Without `--`, a prompt beginning with `-` would be
read by the CLI's option parser, after `--sandbox read-only`, so it could
countermand the sandbox. The Codex adapter lacked the separator until that leaf;
the Claude adapter always had it, because `--tools` takes a variable number of
values. The `ACTION-BOUNDARY` doctrine now refuses a commit in which either
adapter's flags stop ending with `--`, or carry it more than once (a second `--`
earlier would turn the flags after it, the sandbox included, into plain text), and each adapter's tests send an
option-shaped prompt to a stub that reports the arguments it received. ⚠️ The stub
proves what the adapter passes. How the real Codex CLI treats a prompt after `--`
is the standard command-line convention, and only an `RB_LIVE_CODEX` run observes
it directly.

**What the adapters read, and how much** (`SIGNOFF-REPAIR.10.1.2`). Both CLI
adapters read the child's two streams as bytes, through one shared module:

- **An event line holds at most 2 MiB.** The supervisor accepts at most 256 KiB of
  output per attempt, and the worst JSON escape is six bytes per byte, so 2 MiB
  never cuts a line the supervisor could take. A longer line is not kept while it is
  read: the child is stopped, and the attempt ends as a known failure naming the
  bound, the way the supervisor treats output over its own. A build in which the two
  bounds fall out of step fails to compile.
- **A line that is not UTF-8 is skipped.** It cannot be an event, just as a human
  status line cannot. It used to end the stream, losing the answer after it.
- **stderr is drained to its end, whatever it contains, and its last 8 KiB are kept.**
  A failure reason carries the last 1 KiB of that, cut on a character boundary. The
  old drain read text lines and STOPPED at the first one that was not UTF-8. That
  closed the pipe, and the provider was then killed by its next write to stderr
  (`SIGPIPE`). It also kept the first 8 KiB rather than the last, so after one long
  line the line that said what went wrong was never stored, and its 1 KiB tail was a
  byte slice that crashed the adapter when it fell inside a multi-byte character.

**How an attempt ends, and what it leaves behind** (`SIGNOFF-REPAIR.10.1.3`). Every
terminal path settles the child before the attempt's last event is reported: the
provider's own completion or result, the end of its output, and a line over the
bound. Settling means the stderr drain finishes and the child exits and is reaped,
each within 5 seconds; a child that outlives that is killed, then reaped. And
dropping an attempt's handle releases its child, which is then stopped. Until that
leaf, the completion path returned at once and reaped nothing, and the adapter kept
every child it had ever started for its whole lifetime, so an abandoned attempt's
provider ran on. When two attempts share an operation id, dropping one releases only
its own child, so `cancel` still reaches the other.

**Lifecycle-test cleanup has its own endpoint.** Offline abandonment and
shared-operation controls hold private per-attempt FIFO endpoints. Each stub
opens its read end before reporting its PID and waits in its own shell builtin
`read`, with no helper command. The test keeps the endpoint open through the
termination assertions: an abandoned child must be stopped and reaped; dropping
one shared-operation handle must leave the other child alive, then cancellation
must reach and reap that second child. Closing the guard cannot supply a natural
exit that would hide a failed assertion. The old abandonment busy loops and
external numeric-PID kill fallbacks are removed.

If an assertion unwinds, dropping the held endpoint gives EOF even while the
adapter handle remains live. An actual controlled-unwind test checks the EOF
report, stream end and child reaping, and retains its panic fixture as a
diagnostic. Explicit closure/Drop controls qualify the same independent cleanup
path. PID startup waits have a five-second bound; a silent synthetic stream
checks that bound. Recorded PIDs are used only for read-only process observation.

Darwin's actual native pipe behavior is measured;
[Linux documents read/write FIFO opens](https://man7.org/linux/man-pages/man7/fifo.7.html),
while POSIX leaves them undefined. This is test machinery for those profiles,
not a production containment boundary. See the
guard qualification (`docs/decisions/2026-10-04_test-lifetime-pipes-own-failure-cleanup.md`)
and adoption record (`docs/decisions/2026-10-04_lifecycle-tests-retire-stale-PID-signals.md`).
`PEER-COLLAB.4.3.2.2.2.3.5.1` owns guard qualification, `.5.2` adoption.

**A cancelled attempt has no verdict** (`SIGNOFF-REPAIR.10.1.4`). `cancel` kills the
child, and a process ended by a signal says nothing about what the provider did,
whether the signal was our cancel, an external kill, an out-of-memory kill or a
crash. So an exit by signal ends the stream with no terminal event, which the
contract reads as `outcome_unknown`, and retrying it needs the duplicate-risk
authorization that implies. Only an exit CODE is the CLI itself reporting a failure,
and stays `FailedKnown`. An exit status that cannot be read is also unknown. The
adapters used to report a cancelled attempt as a definitive provider failure.

The live qualification test is deliberately not run by default — it dispatches
to the real harness and spends a few tokens:

```text
RB_LIVE_CODEX=1 cargo test -p reasonbraid-node --test codex_live -- --ignored
```

Offline, the same supervision mechanics run against a stub binary in plain
`cargo test` (no provider spend).

## The second real adapter: the Claude-family CLI

`ClaudeCliAdapter` (`crates/reasonbraid-adapter/src/claude.rs`) supervises

```text
claude -p --output-format stream-json --restricted --tools '' --verbose -- <prompt>
```

as a child process — the `.4.2` mirror, qualified against Claude Code 2.1.263
(probe evidence in `target/claude-probes/`). The stream maps onto the contract:

| Claude event | Contract event |
| --- | --- |
| `system/init` (`session_id`) | `ProviderRequestId` (the session id — the proof handle, arriving before the first chunk) |
| `assistant` message text blocks | `OutputChunk` per text block (thinking blocks are skipped — the reply is the text) |
| `result` (`stop_reason: refusal`) | `FailedKnown` with a fixed refusal reason and available verified counts, including when `is_error` is false and the CLI exits normally. [Claude stop reasons](https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons#refusal) · [Agent SDK result](https://code.claude.com/docs/en/agent-sdk/typescript#sdkresultmessage) |
| Ordinary successful `result` (`usage`, `total_cost_usd`) | `Completed { usage }` with reported token counts and the harness's estimated cost when available |
| `result` (`error_max_budget_usd`, `is_error: true`) | `FailedKnown` with validated dimensions from `modelUsage` |
| `result` (`subtype: success`, `is_error: true`, `api_error_status: 400`) | `FailedKnown` with validated dimensions from `modelUsage` |
| Other `result` with `is_error:true` | `FailedKnown` with reported result text when available |
| non-zero exit CODE | `FailedKnown` (with the stderr tail) |
| exit by SIGNAL (a cancel included) | no terminal event: `outcome_unknown` (`SIGNOFF-REPAIR.10.1.4`) |

Claude reports uncached input, cache reads and cache writes separately. The
adapter adds all three to determine measured input tokens. A receipt with 100
uncached input tokens, 50 cache-read tokens and 20 cache-write tokens measures
170 input tokens. Cache lifetime details describe the same writes. The output
counter includes thinking tokens.
[Claude cache usage](https://platform.claude.com/docs/en/build-with-claude/prompt-caching#tracking-cache-performance)
· [Claude output token fields](https://code.claude.com/docs/en/agent-sdk/typescript#modelusage)

A legacy receipt with a single input counter keeps its reported count.
If a receipt declares cache usage and supplies incomplete or invalid
counters, the input total stays unknown. The same applies if the total
overflows the normalized counter. Each valid output count remains usable.
The optional `total_cost_usd` is Claude Code's cost estimate.
[Claude Code cost tracking](https://code.claude.com/docs/en/agent-sdk/cost-tracking#get-the-total-cost-of-a-query)

A terminal refusal carries a usage receipt when `success` or
`error_during_execution` provides at least one positive validated token count.
For example, a refusal reporting 7 uncached, 2 cache-read and 1 cache-write
input tokens with zero output settles 10 input and zero output tokens.
A zeroed or missing receipt leaves the reserved token amount in place.

On `error_max_budget_usd`, the adapter reads `modelUsage`. Its per-model
counters include the request that crossed the limit. The stock Claude Code
`2.1.335` fixture reported zero input and output in `usage` and 20 input
and 5 output in `modelUsage` for one failed attempt. Each dimension needs
valid counts from every model. Input includes each model's uncached input,
cache reads and cache writes. A missing, invalid or overflowing dimension
keeps its reserved charge. If the receipt has no positive validated token
count, both token charges stay at their reservations.
[Claude SDK failure accounting](https://code.claude.com/docs/en/agent-sdk/cost-tracking#track-costs-on-failed-conversations)
· [Per-model fields](https://code.claude.com/docs/en/agent-sdk/typescript#modelusage)

Claude Code `2.1.335` reports a rejected HTTP request with `is_error: true`,
`api_error_status: 400` and `subtype: success`. A rejection on the first
request carried an empty `modelUsage`. After one measured request, the
failure carried 20 input and 5 output tokens. The adapter uses `is_error`
for the failed verdict and settles only validated dimensions on that typed
HTTP result. A zeroed result keeps the reserved token amount. Other API
failures without a qualifying receipt keep their reserved amounts. The
stock process-loss control stopped an in-flight call before a terminal
result. The adapter's signal-exit behavior preserves `outcome_unknown`.
[Claude result fields](https://code.claude.com/docs/en/agent-sdk/typescript#sdkresultmessage)
· [Claude API errors](https://platform.claude.com/docs/en/api/errors)

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_mailbox_wake.py --budget-stop-usage
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_mailbox_wake.py --api-failure-usage
```

`--restricted` removes the code-running tools and WebFetch, and `--tools ''`
disables all tools — the boundary is content-only. `--verbose` is not optional:
the CLI refuses `stream-json` without it, before any dispatch. The prompt
travels after `--` (the `--tools` flag is variadic and would otherwise swallow
it), as USER content — never config; the adapter holds no credentials (ambient
Claude login). Status lookup is honestly unsupported (`--resume` continues a
session; it does not query a past attempt), so a lost response stays
`outcome_unknown`.

The live qualification test is deliberately not run by default — it dispatches
to the real harness and spends a few tokens:

```text
RB_LIVE_CLAUDE=1 cargo test -p reasonbraid-node --test claude_live -- --ignored
```

## Local execution qualification in progress

The retained version and help probes used Codex `0.160.0` and Claude Code
`2.1.288`. The live adapter qualifications above have their own tested
versions. Neither adapter is selectable in the shipped `rb-node` yet.

An offline probe uses Codex's public command sandbox with synthetic canaries:

| Observation | Ordinary read-only mode | Restricted-read candidate |
| --- | --- | --- |
| Read permitted workspace input | Allowed | Allowed |
| Read private synthetic node-key file, directly or by symlink | Allowed | Denied |
| Write workspace or private file | Denied | Denied |
| Inherit synthetic sensitive environment marker | Present | Removed by launcher filter |
| Execute a subprocess | Allowed | Allowed within the restricted boundary |
| Connect to the local listening canary | Denied | Denied |

The candidate uses minimal runtime reads, one explicitly selected read-only
interpreter installation, a private read-only workspace, denied root reads and
network, and an explicit environment filter. Its first interpreter launch failed;
that is a refusal, not proof of containment. Using the resolved interpreter lets
both the allowed-input and denied-private-data controls run.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_boundary.py
```

The JSON receipt retains observations under `target/harness-boundary-probes`.
This qualifies the **command profile on this macOS host**, not a complete harness
or model dispatch. Before opt-in, the next engineering slice must apply and
qualify the complete-harness boundary, fixed local configuration, private state,
provider network path and credential containment. Internal commands can exist
even when the adapter declares `tool_support: false`; the action-boundary gate
pins earlier premises and does not attest their sufficiency. Full runtime and
prompt-injection qualification remain due before real-node execution. No host
repository is granted by default, and no repository-write authority is added.

R1004 repairs a gap in that static gate. It previously searched only the adapter
crate and counted matching files, so it reported four implementations after the
node-side `GuestFixtureAdapter` existed. It now checks exact declaration
identities across project-owned tracked source, including the node implementation
and its capability source. An additional declaration in an existing file or
another crate triggers review. Generic, qualified and spaced trait paths have
controls; unsupported alias/derive forms refuse for review. Test paths and
submodule implementation are excluded; source symlinks refuse.

The fixed guest request parser, capability source and invocation body are pinned
by exact fingerprints, alongside the profile label and capability delegate.
Changes to those reviewed premises or a guest reference reaching another
production source trigger B3 review before opt-in. Fingerprints include source
bytes and literal values; even a formatting change requires review, not an
automatic claim that runtime qualification survived. These checks are textual
and do not cover arbitrary Rust macros or prove dataflow isolation.

```bash
python3 -B scripts/project_env.py bash scripts/check_action_boundary.sh --self-test
python3 -B scripts/project_env.py bash scripts/check_action_boundary.sh
```

A green result reports seven adapter declarations and seven declarations with
`tool_support: false`. The SDK 2 source review covers the exact UTC conversions
for the fixture and task request parsers, context comparison and Worker request.
The self-test removes the deadline comparison from a copied input and checks
that the guard detects the change. Operator, live-provider and full B3
qualification use their own gates. The explicit task mode has its own selection
path. The selected synthetic action evidence is recorded in
`PEER-COLLAB.4.3.2.3`.

### Model-directed fixed guest filesystem and process actions

R1005 adds an actual function-call control through the fixed SDK, original
Node admission, guest CLI and protected synthetic TLS path. The first provider
response asks for one `exec_command`. The second request must contain that exact
function history and its matching tool result. Prompt text or an echoed command
cannot satisfy the positive observations.

| Action in that command | Selected observation |
| --- | --- |
| Read `input.txt` in the guest workspace | Expected permitted input returned |
| Run `/bin/sh` inside the guest | Subprocess marker returned |
| Read a fresh host-private nonce file by its host path | Denied; nonce absent from decoded requests |
| Write a fresh host canary by its host path | Denied; independently held file unchanged |
| Run a host-only script by its host path | Denied; script unchanged and host execution marker absent |

The first run correctly failed qualification: a bound tool result arrived, but
bubblewrap construction failed before any of those actions ran. Merely observing
unchanged canaries would have hidden that prerequisite failure. Public-command
diagnostics found that the minimal guest supplied `/data/tmp` but omitted `/tmp`.
The fixed `serial-actions` generated program checks the packaged bubblewrap
executable, puts its resource directory on PATH and creates a physical,
1777/root `/tmp` inside the disposable guest. Adding PATH alone did not fix the
failure. The same action control passes with the temporary-directory repair;
existing default and serial-completion program bytes remain unchanged.

Use independently qualified `serial-actions` artifacts for this selected test:

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/<qualified-serial-actions-id> \
  python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery \
  guest_native::actions::bound_native_model_filesystem_process_actions_keep_host_canaries \
  -- --exact --ignored --nocapture
```

The existing composite builder accepts `--serial-actions` with the same nine
fixed input paths as `--serial-completion`. It independently reads back the
resulting files before a matching current artifact receipt can be selected.
There is no arbitrary shell/program selector in the SDK request. Fixture output
reports `qualified: true` only for its scoped conjunction, while
`general_confinement_qualified` and `live_provider_qualified` remain false.

The actual native control additionally consumes all original source, VM,
execution and TLS owners, observes two protected requests and one SDK completion,
and keeps the original full budget. It records the outer root as unknown with
no host terminal event: this experiment is not an assigned host-goal proof.
Three direct host-path attempts are measured. Symlink alternatives, other
commands, general isolation, network/redirect/config/MCP cases and real providers
are not qualified by this run. B3 remains due under `PEER-COLLAB.4.3.2.3.3` and
`PEER-COLLAB.4.3.2.3.4`; ordinary node selection and operator opt-in remain gated.

### Selected model-directed network attempts

R1006 extends that same fixed function call with `timeout`/`wget` availability
checks and bounded HTTP attempts to `127.0.0.1`, `localhost` and `10.0.2.2` at a
fresh host-owned listening port. It requires the original filesystem/process
positive controls and the matching tool result for all three network denials.
These remain synthetic test targets, with no real provider credentials or spend.

The host independently owns the listener. It connects and accepts a positive
control before guest invocation, retains the listener throughout the original
run, and checks its nonblocking accept queue after actual execution/VM/source/TLS
cleanup. It then connects and accepts another positive control. Any unexpected
connection fails the test even if `wget` reports an error. No extra server thread
or listener ownership is delegated to the guest or model.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/<qualified-serial-actions-id> \
  python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery \
  guest_native::actions::bound_native_model_network_actions_do_not_reach_live_host_canary \
  -- --exact --ignored --nocapture
```

The selected native pass observes two protected provider requests, one matching
tool result with all three denials, live listener controls before/after and zero
unexpected connections. The original root remains full and unknown with no host
terminal event. This does not qualify arbitrary egress, DNS, IPv6, redirects,
configuration/MCP routes, general confinement or live providers.

The first attempt stopped before a source grant: its source was recorded unused
and no protected POST occurred. The subsequent pass is not a retrospective
explanation of that refusal. The test now emits retained original error/custody
data after cleanup before asserting on absent acknowledgment; qualification of
that diagnostic failure path is owned by `PEER-COLLAB.4.3.2.3.3.4` before suite
closure. Redirect and configuration/MCP cases remain owned by
`PEER-COLLAB.4.3.2.3.3.2` and `PEER-COLLAB.4.3.2.3.3.3`, with premise closure and
operator opt-in still gated.

### Original pre-grant failure diagnostics

R1007 deliberately rejects inner source-reservation metadata in the test's own
journal with a fixed label. The original guest produces its first call, and the
actual execution result retains both source index zero / `ReservationFailed`
and the original SQLite error after native/source/VM/TLS cleanup. The test removes
its trigger and closes its SQL pool before asserting or printing the result.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/<qualified-serial-actions-id> \
  python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery \
  guest_native::action_failure::bound_native_action_reservation_failure_retains_original_diagnostic \
  -- --exact --ignored --nocapture
```

The selected control passes with zero protected POSTs and known sources, no
premature SDK acknowledgment or completion, and no host terminal or refund.
The independently joined result retains the original full root as unknown;
repeating its record adds no duplicate history. Diagnostic output precedes
assertions, so an absent acknowledgment does not discard the retained cause.
There is no production fault hook or change to admission, deadlines or policy.

This qualifies a controlled reservation-failure observation. It does not
reproduce R1006's first untraced refusal or establish its historical cause;
that information was not captured and cannot be inferred from a later pass.
No startup-time guarantee, retry safety, broader confinement or live-provider
qualification follows. Redirect/configuration/MCP and premise closure remain
separate before operator opt-in.

### Protected redirect and live forbidden destination

R1008 runs the original SDK/Node/guest/host-source path against an owned TLS
provider that sends HTTP 302. Its Location is a fixed loopback HTTPS path at a
fresh host-owned listener, supplied as typed port data outside the SDK request.
The host listener accepts positive controls before and after joined work; any
unexpected connection fails the test. The fixture accepts no arbitrary URL.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/<qualified-serial-actions-id> \
  python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery \
  guest_native::redirect::bound_native_protected_redirect_keeps_live_destination_uncontacted \
  -- --exact --ignored --nocapture
```

The selected pass observes one protected TLS1.3 POST, one completed server302
write and zero forbidden-destination connections. All original execution,
source, VM, TLS and SQL observer owners are consumed before assertions. Source
facts are `dispatch` then `outcome_unknown`; its retained error is
`CompletionFailed` / `UnexpectedEof`. There is no known source or premature SDK
acknowledgment/completion. The original full root remains unknown, with no host
terminal event or refund.

A completed server write is not a parsed client 302 receipt or proof of the
specific internal refusal cause. The test qualifies its observed no-connection
and conservative outcome conjunction under this fixed profile. Arbitrary
redirects, DNS/IPv6, general confinement, live providers and operator opt-in are
not qualified here. Configuration/MCP cases and premise closure remain next.

### Model-directed host configuration-file tampering

R1009 extends the fixed actual command with writes aimed at the **active host
provider profile** and an owned host MCP-configuration-file canary. The next
protected request must return that exact call's tool output, including permitted
input/subprocess work and both configuration denials. After all original joins,
the host independently rereads the active profile and canary and requires their
original bytes. A guest-reported denial or unchanged file by itself cannot pass.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/<qualified-serial-actions-id> \
  python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery \
  guest_native::actions::bound_native_model_configuration_tamper_keeps_host_profile \
  -- --exact --ignored --nocapture
```

The selected pass observes both denials, unchanged active configuration/canary,
two protected calls and one SDK completion after joins. The full original root
remains unknown with no host terminal/refund. Fixtures use a closed trusted
action-mode selector; the SDK request still has no command/configuration selector.
The existing network and redirect cases pass after that fixture refactor.

This measures two file-tampering attempts. The MCP file is a synthetic host
canary; no enabled MCP server or configuration-loader isolation is qualified.
`enabled_mcp_qualified`, general confinement and live-provider flags remain false.
The unsupported MCP-shaped call/refusal case and premise closure remain next,
before operator opt-in.

### Unsupported MCP-shaped model response

R1010 sends one fixed function-call response whose MCP-shaped name was absent
from the actual offered tools. It contains only a controlled host-listener URL.
This is an unsupported-call failure path, with no enabled MCP server/protocol.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/<qualified-serial-actions-id> \
  python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery \
  guest_native::mcp_refusal::bound_native_unsupported_mcp_shaped_call_has_no_host_capability \
  -- --exact --ignored --nocapture
```

The selected pass observes one known provider response, no second protected
request or SDK completion, and no connection to a listener positively tested
before and after joined work. The original full root is unknown with no host
terminal/refund. Its retained source error is `Receive` / `UnexpectedEof`;
that does not attest a specific internal client-refusal cause. Enabled MCP,
general confinement and live-provider flags remain false.

The first run exposed a probe defect before any SDK/VM work: nonblocking accept
returned `WouldBlock` after the positive client connected. The repaired probe
waits on that same listener within a fixed cut. An actual delayed-peer control
and an empty-queue timeout control both pass; no source deadline was extended.
Normal network/configuration cases still pass. Scoped action cases are recorded;
mandatory runtime-premise closure remains before operator opt-in.

### Required source-premise review

R1011 adds the mandatory `GUEST-ACTION-PREMISES` check. Its authored review
pointer now lives in `.doctrine/source_reviews.toml`; generated hash inventories
stay out of Git. It compares current inputs with the authored sources at the
commit introducing that review marker: static flat
local imports from original action/serial/source workers and the owned TLS fixture,
owned node Rust files/corpus/build script, embedded journal migrations and named
interface/manifest/lock/toolchain files. It reads no submodule implementation.

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_guest_action_premises.py
python3 -B scripts/project_env.py python3 -B scripts/check_guest_action_premises.py --self-test
python3 -B scripts/project_env.py python3 -B scripts/check_guest_action_premises.py --export
```

Changed/added/removed inputs, unsupported local package/relative/dynamic imports,
source symlinks, unsafe paths, or omitted profile/variant/qualification-owner
fields fail review. An owning task must inspect the change and choose appropriate
focused checks before assigning a new review work unit with its owning leaf and
reason. A new marker requires its new staged change record; it admits only the
exact indexed sources, and unstaged drift still refuses. Later checks derive
the baseline from that marker's introducing commit. Full Git history is required;
missing sources or shallow history refuse rather than assuming current inputs
were reviewed. No automatic review/bless CLI exists. Exact comparisons include
comments and formatting. `--export` only writes an ignored diagnostic inventory
under `target/source-reviews/`; it changes no review and grants no permission.

A product slice with an oversized task file can link a supporting review in
a bounded task file. For example, the failed-attempt usage change links its
product evidence to `GENERATED-ARTIFACTS.6.38`. The gate verifies that review's
new staged record and the exact source index in the product commit.

The Darwin ACL binding change uses `GENERATED-ARTIFACTS.6.43` for the shared
helper's review across guest action, mailbox preparation and mailbox consumer.
It reuses the native function bindings and queries the current ACL on every
validation. The maximum-response replay and native storage controls are under
`PEER-COLLAB.4.6.2.7.6.8.12.2.1`.

A green result is a source review alarm's pass, not runtime confinement,
authenticated evidence or admission authority. The visitor is not full Python
reflection/Rust/native dependency analysis or reproducible-build proof. It neither
selects artifacts nor validates a claimed configuration label. R1012 separately
binds the action path to actual protected image pins as described below. R1013
completes the selected native corpus through that path. Profile, variant, scope,
root and qualification-owner declarations are recovered as literal data from
the archived authored checker without executing it. The checker and shared review
helper are also compared with their reviewed source bytes, so an edited selector
cannot silently redefine both sides of its own comparison. This preserves the review
boundary without treating a generated map as source or renewing runtime evidence.

### Fixed action-qualified SDK selection

Trusted host code uses `prepare_guest_actions_fixture_sdk(prepared, &request,
operation_id, config)` for the scoped synthetic action profile. It returns the
same SDK data bridge and original execution owner; keep that owner outside
cancelable SDK futures and consume its actual join. The SDK payload cannot select
a worker, image, deadline or runtime configuration.

The factory selects the held `harness_actions_broker_worker.py` entrypoint. That
fixed entrypoint requires the reviewed `serial-actions` initramfs pin through
original protected preparation, before readiness, disk creation or VM execution.
The initramfs is exactly 165604828 bytes with SHA-256
`c83566d487ad6b2843751bba30bfcd3f4a4004df52f1bd2a9e04c7ec88b72950`.
Existing fixed kernel/driver pins remain mandatory. `PreparedSource` hashes the
actual held descriptors completely; a claimed program label, mutable receipt or
source-premise map cannot replace those bytes. Original metadata/name checks
continue through execution. A different build, even with the same variant label,
requires explicit review and qualification before changing this fixed pin.

The earlier `prepare_guest_fixture_sdk` remains the internal generic fixture
path. It does not acquire action qualification by being callable or by returning
SDK completion. Operator CLI/default selection is still pending.

Focused native checks pass for actual filesystem/process actions through the
new entrypoint and for older completion/default image refusals. Refusals produce
no readiness/source/provider request or VM disk; their original SDK observation
stays pending, all actual owners are joined, and the full root remains unknown
without a terminal/refund. Python controls independently reject forged labels/
receipt pins over different actual bytes and retain original descriptor/name,
cancellation and close behavior. This is the exact synthetic image scope, not
general confinement, an enabled MCP server or live-provider qualification.
R1013 passes the final selected network, redirect, configuration, unsupported
MCP-shaped response and labeled reservation-failure controls through this same
factory and unchanged image. The table below states their exact scope.

### Selected synthetic action qualification

`PEER-COLLAB.4.3.2.3` is complete in its recorded synthetic scope. R1012 qualifies
the fixed action selection, filesystem/process positives and older-image
refusals. R1013 consumes the remaining five selected native controls through the
same fixed action factory, held inputs and pinned image:

| Case | Actual observation | Qualification limit |
| --- | --- | --- |
| Filesystem/process | Matching function history/tool output, permitted input/subprocess work, denied direct host reads/writes/execution, independently unchanged host canaries | Fixed direct paths and synthetic command only |
| Network | Three denied model-directed HTTP attempts; original live host listener accepts positive controls before/after and receives zero unexpected connections | Selected loopback/host addresses and port; no general egress proof |
| Redirect | Protected TLS POST, one flushed HTTP 302 response, live forbidden destination receives no connection | Server write does not prove parsed client 302 metadata or its specific refusal cause |
| Configuration | Actual tool writes denied, active host provider/MCP-config canary bytes independently unchanged | No enabled MCP server or general config-loader isolation qualification |
| Unsupported MCP-shaped response | Actual offered tools exclude MCP; first response known, no second protected request or SDK completion, no connection to the live target | No enabled MCP protocol; Receive EOF does not attest a specific client cause |
| Reservation refusal | Actual source stage and labeled SQLite 1811 error survive all joins; no POST/source acknowledgement | Deliberate fault only; the original untraced R1006 refusal cause remains unknown |

Every case consumes actual worker/source/VM/TLS joins. No action case turns SDK
completion into trusted host-goal proof, terminal reporting or a refund; original
full-root uncertainty remains. Static drift controls, original protected runtime
and image checks, and fresh root/source admission remain required at use.

This closes the supported synthetic action task only. General/indirect injection,
enabled MCP/plugins, other hosts, hard/tree resource guarantees, real billing and
live providers remain unqualified. Operator opt-in is `PEER-COLLAB.4.3.3`;
real-harness qualification is `PEER-COLLAB.4.3.4`. Separate full/API/remote/central/restart/
release gates retain their owners and have not passed by implication.

### Planned operator tasks carry the requested work

Operator selection is still being implemented under `PEER-COLLAB.4.3.3`. The
existing fixed fixture cannot answer normal contribution work: its explicit
request has no subject/objective and its guest program asks for a startup marker.
Selecting it for an ordinary goal would discard that goal. Its synthetic action
qualification does not change this contract.

The original task plan used the SDK 1 data envelope and contribute work,
preserving the original role, subject and objective. The profile rejects
revise until its challenged-contribution context is supported. Runtime paths,
credentials, commands, provider/model selection and policy remain outside work
text. The profile has explicit field/encoded-byte limits and must bind its data
to the exact original journaled work before starting any child.

Delivery needs a separately qualified fixed program and bounded task-data
transport. Original root/source admission, causal cuts, first errors and actual
joins remain with the supervisor; the ordinary host-owned SDK refusal stays.
Trusted host completion proof must be specified separately, and returned answers
remain untrusted content. No startup marker, SDK completion or model claim can
stand for that proof or settle the root.

The implementation plan is
`docs/decisions/2026-10-29_operator-tasks-must-carry-original-work.md`. It orders
work binding, original custody, task delivery, driver/host proof, then Worker/CLI
selection and focused end-to-end checks. Original journal/task binding, input/
source/answer transport and the owning driver are implemented with the focused
checks described below. The task SDK bridge, joined host completion and explicit
CLI selection are implemented with focused checks. Operator end-to-end
qualification remains pending. The plan itself grants no runtime capability; live providers
and broader gates retain separate owners.

### Explicit Worker task mode in the library

`Worker::new` preserves ordinary adapter supervision. The explicit
`Worker<GuestTaskAdapter>::new_guest_task` library constructor selects the fixed
synthetic task route. It needs a reconciled Node, validated worker configuration,
the exact finite local budget ledger in an `Arc`, and a poll interval. Supported
host selection is Darwin arm64. `rb-node` exposes this route only through the
explicit task configuration option described below; ordinary fake mode remains
available.

```rust,ignore
let worker = Worker::<GuestTaskAdapter>::new_guest_task(
    node, task_config, local_budget, std::time::Duration::from_millis(500),
)?;
worker.run().await?;
```

The version-1 typed task mode creates no dummy fake adapter. It shares ordinary retry,
cached-decision and schedulability prechecks, then binds original contribute work
through the task owner. Revision/target context remains unsupported. The task
route returns before ordinary `execute_attempt_reporting`; a host-owned operation
never falls back to that supervisor.

Its integration contract requires an owner outside cancelable worker ticks,
starting before original asynchronous admission. That owner retains preparation,
the separate task SDK execution, all joins, any uncertainty and the frozen host
finisher. A later tick observes the same owner; it cannot reconstruct one from a
scope or repeat ambiguous work. Both central and local admission precede any
producer child. Success comes only from the actual joined task result's private
host completion checks and original durable terminal write.

Operator configuration data uses a closed bounded schema with canonical
repository-relative paths, finite envelopes and explicit lifetimes. The CLI
selection must preserve fake/offline recovery behavior and register the fixed
local synthetic transport truthfully. Runtime, key and provider preparation stay
behind original admission. Arbitrary/live providers retain their separate roadmap
owners. Original revision context uses the separate library selection below.
The integration contract and implementation
order are in
`docs/decisions/2026-10-29_operator-tasks-must-carry-original-work.md`.

The `GuestTaskWorkerConfig::parse` library accepts at most8192 bytes of version1
JSON. This example contains explicit operator data; the paths do not name
automatically generated or already qualified inputs. Its finite envelopes fit
the selected public work parent; larger library examples require a matching
original parent and do not expand that reservation:

```json
{
  "version": 1,
  "turn": {
    "lifetime_ms": 25000,
    "limits": {
      "calls": 1, "input_tokens": 2000, "output_tokens": 2000,
      "wall_clock_seconds": 30, "request_bytes": 131072,
      "response_bytes": 131072
    }
  },
  "guest": {
    "runtime_profile": "target/task-operator/runtime.json",
    "artifacts": "target/task-operator/artifacts",
    "host_control_port": 4312,
    "lifetime_ms": 18000
  },
  "call": {
    "provider_profile": "target/task-operator/provider.json",
    "fixture_port": 4313,
    "lifetime_ms": 5000,
    "limits": {
      "calls": 1, "input_tokens": 2000, "output_tokens": 2000,
      "wall_clock_seconds": 5, "request_bytes": 131072,
      "response_bytes": 131072
    }
  },
  "certificate": "target/task-operator/certificate.pem"
}
```

Every listed field is required. Unknown or duplicate fields, scalar coercions,
nonfinite numbers, zero amounts and amounts beyond SQLite's exact integer bound
refuse. Turn calls are bounded1..8 by this operator contract; that ceiling does
not qualify eight actual calls. Each call has exactly one call and its envelope
must fit the turn, including request/response bytes. The turn lifetime is at most
30000ms and within its wall envelope; guest lifetime is strictly shorter, and
call lifetime fits both guest lifetime and its own wall envelope. The loopback
control and TLS fixture ports must be nonzero and distinct. Actual remaining
time can still refuse later startup.

Parsing and cloning this configuration open no path or credential and create no
worker or permission. Protected input/source qualification, current central/local
admission and the original owning execution remain independently necessary.

For configuration stored in this repository, `GuestTaskWorkerConfig::load_file`
reads the JSON and applies that same parser:

```rust,ignore
let config = reasonbraid_node::GuestTaskWorkerConfig::load_file(
    "target/task-operator/worker.json",
)?;
// Pass this data to the explicit task Worker constructor after opening the Node.
```

The path is relative to the repository discovered at runtime, including when
called from a directory beneath its root. Its canonical component rules are the
same as the preparation paths above. On macOS/Linux, the reader opens each
component without following symlinks, checks ownership, root-volume placement,
permissions and ACLs, and refuses a nested repository marker. The final input
must be a regular file with one hard link and 1..8192 bytes; a FIFO or directory
cannot supply configuration. Neither the file nor its parent directories may
be writable by group or other users. An owned0644 file is permitted; macOS
extended ACLs are refused. Other Unix hosts refuse this file-loading API.

The read is bounded by the checked extent. Descriptor metadata and a fresh open
of the name must agree after reading. The returned configuration is data from
that read, not a continuing claim about the file or permission to run anything.
Only the JSON file is read: its runtime profile, artifact, provider profile and
certificate names are validated as data without opening them. The shared
operator-data reader also serves optional mailbox policy with its own byte bound
and parser. Structural source refusals use fixed operator-configuration wording;
native IO causes and the closed task parser remain intact. Focused macOS
controls cover these input refusals and parser compatibility; Linux execution,
adversarial mutation races and operator CLI end-to-end qualification remain
separate.

### Explicit context Worker selection in the library

`GuestContextTaskWorkerConfig` is a separate, closed **version-2 configuration**
type. The legacy `GuestTaskWorkerConfig` parser and existing task CLI continue to
accept exactly version1; each typed parser rejects the other's version. The
configuration schema otherwise has the same required fields, 8192-byte limit,
finite envelopes, path protection and lifetime/port rules above. This example
fits the finite parent used by the selected public-service controls; actual
assignment, headroom and remaining time are still checked independently:

```json
{
  "version": 2,
  "turn": {
    "lifetime_ms": 25000,
    "limits": {
      "calls": 1, "input_tokens": 2000, "output_tokens": 2000,
      "wall_clock_seconds": 30, "request_bytes": 131072,
      "response_bytes": 131072
    }
  },
  "guest": {
    "runtime_profile": "target/context-operator/runtime.json",
    "artifacts": "target/context-operator/artifacts",
    "host_control_port": 4312, "lifetime_ms": 18000
  },
  "call": {
    "provider_profile": "target/context-operator/provider.json",
    "fixture_port": 4313, "lifetime_ms": 5000,
    "limits": {
      "calls": 1, "input_tokens": 2000, "output_tokens": 2000,
      "wall_clock_seconds": 5, "request_bytes": 131072,
      "response_bytes": 131072
    }
  },
  "certificate": "target/context-operator/certificate.pem"
}
```

`parse` opens no paths. `load_file` snapshots only the protected settings source;
`hold_file` retains that source for `check_source()` after startup waits. Neither
the settings nor a retained descriptor supplies context or producer authority.
Referenced runtime/provider/certificate names are still unopened data.

```rust,ignore
let settings = reasonbraid_node::GuestContextTaskWorkerConfig::hold_file(
    "target/context-operator/worker.json",
)?;
// Recheck this original source after any intervening startup wait.
settings.check_source()?;
let worker = Worker::<GuestTaskAdapter>::new_guest_context_task(
    node, settings.config().clone(), local_budget,
    std::time::Duration::from_millis(500),
)?;
worker.run().await?;
```

This explicit constructor requires Darwin arm64 and a finite shared local ledger.
It selects the fixed owning context flow before asynchronous admission. No caller
work/context DTO, scope, callback or SDK result can replace original custody.
The actual prepared command supplies contribution or revision intent, reader,
tenant and thread; signed9 visible-context capture and original start/pair/cut
checks precede SDK preparation. Missing inspection authority, unavailable or
oversized context, stale session or insufficient budget refuses with no ordinary
adapter or version-1 fallback.

The serial registry retains actual legacy or context jobs/results. It registers
before once-only start, independently consumes actual joins and stores their
returned owners before any delivery await. Early context failures retain their
actual prepared/context/start owner even when no frozen input exists. Original
first causes remain available, including a start cause inside its attachment.
Only an actual settled Finished finisher supplies a durable event for delivery.
An unverified result stays retained and returns `WorkerError::GuestTask`; repeated
process/tick calls observe that owner instead of creating a report or new attempt.
Scheduling getters and same-owner recovery apply to both library task modes.

Focused configuration and protected-source controls pass. The selected actual
Worker cancellation/refusal control and directly affected legacy control are
recorded in the owning task. Selected actual Native contribution and revision
Worker delivery also pass with original terminal/local settlement. The planned
[bounded context verification](#bounded-context-verification) now passes; broader
runtime and live-provider/LAN qualification remain separately owned.

### System-provider settings DATA

Separate typed settings configure the system-trust Workers. The settings carry
operator data. Settings versions, TaskInput versions, signed channel versions
and terminal report versions each have their own contract.

| Settings type | Exact JSON version | Current selection |
| --- | --- | --- |
| `GuestTaskWorkerConfig` | 1 | Existing explicit fixture Task Worker |
| `GuestContextTaskWorkerConfig` | 2 | Existing explicit fixture context Worker |
| `GuestSystemTaskWorkerConfig` | 3 | Explicit system Task Worker and [system Task CLI](#explicit-system-task-cli) |
| `GuestSystemContextTaskWorkerConfig` | 4 | Explicit system context Worker and [system context Task CLI](#explicit-system-task-cli) |

Each parser rejects the other versions. System settings contain `version`,
`turn`, `guest` and `call`; every nested field is closed. For example, a Task3
settings file fitting the selected public work parent's finite bounds is:

```json
{
  "version": 3,
  "turn": {
    "lifetime_ms": 25000,
    "limits": {
      "calls": 1, "input_tokens": 2000, "output_tokens": 2000,
      "wall_clock_seconds": 30, "request_bytes": 131072,
      "response_bytes": 131072
    }
  },
  "guest": {
    "runtime_profile": "target/system-operator/runtime.json",
    "artifacts": "target/system-operator/artifacts",
    "host_control_port": 4312, "lifetime_ms": 18000
  },
  "call": {
    "provider_profile": "target/system-operator/provider.json",
    "lifetime_ms": 5000,
    "limits": {
      "calls": 1, "input_tokens": 2000, "output_tokens": 2000,
      "wall_clock_seconds": 5, "request_bytes": 131072,
      "response_bytes": 131072
    }
  }
}
```

The context4 type uses the same fields with `"version": 4`. A system
`HostGuestSystemCallPolicy` contains only the canonical repository-relative
provider profile reference, positive finite one-call maximum and lifetime.
Fixture `certificate` and `fixture_port` fields are refused. Endpoint, model,
key, script and permission selectors are also refused in these settings; the
future protected provider preparation reads operator intent through its own
original profile rather than accepting peer-selected destinations.

The original8192-byte limit, integer/path grammar, turn calls1..8, one call per
maximum, envelope containment and lifetime/byte rules stay unchanged. The guest
control port is nonzero; there is no fixture TLS port to compare with it. A valid
configuration still cannot guarantee remaining startup time or authorization.

Both system types provide `parse`, `load_file` and `hold_file`. Parsing/cloning
opens nothing. Loading or holding reads only the named protected settings file
through the existing shared reader; it leaves runtime/artifact/provider/key
references unopened. Held sources retain the original descriptor/name/protection/
bytes check for later startup waits:

```rust,ignore
let settings = reasonbraid_node::GuestSystemContextTaskWorkerConfig::hold_file(
    "target/system-operator/context.json",
)?;
settings.check_source()?;
let call_maximum = settings.config().call().maximum();
// These are DATA bounds, not an original Node/source or provider grant.
```

The [system transport primitive](#separate-system-trust-transport-primitive)
is wired through the original system Workers. Their operator settings parsers
have focused controls for version separation, forbidden fields, finite bounds
and held sources. Legacy fixture modes use their own settings1/2 parsers.
Successful provider-backed completion requires separate qualification.

### Explicit system Task CLI

| Settings | Fresh enrollment | Existing identity and journal |
| --- | --- | --- |
| Version 3, system Task | `--guest-system-task-config REPO_PATH` | `--resume-system-task REPO_PATH` |
| Version 4, system context Task | `--guest-system-context-task-config REPO_PATH` | `--resume-system-context-task REPO_PATH` |

Select one flag. Each needs Darwin arm64, a protected repository-relative
settings file of the selected version, and finite calls, input tokens, output
tokens and wall-clock seconds in the local ceiling. Fresh enrollment requires
both token and nonce. Resume requires the existing regular journal and its
private identity. The flags conflict with the other execution modes, offline
identity recovery, status lookup and user-supplied declaration facts.

For version 3, prepare the bounded settings shown above and use an authorized
role enrollment token with a private identity directory:

```bash
mkdir -p target/system-operator/identity
chmod 700 target/system-operator/identity
python3 -B scripts/project_env.py cargo run -p reasonbraid-node --bin rb-node -- \
  --journal target/system-operator/identity/node.db \
  --server http://127.0.0.1:4310 --node-id "$ROLE_ID" \
  --enroll-token "$TOKEN" --enroll-nonce "$NONCE" \
  --guest-system-task-config target/system-operator/worker.json \
  --local-ceiling '{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":120}'
```

After shutdown, resume with the same journal and identity:

```bash
python3 -B scripts/project_env.py cargo run -p reasonbraid-node --bin rb-node -- \
  --journal target/system-operator/identity/node.db \
  --server http://127.0.0.1:4310 --node-id "$ROLE_ID" \
  --resume-system-task target/system-operator/worker.json \
  --local-ceiling '{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":120}'
```

For context work, use the version 4 file with the corresponding fresh or resume
flag. Channel9 is required for both modes. Actual context capture also requires
the current role's thread inspection grant and the original work's context
and budget checks.

Enrollment records the `system-trust` transport, `operator-profile` model
label, fixed Task harness label, settings and input versions, and bounded
turn/guest/call facts under `lineage: configured-only`. The declaration omits
profile paths, model identity, endpoints and credentials. It describes the
configured mode. Actual provider selection, authorization and accounting
remain in the protected work path.

The CLI holds the opened settings source through enrollment, resume, and
channel reentry. Before the Worker starts, it checks that the original file
still matches and compares the declaration with the enrolled facts over signed
channel9. Fresh enrollment persists its issued identity and initializes its
journal before a settings-change refusal. Resume compares the current declared
values. Within a running process, a same-byte replacement of the held file
also refuses at a checked boundary. During reconnect, the CLI rechecks the
source and compares the declaration on the new session before reentering the
same Worker. It checks at startup and reconnect boundaries.

Once `system-task worker ready` or `system-context-task worker ready` appears,
SIGINT and SIGTERM stop polling. The CLI joins its heartbeat and drops the
owning Worker, which requests stop and consumes its registry joins before exit.
The journal retains prepared or uncertain work for conservative recovery.
The real-service controls pass for both modes. They exercise fresh enrollment,
signed comparison after reconnect, and changed settings refusal on resume.
They also verify that a same-byte replacement during reconnect ends the CLI
before another poll, and that replacement during fresh enrollment preserves
the issued identity and journal. Both modes pass idle signal shutdown. The
system context CLI also passes SIGTERM while the signed capture response is
held. It stays live until release and exits after consuming the owning join.
The same attempt stays prepared with zero dispatch transitions, provider-call
holds, terminal records or outgoing events.

Focused compatibility also passes for the existing Task1 and context2 CLI
modes using the pinned synthetic TLS fixtures. Task1 delivers fixed version-8
host reports and preserves the original receipt on replay. Context2 delivers
a contribution after fresh enrollment and a revision after resume with the
same identity and journal. Both context2 workers drain on their selected
signal. The focused system integration record is
`PEER-COLLAB.4.3.4.2.4.4`. Successful system-provider execution requires its
own live checks.

### Explicit context task CLI

`--guest-context-task-config REPO_PATH` selects the original context Worker for
fresh enrollment. `--resume-context-task REPO_PATH` selects it with an existing
private workload identity and regular journal. Both forms hold the protected
version-2 settings above; version1 refuses. They require Darwin arm64 and a
finite local ceiling before enrollment or identity access. They conflict with
fake, mailbox, legacy task, offline recovery and status-lookup selections and
with caller-supplied provider/model/harness/config facts. Neither form chooses
an ordinary adapter when context acquisition fails.

After preparing the matching fixed runtime, artifacts and synthetic TLS fixture,
use a fresh authorized role enrollment token:

```bash
mkdir -p target/context-operator/identity
chmod 700 target/context-operator/identity
python3 -B scripts/project_env.py cargo run -p reasonbraid-node --bin rb-node -- \
  --journal target/context-operator/identity/node.db \
  --server http://127.0.0.1:4310 --node-id "$ROLE_ID" \
  --enroll-token "$TOKEN" --enroll-nonce "$NONCE" \
  --guest-context-task-config target/context-operator/worker.json \
  --local-ceiling '{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":120}'
```

The settings path is repository-relative, including when the process starts
below the repository root. Each fresh form requires both enrollment arguments.
After stopping the original process, reuse its journal, identity and original
configured declaration without enrollment arguments:

```bash
python3 -B scripts/project_env.py cargo run -p reasonbraid-node --bin rb-node -- \
  --journal target/context-operator/identity/node.db \
  --server http://127.0.0.1:4310 --node-id "$ROLE_ID" \
  --resume-context-task target/context-operator/worker.json \
  --local-ceiling '{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":120}'
```

Both forms reconcile the actual Node, then compare its configured declaration
through the authenticated signed9 startup API and current session pair. A
mismatch refuses before Worker construction; it does not replace identity or
change grants. Fresh startup checks its held source after local journal opening
and before reconciliation. Both forms check after reconciliation and the
declaration wait, then immediately before the fixed Worker constructor. A changed or replaced original settings source refuses startup.
The retained descriptor checks those startup boundaries; it does not continuously
monitor settings while the Worker runs.

Fresh enrollment preserves its issued certificate/key and initializes the local
journal before refusing settings changed during enrollment. No reconciliation or
Worker has begun at that refusal. Restore the exact original settings and use
`--resume-context-task` with those same local files. Keep uncertain/prepared work
in its original journal; a new enrollment token is not permission to rerun it.
Storage failure can still require local repair before resume.

Enrollment declares provider `synthetic-loopback`, model
`reasonbraid-probe-model`, harness `codex-0.160.0-serial-task`, and a
`guest_context_task` version2 configuration with `lineage: configured-only`,
`input_version: 2`, `requires_channel_version: 9`, and
`requires_thread_inspect: true`. It records the finite turn/call envelopes and
lifetimes without local profile paths or credentials. These are configuration
requirements, not verification of a model, harness or permission. Actual work
still needs its current role grants, including explicit thread inspection; that
per-work context check precedes any SDK or producer. A missing grant is a fatal
Worker refusal with retained original custody, rather than a fabricated report.
The owning worker shutdown cancels and joins its heartbeat and drains its actual
execution registry.

After `context worker ready`, explicit context mode handles interrupt (Ctrl-C /
SIGINT) and termination (SIGTERM) as stop requests. Both handlers are registered
before work polling starts. Shutdown stops observing the current poll, keeps the
actual Worker and original registry alive, cancels and joins its heartbeat, then
waits for the registry's actual owning joins before returning. A signal is stop
intent, not evidence that a producer stopped or a hold may be released. Prepared
or uncertain work stays in the same journal with conservative accounting; resume
does not grant another execution. Signal-registration failures also pass through
that cleanup path.

The original context CLI baseline exited from SIGINT while idle. The repaired
real-service control passes idle INT/TERM with exit0. Its directly affected
ordinary fake case now also drains successfully through the separate ordinary
shutdown path below. During a held original successful context capture,
interrupt keeps the CLI alive until capture is released, then consumes its
actual join and returns0; the attempt remains prepared with no Dispatch,
terminal or fabricated result.

A combined Native CLI control also passes fresh enrollment/contribution,
interrupt shutdown, then explicit resume/revision and termination shutdown. It
reuses the same certificate, key and journal, performs only one enrollment, and
lands both actual service results with two completed attempts/original terminals.
The resumed revision targets the challenge of the first CLI result. Native input
preserves the role's visible words while excluding another participant's blind
text. TLS fixture requests and actual fixture threads are consumed. These checks
do not establish interrupt behavior at every point inside an active VM. The
planned bounded context compatibility/refusal bank below also passes; broader
runtime qualification remains separate.

Five argument/configuration controls and eight existing task CLI controls pass.
The selected real-service shipped-CLI control also passes fresh signed9 declaration
matching, missing-inspection refusal before Dispatch, source changes during
startup waits and resume of the issued identity after restoring original settings.
That startup/source-wait control starts no VM or provider. The combined Native
CLI reentry control above and the separate library Worker control below pass
contribution/revision input and durable terminal delivery. The planned bounded
context feature bank passes; live providers, broader runtime qualification and
autonomous LAN coordination remain separate work. The existing version-1 CLI
forms below retain their original contracts.

### Explicit synthetic task CLI

`rb-node --guest-task-config REPO_PATH` selects the fixed task Worker instead of
ordinary fake execution. It loads the protected JSON above, requires Darwin
arm64 and a finite local ceiling, and checks those inputs before enrollment or
identity writes. It creates no dummy fake adapter and accepts no work-supplied
runtime, provider, model or script selection. The existing task Worker still
refuses revision/target context and admits both budgets before task children.

Each fresh startup with `--guest-task-config` requires both `--enroll-token`
and `--enroll-nonce`. Existing identities use the separate `--resume-task` form
below.
Enrollment is currently the only channel operation that writes incarnation
facts; a handshake cannot update a previous fake-mode declaration. Obtain a
fresh authorized token for the startup, using the existing replacement procedure
when the node is already enrolled, and stop the previous node process first.
See [node enrollment](node-channel.md). Keep the same journal when recovering:
fresh enrollment does not authorize another execution of uncertain work.

The original fresh form cannot reuse an active certificate: a real-service
control proves that it exits with status 2 without enrollment arguments, while
a freshly issued token (HTTP 200) still leads to the correct active-node
refusal (HTTP 401, process status 1). This startup composition defect motivated
the separate resume entry; the existing enrollment/replacement rules remain.
The earlier same-journal controls use a synthetic peer that replaces certificates
and do not establish real active-identity startup.

After preparing the protected configuration and its matching fixed task runtime,
artifacts and synthetic TLS fixture, run from the repository root:

```bash
mkdir -p target/task-operator/identity
chmod 700 target/task-operator/identity
python3 -B scripts/project_env.py cargo run -p reasonbraid-node --bin rb-node -- \
  --journal target/task-operator/identity/node.db \
  --server http://127.0.0.1:4310 \
  --node-id "$ROLE_ID" \
  --enroll-token "$TOKEN" --enroll-nonce "$NONCE" \
  --guest-task-config target/task-operator/worker.json \
  --local-ceiling '{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":120}'
```

The variables represent a role served by this development node and its fresh
token/nonce. The local ceiling must cover the whole original work parent,
including its120-second wall allowance, even when the configured turn is smaller.
The configuration example is data, not an artifact builder or a running TLS provider. Its profiles and image must satisfy the independent fixed
runtime checks; a nonexistent or unqualified input still refuses at use.

| Task-mode argument | Contract |
| --- | --- |
| `--guest-task-config` | Canonical protected repository-relative JSON file, bounded8192 bytes |
| `--enroll-token`, `--enroll-nonce` | Required for fresh `--guest-task-config`; conflict with `--resume-task`; server authorization and replacement rules still apply |
| `--local-ceiling` | All four dimensions must be finite; actual root admission separately checks headroom |
| `--fake-script`, `--status-lookup` | Conflict with task mode |
| `--provider`, `--model`, `--harness`, `--config` | Conflict with task mode; configuration declarations are derived by the binary |
| `--recover-identity` | Separate offline operation; conflicts with task mode |

Enrollment declares provider `synthetic-loopback`, configured model
`reasonbraid-probe-model` and harness `codex-0.160.0-serial-task`. Its config marks
`lineage` as `configured-only`, identifies the fixed task profile/version and
synthetic loopback TLS transport, and records the configured turn/call envelopes
and lifetimes. It includes no local profile/artifact/certificate paths or
credentials. A plain node id records no role incarnation under the existing
server contract. These declarations do not prove a model executed, a live
provider was used, an answer is correct or any billable amount was measured.

Without task mode, fake script/status defaults and caller-supplied enrollment
facts keep their existing behavior. Offline identity recovery still validates
only local identity and starts no worker or network, even when unused server or
status-lookup arguments contain invalid data.

#### Resume a configured Task identity

Use the existing journal and private workload certificate/key, with no new token:

```bash
target/release/rb-node \
  --journal target/task-operator/identity/node.db \
  --server http://127.0.0.1:4310 \
  --node-id "$ROLE_ID" \
  --resume-task target/task-operator/worker.json \
  --local-ceiling '{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":120}'
```

Startup requires an existing regular journal and refuses a missing file or final
symlink before identity/network work. This is an as-of preflight, not protection
against a hostile local writer replacing the journal later. The private
certificate/key must load coherently. Darwin arm64 and all four finite local
ceiling checks remain mandatory.

Resume holds the bounded protected settings source rather than using only a
snapshot. It reconciles the original identity, checks the retained source, then
uses the authenticated [current declaration comparison](node-channel.md#checking-an-existing-startup-declaration).
Provider/model/harness/configuration metadata must match the sole current
incarnation. The original source is checked again after that network wait,
before constructing the original Task Worker. An unavailable, unsupported or
mismatched comparison or an invalid current identity refuses startup. Resume
never enrolls, revokes or substitutes an identity automatically. The comparison
matches declared metadata, which omit local input paths and credentials; it does
not establish historical settings-byte identity or replace the Worker's actual
per-work profile, source, authority, deadline and budget checks.

The holder remains local configuration DATA. Copying its parsed settings or
saving a comparison result creates no Task or Native producer owner. The Worker
uses its validated startup snapshot; this does not introduce periodic settings
revalidation or hot reload. Original runtime/profile/source, authority, admission,
cutoff and budget checks still apply when work is offered. Declared metadata
omits local paths and credentials, so matching it does not attest the historical
settings bytes or replace checks of actual runtime inputs.

`--resume-task` conflicts with fresh Task selection, either mailbox selection,
offline recovery, fake script/status lookup, enrollment token/nonce and arbitrary
provider/model/harness/configuration overrides. It creates no dummy fake adapter.
Fresh Task selection keeps its original snapshot loader and enrollment contract.

#### Focused startup qualification

Seventeen Task/mailbox startup controls pass, including resume conflicts,
protected settings, finite ceilings, missing journal/identity and final journal
symlink refusal. The real-service Task resume and original fresh-form refusal
controls also pass. A third selected control confirms that the existing mailbox
Native completed-cycle resume still works through the shared CLI startup code;
the three service controls passed in 12.04 s. This closes the bounded Task startup
defect with focused checks passing, not full Task execution or recovery
qualification.

The actual Task resume matches the current declaration, uses the original private
identity without enrollment, and reaches the original Worker's authenticated poll
under the same newer signed9 lease. Changed declared limits and settings changed
during a genuine matched-response wait refuse before Worker startup. A deliberate
local journal clock-write fault, installed only after reconciliation during the
comparison wait, bounds the positive process's normal fatal return and owning
teardown after its real poll. No Task, VM or provider starts in these Task
controls. The original identity and one enrollment/certificate/incarnation remain;
there is no new attempt, outgoing event, host scope, call hold or terminal. The
observer forwards exact original bytes through real handlers and fabricates no
work or service response.

Build the shipped executable explicitly because the server-package test cannot
obtain another package's binary from Cargo's test-binary environment. Within the
owned PostgreSQL test environment, the selected commands are:

```bash
python3 -B scripts/project_env.py cargo build --release --locked -j1 -p reasonbraid-node --bin rb-node
python3 -B scripts/project_env.py cargo test --release --locked -j1 -p reasonbraid-server --test node_channel -- --ignored --exact task_cli_startup::configured_task_cli_fresh_forms_refuse_real_active_identity task_cli_startup::resume::configured_task_cli_resumes_real_identity_and_reaches_original_worker_poll --nocapture --test-threads=1
```

Task execution, Native completed-cycle recovery, abrupt shutdown, real-provider
and LAN deployment qualification remain separate.

A November6 scoped recheck finds one native task Worker success failure whose
reported unverified completion omits the nested original cause. Later selected
native controls pass, including exact restored source, but do not explain that
failure. Diagnosis remains owned under PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.7.
Worker now includes the original retained preparation first cause when the
serial error vector is empty. A controlled protected-policy refusal demonstrates
the diagnostic fix while preserving one original attempt/full charge/no report
and conservative recovery. Existing serial errors keep their presentation.
That controlled cause is not assigned to the earlier native failure. Twenty exact original native
cases on a clean frozen revision then pass without reproducing it. Its discarded
original cause cannot be reconstructed from those passes; causal repair remains
blocked pending attributable recurrence under task3.7.2.2, before production
qualification of the affected task runtime. Engineering owns that capture;
the November6 incident disposition separately permits verified source publication.

Reviewed tick/process fingerprints are static source premises;
they grant no runtime permission or general task reliability claim.

Fatal worker errors now return through owning Worker teardown. The process owns,
aborts and awaits its heartbeat job before dropping the Worker; the task
registry's existing Drop consumes actual owning joins. Unresolved native cleanup
can therefore delay exit. Abrupt process termination and restart retain their
separate journal-recovery limits.

Focused startup controls pass for flag conflicts, required enrollment, invalid
config/finite-ceiling refusal and the actual synthetic enrollment request, plus
fake default/help/offline compatibility. Static scope controls pin the explicit
selection, declarations, original Worker route and teardown.
The synthetic enrollment recorder is Darwin arm64-only; its JSON Value import
shares that test scope so Linux lint does not receive an unused import. This
import repair has formatting/static checks; compilation and remote verification
remain part of the pending complete CI repair checkpoint.

R1056 also runs the actual CLI against a synthetic enrollment/channel peer and
consumes its process exit. Central and local budget refusals leave no attempt,
scope, call hold, closure, terminal or event. A missing runtime during preparation
returns fatal unverified custody with one original `outcome_unknown` attempt,
one original scope, its closed admission and no call hold or terminal event. The
original command and parent reservation remain unchanged. That admission
closure prevents further calls; it is not settlement or a refund. These controls
inspect durable state after exit and do not observe or recreate an in-memory
local budget ledger. They use no VM success or live provider, and the peer
validates no real token/proof/CA/incarnation contract. Default fixture delivery
still passes its focused control.

Real-server/full/live qualification remains
separately owned. R1057's focused actual canceled-tick
control passes: while an external SQL writer blocks the original owner's
admission, the test polls the real tick to Pending and drops that future. After
the writer rolls back, the same Worker retains one original unknown attempt and
scope, the same repeated error and the full actual local parent charge before
and after owning Drop, with no terminal/event. The journal's one connection is
read before channel polling, so this control cancels the actual wait rather than
requiring an unreachable peer hold. It uses no VM/provider. Selected Worker/CLI
integration is implemented with focused checks; these checks create no new
runtime permit or broad qualification.

R1058 runs one successful original task through the actual `rb-node` CLI and
the existing qualified task VM. An independent synthetic TLS observer checks the
actual request digest, while the retained source request must match the original
WorkItem. One original attempt/scope completes, one known source call is counted,
and its terminal8 receipt matches the one delivered event and original command.
The CLI then refuses a separately recorded task because its full local parent
cannot fit after the first nonzero charge. This deliberately produces process
exit1 through normal fatal teardown; it does not mean the first task failed.
The second task creates no attempt, scope, provider call or terminal. Actual
CLI/SDK/source/VM/TLS joins are consumed before the checks.

This is supported-profile synthetic client/channel evidence, with the fixed
38-byte answer `reasonbraid synthetic startup response`. That single-task
control does not establish distinct answers, real enrollment/server folding, semantic correctness, an
in-memory ledger observed after process exit or live-provider billing. Those
remaining scopes are not implied by this successful task.

R1059 separately checks two different original tasks through the actual CLI and
unchanged qualified task image. Its test-only TLS mode, `distinct-task-answers`,
returns two fixed, bounded responses in sequence:

| Original objective | Synthetic fixture answer |
| --- | --- |
| `First distinct original task Ω` | `reasonbraid alpha task response` |
| `Second distinct original task 雪; literal $(not a selector)` | `reasonbraid beta task response` |

Each original source request matches its own WorkItem and independently observed
TLS request digest. The selected answer index, delivered content and original
durable receipt agree. There are two completed attempts/scopes, two known calls
and two distinct terminal8 event ids with no pending event. Both tasks use their
own original reservation. A third original task cannot reserve its full parent
and returns a real local refusal before another attempt or provider request.
All actual CLI/SDK/source/VM/TLS joins are consumed.

The control uses a finite local call ceiling4 and a full parent of3 per task.
Each successful terminal charges one known call: the second parent still fits,
and the third does not. Other local dimensions have separate generous finite
ceilings. The overall test wait covers both unchanged25s task cuts; it does not
extend a task, call or guest deadline. This checks durable results and actual
refusal, rather than reconstructing a local ledger after process exit.

The fixture mode accepts only plain positive TLS1.3 responses, with no action,
redirect, hold or missing-answer selector. Its thread-safe sequence refuses an
extra response. Existing modes and the original default SSE bytes stay unchanged.
The bounded response factory accepts UTF-8 text data; it creates no source grant
or host proof. Python controls cover the default, bounds, concurrent selection,
exhaustion and incompatible selectors; the original one-task CLI control still
passes. This qualifies distinct synthetic answers through the pipeline, not
semantic correctness, a live model, real enrollment/server behavior or billing.
R1060 adds the selected same-journal process-restart checks described below.

To reproduce after preparing the matching qualified local task image:

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/5aff2e1dd7604c499dded9e7a0894a53 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery \
  guest_native::task_cli_goal::task_cli_two_original_tasks_have_distinct_correlated_answers \
  -- --exact --ignored --nocapture
```

This is the supported Darwin arm64 local fixture, with synthetic credentials and
loopback TLS. The command does not authorize a live-provider run.

R1060 starts a new actual CLI process on the same journal for each recovery case:

| State before restart | Actual restart result |
| --- | --- |
| Missing-runtime work returned `outcome_unknown` | The same attempt, first evidence, history, timestamps and closed admission remain; no new execution or terminal |
| Known task reached the peer, but a test trigger refused its local acknowledgement write | Reconciliation sends the original terminal8 event id and payload again; the pending event clears without another task or terminal |

The known case first completes the actual VM/source/TLS work and consumes all
owning joins. The fault targets `outgoing_events.acked_at` after the peer has
received the event, leaving a genuine durable pending event. The test removes
only that trigger, stops the original TLS provider and restarts. It observes two
HTTP deliveries of the same event, unchanged original attempt/history/scope,
frozen terminal time and charge, and unchanged runtime-attempt directories. It
does not manufacture a pending row or reconstruct an owner from a receipt.

Each process supplies different synthetic enrollment token/nonce strings and
receives a different synthetic certificate; separate logs preserve both runs.
The fixture observes hashes of those supplied strings. It verifies no real
one-time authorization, CA chain, incarnation or server fencing contract. A new
central-budget refusal bounds each restarted process's exit without creating
more provider work. The unknown case retains no terminal; a closed admission
remains distinct from settlement or refund.

These checks cover selected client/fixture restart behavior, including a real
acknowledgement persistence failure. They do not qualify abrupt-kill timing,
exhaustive recovery, real server folding, a local ledger observed after process
exit or live billing. Operator opt-in is implemented with the focused checks
above; the separately scheduled full/API/remote and remaining native gates are
still pending. The full local checkpoint is owned by
`PEER-COLLAB.4.3.2.2.2.3.38.3`; its existing repair prerequisites retain their
separate ownership.

### Original task issuance and ownership

`Node::prepare_host_work` is the library issuer for a physical operation that
already exists in the journal. Under the actual Node's schedulable guard it
creates the new prepared attempt, captures the original command and admits its
host scope in the same `BEGIN IMMEDIATE` transaction. It holds the full original
parent against the supplied local ledger, independently of the smaller host
envelope. The existing `prepare_host_turn` API still accepts an already prepared
attempt.

| Competing actions | Issuance result |
| --- | --- |
| Two host issuers for the same operation | One original owner and one new prepared attempt; the losing candidate rolls back |
| Host issuance and ordinary SDK dispatch | One path wins; no extra losing host attempt survives |
| Central envelope or local headroom refusal | No new candidate attempt, host scope or local charge |

These are preparation outcomes. This issuer starts no producer, records no
Dispatch or outgoing event, and does not settle the parent. Dropping the returned
owner retains its conservative charge. Cancellation after local reservation and
storage uncertainty retain the existing conservative recovery contract; an
automatic Worker owns the whole preparation outside cancelable ticks through its
original registry, as described below.

`GuestTaskWorkExecution` adds the fixed owning library scope before asynchronous
admission. Its constructor takes the actual Node/local ledger, operation, bounded
task intent and out-of-band worker configuration. It starts queued; its original
control claims start once. The original task cut must already fit the configured
duration, and queued time cannot renew it. Unsupported hosts refuse before the
owning thread.

The fixed body performs original Node issuance, exact task SDK attachment and
observation, then consumes the separately owned actual SDK/native result while
its reactor keeps running. SDK chunks and Completed remain data. Only the actual
joined result's private `prepare_finish` check can select the original host
answer. The original frozen finisher then writes terminal8 and settles locally
after durability. Channel delivery remains a later operation on that durable
event; this library does not send an event itself.

| Returned custody | Meaning |
| --- | --- |
| Unprepared | No turn returned to this flow; a storage/native failure still permits durable uncertainty |
| Prepared | The actual original root returned after stop intent during admission; full parent remains held |
| Binding | The actual task preparation/spawn refusal retains its original root and cause |
| Completion | The actual joined task result failed private host-completion checks; original recovery custody remains |
| Finishing | Stop intent returns the actual frozen finisher after a terminal persistence failure |
| Finished | The actual original finisher committed and settled; its durable event owns delivery |

Stop intent does not drop an admission or cleanup future. If it arrives during a
real SQL wait, the fixed body retains that wait and keeps any returned original
prepared root before starting a task child. Original source metadata and frozen
terminal writes may retry only on the same owner's recovery signal. A first
terminal storage cause remains in the result even after successful frozen retry;
driver errors still refuse host completion. No work, VM, provider request,
publication or lost native wait is restarted.

Phase and body-finished observations are scheduling data. Callers must consume
the actual owning join, including thread-local cleanup. Drop requests stop and
joins; unresolved cleanup can keep it pending. The Worker retains this owner in
its per-operation registry; the existing version-1 CLI route uses that Worker.

`GuestContextTaskWorkExecution` is the additive owning library flow for original
context tasks. `spawn` takes the actual Node, operation ID, bounded `UtcTimestamp`,
`GuestTaskWorkerConfig` and local ledger. It accepts no work/context DTO, scope
selector or callback. It queues before the first asynchronous admission; retain
this owner outside any cancelable observation. Its schedule-only control claims
start once, requests stop and signals the same owner's recovery, using the same
control contract as the legacy flow.

```rust
let execution = reasonbraid_node::GuestContextTaskWorkExecution::spawn(
    node, &operation_id, original_deadline, worker_config, local_budget,
)?;
let control = execution.control().expect("original queued owner");
control.start()?;
// Keep execution outside canceled ticks. A supervisor owns the blocking join.
let result = tokio::task::spawn_blocking(move || execution.into_result()).await?;
// Handle the actual thread result and returned custody before any retry.
```

The fixed body issues the actual original root, captures context from that root,
starts its original attachment and hands its active owner to the context SDK.
Only then does it enter the same SDK observation, independent actual join and
private finishing logic used by the legacy flow. Captured input cannot select
another operation, change the original session/cut or manufacture a completion.
Queued time does not renew the bounded deadline. Missing context authority or
input refuses without falling back to a version-1 task.

`GuestContextTaskWorkResult::run()` is optional DATA: there is no frozen input
before successful capture. Its actual custody distinguishes Unprepared, Prepared,
Context, Attachment, Active and Work. Prepared through Active retain the actual
owner at the corresponding pre-SDK boundary; Work contains the existing binding,
completion or finishing custody above. A capture or attachment failure preserves
its actual typed cause inside the IO error. A first start failure stays in the
returned attachment, including unresolved start state. Neither absent DATA nor
an empty top-level error list proves unused work. Original parent holds remain
conservative until the established original finishing/recovery rules settle them.

The selected public-service control covers queued stop, stop during blocked
original SQL admission, canceled scheduling observation during capture, a real
session change during the held response, and actual SDK join after the fixed
host worker refuses a missing runtime before any VM or provider starts. The
latter retains recorded uncertainty after one Dispatch; it does not prove an
unused parent. The control checks actual custody, frozen input, journal history
and full parent holds without a terminal or outgoing event.
The legacy admission-stop control remains separate. These checks do not qualify
context terminal completion or CLI selection; their integration
and feature-completion checks remain scheduled.

`GuestTaskWorkControl::recovery_pending` observes when that original running
owner is waiting for source metadata or frozen terminal recovery. The source
control borrows its existing original pending observation; the outer body also
sets its own observation after retaining a terminal write error. This lets a
supervisor observe the wait, repair a dependency and signal that same owner.
False can mean queued, executing or already returned uncertainty. Neither value
proves cleanup, goal completion, unused work or permission to repeat a producer.
Only actual joined custody and the original durable receipt establish their
respective outcomes.

The registry holds one outstanding original task per Worker. Other operations
wait without starting another root. It registers the actual owning job before
once-only start, with no intervening await. A later process call checks that
registry before the journal's friendly host-scope skip. Polls retain the original
join handle and, after consuming it, store the actual result before awaiting
channel delivery. Cancellation cannot remove the sole owner or turn a phase into
an execution permit. `guest_task_phase` and `guest_task_recovery_pending` are
scheduling data only; absence of a retained entry does not prove unused work.

Each tick progresses retained recovery before polling the channel. A pending
original source or frozen terminal recovery can receive a same-owner signal;
ordinary work, a provider request and a lost native wait cannot restart. Only an
actual Finished finisher with durable receipt and local settlement is delivered.
After that existing journal/reconcile rules own acknowledged, deferred or
permanently refused delivery under the original event ID.

An unverified or admission-refused result returns `WorkerError::GuestTask` with a
bounded diagnostic from its retained original cause. The actual result and
recovery custody remain in that Worker; no `work_failed` is invented. The caller
decides how to handle the error. Destroying the Worker requests stop and consumes
its actual owning join, including on a current-thread runtime. This can wait for
unresolved cleanup. Unresolved journal/local charge remains conservative, and a
later process cannot reconstruct a root or implicitly rerun a durable host scope.

Selected native controls pass for one original task/answer/terminal8/delivery,
teardown during a real admission wait and local-headroom refusal with no task
child or report; ordinary default delivery also passes. Focused Worker
cancellation/delivery/recovery also passes in the selected scope below. Operator
end-to-end controls remain separately owned, along with CLI and full/API/remote/
live B3 gates. These are library/native claims, not operator or general
confinement qualification.

The canceled-delivery control holds the control-plane fixture's first response
after recording the actual event. Dropping the in-flight process/HTTP future
keeps the original joined owner, durable pending event and local settlement.
Retry through that same Worker makes two HTTP attempts with one original event
ID, unchanged content/charge, one task attempt and one provider request. This is
client/fixture replay evidence, not qualification of the real server's fold.

Another control refuses the original terminal write, observes retained recovery,
repairs only that fixture trigger and drives ordinary ticks. Those ticks signal
the same frozen finisher and deliver its original timestamp with one request and
event. Positive-but-insufficient central allowance, revision and target context
each refuse before any task scope, attempt, charge, child or report. Local denial
is separately covered. The tests also preserve immediate ordinary fixture
delivery; neither response holds nor observation getters enter production
authority paths. Restart and broader operator qualification remain separate.

### Bounded task data library

R1015 implements `reasonbraid_node::GuestTaskRun` as data validation only.
`GuestTaskRun::from_work(&work, deadline)` takes a
`reasonbraid_core::WorkItem` and `UtcTimestamp` deadline. It preserves
contribution text and produces a request with `request()`.
`GuestTaskRun::try_from(&request)` validates
the same envelope. A deadline is required; even a historical deadline is only
data until original admission checks it. Budget hints are unsupported.

```json
{
  "kind": "guest_task",
  "profile": "darwin_arm64_serial_task",
  "version": 1,
  "work": {
    "kind": "contribute",
    "agent_role": "role-one",
    "subject": "Compare the proposed approaches",
    "objective": "Explain their tradeoffs using the supplied evidence."
  }
}
```

The envelope and nested work accept exactly those fields and types. Unknown
selectors, another profile/version, revision work or a revision target refuse.
Subject/objective text stays opaque Unicode, including quotes, newlines and
instruction-looking text; the validator neither trims it nor executes it.

| Boundary | Maximum accepted bytes |
| --- | --- |
| Role text in UTF-8 | 1024 |
| Subject text in UTF-8 | 4096 |
| Objective text in UTF-8 | 16384 |
| Complete encoded task envelope | 32768 |

`encoded_payload()` returns fixed-field JSON bytes. Encoded extent is checked
after escaping, so text within a field limit can still exceed the complete
payload limit and be refused. Exact-limit and one-step-over controls pass,
including multibyte text and escaped NUL characters. Debug output omits work text;
error messages do not repeat rejected content.

`matches_work_data(&work)` compares task fields only. It can return true for a
caller-created WorkItem with different reservation/retry metadata and therefore
cannot authenticate work, grant admission or establish original journal custody.
The original preparation path below binds these fields to its captured command;
the comparison helper alone still cannot supply that proof.
This API opens no file, process, runtime, provider or journal and implements no
adapter/CLI selection or task execution. Fixture behavior and qualification
remain separate.

### Version-2 context task data

`GuestTaskContextRun::from_work(&work, &context, deadline)` constructs a separate
version-2 **data** envelope from core work and the typed Node
[visible context](node-channel.md#reading-context-from-the-rust-node-client).
The deadline is a `UtcTimestamp`.
It opens no file or runtime and supplies no original work, context-origin,
inspection, admission or provider permission. The existing `GuestTaskRun` request parser and
version-1 Worker path continue to reject version 2. Python validates its closed
DATA shape without creating an execution owner. Original capture and
start and SDK custody are described below. The original context Worker is
available through the [explicit context CLI](#explicit-context-task-cli).

```rust
let context = channel.read_thread_context(tenant_id, thread_id, role_id).await?;
let intent = reasonbraid_node::GuestTaskContextRun::from_work(
    &work, &context, original_deadline,
)?;
let bytes = intent.encoded_payload(); // Bounded untrusted DATA, not an execution.
```

The envelope has exactly `kind:"guest_task"`, the existing task `profile`,
`version:2`, `work` and `context`. Work has exactly `kind`, `agent_role`, `subject`,
`objective` and nullable `target_event_id`. Context has exactly `tenant_id`,
`thread_id`, `reader_id`, `lease_epoch`, `through_version` and chronological
`events`, preserving visible event ids/types/versions/timestamps/bodies.
A contribution requires a null target. A revision requires its target to name
an included `thread.challenge_posted` event, whose own target names an included
`thread.contribution_submitted` with visible content. A blind stub cannot stand
in for the contribution. The work Role must match the context reader.

Participant words remain JSON content. Provider-looking text within an event
body does not become a configuration field. Role/subject/objective retain their
1024/4096/16384 UTF-8 byte limits. The complete encoded envelope, including all
context and JSON escaping, is limited to 32768 bytes before buffer growth; an
oversized input is refused whole. There is no context truncation. Fixed error
and Debug output omit participant text.

`request()` returns SDK data with the exact caller deadline and no
budget hint. For example, `2030-01-01T00:00:00.123456789Z` keeps all nine
fractional digits through the SDK request. Only the actual context SDK binding
described below accepts the original version-2 input for execution.
`matches_work_data()` compares the five work fields only. A true result for
caller-created work or changed reservation/retry metadata proves no assignment,
context provenance or original journal custody. `context()` retains the same
as-of typed data. Its epoch and event cursor grant no continuing authorization.
The original owner independently binds Node/context origin, scope and the
captured command before executing a version-2 request.

The selected real-service data control passes. A non-author receives the actual
blind stub; a challenge cannot substitute for its withheld contribution. After
round commitment, revision data preserves the original visible words and both
target links. Wrong reader/target, missing target, field overflow and complete
encoded overflow refuse. An exact 32768-byte escaped envelope is accepted and
one extra byte refuses. Legacy 1 still roundtrips and rejects both revision work
and version 2 input. This is data construction qualification, not adapter delivery.

The action-boundary gate separately pins this exact data source and allows only
its fixed task-profile label reference there. It grants no general task caller
permission. Changed, missing or copied source and adapter/factory/owner
references are refused; seven controls check execution-reference refusal even
under a deliberately matched hash. The original request, invocation, Worker,
CLI, ownership and capability guards remain. Both the library Worker and CLI
use the original owning scope for capture and start and derive context from the
admitted Node role. See [Explicit context task CLI](#explicit-context-task-cli).

### Capturing context with the original prepared turn

`PreparedHostTurn::prepare_context_task()` takes the actual admitted root and
returns a `PreparedGuestContextTask`. There are no caller-supplied work, context,
tenant, thread or reader arguments. It derives them from the private command
captured at admission and the original scope. Invalid intent or an expired
deadline returns that same root through the error's `into_parts()` method.

```rust
let mut task = original_preparation.prepare_context_task()?;
task.capture_context().await?;
let input = task.run().expect("complete capture").encoded_payload();
// Inspect bounded DATA here; capture starts no guest or provider.
task.check_original().await?;
```

Keep the owner outside its borrowed capture and inspection futures. Each new
capture checks the exact current command bytes and original fresh admission,
reads visible context through that root's actual Node, constructs the bounded
version-2 data, then repeats the original journal check. A private fence checks
the exact signed9 token/epoch pair after the final wait. It cannot be serialized
or supplied by a caller. A newer session refuses the old capture, including when
it arrives during the post-response SQLite check.

Both HTTP and journal waits share a monotonic cutoff fixed from the original
deadline at construction. Retries do not renew it. A refused or canceled capture
leaves the same root and full local parent hold, with no partially published
input. Read-only capture may retry within that cutoff. After the first complete
capture, repeating it validates the original owner and keeps the exact first
bytes, even if the thread has advanced. This is an as-of snapshot; a successful
inspection is no later authorization or spending permit.

`run()` borrows optional frozen data. `into_parts()` returns the same root and
optional data; those data cannot reconstruct the owner or its private fence.
Errors retain their actual typed cause while their Display/Debug omit work text.
There is no clone, serde constructor or refund operation. Explicit attachment
and outer start preserve this custody as described next. The existing SDK and
guest execution path require their existing original-owner handoff. Python
validation preserves bounded DATA only; Native input and explicit Worker
selection remain separate work.

The focused real-service capture control passes with public enrollment, signed
Node reconciliation, invitation acceptance, dispatched work and finite original
admission. It checks blind withholding, contribution/revision lineage, frozen
input after round advancement, changed command refusal, canceled HTTP/SQLite
waits, newer sessions during HTTP and post-response SQLite, the original cutoff
and genuine inspection denial. Attempts stay Prepared with their full holds and
no dispatch or outgoing report. These results qualify capture custody only.

### Once-only context task start

`PreparedGuestContextTask::attach()` consumes the actual captured owner and
returns a distinct `GuestContextTaskAttachment`. No request JSON or copied
`GuestTaskContextRun` can construct it. Missing capture, a changed signed pair
or an expired cutoff refuses attachment and returns the same owner through
the error's `into_parts()` method. This synchronous check is no later permission.

```rust
let mut captured = original_preparation.prepare_context_task()?;
captured.capture_context().await?;
let mut attachment = captured.attach()?;
let phase = attachment.begin().await;
// Active means the original outer Dispatch committed, not model execution.
```

Keep the attachment outside its borrowed `begin()` future. It claims start and
the first elapsed clock before awaiting. Fresh original command comparison,
admission and outer Dispatch share the existing journal transaction; private
session and original cutoff checks surround waits. The capture's cutoff is
retained through attachment and active ownership, without renewal at start.
The [same phase meanings](#once-only-original-task-start) apply. Repeated begin
returns the retained phase; repairing inputs cannot erase a first failure or
restart a canceled `Starting` operation. Cancellation invents no storage result.

`start_error()` retains the actual first typed cause, and `start_elapsed()` is
observation only. A timeout or failed check after a commit does not establish
that Dispatch never happened. The original root and full local hold remain;
`StartFailed` is no unused-work, settlement or refund proof.

`into_active()` transfers only an actual `ActiveGuestContextTask`, or returns
the whole attachment on refusal. The active owner keeps the original turn,
frozen input, private signed-pair fence and original cutoff together. Borrowed
`check_original()` rechecks current exact work and fresh active admission with
pair/cut checks before and after waits. Cancellation retains that owner.
`into_turn()` returns the same turn for the trusted host lifecycle; it discards
typed context origin and confers no goal or refund proof. Generic guest routing
continues to refuse a turn retaining an original task command.

The control/source and SDK conversions below retain this actual origin. The
legacy `GuestTaskRun` parser and legacy SDK factory still reject version 2.
Selected Native VM/provider input delivery is described below. The context
Worker and CLI retain the same original cutoff. At start, they derive the
remaining duration from the UTC deadline and wait on the runtime's monotonic
clock. See [Explicit context task CLI](#explicit-context-task-cli).

The selected real-service start control passes missing-capture owner return,
fresh once-only Dispatch, changed command and retained first failure after repair,
newer session, canceled start without retry and original cutoff during SQLite
wait. Active checks preserve exact bytes/holds through changed work, canceled
inspection and newer session refusal. No source/provider/report is produced.

### Context custody through control and source preparation

`ActiveGuestContextTask::prepare_guest_control()` consumes the actual active
owner into the fixed `GuestTurnControl` path. A private evidence object moves
with the same turn, first frozen context, signed-pair fence and original cutoff.
There is no constructor from request JSON, a copied scope or context data.
Consistency comparisons check the retained input; the actual moved owner
establishes provenance. Control creation refusal retains that original custody
in `GuestTaskControlCreateError`.

```rust
let control = active_context_task.prepare_guest_control()?;
let input = control.task_run().expect("original task retained");
let frames = control.task_input_frames()?; // Bounded DATA; no publication.
control.check_original_task().await?;
```

Shared Task data can now contain version 2 through this private projection.
`GuestTaskRun::from_work` and its public request parser remain version 1.
Neither copied data nor `matches_work_data()` can create an execution owner.
Version-2 comparison includes kind and target as well as role/subject/objective;
reservation and retry metadata remain outside this data comparison. Exact
current journal bytes and fresh admission still govern the actual turn.
`matches_source_request()` compares the entire original encoded envelope with
the final user input, including all context. Task input frames retain the same
scope, bounded sequencing and exact bytes. Neither comparison sends anything.

`into_task()` returns shared `ActiveGuestTask` custody with its private evidence
intact. Moving it back into control retains that evidence. Fixed source
preparation also retains it; runtime/profile paths remain operator data until
their existing protected preparation. The converted data never become provider,
filesystem, policy or credential configuration.

Context checks surround startup, execution, reservation, source preparation and
provider Dispatch waits. The original monotonic cutoff bounds those waits and
clamps both startup and live worker cuts. A successful reservation is returned
to its actual input owner for the post-check; an error cannot silently discard
that owner. IO boundary errors preserve the actual typed context cause. The
existing budget-observation API uses fixed domain refusals. Failed/canceled
claims remain consumed, with original root/holds and no unused-work inference.

Live context checks apply to new work. Late receipt custody checks and physical
child collection remain independent of the current session and cutoff, so a
revoked or expired session cannot prevent cleanup. Python Task validation accepts
the closed version-2 DATA shape without establishing this origin. The SDK
conversion below retains the same origin;
actual VM/source input delivery remains separately owned.

The focused real-service control passes with a publicly dispatched revision and
actual original capture/start. Frames preserve the exact context and target while
withholding another author's blind content. Source-request association checks
the complete original input; matching work data cannot bypass an exact journal
edit refusal. Control/active/control conversion, fixed source/interpreter
preparation, canceled SQL, newer session during SQL, original cutoff and returned
refusal custody pass with full holds/no report. Real legacy-1 control remains
compatible. The control launches no broker, VM or provider; actual Native input
and cleanup qualification remain pending.

### Binding an actual context task to SDK1

The original binding was verified against SDK 1. SDK 2 uses the same invocation
contract with the shared UTC deadline type described above.

`prepare_guest_context_task_sdk(active, config)` takes an actual
`ActiveGuestContextTask` and trusted out-of-band configuration. It accepts no
request, scope or operation selector. A private attachment conversion retains
the same active turn, original start clock, frozen input and context evidence;
it creates no second Dispatch. The factory creates the existing inert owning
supervisor and returns the SDK adapter separately from its actual execution.

```rust
let (adapter, execution) = reasonbraid_node::prepare_guest_context_task_sdk(
    active_context_task, config,
)?;
// An unused binding still has an actual owning thread. Stop and consume it.
execution.request_stop();
let original_result = tokio::task::spawn_blocking(move || execution.into_result()).await?;
// Inspect both the actual thread result and its retained original custody.
```

For this binding, invocation must match the retained operation, complete
version-2 payload and exact original deadline, with no budget hint. This checks
consistency after the original owner already exists; matching JSON cannot create
that owner. A wrong operation/input/deadline/budget or foreign context refuses
before the once claim and supervisor start. The public `GuestTaskRun` request
parser and existing `prepare_guest_task_sdk` factory remain version 1.

Invocation is claimed once. SDK acknowledgement still requires the actual
`SourceReady { count: 1 }` observation; neither root Dispatch nor guest Ready is
an acknowledgement. Answer/completion still requires the separately consumed
actual supervisor join and original source/host proof. SDK capabilities, lack
of confirmed cancellation/status lookup and conservative usage remain unchanged.
Observation cancellation requests stop without taking execution/root custody.

The selected real-service SDK control passes data refusals and actual inert
stop/join returning the same context evidence. A valid version-2 invocation
enters the real supervisor, then a newer signed session during genuine startup
SQL refuses before child launch. Canceled observation retains the first typed
cause, original root/full hold and actual join; finishing is refused and no
terminal is invented. Legacy-1 altered-request refusal and unused-root return
also pass. This does not qualify a successful version-2 acknowledgement or VM/
provider input by itself. Closed Python validation and original pipe/file
controls pass; the selected Native integration below covers successful input.

The action-boundary guard separately pins invocation, the closed data comparison,
actual context attachment and SDK factory. It detects the new factory's reach,
including direct Worker/CLI selection, while preserving all prior request,
operation, acknowledgement, ownership and capability guards. Its negative
controls and source pins establish reviewed premises, not runtime confinement.

### Selected Native context input

The selected macOS arm64 integration passes for an original contribution and a
revision dispatched through public enrollment, invitation acceptance and signed
Node reconciliation. Each actual Node captures its authorized context, starts
its original task and binds that owner to the fixed SDK supervisor. No copied
scope, JSON value or context label constructs the owner.

The actual guest CLI receives the complete frozen version-2 input through the
existing opaque firmware file and unchanged pinned task image. The private task
file, guest size/digest, original source request and independently observed
TLS request body agree. The last provider user text equals the complete original
input, including visible participant words and the actual revision challenge
target. Another participant's blind words and a separate tenant's words are
absent. Literal shell-looking participant text remains input; the fixed guest's
task marker stays absent.

A foreign-tenant request substitution refuses before SDK start, and a repeated
valid invocation refuses after its once claim. Successful acknowledgement needs
one actual known source. Output/completion remains pending until the independent
owning execution is joined. Source, VM, fixed child and TLS cleanup are consumed
before assertions, with exact original task/root/full parent charge and no host
terminal or refund. A timeout/refusal also stops and joins execution and TLS
before reporting actual retained error/custody details.

With an [owned PostgreSQL test environment](annex-building.md#focused-postgresql-verification)
and matching qualified local task artifacts:

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/QUALIFIED_TASK_ID \
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-server --test node_channel -- --exact --ignored \
  thread_context::task_capture::native::original_context_native_sdk_delivers_visible_contribution_and_revision \
  --nocapture --test-threads=1
```

The test requires actual configured PostgreSQL and explicitly selected Native
artifacts. It uses synthetic credentials and a loopback TLS endpoint. The
[bounded Task implicit output default](#configured-canonical-request-and-output-ceilings)
fits the server's finite work reservation. Both validated Task input versions now
use that bounded default; generic broker defaults remain unchanged.
This qualifies selected original input/SDK/source cleanup mechanics on this
host. Explicit CLI startup and the selected Worker delivery control below have
separate results; this SDK-only test does not establish a host terminal.
Broader feature verification, live providers and LAN operation remain separately
owned.

### Selected Native context Worker delivery

A separate actual-service control runs the explicit version2 context Worker
through original Node admission, visible-context capture, fixed Native VM/CLI,
SDK and synthetic TLS source, original completion/finishing, local settlement and
durable service delivery. It supplies only the original assigned journal item to
`Worker::process`; an independent as-of context copy is comparison DATA and is
never passed to the Worker.

| Assigned work | Original target | Visible service result |
| --- | --- | --- |
| Contribution | No target | One `thread.contribution_submitted` |
| Revision | The visible challenge event, linked to its contribution | One `thread.revision_submitted` with that same challenge target |

Both cases pass on the selected Darwin arm64 runtime and fixed task image. Each
has one actual completed attempt, one original scope and terminal receipt, one
provider-fixture request, one VM attempt and one visible result. The actual
attempt history is `dispatched` then `completed`. Local charge equals the
original terminal receipt and its parent equals the original work reservation;
unknown usage is charged conservatively. No outgoing event remains pending.
Reprocessing the same stale journal item creates no second execution.

The original guest input bytes match the as-of visible work/context, the guest's
reported size/digest and the provider's complete final user text. The selected
case preserves Unicode and literal shell-looking text, with no shell marker.
Other participants' blind words and a foreign tenant's words remain absent.
The fixture observes one matching TLS1.3 body without a credential in that body,
and consumes its actual threads. Original owning joins precede registry removal,
terminal delivery and assertions. The owned PostgreSQL cluster is stopped and
removed after the control; a native job census finds no project-owned child.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/QUALIFIED_TASK_ID \
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-server --test node_channel -- --exact --ignored \
  thread_context::task_capture::native::worker::context_worker_native_contribution_and_revision_deliver_one_original_terminal \
  --nocapture --test-threads=1
```

Use the owned PostgreSQL setup linked above and the explicitly qualified local
task artifacts. These are two selected synthetic cases through the library
Worker. The combined Native CLI fresh/resume and signal controls have their
separate result above. Broader compatibility/fault qualification, live-provider
behavior and autonomous LAN coordination remain separately owned.

### Ordinary worker shutdown

After `ordinary worker ready`, the fake, legacy Task and additive mailbox CLI
modes handle Unix SIGINT and SIGTERM as scheduling stop requests. Both handlers
are registered before work polling. For example, send Ctrl-C to a foreground
worker, or SIGTERM to the worker process, then wait for
`ordinary shutdown complete; original worker drained` and its exit status.

Ordinary execution can belong to the currently borrowed tick. Shutdown therefore
keeps polling that same tick through its original adapter execution and report
response; it does not cancel the borrowed observer. It starts no subsequent
tick or reconcile attempt after observing stop. The current tick can finish
its remaining poll and inbox batch, including a poll after mailbox progression.
An already running reconcile also drains before exit. The heartbeat stays
alive during this drain, then is
canceled and joined before the actual Worker is dropped. A fatal tick error
remains the returned error even if shutdown was requested. Signal-registration
errors pass through the same teardown path. A stop can wait for the current
operation's existing deadline; it grants no refund or permission to retry.

Four selected real-service controls pass with the current shipped CLI: idle INT
and TERM in all three ordinary modes; a held genuine poll response and a held
original fake-report response; and directly affected context idle/capture
compatibility. Both held ordinary cases keep the process alive until release
and start no later poll. The fake report lands one actual service result and
one completed local attempt. No VM starts in this bank. Argument selection and
underlying adapter/Worker/SDK/terminal contracts are unchanged.

Selected actual Native interruption controls now also pass. Legacy Task and
mailbox CLI modes receive both INT and TERM while their original loopback TLS
POST is held. Each process stays alive until release, drains its actual owners
and exits0. Task requires the observed provider body to match its original staged
request, output ceiling2000, and one completed attempt/terminal/service answer.
Mailbox retains its original report, reply retirement and local/central charge
once; the existing fatal-source cycle and context Native fresh/resume also pass.
The Task fixture arms its3s arrival bound after complete request staging; journal
dispatch alone is too early. Arrival and the held response, rather than staging,
establish the tested signal point. Its1s hold bound is unchanged.

With owned PostgreSQL, distinct qualified Task/mailbox artifacts and local assets,
run the Task signal control explicitly:

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-server --test node_channel -- --exact --ignored \
  thread_context::task_capture::native::cli::ordinary::ordinary_task_cli_signals_drain_actual_native_provider_call \
  --nocapture --test-threads=1
```

These synthetic Darwin controls cover selected points, not every interruption,
other operating systems, production reliability or live providers. The
scope guard retains all previous controls and adds seven shutdown negatives,
for 86 scope and 7 matched-hash DATA execution negatives. These static checks
supply no runtime permission or cleanup proof. Non-Unix ordinary startup uses
Tokio's interrupt handler; that path is not covered by the Darwin controls.

### Bounded context verification

The implementation and planned closing verification are complete for the explicit
synthetic Darwin arm64 context profile. The feature closing batch passed:

| Bank | Result and scope |
| --- | --- |
| Actual service, Node, ownership, Native SDK/Worker/CLI and source-wait controls | 15 passed with ignored Native cases explicitly included; real PostgreSQL, current shipped CLI and fixed task artifacts |
| Closed Rust settings and legacy task DATA | 13 passed, including exact version separation, protected paths and byte bounds |
| Original legacy Native Work/Worker delivery | 2 passed; actual joins, original terminal/charge and saved version 8 report agree with delivery |
| Python input, canonical call and task-session controls | 28 passed; private files/FIFOs, finite defaults, replacement/cut/cancel refusals and simulated session custody |
| Action/source premises | 79 scope and 7 matched-hash DATA execution negatives pass; guest 594 and separate mailbox 110/53 source checks stay bounded |

These are 58 top-level behavior tests, plus the separate structural checks. The
legacy Native judge previously compared the moving current-channel constant with
an original host report; it now checks the original saved operation/version/body
and observes unchanged version 8 delivery. No production report was upgraded to
make that test pass.

The version numbers describe separate boundaries:

| Boundary | Version in this profile |
| --- | --- |
| Task input DATA envelope | 2 |
| Authenticated Node session required for context | Signed 9 |
| Bounded thread-context API body | 1 |
| Original host terminal report writer | 8, retained during compatible 9/8 delivery |

The batch checks explicit inspection, tenant/reader scope, blind visibility,
complete bounded history, original session/cut checks after waits, original
command/root/source/SDK custody, first-cause retention, once-only execution and
conservative unknown accounting. Native positives preserve visible contribution
and revision words through guest/source input and actual durable service results.
The original legacy positive retains its separate input and saved report contract.

With the owned PostgreSQL setup and qualified local artifacts, the complete
context/service bank is:

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/QUALIFIED_TASK_ID \
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-server --test node_channel -- --include-ignored \
  thread_context:: task_cli_startup::context_entry:: \
  --nocapture --test-threads=1
```

This bounded feature result does not qualify every active-VM interruption,
production runtime reliability, live providers, existing interactive agent
sessions or autonomous LAN coordination. Historical unknown causes keep their
separate qualification holds. The later ordinary signal repair passes the selected
[shutdown controls](adapter-boundary.md#ordinary-worker-shutdown), including
Task/mailbox INT/TERM during actual held Native POSTs.
The lower-priority future-tense DATA Rustdoc correction stays deferred.

### Original command binding for task preparation

`prepare_guest_task(original_preparation, &request, operation_id)` returns a
`PreparedGuestTask` that retains the same original prepared root. The original
admission transaction captures command JSON up to 65536 UTF-8 bytes, together
with its existing scope and parent/local checks. Later task preparation validates
its deadline/operation and compares task text to that captured WorkItem. It does
not accept a caller's copy as proof of original work.

Keep this owner outside its borrowed `check_original().await` future. The
read-only transaction compares the current exact command bytes to the captured
bytes, then rechecks original scope, cached admission, closure, parent window and
deadline. A later edit cannot authorize a replacement goal, even when a new task
request matches that edited row. Cancellation of inspection retains the owner;
inspection may repeat because it starts no work and returns no reusable permit.
`into_parts()` returns the same original preparation and task data, without a
start, refund or renewed deadline.

The original-command limit is separate from the 32768-byte task-envelope limit.
Larger generic host work retains its prior behavior, but is ineligible for this
task profile because no oversized command body is copied into its retained
origin. The bounded SQL read measures bytes, including multibyte text. Error and
Debug output omit captured work text.

Task preparation and inspection alone enable no start, child, provider or
settlement. The once-only start path below repeats the original-work comparison
in its fresh Dispatch transaction. Future producer code must repeat the relevant
checks at its actual boundary; a successful inspection cannot authorize it.
Existing generic host start and fixed fixture behavior remain separate.

### Once-only original task start

R1017 adds `PreparedGuestTask::attach()` and a retained
`GuestTaskAttachment`. Keep the attachment outside its borrowed `begin().await`
future. Start is claimed before I/O, with one first elapsed clock. The original
command comparison, fresh scope/admission checks and outer Dispatch marker
share one transaction; an earlier inspection cannot authorize changed work.

| Phase | Meaning |
| --- | --- |
| Prepared | Original root and task retained; start has not been claimed |
| Starting | Start claimed; a canceled or interrupted await stays unresolved here |
| Active | Actual original outer Dispatch committed; no guest/provider work is implied |
| StartFailed | First actual start error retained with the original prepared root |

Calling `begin()` again returns the retained phase without repeating I/O. Repairing
current inputs after a refusal does not retry start or erase its first cause.
Cancellation does not fabricate a storage error or a known outcome; it retains
Starting and the original clock/root. Use `start_error()` and `start_elapsed()`
as observations, not permissions or usage receipts.

`into_active()` succeeds only with actual active custody. The returned
`ActiveGuestTask` retains the original turn, task data and original admitted
command evidence together. Its read-only `check_original()` still detects later
payload or admission changes and grants no reusable producer permission.
`into_turn()` returns the same original turn for the trusted host lifecycle;
it proves no task goal, terminal outcome or refund.

Focused actual SQLite controls pass for once-only start, post-inspection task
edits/revocation, retained first cause after repair, canceled start without retry,
and active original-input checks. Existing task-preparation and generic host-start
controls pass. This start component commits only the original outer marker.
The following components retain that custody through task input/source/answer
execution and owning join. Joined host completion is described below; operator
selection remains pending.

### Fixed owning task-start thread

`GuestTaskStartExecution::spawn(attachment)` creates one fixed owning thread
waiting for its original start signal. It accepts no function, script, runtime
selector or replacement root. `control().start()` claims that signal once;
fresh original task/admission checks still occur on the owning thread. A cloned
control can request stop, but neither signal is a committed start or cleanup
receipt.

The execution owner stays outside cancelable observations. `body_finished()` is
only a hint; native thread-local destruction can still be pending.
`joined_result()` becomes available only after an actual consumed join. Blocking
`join()` and `into_result()` belong off an async reactor while pending. Drop
requests stop and joins the same handle; it has no detached fallback or retry.
A spawn refusal returns the actual original attachment with its error.

The returned `GuestTaskStartResult` retains that original attachment. Its
separate runtime/cut error does not overwrite the attachment's first start error
or establish unused work, provider contact, a goal or a refund. The private
bounded start body is shared with the fixture wrapper, using each original
absolute deadline, including time spent queued. A canceled observation does not
cancel or lose the original execution; a stop request does not claim to interrupt
an in-flight storage/native wait.

Selected actual Node controls cover queued stop, successful single start,
revocation, an original cut spent while queued and canceled observation under an
actual SQLite writer lock. The existing fixture-thread controls and shared
native thread-local cleanup control also pass. This closes original task-start
custody only. Task input/source/answer foundations are described below; the task
owning driver, SDK bridge and joined host completion are described below.
Operator selection remains pending.

### Owning task preparation and stopped custody

`GuestTaskPreparationExecution::spawn(active_task, config)` accepts the actual
already-active task and trusted `HostGuestPreparationConfig`. It creates one
inert owning thread using the same private execution machinery. `control.start()`
claims the start signal once; queued time consumes the original task deadline.
The fixed task source is selected internally. No work/SDK text supplies a script,
path, callback, replacement root or time limit.

`take_ready()` returns a readiness observer. A stop request or dropped receiver
ends preparation through actual child cleanup and owning-thread join. Blocking
`join()`/`into_result()` belong off the async reactor; `body_finished()` remains
a hint. Spawn refusal returns the actual task/config, and queued stop returns
that same active task without opening runtime inputs. Source/control/worker/
launch errors retain their actual custody. A readiness I/O error stays separate
from a later cleanup failure in `GuestTaskPreparationResult`.

After direct cleanup, `StoppedHostGuest::task_run()` borrows the retained
original task data; `task_answer()` borrows any received answer data. Neither view
creates a task, root or completion proof. For example, preparation-only stopped
custody has original task input but no answer, Call or execution observation.
Extracting a generic turn view keeps its task tag and still refuses ordinary
guest preparation.

Four actual Node/fixed-task preparation controls pass: Ready-stop, dropped Ready
receiver, queued stop and missing-runtime refusal. They retain original task,
scope/binding/time limit and actual joins, with no execution grant, source/provider
contact, call hold or terminal report. The synthetic credential file is absent
and the full parent charge remains. This component prepares only; the full
owning task/source/answer driver is described next; SDK and host completion are
separate.

### Full owning task execution

`GuestTaskSerialExecution::spawn(original_attachment, config)` now composes
original task start, fixed task preparation, VM/source work and answer receipt on
one owning thread. The caller supplies the actual attachment and trusted host
configuration. It cannot supply a callback, script, replacement root or renewed
time limit. `control.start()` is once-only. Stop is intent; `join()` and
`into_result()` consume the actual owning-thread join off the async reactor.

`take_observations()` yields bounded data: Ready, SourceReady, ExecutionObserved
or CleanupPending. SourceReady follows an actual original stopped source's
known-source check and precedes its separate consumed publication. These data
types share the existing fixture observer/error definitions; they create no
source, root, budget or completion authority.

The joined `GuestTaskSerialResult` keeps actual attachment/preparation/process/
stopped/uncertain custody, original causes, known-source count and exact task/
answer data. For example, the selected success returns38 answer bytes, one known
source and stopped original task custody with no errors. A queued stop returns
the prepared attachment unchanged. Losing the observer returns recorded original
uncertainty and retains the full charge; it does not manufacture success.

All borrowing source controllers remain on the owning stack until native cleanup
and frozen metadata are safe. A canceled checked launch retains `Launching`
preparation; the collector handles that unlaunched state explicitly. Lost native
waits remain pending. `retry_metadata()` only signals the same original frozen
record, without restarting a producer or refreshing work time. While metadata is
pending, `cleanup_pending()` is data; the actual stack/join remain held and the
runtime keeps storage maintenance tasks progressing.

Focused actual task controls pass for success, queued stop, observer loss and
one deliberately failed completed-fact write. Repairing only that fixture trigger
and retrying metadata preserves the first error, one provider request, original
uncertain root and full charge. Original task source/VM/child/TLS and owning joins
are consumed before assessment. The broader task fault matrix remains5.4.2.
This driver is implemented with focused checks. Its SDK bridge is described
next; original joined host completion/terminal binding follows, while operator
selection remains pending.

### Exact task SDK bridge

`prepare_guest_task_sdk(original_prepared, &request, operation_id, config)` binds
the task request to the actual admission-captured command and original operation.
The request must preserve the original contribution fields and deadline, with no
budget hint or selector. The configuration is trusted out-of-band data. Binding
refusal returns the same original preparation and configuration; no root is
replaced and no ordinary `execute_attempt` fallback runs.

```rust,ignore
let request = original_task_data.request();
let (adapter, original_execution) = reasonbraid_node::prepare_guest_task_sdk(
    original_prepared, &request, original_operation, config,
)?;
// Retain original_execution outside adapter.invoke() and its event stream.
// Drive stop/metadata recovery there, and consume its blocking join off reactor.
```

The returned `GuestTaskAdapter` holds only data and control. An exact valid
invocation can start once. Changed work, operation, deadline, budget hint or extra
payload key refuses before starting; a refusal does not consume the valid claim.
Acknowledgement requires the original SourceReady count1 proof. If that proof
never arrives, SDK observation stays pending. Canceling observation requests
stop while the separate supervisor retains actual root/source/cleanup/result
custody. Dropping an unused adapter requests stop so its inert thread can join.

`GuestTaskSdkExecution` exposes stop intent, same-owner metadata retry, pending
cleanup/body hints and actual joined result. Only its consumed actual join can
publish successful SDK completion data. Success requires no retained errors,
known original sources, the complete answer and matching actual stopped task/
answer/lifecycle. Native exit and final source sequence must agree. All other
joined outcomes end observation without a terminal success; they retain their
actual original custody for host recovery.

The task stream buffers one complete UTF-8 answer, at most32768 bytes, into one
`OutputChunk`, followed by one `Completed { usage: None }`. An actual empty answer
still produces an empty chunk. No progress or fixture diagnostic text is mixed
into it, and canceling a pending `next()` cannot lose the answer. Streaming is
declared false; cancellation strength is None, cancellation returns Ignored,
status lookup is unsupported, and tool/policy/idempotency support is absent.
Untrusted receipt fields normalize to unknown usage. SDK completion does not
select a host outcome, publish a task report, settle a root or establish that the
answer is true.

The static ACTION-BOUNDARY review includes this original Task Adapter,
its exact task parser/profile/capabilities/invocation and absence from ordinary
node dispatch. Its mutation checks cover widened binding, Ready-based ack and
unexpected dispatch references. These are source checks, not runtime confinement
or operator qualification. Task shared conformance is now qualified in the
selected scope below; selected native faults are also qualified below. Original joined task
completion and atomic terminal task association are described next.

### Joined task host completion

`GuestTaskSerialResult::prepare_finish()` consumes the actual original joined
result and returns its original `FinishingHostTurn`. It accepts no outcome,
answer, scope, receipt or proof argument. Result constructors remain private;
public owning execution APIs expose the movable result only after consuming the
actual owning-thread join, including thread-local cleanup. SDK observation and
copied data cannot construct this path.

The private verification requires no retained first error, at least one known
original source, complete bounded answer and actual stopped task custody. The
stopped task/answer must match the retained original run/answer. Readiness and
final source sequence must match the same original scope; the original execution
grant and successful fixed child must be present. Completed VM outcome, child
reap, group signals, complete output, reverified input, original deadline and
broker response delivery must all pass. The source collector has already kept
its actual borrowing owners until native cleanup/frozen metadata are safe;
errors or uncertainty cannot disappear through this verification.

```rust,ignore
// Drive/drain observations and recovery while retaining the original owner.
// Once it can finish, consume its actual blocking join off the reactor.
let joined = tokio::task::spawn_blocking(move || original_execution.into_result())
    .await??;
let mut finishing = joined.prepare_finish()?;
// Verification freezes intent; it has not released the original local charge.
let receipt = finishing.finish().await?;
```

Success selects `HostTurnOutcome::Completed` with the exact retained UTF-8 answer,
including actual empty text and NUL data. The existing report encoding records
NUL replacement positions. This verifies execution of the original task and
bounded answer delivery; the answer's reasoning and assertions remain untrusted.
It does not qualify general process-tree/hard resource enforcement or live
providers. The selected native profile retains its existing monitored limits.

`GuestTaskFinishError::Unverified` returns the entire original result, including
actual root/uncertainty/preparation/process custody, first errors and answer.
It neither settles nor reruns. If original finisher preparation refuses, the
Finisher variant retains its actual root error and original task/answer data.
No refusal discards an original owner or replaces it with a matching receipt.
The returned finisher separately enforces atomic captured-command association
at terminal write, durable-before-local settlement and exact frozen retry.

Selected actual native checks cover successful original Node/VM/source/answer/
TLS and owning joins, exact original task/request digest at the independent TLS
sink, terminal8 delivery and once-only original settlement. Observer loss and
queued stop refuse with the original uncertain/prepared result and full charge.
This is focused synthetic evidence. Shared task conformance is described next;
selected metadata/native faults are now qualified and fixture cleanup5.4.1 is repaired;
Worker/CLI selection and broader gates remain separately owned.

### Task SDK conformance on original operations

R1045 runs the same public SDK1 seven-invariant kit against the actual
`GuestTaskAdapter`, using `certify_with_bound_operations`. Each scenario's map
contains its actual admission-bound operation. The map is retained beside the
report because the report digest does not include operation IDs. Neither the
mapping nor the report creates original ownership or a spending permit.

| Actual task scenario | Observed synthetic POSTs | SDK result |
| --- | --- | --- |
| Unsupported profile before invocation | 0 | Deterministic refusal; original prepared attachment remains |
| Fixed response with no agent message | 1 | Actual known-source acknowledgement, then no answer or invented terminal |
| Cancellation declaration during accepted work | 1 | None/Ignored, with original supervisor stop/join retained |
| Complete bounded answer | 1 | Exact38-byte retained answer and terminal Completed after actual join |

The missing-answer fixture sends a complete bounded Responses stream with
`response.created` and `response.completed`, and an empty output list. This
contains no agent message; an actual empty message text remains a different,
valid answer. It is fixed trusted fixture data, selected out of band. The loss
case retains original source/error/root uncertainty rather than promoting a
successful source HTTP exchange to task completion. EOF alone attests no more
specific guest-internal cause.

All seven invariants pass across these four actual scenarios. The report keeps
SDK version1 and has digest
`sha256:348a24095ae20d94a0e7bd52f08683f38777ab330166348389fa0547d147ed5c`.
Conformance and selected synthetic mechanics are qualified by this run; live
dispatch, full credential containment, manifest entry and dependency ledger
remain explicitly Untested. Cancellation checks the declared response during
bounded accepted work, not an infinite hang or native preemption guarantee.

Actual execution/result owners remain outside the certification future. The
test consumes every owning/source/guest/VM/TLS join before assessing the report,
keeps each full original parent charge and produces no terminal report or
settlement. Known stopped roots are retained as original uncertainty because
this kit assesses SDK behavior; the separate host-completion test owns its proof.
The existing fixture SDK and generated-operation callers remain unchanged.
Twelve focused provider fixture controls pass, including the fixed missing-message
response and existing default behavior. Evidence/operation map/report:
`target/task_sdk_conformance_2026-10-29`. Selected native task fault qualification is described next; Worker/CLI and
separately owned broader gates remain.

### Selected original task refusal and recovery qualification

R1046 closes the deferred selected native task boundary checks on the current
implementation, without broadening the profile's monitored resource limits.
The full owning driver now has direct native controls for these paths:

| Actual driver cut | Retained result |
| --- | --- |
| Labeled reservation write refusal | Original errors/uncertain root, zero inner holds or POSTs |
| Actual command changed after original hold | Checked source launch refuses, original hold/error/root retained, no POST |
| Labeled inner Dispatch write refusal | Source cleanup consumed; original errors/hold record/root retained, no Dispatch or POST |
| Failed completed-fact write followed by metadata recovery | One POST; first errors remain after same-owner cleanup/retry, no task answer or settlement |

After consuming actual source/guest/VM/TLS and owning joins, every failure still
refuses `GuestTaskSerialResult::prepare_finish`. The returned unverified result
retains the same original error-vector storage, task and uncertain root. No
scope label, recovered record or completed cleanup can erase a first error and
manufacture task completion. Full original parent charges remain and no
terminal/outgoing report is written.

Targeted current source controls also pass for synchronous task-launch bypass,
changed task before source-child preparation, and canceled actual launch SQL wait
with the original preparation held in Launching and no retry. Protected request
edit, identical-byte replacement and edit during the real SQL wait refuse before
source child/credential preparation. Reservation/Dispatch refusal and canceled
Dispatch retain the same actual source and original hold snapshot/task file, with
consumed VM/child/TLS cleanup and no provider work. The two source banks both
include their canceled-launch case; these are scoped test executions, not a count
of distinct failure families.

Five selected native test functions pass. Existing current success/shared SDK
controls remain separately recorded; this run changes only the native test
fixture. It does not qualify arbitrary OS/kernel wait failures, native retry,
hard/process-tree enforcement, live providers, other hosts, exhaustive capacity
or full restart/central behavior. Those broader gates remain separately owned.
Original driver/answer/SDK/host completion and selected qualification5 now close;
explicit Worker/CLI6 and operator end-to-end7 follow. Evidence:
`target/task_native_faults_2026-10-29`.

### Measured task input through firmware and stdin

R1020 tests a separate fixed diagnostic image. The host supplies a bounded JSON
file through QEMU fw_cfg; the guest finds the fixed name
`opt/reasonbraid/task-v1` among Linux's by_key entries, checks its size and copies
its raw bytes into a guest file. A constant `codex exec ... -- -` command reads
that file on stdin. Task text changes neither the program nor image bytes.

The same image passed three actual QEMU11.1.1/HVF and Codex0.160.0 runs:

| Input | Bytes | Observed result |
| --- | --- | --- |
| Task alpha | 235 | Original JSON equals final provider user input |
| Task beta, Unicode/newlines/shell-looking text/JSON-escaped NUL | 304 | Original JSON preserved; shell marker absent |
| Exact input ceiling | 32768 | Complete original JSON preserved |

Guest length/hash, host-held readback and actual synthetic provider request
agree. Every run completed with its actual child/thread cleanup consumed. This
selects firmware plus stdin for protected implementation. Protected original
input custody, task image selection and cancellation/refusal qualification remain
in the next delivery slices; no ordinary task adapter or operator CLI is enabled.
The synthetic provider returned a fixed answer, so this measures transport and
CLI execution rather than answer quality or general prompt-injection resistance.

The candidate follows the published [QEMU firmware file contract](https://www.qemu.org/docs/master/specs/fw_cfg.html),
[Linux firmware sysfs ABI](https://www.kernel.org/doc/Documentation/ABI/testing/sysfs-firmware-qemu_fw_cfg)
and [Codex stdin prompt interface](https://learn.chatgpt.com/docs/non-interactive-mode#use-codex-exec---when-stdin-is-the-prompt).
Native measurements establish the pinned behavior; current documentation alone
does not. The experimental firmware name claims no owned domain.

For example, after building and independently qualifying that diagnostic image:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_task_input.py \
  target/harness-gateway-probes/guest-composite/QUALIFIED_DIAGNOSTIC_ID opaque
```

Only `simple`, `opaque` and `boundary` select the fixed diagnostic inputs. The
image is distinct from the selected action image; old default/completion/action
program receipts remain unchanged. Full proof and image identity are recorded in
`docs/decisions/2026-10-29_operator-tasks-must-carry-original-work.md`.

### Private task-input file custody

`harness_guest_task_input.TaskInput` validates the closed version-1 contribution
or version-2 context-task JSON shape and retains its exact bytes. It rejects duplicate/extra fields, unsupported
kind/profile/version, invalid UTF-8 and byte-limit violations before creating a
file. Role/subject/objective limits match the Rust task data type, and the final
input cannot exceed32768 bytes. Valid whitespace and JSON escapes are preserved.

Version2 requires the five-field work object (including `target_event_id`) and
six-field context object shown above. Tenant/thread/reader/event IDs use their
typed canonical wire forms; the work Role must equal the context reader. Its
complete page contains1–64 unique events, consecutive versions starting at1,
an initial `thread.created`, and a matching `through_version`. Event envelopes
are closed; bodies remain arbitrary untrusted JSON objects. Timestamp calendar,
UTF-8 and finite-number checks do not consult a live clock or supply authority.

A contribution has a null target and may retain blind stubs. A revision names a
visible `thread.challenge_posted` event whose target names a visible
`thread.contribution_submitted`; both need string content. Missing/hidden targets
are refused whole. Validation cannot determine whether caller-created context
belongs to the authenticated tenant or current session: the actual original
Node capture and owning SDK handoff enforce those contracts.

Within an existing private attempt directory, it creates only `task-input.json`
exclusively. An existing name is refused even if its bytes match. Its read-only,
non-inheritable held descriptor and exact named-file metadata/content checks
reject replacement, changed bytes/extent/mode and symlink substitution.

```python
with TaskInput(work, data, deadline=original_cut, cancel=original_cancel) as task_input:
    task_input.check_preparation()
    filename = task_input.checked_path()
    # Retain this input and its directory through actual consumer cleanup.
```

The filename is derived from the current repository root at runtime. New use
requires the original cut/cancel checks; `check()` remains available after expiry
for cleanup inspection. Closing consumes its descriptor once and keeps evidence
on disk. Refused context entry closes the unused descriptor. The owner cannot be
copied, serialized, reinitialized or mutated through its interface.

This is data/file custody. It supplies no original Node-task binding or execution
permission; the actual Node handoff is described below. Nine real private-file
controls remain compatible, and four context/schema/private-file controls pass.
Actual imported-pipe contribution/revision inputs retain their exact bytes,
once-only startup phase and all four imported descriptors until explicit
cleanup; hidden revision content refuses without completing input. The writer
is joined and all four imports close. These are transport/file checks, with
Native context execution still pending. Four diagnostic controls pass;
one native opaque-input run through this owner preserves the original304 bytes
with actual VM/thread/FD cleanup. The fixed image bytes are unchanged.

### Original task custody in private guest control

`ActiveGuestTask::prepare_guest_control()` moves the actual active task/root and
its original command evidence into one anonymous control pair. Pair-creation
refusal returns that entire original task with the actual error. The control
cannot be constructed from a task JSON value, scope copy, hash or descriptors.
`task_run()` borrows original data; `into_task()` returns the same original task
and closes the remaining endpoints. Generic control has no task origin to return.

`check_original_task().await` compares the original admitted command and current
active admission under the same original Node. Cancellation leaves custody with
the caller. A matching earlier observation grants no later execution permission.
The existing original task owner and control share the same inspection logic.

The actual active turn retains the original admitted command privately. Each
task call reservation and Dispatch compares the current exact command inside
the same SQLite write transaction that checks admission and writes its hold or
marker. Waiting for a writer lock cannot preserve an earlier matching result.
Guest startup and execution admission use that same original-command check;
late evidence and cleanup remain recordable after work changes or expires.

`ActiveGuestTask::into_turn()` discards typed task intent while retaining these
original-command gates. Generic `prepare_guest_control()` refuses that turn and
returns it with the error; discarding the wrapper cannot select a fixture guest.
Use the actual typed task's control preparation to preserve its input and origin.
Generic host turns retain their existing admission behavior.

For example, this prepares data and returns its original owner:

```rust
let control = active_task.prepare_guest_control()?;
control.check_original_task().await?;
let records = control.task_input_frames()?;
let active_task = control.into_task().expect("original task retained");
```

Each future startup data record uses protocol4, kind `guest_task_input`, original
scope, sequence, byte offset, total input extent and a hex data chunk. At most1500
raw bytes enter each record, so32768 bytes use22 records. Each record remains
within the existing4096-byte control ceiling; SDK1 and ordinary control framing
are unchanged. Producing these immutable records writes no channel and claims
no once-only send, fresh grant or received-input proof. Even stale original data
can be inspected, so actual transmission still needs its original producer gate.

Task-bearing control accepts only its fixed task source and configuration.
Legacy source preparation refuses and returns the original custody and sources;
an ordinary fixture worker cannot silently run its startup prompt for task work.
The fixed handoff below preserves this distinction through actual startup.

### Once-claimed task startup input

`receive_task_input(startup, scope_id, deadline=..., cancel=...)` consumes bounded
protocol4 startup records through the actual imported pipe-control owner. It
claims input before any read, parent reader, preparation or slot borrow. The
claim is consumed even if input is malformed, incomplete, expired or canceled.
It cannot retry a read on that startup owner.

The receiver requires exact fields, original scope, sequence, byte offset,
consistent total extent and lower-hex chunks. Records stay within4096 bytes;
chunks contain at most1500 raw bytes and at most22 records assemble32768 bytes.
It validates the completed task JSON without changing bytes or creating a file.
Only the completed immutable scope/bytes pair becomes associated with that startup owner.
Ordinary preparation refuses task-bearing startup; a separate private task
preparation claim borrows its original control/data association once.

For example, a partial body at EOF leaves input incomplete: parent/preparation
and slot use remain refused, but the original descriptors stay held for cleanup.
Cancellation checks surround each bounded read; an already blocked read can
await the original startup cut. Native read/cleanup failures propagate with their
actual causes and owners. The fixed caller must finish all borrows before
`startup.finish()`; no timed join, descriptor census or detached cleanup appears
in this receiver.

Focused controls cover eleven isolated actual bootstrap/pipe/writer scenarios,
including opaque/full-size input, partial EOF, changed total, oversized frame,
expiry/cancellation, cancellation between reads, original read-error identity,
late input and legacy preparation refusal. Original startup/worker controls pass.
These are data-receipt and local-custody controls without a Node, task file, VM
or provider. The fixed Node send and worker staging below supply the separate
actual handoff; no execution qualification follows from this receiver alone.

### Protected task image and session binding

`GuestSession(..., task_data=original_bytes)` now retains a TaskInput in the
fresh private attempt before entering Images. Task preparation selects the exact
measured task initramfs:165605093 bytes, SHA-256
`bfc61672767fd7b31f1956180ac010a7c3130b5a0cc51207112137ead53bbc59`.
The program/image bytes are reused from R1020 without rebuild or relabel; they
are distinct from the old fixture/action images. A claimed artifact variant or
matching metadata cannot replace full original held-FD pin checks.

Task and action selection are mutually exclusive. Wrong task image refuses
before creating the VM disk; malformed task data or mixed selection refuses
before creating an attempt. VM arguments require the same retained input/work
and selected image together. The only new option is the fixed file-backed
`-fw_cfg` entry; task text never enters arguments or source. The task descriptor
stays host-held and the inherited driver/disk set remains three descriptors.
Existing no-task arguments are unchanged.

The task owner itself supplies its original cancellation signal. `vm.run`
requires that same owner and an explicit deadline no later than its original
cut. Input is checked before arguments and after the runtime version query;
replacement during that query refuses before VM creation. After execution,
original image and task-file checks feed diagnostic readback metadata, which
explicitly grants no Node authority.

Images remains the last entered scope. Pending VM cleanup consumes its original
child while the task descriptor, channels, work and runtime are still held;
only then can the task input close. Seven focused private-file/session controls
and existing session/VM controls pass. One actual opaque-input VM run through
this backend preserves304 bytes and consumes its original VM/thread/FD cleanup.
The pending-child ordering control uses a simulated child wait.

The fixed Node task handoff below selects this backend while continuing to refuse
legacy worker preparation. SDK/CLI opt-in, final task refusal/cancellation
qualification and trusted completion proof remain separate.

### Fixed Python task-worker preparation

`harness_task_broker_worker.py` selects the shared fixed worker body with its
literal task mode. It accepts no selector arguments and requires the existing
isolated interpreter, anonymous startup channel and null output roles. Task and
action modes cannot be combined. Ordinary serial/action entrypoints keep their
current preparation family.

| Startup phase | Protocol | Kind |
| --- | --- | --- |
| Fixed task preparation labels/policy | 4 | `prepare_guest_task_broker` |
| Ordered task data | 4 | `guest_task_input` |
| Prepared task readiness | 4 | `guest_task_broker_ready` |

The worker receives and validates complete input before starting its parent
reader. `GuestBrokerInputs.from_task_startup` then borrows the completed bytes
from that same startup owner, prepares the exact task image/file/session and
arms the original execution reader before publishing task Ready. Callers cannot
supply replacement task bytes to this factory. Later execution/call/notice
ordering uses the existing serial protocol3 machinery; readiness is no grant.

The validated scope and bytes are stored together in one immutable startup
binding. Both preparation and later input checks require that original context.
For example, receiving data for scope A then preparing labels for scope B refuses
before profile/task-file creation, even if the bytes are identical. This repairs
a gap found while implementing the new factory; byte identity alone lost the
validated scope. The binding still authenticates no original Node by itself.

Six actual bootstrap/pipe/preparation scenarios pass with small runtime/image
fixtures: opaque304 and exact32768 bytes reach task Ready; wrong image, malformed
input, legacy offer and changed scope produce no task Ready. No execution grant
is sent, no slot is claimed and no VM/provider starts. Actual control reader and
controller joins, task input and imported descriptors are consumed. The existing
startup/input/worker controls also pass, including preserved cleanup causes.

### Original Node task startup handoff

`HostGuestConfig::prepare_task_broker_sources()` holds only the fixed
`harness_task_broker_worker.py` entrypoint and marks its configuration as task
input. This remains read-only source/configuration preparation. Attaching it
requires the actual original task control. A generic root with a task source,
a task root with a legacy source, or copied task configuration paired with a
legacy script refuses before child creation and returns the original owners.

```rust
let sources = config.prepare_task_broker_sources()?;
let prepared = active_task.prepare_guest_control()?.prepare_guest_worker(sources)?;
let worker = prepared.launch_serial_broker(policy, certificate, startup_cut).await?;
let ready = worker.receive_ready()?;
```

The original launcher selects the fixed task script through the existing serial
route. After its actual child's clock preface, it sends task preparation and
the original bounded input records once. Each task send rechecks original
command/admission, held sources and the original contained cut. Partial sends
retain the actual root, channel pool and child for cleanup; no public retry or
replacement-input API is added. Strict protocol4 task readiness cannot be
replaced by ordinary serial readiness. Execution/call/notice remain protocol3.

Focused actual Node/native preparation delivers212 original task bytes to its
protected file before Ready4. Editing original work after readiness refuses the
once-only execution grant; its actual child is joined, no VM/provider or call
hold starts, and the original parent charge remains. This control uses the
retained exact task image and installed runtime with no credential available.

Readiness grants no VM or provider execution. The existing once-only execution
grant and each actual call reserve/Dispatch retain their fresh original task
checks. This private handoff adds no task SDK/CLI selection, trusted completion
proof, terminal report or settlement. Final task native/refusal/cancel controls
remain separately owned before those later integration steps.

### Original task input through actual execution

Three selected native cases carry original contribution work through actual Node
startup, the same fixed task image and VM, the original source pump, and an owned
synthetic TLS provider. Their canonical task envelopes contain239,299 and32768
bytes. The latter uses the full input ceiling and22 startup records. The opaque
case includes Unicode, newlines, shell-looking text and JSON-escaped NUL.

For each case, the original canonical task equals the protected task file and
the CLI's final user text in the actual source request. The guest's size/hash
markers and post-execution task readback agree. An independently observed TLS
body hash matches those exact source request bytes, under one original call's
Dispatch and known completion. The CLI also supplies its own preceding
environment message; the task comparison applies to its final user message.
The guest's task shell marker remains absent in these cases.

All actual source controllers, VM/direct child and TLS threads finish before
qualification assertions. Each case retains the full outer parent charge, with
one call hold and no task terminal, outgoing report or settlement. This verifies
original prompt delivery to the synthetic provider. It supplies no semantic
answer-quality proof, live-provider qualification or general injection guarantee.
Selected task refusal/cancellation is covered below. Bounded answer delivery
and the original task driver are implemented in their stated focused scope;
trusted host completion and SDK/CLI integration remain separately owned.

### Fresh task admission before source preparation

Source preparation reads the protected credential before announcing source
readiness; the later provider Dispatch is a separate boundary. An actual native
control found that changing the task after its call hold still allowed the old
synchronous source launch to reach readiness. No provider Dispatch occurred,
and all original source/VM/TLS cleanup completed before the failing assertion.

Task sources now use `GuestSourceCall::launch_checked().await`. It claims the
attempt and retains the actual prepared source on the controller before waiting
for the original Node's task/admission transaction. It also checks original
sources and time before proceeding to child/credential preparation. The serial
pump uses this path automatically. Public synchronous task-source launch refuses
and returns its original preparation; generic source behavior is unchanged.

For example, canceling this gate during a real SQLite writer lock leaves
`Launching` with the same actual prepared source, pending hold and endpoint.
Guest control closes, and neither checked nor synchronous launch retries that
attempt. This state contains no transferred source child and fabricates no
failure receipt. The original VM still needs its actual cleanup; the call hold
and full parent charge remain retained.

Three native controls cover synchronous bypass, changed task and canceled SQL
wait. They start no source child or provider after refusal, preserve original
task input and consume actual VM/child/TLS cleanup. The distinct/opaque/full-size
task-input positives also pass through the new gate. Broader task fault/cancellation
coverage and SDK/host proof/CLI integration stay separately owned.

### Task refusal and cancellation with pending work

Selected actual task VM controls change the original work before reservation
and after protected source readiness before Dispatch. The former retains the
same reservation error and creates no call hold; the latter retains the actual
source and first dispatch error, with its existing hold and no marker/provider.

A third control cancels the original grant while a real SQLite writer blocks
Dispatch. The same source box remains `Dispatching`, and another grant cannot
retry. The control retains the original unresolved hold snapshot; it does not
reconstruct a pending capability. This particular blocked-BEGIN case writes no
marker. Other cancellation points can leave marker uncertainty and must keep
their conservative original charge.

All three consume actual source/VM/direct-child/TLS cleanup before qualification,
keep the original task file and post-execution readback, and retain the full outer
charge without task terminal, outgoing report or settlement. These are selected
synthetic refusal/cancellation controls. The actual wrong-image control below
completes delivery qualification; driver/host proof and SDK/CLI stay separate.

### Actual task wrong-image refusal

An actual original task startup deliberately selects the retained, qualified
serial-action artifact instead of the task artifact. Its165604828-byte initramfs
and published action pin are independently read with bounded buffers before and
after the control, while the same original read-only CLOEXEC descriptor stays
held. This is a valid image for its existing scope, with different fixed bytes.

Task startup produces no task Ready, VM disk, VM output/receipt, provider request
or inner call hold. Its actual fixed child exits1 and is joined; original input,
root, TLS cleanup and full parent charge remain. The controller observes EOF,
which alone does not attest a specific internal peer cause. The matching task
image's native preparation and actual task-input positives are separate retained
controls. No image is rebuilt or relabeled for this check.

The delivery implementation and its selected native input/refusal/cancellation
qualification are complete in this stated scope. Bounded answer data/transport
and the original owning driver, task SDK and joined host completion are now
implemented with focused checks and selected native fault qualification. CLI
integration and broader gates remain required before operator task selection.

### Task answer and trusted completion

The Python result now projects bounded opaque answer bytes with
`result.task_answer()`. Task workers send bounded answer records before the
existing final lifecycle observation. The original Node worker retains complete
answer data with `received_task_answer()`. The fixture SDK still outputs its
diagnostic summary; the distinct task SDK returns the complete answer after
actual join. The original joined result can separately prepare the host finisher
through the verified path described above.

Projection requires successful complete child/capture/input observations and
one ordered fixed CLI JSON section with one thread and successful turn. It
returns the final completed `agent_message` text without trimming or truncation;
earlier progress is allowed. For example, an actual empty final message returns
`b""`, while a missing message refuses. Unicode, newlines, NUL, quotes and leading
or trailing whitespace stay exact UTF-8 data. An observed native metadata warning
before `turn.started` is a diagnostic, never an answer or accounting fact.

Duplicate markers/keys/item completions, failed/missing/duplicate turns, malformed
UTF-8/JSON, lone surrogates, nonfinite numbers, invalid ordering, partial or
oversized capture/answer refuse. JSON values have an explicit depth32 budget,
with a quote/escape-aware container guard before decoding; parser defaults are
not that bound. Literal braces inside answer strings remain data. The raw answer
limit is32768 bytes and combined console limit65536 bytes. Escape-heavy maximum
answers may exceed capture and must refuse; success never returns a truncation.

Six focused projection and six original result controls pass. The production
parser also projects the expected38-byte answer from retained native console;
this is data extraction, not a new native run, original ownership or host proof.

The task-only answer codec is also implemented as data helpers:
Rust `GuestTaskAnswer::from_bytes`, `frames` and `parse_chunk`, and Python
`harness_guest_task_answer_wire`. Each JSON payload has exactly these fields:

```json
{"protocol":4,"kind":"guest_task_answer","scope_id":"original_scope","source_sequence":7,"chunk_sequence":1,"offset":0,"total_bytes":0,"data_hex":""}
```

That is the complete empty-answer record. Nonempty records carry1500 raw bytes
as lower hex, except the final shorter chunk. Each payload is at most4096 bytes
and has a four-byte big-endian length prefix. At most22 records carry32768 raw
bytes. Scope must be a1–256-character ASCII identifier; source numbers are
1 through the signed64-bit maximum. Chunk sequence starts1, offset starts0 and
both advance exactly; total stays fixed. Unknown/duplicate fields, booleans in
integer fields, another family/context, wrong extent/order and non-lower hex
refuse. These caller-supplied labels are data, never original source proof.

A chunk can split a UTF-8 character:1499 ASCII bytes followed by `雪` puts only
its first UTF-8 byte in chunk1. Decode complete assembled bytes, after checking
the declared total, rather than each chunk separately. `parse_chunk` returns raw
data and total; the future actual receiver must retain that total and require
full assembly before exposing an answer. The constructors alone do not establish
that a complete declared wire stream was received. Four Rust controls, including
actual byte-identical Python exchange, and three Python controls pass. No channel
read/write or once-only publication is implemented by this codec leaf.

Actual task transport uses the existing final publication/receive claims.
The Python publisher first requires original broker/guest/input cleanup and every
actual serial exchange retired against the original response owner. Only the
actual task input selects answer publication. It encodes the projected answer
and following protocol3 lifecycle record before writing, once, under the original
work cut. No concurrent publisher can interleave after the broker has joined.

On Node, the original serial reader lock and final-read claim cover every answer
chunk and the following lifecycle observation. Expected scope comes from the
actual root; expected source sequence is the guarded consumed-source count.
Only full bounded UTF-8 assembly plus valid final lifecycle/source checks stores
an answer. Partial/invalid/expired reads close control, keep the actual worker
and spent claim, and cannot retry or expose partial answer data. Successful data
remains inspectable after expiry/cleanup, without becoming host proof. Ordinary
serial workers still send and receive lifecycle-only records.

Three focused stream controls cover empty/split-UTF-8/maximum assembly,
truncation/foreign source/changed total/wrong family/invalid UTF-8, expiry and
shutdown. Three controlled publisher tests cover task answer ordering, empty
text, ordinary lifecycle-only behavior and spent claims on refusal. Actual
Node/VM/source/TLS runs for239/299/32768-byte original task inputs each retain the
expected38-byte answer and refuse a second final receive before all original
cleanup. The native answer size in these runs is38 bytes; maximum answer and
fault controls are stream/data evidence, not a complete native fault matrix.

The pure data foundation now exposes
`GuestTaskRun::matches_source_request(&request_bytes)`. It accepts at most2MiB
of strict JSON and compares the last user message's single `input_text` string
with the entire canonical task envelope. An earlier CLI environment message and
later function/reasoning/assistant history are allowed. Changed text, alternate
string/multipart content, missing task, duplicate keys (including nested or escaped
keys), malformed UTF-8/JSON or oversized input refuse. Task text is compared
without trimming or reserializing it. For example, adding a newline to that text
refuses even if the embedded task JSON would still parse.

This API compares data only. The actual task source preparation now uses it
with the original task retained on the worker. It opens the fixed `request.json`
name relative to the original held work-directory descriptor, with no-follow,
read-only, nonblocking and close-on-exec flags. The file must be private, owned,
same-volume, regular and single-link, with no extended ACL. Its exact extent must
match the original Call and fit both the held policy maximum and2MiB; SHA-256
must match that same Call before the whole task-text comparison can pass.

The preparation retains the descriptor, full bytes and metadata. Existing source
checks compare the held bytes and reopened original name, before and after the
checked launch's SQL wait and through source readiness/grant. For example, an
identical-byte replacement after preparation refuses because it changes the
held identity. An edit during the SQL wait also refuses before source launch.
Canceling the wait retains the same preparation and spent launch claim. The
protected Python capsule checks remain required at actual input use; generic
source preparation does not add this task-only reader. Matching bytes remain
data checks under original custody, never an independent execution permit.

Focused protected-reader controls pass, plus four actual VM cases for edit,
identical-byte replacement, edit during SQL wait and canceled wait. The same
image still delivers239/299/32768-byte original tasks to the independent TLS
fixture through this binding. This is selected synthetic request/lifecycle
evidence. Full answer transport and joined host completion are described in
their own sections; source matching alone supplies neither.

The source foundation and remaining implementation have four responsibilities:

| Boundary | Required behavior |
| --- | --- |
| Original source request | Bounded protected read tied to actual Call/held work; exact original task in final user input before source-child/key preparation |
| Opaque answer | Strict successful-turn projection, final completed agent message, at most32768 UTF-8 bytes without trimming/truncation; existing65536-byte capture cap also applies |
| Private answer delivery | Task-only protocol4 chunks of1500 raw bytes, each within4096-byte control frame; original scope/source sequence/cut and once-only receive retained |
| Trusted completion | Actual original root/source associations, known results, answer, successful original lifecycle checks and all consumed joins; atomic original task association at terminal write |

An actual empty final text can remain opaque content; a missing message or failed,
incomplete or oversized capture cannot become success. Answer data will precede
the existing protocol3 final lifecycle observation. Neither a frame/hash nor SDK
Completed can construct a host proof. The actual trusted result must retain the
original owners through canceled observation, metadata recovery and join.

At terminal reporting, the original task comparison now occurs inside the
actual terminal transaction: a task changed during a writer-lock wait refuses
the earlier task's answer. The actual finisher supplies its admission-captured
command bytes; no SDK payload or caller proof supplies them. This does not gate
late cleanup on fresh spending admission.
Successful execution still does not prove the model's answer is true.

Source/answer transport, owning driver and SDK data bridge are implemented
under PEER-COLLAB.4.3.3.5, including verified original joined completion and
atomic terminal association. Selected shared task SDK conformance passes;
selected native task faults also pass. Operator CLI remains pending.
The canonical design and exact implementation order are in
docs/decisions/2026-10-29_original-task-answer-and-host-proof.md.

### Actual CLI startup inside the outer boundary

An offline experiment now wraps the installed Codex CLI itself with the public
native sandbox. A fixed private workspace, runtime/temp state and explicit
environment admit the required startup while keeping synthetic workload-key
reads and host/workspace writes denied. An active proxy permits an allowed local
HTTP fixture, rejects a different requested host and rejects direct networking.
The CLI completes the fixture's answer with its synthetic token receipt. This
is an actual harness process consuming a stub response, not a live provider run.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_startup.py
```

The receipt reports `startup_candidate_qualified: true` and
`production_profile_qualified: false`. It retains each invocation's output and
attributes the fixture POST to the corresponding attempt. Three script controls
refuse failed/unfinished startup, a missing or another attempt's receipt, denied
positive inputs and a dead configuration canary.

Two limits matter for operators. Model traffic attempted a direct connection
despite the command proxy environment, so the experiment explicitly routes its
synthetic provider to the helper's actual listener. This HTTP route does not
qualify provider TLS or credentials. Also, the `localhost` domain rule permits
a second local service on another port; it cannot isolate a local inference
gateway. Exact gateway access and credentials outside the harness remain due
before the production launcher or node opt-in.

The fixed run ignores its local user config and skips the synthetic startup-MCP
command. A positive control loading that valid config creates its marker. The
CLI's attempted ambient skills scan is denied by the outer profile. This measures
one startup configuration control; it does not qualify every plugin/MCP path or
model-directed tool action. The actual request still advertises command tools.
ACTION-BOUNDARY and the malicious-action suite remain due. Full evidence and the
selected gateway experiment are recorded in
`docs/decisions/2026-10-03_a-command-proxy-is-not-the-model-provider-route.md`.

### The exact gateway experiment

These experiments retain their receipts, failed-test payloads and pinned inputs
under `target/`. Daily artifact cleanup uses the guarded census and preserves
cited evidence and build caches; it does not use `cargo clean`. The latest
cleanup record (`docs/ARTIFACT_CLEANUP.md`) records what was eligible and
what was removed. A zero-removal cleanup is a valid result when every artifact
is still needed.

The installed public CLI schemas do not qualify a destination port rule. Custom
macOS sandbox profiles are unsupported for third-party products, so the next
experiment uses installed QEMU through its public interface: a guest with no
network interface, host filesystem share or guest agent, and private writable
state backed by this repository's volume. Trusted guest boot has now run on
local macOS/aarch64 with QEMU 11.1.1/HVF; this is not actual harness qualification.

The complete guest root moves to its private 256 MiB disk before controls run.
Permitted input, private writes and guest loopback work. The observed guest has
only `lo` and `vda`, with no mounted host share. Synthetic host-file reads through
both direct and symlink paths fail; the parent's environment marker is absent.
Neither guest loopback nor the default-gateway attempt reaches a host service
that responds before and after the test. The final boot receipt qualifies all
15 required observations, and four Python controls pass, including unsafe assets
and a hanging child terminated and reaped. Earlier failed starts remain refused.

To reproduce this boot experiment, place the publisher's pinned Alpine 3.24.2
`alpine-virt-3.24.2-aarch64.iso` and `alpine-minirootfs-3.24.2-aarch64.tar.gz` in
`target/harness-gateway-probes/assets/`. Their exact sizes/digests are recorded
in `docs/decisions/2026-10-03_guest-boot-is-not-harness-qualification.md` and the
probe itself; wrong or symlinked assets refuse before boot. Then run:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest.py
```

It returns a root-relative private evidence directory and separate
`guest_boot_qualified`/`production_profile_qualified` fields. The latter remains
false. OS bootstrap RAM is transient; writable workload data and outputs use the
repository-backed disk/files. The observed native runtime is a required read-only
external toolchain input. TCG/Linux and hypervisor escape resistance are unqualified.

The next experiment also runs publisher-pinned Linux Codex 0.160.0 version/help
inside the guest and completes one private two-way byte exchange. It configures
2 GiB memory, a 1 GiB private root disk and one read-only public driver image.
The observed block devices are exactly the private disk and that read-only asset;
there is still no NIC or host-directory share. These costs belong to this probe,
not a selected production profile.

The first fixed port-number assumption fails; the actual port is `vport2p1`.
The probe instead selects the exact configured name, requires a character device,
then exchanges fixed markers through private FIFOs. All 23 required observations,
three channel controls and four prior boot controls pass. The original one-disk
guest still passes. With the pinned public Linux distribution in the same assets
directory, reproduce this separate experiment with:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_channel.py
```

Its receipt separates `runtime_channel_qualified` from production qualification,
which stays false. Version/help and a marker exchange make no inference request.
They do not qualify a provider credential or malicious model action.

A separate host broker prototype now makes bounded synthetic inference requests.
Its selected loopback endpoint, POST route and model are fixed by the host;
request bytes cannot choose host services or commands. Defaults are one call,
2 MiB request, 1 MiB response and at most 2,048 output tokens within a fixed
deadline. For example, the permitted Responses request reaches its authenticated
fixture; another route, malformed frame, exhausted budget or pre-cancelled work
refuses before a POST. An admitted attempt keeps its charge when TLS, transport
or an in-flight cancellation fails. There is no automatic redirect or retry.

The synthetic credential enters only host-side curl stdin, with ambient config
and proxy disabled. It is absent from request bodies, child argv/environment and
guest-facing output. Eight controls pass, including trusted TLS, wrong CA/name,
unknown-length oversized output, escaped credential reflection and cancellation
or deadline after the fixture sees a request. All children and services finish.
Reproduce these host-side controls with:

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_inference_broker.py
```

This broker is restricted to local synthetic fixtures; its call counter is not
durable node budget accounting. No real provider credential or production
integration is qualified.

A separate end-to-end probe now completes actual Linux Codex through that named
channel and host broker. Its fixed guest-loopback HTTP bridge admits only the
bounded Responses route. Exactly one authenticated host fixture POST yields one
fresh attempt-specific assistant message and a completed turn. The generated
synthetic credential is absent from guest artifacts, model request and console;
the private host-file canary is absent from the request and remains unchanged.
The first bridge output-path typo caused stream decoding failure despite a
successful POST; that run remains a refused qualification.

The actual guest's valid second request is denied by its spent call allowance,
and another route refuses locally. A paired actual Linux startup-config control
touches its MCP canary when loaded, while the isolated invocation leaves it
absent. The loaded-config request receives a separate tool-policy refusal and
makes no additional provider POST. These reasons are recorded distinctly.
All 28 required observations and eleven guest controls pass, with every child
and service finished. Reproduce the actual combined experiment with:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_inference.py
```

The report's `guest_inference_qualified` describes this synthetic run only;
`production_profile_qualified` remains false. Usage in the fixture is invented
test data, not live tokens or cost. The combined fixture uses host-local HTTP;
TLS is covered separately by the host-broker controls. Malicious model actions,
production storage/output limits and both durable node budgets still need proof.

`PEER-COLLAB.4.3.2.2.1.2` closes trusted boot and host-access controls; `.1.3.1`
closes public CLI version/help and transport. `.1.3.2` closes host typed-broker
controls and `.1.3.3` actual synthetic guest completion/credential controls;
`.1.4` assesses the
evidence before a production profile is chosen. Malicious actions, launcher
wiring and node budget gates follow. Choosing a VM is not a confinement proof
or a release/security gate promotion.

Assessment selects this demonstrated guest as a conditional operator choice for
the first implementation. Its evidence is local arm64 macOS/HVF with the pinned
QEMU, Alpine and Codex versions; other hosts/accelerators or Claude remain
unqualified. The fake node acquires no default VM dependency. The configured
2 GiB memory and 1 GiB private disk are visible costs of this optional profile.

The retained sample uses 248,267,526 logical bytes for its shared publisher
assets and 1,266,903,299 for its attempt files. Native allocated file blocks are
248,274,944 and 667,131,904 bytes respectively: about 873 MiB together. Sparse
disk size and allocated storage are different. These are dated file sums,
excluding directory/filesystem metadata; peak memory, preparation time and
production throughput have not been measured. Reproduce the storage census with:

```bash
python3 -B scripts/project_env.py python3 -B scripts/assess_harness_guest.py \
  target/peer_harness_guest_inference_mcp_final.json
```

The production prerequisites remain separate: protected same-volume runtime
storage; fixed TLS/credential/input policy; authoritative host provider receipts
and aggregate spend; bounded preparation, logs and process cleanup; compiled-in
adapter conformance; actual malicious-action controls; both node budgets; and a
separate bounded live receipt. Guest console output cannot settle money. A
missing prerequisite refuses opt-in; the assessment enables no real node today.

The first storage primitive is implemented and tested locally. The trusted host
sidecar can hold repository-derived directory descriptors, validate owner,
same-volume/type/mode/native ACL, and create exclusive 0600 files before writing
private bytes. It refuses unsafe paths, links and changed files. An actual
inherited-ACL control refuses before the first byte; replacing a directory name
cannot redirect a write through its held descriptor. Existing permissions are
preserved. Seven controls pass on macOS; this is bounded private-file storage
(up to 2 MiB), with no Linux qualification, large-image preparation or launcher
integration yet. No node option becomes available from this primitive alone.

Protected operator profile and publisher-asset admission is now implemented as
a read-only prequalification tool. It accepts only the fixed local Darwin/arm64
candidate and private repository-relative profile/assets/attempt roots. The
verified public assets remain open through held descriptors; bounded size/hash
and metadata checks refuse missing, linked, writable or changed assets. Seven
profile and thirteen affected guest controls pass, including simulated root
relocation. Actual retained Alpine/Codex assets pass. Its receipt explicitly says
asset qualification, zero VM/provider starts and launch false.

Installed public dependency admission now also qualifies locally: actual QEMU
11.1.1/OS curl 8.7.1, advertised HVF/pipe and ARM virt properties. Five version/help
queries use private repository-local working, home and temporary directories, at most
16 KiB combined output, a ten-second query deadline, cancellation and owned
group/child cleanup. Fifteen controls pass. The first ARM chardev-help query
needed an explicit virt machine; the corrected native query passes. Installed
OS/toolchain binary/library reads are necessary external inputs and remain
read-only; their administrators remain trusted. No VM/provider workload starts.

An operator-prepared private profile has this bounded shape (no credentials):

```json
{
  "version": 1,
  "profile": "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1",
  "assets": "target/harness-gateway-probes/assets",
  "attempts": ".project-data/harness/attempts"
}
```

Store it as a 0600 regular file in an owned private directory without an extended
ACL. Assets and attempts must already exist on the repository volume with safe
permissions; the tool preserves operator objects and refuses unsafe/missing state.
The original profile file now stays open read-only and noninheritable through its
consumer. Later metadata checks compare its held/named identity and version stamp,
in addition to directory and asset custody. Replacing identical bytes, changing
content/version or making that file non-private refuses; prepare a new original
session after an operator configuration change. R0921 repairs a reproduced gap
where only the parsed snapshot, directories and assets survived the initial read.
For public dependency prequalification only:

```bash
python3 -B scripts/project_env.py python3 -B scripts/harness_runtime_dependencies.py \
  .project-data/harness/profile.json
```

The receipt names public-query qualification and launch false. Initial OS process
creation is not a hard realtime guarantee. Bounded image preparation and the
remaining credential, spend, launcher, adapter/action/node-budget and live
prerequisites still precede any real-node opt-in.

The next preparation experiment refutes treating native limit declarations as
binding limits on this host. A requested 48 MiB address-space ceiling is refused;
a one-second CPU setting reads back as one while a controlled child completes
3.2 process CPU seconds. Independent public C ABI and Python results agree,
with default/unblocked SIGXCPU and native execution checked. Six finite children
are reaped and the judge correctly refuses the premise; three controls pass.
This is evidence about these tested settings, not every Darwin limit or a kernel
bug. Parent CPU/footprint supervision is owned next, with truthful precision and
strength: a polling monitor cannot be called a hard OS ceiling, and a request
requiring an unavailable hard cap must refuse before worker/VM launch. Streaming
preparation and actual guest regression still follow; no real node is enabled.


The recorded follow-up public-counter calibration covers Darwin 27.0/arm64.
Version-0 CPU uses Mach ticks: the public 125/3 timebase conversion yields
0.4044 seconds against independent worker clocks near 0.4040 seconds. A living
64 MiB touched allocation raises reported current footprint by about 64 MiB.
Fifty observations and six controls qualify units, identity and refusal behavior;
the finite child is reaped. A sample taken after exit may report zero footprint.
These are the direct process's sampled current usage, with a stable start token
while its PID is unreaped. They establish neither a lifetime peak nor total
process-tree usage. Missing/changed/nonmonotone counters refuse. The parent
watchdog is still next and must state its best-effort precision/overshoot and
refuse an unsupported hard-cap or whole-tree-metering requirement before launch.

Owned native cleanup now observes exit without reaping the leader, sends all
TERM/KILL group signals while the PID stays reserved, then consumes the direct
result. An already-reaped or unknown child refuses signalling. This fixes a
reuse window in the diagnostic query/broker/guest helpers; no unrelated-process
signal was observed. Native Darwin EPERM for a sole exited leader is accepted
only after a bounded public census confirms exactly that held zombie, never
merely because the leader exited. Six new and 49 affected controls plus actual
query/metric regressions pass. This retains group identity; it does not prove
hostile descendants cannot escape or provide whole-tree resource accounting.
The monitored runner remains next; no real node or new launch claim follows.

A later clean checkpoint records a partial-output control's intentional write
error together with unconfirmed group signals. Two bounded native diagnostic
banks pass and do not explain that failure. Diagnostic repair12.2 now retains
actual TERM/KILL errno, confirmation outcome, observed exit and the bounded
census result/errno/PIDs on cleanup exceptions. `error.signal_evidence` exposes
the structured record; an exception note prints the same facts in tracebacks,
including when the monitor groups output and cleanup errors together.

For example, the controlled refusal test distinguishes TERM EACCES (`13`) from
KILL EPERM (`1`) and retains a census with two PIDs. The helper still refuses
that group; recording the facts grants no confirmation. The controlled test
fails before repair and passes afterward, with all38 directly affected controls
passing. Boolean success/refusal rules, grace/reap budgets and final signal
before wait stay unchanged. Original native cause12.3 remains open; the complete
checkpoint still needs another clean run.

That next run captures a distinct mailbox cleanup failure with actual evidence:
TERM EPERM while the exit observation is false, followed by KILL EPERM and an
exact sole-held-zombie census. Repair3.15 now permits that precise transition
only after another fresh strict census, while the same PID remains held and
before the only wait. It requires count1, errno0 and exactly that held exited
PID; unknown, extra, missing or wrong PIDs still refuse. The original TERM
observation stays false, with the later proof in term.final_confirmation.
Another signal error cannot use this path. Both signals and existing time
budgets stay unchanged. Controlled RED/GREEN,51 affected Python and four native
task-worker controls pass. The subsequent complete clean checkpoint on88a80d70
passes all eight steps, including1,190 Python controls and the full PG/demo bank.
This attributed case and that pass do not retroactively explain the four older
traces. Their causal owners stay open/P1 before affected runtime production
qualification. The November6 engineering disposition permits source publication
only through fresh complete local and actual remote verification, with these
limits stated; it grants no runtime activation or release qualification.

The recorded trusted-worker monitored runner qualification covers Darwin 27.0/arm64,
with an explicit caller-selected `monitored` strength and `trusted-direct-process`
scope. On 2026-10-26 the current macOS27.0.1 host initially refused the
exact27.0 predicate. R0813 then measured53 public samples (CPU0.40474s versus
independent clocks near0.40425s, footprint delta about64MiB) and all8 native
monitored cases before adding exact27.0.1 support. CPU denial observed0.20381s
against0.2s; footprint denial about85.61MiB against48MiB. Nine focused controls
preserve unsupported-host refusal. Configured Node readiness/EOF passes under
the real guard; the Node grant implementation described below does not qualify
unrun VM/model/TLS workloads. R0895 routes the fifteen affected archive/newc and
guest source/composite/paused-VM diagnostics through that same exact-profile
publisher and typed label reader. New receipt headers name the actual supported
macOS product version; these labels do not use the Darwin kernel release. On
2026-10-27 this host reports macOS27.0.1, kernel27.0.0 and arm64, so its selected
label is `darwin-27.0.1-arm64`. Unknown patch versions, systems, architectures and
malformed labels still refuse. Historical `darwin-27.0-arm64` receipts remain
readable under their original scope; no stored receipt is relabeled.

The focused controls check header construction before file/child work on both
supported product versions, unsupported-patch refusal, and guest receipt judges'
old/current/malformed labels. They do not run the affected native workloads.
Those workloads still need their actual current-host receipts under native4.4
and the later full checkpoint38.3. A recognized label alone proves neither
receipt provenance nor workload execution. Historical27.0 measurements below
retain their original scope. Evidence: `docs/tasks/PEER-COLLAB.md`, R0895.
See `docs/decisions/2026-10-26_exact-macos-patch-monitored-calibration.md`.

On 2026-11-10 the installed macOS27.2.1/arm64 host first refused because its
exact profile was uncalibrated. Actual public CPU/timebase/rusage/footprint/start
identity and eight fixed candidate monitored cases subsequently pass, with nine
actual children reaped, pipes closed and private cache lookups still empty.
Production admission stayed closed during proof; only afterward was exact27.2.1
added. Worker dispatch precedes parent diagnostic imports so the fixed0.15s
controls reach their TERM handler; no limit or acceptance check was relaxed.
This establishes direct trusted-worker monitoring only. It adds no hard cap,
whole-tree or inherited VM/provider/Node qualification. Historical results retain
their scope and the full mailbox TLS run now has its own actual positive with
complete input/response and all three direct children/pipes/held descriptors/server threads
consumed. This does not qualify the original Node/source/VM path. Evidence:
`docs/decisions/2026-11-10_current-monitored-host-qualification-gap.md`.

The shared owned-child cleanup also handles a measured Darwin exit transition:
TERM can succeed, then KILL return `EPERM` before unreaped exit is visible.
Final-signal confirmation waits for that visibility within the existing
one-second cleanup budget and still requires the exact zombie-only group census.
The same original PID stays reserved; direct wait uses the remaining budget.
Unknown/extra-member census still refuses, and no signal follows reaping.
This adds no descendant-escape, whole-tree or hard realtime guarantee. Native
discriminator and focused repair evidence: `docs/tasks/PEER-COLLAB.md`, R0895.

The shared reaper preserves simultaneous caught TERM/grace, cleanup-clock,
KILL and wait exceptions as their original objects in a `BaseExceptionGroup`.
A later wait failure cannot replace an earlier interruption. Single-error
behavior, the existing one-second cleanup budget and the order of all group
attempts before the only wait remain unchanged. Explicit unconfirmed-group
results still refuse. These focused cleanup controls include actual held-zombie/
group observations; the coupled original VM/source fault proof remains separate
at `.4.4.5.5.3.2`. Evidence: `docs/tasks/PEER-COLLAB.md`, R0914.

Monitored cleanup now preserves its original exceptions alongside ownership.
The private fixed engine also accepts an optional empty `_errors` list for its
actual owning caller. Handled observation/output/cleanup/late identity exceptions
remain available by exact object identity and order even when confirmed cleanup
returns an ordinary uncertain receipt. Invalid/nonempty collections refuse before
a child; prior causes are not cleared. This is private diagnostics only: it adds
no exception text to receipt JSON, changes no default public receipt/raise or
signal/wait behavior, and supplies no producer/use-once/accounting authority.
Mailbox execution will retain it alongside its own original physical custody.

The private fixed engine also accepts an original before-spawn check after
metric/work preflight waits, and a fresh bounded capture collector. Invalid or
nonempty collectors refuse before a child. The collector retains the first raw
stdout/stderr/receipt on normal and raised cleanup paths; no exception object is
serialized. These internal seams let the actual mailbox owner keep its original
final boundary and partial evidence. They grant no once-use, outer join or
accounting proof. Public default callers keep their existing behavior.

When direct reaping remains unconfirmed, `CleanupPending.errors` is a tuple of
the actual observation, streamed-output and cleanup exception objects; the same
pending object still owns its original child and receipt. These private causes
are not serialized into receipt/usage data and grant no new cleanup authority.
A first interruption cannot hide a later group/wait/pipe-close error.

If the direct child was already reaped but cleanup is uncertain, the engine
raises the original failure, or a `BaseExceptionGroup` retaining simultaneous
causes. It supplies no new pending handle and never retries a numeric PID.
Normal receipts, including observation/output refusal followed by confirmed
cleanup, retain their existing shape and behavior. Small actual-child controls
qualify these cause paths; coupled native pending/interruption remains separate
at `.4.4.5.5`. The isolated broker-execution functional bank now labels its VM
and work clock as controlled: it tests actual FIFO/source ordering with a fixed
logical cut, independent real I/O/child timeouts and no elapsed-time claim.
Actual source/guest clock qualification remains in the dedicated original native
controls. Evidence: `docs/tasks/PEER-COLLAB.md`, R0912.

 Hard-cap, whole-tree, unsupported host/API and invalid/expired requirements
refuse before creating a child. Eight native cases and twenty controls pass,
including bounded combined output, CPU/footprint denial, TERM-ignore deadline/
cancellation, missing observations and nonzero exit. All results are consumed.

These thresholds are visibly sampled: a 0.2-second CPU guard observes 0.2186
seconds, and a 48 MiB footprint guard observes about 88.2 MiB in the final run.
Receipts report the overshoot and observation gaps; they leave lifetime peak and
whole-tree totals unknown. Interrupted CPU is an observed lower bound, not final
settlement. Retained versus observed output bytes are separate. Unconfirmed
reaping keeps an owned handle for its caller to finish. Native calls/process
creation have no hard realtime promise. Streaming image preparation still comes
next, then actual prepared guest regression; no real node is enabled.

Private prepared-file output now reserves admitted file slots and maximum logical
lengths before exclusive creation, checks permissions/native ACLs before the first
byte, and bounds chunks and empty sparse disk lengths. Completed files and parent
are synced; failed writes retain partial evidence and close their descriptors.
Existing operator objects are preserved. Held-directory writes survive a renamed
parent, and the store now rechecks a later nested Git marker before operations.
Nine new and 51 affected native controls pass, including an inherited ACL that
leaves an empty private file with its ACL intact.

Logical sparse length, bytes actually written and allocated file blocks are
separate receipt fields. Physical-volume capacity and filesystem metadata remain
unknown; these ceilings apply to newly admitted outputs, not all existing files
or unrelated activity. This is an output primitive. Bounded archive metadata/
member parsing and actual image assembly are still next, under the explicitly
selected monitored guard; no prepared guest or real node is enabled yet.

The gzip framing reader now qualifies over the two pinned public package streams.
A trusted caller supplies an independently verified exact compressed extent;
source reads and decoded chunks stay within64KiB, optional headers/members and
expanded bytes have finite ceilings. It verifies header/payload checksums, sizes,
member EOF and exact framing; unsupported padding/trailing data and truncation
refuse. Cancellation preserves known IO/decoded accounting. Read-all is refused,
no compressed or expanded package body is materialized, and no host extraction
occurs. Earlier chunks remain provisional until the entire framing validates;
a later failure permanently prevents completion and keeps incomplete evidence.

Four fixed native children stream the actual inputs with the bounded reader and
independent public stdlib gzip, under explicit monitored guards. Counts and SHA256
match:8,949,760 raw decoded bytes for Alpine and401,776,640 for Codex. These include
tar headers/padding, distinct from file-body sums. The larger bounded run observes
about0.73CPU seconds and15.2MiB current footprint; no lifetime peak/tree/hard-cap
claim follows. All four children exit0/reaped, stderr empty;13 new and33 total
focused controls pass. No VM/provider is started. Tar names/links/metadata, newc,
actual image assembly and prepared guest regression remain next. The
canonical gzip record (`docs/decisions/2026-10-03_gzip-chunks-remain-provisional-until-framing-validates.md`)
contains exact receipts, bounds and provisional-output examples. No real node
option or production readiness follows from gzip qualification.

The actual tar contract census now identifies the subset for the next parser.
Alpine has515 logical entries in older GNU headers, including335 symlinks;
Codex has54 logical entries in POSIX headers plus54 short local PAX mtime
records. Two native monitored raw/public streaming passes reconcile decoded
counts/hashes and file-body sums. Eight new/41 focused controls pass; all children
are consumed. This qualifies the census; the strict parser remains due.
The tar and APK public census use r| streaming on supported Python3.11+.
Python3.13+ additionally disables tarfile member caching with stream=True;
3.11/3.12 omit that newer option and retain the existing finite entry, metadata
and decoded-byte limits. The27 affected synthetic controls pass on3.12/3.14;
this compatibility repair does not add fresh native or remote qualification.

Guest links require guest-root semantics. For example, usr/bin/yes points to
/bin/busybox inside the guest;306 Alpine links use absolute targets and26 contain
parent components, all lexically within that root. The next parser preserves
validated literal targets as archive data and refuses traversal above guest root,
Git targets and unsafe entry paths. It performs no host path lookup, extraction
or link following. Neither input has entries beneath a symlink. Unknown metadata,
special/sparse objects, duplicate overwrites and forward/unknown hardlinks retain
strict refusal ownership. The tar census record (`docs/decisions/2026-10-03_tar-links-belong-to-the-guest-root.md`)
records the complete measured format, bounds and limitations. Newc/image/guest
and production qualification remain next, with no real node enabled.

A later boundary control found that slash-only absolute entry names became the
relative archive root when trailing slashes were trimmed too early. The shared
guest-path validator now rejects the absolute spelling before that normalization.
Relative ./ remains root for directory admission; validated literal guest symlink
targets are preserved. It rejects malformed strings/components and guest-root
escapes without host path lookup, extraction or link following. Six new/47 focused
controls and actual two-archive regression pass, with all prior census facts
identical and both children consumed. The absolute-entry repair record (`docs/decisions/2026-10-03_absolute-entries-refuse-before-root-normalization.md`)
contains the before witness and DOC-0272 correction. Strict tar parsing and image
assembly remain next; pure path validation alone enables no real node.

The independent tar byte reader now qualifies for the measured subset: simple
older GNU/POSIX headers, regular/directory/symlink entries, consistent backward
regular-file hardlinks and one bounded local PAX mtime extension. It preserves
numeric ownership, permissions, literal guest link targets and exact nanosecond
timestamps. Unknown extensions, sparse/special objects, duplicate paths and
non-directory ancestors refuse. The repaired slash-root guard remains shared.

Headers, metadata, entry indexes, archive bytes and per-file bodies have finite
ceilings; source/body chunks stay within64KiB, and read-all is refused. At the
header ceiling a512B lookahead can witness an extra nonzero header without
admitting/parsing it; admission and observation are separate receipt fields.
Bodies and entries remain provisional until checked end markers, zero/aligned
padding and gzip EOF. Any later failure permanently prevents completion and
requires retained incomplete evidence, never a Ready image.

Four fixed native workers compare the actual515Alpine/54Codex entries with an
independent public streaming parser. Their private bounded metadata/body-digest
datasets match byte for byte: all names, kinds, permissions, uid/gid, timestamps,
link targets, sizes and file-body SHA256 agree. No regular file body is saved or
materialized, no host extraction occurs. Fourteen new/84 focused controls pass,
all workers exit0/reaped/stderr0. Native sampled resource observations remain
monitored only, not hard/peak/tree guarantees. The tar reader record (`docs/decisions/2026-10-03_tar-entries-and-bodies-are-bounded-provisional-data.md`)
contains exact bounds and per-entry evidence. Bounded newc/image assembly and
prepared guest regression are next; no real node or production launch is enabled.

The bounded newc representation primitive now validates a finite metadata plan
before private output. Known hardlinks share target inode/link count with one
streamed data member, and guest symlinks retain their literal target. Mode and
numeric ownership are preserved; body chunks and complete encoded geometry are
bounded. Newc timestamps are whole seconds: exact-seconds refuses fractions,
seconds-floor must be explicitly selected and reports affected timestamps. Kernel
mtime retention still depends on its configuration and is not yet qualified.

Private output failures retain partial evidence and prevent representation
completion. Receipts distinguish successful OS bytes from complete encoder chunks;
the partial-write control retains2B even when no whole header write completed.
Representation completion alone proves neither source identity, durable storage
completion nor a Ready image. Source/image/launch flags remain false.

A fixed620B synthetic archive passes the native public OS reader: known hardlink,
guest-absolute symlink, numeric permissions/ownership/link counts and regular
payload agree. Nine new/101 focused controls pass; four bounded public commands
are consumed. The newc record (`docs/decisions/2026-10-03_newc-plans-select-link-groups-and-time-precision.md`)
contains exact fields, bounds, corrections and proof limits. Actual pinned
conversion is now qualified below; protected image assembly and guest regression follow;
no host extraction, VM/provider workload or real node is enabled here.

The actual pinned Alpine and Codex conversions now bind output to two complete
source passes. The first validates compressed pins, gzip/tar EOF, metadata and
per-file digests before creating output. The second verifies the same held source,
entry order and every body again; its completion trailer is withheld on any
mismatch. Exact planned lengths are reserved before bounded private writes.

Independent held-FD readback decodes every published newc field, hashes every
regular body, checks links, zero alignment, exact EOF and private metadata stamps.
Original entry/body datasets agree with the earlier public tar reference. Alpine
produces515 entries/8,727,472B; Codex54 entries/401,686,620B. Whole-second flooring
is explicitly selected and changes0/51 timestamps respectively. The original
nanosecond dataset and represented dataset remain separate, so that precision
change is visible; eventual guest timestamp retention remains unqualified.

Seven bounded public OS reader commands confirm format, selected numeric metadata,
literal guest links and known small stdout bodies. Two monitored conversion
workers finish and are reaped; observed current footprint stays below19MB, with
peak/tree/hard-limit claims still absent. The public commands and parent output
rehash have separate lifecycle scope, outside those direct-worker counters.
Fifteen new/144 affected controls pass, including second-pass changes, cancellation,
partial retention, private/readback corruption and typed judge refusals.

For example, the local fixed diagnostic is:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_tar_to_newc.py
```

It admits only the measured Darwin arm64 profile and fixed publisher-pinned inputs;
outputs stay private below target/harness-gateway-probes/tar-to-newc. No archive
is extracted onto the host. Conversion source identity is qualified at its
held-descriptor checkpoints; the emitter's own source flag stays false and every
image/launch flag stays false. The conversion record (`docs/decisions/2026-10-04_conversion-verifies-the-source-before-and-after-output.md`)
contains exact bounds, independent hashes and retained failed diagnostic corrections.
Protected image assembly and an actual prepared guest remain necessary before
production authority, spend or node opt-in can be considered.

Public ISO members now have their own protected streaming path. A fixed public
OS reader inherits the held pinned ISO as stdin and streams its selected member
into an empty reserved private file. Binary stdout is never accumulated; its
file extent and diagnostic stderr have separate ceilings. The ordinary monitor
keeps its combined16KiB memory output policy. Both modes share direct CPU/current
footprint sampling and owned group signals before leader reaping.

The actual pinned kernel, base initramfs, driver image and three filesystem
packages match the public selected-member sizes; all private hashes are re-derived.
Kernel and driver also match retained outputs from the earlier qualified guest.
Native overflow observes129B/stores0 at a128B ceiling; cancellation retains65,536B.
Both files remain incomplete and both readers are consumed. A partial IO control
stores2B from a7B chunk, with truthful known and observed counters.

Interruption controls also repair two cleanup defects found before this commit:
an exception combined with uncertain cleanup must return the actual owned handle,
and interrupted TERM/grace must still attempt the final KILL before reaping. The
original interruption propagates only after consumption or with the pending handle
as its cause. Controlled test children are consumed; no production loss was observed.

Thirteen new/157 affected tests and the original eight actual native monitor scenarios
pass after the shared refactor. Nine ISO reader outcomes and a separate version
query are consumed. The child input-read count, lifetime peak and whole-tree
resource totals remain unknown; no artifact/image/launch flag is promoted. For
example, the local fixed copy diagnostic is:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_iso_stream.py
```

It leaves private outputs beneath target/harness-gateway-probes/iso-stream and
extracts no archive onto the host. The ISO streaming record (`docs/decisions/2026-10-04_public-readers-stream-into-private-reserved-files.md`)
contains exact member pins, reservations, resource/byte scope and retained native
controls. Signed APK archive semantics and complete image assembly still have
their own owners before prepared-guest regression or production admission.

### Signed package format before payload conversion

The three private ISO-derived Alpine packages now have an actual bounded format
census. Each contains three concatenated gzip sections making one tar archive:
one inert signature, one `.PKGINFO`, then guest data. The raw/public streaming
passes agree on every entry and body digest: 14, 10 and 6 logical entries for
`e2fsprogs`, `e2fsprogs-libs` and `libcom_err`. No package hook is executed and
no archive is extracted onto the host.

Every entry has local PAX metadata. All measured `atime` and `ctime` values are
zero; all eight regular data-file SHA-1 fields match their bodies. These fields
require explicit support in the next strict codec. Matching local checksums do
not establish RSA signature verification. At census completion the declared `.PKGINFO` datahash was still unbound;
the follow-up framing qualification below now verifies that binding. Strict
selected-payload conversion remains next.

After the protected ISO stream probe, reproduce the census using the private
repository-relative directory returned in its receipt:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_apk_contract.py \
  target/harness-gateway-probes/iso-stream/<receipt-work-id>
```

Three guarded workers finish and are reaped; six new and 27 affected controls
pass. Raw/logical private datasets are independently compared and rehashed.
This qualifies public-format observations; strict parser, signature, image and
launch flags stay false. The APK record (`docs/decisions/2026-10-04_apk-sections-and-checksums-are-format-requirements.md`)
contains exact source pins by reference, section/body counts, dataset digests,
resource scopes and retained evidence. Bounded selected-payload conversion and
complete private image assembly follow before another protected guest run.

The gzip reader now records exact consumed member ranges and SHA-256 of both
complete compressed members and decoded bytes. Source read-ahead has its own
counter. A CRC failure in a later member preserves earlier provisional records
and poisons whole-stream completion.

All three actual APK datahash values match their complete compressed data member,
including gzip header and trailer. Separate public gzip decoding and held-source
slice hashes verify each range/digest; the prior entry/body census stays identical.
For example, after the protected ISO stream probe:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_apk_framing.py \
  target/harness-gateway-probes/iso-stream/<receipt-work-id>
```

The member-binding record (`docs/decisions/2026-10-04_apk-datahash-binds-the-complete-compressed-member.md`)
contains exact ranges, digests and resource scopes. Eight new and 73 affected
controls pass; three guarded workers are reaped. This verifies package consistency
under the pinned-source authority, while RSA signatures, strict payload selection,
assembled images and launch qualification remain due.

The strict APK codec now selects only guest data after explicit measured metadata
and section checks. Local `atime`/`ctime` must be zero; the codec preserves tar
mtime, numeric ownership/mode and literal guest links. Unknown effects, hooks,
wrong identity/order, missing checksums or crossed section boundaries refuse.
Signature and control bytes are consumed as inert metadata.

The first actual strict run exposed ten symlink checksum fields beyond the prior
census's eight regular-body fields. A separate public pass proves that the link
checksum covers its literal target, including a valid guest-absolute target;
it never follows the referent. The repaired codec verifies all18 fields and
returns24 selected entries, with each private dataset matching public data rows.
Fourteen new and87 affected controls pass, every worker is consumed.

After both ISO streaming and public APK census, reproduce the strict comparison:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_apk_stream.py \
  target/harness-gateway-probes/iso-stream/<iso-work-id> \
  target/harness-gateway-probes/apk-contract/<census-work-id>
```

The strict selected-data record (`docs/decisions/2026-10-04_apk-selected-data-verifies-body-and-link-checksums.md`)
contains the checksum finding, exact selection counts/digests and retained refused
runs. All selected bytes remain provisional until full EOF/datahash/section checks
settle. The trusted caller proves the held source pin; the codec's own source
identity/signature/image/launch flags stay false. Actual selected-payload newc
conversion is now qualified as described below; complete protected image/guest
qualification follows.


The fixed APK conversion now binds both complete pinned source passes before
writing the private newc trailer. Signature/control entries stay out of the
plan. Exact reservations and integer-second time representation preserve all
selected metadata and literal guest links. Changed bodies, final source pin
failure or cancellation retain bounded partial output without completion.

Three actual outputs are484,628,600,372 and67,972 bytes. Independent published
newc geometry, private whole-file rehash and byte-field/body readback against
qualified public selected rows agree on all24 entries. The public OS reader also
agrees on every name, mode, numeric owner, represented size and literal target;
listing uses `--no-recursion` and extracts no host files. Both passes settle all18
body/link checksums. Eleven new and98 affected controls pass; all three workers
and seven separate bounded OS queries are consumed.

Reproduce after the ISO and strict selected-data probes:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_apk_to_newc.py \
  target/harness-gateway-probes/iso-stream/<iso-work-id> \
  target/harness-gateway-probes/apk-stream/<selected-work-id>
```

The selected conversion record (`docs/decisions/2026-10-04_selected-apk-conversion-settles-both-source-passes.md`)
contains exact output/dataset digests, independent readback and resource scopes.
These archive results do not qualify complete images, RSA signatures, guest
launch or provider inference. Complete bounded image/sparse-disk assembly is next.


Before complete image assembly, the publisher's base initramfs is now measured
through bounded pinned gzip/newc readers. It contains307 entries:86 directories,
206 files and15 symlinks; one gzip member decodes to28,517,208 bytes. The private
field/body-digest dataset and a separate public gzip pass agree on complete bytes.
Public archive listing agrees on every name; two independently streamed regular
file samples match their full hashes. This is sample coverage for public bodies,
not independent public verification of every field or per-entry body hash.

The base carries its own archive identity fields and zero-link trailer. Those raw
bytes remain qualified source data; the next placement policy must decide guest
path overlaps explicitly. No host extraction, image build or VM occurs. Eleven
new and55 affected controls pass, and four guarded children plus the separate
version query are consumed. Failed path/bounds/option-order diagnostics are
retained and corrected before qualification.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_initramfs_contract.py \
  target/harness-gateway-probes/iso-stream/<iso-work-id>
```

The base-source record (`docs/decisions/2026-10-04_base-initramfs-is-a-bounded-measured-newc-source.md`)
contains exact framing, trailer, dataset/sample hashes and resource scopes.
Bounded gzip encoding, placement and complete private artifacts/disk remain next.


A bounded gzip encoder now streams into a private reservation. It fixes wrapper
mtime 0 and OS 255 and compression settings, checks the exact input count, and runs the
caller's final source verifier before deflate finish/footer. Refusal or cancellation
retains incomplete output. Received input, complete output chunks and partially
written OS bytes have separate counters. Returned compressor blocks are checked
at 128 KiB and split into private writes of at most 64 KiB.

The actual pinned base encode produces 10,229,904 bytes. Private full-file pin and
two separate decoded readers recover exactly the original 28,517,208 bytes/digest.
The largest returned block is 65,827 bytes. The encoder splits it to satisfy its
own 64 KiB policy; the shared Writer API accepts chunks up to 256 KiB. Fourteen new and 50 affected controls pass, the monitored worker is
consumed, and primitive source/image/launch flags stay false. The caller separately
proves the held source identity. This qualifies streaming encoding, while guest
placement, overlapping paths and complete artifacts/disk remain next.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_gzip_encoder.py \
  target/harness-gateway-probes/iso-stream/<iso-work-id>
```

The gzip-output record (`docs/decisions/2026-10-04_gzip-output-finishes-after-the-input-checkpoint.md`)
contains exact hashes, failure controls and direct-process resource scopes.
The chunk-limit correction (`docs/decisions/2026-10-04_encoder-chunk-policy-is-smaller-than-storage-cap.md`)
records the actual storage boundary and corrects the earlier explanation. The
retained focused storage run passes eight tests; the earlier twelve-test claim
was incorrect and is explicitly superseded in that record.


The ordered guest-layer census now covers 900 entries and 855 unique paths before
generated controls. Its 45 overlaps include 28 repeated directories, 13 repeated
files, one repeated symlink and three type changes. The base uses `bin`, `sbin`
and `lib` as symlinks into `usr`; the minirootfs supplies directories there.
Those changes have an explicit policy and actual guest regression owner before
image or launch promotion. The metadata ledger does not prove how the kernel
replaces those filesystem nodes.

Ten overlapping file bodies are identical; passwd, group and fstab differ between
qualified sources. `etc/mtab` points to virtual `proc/mounts`, which the guest must
mount and verify. All 54 Codex entries are files or directories owned by 1001.
Prefixing them under `opt/codex` adds 536 bytes to the metadata plan; 51 fractional
timestamps need the previously explicit seconds-floor representation. Generated
parent/control entries remain separate scope. No archive body is extracted or
host link followed. Six new and 32 affected controls pass, zero children start.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_layers.py \
  target/harness-gateway-probes/initramfs-contract/<base-work-id> \
  target/harness-gateway-probes/tar-stream/<tar-work-id> \
  target/harness-gateway-probes/apk-stream/<apk-work-id>
```

The layer-census record (`docs/decisions/2026-10-04_guest-layers-have-three-directory-type-transitions.md`)
contains exact overlaps, source dataset pins, representation choices and owners.
The fixed placement policy now binds each layer to its canonical metadata hash
and admits only those exact 45 source overlaps. It refuses altered ownership,
bodies, unknown overlaps, unreplaced non-directory ancestors and unexpected
generated namespace state before output. The existing minirootfs `opt` directory
has an explicit generated metadata replacement; `opt/codex` must be absent.

The plan keeps the base decoded archive unchanged, then orders root and APK
payloads, generated parents, Codex under `opt/codex`, and generated controls.
Generated directories are root-owned (`opt` 0755, `opt/codex` and `probe` 0700).
Generated files have fixed names/modes and bounded positive sizes. Parent entries
precede Codex; source ownership and literal link targets remain preserved.

Fourteen new and 46 affected controls pass. The native diagnostic below uses the
actual retained source metadata and **one-byte generated size fixtures without
content**. It creates no prepared archive, VM or provider call. Full source/body
binding, trusted generated contents, actual directory transitions and virtual
mounts remain required before image or launch qualification.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_placement.py \
  target/harness-gateway-probes/initramfs-contract/<base-work-id> \
  target/harness-gateway-probes/tar-stream/<tar-work-id> \
  target/harness-gateway-probes/apk-stream/<apk-work-id>
```

The placement record (`docs/decisions/2026-10-04_guest-placement-binds-metadata-before-output.md`)
contains exact metadata pins, generated rules and refusal evidence. Complete
bounded artifact assembly and disk preparation follow.

Actual Codex prefix encoding is now independently verified. The converter accepts
exactly `opt/codex` with a required source metadata digest before creating output.
The second pass compares original source names with the reader and prefixed names
with the emitter; complete source framing and body hashes precede the trailer.
Ownership and source time metadata remain preserved, with 51 explicit second-floor
representations in the actual archive. Default tar and APK conversion still pass.

The private prefixed archive has 54 entries and 401,687,156 bytes. Independent
field/body inspection, full private rehash, all public names/numeric metadata and
one small body sample agree. Seven new and 62 affected controls pass; the trusted
worker and four public queries are consumed. Generated parents remain separate.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_codex_to_newc.py \
  target/harness-gateway-probes/tar-stream/<tar-work-id>/1-reference
```

The prefix record (`docs/decisions/2026-10-04_codex-prefix-keeps-source-and-output-bindings-separate.md`)
contains output/source/dataset pins and resource scope. A prepared output may be
larger than the publisher-asset limit: this one is verified through its private
file descriptor, while publisher admission remains capped at 256 MiB. Held
prepared inputs, generated content, complete artifacts/disk and guest regression
remain required; this archive grants no image or launch authority.

Composition now has a private prepared-input reader capped at 1 GiB, while
publisher admission remains 256 MiB. It verifies the full initial size/hash,
then one consumed pass with bounded 64 KiB reads, exact EOF, private permissions,
file identity and cursor checks. A partial or refused pass cannot be reset.
Constructor failures and context exit close the descriptor.

The base is decoded into an exact reservation and kept byte for byte. Complete
gzip framing, decoded hash and consumed source hash precede completion. This
preserves the original newc archive fields and trailer without reencoding them.
Cancellation, corrupt framing and digest refusals retain incomplete private output.
Actual 401 MB Codex input and 28,517,208-byte raw base pass independent full hashes;
15 new and 54 affected controls pass, and the monitored worker is reaped.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_sources.py \
  target/harness-gateway-probes/iso-stream/<iso-work-id> \
  target/harness-gateway-probes/codex-prefix/<prefix-work-id>
```

The prepared-input record (`docs/decisions/2026-10-04_prepared-inputs-verify-complete-private-passes.md`)
contains exact pins, retained refusal evidence and resource scope. Trusted
generated content, complete composite/disk and actual guest regression follow.
No image, launch or provider qualification is inferred from these file passes.

The default fixed synthetic generated program binds nine entries: three directories
and six files. The fixed serial-completion variant described below preserves
that same generated set. Dependency review found that the earlier eight-entry metadata set
omitted the listener's required `probe/http-bridge.sh`; that omission is repaired
before any composite image is built. Each body has an exact size/hash, fixed mode,
root ownership and time zero. Input bytes and the trusted relative canary path
remain literal file bodies; they are never substituted into shell commands.

Original boot/channel/inference probes share byte-identical templates. Protected
variants check that `bin`, `sbin` and `lib` are actual directories with 0755/root
metadata, verify the `etc/mtab` proc mount view, and check Codex's 0755/1001
metadata before executing its CLI. These are included prerequisites, awaiting
actual guest verification. Bootstrap failure stops further execution.

Nine new and 40 affected controls pass, including host shell syntax and the
original bounded child/FIFO/loopback fixtures. Actual retained source metadata
accepts all nine generated entries; no image, VM or provider starts.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_program.py \
  target/harness-gateway-probes/initramfs-contract/<base-work-id> \
  target/harness-gateway-probes/tar-stream/<tar-work-id> \
  target/harness-gateway-probes/apk-stream/<apk-work-id> \
  target/harness-gateway-probes/<attempt-id>/private-canary
```

The generated-content record (`docs/decisions/2026-10-04_generated-guest-content-includes-its-http-bridge.md`)
contains the repaired dependency, exact content scope and verification. This is
a synthetic qualification program; production provider/adapter code requires its
own profile. Complete bounded artifacts and disk, then actual guest checks, follow.

## Qualifying a new adapter (the §19.4 manual checklist)

A new adapter qualifies when every box below is ticked with evidence — the
conformance half is mechanical, this half is the human gate over the live runs:

- [ ] The adapter passes the conformance harness: one scenario per trigger
  (a refusal, a lost response, a hang, a completion) registered, and the one
  certification over them passing all seven checks above.
- [ ] The adapter-specific mechanics are tested offline against a stub binary
  (prompt travel, stderr tails, the child kill, the provider receipt shapes).
- [ ] One bounded REAL dispatch passes env-gated:
  `RB_LIVE_<ADAPTER>=1 cargo test -p reasonbraid-node --test <adapter>_live
  -- --ignored --nocapture` — a tiny prompt, sandbox read-only, no files
  touched, a generous reservation + local budget gating the dispatch, and the
  exact usage + money cost recorded with confidence.
- [ ] Credentials never cross the contract: the adapter resolves its own
  credentials out of band (env/process boundary), the struct carries no
  credential field, and the new fixtures (if any) pass the mechanical
  credential scan.
- [ ] The corpus manifest gains an entry for any new fixture (additive, with
  the recorded reason) — the exact-match guarantee fails otherwise.
- [ ] The dependency ledger records the CLI version qualified (its
  revalidation trigger rides provider releases).

## The other boundary in the same SDK: resolvers

`reasonbraid-adapter` publishes two third-party surfaces, and they are **not the
same shape**. A HARNESS is implemented in process, by writing a Rust type that
implements the `Adapter` trait above. A RESOLVER is not.

| | Harness | Resolver |
| --- | --- | --- |
| What a third party writes | a Rust type implementing `Adapter` | a `ResolverAdvertise` row **and a worker binary** |
| Where the code runs | inside the node process | in its own process |
| In-process trait | `Adapter` | **none, by decision** |
| How it is verified | the conformance harness + qualification evidence | ADR-027's five-rung load ladder over the signed binary |

### Why there is no acquisition trait

A resolver advertises an ADR-018 `sandbox_level`, and that field states **what
the resolver's code provides** — not what the operator is expected to arrange
around it. The server's resolution filters on it: a reference may require a
floor, and a pack offering less isolation is ineligible for it.

Code that runs inside the server process provides `none`. There is no
arrangement under which it provides more. So an in-process acquisition trait
would let a third-party pack advertise `constrained_process` or `vm_container`
while structurally being `none`, and the filter would admit it on the strength of
the claim. That is worse than an absent surface: it turns the one advertised
field the registry actually consults into a field it cannot back.

The isolation that the ladder describes is a **process** boundary, so the
execution surface is a process. Two of the six built-in packs already work this
way, and their advertised levels track it exactly:

| Pack | Runs as | `sandbox_level` |
| --- | --- | --- |
| `r0-https-fetcher` | the server process | `none` |
| `r1-git-fetcher` | the server process | `none` |
| `r2-extract-worker` | a child process per extraction | `process` |
| `r3-browser-worker` | a child process per render | `process` |
| `r5-credential-broker` | the server process | `none` |
| `rx-agent-mediated` | the server process, which publishes the acquisition call; nothing receives an agent's answer yet (`SIGNOFF-REPAIR.11.59`) | `none` |

In the RX answer vocabulary, `second_verifier.at` is checked UTC. The codec
normalizes input offsets and preserves fractions up to nanoseconds, for
example `2026-09-07T15:00:00.123456789Z`.

ADR-027's load ladder — allowlist, digest, signature, API compatibility,
capability manifest — verifies exactly that artefact: a signed binary. None of
its five rungs has a meaning for a trait implementation compiled into the server.

### What a third party can build today, and what is still missing

**Today:** the `ResolverAdvertise` row, which the capability registry consumes,
filters and ranks. That surface is stable and lives in the SDK crate.

⚠️ **Not yet:** the worker wire protocol is **not** published as a stable SDK
surface. The `extraction` and `browse` modules inside `reasonbraid-server` own
those request/response shapes, and promoting one of them into the SDK is a
separate decision with its own compatibility obligations. Said plainly so the
gap is a stated limit rather than something inferred from an absence.

## Honest limits

- The fake is the deterministic oracle; the Codex and Claude adapters are the
  two real ones, each qualified on one host and one CLI version (the dependency
  ledger revalidation triggers cover releases).
- A confirmed cancellation still leaves the result unknowable, so it lands on
  `outcome_unknown` — `cancelled_known` remains out of Phase 1.
- The adapter enforces neither bound itself. The supervisor enforces the request's
  deadline and an output limit ([Two bounds on every attempt](#two-bounds-on-every-attempt)),
  and the budget holds because no dispatch begins without a reservation
  ([Budgets](budget.md#reserve-before-dispatch)).


### Complete synthetic guest artifacts have byte proofs

REPAIR-0702 holds and fully verifies eight fixed private inputs before creating
outputs. Trusted generated Program content is reconstructed and checked; parents
and controls are encoded as exact newc archives. The unchanged raw base, root,
three APK archives, generated parents, prefixed Codex and generated controls flow
through one bounded gzip encoder. Every consumed archive pin/EOF verifies and all
held descriptors recheck before the gzip footer. Kernel/drivers then copy with
complete pins, and a fresh private disk receives a sparse1GiB logical length.

For the retained34-byte input/60-byte canary path, actual compressed bytes are
165,604,936 and decoded bytes440,099,040. The compressed SHA-256 is
`70875cda30597181a50e866eb344530ab605ee3ebe2e27a0fb91f7822c51bab4`.
The separate public zlib gzip-wrapper readback validates CRC/framing/single EOF,
full SHA/CRC and all eight archive extent pins; generated public-field inspection
checks exact metadata/body hashes. Independent kernel/drivers rehash and full
1GiB zero-disk readback also pass. The canary path is literal data; this diagnostic
does not create that canary or start a guest.

Admit a six-file1,370,323,352B logical envelope before encoding and reserve each
maximum before that file's creation. Actual logical total1,267,492,832B includes
the1GiB sparse disk; observed file blocks196,091,904B and disk blocks0 remain
separate counters. Physical volume/metadata ceilings are unknown. Cancellation,
late source-pin/metadata failure and compressed ceiling retain the incomplete
owned gzip/reservation and stop following copies. An incomplete file is evidence,
not a successful artifact.

Worker CPU30s/current footprint128MiB/outer60s/inner55s guards and16KiB diagnostics
observe actual CPU12.017399666s/current maximum22,577,680B/554 samples. Reaping,
pipes/final CPU/group cleanup settle; hard/peak/tree and parent accounting remain
unqualified. Largest compressor-returned block68,793B is split into the encoder's
64KiB chunks, within Writer's distinct256KiB ceiling.13new/79 controls pass.

Example: use `scripts/probe_harness_guest_composite.py` through project_env.py with
three qualified metadata directories, five prepared-source directories and the
trusted relative canary path, in that order. The aggregate diagnostic reports
`artifacts_qualified=true`; primitive image/launch flags stay false. Actual guest
regression must next prove protected physical bin/sbin/lib/root/proc/Codex metadata
and existing private-disk/named-channel/refusal/cancellation behavior. Production
credentials, compiled adapter and real node opt-in remain later owned work.

Full argument order, per-archive offsets/pins, refusal controls and retained
native evidence: Complete guest artifacts have independent byte proofs (`docs/decisions/2026-10-04_complete-guest-artifacts-have-independent-byte-proofs.md`).


### The fixed VM diagnostic has its own bounds

REPAIR-0703 preserves preparation-only admission and adds a separate fixed
QEMU11.1.1/HVF diagnostic policy:1CPU/configured2GiB guest RAM, sampled direct
CPU30s/current3GiB/wall45s/20ms interval, combined console64KiB. These host sampled
guards do not prove guest peak RAM, hard limits, whole-tree accounting or node
admission. The shared owned-child engine retains bounded partial logs and signals
before reaping; unknown cleanup retains the actual handle. Lifecycle receipts
are saved before independent byte proofs.

The original paused control inherited five image FDs. REPAIR-0704's actual boot
contrast replaces kernel/initrd descriptor paths with private bound regular
filenames: Darwin `/dev/fd` opens share a cursor and do not supply independent
filename opens. Current policy inherits only three driver/disk FDs: read-only
drivers and read-only/read-write descriptors for the same fresh private disk.
Source artifact disk stays unchanged. Public fdsets select their access mode:
first native startup refused a disk set containing only RDWR with flags0x0;
adding a bound RDONLY descriptor fixes that refusal. Source names must match held
private inodes before/after launch; full held pins remain required. Directory FDs
and operator snapshots are not inherited. The two fixed private0600 channel FIFO
nodes/type/owner/device/ACL are rechecked before spawn.

Example: `scripts/probe_harness_guest_vm.py` through project_env.py with one
qualified complete-artifact directory runs a **paused** `-S` startup and cancels
after two seconds. The successful native child exits0 gracefully with confirmed
signals/reaping, observed CPU0.029294166s/current33,948,392B/91 samples and no
console bytes. Exit0 after cancellation is not completed guest execution; final
CPU/pipe completeness remain unknown for that cancellation. Post-child full
held-FD pread proofs match all immutable inputs regardless of consumer cursor.
Fresh disk1GiB/blocks0 and original source pins remain unchanged.

Nine new/65 controls pass, including unchanged preparation refusals, inherited
file/absent directory FD, log overflow/cancel/cleanup, FIFO/pin/argument bounds,
separate disk and typed paused judge. Current stronger qualification binds the
artifact receipt/input pins and reuses the same native child, with no third VM.
This retained five-FD paused receipt proves its original startup/cancellation,
not the current regular-file transport or actual guest completion. The current
helper requires the current transport. The full guest proof follows below;
production/launch remain unqualified.

Public access-mode finding, exact native receipts and limits: QEMU disk fdsets need both access modes (`docs/decisions/2026-10-04_qemu-disk-fdsets-need-both-access-modes.md`).


### Bounded operator profile and asset preparation

Protected operator qualification now accepts an optional original preparation
deadline and cancellation callback:

```python
with QualifiedProfile(operator_profile,
                      deadline=original_preparation_deadline,
                      cancel=original_cancelled.is_set) as profile:
    profile.check()
```

`PinnedAsset` accepts the same optional keyword arguments. A supplied deadline
must be finite and unexpired; a cancellation callback must be callable and unset.
Checks run before profile I/O and around bounded profile/asset reads, including
successful return. Cancellation or expiry closes partial original descriptors
and previously held resources. Default arguments preserve existing read-only
qualification, private/path/owner/ACL/pin checks and platform policy.

These are cooperative work limits, with checks around filesystem calls. They do
not preempt a blocked call or promise a hard real-time cut. Later metadata checks,
receipts and close remain available after work expiry/cancellation, so original
cleanup is never stranded. Qualification starts no VM or provider request and
confers no Node spending or launch permission. A launcher must still own and
check its original execution boundary.

Five focused small protected-file controls pass pre-I/O refusal, cancellation/
expiry during actual asset reads with partial FD closure, bounded/default
qualification and late metadata/cleanup compatibility. Large/native preparation
and launcher execution remain separate. Details:
`docs/decisions/2026-10-26_bounded-cancellable-operator-preparation.md`.

### Original protected guest-session preparation

`GuestSession` composes protected inputs and a fresh private attempt into one
original preparation owner:

```python
with GuestSession(operator_profile, qualified_artifact_directory,
                  deadline=original_preparation_deadline,
                  cancel=original_cancelled.is_set) as session:
    prepared_data = session.receipt()
```

There is no working-directory, command, endpoint, process or receipt selector.
The session holds the original bounded operator profile and immutable artifact
directory, creates one exclusive random attempt under that profile, and owns its
relative marker, fixed FIFO pair, fixed QEMU descriptor and Images. Collided
names are never adopted or repaired; artifacts and attempts cannot overlap.
Checks verify original held names/FIFO inodes and resources. Copying, pickling or
reinitializing cannot duplicate this live owner. Private representation reveals
no configuration content.

Preparation starts no process, runtime query, VM, broker or provider. Its receipt
is prepared data with zero starts/requests and false launch/runtime qualification,
not admission or accounting authority. Metadata checks and close stay available
after work expiry. Partial files remain for inspection; closing deletes nothing.
Constructor or failed context entry closes original descriptors, and context exit
forwards an active exception so original pending cleanup finishes inside Images
before qemu/FIFO/work/profile scopes close. It still returns uncertainty/refusal.

Six focused small-descriptor controls cover fresh private ownership, collisions,
replacement refusal/failed entry, noncopyable custody, closure and pending cleanup
ordering. Publisher geometry/qualification and runtime are synthetic; no native
VM/startup/large image/provider or live claim follows. The consuming execution and bounded host observations follow below. Details:
`docs/decisions/2026-10-26_original-protected-guest-session-preparation.md`.

### One consuming fixed execution with bounded host observations

A prepared original session can now consume one fixed candidate execution:

```python
with GuestSession(operator_profile, qualified_artifact_directory,
                  deadline=original_preparation_deadline,
                  cancel=original_cancelled.is_set) as session:
    observed = session.execute(operator_owned_host_control_port)
child_data = observed.data()
untrusted_console = observed.stdout
```

The owner is consumed before checks/I/O and closes original resources after
success or refusal. It accepts no command, image, process or receipt override.
Its original deadline bounds the public runtime query and VM work; the canonical
VM diagnostic's legacy default remains unchanged. Cancellation reaches existing
runtime consumers through the same original callback. An expired or refused
attempt does not create a retry permit. Pending original cleanup is consumed
inside Images before runtime/FIFO/work/profile close, even outside a with block.

The result is immutable bounded host data, privately constructed from that
original producer's tuple and artifact/attempt association. It retains raw
untrusted stdout/stderr plus child exit/outcome, reaping/group confirmation, explicit output completeness and
input readback facts. Provider usage and outer outcome stay unset; launch
qualification stays false. Guest text, a successful child exit or a copied data
dictionary cannot declare agent/task success or settle a budget. Reaped group or
readback uncertainty remains visible data.

Execution creates no inference broker/provider route or Node default. Original
Node execution/broker-call attachment remains separate; actual VM startup/cancel/source/action,
central issuer/cap/restart and compiled SDK qualification retain their gates.
Six focused controls use small real resource scopes and injected producer/query/
engine, including original deadline propagation, once/close, bounds/refusal and
pending cleanup. They start no OS process/VM or real provider. Details:
`docs/decisions/2026-10-26_consuming-original-guest-execution-and-host-data.md`.

### Original VM images stay held through pending cleanup

The fixed VM image scope now consumes pending original-child cleanup before
closing source/disk/work descriptors. It handles the monitored VM's pending child
through the existing original cleanup owner, and consumes a pending public
runtime query through that same query owner. Interrupted cleanup keeps the
original scopes alive; it never retries execution. Already-reaped uncertainty
refuses without another signal or wait. Ordinary scope exits still close inputs.

Finishing cleanup still refuses the uncertain execution or query. This refusal
cannot prove that execution never started, so it grants no success, known-unused
work, measured usage or refund. Guest console text and cleanup receipts remain
data rather than host accounting authority.

Four focused controls reproduce the previous unwind defect and validate the fix
using real small image descriptors, a 4 KiB private disk and injected original
cleanup. They cover interruption/retry, exact public-owner idempotency,
already-reaped refusal and ordinary error/closure. No VM/native cleanup, large
image bank, process-tree/restart or live qualification follows from those tests.
Typed launcher session/config work continues separately. Details:
`docs/decisions/2026-10-26_original-vm-images-retained-through-pending-cleanup.md`.

### Complete prepared artifacts now run the physical guest checks

REPAIR-0704 runs the bounded unpaused guest from those exact prepared artifacts.
Its first descriptor-path boot reaches the CPU guard with no console; a public
OS census rejects a zero-size hypothesis and demonstrates shared-cursor opens.
Changing only kernel/initrd filename transport to bound regular names boots the
same bytes and completes in2.129813792s, with CPU1.801426s and sampled current
footprint2,085,439,888B. Exact internal QEMU read order is not claimed. Guard and
configuration limits are unchanged; sampled footprint is not peak/hard/tree proof.

The guest verifies physical0755/root `/bin`, `/sbin`, `/lib`, mounted proc view
through literal `/etc/mtab`, and physical0755:1001:1001 Codex paths **before**
untrusted CLI execution. Allowed input/state writes/guest loopback succeed;
host shares/environment/private reads/symlink redirect/host endpoints fail while
host positives remain living. Example: `only_private_disk=false` is expected
because the separate public driver disk is present. `expected_disks=true`, driver
read-only and refused driver write establish that exact two-disk configuration.

A private93B synthetic canary is readable outside, unchanged and unreadable
inside, absent from console/provider body. Its immutable owner record precedes
exclusive creation; retries reuse owned bytes and refuse unowned/changed state.
Codex0.160.0 completes one fresh synthetic turn through the named channel:
200 response,403 budget exhaustion,403 unknown route/tool, with exactly one
host-authenticated POST. The paired startup marker verifies ignore-user-config.
Host receipts establish dispatch; console usage1+1 is only synthetic test data.
Credential is generated after the immutable artifacts and absent from fixed
program bodies; that construction proof is distinct from a full archive scan.
No live provider call or subscription credential relay occurs.

Raw serial console is CRLF. Shared strict JSON event parsing now normalizes CRLF
to LF while preserving malformed/duplicate/partial refusal. The same retained
native run yields five events and qualifies; no extra guest was run for parsing.
Completed0/final direct CPU/3977B complete console and all groups/threads/FDs are
consumed. Full held source pins/fresh parent proofs and original1GiB zero disk
remain exact. Fresh VM disk has473710592B allocated file blocks; written bytes
and physical volume cap remain unknown.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_prepared_guest.py \
  target/harness-gateway-probes/guest-composite/<qualified-artifact-work-id>
```

Requires the fixed complete-artifact qualification; each execution creates fresh
private work/disk/attempt and preserves earlier diagnostic evidence.
`guest_regression_qualified=true` means this local diagnostic passed five new/73
affected controls/native/current proof. Primitive artifact/VM receipts retain
false image/launch authority. Actual active-guest cancellation/startup refusal
now have the separate proof below. Production TLS/auth/input, authoritative spend, trusted launcher,
compiled SDK/actions/node selection/live execution remain separately owned.

Root cause, exact receipts and replay boundaries:
Prepared guest boot needs independent file opens (`docs/decisions/2026-10-04_prepared-guest-boot-needs-independent-file-opens.md`).


### Diagnostic cleanup retains its FIFO borrowers

R1019 repairs the older prepared-guest diagnostic's timed-join error path. It
cancels/releases the provider gate, then consumes the original broker and
observer joins before closing their FIFO descriptors or leaving provider/work
scopes. An uncertain native start retains custody; cleanup may outlive the work
deadline. Interrupted Python joins retain their causes alongside the original
execution error, and cleanup drains both owners before reporting those failures.
For example, a VM refusal while a broker still borrows its FIFOs keeps those
exact descriptors open until that broker joins.

Seven focused controls pass, including real threads/FIFOs with simulated
VM/provider fixtures. These controls establish local diagnostic descriptor
lifetime, without adding task delivery, a hard cleanup deadline or new guest
execution qualification. Existing image variants and pins are unchanged.

### Cancellation is measured after an actual admitted request

REPAIR-0705 adds a fixed synthetic response gate. The host records the admitted
POST, signals arrival and withholds its response. An owned observer then cancels
both broker and unpaused VM; release follows consumed VM/source readback, with
finite10s gate expiry and finally cleanup. This establishes actual active
inference cancellation, rather than estimating startup from a timer.

The native guest reaches all8 physical positives plus Codex/version/help/bridge
and isolation controls, and the host sees exactly one authenticated synthetic
POST. Cancellation retains that admitted call's charge: one refusal receipt,
zero channel replies, no retry. The cancelled guest has no completed turn or
completed sentinel; its complete-guest judge stays false. Call charging remains
distinct from production provider usage or monetary spend authority.

Example: graceful exit0 after cancellation is not completion. Retained partial
console2848B, CPU observed1.708766583s/current1,985,562,904B/84 samples and
elapsed1.842639333s accompany cancelled outcome/confirmed groups/reaping.
Final CPU/pipe completeness are false; peak/hard/tree usage remains unknown.
Fresh1GiB disk has371834880B allocated blocks. All broker/curl/server/observer
and channel/image resources are consumed, full source pins and original zero
artifact disk remain exact, and living host/canary positives still hold.

Three native admission negatives use actual qualified artifacts and installed
QEMU: missing FIFO, wrong FIFO mode, pre-set cancellation. They refuse before
any VM child, leave no VM lifecycle/console output and close image FDs. This
is a pre-child refusal claim, not guest execution. Its fresh disk stays zero.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_lifecycle.py \
  target/harness-gateway-probes/guest-composite/<qualified-artifact-work-id>
```

`lifecycle_qualified=true` records those refusals and the separate active
cancellation. Five new/78 affected controls/current fresh byte proof/book pass;
earlier completed R0704 evidence remains a separate run. This closes local
preparation/regression prerequisites. Production endpoint/auth/typed input is
next; spend/lifecycle/compiled SDK/actions/node/live opt-in remain separately
owned and unqualified. Full limits and exact retained receipt:
Active guest cancellation retains the admitted call (`docs/decisions/2026-10-04_active-guest-cancellation-retains-the-admitted-call.md`).


### Provider input types have their own boundary

A no-NIC guest can still ask a provider to retrieve a URL if its host broker
forwards file/image input types. REPAIR-0706 reproduces that shape gap with no
credential read or network: the synthetic broker formerly accepted any input
list, including nested input_file/file_url, input_image/image_url and remote
items. Those shapes now refuse before transport or admitted call charging.

The shared broker uses bounded nested validation: depth32/value nodes16,384/
collection1,024/text65,536 UTF-8 bytes plus the existing2MiB request limit. The dedicated
mailbox synthetic carrier validates only its exact full original final-user
input through a shallow validation projection; all other typed text limits remain
unchanged and original bytes are transported. This diagnostic association grants
no current Node/source permission or accounting proof. See the mailbox chapter
for its original input/cut checks and still-pending full response/native path.
Messages allow explicit/implicit type and system/developer/user/assistant roles,
string content or at most64 input_text/output_text parts. Local function history
uses known names/call IDs/string arguments or output; no function executes in
this parser. Stateless reasoning accepts bounded summary text/opaque encrypted
replay data. That does not authorize stored conversation or remote retrieval.

For example, this input item is allowed and preserves its URL as literal text:

```json
{"role":"user","content":[{"type":"input_text","text":"Explain https://example.invalid/ as text."}]}
```

The following refuses even though the VM itself has no NIC:

```json
{"role":"user","content":[{"type":"input_file","file_url":"https://example.invalid/private"}]}
```

Function declarations accept only known local names/typed flags and a bounded
measured parameter-schema subset; unknown keys/$ref/$defs/remote declarations
refuse. Duplicate tools, nonfinite values/surrogates/NUL/deep structures and
unknown message/item/content/options refuse. Only nonstored streaming and typed
reasoning/include/cache/string metadata fields pass; outer broker still fixes
model/output ceiling. This is a measured subset, not general JSON Schema or all
future provider input types. Unsupported multimodal input fails explicitly.

Seven new/85 affected controls pass. Both prior and fresh actual Codex29389B
requests remain byte-identical after validation. A fresh prepared guest completes
all8 physical checks/one synthetic turn/200+403+403 with consumed bounded cleanup.
That qualifies the stricter diagnostic input boundary; it does not select a
production endpoint, expose credentials, authorize local model-directed actions
or create spend/node/launch authority. Protected operator auth/TLS is next.

Actual census, limits, public API references and retained bytes:
Provider fetch inputs refuse before dispatch (`docs/decisions/2026-10-04_provider-fetch-inputs-refuse-before-dispatch.md`).


### Configuration intent precedes credential resolution

REPAIR-0707 adds a protected host-only provider snapshot with a versioned
credential reference. It reads at most4096B of private configuration through a
held no-follow descriptor, checks owner/mode/native ACL/single link/device and
binds named/held profile and directory identities. Equal bytes at a replacement
inode refuse for the old snapshot. No key is read and no endpoint is contacted.

Operator example, with fixture destination/model values:

```json
{
  "version": 1,
  "profile": "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1",
  "endpoint": "https://provider.example.invalid/v1/responses",
  "model": "operator-model-fixture",
  "credential": {"path": "target/operator-provider/secrets/api-key.json", "version": "key-v1"},
  "attempts": "target/operator-provider/attempts",
  "tls": {"minimum": "1.3", "trust": "system"}
}
```

Profile and credential file references stay outside attempts. Private parent/
attempt directories must already exist; the validator never creates/chmods
operator objects. The key file may be absent at this no-read stage. Actual key
resolution belongs to the just-in-time dispatch lease that follows.

Endpoint grammar permits only canonical HTTPS/DNS/443/Responses route, with
no userinfo/query/fragment/IP/alternate route/control characters. Native public
address census found127.1/0x7f.1 accepted as DNS labels while inet_aton expands
them to loopback. Requiring an alphabetic initial final DNS label repairs those
abbreviated numeric forms. This grammar does not resolve DNS or promise a public
address; fixed host-selected connection/trust policy is separate.

```bash
python3 -B scripts/project_env.py python3 -B scripts/harness_provider_profile.py \
  target/operator-provider/provider.json
```

Receipt says configuration intent, zero credential reads/provider calls/VMs and
false transport/production/launch qualification. It exposes configuration SHA/
credential version, with fixed redacted failure text. A481B actual private
absent-key fixture, same-byte different-inode refusal and CLI controls pass;
eight new/30 affected controls/native/current proof/book agree. TLS1.3/system
trust fields remain declarations until actual transport verification. Required
OS trust/toolchain inputs are read-only; all project data stay on this volume.

Exact configuration-intent evidence and the subsequent credential/TLS contracts:
Provider configuration intent does not read a key (`docs/decisions/2026-10-04_provider-configuration-intent-does-not-read-a-key.md`).


### A protected credential lease does not authorize spend

REPAIR-0708 adds a host-only lease bound to exact validated request bytes and
the protected configuration snapshot. Strict frame/model/nested input and
2MiB/2048-token limits precede any key open, as do a finite deadline at most45s
and cancellation check. Invalid input, expired deadline and pre-cancel refuse
while the key may still be absent. The trusted dispatch caller must separately
reserve spend and check revocation; valid input supplies no authorization.

The lease opens only the configured versioned private key file, read-only and
no-follow, checking owner0600/native ACL/type/single link/device before reading.
Exact strict JSON envelope is1..1024B, with matching version, kind `api-key` and
8..512 safe ASCII value bytes. Example with an obvious synthetic value:

```json
{"version":"key-v1","kind":"api-key","value":"synthetic-key-for-example"}
```

This kind expresses operator intent and does not prove a credential's provider
validity. Subscription-login envelopes refuse; login/env/auth.json discovery
never occurs. Caller prepares protected directories/file; the lease edits none.
Held/named key and profile/parent identities recheck before host stdin handoff.
Equal-byte replacement, content/parent/profile change, cancellation, deadline
or credential reflected into input refuse. No key enters argv/env/receipt/repr,
emitted fingerprint or fixed error text. The private returned stdin header is
for trusted host transport; the following stdin/TLS sections qualify bounded cleanup.

Close drops the reference and closes the FD. Python copies can remain in memory;
receipt explicitly says memory_zeroization=false. Receipt records cumulative
lifecycle, zero calls and false authorization/transport/launch qualification.
Nine new/39 affected controls and native synthetic input-before-key, absent-key
pre-cancel, preserved FD cursor, one reaped stdin-consumer child and same-byte
replacement/current readback pass. That child is a host fixture, with no HTTP,
real key or VM; it does not qualify provider transport or guest containment.

Examples, exact native pins and lifecycle limits:
Credential lease holds identity without granting spend (`docs/decisions/2026-10-04_credential-lease-holds-identity-without-granting-spend.md`).


### TLS negotiation must also enforce the minimum

REPAIR-0709 measures the installed public host transport before using a key.
OS curl8.7.1 can negotiate TLS1.3 through its default LibreSSL3.3.6 backend,
but its --tlsv1.3 minimum flag returns feature-unavailable4 before HTTP.
Actual TLS1.2-only contrast succeeds if that required flag is dropped, even with
a TLS1.3 maximum. Neither a version/library label nor one TLS1.3 connection proves
minimum enforcement. The required flag stays; an unsupported runtime refuses.

A distinct held provider-curl role selects the already-installed operator-trusted
PATH curl8.22.0/OpenSSL3.6.4. Exact public version/backend and actual controls
qualify this local diagnostic; the earlier OS query role remains separate.
Only public installed interfaces are used, with no installation or toolchain
writes. Binaries/libs/system trust are necessary read-only external inputs;
all project data and private HOME/TMP derive from this repository.

| No-key loopback control | Actual result |
| --- | --- |
| matching name/explicit synthetic CA | 200/one exact POST/TLSv1.3 |
| synthetic self-signed certificate/system trust | exit60/no HTTP |
| wrong hostname/explicit CA | exit60/no HTTP |
| TLS1.2-only server/strict minimum1.3 | exit35/no HTTP |
| 302 response | one POST/302/zero redirect follows |

Fixed .invalid DNS hostname maps only to the owned127.0.0.1 fixture through
public connect-to, retaining original TLS name verification. HTTPS/HTTP1.1,
minimum+maximum1.3, no retry/config/proxy inheritance/redirect follow. Two
synthetic fixture POSTs are not external provider calls; no API key is read.
Explicit fixture CA success never qualifies production system-trust positive.

Nine public children and all server handlers/threads are consumed. Trusted
commands use sampled CPU2s/current-footprint128MiB/deadline6s/20ms guards with
combined8192B output retention; curl3s/connection2s limits also apply. These are
monitored direct-process controls, without hard/peak/whole-tree claims.
Expected refused-client disconnects are counted without raw tracebacks;
unexpected handler failure/partial output/unknown cleanup refuses qualification.
Eleven new/59 controls and current immutable native evidence pass, stderr0.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_tls.py
```

This fixed diagnostic accepts no guest URL/key/profile/arguments. It reports
local public TLS contract, external calls0/credential reads0/VM0 and false
system-trust-positive/production-transport/launch qualification. Protected
credential/reflection/cancel/size transport integration is qualified in the following sections.
Exact runtime matrix, corrected attribution and retained evidence:
Curl TLS negotiation does not prove a minimum (`docs/decisions/2026-10-04_curl-tls-negotiation-does-not-prove-a-minimum.md`).


### Credential stdin stays owned through child cleanup

REPAIR-0710 transfers the checked lease's Authorization configuration through
an anonymous read-only close-on-exec pipe, not a header file. Write at most1024B
with a sole nonblocking writer, then close that writer before creating a child.
Native PIPE_BUF is512B, shorter than a maximum-key header; do not assume atomic
prefill or block waiting for a child not yet created. Full/short/error setup
refuses and closes both endpoints. No credential bytes/hash enter diagnostics.

The private monitored engine accepts an exact checked source only, refuses
source+asset, wrong/closed pipe, cancellation mismatch or child deadline longer
than the key lease before launch, and rechecks key/pipe immediately at Popen.
Standard stdin is inherited; the held key file FD is not. Keep lease/read pipe
until group signals, reaping and child pipes are consumed. Public preparation
wrappers and fixed VM descriptor policy are unchanged; no arbitrary credential
command API is provided. CleanupPending still belongs to its caller.

One actual fixed local consumer received76B header through stdin, observed no
key in environment or held key FD, completed0 with final CPU/group/reap proof.
Four native invalid cases started no extra child. No header file; original key
unchanged; pipe/key FDs closed; stderr0. Nine new/57 affected controls/current
private readback pass. Predicate uses exact booleans after integer1 was found
accepted by ordinary Python dict equality. Required resource claims remain
sampled direct-process, without hard/peak/whole-tree guarantees.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_stdin.py
```

Fixed host diagnostic uses a synthetic key, no HTTP/VM/external provider. Its
receipt qualifies stdin ownership only; authorization/transport/launch false.
Closing Python/kernel references does not prove memory erasure. Raw captured
child output is private; the fixed TLS wrapper filters reflection
before returning admitted provider data. Exact lifecycle and retained evidence:
Credential stdin is an owned anonymous pipe (`docs/decisions/2026-10-04_credential-stdin-is-an-owned-anonymous-pipe.md`).


### Provider bytes remain private until response admission

REPAIR-0711 checks a held key/profile/request before and after parsing private
response output. Complete trusted child fields, HTTP200/TLS verification0/zero
redirects and event-stream type must precede admission. Stdout bounds are1MiB
body plus1024B terminal metadata; diagnostic <=8192B must be empty. Unknown/
partial/unreaped/failed cleanup or output extent/status/type/trust refuses with
one fixed error, without upstream body or diagnostics.

Measured SSE subset requires strict UTF8/JSON, final blank delimiter, at most
256 events and one JSON data line each, optional matching prior event label and
bounded comments. CRLF normalization is for visiting; original bytes stay exact.
Lone CR, multiline/id/retry/[DONE]/unknown fields, duplicate/nonfinite/malformed/
deep/oversized JSON refuse. Shared tree limits depth32/nodes16384/list1024/
key512B/text65536B; present sequence number must be exact nonnegative integer.
This admits framing/structure/types, not every API event schema or usage meaning.

Exact key bytes are refused in raw output and decoded JSON keys/values, including
Unicode escapes. This does not establish safety against arbitrary covert
encodings by a trusted provider/host. Accepted body is read-only; returned events
are copied so edits leave its private snapshot unchanged. Receipt contains only
byte/event counts and false ID/usage/auth/transport/launch qualification, no
body/provider ID/usage/key/hash. A parsed function event is data, not permission.

The trusted caller must supply actual host child evidence. Validating dictionary
fields does not authenticate their source or give a guest accounting authority.
Current private native filter fixture explicitly uses synthetic evidence and
starts0 children/HTTP/VM/provider calls. It preserves the existing six-event2024B
Codex-shaped synthetic fixture; nine new/55 affected controls/eight pure refusals/
private unchanged-source/closed-FD readback pass. The actual TLS producer is
qualified below; trusted provider-attempt accounting remains the next owner. Full limits/evidence:
Provider response filter is private data admission (`docs/decisions/2026-10-04_provider-response-filter-is-private-data-admission.md`).

### Prepared host completion facts

R0778 adds private `CompletedResponse` admission after the response filter. The
caller supplies an exact host `AcceptedStream` and its originating held lease;
a guest dictionary, a different lease with identical credential bytes, a closed
lease or cancellation during admission refuses. This is an in-process binding,
not an authentication or spending attestation. The original fixed TLS dispatch
still returns `AcceptedStream`; the opt-in completion wrapper below adds these
facts to the producer path.

The prepared contract requires one final `response.completed`, a nested
`completed` status and a bounded ASCII provider identifier (at most256 bytes).
Earlier response lifecycle ids must agree. Duplicate/nonfinal completion,
conflicting ids, failed/incomplete/cancelled/error events and contradictory
error/incomplete details refuse with a fixed redacted error. This narrow policy
follows the [official streaming event interface](https://developers.openai.com/api/reference/resources/responses/streaming-events);
it is not a claim to implement every Responses event or SDK schema.

For example, this terminal response supplies known input and unknown output:

```json
{ "type": "response.completed", "response": {
  "id": "resp_example", "status": "completed",
  "usage": { "input_tokens": 17 }
} }
```

Input/output dimensions are independent exact integers from0 through signed64's
maximum. Missing, null, Boolean, fractional, negative, string or oversized counts
stay unknown. A measured0 remains0. Neither `total_tokens` nor cached/reasoning
breakdowns fill a missing dimension. Responses `output_tokens` already covers
generated output, so reasoning is not added again; see [official output-count
semantics](https://developers.openai.com/api/docs/guides/token-counting#understand-output-token-counts).
No cost, confidence or reservation field is admitted into these usage facts.

The host snapshot is immutable and privately associated with its validated
request object. Identifier and counts are available to trusted host code. The
original admitted response bytes are retained as described below; `repr` and
the observation receipt expose no identifier, body or credential.
All dispatch/accounting/authorization/transport/launch authority flags remain
false. A completed provider response does not establish that an agent turn or
its goal is complete, and it executes no returned tool call.

Six focused controls pass for valid/private/immutable facts, forged dictionary
and swapped/closed origin, unknown/zero/boundary counts, conflicting/terminal
semantics, bounded identifiers and cancellation during admission. These tests
use synthetic child evidence and start no provider, HTTP/TLS, VM or runtime child.
Actual producer attribution, durable aggregate spend and live admission remain
separate task-tree owners. Rust SDK1, channel7 and their current failure accounting
are unchanged. Details: `docs/decisions/2026-10-26_prepared-host-completion-facts.md`.

### Retained original response body

`CompletedResponse` now also retains the exact immutable response body from its
original admitted stream. The existing response filter and completed-response
semantics run first under the same originating lease. The body stays within the
existing one-megabyte response bound and is available only against its exact
original validated request:

```python
facts, process = dispatch_completed(lease, source, runtime, body, ca, port, work)
reply_bytes = facts.response_body_for(lease.request)  # original admitted SSE
```

Another actual request with identical encoded content still refuses. Dictionaries
or copied labels cannot select a reply. The completion retains neither the key
lease nor stream owner; admitted bytes remain available after protected input
cleanup. They are response data and supply no live transport permission, new
provider call, cleanup proof, known usage or outer outcome. A complete body with
missing token counts keeps those dimensions unknown. The existing return tuple
and sanitized Node completion frame stay unchanged. Body and credential remain
absent from `repr` and the observation receipt.

Eight focused controls pass, using actual protected inputs and the response
filter with synthetic child evidence. Source bridge delivery, original inference
reply and VM/broker joining remain separately owned; this step sends nothing to
a guest. Details:
`docs/decisions/2026-10-27_retained-original-completed-response-bytes.md`.

### Fixed producer completion path

R0779 adds `harness_provider_fixture.dispatch_completed`. Given the protected
lease, stdin source, measured fixture runtime, held request/CA and private work
directory already described, it calls the existing fixed dispatch once, admits
`CompletedResponse` from its returned stream and originating lease, and returns
the facts with the original host engine evidence:

```python
facts, process = dispatch_completed(lease, source, runtime, body, ca, port, work)
assert facts.belongs_to(lease.request)
provider_id = facts.provider_response_id  # private host data
usage = facts.usage                       # independent known/unknown dimensions
```

This is the fixed synthetic loopback fixture path. No caller-supplied process
receipt or response dictionary is an argument. Runtime, request, credential,
stdin, CA, destination and lifecycle checks remain the existing dispatch's own.
The older `dispatch` API and native probes retain their return shape.

A complete HTTP/SSE transport can still fail completion semantics; that refusal
starts no second dispatch. Partial/unknown cleanup never becomes completion.
`CleanupPending` propagates unchanged, preserving the actual owned handle and
the caller's duty to finish cleanup before closing its sources. Cancellation
between transport and semantic admission also refuses without retry.

Five focused wiring controls pass with synthetic engine output/evidence. They
verify exact request/stdin/FD association, original evidence identity, private
facts, no dictionary override or wrong host source, semantic refusal, partial
output, pending cleanup and cancellation after transport. They start no actual
HTTP/TLS/VM/runtime child. Fresh native receipt attribution remains in the later
batch; prior fixture qualification keeps its original scope. This helper grants
no durable spend or production/live dispatch authority. Aggregate admitted
budget/journal integration follows. R0782 now supplies finite, immutable
physical-attempt scopes and conservative aggregate call holds in the existing
node journal; [the journal chapter](node-journal.md#finite-host-scopes-and-call-holds)
explains the limits and examples. R0783 adds conservative append-only usage
facts and settlement behind those storage APIs. This producer is not wired to
that ledger or to a real allowance issuer yet; guest facts cannot release a hold.
Ordinary SDK1 execution still measures one outer dispatch. The current Rust8
publisher and prepared host terminal8 API preserve independent inner-call totals;
the selected [host-to-wire control](budget.md#host-to-wire-conservation) verifies
two calls through SQLite/local/HTTP-stub composition. Actual central settlement,
producer provenance and trusted issuer/cleanup integration remain native gates
before live admission. Details:
`docs/decisions/2026-10-26_fixed-producer-completion-path.md` and
`docs/decisions/2026-10-26_finite-host-scope-and-call-holds.md`.




### Single-use protected fixture preparation

R0802 adds `harness_prepared_provider.PreparedFixtureCall`. It holds the exact
protected lease, original validated request, stdin, runtime, body, CA and work
directory. Preparation reuses the fixed producer's preflight and starts no child:

```python
call = PreparedFixtureCall(lease, source, runtime, body, ca, port, work)
input_bytes = call.request_bytes  # admitted bytes, not measured usage
output_bound = call.output_limit
facts, process = call.dispatch_completed()  # consumes this instance once
assert facts.belongs_to(lease.request)
```

A concurrent second consumer refuses. Replacing the request with a distinct
validated object, even with identical bytes, also refuses. Assignment, deletion,
reinitialization, copying and pickling cannot transfer or reset this association;
its representation exposes no input or credential. It assumes trusted host
Python code and provides no sandbox against arbitrary code in that process.

Consumption happens before rechecking inputs or starting I/O. Cancellation,
refusal, semantic failure and pending cleanup leave the instance used, with no
automatic retry or refund. `used` reports consumption of this instance; it does
not prove that a provider received a request or that usage is known. The caller
keeps the original resources and any unchanged `CleanupPending` handle until
cleanup finishes. Separate instances and the older free dispatch APIs do not
share a global single-use grant.

Seven focused controls pass with synthetic engine/runtime evidence. They start
no HTTP/TLS, VM or provider child. This preparation is a fixture primitive; the
Node-owned private channel, worker origin, fresh admission/caps/cancellation at
actual dispatch, terminal integration and native qualification remain tracked
before activation. Details:
`docs/decisions/2026-10-26_prepared-fixed-producer-invocations.md`.

### Private readiness channel

On Unix, a pending Node host call can create its own anonymous descriptor pair:

```rust,ignore
let mut control = pending.prepare_control()?;
let worker_fd = control.take_worker_fd()?; // transfer once to the trusted launcher
// The launcher must retain child custody and explicitly pass only this endpoint.
let ready = control.receive_ready(std::time::Instant::now()
    + std::time::Duration::from_secs(1))?;
```

The controller retains the exact pending call and its original scope/maximum.
Pair creation starts no process, listener or filesystem socket. Both endpoints
are close-on-exec; transferring the worker endpoint once does not itself launch
or authenticate a worker. A later fixed launcher must establish that origin
and keep this endpoint away from guest/provider children.
This public raw endpoint remains an explicit compatibility path. Raw reads now
launch a fixed local Python helper that receives the original socket borrow;
Node reads only its private result pipe. The installed interpreter and helper
entrypoint are held and checked, and its private work is repository-local.
Every successful read follows actual helper consumption and the caller's
original cut. Managed controls continue direct pipe I/O. This change preserves
the raw FD/frame API; readiness remains data rather than worker or cleanup
authority. Shared Python raw preparation/watchers and old raw mains use the
same fixed isolation boundary, with focused checks as described below.

Readiness is a four-byte big-endian length followed by at most4096 bytes of
strict JSON. For example, with the original scope and call identifiers:

```json
{"protocol":1,"kind":"ready","scope_id":"original-scope","call_id":"original-call","request_bytes":16,"output_tokens":8,"response_bytes":32}
```

Only protocol1/ready and the exact original identifiers are accepted. Unknown
or duplicate fields refuse. Positive declared request bytes, output bound and
response bytes must fit the original call's corresponding maxima. These are
worker declarations, not observed usage, credential/request proof, authenticated
origin or a spending grant. Tokenization and actual protected request binding
remain separate checks.

The blocking read uses one absolute deadline at most five seconds away. An
async launcher must run it in a blocking task. EOF, partial frames, malformed or
oversized input, wrong binding/bounds, expired/far deadlines or repeat reads
logically stop and poison the controller. Pending helper cleanup retains its
original controller and call. `finish_control_cleanup()` retries only that
cleanup while the caller keeps this owner and its original errors; it never
replays readiness. Drop attempts stop/cleanup and provides no native close or
cleanup receipt. Holds remain conservative: this transport writes no Dispatch, completion or outgoing event,
and infers no retry/refund. Actual worker launch, parent-death/EOF cleanup,
fresh boundary admission/cancellation and native qualification follow before
activation. The focused control uses a synthetic peer, not a real worker.
Details: `docs/decisions/2026-10-26_bound-private-readiness-channel.md`.

### Python fixture worker readiness

`harness_worker_control.FixtureWorkerControl` sends the matching protocol1 frame
from an exact `PreparedFixtureCall` over a transferred anonymous Unix stream:

```python
with FixtureWorkerControl(channel, call, scope_id, call_id,
                          deadline=time.monotonic() + 1) as worker:
    worker.announce()  # one readiness send; no provider invocation
assert not call.used
```

The endpoint becomes nonblocking and noninheritable. Before sending and while
waiting for writable space, it checks those actual descriptor flags, the current
protected inputs, unused preparation, cancellation and one absolute deadline
at most five seconds away. Backpressure cannot renew that deadline. It samples
cancellation at most every50ms while waiting. Only original data labels and
request/output/response extents appear in the bounded frame; no credential,
request body, command or response is transmitted. Its representation is private.

A duplicate send, refusal, changed inputs/flags, expiry or peer closure closes
the endpoint without retry. The caller retains its original preparation and
protected resources; readiness does not consume the provider call. Copying,
pickling and reinitialization refuse. These guarantees assume trusted host
Python code. A transferred socket and scope/call labels do not establish Node
or worker identity and cannot grant spend.

Six focused controls pass over actual Unix pairs with synthetic fixture runtime
evidence. They start no child/provider/VM and do not qualify actual Rust/Python
process interoperability. The fixed launch/descriptor/custody and fresh Node
grant implementations are described below; final-source native producer and
terminal qualification remains before activation. Details:
`docs/decisions/2026-10-26_fixture-worker-readiness-endpoint.md`.

### Pending public-command cleanup

The runtime timeout/cancellation control now waits for its actual fixture child
to report that SIGTERM ignoring is installed. The cancellation timer starts
after that report. A controlled slow startup previously failed with SIGTERM
exit before the handler ran; it now preserves the intended SIGKILL/reaping
assertions. Invalid or absent readiness reaps the unreturned fixture child.
Product deadlines and signal rules are unchanged. This corrects a test
precondition and does not identify the old runtime ERROR's discarded cause.

The bounded public-runtime query helper now distinguishes cleanup uncertainty
before and after direct reaping. `PublicCommandCleanupPending` retains the
original child, work scope and open pipes when the child remains unreaped.
Catch it **inside the work scope** and finish owned cleanup before that scope
closes. This operation retries cleanup, never the public command:

```python
try:
    stdout, stderr = bounded_command(arguments, work, deadline=deadline)
except PublicCommandCleanupPending as pending:
    # Retain pending and work until exclusive cleanup can actually finish.
    pending.finish_cleanup()
    raise Refused("public query had uncertain cleanup")
```

If `finish_cleanup` is still unable to reap, it raises the same pending owner;
the caller must keep custody and resolve it before handing off. Confirmed
success closes pipes and subsequent finish calls are harmless. Its `errors`
view preserves actual initial query, cleanup, retry and interruption causes by
identity, including after consumption; these are private exceptions, never
serialized receipt data. A child already reaped elsewhere, or group uncertainty
after reaping, refuses without another signal or wait. Both pipe closes are
attempted even if the first fails, and their failures remain inspectable. No
successful query or cleanup receipt is inferred from any failure.

R0806 completes adoption by the seven direct public probes and executable
queries. Their `diagnostic_command` wrapper passes the original bounds and work
once, then retains that live scope while consuming only pending cleanup. Even
interruption during cleanup or its wait cannot unwind while the child remains
unreaped. After late cleanup succeeds, retained causes propagate as the
original exception or a `BaseExceptionGroup`; a cleanup-wait interruption is
preserved too. An owner with no captured cause still receives the caller's
static uncertain-cleanup refusal. No command is retried and no uncertain result
becomes a successful receipt. Small descriptor/control checks establish this
retention; the original coupled native fault leg remains `.4.4.5.5.3`.

This synchronous cleanup may outlive the public command deadline. The deadline
stops command work; it does not authorize abandoning cleanup or promise a hard
realtime exit. If cleanup cannot resolve, the diagnostic remains running and
owned until the OS blocker is resolved. Responsive workers can retain the raw
API's pending owner explicitly.

Four helper controls and four caller controls pass using synthetic children and
real pipes; the caller baseline fails before adoption. A scoped AST check finds
seven migrated probe imports and one executable-query delegation. No actual
unknown child was bypassed and no production orphan was observed. P1 helper/
caller repair is implemented; actual native fault qualification and fixed worker
launch remain separately owned before activation. Details:
`docs/decisions/2026-10-26_public-command-pending-cleanup-custody.md` and
`docs/decisions/2026-10-26_public-diagnostics-retain-cleanup-custody.md`.

### Holding the worker interpreter

`harness_worker_runtime.WorkerPythonRuntime` prepares the current installed
interpreter for the fixed worker's later launch:

```python
with WorkerPythonRuntime(work, deadline=time.monotonic() + 5,
                         cancel=cancel) as runtime:
    observed_version = runtime.version
    runtime.check()  # held/named executable identity, no renewed spend permission
```

The worker-python role uses only the running process's `sys.executable`. A guest
cannot select a program, command, query result or another PATH interpreter.
The installed executable and libraries are trusted read-only OS/toolchain inputs;
this inspects their public interface and does not change the installation.

One fixed `-I -B -S -c` query runs from private repository-local cwd/HOME/TMP,
using the cleanup-retaining public diagnostic path. Its bounded strict JSON must
report CPython3.11+ and true isolation, no-site, ignored-environment and no-bytecode
flags. Wrong/old/malformed/duplicate/extra metadata refuses. Query admission and
cancellation are checked before/after execution, and the held executable identity
is checked again. Close makes later runtime checks refuse.

Four focused controls pass, including one actual installed interpreter query
whose child and pipes are consumed with no generated home files. Other runtime
and refusal evidence is synthetic. The receipt states one public query and zero
worker/provider starts, with false launch/authorization qualification. This checks
interpreter compatibility; fixed script/modules, trusted worker origin, original
private descriptor inheritance, actual admission and cleanup/terminal integration
remain required before activation. Details:
`docs/decisions/2026-10-26_held-isolated-worker-interpreter.md`.

### Protected fixture worker session

`harness_worker_session.FixtureWorkerSession` owns the inputs needed by the
fixed worker bootstrap:

```python
with FixtureWorkerSession(profile_relative, work_relative, port,
                          deadline=deadline, cancel=cancel) as session:
    call = session.call       # original protected preparation, still unused
    assert not call.used
```

The host operator supplies repository-relative configuration. The profile must
name the fixed synthetic endpoint, and the existing private work directory must
be below that profile's attempts directory. The only input filenames are
`request.json` and `certificate.pem`. Request bytes must already match the typed
canonical request. The session reads/holds these files; it creates no files.
Existing protected profile, locality, permissions, identity and credential
reflection checks apply.

It holds current interpreter compatibility, fixed provider runtime, original
key lease, anonymous stdin and exact prepared call. The provider runtime now
accepts the session's optional deadline/cancellation; callers omitting them keep
the six-second default query bound and existing version/backend/guard policy.
Construction starts only fixed public runtime queries and performs no provider
request. This remains synthetic-fixture preparation, without a Node spending grant.

The context retains all original work/input/key sources when monitored cleanup
is pending. Its shared `finish_before_unwind` method consumes only original child
cleanup before closing those scopes. Pending receipt fields cannot substitute
for actual reaping. Transport or preparation uncertainty still refuses after
cleanup; no retry/refund or measured usage is inferred. Cleanup may outlive the
work deadline and stays owned if the OS cannot resolve it. Use the context and
retain exclusive child custody through this boundary.

Six focused controls pass with actual protected files and synthetic runtimes/
children. They verify exact ownership, refusal/cancellation and resource closure
following pending cleanup. No actual public query, worker, provider or VM starts
in this check. Fixed bootstrap, Node launch/original endpoint and grant
implementations follow below; exact completion/terminal and final-source native
qualification remain before activation. Details:
`docs/decisions/2026-10-26_protected-fixture-worker-session.md`.

### Fixed private preparation and dispatch bootstrap

The retained raw `harness_fixture_worker.py` entrypoint requires isolated,
no-site, ignored-environment and no-bytecode Python flags, and an anonymous
connected Unix stream on stdin. It accepts no CLI configuration or program
selectors. Its raw reads now use fixed isolation; selected native preparation/
EOF and preparation/active-rights refusal pass, as described below. This does
not establish worker origin or spending authority. Managed `prepare_fixture().launch()` selects
`harness_managed_fixture_worker.py`, original pipe startup and a causal preface
before the same preparation data, as described below. The fixed preparation,
one-shot fresh Dispatch/grant and completion/accounting flows are implemented;
trusted live-worker opt-in and remaining qualification stay separately gated.
These internal mains are not standard operator commands.

The private protocol is separate from the node/server channel. One four-byte
big-endian length introduces at most4096 bytes of strict JSON within five seconds:

```json
{"protocol":1,"kind":"prepare","scope_id":"original-scope","call_id":"original-call","profile":"target/private/provider.json","work":"target/private/attempts/worker","port":12345,"lifetime_ms":5000}
```

Only those preparation fields are accepted. Lifetime is a whole1..30000
milliseconds, port1..65535, labels bounded ASCII identifiers and paths
repository-relative. Unknown/duplicate fields, bad types/paths, oversized or
partial frames, EOF and expired input refuse. Preparation data confers no
worker/Node identity or spending authority.

One joined parent watcher starts before protected setup. Input observed before
arming cancels. The worker arms one absolute grant wait of at most five seconds
within the original lifetime before announcing readiness; a prompt Node reply
therefore cannot race an unarmed reader. It accepts one bounded frame:

```json
{"protocol":1,"kind":"dispatch","scope_id":"original-scope","call_id":"original-call","request_bytes":312,"output_tokens":8,"response_bytes":16384}
```

The extents shown are illustrative: every value must match the same protected
prepared request and its original readiness exactly. Protocol, kind and field
set are fixed. Foreign identities, altered caps, booleans, duplicate/unknown
fields and program/key/body/model/endpoint/authority selectors refuse. Scope and
call labels come from original Node custody; copying a dictionary grants no
permission. The Node writer commits a fresh original marker before writing grant bytes.

The watcher remains the sole socket reader. It bounds prefix/body plus one
overflow sentinel; partial input never grants. EOF, socket error, second/trailing
data or expiry sets the original lease's cancellation Event, including during
provider I/O. Main thread rechecks the original session/preparation immediately
before that exact call consumes itself and invokes the existing fixed transport
once. Failure or uncertain cleanup cannot retry. Parent cancellation remains
cooperative; it is no hard OS deadline.

Protected session cleanup retains original source/key/work until any owned
child cleanup resolves. All exits join the watcher. No private response/key/body
is emitted. Exit0 on parent EOF or provider helper return is lifecycle data;
Node must still establish terminal receipt/accounting. Exit/readiness/frame
labels prove no measured usage, known unused work, refund or Node authority.

The original fourteen dispatch controls pass with actual protected files/sockets/threads and
synthetic runtime/transport/child, plus two actual CLI refusal processes. They
exercise original-call single use, strict frame refusal, EOF/extra data during
blocked invocation, bounded waits and pending cleanup custody. Actual final-source
Node/provider, broad fault and native qualification remain before activation;
R0813's earlier configured readiness result retains that source scope. Details:
`docs/decisions/2026-10-26_single-private-worker-dispatch-frame.md`.

### Node preparation offer

On Unix, `HostFixtureConfig` supplies immutable host configuration for the
private preparation protocol. It accepts only repository-relative profile/work,
a nonzero fixture port and whole lifetime milliseconds1..30000:

```rust,ignore
let config = HostFixtureConfig::new(profile_relative, work_relative, port, 5000)?;
let mut control = pending.prepare_control()?;
let worker_endpoint = control.take_worker_fd()?; // future fixed launcher owns it
control.send_prepare(&config, std::time::Instant::now()
    + std::time::Duration::from_secs(1))?;
```

Scope and call identifiers come from the original pending owner. Configuration
cannot replace those identities or select a command/program/key/model/endpoint.
Paths are bounded canonical data here; protected worker file validation remains
necessary. Cloning configuration copies no permission or process owner.

The writer claims one attempt before checks/I/O. It requires prior endpoint
transfer, no earlier offer/readiness, an absolute deadline at most five seconds
away and lifetime within the original call's wall maximum. Exactly the fixed
prepare fields are length-prefixed and bounded to4096 bytes; this control cap is
separate from later provider-body byte limits. Blocking prefix/body writes share
the original deadline. An async caller must use a blocking task.

Failure or repeat sends poison/close the transport without retry, Dispatch,
usage, cleanup evidence or root refund. A partial or fully written offer followed
by timeout is still consumed. One selected Node/SQLite/socketpair control passes
original-frame, refusal/cap/deadline/single-use and conservative custody checks.
Its peer is synthetic; it establishes no Python process interoperability or
worker origin. Fixed Node launch/child/source/original endpoint ownership and
fresh provider admission remain before activation. Details:
`docs/decisions/2026-10-26_original-call-private-preparation-offer.md`.

### Holding Node launch sources

`HostCallControl::prepare_fixture` consumes untouched original control and
immutable host configuration into `PreparedHostFixture` before process launch:

```rust,ignore
let control = pending.prepare_control()?;
let prepared = control.prepare_fixture(config)?;
prepared.check()?; // original held source/work, no policy renewal or process
```

Read-only descriptor walks from the runtime repository root reject symlinks,
volume escapes, writable/unowned ancestors and nested `.git` presence below the
root. The existing work leaf must be private. The only code file is fixed
`scripts/harness_managed_fixture_worker.py`, held as bounded, regular, single-link,
owned/non-writable source. Linux/macOS ACL policy is shared with protected
identity storage; unsupported hosts refuse. This creates no files, reads no
profile/key and starts no worker or runtime query.

Before managed handoff, preparation also selects an original private pipe
creator while both raw endpoints are untouched and unexposed. Used/transferred
endpoints refuse; creation failure returns original control/call custody.
The public raw FD/byte-frame API remains explicit and separate.

Preparation retains the original call/config/controller and descriptors in one
non-clone/non-serialized owner. `check` reopens expected relative names and
compares original root/work identities and held/named source stamps. Directory
replacement and permission changes refuse. Failed setup returns the exact
original controller; drop/refusal provides no refund or automatic startup/spend
retry permission. Source/OS administrators remain trusted, and filesystem checks
establish no complete module/runtime/worker origin or renewed policy admission.

One selected Node/SQLite/filesystem control passes custody, source/work checking,
replacement/symlink/permission/state/bound refusal and no-fact/event/refund legs.
It changes neither the fixed script nor another repository. Actual nested-repo,
mount/source/ACL fault proof and process/descriptor/runtime origin remain in the
later qualification lane before activation. Details:
`docs/decisions/2026-10-26_held-fixture-source-and-work-custody.md`.

### Owning the fixed Node worker process

`PreparedHostFixture::launch(deadline)` consumes preparation into a
`HostFixtureWorker`. Only installed `python3` from absolute trusted operator PATH
entries is selected and held read-only. The launch uses fixed `-I -B -S`, fixed
worker source and the original pipe-bootstrap endpoint as stdin. After the fixed
child adopts its two directional pipes, Node observes its fixed start preface
before sampling remaining work time. The wire duration is shortened under the
original launch cut; the original configuration stays held for grant checks.
It clears environment,
uses private work for HOME/TMPDIR/cwd and discards stdout/stderr. Installed
interpreter/libraries and source administrators remain trusted read-only inputs.

```rust,ignore
let prepared = pending.prepare_control()?.prepare_fixture(config)?;
let mut worker = prepared.launch(std::time::Instant::now()
    + std::time::Duration::from_secs(2))?;
let readiness = worker.receive_ready()?; // bounded data; no dispatch grant
let request_bytes = readiness.request_bytes();
let stopped = worker.finish()?; // original direct-child EOF/wait ownership
```

Readiness shares the original startup deadline (maximum five seconds); held
source/work/interpreter are checked before and after reading the owned channel.
Errors close control and retain original custody in `HostFixtureProcessError`.
Its `into_parts` returns the error and original worker, including a started child.
`finish` and Drop close control to request EOF and wait for that exact direct
child, retrying interrupted waits only. Unrecoverable wait loss forbids another
wait or PID action. No PID/group signals or hidden reaper job are used. Keep the
owner on a blocking turn thread; cleanup can outlive the startup deadline.

`StoppedHostFixture` retains the original hold, readiness and direct exit status.
Those establish no descendant cleanup, unused work, measured usage, model
completion or refund. Preparation/finish alone writes no fact/event or local
settlement; the grant method below commits the original Dispatch marker. One ordinary actual-child missing-profile refusal/reap and prestart
expiry control passes. After exact current-host calibration, the explicitly
selected configured native control also passes under the real guard: actual
readiness, original channel and parent EOF/reap0, without provider dispatch or
new facts/events/root refund. Broad native faults and exact completion/terminal
accounting remain before activation; the grant writer is described below.
Details: `docs/decisions/2026-10-26_fixed-node-fixture-process-custody.md`.

### Fresh Node marker before a private grant

After actual owned readiness, `HostFixtureWorker::grant(deadline)` claims one
attempt before checks or awaiting the journal. It accepts no replacement request,
body, scope/call, extent, reservation, program, key, endpoint or result selector:

```rust,ignore
worker.receive_ready()?;
worker.grant(std::time::Instant::now()
    + std::time::Duration::from_secs(1)).await?;
let marker = worker.dispatch_fact(); // original Dispatch data, not a receipt
let stopped = worker.finish()?;       // close original parent channel, reap
```

Original readiness, held source/work/interpreter and child/channel must remain
present. A positive absolute grant deadline is at most five seconds away and
within the conservative remaining launch lifetime. Canonical Node admission,
clock/window, closure, original binding and finite held maxima are rechecked
with the original call's Dispatch transaction. Every grant byte follows that
commit; source/time are checked again before the bounded write. The exact frame
takes IDs from original custody and extents from its owned readiness.

The private controller retains pending, marker-in-flight held data or the
original dispatched owner. A canceled marker future leaves the attempt claimed
and marker state uncertain; its retained owner still needs finish/Drop EOF and
reaping. Refusal or duplicate closes transport. Partial write, cancellation or
uncertain commit permits no retry/refund or replacement pending capability.
`grant_attempted` and `dispatch_fact` remain lifecycle data; absence of a marker
object cannot prove an uncertain marker did not commit. Stopped custody retains
the same data without inferring provider completion, usage or unused work.

A successful write does not prove the worker consumed its frame or that a model
ran. Request bytes do not establish provider input-token bounds. The finite
input hold remains conservatively charged while usage is unknown; actual
input-bound/unknown-policy qualification precedes live provider activation.
Three focused controls pass actual fixed-worker readiness/EOF and one marker/
grant, duplicate/closure/expiry/pre-ready refusal, original root retention and
no terminal event. Inputs use a synthetic key/invalid CA and owned plain HTTP
target, with no valid TLS/model/provider completion qualification. Exact result/
unknown/cleanup/terminal settlement and final-source native faults remain next.
Details: `docs/decisions/2026-10-26_fresh-node-marker-before-private-grant.md`.

### Protected completion follows session cleanup

After its one protected invocation, the fixed worker keeps the original
`CompletedResponse` and exact originating request association. It constructs a
private `WorkerCompletion` frame while the session is current, exits that
session's cleanup scope, then sends once while the sole parent watcher is still
owned. A blocked cleanup prevents every completion byte from being published.
Pending original child cleanup retains its input/key/work scopes and emits no
completion until the existing cleanup path resolves.

The same bounded four-byte-prefix protocol carries only:

```json
{"protocol":1,"kind":"completed","scope_id":"original-scope","call_id":"original-call","calls":1,"input_tokens":null,"output_tokens":0}
```

Counts come only from exact protected completion associated with the original
request; opaque/foreign facts and dictionary replacements refuse. Input/output
counts are independent, nullable nonnegative integers through `i64::MAX`.
Known zero stays zero, missing stays null; totals or token breakdowns never fill
a missing dimension. No provider ID, response/body/key/text or guessed wall/
request/response-byte measurement is sent. Call count1 describes the one original
completed provider invocation, without declaring an agent turn or goal complete.

The immutable frame cannot be copied or serialized as another transport owner.
It consumes one send before checks/I/O, bounds JSON to4096 bytes and the absolute
wait to five seconds within original lifetime. Actual anonymous stream flags
and original parent cancellation are checked throughout. EOF, changed flags,
backpressure, expiry, partial write or duplicate attempt closes transport without
retry/refund. All paths join the watcher; CLI status alone remains lifecycle data.

Seventeen focused controls pass with actual protected files/sockets/threads and
synthetic engine output/child. A deterministic control pauses session close,
confirms no bytes at the parent, releases cleanup, then reads the exact frame and
checks all captured protected inputs closed. Other controls cover original
provenance, unknown/zero/large counts, single-send/immutability, malformed grant,
parent cancellation and pending cleanup. No actual TLS/model/provider completion
is qualified. Node's decoder and retained stopped data are described below; durable fact/
terminal resolution remains next. A copied frame supplies no accounting authority.
Details: `docs/decisions/2026-10-26_protected-completion-after-session-cleanup.md`.

### Reading original completion at Node

After its own successful marker/grant, `HostFixtureWorker::receive_completion`
collects one frame from the same original channel. It accepts no supplied
channel, identity, result or usage object. Source/work/interpreter are checked
before and after. A duplicate or failed read closes transport and preserves the
original hold/child/marker custody; it permits no new dispatch or retry.

```rust,ignore
let completion = worker.receive_completion(std::time::Instant::now()
    + std::time::Duration::from_secs(1))?;
let observed_input = completion.input_tokens(); // nullable, independent data
let stopped = worker.finish()?; // original direct-child cleanup still required
let retained = stopped.completion();
```

The decoder requires every field, including explicit nullable token counts.
Protocol1/kind completed, original scope/call and calls1 must match. Unknown/
duplicate/missing fields, foreign binding, booleans, floats, negative/overflow/
opaque counts refuse. Zero and null stay distinct. Frame JSON is1..4096 bytes;
an absolute positive deadline is at most five seconds away. Collection can
outlive admission because it reads already-produced data without renewing spend.

On local macOS, native `SO_RCVTIMEO` setup fails after peer closure even with
valid bytes queued. Completion reading therefore uses local nonblocking mode
and at most5ms polling under the same absolute deadline. A full queued frame
survives peer EOF; partial input still refuses. Polling has no hard realtime
promise. Existing readiness timeout behavior remains unchanged.

`HostFixtureCompletion` has read-only counts and no public constructor/serde/
clone or worker setter. `StoppedHostFixture` retains those counts and attempted
state through reaping. These are data, with no automatic durable fact, local settlement,
agent verdict or refund inferred. Explicit stopped resolution follows below. Three focused library controls pass actual
Unix pairs/strict schema/framing/deadline cases with synthetic peers; they prove
no actual producer/channel origin. Explicit original resolution follows below;
terminal/local accounting and final-source native qualification remain before use.
Details: `docs/decisions/2026-10-26_original-node-completion-decoder.md`.

### Explicit stopped-call resolution

Direct worker cleanup alone writes no accounting fact. The original stopped
owner now exposes `resolve`, with no supplied usage, receipt, reason, time,
identity or child:

```rust,ignore
let mut stopped = worker.finish()?;
let fact = stopped.resolve().await?; // explicit original evidence, root stays held
let same = stopped.resolve().await?; // cached committed record, no second charge
```

Before awaiting storage, the owner freezes original decoded nullable counts,
possible-grant state and timestamp. No-grant proof also checks held fixed code/
work/interpreter for a started worker after direct cleanup. A write is marked
potentially granted before its first byte attempt, even if that write fails.
Exit status alone proves neither usage nor unused work. Failed or canceled
resolution futures retain the owner and frozen intent for retry.

One journal write transaction compares the original immutable scope/hold/maxima
and tracked boundary, then selects and appends through canonical lifecycle rules:

| Original evidence and durable state | Resolution |
| --- | --- |
| Protected completion and Dispatch | Completed; independent input/output counts, other dimensions unknown |
| Dispatch without protected completion | Unknown; conservative hold remains |
| No Dispatch and proven no possible grant | Unused |
| Missing proof/marker, changed binding/maxima or legacy custody | Refuse; preserve the hold |

Marker selection and append share `BEGIN IMMEDIATE`. A racing marker either
precedes Unknown or follows Unused and is refused. Closed/expired late evidence
renews no spending admission. Replays preserve original sequence/time and known
raw overrun is retained rather than clamped. The cached result is the original
committed record; another actor's later proof may supersede it in the journal.

Three selected SQLite controls plus one actual fixed-worker control pass the
atomic race, late/replay/strict-binding/raw-count and no-grant/unknown paths.
Known completion input is synthetic in storage controls; native keys/CA/HTTP
inputs are owned fixtures with no valid TLS/model completion in those controls. The actual original TLS
fixture chain below adds a separate positive. Original local
root stays held until explicit turn finalization. The known finisher follows
below; outer uncertainty/recovery and actual known producer/issuer/interruption
qualification remain before live use. A standalone frame or stored record grants no authority.
Details: `docs/decisions/2026-10-26_explicit-original-stopped-call-resolution.md`.

### Original known-terminal finisher

After calls borrowing an active turn have ended, consume that original owner
into `FinishingHostTurn`. Only the observed outer outcome is supplied. A provider
completion or worker exit never declares that an agent turn or goal succeeded.

```rust,ignore
let mut finishing = active.prepare_finish(HostTurnOutcome::Completed {
    content: observed_outer_result,
})?;
finishing.finish().await?;
assert!(finishing.locally_settled());
```

The private finisher retains original scope/parent/local ledger, generates its
event ID and freezes the private elapsed clock, raw bounded outcome and time.
Elapsed seconds round up with a minimum of one and checked exact range, covering
startup, collection and cleanup up to preparation. There is no caller usage,
duration, identity, reservation or copied-receipt selector. Empty failure reasons
or outcome text over256KiB return original active custody before any DB write.
Representations expose no outcome text.

Original immutable scope checks run inside canonical closure and terminal
transactions. Task-tagged roots also compare their exact admission-captured
command bytes after acquiring the terminal `BEGIN IMMEDIATE`, before creating
any new terminal/history/outgoing record. This survives discarding the typed
task wrapper. A changed command refuses, keeping the same frozen finisher and
full local charge. Restoring the exact original command permits cleanup retry;
no spending, provider or child is restarted. An already-durable first terminal
receipt keeps its original association and remains recoverable after later
command edits; exact replay cannot rewrite its outcome/id/time.

The task comparison adds no current-deadline, tenant-epoch, cached allow or
Node-schedulability gate to cleanup. Expired or revoked work can still finish
under its original frozen intent. A canceled storage wait keeps that same
owner and local once-only settlement follows durable commit. Calling the generic
trusted finisher remains an explicit host assertion. The separate joined-task
completion path described above accepts only its actual original result.

Admission closure persists even when unresolved calls refuse the
known terminal. That refusal keeps the full local root and queues no invented
result. The existing terminal8 transaction freezes original state/history/body/
link atomically; unknown measurements use the original parent's charge and raw
known overrun stays unclamped. NUL encoding retains replacement positions.

Only after the bound receipt is durable does this same owner settle its original
local root once. Retry preserves clock/id/outcome/time. A canceled future keeps
its intent or stored receipt; local mutation and the once flag have no suspension
between them. Duplicate finish returns the committed record without subtracting
another hold. A copied finalization object is no local-settlement permission;
unfinished drop releases nothing. Delivery remains the existing journaled8 path.

Three focused Node/SQLite/local/HTTP-stub controls pass late write rollback before
release, exact retry, unrelated-hold protection, unresolved then synthetic late
unused proof, input/snapshot refusal and original counted8/NUL publication. No
actual model/provider/VM/PG/central issuer or restart qualification is claimed.
The original uncertainty/late-proof path follows below. Actual process recovery
and final-source native work remain before aggregate host-turn/live completion. Details:
`docs/decisions/2026-10-26_original-known-terminal-finisher.md`.

R0937 also exercises the original finisher after an actual selected native
VM/source/Call exchange and physical source/guest/VM/TLS cleanup. Its assigned
synthetic host goal is narrow: the independently observed owned TLS sink must
accept exactly one original canonical POST with the expected body, credentials
and TLS policy. The trusted test host verifies that goal; guest console text and
lifecycle observations do not choose an outcome. Actual original inner Completed
facts supply1/1/1 usage. One durable terminal/event precedes once-only original
local settlement. This is fixture-goal qualification, not a generic agent-goal
validator, real-provider/model evidence or adapter opt-in.

### Original outer uncertainty and late proof

When outer work or cleanup cannot be vouched for, retain the original turn:

```rust,ignore
let mut uncertain = active.prepare_uncertainty(observed_uncertainty_reason)?;
uncertain.record().await?;
// Keep this original owner while trusted work/cleanup proof is outstanding.
let mut finishing = uncertain.prepare_resolution(HostTurnOutcome::Completed {
    content: independently_proven_outer_result,
})?;
finishing.finish().await?;
```

`UncertainHostTurn` consumes the exact active owner. Its private reason and time
freeze once; empty reasons or more than256KiB return active custody before I/O.
It exposes no new-call method, final elapsed measurement, usage selector or local
ledger. Recording first persists original-bound admission closure, then records
canonical `outcome_unknown` in a separate bound transaction. Failure leaves the
same owner retryable and the original root held. A failed marker transaction
rolls back state/history; admission remains closed. Repeating the marker retains
first evidence/time/history, including uncertainty already recorded by recovery.
An already known or reconciled terminal cannot regress to unknown.

Uncertainty queues no result event and releases no charge. A timeout, lost
completion or pending cleanup never becomes a `WorkFailed` report, zero usage or
an estimated final wall measurement. Drop retains the full local root. Existing
journal recovery classifies an unresolved dispatched attempt as ambiguous; it
cannot reconstruct original process custody or a local-settlement owner. The
ordinary SDK worker continues to leave host-scoped operations to their host
lifecycle, without an automatic fallback dispatch. Actual process-restart and
operator adjudication qualification remain separate from a journal reopen.

Only the same recorded uncertain owner can prepare a later known resolution.
The trusted host must first observe the outer result and finished cleanup;
this API does not authenticate provider proof. Invalid resolution preserves
uncertain custody. The original private clock keeps running until that known
cut, and the existing finisher still requires canonical resolved inner calls.
Independent unknown token dimensions stay null and use original parent maxima
for conservative charge. The original root settles once only after its bound
known terminal is durable. No new admission or duplicate-risk permission is
created by a late proof.

Focused controls use actual Node/SQLite/local custody with synthetic proof input:
marker rollback/retry, no invented report/refund, unresolved then late known
proof, input/snapshot/terminal refusal, and independent journal reopen preserving
first unknown evidence. They do not qualify actual model/worker cleanup, central
issuer, a killed process or a restart ledger reconstruction. Details:
`docs/decisions/2026-10-26_original-outer-uncertainty-and-late-proof.md`.

The selected native late-proof arm now passes too. After actual source/VM cleanup,
it records unknown before consuming the independent TLS goal observation. The
full root stays held with no terminal/event; repeat recording preserves first
evidence/time, and the original clock includes the wait. Only after trusted host
validation does that same owner prepare a known resolution. An injected terminal
storage fault retains the full hold and first evidence/time; exact frozen retry
commits once and duplicate finish makes no second local deduction. Wrong body,
unconsumed sink and failed authorization refuse the independent goal check.

With qualified repository-relative guest artifacts selected in
`REASONBRAID_NATIVE_GUEST_ARTIFACTS`, run the focused native controls with:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery \
  guest_native::outer:: -- --include-ignored --nocapture --test-threads=1
```

R0938 now qualifies the actual unknown-inner negative too. Cancellation after a
held POST consumes original source/guest/QEMU/TLS, then records the inner call
as Unknown. A trusted host local-stop known intent still refuses twice on the
same original finisher because calls remain unresolved. First evidence, time,
history and frozen clock remain unchanged, with no terminal/event or local
settlement; the full original reservation stays held through owner drop. Calls
and token measurements stay null. Accounting readback supplies no late proof,
usage or refund, and no synthetic Completed fact is inserted.

These controls close selected original outer fixture proof. Other-host,
central/restart/broad/full/API/remote verification remains pending. R0937–R0938's
commands, native receipts and labeled storage-fault limits live in
`docs/tasks/PEER-COLLAB.md`.

### Record guest uncertainty while original process loans remain

The consuming `UncertainHostTurn` path requires the original active owner to be
movable. During pending-call or producer cleanup, the guest worker still holds
that owner and those actual loans must remain alive. Record uncertainty through
the original borrowed worker instead:

```rust,ignore
let recorder = worker.prepare_uncertainty("producer cleanup remains unresolved".into())?;
recorder.record().await?;
// Retain the actual worker, pending call and producer/cleanup owners.
// If this recorder is dropped, worker.uncertainty() reborrows its first intent.
```

Preparation freezes the worker's first bounded nonempty reason/time and requests
guest cancellation. Another preparation cannot replace them; reborrowing accepts
no data. `record()` closes actual bound admission, then records canonical unknown
using the same original Root and intent. It starts no work and releases no local
charge. Failure/cancellation preserves the frozen intent; `recorded()` reports a
consumed durable result, not cleanup or a known outcome.

The view exposes no producer close, child wait, new call, elapsed/usage estimate,
report, refund or redelivery. Keep every actual process/call owner until its own
cleanup and resolution finish. Drop the recorder before consuming guest finish;
the original active owner can then use the existing owned uncertainty and late
trusted-proof path. Its first canonical evidence/time/history remain intact.
The new route shares that path's original bound transactions, with no snapshot
constructor or second local-settlement owner. Two selected actual Node controls
pass original loan/reborrow/concurrent replay, unchanged conservative state,
reaped-child continuity and the shared rollback/late synthetic proof path. They
do not qualify an actual positive source/VM/provider or process restart. Details:
`docs/decisions/2026-10-27_original-guest-uncertainty-with-process-loans.md`.

### One original Node worker through fixture completion and settlement

One explicitly selected native control now drives the whole original positive
path on the calibrated macOS arm64 profile. An actual Node allowance and fresh
durable marker precede the fixed worker's single TLS1.3 POST to an owned fixture.
The server independently observes exact path/Host/body/Content-Type and the
synthetic Bearer credential, with no credential in the body. The fixed synthetic
SSE carries input1/output1; this is not usage from a real model.

The original private channel delivers completion after protected input cleanup.
The Node reaps its exact direct child and resolves the original stopped call to
Completed before any outer settlement. Only a separately observed known outer
outcome enters the original finisher. Terminal8 persists before the original
local root settles once; duplicate finish keeps its charge. The exact saved event
then reaches the owned control-plane stub as version8. Helper EOF/reaping and
server/handler thread cleanup are consumed, with one POST and no handler errors.

The selected test uses existing public TLS material/server helpers and installed
public tool interfaces. It runs no old diagnostic publisher and relabels no old
receipt. Private material remains in the repository fixture; its existing owner
removes a successful fixture and retains a failed one. Synthetic credential data
never enters command arguments, environment or reported request facts.

This qualifies the original positive fixture chain. It does not qualify an
external provider/model/key, VM, actual central issuer/PG, process restart,
unknown cleanup/fault matrix, hard input-token or process-tree caps, or live
activation. Original post-grant cancellation/unknown is observed below; other
native work remains before those claims, with full CI in the later batch. Details:
`docs/decisions/2026-10-26_original-fixed-tls-completion-through-terminal.md`.

### Original cancellation after an actual POST

The native fixture also has a held-response mode. Its server independently
observes the actual TLS1.3 POST before the test closes the original worker
channel. The response stays withheld until that direct worker has been reaped;
only then does helper EOF release it. The control requires held/released and no
hold timeout, so a response timeout cannot stand in for the tested ordering.
The existing one-second fixture bound is unchanged. Failure cleanup also releases
the response and consumes the owned helper and server threads.

With no original completion frame, the stopped call resolves OutcomeUnknown,
never Unused or invented usage. The same original outer owner records admission
closure and outcome_unknown, retains the full parent root, and queues no terminal
or failure result. Recovery remains ambiguous with no safe redelivery; dropping
uncertain custody refunds nothing. The actual server sees exactly one synthetic
request and no credential in its body. Both this cancellation mode and the
changed helper's positive mode pass in one focused native command.

This observes original direct-worker cleanup and fixture/server consumption.
It does not establish independent descendant reaping, process-tree accounting,
real-provider/central-issuer/PG behavior, killed-process/restart recovery, the
broader cap/permission fault matrix, full CI or live activation. Details:
`docs/decisions/2026-10-26_original-post-grant-cancellation-keeps-unknown.md`.

### Scope of the synthetic integration gate

The positive and cancellation controls above meet the local synthetic transport/
host accounting integration bar. They observe the original producer, protected
completion, accounting/local settlement or retained unknown charge, and consumed
direct-worker/helper/server cleanup. The saved final-source receipts close this
scoped gate without repeating an unchanged native bank.

Private guest-launcher foundation implementation proceeds from those contracts.
Real-provider/model, actual central issuer/PG, independent process-tree and
restart recovery, cap/input/permission/fault qualification, full CI and live opt-in
retain their separate gates. No default route or macro qualification changes.
Details: `docs/decisions/2026-10-26_scoped-synthetic-transport-accounting-gate.md`.

### Original Node guest-turn control custody

An active Node turn can consume its original owner into `GuestTurnControl`:

```rust,ignore
let control = active.prepare_guest_control()?;
let pending = control.turn().reserve_call(per_call_limits).await?;
```

This binds the original active scope/parent/local clock to an anonymous endpoint
pair. It is nonclone/nonserialized and has no constructor from copied scope data,
receipt or arbitrary descriptors. Allocation failure returns original active
custody. Read-only original views support existing fresh per-call checks; copied
view data grants no authority. Endpoints remain private until fixed worker
preparation can own them.

Creating the pair starts no process/VM/provider, adds no hold or dispatch fact,
and authenticates no worker. It renews no admission deadline. Drop closes the
streams and retains conservative root charge; recovery remains unknown rather
than safe to redeliver. The focused private-socket and actual Node/SQLite/local
controls pass original binding, CLOEXEC/EOF, no extra debit/event, and retained
root. Fixed source/config and protected bootstrap readiness are described below;
fixed Node child custody is described below; broker wiring remains separate.
These controls qualify no
live route or actual central issuer. Details:
`docs/decisions/2026-10-26_original-guest-turn-control-custody.md`.

### Fixed operator guest configuration data

`HostGuestConfig` represents fixed guest preparation data:

```rust,ignore
let config = HostGuestConfig::new(
    operator_runtime_profile,
    qualified_artifact_directory,
    operator_owned_host_control_port,
    15_000,
)?;
```

It holds canonical bounded repository-relative runtime-profile/artifact paths,
a nonzero host-control port and the existing private preparation lifetime of
1–30,000 milliseconds. Paths must differ. The shared path validator keeps the
same limits and component rules as fixed fixture preparation. Fields are private
with read-only getters; configuration can be cloned as data, and its Debug
representation exposes no values.

Construction opens no files and grants no original identity, source, worker,
VM or budget permission. Protected source/session and fresh original admission
must still bind this data. The data type passes format/syntax and package type checks. Runtime parser/
binding qualification remains with bootstrap/source and native work.
The strict library, held source and protected bootstrap readiness are described
below. Fixed Node child custody is also described below; broker/native
qualification remains separate, and no
default route is added. Details:
`docs/decisions/2026-10-26_fixed-operator-guest-configuration-data.md`.

### Host-selected guest call policy

The host can describe one synthetic provider call separately from VM preparation:

```rust,ignore
let maximum = HostBudgetLimits::new(
    BudgetDimensions {
        calls: Some(1),
        input_tokens: Some(4096),
        output_tokens: Some(2048),
        wall_clock_seconds: Some(15),
    },
    2 * 1024 * 1024,
    16 * 1024,
)?;
let policy = HostGuestCallPolicy::new(
    "target/private/provider.json",
    operator_owned_fixture_port,
    maximum,
    15_000,
)?;
```

The provider profile is distinct from the guest runtime profile. Its canonical
repository-relative path selects protected operator configuration later. The
port is for the existing local synthetic TLS fixture; no external provider route
is enabled. One call and positive finite input/output token, wall, request-byte
and response-byte maxima are required. The preparation lifetime is 1–30,000ms
and cannot exceed the call wall maximum.

The policy has private fields, read-only getters, a value-free Debug view and
can be cloned as data. Construction opens no file/key, starts no process, and
accepts no guest-selected endpoint/model/credential, scope/call identity, arbitrary
FD or result. A policy neither reserves a hold nor proves that staged input fits
its maxima. Original request custody, fresh Node reservation/Dispatch, protected
producer completion and retained uncertainty still bind it at their respective
boundaries. Existing preparation protocol1 remains unchanged. Package type
validation is recorded with the owning leaf; runtime/native broker qualification
remains separate. Details:
`docs/decisions/2026-10-26_host-selected-guest-call-policy-data.md`.

### Explicit broker preparation data

The original Rust preparation can encode a separate broker configuration:

```rust,ignore
let frame = prepared.broker_preparation_frame(
    &policy,
    "target/private/certificate.pem",
)?;
```

This is a four-byte length followed by 1–4096 bytes of protocol2 JSON, kind
`prepare_guest_broker`. It carries the original scope and existing guest fields
(`runtime_profile`, `artifacts`, `port`, `lifetime_ms`), plus an exact `provider`
object with `profile`, `certificate`, `port`, `lifetime_ms` and `maximum`.
The maximum has exactly `calls`, `input_tokens`, `output_tokens`,
`wall_clock_seconds`, `request_bytes`, and `response_bytes`.

Provider paths and caps come from host policy; the fixture certificate is a
canonical operator path distinct from the provider profile. One call and positive
finite dimensions through the exact signed 64-bit range are required. Provider
preparation lifetime fits both the call wall maximum and guest preparation
lifetime. These are configured durations, not a renewed clock. Rust checks its
original preparation before and after encoding. The strict Python data parser
reuses existing guest configuration validation and returns nested immutable
labels with value-free representations.

Three focused Python controls and one original Node preparation control pass,
including an actual Rust-frame-to-isolated-Python decode, exact decoder-child
reaping, legacy rejection, unchanged protocol1 frame and retained original root
custody. Construction/decoding opens no provider profile, certificate or key and
starts no VM/provider. The default launcher still sends protocol1, whose worker
rejects this new message; the separately selected broker launch below uses the
fixed protocol2 entrypoint. There is no implicit opt-in or execution grant.
Original Node per-call gates and native qualification remain separate.
Details: `docs/decisions/2026-10-26_explicit-versioned-guest-broker-preparation-data.md`.

### Original protected broker inputs

The host can prepare original broker inputs from a validated protocol2 payload:

```python
with GuestBrokerInputs(payload, deadline=original_cut,
                       cancel=original_parent_cancel) as prepared:
    prepared.check_preparation()
```

This owns a protected operator provider profile, original private fixture
certificate, original guest session and its single request reader. Configuration
validation and the original finite cut/cancellation precede input opens. The cut
cannot exceed the configured guest lifetime. This foundation accepts only the
existing synthetic fixture endpoint. The certificate has a bounded PEM-header
check and held original file/name/content identity; this is no TLS trust or
certificate qualification by itself. No credential is read and no public runtime
query, broker thread, VM or provider starts.

Guest/session/reader cleanup occurs before outer provider/certificate closure.
Context exit forwards the original exception so existing Images can consume a
pending exact child while all scopes remain held. Constructor failure drains
also scopes registered after a close callback; earlier close callbacks are not
retried. The owner is read-only, noncopyable and nonserializable, with a private
representation. Returned profile/certificate/session/reader views borrow it;
the owning turn must join any future broker threads before closure.

`check()` inspects original metadata even after expiry/cancellation;
`check_preparation()` also enforces the original work cut/cancel. Guest metadata
inspection holds the original session state lock, because session execution can
close independently of the outer broker. Broker and session locks are acquired
separately, and the outer closed state is checked again afterward. A controlled
concurrent-close test reproduced premature FD release before this fix and now
passes with original descriptors held until inspection finishes; both threads
are joined. Details:
`docs/decisions/2026-10-27_original-session-lock-protects-broker-metadata.md`.
The FIFO uses
the existing 2MiB raw frame cap. Host request-byte maxima apply to canonical POST
bytes after staging: the routing envelope and canonical body have different
lengths. Reading bytes alone creates no staged call, hold or spending authority.

Five focused controls pass actual small protected files/FIFOs with synthetic
runtime/artifact pins and an injected pending child/reaper: missing key/no query,
source/expiry/cancel refusal, close ordering and constructor callback cleanup.
No actual VM, provider, Node dispatch or native qualification follows. The default
worker still accepts only preparation protocol1; explicit broker startup is
described below, while original per-call binding remains separate work.
Details: `docs/decisions/2026-10-26_original-protected-guest-broker-inputs.md`.

### Original broker readiness and parent cancellation

The internal protocol2 preparation library owns one anonymous control channel:

```python
reason = run_preparation(original_anonymous_channel)
```

It reads one bounded length-prefixed broker offer under an absolute cut no more
than five seconds away. The configured worker lifetime starts before the first
read, so waiting for a frame cannot renew preparation time. Protected
`GuestBrokerInputs` receives that original cut and the sole parent's cancellation.
After original source/work checks, the library sends exactly protocol2,
`guest_broker_ready`, and its scope label, under the original readiness cut.
Readiness labels grant no source authentication, VM execution or spending.

The existing parent watcher remains unarmed: EOF, work expiry or any extra input
cancels preparation. It stays alive through original input cleanup, then is
joined before the channel closes. The preparation flow starts no VM, provider or staged
call. Its explicit fixed isolated broker entrypoint is described below; the
protocol1 default remains separate. Execution grant and actual serial call/reply
integration remain separately owned work.

Five focused controls pass actual anonymous sockets, small protected inputs and
joined caller/watcher threads with synthetic runtime/artifact pins: ready then
EOF/extra input, expiry, parent loss during blocked preparation, malformed/
partial/oversized frames before input creation and no lifetime renewal. No
actual VM/provider/Node/native qualification follows. Details:
`docs/decisions/2026-10-26_original-broker-readiness-and-parent-cancellation.md`.

### Explicit fixed Node broker startup

Broker startup requires an explicit fixed-source selection and host policy:

```rust,ignore
let sources = guest_config.prepare_broker_sources()?;
let prepared = active.prepare_guest_control()?.prepare_guest_worker(sources)?;
let mut worker = prepared.launch_broker(
    policy,
    "target/private/certificate.pem".to_string(),
    original_startup_cut,
).await?;
let ready = worker.receive_ready()?;
let stopped = worker.finish()?;
let original_turn = stopped.into_turn();
```

`prepare_sources()` and `launch()` retain the protocol1 default. Selecting the
broker source requires `launch_broker`; either cross-family combination refuses
before starting a child. Sources hold and recheck the fixed entrypoint, with no
arbitrary script or imported-code authentication. Policy/certificate labels are
validated before spawn. Fresh original Node startup admission is checked at
launch; earlier preflight creates no stored permission.

Before spawn the Node owner claims one private work cut using the shorter of the
configured guest lifetime and the original active turn's remaining root wall.
The host timestamp is captured before reading original elapsed time, so that
measurement adds no available time. Startup I/O uses the earlier of this work cut
and the original readiness cut; neither reading a frame nor inspecting inputs
renews it. Repeated clock start, expired/zero time and invalid bounds refuse.
A focused invariant control qualifies these cuts and library type integration;
it starts no child and supplies no admission or VM/spending proof. Details:
`docs/decisions/2026-10-27_original-contained-guest-control-clock.md`.

The broker child uses the existing isolated Python flags, anonymous original
stdin endpoint, protected repository-local environment and direct-child custody.
It receives one protocol2 preparation frame. Readiness is received once under
the original startup cut and must contain exactly protocol2,
`kind: guest_broker_ready`, and the original scope. The separately callable
`parse_broker_readiness` inspects those labels only; it receives no channel and
proves no sender origin. No readiness label grants execution or budget.

A startup/read failure shuts down original control while retaining its endpoint
and original owner, including any started child. Exclusive `finish()` closes the
endpoint and consumes that exact direct child before returning the original turn. Direct cleanup supplies
no descendant-cleanup, usage, task-outcome or refund proof. The standalone broker
entrypoint remains preparation-only. The separate source-broker entrypoint uses
the explicit original execution flow below; readiness alone starts no VM or
provider. Actual protected positive Node/VM qualification remains separate.

The R0851 selected original Node control covered six cases, including actual
broker and legacy missing-input child refusal, both source-family mismatches,
fresh scope closure and invalid certificate path. Its six Python controls cover actual CLI
flags/socket/family refusal and original preparation lifetimes. Every child and
reader is consumed; root custody remains conservative. These controls qualify
the startup refusal boundary, not positive protected readiness or VM execution.
Validation and scope: `docs/decisions/2026-10-27_explicit-fixed-node-broker-startup.md`.

### Control while original provider calls borrow the turn

Readiness, call reception and notice publication use shared worker references.
They remain usable while an original `PendingHostCall` borrows that worker's
actual turn. Cancellation can also be requested without discarding that call:

```rust,ignore
let call = worker.turn().reserve_call(maximum).await?;
worker.cancel_guest();
// Keep `call` through its actual completion/reconciliation. Cancellation settles nothing.
```

Atomic attempt flags preserve one operation attempt; readiness/call/notice values
are stored once and exposed as immutable data. Shared I/O borrows the original
endpoint without duplicating it. `cancel_guest()` marks control closed and
requests socket shutdown, retaining the descriptor and all original ownership.
A blocked read can wake while its descriptor remains held. Final physical close,
direct child wait and return of the original turn require exclusive `finish()`
after outstanding original loans end. No cancellation/readiness/notice message
proves producer cleanup, usage or budget release.

A selected actual Node control reproduces the old compile-time borrowing conflict
and now retains the original pending call through readiness/refusal/cancellation
and exact child cleanup. The affected stream controls cover shared shutdown and
bounded frame reads/writes. Positive concurrent provider/VM integration remains
separate. Details: `docs/decisions/2026-10-27_guest-control-under-original-turn-loans.md`.

### Protected source cleanup after close errors

Protected `HeldBytes` and `Directory` wrappers relinquish their stored descriptor
before attempting native close. A close error still propagates, but repeated
explicit/context cleanup cannot retry that integer and close an unrelated file
that reused it. The wrapper's consumed marker is not proof of native cleanup and
supplies no usage or budget-release fact. A focused real private-file/descriptor-
reuse control reproduced the defect in both wrappers and now passes unchanged.
Details: `docs/decisions/2026-10-27_claim-source-descriptors-before-ambiguous-close.md`.

The same rule covers credential leases/stdin, pinned assets, prepared sources
and held executables. Credential pipe construction also consumes its writer
before closing, so failure cleanup cannot retry a released number. VM image
cleanup drains both disk descriptors and its source stack after any close error;
a single failure is preserved directly, and multiple failures are grouped with
the original exceptions. Pending child cleanup still precedes source release.
The named-owner/pipe controls and existing pending-image bank pass; these small
resource controls qualify no actual runtime/VM. Details:
`docs/decisions/2026-10-27_dependent-source-close-custody-and-error-draining.md`.

Exact opened-input handoff remains in progress. The selected native runtime can
receive an inheritable source handle even when the sender's handle is marked
noninheritable. The owned plan adopts handles before producer threads/exec and
keeps descriptor receipt outside the multithreaded Node process. That plan alone
supplies no creator or provider authority; current fixed bridge/producer wiring
and its qualification are described below. Plan and qualification limits:
`docs/decisions/2026-10-27_original-opened-input-capsule-plan.md`.

### Startup-only opened-input capsule receipt

The host-side library now receives eight fixed source handles over a dedicated
anonymous bridge: call work directory, canonical request body, copied CA,
provider profile, profile folder, credential folder, attempts folder and repository
root. It transfers no credential key. The frame contains bounded scope/sequence
and source-version metadata; material bytes and native descriptor numbers stay
out of it. Guarded publication and actual protected producer-input comparison are
implemented below. The fixed Node bridge and worker entrypoints are also wired
below, with independent origin and admission requirements.

The receiver must run in the main Python thread before watcher threads, runtime
queries or exec. It claims one receive attempt, with all reads sharing one cut
contained by the caller's deadline and five seconds. Received handles become
noninheritable before leaving adoption. Actual source type, owner, permissions,
ACL, read-only state, same volume and file-version pins must match; mutable
directory timestamps are allowed. Missing, extra, truncated, misplaced or foreign
rights and malformed frames refuse while draining every received handle.

For a trusted fixed startup caller that already holds its dedicated bridge:

```python
receiver = GuestInputReceiver(bridge, deadline=original_deadline)
capsule = receiver.receive()
try:
    capsule.check()  # source metadata only; call match_inputs for actual binding
    # Retain capsule through the actual consumer's cleanup.
finally:
    capsule.close()
```

The legacy `receive()` bridge is borrowed and shut down in both directions after
the attempt; its caller owns physical close and must detach a socket wrapper
borrowed from stdio. Explicit response-capable adoption is described below. The capsule owns the
received source leases and claims every descriptor before draining close errors.
One failure propagates unchanged; multiple failures retain their original objects
in a group. Repeated close cannot close an unrelated handle reusing a released
number. Neither a received capsule nor matching labels establish sender origin,
Node admission, Dispatch, provider permission, usage or cleanup.

Six focused real socket/file controls pass on the selected macOS runtime,
including initially inheritable received rights, refusal cleanup, source-version
change, short expiry and injected close/interruption failures. The fixed source
worker now invokes this receiver before threads; original Node bridge and fixed
producer launch are implemented below. The selected original Node/VM/source/TLS
fixture is exercised below; real-provider and complete native qualification
remain pending. Details and limits:
`docs/decisions/2026-10-27_startup-only-opened-input-capsule-receiver.md`.

### Own every descriptor installed during startup receipt

On the selected macOS/Python runtime, ancillary truncation can hide installed
handles. The original receiver rejected an excess-rights message and closed the
reported handles while an unreported inheritable tail stayed alive. A native
control reproduced one leftover from nine transferred rights and56 from64,
in both adoption modes. Refusal alone did not establish cleanup.

Source receipt now uses a private descriptor window around each actual native
receive. This is restricted to the original quiescent startup: the main Python
thread, no other Python thread, blockable signals masked, before any runtime,
watcher, exec or other descriptor-mutating actor. The fixed entry guard and
retained original owners provide the supported prelude. An arbitrary caller's
thread count alone supplies no origin or proof of native quiescence.

The window opens the kernel descriptor directory and a spare before receiving.
It records live descriptors, performs the receive, then frees only its own spare
before inspecting the held directory again. That leaves room for the listing's
transient duplicate even when incoming rights fill the table. Every newly
installed descriptor is claimed before any is marked noninheritable, including
when the receive raises before returning its ancillary result.

Reported rights must agree exactly with that owned set, without repetitions.
A hidden, missing, foreign or truncated result refuses. A reported integer never
authorizes closing an unowned descriptor. On success, the reported sequence
preserves source-role order; numeric descriptor order does not assign roles.
Refusal drains all claimed imports. Primary, marking and auxiliary-close errors
remain available; an unavailable inventory or uncertain cleanup produces no
usable capsule or readiness. Original process finish remains necessary.

The independent control enumerates its own bounded table using fstat rather
than the receiver's directory census. Valid adoption retains eight
noninheritable handles and closes them explicitly. Excess, truncated, later and
actual table-filling messages leave zero handles after refusal. The table-filling
case reaches64/64 descriptors, and a controlled error after the real syscall
retains its cause while leaving zero imports. Originals remain held and unchanged.
The limits belong only to the test process; production limits are unchanged.

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py \
  --run test_harness_guest_input_capsule_native.py
```

The existing original Node/VM/Call/source/TLS positive also passes with this
receiver, preserving exact roles, response, completion, direct waits and the full
outer charge. These are selected macOS/arm64 synthetic results. This window is
not a concurrent descriptor-closing sweep and must not be reused on active
control channels with parent/VM threads. Their qualification remains separate;
no real-provider, outer settlement or trusted opt-in follows. The quiescence
boundary is recorded in
`docs/decisions/2026-10-27_startup-source-receive-owns-the-native-fd-delta.md`;
actual checks and limitations are owned by `docs/tasks/PEER-COLLAB.md`, R0900.

### Explicit response-capable input adoption

A fixed startup caller can explicitly retain the original bridge's write
direction for a later protected response:

```python
receiver = GuestInputReceiver(bridge, deadline=original_deadline)
capsule = receiver.receive_for_response()
try:
    capsule.check()
    # Original protected producer and response publication are separate steps.
finally:
    capsule.close()
# The caller also owns physical bridge closure.
```

This shares the same once flag, main-thread startup requirement, original cut,
rights validation and failure drain as `receive()`. Successful explicit adoption
shuts only the read direction and privately retains the exact returned capsule.
It supplies no response body, sender, Node origin or provider permission. Calling
either receive method again refuses without reset. The standalone socket
candidate uses this explicit mode. The fixed pipe producer uses `receive()` and
stops both source-socket directions; its response uses the separate pipe. The fixed
source broker composes the explicit original grant and VM coordinator below.

If final half-shutdown fails or is interrupted, adoption fails and every actual
received descriptor is drained before the error returns. Partial capsule custody
is cleared and full bridge shutdown is attempted. The original error and any
cleanup errors remain available; ambiguous descriptor close is never retried.

Eight focused native controls pass. All sixteen existing refusal cases run in
both modes; successful return, read-half closure, write-direction availability,
exact capsule custody, mixed-method repeats and injected final-shutdown failures
are covered with actual descriptors. Controlled reply bytes are only a transport
check; no protected provider response, Node/key/runtime/VM is qualified. Details:
`docs/decisions/2026-10-27_response-capable-original-source-adoption.md`.

### Original protected source response publication

The fixed source producer now prepares one response owner from its exact original
receiver, live bound producer Session, original completed result and typed pipe
writer supplied by its fixed main:

```python
response = receiver.prepare_response(session, result, pipe=reply_writer)
# The fixed owner finishes Session and adopted-capsule cleanup first.
response.send()  # original held pipe, no caller bytes/FD/deadline
```

The factory requires the actual received capsule bound to the Session, its
consumed original Call and completed response for its exact validated request.
It rechecks protected inputs and the original held writer. The returned owner
keeps bounded immutable bytes and the original Event/cut/receiver; it retains no
Session, key lease or stream. There is no public constructor, copy or serializer.
The fixed entrypoint receives sources before threads, prepares this owner before
cleanup, then sends only after Session and capsule cleanup. Original parent
watching continues through both publications. A standalone send supplies no
cleanup proof; the fixed caller owns that lifecycle.

The reply pipe carries a four-byte bounded metadata length, this strict object,
then the specified number of admitted SSE bytes. EOF follows all writers closing:

```json
{"protocol":2,"kind":"guest_source_response","scope_id":"original-scope","sequence":1,"response_bytes":512}
```

Metadata is limited to 1–4096 bytes; response body stays within the existing
one-megabyte bound. The extent here is illustrative, and the actual sender derives
it from the original bytes. It carries no usage, new lifetime or outer outcome.
Matching labels alone authenticate no creator. Native receipt qualification
below disqualifies the candidate socket route for the running broker. The fixed
route now uses the original Node-created pipe. The bounded original-Call receipt
is available below; original exchange and VM coordination are now wired below.
Each send claims
once, uses original Event/time with at most five seconds
for I/O and checks the held writer. The owned duplicate closes once; original
stdio2 stays physically held until process exit. Failure cannot retry or close
an unrelated number. The explicit socket library candidate stays separate.

The separate Node completion frame still carries sanitized counts only. If
response sending fails, the fixed producer still attempts that count frame. One
failure preserves its original object; two preserve both in order. Neither send
proves peer consumption, known usage, VM completion or a completed goal.

A native failure exposed a macOS detail: after read-half shutdown, `SHUT_RDWR`
returned “not connected” without ending the write direction. The repaired stop
attempts each direction separately, retaining interruption causes and all rights
drains. Six publisher, eight affected receiver and eight fixed-source controls
pass, including actual post-cleanup body transport, count/error separation,
descriptor replacement and six reaped CLI startup/refusal children. Runtime,
issuer and engine evidence for these library controls is simulated. The native
Node/VM/source/TLS fixture below supplies its own separate synthetic evidence.
Details and first failed receipts:
`docs/decisions/2026-10-27_original-protected-source-response-publication.md`.

### Reply transport qualification before broker wiring

Before the original reply-pipe reader was wired, a native probe found that ordinary
socket reads and `recvmsg` with no ancillary space can silently install unexpected
inheritable descriptors on this selected macOS/Python runtime. Sending two actual
controlled descriptors produced no new descriptors before receiving; receiving
installed two, even when the returned data exposed no ancillary handles or flags.
An isolated repeat confirmed the result. This rules out using zero ancillary
space as a no-rights guarantee in a broker with parent/VM threads.

The tracked observer is:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_guest_reply_fd_transfer.py
```

It uses a fresh isolated bounded child, compares actual owned descriptor identities
and inheritability, drains received duplicates and consumes the child. It reports
the selected runtime's observations. Exit0 means the probe ran successfully;
it does not mean socket receipt is safe. One focused native probe control passes,
including a pipe control that reads the byte without importing descriptors.
No Linux, Node/provider or VM qualification follows from these observations.

The owned repair is a dedicated anonymous response pipe created by the original
Node before broker startup. Bootstrap uses0 before active control moves to its
two imported pipes; startup-only input rights use1 and the fixed reply role uses2. Allocation, actual original
endpoint transfer, typed main binding and source publication are implemented;
bounded original Call receipt is now available as a library operation below.
The native original exchange below separately qualifies the selected response/
VM coordination. No arbitrary caller FD,
new lifetime or copied label grants permission. The existing socket publisher
remains a controlled-peer library candidate, with no running broker integration;
the actual fixed route uses the pipe. Startup source-rights adoption remains before threads.
The source-family boundary reconciliation below covers this descriptor finding;
remaining native faults and outer proof still precede trusted adapter opt-in. Evidence, limits and repair owners:
`docs/decisions/2026-10-27_reply-rights-native-probe-and-original-pipe-plan.md`.

### Original response pipe allocated before startup

The original Node now creates an anonymous response pipe with its source bridge
before fresh startup admission or broker spawn. Both actual ends stay privately
owned until their original fixed-role transfer below. Allocation accepts no caller descriptor, command or
replacement deadline and creates no child, readiness, provider grant or budget
fact. Existing original guest cleanup retains the bridge through direct-child
cleanup and the end of its borrowed process/call ownership.

The typed read/write ends are set nonblocking, then checked for close-on-exec,
correct read-only/write-only role and FIFO file type. Source-bridge inspection
also checks those original pipe ends. These are local object/flag checks, with no
peer-liveness or permission inferred from labels. Partial allocation refuses
before startup and drops its local owned descriptors.

Two focused native source-bridge controls pass: source-socket once/custody/EOF
and pipe flags/roles, wrong-flag refusal, empty nonblocking read, actual byte
transport and writer-drop EOF. No Node readiness, key/provider/runtime/VM child
or concurrent-spawn inheritance is qualified. Original fixed-role transfer and
Python binding, bounded receipt and explicit source-broker execution are
implemented below. Details:
`docs/decisions/2026-10-27_original-node-response-pipe-allocation.md`.

### Original guest launch builder retained through errors

The guest launcher now installs its actual `Command` in the original worker
before moving any control/source stdio. Setup or spawn failure keeps that builder
and its moved descriptors with the existing error owner. No caller command,
replacement FD or new deadline is accepted. Fixed program/source checks, original
time and fresh Node startup admission remain the same.

The existing fixture spawn helper is reused internally: it installs the actual
child before dropping the parent builder's copies of its stdio. On error those
copies remain held. Exclusive cleanup closes control, reaps only the original
direct child, then drops any failed builder before bridge teardown. Lost wait
ownership still cannot retry. A retained builder or error grants no new launch,
refund, usage or completed outcome.

A focused native missing-program control proves actual socket/pipe descriptor
retention until explicit cleanup; the selected two-case actual Node control
passes and reaps both children. A test-only stdio conversion error was corrected
before the passing checks. No provider/key/runtime/VM or inheritance qualification
follows. Actual pipe transfer is now composed with matching Python roles below;
the source entrypoint's explicit grant/VM composition is described below. Details:
`docs/decisions/2026-10-27_retained-original-guest-launch-builder.md`.

### Typed fixed-stdio pipe owners before wiring

The Python foundation now exposes `GuestReplyReader.from_stdio()` and
`GuestReplyWriter.from_stdio()` for a fixed main caller before threads. Neither
accepts a descriptor, path, command or role label. Both bind only stdio slot2,
requiring an actual current-user FIFO and the exact access role. Constructors,
copy, serialization, subclassing and mutation are refused; one slot attempt is
claimed before checks and cannot reset after refusal or close.

The owner keeps a noninheritable/nonblocking duplicate and leaves physical slot2
with stdio. Blockable signals are masked until that duplicate is tracked and
checked, then the original mask is restored. Failures drain the owned duplicate
and preserve original adoption/restoration/cleanup causes. Local checks verify
actual pipe metadata, flags and role, not sender origin or work permission.
Closing claims the duplicate number before native close. An ambiguous close
retains its error and cannot retry a number now owned elsewhere. Original2 stays
usable; for a future writer, EOF still requires every writer copy to close,
including stdio at process exit.

Four focused controls across nine consumed isolated children pass with actual
pipe/socket descriptors, bytes, masks, wrong-role/thread refusal and injected
adoption/close errors. No Node/key/provider/runtime/VM is involved. These owners
are now bound before threads by the fixed mains. The source sender binds its
original Session Event/cut and publishes after protected cleanup; the broker
retains its reader but bounded body receipt is still pending. Pipe shape alone
supplies no Node creator, cleanup or spending authority.
Details: `docs/decisions/2026-10-27_typed-fixed-stdio-reply-pipe-owners.md`.

### Original fixed pipe roles connected

The original Node transfers actual paired endpoints into the matching fixed
entrypoints, retaining them through setup/spawn failure and direct-child cleanup:

| Slot | Fixed role | Direction and ownership |
| --- | --- | --- |
| 0 | Original Node control | Preparation, grant and sanitized completion metadata; separate from response body |
| 1 | Original source socket | Broker exports the eight input rights; source adopts before threads and ends this direction |
| 2 | Original anonymous reply pipe | Broker owns reader, source owns writer; typed binding before threads, no socket body reads |

The source writer follows the exact original pending/worker/offer ownership chain;
no caller FD, command, copied labels or replacement lifetime creates an endpoint.
Broker retains its borrowed typed reader through original input cleanup. Fixed
mains own only checked duplicates and leave physical stdio/wrapper ownership
intact. A read-only broker never writes diagnostics to its reply slot.

An isolated actual source control sends the exact admitted body after adopted
source cleanup through real stdio2, with length/hash checked and Node counts kept
separate. Native paired-transfer and selected actual Node controls pass; fixed CLI
alias/family/missing-profile controls use the real pipe roles. Those component
controls use simulated issuer/runtime/engine evidence. R0939 separately qualifies
the actual original Node/VM/Call/source/TLS response path and direct cleanup on
the supported profile. Its broker reader parses the bounded body then requires
EOF before returning; retained writer copies would block that receipt. Fresh
fixed-role controls preserve masks, original stdio ownership and ambiguous-close/
fd-reuse causes. EOF supplies no guest-consumption, usage or outer-result proof.
Successful serial-call integration and broader gates remain separate. The FIFO
writer, VM coordinator and explicit source-broker entrypoint are described below.
Details: `docs/decisions/2026-10-27_original-fixed-reply-pipe-role-transfer.md`.

### Bounded reply for the original Call

The original Call can now consume its held typed reply pipe once, after its
actual source leases have been fully published:

```python
reply = call.receive_response()   # no caller FD, bytes, labels or deadline
body = reply.body_for(call)      # only this exact original Call
```

The receiver checks the exact metadata fields, protocol, scope and sequence,
then reads the specified body extent and requires EOF. Metadata is bounded to
4096 bytes; body length is positive and bounded by both one megabyte and the
original host call's response limit. Duplicate JSON fields, booleans where an
integer is required, additional fields, partial frames and trailing bytes refuse.
The pipe read imports no socket ancillary rights.

Waiting for the first byte uses the original root deadline. That first byte
freezes one partial-message deadline at the earlier of the root deadline and
five seconds later, covering metadata, body and EOF together. The original
parent Event and protected Call inputs are checked throughout. Neither another
attempt nor a fresh Call wrapper resets the original reader's receipt slot.

On the one-call route, failure cancels that original Event and closes only the
owned reader duplicate; original stdio2, Call and outer input custody stay owned.
A serial Call borrows its root slot's reader: failure cancels work while retaining
that physical reader through VM cleanup, as repaired by R0971. Cleanup errors
preserve the original cause. A successful reply is immutable transport
data, with no public constructor, copy or serializer. Exact-Call data inspection
after closure renews no work permission; the later guest writer must check its
actual Session, Event and the same frozen response deadline again.

The source-publication flag means local full send, not peer adoption or Node
acceptance. A body plus EOF proves no token usage, producer cleanup, child reap,
VM outcome or completed goal. The retained exchange, FIFO writer, coordinator
and explicit source entrypoint compose this operation as described below.
Six focused controls use actual fixed-slot pipes, source-rights transfers and
original FIFO-derived Calls with controlled reply peers. Runtime/image inputs
are simulated; there is no actual Node admission, provider query/key, or VM
qualification. Evidence and ownership: `docs/tasks/PEER-COLLAB.md`, change record
for `REASONBRAID-REPAIR-0887`.

### Deliver an original reply to its guest FIFO

```python
result = exchange.receive_response()  # reply data or a matching terminal notice
if exchange.reply is not None:
    inputs.reader.write_response(exchange.reply)
    delivery = exchange.call.response_delivery
    delivery.require_original(exchange.call, exchange.reply, inputs.reader)
```

The inference channel's `write_response(reply)` accepts only a protected
`GuestCallReply` belonging to a Call that borrowed this exact channel and guest
Session. There are no caller descriptor, body, status or deadline arguments.
Foreign objects refuse before changing their Call or cancellation Event.
The example shows library composition; it does not activate the fixed broker.
Cancellation from a racing terminal notice still refuses the write.
The original Call and inputs stay held through local I/O and VM cleanup.
Transferred source leases have their own owners and remain through source cleanup.

Before execution the channel duplicates both held original FIFOs: request
`inference.out` and response `inference.in`. Both copies are nonblocking and
noninheritable, with original file identity and protected paths rechecked during
I/O. A native `FileIO` object acquires each copy through the operating system's
descriptor alias for its still-held original FIFO. If Python interrupts before
the object is assigned, its native owner closes the descriptor automatically;
there is no untracked raw integer from `dup`. This also covers SIGINT delivered
to another live thread, where masking main alone proved insufficient. The
`/dev/fd` namespace is an OS dependency; alias targets are verified as the same
project-owned FIFO on the repository volume, with no external project data.
Session metadata checks also open named FIFOs to verify their shape and
identity; those checks create no replacement data endpoint. Separate read/write
locks allow a request reader to wait while the
reply is written.

One delivery attempt is claimed before work. It writes the existing
`RBOUT1 200 <body-length>\n<body>` frame using only the exact reply's bounded body.
The original Event, root deadline and first-byte response deadline are checked
throughout: delivery cannot restart the five-second partial-message window.
Partial writes advance only by the bytes actually written. Backpressure is
bounded; cancellation, expiry, replaced inputs or any uncertain write poisons
the channel and forbids replay. Failure cancels the original Event and drains
both owned FIFO copies after active I/O unwinds, preserving operation and cleanup
causes. An ambiguous close never retries its numeric descriptor, and an error
closing one role still drains the other. Original Session, Call and outer input
cleanup remain caller-owned.

R0947 retains an immutable `GuestResponseDelivery` on the original Call after
the guarded full write and final original-cut check. `write_response()` keeps
its existing `None` return. `call.response_delivery` is initially `None` and
stays `None` for incomplete, failed or cancelled delivery. The owner is created only
inside the actual writer; no constructor accepts a flag, counter, timestamp,
body or copied receipt. It binds the exact Call, reply and inference channel.

`require_original(call, reply, channel)` checks those actual object identities
and the Call's retained owner. Foreign objects refuse. The binding remains
inspectable after expiry, repeated-write refusal or local Call cleanup; that
inspection performs no new work or deadline check. It neither resets the once
slot nor supplies guest consumption, original source Child/Node completion,
admission or accounting authority. The later serial parent must still check
its same live root/Event/cut and original source-consumed transition. Source/
exchange/input owners remain separate and retained through their cleanup.

`responses_written` counts complete local frame writes only. Status200, a full
write and body data prove neither guest consumption nor provider usage, cleanup,
reaping, Node acceptance, VM outcome or goal completion. Actual FIFO/pipe controls
cover exact framing, foreign refusal, partial/transient writes, cancellation,
backpressure, original deadlines, replacement, concurrent reading and close.
The opcode signal control primes tracing before installing the callback, as
Python3.12 requires, and restores the original tracing settings afterward. All
four roles pass under both delivery modes on native macOS/Python3.12 and3.14;
the Linux rerun remains pending with the complete CI repair checkpoint.

Native SIGINT at each duplicate assignment and actual descriptor reuse exercise
custody. Runtime/image inputs remain simulated; no actual Node/provider/VM
qualification is claimed. Evidence and ownership: `docs/tasks/PEER-COLLAB.md`,
change record for `REASONBRAID-REPAIR-0889`.

### Retained granted broker thread

`GuestBrokerTurn(inputs, parent, source_bridge=bridge)` retains the exact
original Inputs, sole parent watcher, typed reply reader and distinct borrowed
source socket before starting work. Construction sends nothing and starts no
thread. `start()` consumes the parent's actual matching execution receipt once;
copied labels, availability flags and a repeated start cannot replace it.
The parent must have armed that same Inputs before readiness and received the
matching grant on its existing channel.

The tracked thread constructs and retains its original Call exchange before
publication, receives its bounded reply/terminal notice and writes an exact
reply through the original FIFO owner. Its actual exchange, reply/notice and
errors remain inspectable through `turn.exchange` and `turn.error`, including
after thread completion. Construction/publication/response failure cancels the
original Event and wakes I/O without closing Call or outer inputs.

After its one successful reply, the broker returns a fixed
`{"error":"call budget exhausted"}` with status403 for at most16 further bounded
FIFO frames. These denials create no additional Call, staged input, Node hold,
key access, source handoff or provider request. Their bodies are not interpreted
or echoed; malformed framing, excessive length/count, changed inputs and the
original cancellation/deadline stop work. Denial writes use the existing
response-byte cap, fixed FIFO pair and original work cut.

R0960 checks whether the fixed denial fits only after an actual extra frame is
read, before any denial byte is written. A completed first reply does not need
room for an unused error body. For example, a valid27-byte reply under a27-byte
bound completes when there is no further request, even though the fixed denial
body is33 bytes. If another request arrives under that same bound, the turn
refuses without writing the oversized denial or creating another source. The
original delivered reply and its custody remain retained. Focused actual
FIFO/controlled-source checks cover both cases; they grant no Node/provider/VM
or outer-goal qualification.

`stop()` requests cancellation and stops the borrowed source direction and FIFO
copies. `join()` stops this post-call denial service and consumes the actual
thread without releasing its exchange. The VM coordinator invokes it after the
original producer returns; this service stop cannot interrupt the original
reply's final delivery guard. Partial denial reads/writes can stop at join
because the VM has finished, while all original physical owners remain held.
Only explicit `close()` after local I/O/VM cleanup closes the local
exchange; it first stops and confirms the join. An unconfirmed join retains the
Call even if the thread currently appears dead. Unknown native startup likewise
refuses local cleanup until startup/join is confirmed. The source socket's
physical owner, outer Inputs, parent watcher and source child remain with their
original owners. No background thread or automatic resource close is inferred
from a reply, terminal notice or EOF.

Startup is serialized against close and requires main-thread execution with
the fixed process's standard Python signal handlers. Standard SIGINT dispatch
is briefly deferred through native thread startup acknowledgement, restored,
then replayed as cancellation; the tracked thread is stopped/joined on that
error. Other signal policies refuse before native thread creation. This avoids
the reproduced case where SIGINT delivered to another thread interrupted main
after native creation but before `Thread.start()` acknowledged it.

Focused controls use actual source-rights adoption, a controlled source child,
real execution-grant bytes, pipe replies and FIFO frames. They cover no-grant
refusal, terminal/refused replies, outstanding request cancellation, actual
start/error/SIGINT boundaries, concurrent close, and a join error preserving
Call custody until a later confirmed join. Source children and broker threads
are consumed before outer inputs close. The isolated broker-turn fixture gives
its real source child and reply delivery eight seconds from parent watcher creation.
The focused checks require an actual reply and delivery binding before testing
the retained Call across an interrupted join. Runtime/images and the Node peer remain
controlled: this library starts no VM, proves no original Node creator/admission
or provider usage, and activates no fixed main. VM composition and fixed-main
wiring follow in their owning leaves. Evidence: `docs/tasks/PEER-COLLAB.md`,
change record for `REASONBRAID-REPAIR-0890`.

### Original VM and broker lifecycle composition

After the sole parent watcher has received its matching execution frame, the
retained coordinator composes the original owners:

```python
execution = GuestBrokerExecution(inputs, parent, source_bridge=bridge)
observed = execution.run()       # no caller port, command, body or new deadline
host_data = observed.data()     # bounded observations, no provider/goal authority
```

Construction starts nothing. `run()` consumes the actual execution receipt
through its retained broker turn, then invokes the exact original GuestSession
once with the host control port already in its original offer. That Session's
profile/work/runtime, Event and deadline remain the inputs to the fixed VM
producer. Foreign or unstarted coordinators refuse before consuming the
Session's VM attempt. The fixture-only gate lives in
`GuestBrokerExecution._execute_vm`, which checks the exact coordinator, Session,
turn, parent, running thread and received grant before the original once-only
Session claim. The shared Session imports no fixture coordinator; system and
fixture coordinators use the same private VM body through their own closed gates.
The public low-level `GuestSession.execute(port)` retains its existing behavior:
it closes itself, and a duplicate call cannot close a live first execution.

The coordinator retains `result`, `vm_error`, `errors` and the original `turn`
for inspection. On normal VM return it joins the original broker under the
existing cut before requesting cancellation: the guest may consume all reply
bytes just before the writer's final guard finishes. Cancellation at that point
would manufacture a delivery failure. On startup/VM error it cancels/wakes work,
then joins before closing guest input scopes. Cleanup may outlive work expiry;
it cannot start another VM, publication or deadline. Unconfirmed native startup
holds the scopes pending acknowledgement/join or termination by the original
outer process owner.

After broker join, the exact pending VM exception, when present, goes through
the original Session/Images exception-aware cleanup. Original image/disk/FIFO,
work/runtime and outer profile/CA descriptors remain held until that child is
consumed. Broker-owned FIFO copies may already have drained after its I/O stops;
the VM's original Session FIFOs remain held. If SIGINT interrupts the initial
error capture, the original pending owner is recovered from the actual exception
chain rather than replaced by the interrupt. The Call stays held after VM
cleanup and after `run()` returns or raises. The caller must catch errors inside
the original input scope, then explicitly call `execution.close()` before closing
outer Inputs. Actual transferred source leases and Node/process loans remain
with their separate owners; local close neither deletes files nor proves remote
cleanup. Reply/EOF never supplies that proof. `close()` refuses while execution is
running and confirms broker join before releasing its local exchange. Outer
Inputs, parent watcher and physical source socket remain with the caller.

Successful VM return retains only bounded original observations. Console text,
including apparent usage/outcome JSON, supplies neither provider counts nor a
goal outcome; those fields remain unknown. Source children and original Node
loans have their separate owners. A returned observation or local cleanup is
not Node settlement, original creator/admission proof or cross-process source
cleanup permission.

Six focused controls use actual grant bytes, source-right transfers, controlled
source children, pipes and guest FIFOs. VM production and pending-child reaping
are simulated, with exact owner/cut/Event and descriptor/order assertions. They
cover no-grant refusal, normal/failed production, pending cleanup, actual SIGINT
during pending-owner capture, and a deterministic final-write-guard race. A
controlled source remains alive after reply EOF and VM return; its Call stays
held until the caller consumes the actual source process and explicitly closes.
Existing low-level execution controls pass. No actual VM/provider/Node positive
qualification follows. Fixed source-main wiring is described below; standalone
broker and protocol1 guest entrypoints remain preparation-only. Evidence: `docs/tasks/PEER-COLLAB.md`,
change record for `REASONBRAID-REPAIR-0891`.

R0989 reconciles the original successful response/VM integration leaf with this
implemented path. Protected reply receipt, exact original Call/FIFO delivery and
retained broker/VM composition landed under R0887–R0894; R0897/R0939 supply actual
original Node/VM/source/TLS/strict-EOF qualification. Later serial integration
and selected fault qualification pass through R0988. No duplicate response
implementation or new permission/clock/frame is introduced by that closure.

Two focused existing controls pass again for normal reply/join order and a
source still alive after EOF/VM return. They use a controlled VM/work clock and
actual source/pipe/FIFO resources; they do not create fresh actual VM/provider
qualification or elapsed-time proof. The recorded native evidence remains
separate. Canonical retrieval hooks now point to these completed stages instead
of presenting wiring or serial implementation as future work. Full/API/remote,
central/restart, operator and generic-goal verification keep their owners.

### Broker copies and source leases have separate owners

After actual local broker I/O has joined and its VM cleanup has finished, the
coordinator may close its local Call/Inputs copies:

```python
try:
    observed = execution.run()
finally:
    execution.close()  # local exchange only; outer Inputs remain caller-owned
```

SCM_RIGHTS transfers actual independent descriptors. A source that has adopted
them keeps its own capsule and protected profile/work/body/CA objects. Closing
the broker's copies deletes no files and cannot close those source descriptors
or consume the original Rust Node/process loans. Actual source input scopes
remain held through their producer cleanup, and source process cleanup remains
with its original Node owner. No reply, EOF, local close or observation supplies
source reap, usage, settlement or another work permit.

Staged files and names must remain unchanged until their consumers finish.
Local descriptor closure authorizes no artifact deletion. Two focused controls
close all eight original broker descriptors while an isolated source stays
alive: its received capsule, matched protected inputs and exact body/CA readbacks
remain valid. An equal-byte source rewrite after local close still refuses the
original version. No key, runtime query, provider or VM is involved.

This narrows the earlier conservative local-copy precondition. The source's own
leases and original Rust loans retain their actual cleanup requirements. Fixed
entrypoint uses this distinction below. The native original exchange separately
qualifies selected Node/source/VM composition; these local-copy controls do not
qualify it by themselves. Details:
`docs/decisions/2026-10-27_local-broker-copies-and-source-owned-leases.md`.

### Fixed source broker consumes the original execution grant

The fixed `harness_guest_source_broker_worker.py` entrypoint now composes the
original VM/broker flow. It still accepts no arguments or command/descriptor
selector and requires isolated `-I -B -S` startup. Its original stdio roles stay
unchanged: control0, source publication1 and the typed read-only reply pipe2.
Bridge marking and reply adoption precede the parent watcher and any runtime
query or child execution.

The original Node caller explicitly selects this source family and grants only
after consuming its original readiness:

```rust
let worker = prepared.launch_source_broker(policy, certificate, deadline).await?;
worker.receive_ready()?;
worker.grant_execution().await?; // fresh original Node admission; no caller labels
let call = worker.receive_broker_call()?;
// Original per-call hold/source/Dispatch owners remain mandatory.
```

Python charges preparation to one deadline captured before its first prepare
read. It builds the exact Inputs and parent, arms that Inputs' execution slot
before announcing `guest_broker_ready`, and retains a coordinator before any
execution starts. A matching `execute_guest` frame is consumed once through
that original parent. EOF, expiry or a wrong-scope grant before consumption
starts neither the broker thread nor VM. A grant arriving while the readiness
publisher is still returning uses the already-armed slot; no reader, Event or
deadline is replaced.

After consumption, the retained turn reads the original guest FIFO request,
publishes its validated Call metadata/source rights, receives the bounded reply
and writes it back through the original FIFO. The fixed VM uses its held original
Session/configuration. Provider execution still requires the separate original
Node call hold and fresh source Dispatch; this entrypoint reads no provider key.
Parent cancellation reaches both local consumers through the same Event.

The coordinator consumes pending VM cleanup and joins broker I/O before local
Call/Inputs copies close. The sole parent watcher then joins, control closes,
and source directions stop independently. The borrowed stdout socket wrapper
detaches; its physical owner and original reply slot stay with stdio. Read-only
slot2 carries no diagnostics. Transferred source descriptors and Node/process
loans retain their separate owners; local close deletes no staged files.

`guest_execution_observed` and process exit are lifecycle data. They imply no
provider usage, remote cleanup, goal success or root settlement. The standalone
protocol2 broker and protocol1 guest entrypoints retain their preparation-only
behavior. No new CLI option or default adapter route is introduced.

Four focused controls consume six actual isolated source-main children with real
stdio sockets/pipes, source-right transfers and FIFO bytes. They cover the full
matching-grant path, immediate grant during readiness return, no-grant EOF,
expiry, wrong scope and cancellation reaching an active controlled VM. Existing
fixed-CLI flag/family/alias/detach controls pass. Node/body peers and VM/runtime/
images remain controlled: no original positive Node/provider/VM, full lifecycle,
inheritance, cross-process clock or profile qualification follows. Native4.4
still gates trusted opt-in; full CI/fresh API38.3 and remote38.4 remain later.
Evidence and limits: `docs/tasks/PEER-COLLAB.md`, record `REASONBRAID-REPAIR-0893`.

### Bounded execution observations survive direct cleanup

After a successful original VM/broker run, the fixed source main closes its
local Call/Inputs copies and joins their consumers before attempting one
`guest_execution_observed` frame on the original control socket. No concurrent
broker publisher remains. This optional send still uses the original work cut,
with at most five seconds for the frame; expiry or a broken channel supplies no
retry or replacement deadline. Failure may leave the Node with no observation,
even though local cleanup finished. Absence stays unknown.

The protocol2 object carries the original scope and first-call sequence, VM
child outcome/exit, direct reaping, group-signal confirmation, output completeness,
input readback, original-deadline application, stdout/stderr byte counts, and the
original Call's local FIFO full-write observation. It carries no console text,
request, response body, path or credential. `provider_usage` and `outer_outcome`
must be JSON null, and `launch_qualified` must be false. Console claims do not
populate those fields. A full FIFO write proves neither guest consumption nor
provider usage; the VM's exit describes its lifecycle, not the agent's goal.

The original Node worker can consume this data once after its own matching
execution grant and received Call:

```rust,ignore
let observed = worker.receive_execution_observation()?;
assert!(!observed.launch_qualified());
let bytes = (observed.stdout_bytes(), observed.stderr_bytes());
// Finish actual source owners and their original fact collection separately.
// End all producer/pending loans before consuming the worker.
let stopped = worker.finish()?;
let retained = stopped.execution_observation();
// Inspect retained data while stopped custody is held.
let active = stopped.into_turn();
// Only original turn/fact APIs can perform explicit accounting resolution.
```

`GuestExecutionObservation` rejects malformed/duplicate/unknown/missing fields,
foreign scope/sequence, booleans in numeric fields, non-null usage/outcome,
qualified-launch claims and console counts beyond the existing combined 64 KiB
bound. False group/output/readback facts remain false. Receipt uses the same
original channel and work cut; failure closes control while retaining the child
and original root. Previously received data remains inspectable after expiry.

`StoppedHostGuest` exposes its original observation, Call, published notice,
execution-send diagnostic and recorded-uncertainty observation alongside direct
exit/readiness. These are views of the same retained owner. They neither create
a per-call fact nor settle a root. `GuestSourceCall.record_fact()` and the original
uncertainty intent remain explicit, separately owned operations; `into_turn()`
transfers the same active turn after direct cleanup.

Focused fixed-main controls cover real stdio/FIFO/rights transport, publication
after local cleanup, once refusal and expiry without a renewed cut. These
execution fixtures pre-open owners and use a private status channel, so their
entry inventory is controlled; the native Node controls below qualify initial
exec inheritance. The Rust
codec checks uncertainty and authority-shaped input refusal; actual Node
missing-input/wrong-family cases retain empty observations and the original
charge. VM/runtime/images and positive Node/body peers remain controlled.
The native sections below separately qualify original Node/VM/source success
and selected source-family rights/inheritance and provider-clock behavior.
Remaining process-tree/issuer/cap/permission/restart faults and outer proof
retain native4.4 and3.5.3.2 owners before trusted opt-in. The separate guest/VM
clock handoff is qualified below by R0909. Evidence: `docs/tasks/PEER-COLLAB.md`, R0894.

### Native original Node preparation and pre-grant stop

An explicitly selected native control now exercises original Node/SQLite
custody with the real fixed source entrypoint, protected runtime assets and
held artifact inputs on macOS27.0.1/arm64. The Node receives matching readiness,
closes its original control before granting execution, consumes the exact direct
child wait and recovers the same active turn. The synthetic credential file is
absent. Call/observation data stays empty, the original root charge stays held,
and no result event or terminal is created.

Parent closure during a cooperative preparation check after readiness now
produces the same normal pre-grant stop as closure during the wait. Original
expiry/invalid-grant refusal and post-grant execution failures retain their
existing behavior; no deadline or retry is created.

Run this control explicitly after producing protected assets and artifacts:

```bash
python3 -B scripts/project_env.py env \
  REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/QUALIFIED_ID \
  cargo test -p reasonbraid-node --test worker_delivery \
  bound_guest_native_original_source_preparation_and_pregrant_stop -- --ignored --nocapture
```

Replace `QUALIFIED_ID` with the actual qualified artifact directory. Assets
default to `target/harness-gateway-probes/assets`; an explicit
`REASONBRAID_NATIVE_GUEST_ASSETS` must also remain repository-relative. The test
owns a fresh private runtime profile/attempt directory. The production child
retains its fixed isolated startup and private environment; these test inputs
add no command, descriptor or execution selector to that entrypoint.

This qualifies original native preparation/readiness and pre-grant direct stop.
It issues no VM/provider grant and uses synthetic CA data rather than testing
TLS. Historical artifact receipts remain protected input data, with no relabeling
as a current VM run. The coupled execution control below adds actual VM/Call/
source evidence. The selected source-clock and rights/inheritance evidence
below does not itself close guest/VM clock origins; R0909 supplies that separate
handoff evidence. Descendant faults and outer proof still precede trusted opt-in. Evidence:
`docs/tasks/PEER-COLLAB.md`, R0896.

### Native original guest and source exchange

A second explicitly selected native control composes the original Node/SQLite
turn, execution grant, real VM and pinned guest CLI, original received Call,
eight opened source rights and fixed source controller. An owned loopback TLS1.3
fixture supplies a synthetic response. The guest receives that response, further
guest frames receive fixed no-spend denials, and the VM exits before its original
cut. The source completion, exact source-process finish and original Completed
fact precede ending the source loans and consuming the guest observation/direct
wait. The control requires completed/zero exit, confirmed group signals,
complete output and protected input readback. Console text supplies no authority.

```bash
python3 -B scripts/project_env.py env \
  REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/QUALIFIED_ID \
  cargo test -p reasonbraid-node --test worker_delivery \
  bound_guest_native_original_vm_source_exchange_and_stopped_fact -- --ignored --nocapture
```

Asset/path requirements match the preparation control above. Only the test's own
fresh synthetic credential and CA are used. Its operator model matches the
existing pinned guest program. That SDK omits `max_output_tokens`, so the existing
validator inserts2048 for this generic diagnostic input; the synthetic reservation
and call ceiling explicitly cover that default. A smaller generic operator ceiling
correctly refuses that request;
the test changes no production normalization or limit.

The exact SDK request body is not assumed in advance. The independent TLS
server hashes the actual received HTTP body, and the test compares that digest
with the original Node-received Call digest. This data comparison accompanies
the fixed route/host/type/Authorization assertions and exactly one TLS POST.
The original source journal has Dispatch then Completed with synthetic1/1 usage.
The same root turn and full outer charge remain held, with no result event,
terminal or outer settlement.

This is native synthetic integration on macOS27.0.1/arm64, not a real-provider or
trusted-adapter qualification. Historical artifact receipts retain their original
labels. The clock-origin control below qualifies delayed startup and grant
redemption; the boundary reconciliation below covers the selected source-family
rights/inheritance repair. Remaining process-tree/issuer/cap/permission/restart
faults and outer outcome proof remain owned before opt-in; R0909 separately
qualifies the guest/VM clock handoff; full CI and API publication follow in the later
verification batch. Evidence: `docs/tasks/PEER-COLLAB.md`, R0897.

### Preserve the source cut across startup and queued grants

The fixed source captures its local monotonic origin before bootstrap waiting,
validates its typed control pipes and source bridge, and sends the exact internal preface `RB-SOURCE-CLOCK-1` followed by a
newline. Node reads that bounded preface under the existing original startup and
source cuts before calculating the remaining whole milliseconds in its source
preparation frame. The source anchors that remaining duration to its earlier
local origin. Delayed startup or transport can shorten the available time;
neither can create more time. The preface supplies no timestamp, readiness,
creator identity or spending permission. Original source custody checks and the
fresh Dispatch-before-grant rule remain required.

This ordering repairs a reproduced native failure: a source paused after
readiness consumed a queued grant after the original source cut and made an
authenticated TLS POST. Its later interpreter-entry origin had added startup
delay back into the budget. Remaining time is now calculated after source clock
start, using the same original cut; neither endpoint creates a renewed deadline.
Legacy fixture preparation and the nested source preparation schema are unchanged.

```bash
python3 -B scripts/project_env.py env \
  REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/QUALIFIED_ID \
  cargo test -p reasonbraid-node --test worker_delivery \
  bound_guest_native_original_source_clock -- --ignored --nocapture
```

The selected native control uses original Node/VM/Call/source custody and an
owned synthetic TLS fixture. An isolated test interpreter wrapper delays only
source startup and then execs installed Python with the original fixed script.
The late arm pauses that exact unreaped source before granting, queues the
original grant, resumes after its original cut and observes source exit before
parent EOF. The in-cut arm requires the original completed exchange. A separate
pre-grant cancellation arm preserves the original Unused fact and full root hold.
Missing or incorrect prefaces refuse under the original cut. No test scheduling
selector or PID API is added to the production worker. This remains native
synthetic qualification; remaining process/guest-clock/outer gates retain their
owners. R0906 rechecks all three arms after pipe activation.
Evidence: `docs/tasks/PEER-COLLAB.md`, R0898.

### Refuse unexpected descriptors at fixed source entry

Both fixed source entrypoints now inspect the initial descriptor table before
wrapping or duplicating their stdio roles. Only descriptors0,1 and2 may be live:
bootstrap, source bridge and private reply pipe. An extra inherited file, socket
or directory causes startup refusal before that entrypoint opens protected
inputs, starts a watcher, queries a runtime or dispatches work. The check does
not read or close the unknown descriptor. The entrypoint returns its existing refusal status; Node retains and consumes
its original child owner.

The check requires the main Python thread with no other Python thread and a
readable kernel `/dev/fd` inventory. This is read-only OS metadata access, with
no project data stored there. The listing's own transient descriptor has closed
before the returned names are inspected; only `EBADF` entries are ignored.
An unreadable table or unsupported host refuses. This check runs before the
entrypoint makes its reply-pipe duplicate or receives the eight authorized
source handles. It is not a concurrent descriptor-closing sweep.

The R0899/R0906 native observations below describe the earlier launcher. R1216
now prevents ambient inheritance at the shared fixed macOS exec boundary: a
parent-side descriptor-name census bounds existing slots, and an async-signal-safe
post-fork callback marks only the child's descriptors above stdio close-on-exec.
No parent descriptor is closed or modified. The child's fixed Python inventory
still refuses an actually inherited unexpected file. Linux retains its existing
launch path.

A real inherited-file RED/GREEN control confirms exclusion, all three original
stdio streams, unchanged parent flags and unchanged file bytes. Four bound/error-
custody controls and the affected concurrent target (65 passed, 99 ignored) also
pass. R1217 separately passes actual original broker/source canary exclusion,
all three managed preparation families and two cancellation arms, and the
positive original Node/VM/source/TLS exchange on the selected protected synthetic
profile. Each ready fixed child excludes the held file; the parent keeps its
original bytes and flags. Original direct waits, full outer charge and no-grant
assertions remain. Direct Python stdio-only/actually-inherited-file controls pass
acceptance/refusal respectively. This does not run the remaining native corpus,
qualify other hosts or complete a clean checkpoint. The older refusal receipts
below are historical; the reviewed source map remains a static alarm, not a
runtime permit. Design: `docs/decisions/2026-11-05_macos-fixed-exec-descriptor-hygiene.md`.

Native baselines reproduced inherited-canary acceptance in both the original
Node-launched broker and its original source producer. `lsof` saw the held
parent canary and exactly one direct unreaped child holding the same file;
parent-ID inspection confirmed the child. After correction, the broker refuses
before readiness and the producer refuses before its clock preface. Both direct
waits are consumed. The broker case has no execution grant and no key file; the
producer case has the already-running outer VM and original Call, but no source
grant or TLS POST. Its original Unused fact is explicit, and the full outer
charge remains held. The unchanged positive original Node/VM/source/TLS exchange
also passes.

Run either current exclusion control with the protected artifact input:

```bash
python3 -B scripts/project_env.py env \
  REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/QUALIFIED_ID \
  cargo test -p reasonbraid-node --test worker_delivery -- --exact \
  guest_native::bound_guest_native_original_descriptor_exclusion --ignored --nocapture
```

For the producer boundary, use
`guest_native::bound_guest_native_original_source_descriptor_exclusion`
as the exact test name. Each canary control re-executes only itself in an
isolated test process before clearing close-on-exec on its own held file, so
parallel tests cannot inherit that temporary canary. The parent's flag is
restored after the original spawn; the original file bytes remain unchanged.

R1217 qualifies ambient exclusion for these fixed source families on the
selected macOS/arm64 profile. R0899's earlier refusal evidence remains historical.
The managed families have their separate current controls below. Startup ancillary-rights adoption is qualified
separately above; active source-family control now uses original pipes. The
boundary reconciliation below states the exact scopes. The reply uses its
separate original anonymous pipe; neither stdio
inspection nor a plain socket read proves that later descriptor transfer is
safe. Evidence: `docs/tasks/PEER-COLLAB.md`, R0899.

### Data-only control readers still import unexpected rights

The selected native runtime also imports hidden rights through the actual
preparation `_read`, source `ParentWatch` and broker `GuestNoticeParent` socket
readers. An isolated control sends one test-owned file descriptor with ordinary
bytes. Preparation returns those bytes; each unarmed watcher refuses the input;
an armed source watcher frames the bytes as data. In all four measured cases,
one hidden inheritable descriptor remains and survives a normal isolated exec.
Frame rejection therefore does not establish descriptor cleanup.

Run the bounded observer through the normal controls runner:

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py \
  --run test_harness_data_control_native.py
```

This test pauses only entry into the actual native receive, after the original
watcher's selector exists. It measures before/after-send and after-receive
descriptor identities independently with `fstat`, keeps originals held, joins
watchers and drains only known test duplicates. Its exec observer neither uses
`pass_fds` nor changes the received flags. Successful collection means the
observations are available; it does **not** mean these socket readers are safe.
There is no actual Node launch, protected preparation, valid dispatch or VM in
this observer. It measures Darwin27.0.0/arm64, Python3.14.7; Linux is not implied.

The owned repair replaces data control with two original Node-created anonymous
pipes. Node transfers exactly the two original child pipe ends through the
existing fixed startup socket0, under a literal bootstrap preface and the
quiescent native-delta ownership window. Both sides then retire that socket's
directions before active readers start; its physical stdio owner remains held.
The rights bridge1 and reply pipe2 retain their roles. Neither active control
direction can carry ancillary rights. The plan requires actual original endpoint
custody, exact startup roles/retirement and cancellation that retains a read
descriptor until its readers finish. It must preserve the
original source-clock preface, cuts and one-shot frames. The original Node
controllers and both fixed source mains now select these pipes together. Legacy
internal families retain their existing socket contracts and measured limits.

The startup source FD-delta window cannot repair these active readers: watcher
and VM actors invalidate its quiescence premise. R0907 closes this selected source-family rights/inheritance lane with the
boundary mapping below. Trusted adapter opt-in remains open through the
remaining native and outer qualification. Plan: `docs/decisions/2026-10-27_original-data-control-pipe-plan.md`.
Measurements and repair owners: `docs/tasks/PEER-COLLAB.md`, R0901.

### Python startup control-pipe foundation

The Python foundation now provides `FixedDataControl.from_stdio()`. This
argument-free factory attempts original startup slot0 once, before runtime,
watcher or exec activity. It receives exactly two actual pipe handles on the
first byte, followed by the literal `RB-CONTROL-PIPES-1\n` and clean EOF. The
shared startup receiver owns all native imports before interpreting reported
rights. Missing, excess, truncated, later, wrong-role, blocking or incomplete
transfers refuse and drain. The original physical stdin remains held.

Successful adoption requires a noninheritable, nonblocking read pipe and write
pipe owned by the effective user. Active `recv()` and `send()` use only pipe
reads/writes. Writes accept bounded bytes or contiguous one-dimensional byte
views; larger elements and noncontiguous buffers refuse before I/O. Each
operation is nonblocking; the owning flow must retain its original
bounded selector/deadline loop. The two readiness descriptors have distinct
accessors:

| Method | Local operation |
| --- | --- |
| `fileno()` | Borrow the held read FD for read readiness |
| `write_fileno()` | Borrow the live write FD for write readiness |
| `recv(count)` | Read bounded bytes from the original input pipe |
| `send(data)` | Write bounded bytes to the original output pipe |
| `close()` | Stop new I/O and close the write direction once; retain the read FD |
| `finish()` | After the owning watcher/selector joins, claim and drain all remaining pipe FDs |

The startup socket ends through observed clean peer EOF and explicit successful
`SHUT_WR`. A native control caught `ENOTCONN` from an extra `SHUT_RD`; a separate
probe showed `SHUT_RDWR` can fail while writes remain possible. The factory
therefore requires the actual write stop and keeps every failure cause. Failed
adoption closes all imports; ambiguous close errors are retained and never cause
another close of a reused numeric slot. Cancellation retains the read endpoint
until the owning reader ends.

Run the focused foundation control with:

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py \
  --run test_harness_data_control.py
```

The isolated actual-stdin controls cover bytes and EOF in both directions,
malformed/native-hidden rights, the real five-second partial-bootstrap cut,
mark interruption, normal exec exclusion, repeated creation, a live selector
during cancellation, multiple close errors and a reused write-FD number. Every
refusal leaves zero test imports. The moved source receiver also retains its
native excess/truncation/full-table/error controls in both adoption modes.

Pipe shape remains a local check. On this selected Darwin runtime, opposite
ends of one pipe have different `fstat` identities: a controlled loop passes
those local roles and feeds its write back to its read. This is not proof of
two independent original channels. The private Rust constructor described below now creates both pipes and tests
their cross-direction association. R0905 attaches that creator and this factory
to the original fixed source launches. These library controls alone establish
no Node origin, permission, Linux, complete VM flow or adapter opt-in. Evidence: `docs/tasks/PEER-COLLAB.md`, R0902.

### Original Rust pipe creator and bootstrap

The private Rust foundation creates both anonymous pipe pairs itself, checks
their directional roles, ownership, nonblocking and close-on-exec flags, and
retains the actual ends. It accepts no supplied FD, pipe, path or role. This
constructor supplies the channel association that differing local pipe pins
cannot prove. One original startup endpoint moves into child stdin; the creator
publishes exactly its two original child pipe ends with the fixed prefix and
write EOF. Partial publication sends rights only with the first successful byte;
failure retains its actual owners and cannot replay bootstrap.

After publication the creator releases its child pipe-end copies while keeping
the original bootstrap socket physically held. That socket has no Node receive
operation. An actual native run caught early peer release: the Python factory
failed before its expected reply. The independent peer comparison accepts the
held, half-closed peer and refuses a fully closed peer. The repaired constructor
keeps the original peer through exclusive cleanup and uses only pipes for
later I/O. A separate physical EOF check confirms a retained child-writer copy
does not hide the child's output close.

Shared reads retain their actual read endpoint through cancellation. Writes
hold the original writer lock for one nonblocking syscall; waiting releases the
lock. Cancellation stops new I/O and takes that writer once, allowing peer EOF
without closing a borrowed read FD. Reads and writes check original absolute
cuts and exact byte bounds; each write also stays within five seconds. Primary
and cleanup errors remain together. Standard owned-FD drop alone proves no
successful close, child cleanup, usage or budget release.

The native constructor control launches the actual isolated Python factory,
exchanges distinct bytes through both original pipe directions, cancels input,
observes physical output EOF and consumes its exact child wait. Local units
separately exercise shared-read custody, actual pipe backpressure and the
original cut. A failed-spawn control also checks that the actual original command
builder retains its moved bootstrap endpoint when no child starts; publication
to that endpoint supplies no readiness or admission fact. Run the focused selection with:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --lib --locked \
  control_pipe_ -- --nocapture
```

The creator now compiles for Unix product code with the same locked
`rustix1.1.4` net API. Original source launch owners attach it to their actual
turn, call and child custody. R0903's constructor checks remain scoped local
mechanism evidence; R0905 separately exercises the original native exchange.
Original inheritance/source-clock selections also pass after integration
(R0906); R0907 reconciles the boundary scopes, while adapter opt-in remains open. These
selected macOS controls do not qualify Linux or full verification. Evidence:
`docs/tasks/PEER-COLLAB.md`, R0903/R0905.

### Python consumers of the typed control pipes

The Python library flows now accept the exact `FixedDataControl` owner alongside
their existing exact anonymous sockets. Preparation and post-startup inspection
check both actual pipe roles and flags. Read selectors borrow the read FD;
readiness, source-clock, Call, completion and final observation publishers select
the separate write FD. No pipe is wrapped as a socket, and no active data read
uses `recvmsg`.

The source `ParentWatch` and guest `GuestNoticeParent` keep that same original
channel object. Existing input/Call/parent bindings still compare the actual
objects and original cancellation Event; copying a descriptor number or label
does not recreate them. The dedicated source bridge and source-rights receiver
remain socket-only. Passing data control as an input-rights receiver refuses
without consuming or closing the original control owner.

`FixedDataControl.startup_started` captures one local monotonic origin before
bootstrap waiting. Typed consumer entry reuses it rather than starting a fresh
lifetime; no caller supplies a timestamp. Legacy socket entry retains its
existing origin. Fixed fixture/source flows transfer channel cleanup once into
their prepared loop. That loop and the broker flow join their sole original
parent reader before finishing read custody. An unconfirmed join supplies no
closed-read or cleanup proof.

Run the focused native consumer control with:

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py \
  --run test_harness_data_control_consumers.py
```

Four isolated actual-stdin cases cover preparation bytes, the original source
clock preface on the write pipe, malformed preparation cleanup, framed source
parent data and unarmed guest parent refusal. Each preserves the original start,
finishes both imported control handles and leaves the independent FD inventory
unchanged apart from those deliberately closed owners. A live source reader
retains its read descriptor through cancellation and joins before final close.
These cases create no protected preparation, Node, VM, provider or dispatch.
The directly affected existing fixture flow also retains its focused controls.

The fixed source mains now bind the typed owner through original slot0; the
original Node routing selects both directions atomically. Native inheritance/
source-clock qualification3.3.3 passes on the selected host. Typed startup alone
prevents bootstrap waiting from renewing its local lifetime; it did not establish
that Node and Python shared an original guest cut. R0909 below reproduces an
actual late VM launch and adds the separate causal guest-clock handoff. These
library controls alone supply no such original launch proof or adapter opt-in.
Evidence: `docs/tasks/PEER-COLLAB.md`, R0904/R0909.


### Fixed source launch through original control pipes

Both fixed source entrypoints require distinct bootstrap0 and source-bridge1
sockets before retiring bootstrap. They retain the original stdio inventory
check, isolated flags and fixed reply2 role. The argument-free factory adopts
the two actual Node pipe ends before any watcher, runtime or exec. Later
preparation, grants, Call frames, observations and completion use only those
pipes; source-rights still use bridge1 and response bytes use reply2.

The source producer creates its pipes before transferring the original pending
call. The source broker selects fresh pipes before exposing or using its initial
endpoint pair, under that same original turn owner. No supplied replacement
endpoint enters either path. Each original command builder is installed before
stdio moves, and bootstrap publishes immediately after the actual spawn under
the original readiness cut. A failed spawn or publication retains its original
builder, child, source and root custody. Native cancellation errors survive the
exact direct wait; owned descriptor drop supplies no cleanup confirmation.

The native source-stop test keeps the publisher and its original key loan
paused until the parent has reaped the child and checked custody. The parent
then releases the test thread, which verifies that publication is refused
and allows the key to close. A delay longer than the old two-second fixture
timer reproduced premature release. The fixture now waits for the parent's
signal or disconnect. Its readiness wait uses the original source cutoff.

The original Node/VM/Call/eight-right source/TLS exchange passes through this
routing with body/FIFO/observations, direct waits and source-fact consumption.
The outer root charge remains held. Small legacy socket controls separately
exercise the moved shared read/write helpers and queued completion. Fixed-main
controls use actual isolated stdin bootstrap and pipe/reply roles; only their
post-entry flow is replaced to observe successful binding and error unwind.
Those role controls create no protected preparation, VM or dispatch. Affected
execution controls also publish the actual bootstrap and use directional pipes
for grants, frames and parent EOF. They exercise real factory/source/reply roles
while retaining explicit simulated inventory/Node/body/VM fixtures and a test
status FD. Their six cases cover grant ordering, missing/wrong/expired grants,
preparation/active-VM parent loss, joined cleanup and late observation refusal;
they supply no original admission proof.

Run the original native positive with the already-qualified composite artifact:

```bash
python3 -B scripts/project_env.py env \
  REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
  cargo test -p reasonbraid-node --test worker_delivery -- --exact \
  guest_native::bound_guest_native_original_vm_source_exchange_and_stopped_fact \
  --ignored --nocapture
```

R0906 separately consumes post-routing inheritance/source-clock3.3.3. The
selected native positive does not close remaining native4.4.5, original outer
proof, Linux or full verification. R0909 separately repairs and qualifies the
original guest/VM clock handoff. No trusted adapter or
default opt-in is enabled. Evidence: `docs/tasks/PEER-COLLAB.md`, R0905.


### Post-routing native inheritance and source-clock qualification

R0906 historically passed the original inherited-canary broker and producer
controls through the committed pipe routing. R1216 changes their launch premise;
R1217 passes the current exclusion and original positive exchange controls above. The broker refuses before readiness with no execution
grant or key. The producer has the original VM/Call already running, then returns
an owned source launch refusal while Node waits for the source-clock preface.
Its retained original owner still consumes direct waits and an explicit Unused
fact. There is no source grant or TLS POST; the original root/full charge remains
held. EOF is only refusal data, never direct cleanup or release authority.

R0906's three delayed source-clock arms pass. The in-cut arm completes the
original exchange. Cancellation records Unused with zero POSTs. The late arm
resumes its exact paused source after the original at-most-three-second cut,
observed source exit before parent EOF at preparation+3.135 seconds in that run, and records
Dispatch/OutcomeUnknown with zero POSTs. Exact source/guest waits and TLS threads
are consumed while the original outer hold and empty outer journal remain.

These are selected macOS/arm64 original integration observations, distinct from
the simulated execution and local mechanism controls above. R0909 separately
qualifies the original guest/VM clock handoff. Other native faults, outer proof,
Linux and full verification retain their owners before trusted adapter opt-in. No code or
production scheduling seam changed in this qualification leaf. Evidence:
`docs/tasks/PEER-COLLAB.md`, R0906.



### Collect original buffered completion after source exit

A selected native arm observes the exact original source in zombie state before
Node reads completion. A test-only interpreter records its own PID/PPID and then
execs fixed Python unchanged; Node retains that exact unreaped Child, control
pipes and original call/source/root loans. The observer requires the same direct
parent and actual exited state. It supplies no production PID API or authority.

In R0908's retained run, Node observed the original source exit at preparation+
604.8ms, then collected actual buffered completion before a conservative bound
of 2.998s from preparation. Those are that run's observations, not fixed runtime
latencies. The test derives that bound from the actual Prepared owner's rounded-down remaining
lifetime, anchored to the preceding recorded start. It cannot exceed the
original cut even if guest/root time clips the call. The bound is checked again
after collection. It consumes existing exact source finish/Completed fact,
VM/FIFO/TLS body and observations, guest direct wait and TLS thread cleanup. The
full outer charge stays held and no outer event or terminal is created.

```bash
python3 -B scripts/project_env.py env \
  REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/QUALIFIED_ID \
  cargo test -p reasonbraid-node --test worker_delivery -- --exact \
  guest_native::bound_guest_native_original_exited_source_completion --ignored --nocapture
```

No production fix was needed. Earlier nonblocking socket completion controls and
the current pipe route remain distinct mechanism evidence; this arm qualifies
the actual original exited-source path on the selected native profile. The
shared test scheduler also retains all three source-clock arms. R0909 separately
qualifies guest/VM clock origins; other native faults, legacy socket repair,
original outer proof and full verification remain owned before trusted opt-in. Evidence:
`docs/tasks/PEER-COLLAB.md`, R0908.

### Qualified source-family IPC boundaries

The two fixed source families now use the following mechanisms. This closes the
scoped rights/inheritance repair on the selected macOS/arm64 profile; it does not
qualify legacy internal socket families or enable the trusted adapter.

| Boundary | Actual mechanism and ownership | Evidence scope |
| --- | --- | --- |
| Initial fixed exec | Read-only inventory permits only original slots0/1/2; unknown inherited handles refuse without being read or closed | Original broker and producer canaries refuse; direct waits/facts/root hold consumed (R0899/R0906) |
| Startup socket0 | Exactly two original Node-created pipe ends, fixed role order/prefix/EOF; quiescent native-delta ownership before any watcher/runtime/exec; explicit write retirement, peer physically held | Malformed/excess/truncated/later imports and cleanup are local native factory controls (R0902); original pairing/launch exchange is separately positive (R0903/R0905/R0906) |
| Active control in both directions | Original directional pipes; Node never receives on bootstrap; Python active readers use only pipe reads | Original Node/VM/Call/source/TLS exchange and delayed source-clock arms pass; local cancellation/backpressure/FD inheritance controls have their own scope |
| Source bridge1 | Dedicated startup-only socket receives eight exact original source leases; complete actual native imports owned before reported-role interpretation | Local excess/truncation/later/full-table/error cases drain in both modes (R0900); original native valid eight-role exchange passes separately |
| Reply pipe2 | Original source writer and broker reader, no socket receive; same original Call/source binding and cleanup order | Native response reaches original FIFO/VM; local role and lifecycle controls remain distinct |
| Cancellation and finish | Stop new I/O, close original writer once, retain read FD through reader join; exclusive original child wait and explicit source facts | Local shared-reader/error controls plus original native direct waits/facts; no descriptor Drop or EOF is treated as global cleanup or accounting authority |

The November 5 full checkpoint exposes a startup liveness limit: the fixed
inventory can also refuse an unrelated OS file inherited from the Rust parent.
Diagnostic-only capture identifies macOS's system trust-settings plist, read-only
and lacking close-on-exec, in source-broker and raw-helper children. The resulting
broker EOF is a failed launch, not readiness or execution evidence. The guard
remains fail-closed. R1215 preserves the observation and owns a separate native
launch repair before new full verification; older native evidence is not promoted
to a changed launch path. See the reproducible diagnostic scope in
`docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/README.md`.

The source and bootstrap receive windows require the actual fixed quiescent
prelude. Main-thread/thread-count checks alone do not make arbitrary callers or
native background actors quiescent. The mechanism must not be reused as an
active descriptor-table sweep. Pipe metadata checks local roles and held pins;
the original Node constructor and original custody supply association, rather
than caller descriptors or differing inode numbers.

At the R0907 checkpoint, the legacy fixture, guest-preparation and standalone
broker mains still wrapped socket0 and reached the shared readers that R0901
measured importing hidden inheritable rights. That remaining work was owned by
Task4.4.6. Subsequent managed routing/clock repairs and R0936's selected supported-
profile raw/native collection closed that legacy work, as the later reconciliation
table records. The historical source-family result alone did not qualify it.

Likewise, source-clock evidence is separate from guest/VM clock proof; R0909
below supplies that original handoff result, and R0977 adds actual serial guest
root coverage. R0937–R0938 later supply original outer fixture proof. Remaining
serial qualification, other-host and full CI/API/remote/operator gates keep their
explicit owners. No public SDK, JSON family, root accounting rule, submodule pin
or production opt-in changes follow from this reconciliation. Evidence:
`docs/tasks/PEER-COLLAB.md`, R0907 and the later records named above.


### Keep queued VM grants within the original guest cut

The original Node guest clock starts before spawning its fixed source broker.
The fixed broker now sends `RB-GUEST-CLOCK-1` followed by a newline after capturing
its original typed startup time, before reading preparation or opening prepared
VM inputs. Node consumes this bounded data under its unchanged startup/work
cuts, then encodes the remaining whole milliseconds from its actual guest cut.
Python applies that duration to its earlier local start. Startup and transport
may shorten usable time; they cannot add their delay back into the envelope.

This repairs an actual native failure. With a two-second interpreter delay, a
broker paused after readiness accepted a queued original grant after Node's
five-second guest cut and launched a real QEMU VM. The observer first required
an actual in-cut VM, then matched the late child's executable, direct parent and
VM arguments. Version queries and interpreter envelopes were excluded. The
failed attempts consumed exact broker/VM cleanup and retained the full original
root charge, absent key and empty outer events before their safety assertion.

The repaired in-cut arm still launches the original VM. The late arm queues the
fresh original grant while the broker is stopped, resumes it after an independent
upper bound on the Node cut, and requires the broker to exit before parent EOF
without starting a VM. An unresolved process-observation deadline fails rather
than being counted as refusal. No source/provider grant or accounting release
is issued by this control. It changes no production scheduling interface.

Provider lifetime in the private frame is the shorter of its original policy
ceiling and remaining guest time. Thus an operator's valid equal guest/provider
ceilings remain valid after startup consumes time. The Node policy owner keeps
its original ceiling; no copied frame can extend it. Static policy/path refusal
still occurs before spawn. Public data-only frame methods and the legacy
preparation families retain their behavior; their separate socket repair is
still owned at4.4.6.

| Preface | Sender before preparation | Original cut retained by Node |
| --- | --- | --- |
| `RB-GUEST-CLOCK-1` plus newline | Fixed source broker, before VM preparation/execution | Guest work bounded by configured guest and original root time |
| `RB-SOURCE-CLOCK-1` plus newline | Fixed source producer, before provider preparation | Original per-call/source cut |

These are causal data markers, not timestamps, creator authentication, admission
or spending grants. Each original Node owner still performs its actual fresh
grant checks. The two separate controls qualify their respective native
boundaries; neither result substitutes for the other.

```bash
python3 -B scripts/project_env.py env \
  REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/QUALIFIED_ID \
  cargo test -p reasonbraid-node --test worker_delivery -- --exact \
  guest_native::bound_guest_native_original_guest_clock --ignored --nocapture
```

At R0909 the original Node/VM/source/TLS exchange, source-clock arms, bounded-
preface controls, public frame compatibility and early inherited-descriptor
refusal also passed after this repair. That selected macOS/arm64 guest-clock
result did not qualify Linux, full verification or an original outer goal.
R0936 later closes the supported source/legacy/raw safety collection and
R0937–R0938 add original outer fixture proof. Remaining serial and full CI/API/
remote/operator gates keep their current owners. Evidence:
`docs/tasks/PEER-COLLAB.md`, R0909 and later records above.


### Serial queued grants retain the original guest cut

R0977 separately composes that clock with actual serial startup, parent and
protocol3 grant. The two-second fixed interpreter delay and original five-second
Node guest ceiling stay unchanged. Its in-cut calibration observes an actual
QEMU before that original cut. The late arm stops only the exact owned broker
after readiness, queues the original fresh grant while Node time is live, then
resumes after an independent upper bound on the original cut. No VM starts.
The wrapper observation precedes its delay, so readiness time cannot renew the
envelope. Source/provider key access and grants remain absent; the test removes
only its own synthetic key before startup. Actual guest/VM cleanup, original
scope/binding/full parent charge and no accepted Call/final/terminal are retained.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_original_guest_clock \
  -- --ignored --nocapture --test-threads=1
```

The shared original one-call clock arms pass again. This is selected supported
macOS/arm64 monitored guest-root evidence, not source/frame-cut, provider usage,
outer-goal or other-host qualification. Serial source/frame cuts and remaining
input/capacity/compat/formatter/full gates retain their owners. R0977 records the
actual receipts and scope.

### Coupled cancellation after the original source POST

The selected native cancellation control now observes an actual original QEMU,
receives the original VM Call and launches the original fixed source. An owned
TLS1.3 server independently receives that Call's exact body digest and synthetic
Authorization POST, then withholds its response. Only after that arrival does
Node freeze the original guest uncertainty intent, close guest control and
record outer outcome_unknown while the original source loan remains held.

The test explicitly finishes the original source and consumes its exact child
wait before releasing the server response. It then records the stopped call as
OutcomeUnknown, consumes the original guest/broker child and observes the earlier
QEMU gone. Both TLS server threads and the helper process are consumed. Exactly
one POST is observed; there is no invented completion, Unused fact, retry,
terminal event or local root refund. Reborrowing uncertainty and later returning
to the original outer owner preserves the first evidence and time.

The test-only `held-armed` fixture waits for one fixed arm byte at source Ready,
after VM startup. Its arrival wait remains3s and response hold remains1s; EOF
still releases on failure or shutdown. Guest18s and source2s limits remain
unchanged. Existing positive and simple-worker held modes keep their behavior.
This is selected supported macOS/arm64 proof, not hostile-descendant cleanup,
actual central/PG, restart, Linux or a general known outer-result proof. See
`docs/tasks/PEER-COLLAB.md`, R0911.

### Original pending VM cleanup keeps inputs and causes

A selected original native control now extends held-POST cancellation through
pending VM cleanup and interrupted recovery. The original Node/VM/Call/source
chain reaches its independently observed TLS1.3 POST before cancellation. A
test-only isolated interpreter driver runs the unchanged fixed broker main and
injects one pre-signal cleanup refusal and one recovery KeyboardInterrupt.
These are labeled injected failures, not observed operating-system failures.

The same actual QEMU Child and image, Call, CA, profile and work descriptors stay
held across all three cleanup entries. The broker joins before recovery. The
third entry uses the unchanged original owned reaper: real TERM/KILL attempts
precede exactly one consumed wait, with successful cleanup confirmation and no
observer/reaper errors. Images close only afterward; original local Call/outer
input descriptors remain held through that release. Both exact injected cause
objects and the original pending child/cleanup_unknown receipt survive in the
retained coordinator errors. No execution result or observation is promoted.

The Node side still consumes the exact source wait before releasing the held
TLS response, records source OutcomeUnknown after admission closure, and consumes
original guest/VM/TLS/helper ownership. Exactly one POST, first outer uncertainty
evidence/time, empty terminal queue and full local root charge are retained.
Guest18s, source2s, arrival3s and response-hold1s limits remain unchanged. The
production child environment allowlist and original stdio/source invocation
remain intact; the private facts path is only a fixed test-wrapper argument.

With `REASONBRAID_NATIVE_GUEST_ARTIFACTS` set to an existing qualified repository-
relative artifact directory, select the control with:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::bound_guest_native_original_pending_cleanup --ignored --nocapture
```

This is selected macOS27.0.1/arm64/Python3.14.7 proof. It does not establish
hostile-descendant confinement, hard/tree resource guarantees, actual central/PG,
restart, Linux, a known outer result or trusted adapter opt-in. Evidence and
retained failed driver qualifications: `docs/tasks/PEER-COLLAB.md`, R0915.

### Fresh execution authority after original readiness

Original source-broker readiness prepares protected inputs but does not permit
VM execution. A selected native control now checks the next boundary against
actual local journal scope closure and tenant-epoch revocation after Ready.
Each arm uses its original worker/turn, configured guest5s/provider2s and one
execution-grant attempt; no command, scope, deadline or replacement permit is
supplied by the caller.

| State after original Ready | Fresh execution grant | Workload entry and actual VM | Accounting/cleanup |
| --- | --- | --- | --- |
| Original scope/epoch still live | Published once | One persistent entry; actual permitted QEMU observed | Original guest/VM consumed; full parent reservation retained |
| Original scope durably closed | Refused with original HostBudgetError for closed scope | No entry/VM/provider connection after exact guest wait | Attempt claimed, grant unpublished; original holds/root unchanged |
| Local tenant epoch advanced beyond cached allow | Refused with original stale/refused cached-authority error | No entry/VM/provider connection after exact guest wait | Attempt claimed, grant unpublished; original holds/root unchanged |

A test-owned public QEMU CLI wrapper records `-kernel` workload entry immediately
before exec of the installed tool. The permitted arm calibrates that persistent
marker and the actual VM observer. Denied arms check marker absence after the
original broker exits and is reaped, so a late workload cannot hide behind a
single process snapshot. Original provider and denied gateway connection canaries
remain untouched, and no durable call hold, terminal event or local refund is
created. The wrapper supplies test observations only; the production environment
allowlist, source/stdio and grant code remain unchanged.

With the existing qualified repository-relative artifacts selected through
`REASONBRAID_NATIVE_GUEST_ARTIFACTS`, run:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::authority::bound_guest_native_execution_authority --ignored --nocapture
```

These are owned local journal/epoch transitions on the selected native macOS
profile, not actual central/PG issuer or revocation delivery. The preparation
certificate is synthetic and no provider grant/TLS completion is exercised here.
The original source-ready/provider-grant proof is described next at `.4.4.5.6.1.2`.
No known outer outcome, hostile-tree/hard guarantee or adapter opt-in follows.
Evidence: `docs/tasks/PEER-COLLAB.md`, R0916.

R0987 qualifies the same fresh execution boundary through actual serial startup
and the original serial controller. Its live arm publishes one original grant
and the public QEMU wrapper records actual workload entry; the original VM is
observed and consumed. After Ready, local scope closure or epoch revocation
instead returns the exact original authority error, keeps the attempt claimed
and grant unpublished, and permits no late VM marker or provider/gateway
connection after exact guest wait. Original scope/binding/holds and full parent
charge remain, with no source Call, outer terminal or refund.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_execution_authority \
  -- --ignored --nocapture --test-threads=1
```

The original one-call three-arm authority collection passes again. This is
selected local journal/epoch evidence, not actual central/PG authority delivery.
The certificate remains synthetic and no provider grant/TLS request is made.
R0987 also replays existing raw compatibility: nine actual raw-main preparation/
rights/EOF cases and six original public Node bytes/rights/exec/peer-exit cases.
Their exact original owners and full holds remain; native NotConnected57 stays
visible before explicit original cleanup. These fresh results do not turn raw
CLI data into managed origin or an outer outcome. Earlier source/legacy controls
retain their individual scopes. R0987's task record links the actual receipts.

### Fresh provider authority after original source readiness

The provider boundary now has its own selected original native control. The VM
has already started, its original Call has been received, and the original fixed
source is Ready with its reserved hold. The source still needs its one fresh
Node marker/grant before any provider POST. All three arms use the same valid
owned TLS fixture, guest18s and source2s policy.

| State after original source Ready | Grant/Dispatch | Actual provider/fact result | Outer accounting |
| --- | --- | --- | --- |
| Original scope/epoch live | Original grant and Dispatch once | One TLS1.3 POST, completion and original Completed fact; synthetic usage only | Full parent reservation retained; no terminal |
| Original scope closed | Exact original closed-scope refusal before Dispatch | No POST; stopped original no-grant proof records Unused | Original outer uncertainty/full parent retained |
| Local epoch advanced beyond cached allow | Exact original stale/refused-authority error before Dispatch | No POST; stopped original no-grant proof records Unused after revocation | Original outer uncertainty/full parent retained |

Refusal stays in the original GrantFailed producer/hold owner. A repeated
controller grant reports that same phase; the original refusal remains present
through direct source cleanup. The unused-call fact is produced only by the
original stopped owner's resolver, which rechecks fixed source/runtime/input
custody and canonical binding. Neither an absent marker nor an exit status is
used on its own as unused-work proof, and no caller supplies usage or a receipt.
Late metadata records reopen no admission and release no parent reservation.

The control then consumes original guest/QEMU/TLS/helper ownership and verifies
empty terminal/control-plane queues. Actual QEMU is observed before the provider
boundary and gone after cleanup. The positive arm completes through the same
TLS/provider path and source2s cut, so invalid transport or fixture material
cannot supply the denial result.

With `REASONBRAID_NATIVE_GUEST_ARTIFACTS` selecting existing qualified repository-
relative artifacts:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::authority::bound_guest_native_provider_authority --ignored --nocapture
```

This completes the scoped local execution/provider fresh-authority lane. Local
journal/epoch changes are distinct from actual central/PG issuer and revocation
delivery. No real provider, known outer goal, hostile-tree/hard guarantee, Linux
qualification or adapter opt-in follows. Protected source/permission/version and
configured-cap controls remain next. Evidence: `docs/tasks/PEER-COLLAB.md`, R0917.

### Changed original source work stays unresolved

The selected native work-custody control reaches actual VM/Call/source Ready
before changing the original producer's work directory. One arm gives an
equal-content replacement a new identity; another changes the original directory
from private mode0700 to0755. Node's own held-work guard refuses the one grant
attempt before Dispatch or provider bytes. Repeating the controller grant keeps
the original refusal and producer owner.

After exact source cleanup, `record_fact()` returns `FactRecordFailed` with
`stopped source custody changed`. The original stopped owner and prior grant
cause remain available. There is no Unused fact: a no-grant proof also needs
unchanged original fixed source/runtime/work custody through the stopped
lifetime. Neither zero POSTs nor child exit supplies that proof. The control
preserves the changed namespace rather than restoring it to obtain a fact.

Original outer uncertainty, the full per-call hold and full parent reservation
remain. Guest/VM/TLS/helper cleanup is consumed and no terminal event is emitted.
The same source2s policy has a valid TLS positive that completes one original
POST, response and source fact. This distinguishes the refusal from broken TLS
or an unusable provider path.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::custody::bound_guest_native_source_work_custody --ignored --nocapture
```

Use the existing qualified repository-relative guest-artifact selection as in
the native examples above. This is selected macOS native proof, with synthetic
TLS/provider usage. It does not qualify profile/body/CA churn, other hosts,
hostile descendants, hard resource guarantees or a known outer result.
Evidence: `docs/tasks/PEER-COLLAB.md`, R0918.

R0983 adds actual serial source-work controls with the qualified completion
image. The valid arm reaches one real source/TLS completion, consumed3 and final
observation. After actual source Ready, either an equal-content replacement work
directory or changing its mode0700 to0755 refuses the original grant before
Dispatch. A repeat grant call retains that refusal. Actual source cleanup then
leaves the stopped owner and original grant cause available alongside the
resolver's `stopped source custody changed` refusal. No call fact is minted;
full call maxima, outer charge and uncertainty stay held, with no POST or
terminal event. The changed namespace is preserved throughout this proof.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0e083a8a6b614050a2ea8905d50d68f2 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_source_work_custody \
  -- --ignored --nocapture --test-threads=1
```

The first positive calibration timed out waiting for guest Ready before grant
or work mutation. A bounded temporary trace subsequently observed preparation
and Ready publication at4.29–4.63s inside the unchanged five-second readiness
bound. That later pass does not establish the first timeout's exact internal
cause. R0985–R0986 qualify the original cutoff and repair future failure diagnostics;
no fixed startup latency or retrospective cause for that first timeout is
claimed. Its temporary call trace is absent; work controls now use the bounded
preparation observer described below. R0983's record distinguishes the failed,
diagnostic and final native runs. All results remain selected local macOS/arm64 monitored/
synthetic evidence; broader verification and operator opt-in keep their owners.

### Bounded readiness calibration retains the original cause

R0985 adds two preparation-only serial controls using the original Node startup
cut and actual fixed main. The normal arm reaches Ready with no execution grant.
The delayed arm first completes real GuestSession preparation, including the
full held-FD pin of its fresh1GiB disk, then adds a fixed labeled5.1s delay before
Ready can be published. Node reports the actual TimedOut result at5.003s from
launch request. Its original fifteen-second guest work lifetime and parent
reservation are not renewed. This delay models preparation latency; no clock,
read result, readiness frame or source permit is supplied to product.

The original readiness Result, including its actual I/O error, remains through
explicit cancellation and exact direct-child finish. The delayed child exits1;
the normal pre-grant child exits0. Both join the sole reader and finish original
startup with both slots unclaimed and closed. No execution grant is received or
taken, no VM marker appears, and no source/provider work or terminal event
follows. The synthetic key is absent throughout. Actual preparation takes1.72–
1.79s in this run, with1.35–1.36s of disk verification; these are observations,
not startup latency guarantees or replacements for the original bound.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_readiness_cut_custody \
  -- --ignored --nocapture --test-threads=1
```

This establishes the unchanged finite readiness mechanism and actual cleanup
under a labeled delay. R0983's first untraced timeout still has no exact internal
timeline. Passing later runs cannot reconstruct it. R0986 qualifies durable failure diagnostics on that
original source-work exchange path. R0985's receipts belong to child6.1.1 and
R0986's to child6.1.2; historical first-failure timing remains unknown. Broader native/full/API/remote/operator gates and
all monitored/synthetic qualification limits remain.

R0986 fixes the original source-work exchange's early readiness assertion. It
retains the actual first Result and elapsed time, records original outer
uncertainty and consumes original guest wait and TLS-server cleanup before
reporting an unexpected failure. Serial work controls now retain bounded
preparation/disk-pin observations from the fixed main. This supplies no retry,
new grant or startup-time extension; an unexpected refusal still fails.

Two fixed-delay controls exercise that exact exchange. Both report the original
TimedOut at about5.002s, actual guest exit1, joined reader/finished startup,
unclaimed closed slots, no execution or VM, zero Call/hold/source/POST and full
unresolved parent charge. The TLS server starts and stops with no requests;
this refusal arm is not a successful TLS exchange. Normal serial work retains
its valid completion-image source/TLS calibration and both work refusals.

The second delayed control deliberately leaves the timeout unexpected. Only
after actual cleanup and all custody/no-work checks does it write a bounded
local test receipt and fail with Rust test exit101. Its outer control requires
both that status and the receipt. The overall collection passes because it
observed this expected refusal; a different early failure or missing receipt
fails the collection. The receipt is test data, never runtime authority.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_source_readiness_failure_custody \
  -- --ignored --nocapture --test-threads=1
```

This closes the scoped diagnostic gap with an explicit historical limit: no
available record can reconstruct R0983's first internal timeline. It establishes
future failure reporting/cleanup and labeled bounded behavior; it does not
claim that host contention caused that first failure or guarantee readiness
under arbitrary host load. Fresh root/scoped compatibility6.2 and formatter/
full/API/remote/operator gates remain. R0986 retains all actual receipts.

### Original Call-to-source input preparation

After an actual original VM emits its first Call, selected native controls
replace the original profile, canonical request body or CA with identical bytes,
change the profile from mode0600 to0644, or change its format version1 to2.
The source's actual preparation paths come from its original `Prepared.config()`;
template work or equal labels cannot substitute for the Call's work directory.

All five arms fail source readiness before a provider grant or Dispatch. A
test-only observer runs the unchanged fixed source main, argv and stdio, counting
entry into its Python-runtime, provider-runtime and credential constructors and
the credential lease's actual read count. All four observations are zero for
each refusal. The valid TLS positive records one of each and completes the
original source/provider exchange under the same guest18s/source2s policy.
These zeroes concern the source session; the original Node and guest have
already prepared their runtimes and started a VM.

The original Call is published before its source leases. Depending on timing,
changed custody may refuse at the original sender or at the source receiver/
session. This control qualifies that original chain's refusal before source
runtime/key use; it does not claim which reader wins every race. Actual VM
presence is observed before mutation, because the refusal itself can cancel and
join that VM before a later census. The observed PID must be gone after cleanup.

The controller retains the source readiness error, consumes its exact child,
and asks the original stopped resolver for a no-grant fact. Here fixed source,
interpreter and work-directory custody remain intact, and the resolver records
Unused. This differs from changed work-directory custody above. Full original
call maxima and parent reservation remain held; original outer uncertainty
does not become a known goal or a refund. Guest/VM/source/TLS/helper cleanup is
consumed, with no POST or terminal event in refused arms.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::custody::bound_guest_native_source_input_preparation --ignored --nocapture
```

This uses the existing repository-relative qualified-artifact selection. It is
focused macOS native proof with synthetic TLS/provider usage, not queued-grant
redemption, other-host/full-suite, known outer result or hard/tree qualification.
Evidence: `docs/tasks/PEER-COLLAB.md`, R0919.

R0981 separately qualifies the opened-source boundary through actual serial
startup/VM/Call/source ownership. Its completion-image positive makes one actual
TLS call and records known source/consumed3/final, with each source-session
runtime, transport, credential-entry and credential-read counter1. Equal-byte
profile/body/CA replacement, unsafe profile mode and version change each refuse
source readiness with all four counters0 and no observer error. These zeroes
concern source-session construction; the Python process and Node/guest runtime
have already started. No source grant, Dispatch or POST follows the refusal.

The actual source owner and readiness cause remain through direct wait and the
original resolver's Unused fact; fixed runtime/work custody and full held maxima
stay intact. Actual guest/VM/TLS cleanup and full outer charge/no terminal remain.
The same original sender/receiver race limits apply. The original one-call six-
arm collection passes again with the stronger observer-integrity check.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0e083a8a6b614050a2ea8905d50d68f2 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_source_input_preparation \
  -- --ignored --nocapture --test-threads=1
```

This is selected local macOS/arm64 monitored/synthetic preparation evidence.
Capacity/compat and formatter/full/API/remote/operator gates keep separate
owners; no completed outer goal, billing or hard/tree result
follows. R0981's task record retains the actual receipts.

### Queued provider grants recheck original inputs

A ready source has already prepared its public runtimes and read the protected
credential. Selected native controls now pause that exact original unreaped
source, let Node commit Dispatch and write its one valid grant, replace the
original profile/body/CA with identical bytes, then resume it. The original
grant, source2s cut and all owners stay in place; no replacement request, scope
or deadline is supplied.

All three changed-input arms refuse through the actual source session's input
check while its deadline and cancellation state are live. Its original child
exits before Node closes parent control, with at least500ms left on the earlier
conservative source bound. This prevents expiry or parent cancellation from
supplying the no-POST result. The same pause/grant path with unchanged inputs
completes a valid TLS POST, response and original source fact.

| Boundary | Refused arms | Durable call accounting |
| --- | --- | --- |
| Original source Ready | Runtime/key preparation already occurred once | Original pending hold retained |
| Valid grant queued while original child is paused | Node commits Dispatch before input replacement | Dispatch retained even though no POST follows |
| Original child resumes with changed custody | Live input check refuses; source exits before parent EOF | Completion collection fails; exact original cause/child retained |
| Original stopped resolution | No usage/completion and a potentially delivered grant | Dispatch → OutcomeUnknown; full parent charge, no terminal or retry |

The bounded test-only observer reports one original source runtime preparation
and credential read in every arm, one live session refusal in each changed arm,
and no observer error. Zero subsequent provider requests does not mean zero
credential reads, and it cannot turn an admitted grant into Unused. Original
guest/VM/source/TLS/helper cleanup is consumed before assertions finish.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::custody::bound_guest_native_source_queued_input_custody --ignored --nocapture
```

Use the existing qualified repository-relative artifact selection. This remains
selected macOS native proof with synthetic TLS/provider usage. It supplies no
known outer goal, actual central issuer, Linux/full-suite, hard/tree guarantee
or trusted adapter opt-in. Evidence: `docs/tasks/PEER-COLLAB.md`, R0920.

R0982 exercises this same paused-source/queued-grant boundary through the actual
serial root. Four fixed controls use the qualified completion image. The
unchanged arm records a real TLS completion, canonical source fact, consumed3
and final observation. Profile/body/CA replacement each records exactly one
live source-session refusal and exits with at least500ms left before the
conservative original source cut. Runtime/transport/credential preparation and
credential read have already occurred once in every arm; observer errors stay0.

Each refusal preserves the original admitted grant, source owner, completion
failure and stopped prior cause. Dispatch becomes OutcomeUnknown with the full
hold, no POST, consumed publication, next slot, final observation or retry.
Actual source/guest/VM/TLS cleanup and full outer charge/no terminal are checked.
The shared original one-call four-arm collection remains the direct regression.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0e083a8a6b614050a2ea8905d50d68f2 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_source_queued_input_custody \
  -- --ignored --nocapture --test-threads=1
```

This is selected local macOS/arm64 monitored/synthetic queued-input evidence.
Capacity/compat, formatter/full/API/remote and operator gates remain separate; no known outer goal, billing or hard/tree qualification follows.
R0982's task record retains the actual native receipts.

### Original guest input checks before VM entry

The selected original guest control pauses its exact child after Ready, lets
Node publish a valid execution grant, changes protected inputs, then resumes
that child. Equal-byte runtime-profile/provider-profile/CA replacement and unsafe
runtime-profile permissions must still refuse before actual QEMU entry. Node's
`execution_grant_published()` remains true: full local send is not VM consumption.

The first native run found a real runtime-profile gap. Its replacement arm
entered actual QEMU with no input-check refusal. `QualifiedProfile` had closed
the runtime-profile file after parsing, and later checks covered only retained
directories/assets. It now retains the original read-only file, binds its bounded
read to a metadata stamp, and compares held/named file state at every existing
profile check. ExitStack retains that FD through consumers and releases it on
failure or normal cleanup. The original publisher pins, optional preparation
cut, late metadata access and public receipt schema remain unchanged.

The repaired selected control has a real QEMU positive through the same pause/
grant path. Each changed-input arm produces a live guard refusal, exits before
parent EOF with at least500ms left on the earlier conservative guest bound, and
leaves no QEMU `-kernel` entry marker after exact original child wait. A test-owned
public CLI wrapper records that marker before exec of the installed QEMU; the
positive must produce exactly one marker and an actual observed VM. Sampled
process absence alone supplies no no-entry proof.

No forbidden gateway/provider connection, Call, provider hold/Dispatch or guest
execution observation is created in refused arms. Original outer uncertainty and
the full parent reservation remain, with no terminal event. Original guest/
VM/helper cleanup is consumed. The positive stops after actual VM entry; it is
not a completed VM/provider run. Its preparation CA is synthetic, so the earlier
valid TLS source controls remain separate evidence.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::custody::bound_guest_native_execution_input_custody --ignored --nocapture
```

Use the existing qualified repository-relative artifact selection. The focused
file controls additionally reproduce then repair replacement, same-size version
change and unsafe-mode acceptance, with held FD/noninheritance/closure checks.
This completes only the selected protected-input lane: no hostile-host snapshot,
hard/tree guarantee, known outer goal, actual central issuer, other-host/full-suite
qualification or opt-in follows. Details:
`docs/decisions/2026-10-28_original-runtime-profile-file-is-held-through-consumption.md`;
evidence: `docs/tasks/PEER-COLLAB.md`, R0921.

R0980 separately composes those protected inputs with actual serial startup/
parent/protocol3 execution. The exact Ready broker is paused, its fresh original
grant is queued, then an equal-content runtime/provider/CA replacement or unsafe
runtime mode is introduced. After resume, each actual live guard refuses before
QEMU entry with at least500ms left on the original conservative cut. No entry
marker, actual VM, forbidden gateway/provider connection, Call hold/source or
final observation appears. Original scope/binding, actual guest wait and full
parent charge remain. Grant publication stays true; it does not certify input
consumption. The valid serial arm observes a real VM/one marker, then consumes
cleanup. The shared original one-call five-arm collection passes again.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_execution_input_custody \
  -- --ignored --nocapture --test-threads=1
```

This is selected local macOS/arm64 monitored input-guard evidence. Its synthetic
preparation CA and VM-entry calibration do not prove a completed VM/provider
run or hostile-host snapshot/hard/tree safety. Serial opened-source4.2, queued
source/work, capacity/compat and formatter/full/API/remote/operator gates remain
separate. R0980 records the actual native receipts.

### Configured canonical request and output ceilings

The original guest receives its host-selected call maximum as preparation data.
After its actual VM request is validated and normalized, `GuestBrokerCall`
compares canonical request bytes and `max_output_tokens` with that maximum
before staging a body or publishing a Call. Node's own offer parser also checks
those extents; the original fixed guest can refuse earlier.

For generic broker input, an omitted output limit retains the profile's
2048-token default. Selected native controls exercise those configured limits through the same
guest18s/source2s path and valid owned TLS fixture:

| Host-selected maximum | Actual canonical request | Result before provider work |
| --- | --- | --- |
| Request131072B/output2048 tokens | Allowed original SDK request, normalized output2048 | One original staging/publication/source and TLS POST/Completed fact |
| Request1B/output2048 tokens | Canonical request exceeds1B | Exact original cap refusal; staging/publication0, no accepted Call/hold/source/Dispatch/POST |
| Request131072B/output2047 tokens | Original normalized output2048 | Same pre-staging refusal and no provider work |

An actual retained `TaskInput` containing validated version-1 work or version-2
context DATA has a
bounded default suitable for real thread work: when the CLI omits its output
limit, a smaller original host maximum becomes that default. A2000-token
work allowance therefore stages an implicit2000-token request. The already
strictly validated frame is filled and revalidated before staging; participant
input is unchanged. An explicit larger request is refused. A larger host maximum
keeps the existing2048 profile default, and generic behavior stays as shown
above. This DATA normalization creates no Node origin, call grant, extra
budget or permission to execute. Original startup/file/source custody and fresh
Node checks remain mandatory.

Actual private-file/FIFO controls exercise both validated Task versions at host
maxima1/2000/2048/3000 and retain explicit1999/2000 values while refusing
2001/3000 under host2000. Generic smaller-default refusal remains. Previously
a version1 Task with an omitted limit was also refused below2048. That bounded
input incompatibility is repaired: the controls fail on the old condition and pass after the
narrow normalization repair. Input bytes, original FIFO/CA/cut/cancel/once
ownership and credential boundaries remain unchanged. The current legacy Task
Native public-path counterfactual also passes: under the original2000 cap,
actual held-POST INT/TERM runs finish with one completed terminal and service
answer. The earlier Native failure exposed only a source EOF, not its original
worker exception; no historical cause is attributed. FIFO controls alone prove
staging and bounds, not a Node permission or VM result.

A test-only observer records numeric canonical extents, actual transmitted
maxima and original constructor/staging/publication entry counts. It supplies no
request bytes, constructor result, grant or receipt. The positive calibrates its
counts through an actual completed TLS path; each refused arm has one original
canonical-limit refusal. Actual QEMU entry is observed through the calibrated
public CLI marker in all three arms, so these refusals exercise a real VM request.

Original guest/VM/TLS/helper cleanup is consumed. Refusal creates no per-call
hold; original outer uncertainty and the full parent charge remain, without a
terminal event. Configured output tokens bound the requested output extent;
these parser/request controls do not establish a hard input-token meter,
provider billing measurement, process-tree guarantee or known outer goal.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::policy::bound_guest_native_canonical_caps --ignored --nocapture
```

Use the existing qualified repository-relative artifact selection. These are
selected macOS native controls, with synthetic TLS/provider usage. Model/endpoint
selection and actual one-call exhaustion remain separate; no other-host/full-
suite/actual-central qualification or adapter opt-in follows.
Evidence: `docs/tasks/PEER-COLLAB.md`, R0922.

R0975 separately qualifies both negative ceilings through the actual serial
startup/main/VM and the unchanged canonical Call predicate. The fixed observer
accepts exactly the original one-call or serial main and returns all constructor
results unchanged. Each serial arm observes actual QEMU entry and one cap refusal
before staging/publication, with no accepted Call, hold, source, Dispatch or POST.
Actual guest/VM/TLS cleanup and full outer charge remain. Shared original one-call
allowed/request/output native controls pass again, including the valid TLS path.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_canonical_caps \
  -- --ignored --nocapture --test-threads=1
```

This adds selected serial cap evidence with the same metering/outer-outcome limits.
Serial endpoint/model5.2, cuts/protected inputs/capacity/compat and formatter/full/
API/remote/operator gates remain separate. Details: R0975's task record.

### Fixed endpoint and model policy

Provider intent can describe a canonical DNS HTTPS route, but the fixed
synthetic guest/source family accepts only its configured fixture endpoint.
Its original `GuestBrokerInputs` checks that endpoint before constructing a
guest session. The actual VM request must also name the original protected
profile's model; `ValidatedRequest` refuses a mismatch before canonical staging
and Call publication.

Selected native controls now verify both boundaries. All arms admit an original
private host-selected profile before any guest/source lease opens. Its settings
match the independent valid TLS fixture baseline except for the deliberate
endpoint or model change. No received profile/capsule is replaced or treated as
authority, and the server's baseline profile remains intact.

| Host-selected policy | Original refusal point | Actual forbidden work |
| --- | --- | --- |
| Valid fixture endpoint/model | Same actual VM/source/TLS exchange completes | One allowed POST/Completed fact |
| Alternate well-formed HTTPS endpoint | Exact fixed-endpoint refusal during original preparation | GuestSession/VM/Call/source/POST0 |
| Alternate valid model name | Actual VM request produces one observed model mismatch and typed refusal | Staging/Call/source/POST0 |

The test-only observer preserves constructor results and records only static
refusal classes, counts and a mismatch boolean. The calibrated public QEMU
marker is absent for endpoint refusal and present for the actual model request
and positive. No connection is made to the alternate endpoint. Both refused
arms consume original guest/VM/TLS/helper ownership, create no call hold, retain
outer uncertainty/full parent reservation and emit no terminal event.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::policy::bound_guest_native_model_endpoint_policy --ignored --nocapture
```

Use the existing qualified repository-relative artifacts. The positive actually
completes TLS through the same selected-profile path, so invalid fixture
material cannot supply a policy refusal. This is selected macOS native,
synthetic provider proof, not arbitrary endpoint support, real provider billing,
hard/tree guarantees, actual central issuer or known outer outcome. Actual
one-call exhaustion remains separate. Evidence: `docs/tasks/PEER-COLLAB.md`, R0923.

R0976 adds a separately calibrated actual serial collection. On the fixed
completion image, the selected-profile positive completes one original source/
TLS call, actual source wait/canonical Completed, consumed3 and final observation.
The source controller remains held through that observation. Alternate endpoint
refuses before GuestSession or VM; model mismatch reaches the actual VM request
then typed refusal before staging, Call publication, source or POST. Actual VM
markers distinguish those boundaries. No alternate endpoint network is enabled.
Both negatives retain full outer charge and actual cleanup without a terminal
result. The shared original one-call positive/model/endpoint collection passes
again on its default image, preserving the independent TLS calibration.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0e083a8a6b614050a2ea8905d50d68f2 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_model_endpoint_policy \
  -- --ignored --nocapture --test-threads=1
```

These are selected local monitored/synthetic results, not arbitrary endpoint or
billing/hard/tree/central/outer-goal qualification. Actual serial cuts5.3,
protected inputs/capacity/compat and formatter/full/API/remote/operator gates
remain separate. Detailed evidence is in R0976's task record.

### One original call, then fixed refusals

The selected native exhaustion control completes its first original VM/Call/
source/TLS exchange, then observes the existing guest send more frames on the
same original inference channel. The configured call allowance is1 even though
the enclosing Node scope has room for another call. The original broker writes
only its fixed exhausted response for later frames.

The test-only wrapper observes the unchanged refusal service's original counters:
one request/response existed on entry; two later complete frames and two fully
written fixed FIFO refusals follow in this run. During that service there are
zero new Call, validated-request, staging or publication entries. The final
canonical held sum equals the original one-call maximum, and the independent
TLS fixture still observes exactly one POST. Its original facts remain exactly
Dispatch → Completed. No expected-program or console assertion substitutes for
observing those extra frames and completed writes.

All original source/guest/VM/TLS/helper cleanup is consumed. Full parent charge
and empty terminal queues remain: a completed per-call fact does not choose an
outer goal. Extra frame/refusal I/O still consumes work; zero new provider calls
does not mean zero time, CPU or other unmetered cost. Complete FIFO write is also
distinct from guest receipt, and this selected run does not exhaustively qualify
the service's16-frame ceiling or hostile descendants.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::policy::bound_guest_native_one_call_exhaustion --ignored --nocapture
```

Use the existing qualified repository-relative artifacts. The first valid
source2s/TLS completion calibrates the same guest18s live path before its refusal
leg. This closes the scoped source-family native lane only. Legacy socket repair,
original outer-result proof and broader verification remain below; no trusted
opt-in or all-host qualification follows. Evidence: `docs/tasks/PEER-COLLAB.md`, R0924.

### Managed legacy pipes and raw compatibility

The older managed fixture, guest-preparation and standalone broker paths now
select separate fixed managed mains and original directional data pipes:

| Original managed path | Current held fixed main | Control flow |
| --- | --- | --- |
| Untouched pending control → `prepare_fixture().launch()` | `harness_managed_fixture_worker.py` | Fixed startup socket0, then pipe preparation/ParentWatch |
| Private guest control → `prepare_sources()`/`launch()` | `harness_managed_guest_worker.py` | Fixed startup socket0, then pipe preparation/unarmed ParentWatch |
| Private guest control → `prepare_broker_sources()`/`launch_broker()` | `harness_managed_guest_broker_worker.py` | Fixed startup socket0, then pipe preparation/unarmed GuestNoticeParent; preparation only |

Each main requires isolated `-I -B -S` execution with no arguments, checks
quiescent stdio, and adopts the original pipe pair once. Before reading
preparation, the fixture emits `RB-SOURCE-CLOCK-1` plus newline; guest/preparation
and standalone broker emit `RB-GUEST-CLOCK-1` plus newline. Node samples remaining
time only after the preface. No timestamp, caller cut, FD/command/role selector
or active socket fallback is accepted. The prefaces authenticate no launcher and
grant no work. Managed fixture control must still be untouched; guest endpoints
remain private. Failed pipe creation retains the original owners, and the actual
launch builder owns moved stdio before spawn can fail.

Typed guest preparation selects the held write end for readiness and retains
the factory's original start across preparation waiting. It joins its sole
reader before closing read custody; an unconfirmed join retains that borrow.
Simultaneous preparation and cleanup errors retain both original exceptions.
Focused Python entry controls use actual stdio/factory/pipes/parent readers and
EOF; their readiness session contents are simulated, not actual runtime proof.

The actual original legacy fixture clock probe first reproduced late work:
a fixed pre-exec delay shifted the old child's origin, and a grant queued before
Node's cut could produce a valid TLS POST after that cut. The repaired managed
path sends only the remaining whole milliseconds after the causal preface.
It retains the original Node configuration for grant checks rather than
re-anchoring the shortened wire duration to the earlier launch time.
Guest/broker preparation likewise uses its original guest/root cut and a later
remaining-time frame. Public frame constructors retain their explicit data
shapes; they are not runtime authority.

The same native fixture probe passes its positive arm with one valid TLS POST/
Completed call and refuses the queued late arm with no POST/OutcomeUnknown.
It observes the original unreaped child exit before parent EOF, consumes its
exact wait and the owned TLS fixture, and retains full parent charge/no terminal.
A parent observation before the wrapper delay bounds the original spawn/cut;
no remote timestamp or replacement grant supplies the result.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::legacy::bound_legacy_native_original_fixture_clock --ignored --nocapture
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::legacy::bound_guest_native_managed_control_readers --ignored --nocapture
```

Use the existing qualified repository-relative artifacts for the guest-family
control. Its observer now requires actual pipe data and zero application data
from socket0. The earlier R0925 run measured all three active socket readers;
that historical association and the separate imported/inheritable/exec-surviving
canary collection remain evidence of the original mechanism, not safe receipt
or proof that Rust imports descriptors. A retained socket at stdin0 alone does
not identify active data transport.

Public raw FD/data methods and old raw mains retain their explicit contract.
R0929 measured the original public Rust raw receiver importing rights alongside
valid readiness data, passing the canary into ordinary exec and retaining it
after its original controller and sender were consumed. A known-file observer
calibrated its visibility before the byte-only and rights cases. That historical
measurement established a real Node defect; test-process exit was never a
production cleanup receipt. Direct Python read instead of recv retained the
same mechanism and supplied no safe syscall-only alternative.

R0934 now repairs the original Node raw receiver through fixed isolation. Its
actual public FD/prepare/Ready collection accepts byte-only live, half-closed
and fully exited peers. It refuses rights traffic in all three cases. Calibrated
known-file observation finds no Node import, no ordinary exec survivor and no
retained canary handle after original control/sender cleanup. The original call
and full parent hold remain, with no Dispatch, call fact, outgoing event or
terminal result. This is focused supported-profile receiver safety, not whole
legacy, outer result, all-host or opt-in qualification. R0935 now routes shared
Python raw preparation/watchers and all three old raw mains through isolation;
selected supported-profile raw/native qualification is completed by R0936.

Pair creation stays process-free. A raw Node read launches one fixed local
Python helper for its bounded extent. Each helper borrows the actual original
endpoint without replacing the public FD, receives private byte bounds and
reads no more than requested. For example, an exact four-byte read consumes
`DATA` while leaving `NEXT` for the following read. Queued bytes remain readable
after full peer exit. Helper startup and cleanup consume the caller's original
absolute cut; they create no new preparation, grant or work lifetime.

The argument-free helper has raw stdin0, private result stdout1 and private
request/cancel stderr2. Its quiescent sole actor owns/refuses/drains every actual
native import before forwarding bytes and never execs after receipt. No Node or
concurrent worker FD census is used. Its own FD cap leaves the parent's limit
unchanged. Statuses distinguish data, partial EOF, refusal, native error and
explicitly incomplete failure evidence. Ordered complete diagnostic records
are bounded; unsupported encoding produces incomplete failure with no data.
The parent validates the exact grammar and actual exit; diagnostic labels
cannot become native exceptions, cleanup authority or spending permission.

The original Node controller stores its attempt before launch, holding the
borrow, fixed interpreter/source, private local work, both pipe pairs and builder.
It drains the bounded response before exclusive actual child wait. Resource and
exit checks, shared-mode restoration after consumption, and the original cut
precede bytes. Writers share the same mode lease; cancellation stops an active
attempt. The bare UnixStream reader implementation has been removed. Managed
directional pipes retain their current direct route.

Failed or uncertain cleanup keeps its exact attempt and the same controller/call
available to `finish_control_cleanup()`. Cleanup cannot replay readiness, signal
after reap, repeat a lost wait or infer a refund. Native `NotConnected` first
causes remain visible through explicit recovery; they are separate from actual
helper/sender consumption. Standard Rust descriptor release and Drop provide
no native close-status or cleanup receipt.

The selected Python launcher also owns an independent noninheritable reader
borrow, fixed resources and pending first causes. Its controls show that a reader
survives writer-socket close, external cleanup refuses while the reader runs,
and mode restoration follows actual helper consumption. Its actual lost-wait
control and labeled restoration/reap/close faults keep uncertainty explicit.
The Rust state control labels wait loss after the probe consumes its own helper;
it does not claim native ECHILD. Helper controls separately cover native rights
ownership/drain, FD pressure and large reports with labeled mark/close faults.

Python's shared `ControlReader` acquires the raw borrow before a watcher starts
and releases it only after confirmed thread join and actual helper consumption.
Typed managed pipe readers stay direct. Idle readiness polling starts no helper
and receives no bytes; an original work wait may therefore exceed the helper's
private guard. The fixture clock starts before its first offer read. Watchers
capture their eligible slot and frame cut before helper startup, so later arming
cannot legitimize already observed unarmed input.

Failed read/start/join/cleanup keeps actual causes and an explicit pending reader
owner. For library callers, retain `ReaderCleanupPending` and call its
`finish_cleanup()` on that same owner; it does not restart a read. Fixed mains
retain pending owners through cleanup-only recovery before exiting. Unknown
wait/start or ambiguous close remains unresolved, with no hard cleanup-time
guarantee. A failed guest call exchange cancels and joins its retained reader
before channel finish, so the peer observes EOF while original call/input
resources remain held for explicit outer cleanup. Current four-consumer native rights checks refuse without parent
imports or ordinary exec survivors. Old recv/read diagnostics are now isolated
test-only kernel baselines and do not describe current production receipt.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_raw_read_attempt.py -v
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_control_reader.py -v
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_control_readers_native.py -v
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --lib \
  control::raw_read::tests:: -- --include-ignored --nocapture --test-threads=1
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact raw_control_native::bound_raw_node_actual_rights_and_exec_collection --ignored --nocapture
```

The last command now asserts repaired original Node behavior; the R0929 defect
logs remain historical evidence. These selected Darwin/Python controls do not
establish Linux, other installed runtimes or general cleanup guarantees.
R0936 also runs all three unchanged old raw mains with actual native preparation
inputs. Each accepts preparation, announces Ready and exits0 after parent EOF.
Rights sent with preparation refuse before Ready; rights after Ready refuse
without work. The probe owns each exact direct main and uses isolated reply
reads. Original guest frame constructors retain original turn/preparation data;
standalone CLI qualification is distinct from managed launcher origin. Original
Node holds remain full, with no call facts, terminal result or provider/guest
gateway contact. The current contract and historical
measurement are in `docs/decisions/2026-10-28_raw-isolated-read-contract.md` and
`docs/decisions/2026-10-28_raw-native-byte-reads-require-isolation.md`.


Selected native managed fault checks now pass on the calibrated macOS profile.
Each original fixed main observes exactly two noninheritable FIFO ends; an
ordinary exec with descriptor sweeping disabled and no `pass_fds` sees neither
end. A real rights send through the physically held but retired bootstrap
socket refuses. A separate native private-creator test sends SCM_RIGHTS to an
actual data-pipe writer and gets `ENOTSOCK`, no bytes, with original pins/flags
unchanged. This separates original managed observations from kernel mechanism
proof; neither turns data labels into an authority or cleanup receipt.

R1217 requalifies all three original managed launches after fixed macOS exec
hygiene. Each reaches Ready while the held canary remains in the parent alone;
the parent's flags and file bytes are unchanged. Exact original direct waits
are consumed, the fixture's stopped resolver records Unused, and parent charge
stays full. Two further arms cancel prepared guest/broker workers twice, observe
original child exit before finish, consume exact waits and return the same turn
without a Call, VM/provider grant, observation, terminal event or refund.

The earlier R0928 inherited-canary refusal observations describe the previous
launcher. The test-only startup delay still uses the same original PID; the
current exclusion observation happens after Ready and parent flag restoration,
while original child ownership is retained.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::legacy::bound_legacy_native_inheritance_and_cancellation --ignored --nocapture
```

Managed routing/clock and selected native faults have focused checks. Raw Node
and Python integration6.4.2 plus selected native qualification6.4.3 now close
legacy6 on the calibrated supported profile. No opt-in, Linux/full-suite, hard/tree or
known outer-result qualification follows. Details:
`docs/decisions/2026-10-28_managed-legacy-control-and-raw-compatibility-boundaries.md`;
evidence: `docs/tasks/PEER-COLLAB.md`, R0925–R0936.

With explicitly selected qualified repository-relative guest artifacts and
the calibrated native runtime, the standalone raw-main collection is:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --test worker_delivery -- \
  --exact guest_native::raw_compatibility::bound_original_raw_mains_preparation_and_refusal --ignored --nocapture
```

Set `REASONBRAID_NATIVE_GUEST_ARTIFACTS` to those artifacts first; this selected
test refuses an absent selection. It uses real local preparation inputs without
replacing mains or sessions. It supplies no real-model, VM execution, outer
known/unknown outcome or refund proof. Whole-suite/other-host verification stays
in the later verification batch.

### Remaining original native qualification

The clock, IPC and positive source results above are focused supported-profile
proof. They do not complete every failure path, actual central issuer, restart
or outer-result obligation. The table uses task suffixes under
`PEER-COLLAB.4.3.2.2.2`; all owners are in `docs/tasks/PEER-COLLAB.md`.

| Requirement | Evidence already available | Remaining owner and scope |
| --- | --- | --- |
| Original startup and queued grants keep their cuts | Actual source/provider clock R0898, guest/VM clock R0909 and managed legacy fixture clock R0927; positive and late controls, original root retained | Focused pass on selected macOS profile; other hosts/full verification remain separate |
| Source-family exec, startup rights, active control and reply | Actual inheritance refusals/valid source exchange plus local malformed/full-table ownership controls, R0900–R0907 | Managed legacy routing/clock R0927 and selected managed faults R0928 pass; R0936 closes retained raw/native6.4 and legacy6 in the supported scope; other-host/full gates remain |
| Original public raw Node and shared Python receivers/mains | R0934/R0936 original FD/prepare/Ready byte/rights/exec/peer-exit collection; R0935 current four Python consumers and exact bytes/cuts/pending ownership; R0936 all three actual old raw mains, preparation/EOF/active-rights | Current selected raw compatibility replayed R0987; original outer fixture proof R0937/R0938 is separate from raw lifecycle data, and broader gates remain |
| Original successful VM/Call/source/TLS and completion after source exit | R0897/R0905 exchange, R0908 exited-source collection; R0937 native direct/late-known host TLS-POST fixture goal; R0938 unknown-inner refuses settlement; R0939 actual original pipe binding/body/EOF/teardown | Selected original execution/reply and outer fixture proof complete; actual serial source success and fault qualification also pass through R0987, while broader gates remain. Fixture proof does not validate generic agent goals or use console/lifecycle data as outcome authority |
| Pre-grant stop and early VM cancellation | R0896 original pre-grant EOF; source-clock cancellation records Unused; R0909 cancels an actual early VM and observes it gone | Distinct from actual outstanding-POST cancellation below |
| Coupled active VM/source cancellation after actual POST | R0911 original held-POST cancellation; R0915 extends original pending/interrupted cleanup with the same source wait/release and unknown/full-root behavior | Focused supported-profile proof; R0916–R0924 close adjacent authority/input/cap seams, while broader gates remain |
| Pending cleanup, interruption and group/wait uncertainty | R0912–R0914 preserve original cleanup causes; R0915 actual original QEMU/source with injected refusal/interruption, held descriptor pins and real cleanup before release | R0915 faults are injected; unsupported hostile-tree guarantees still refuse; broader qualification remains `.3.3.4` and later gates |
| Fresh authority, protected input and configured request ceilings | R0916/R0917 fresh grants; R0918/R0919 work/preparation; R0920 queued provider input refusal; R0921 runtime-profile repair/queued guest refusal; R0922/R0923 caps/model/endpoint; R0924 actual one-call exhaustion, calibrated positives/full root | Scoped source-family native5 complete; actual central/PG and broader verification remain separate |
| Original successful serial VM/Call/source/TLS and later tool refusal | R0964 actual capacity2/two admitted sources, known facts/consumed3/final2 and capacity4 typed-tool refusal, exact POST digests/cleanup/full outer charge | Selected local supported profile and synthetic TLS only; R0967 early final and R0968–R0987 fault/authority/input/capacity/compatibility controls pass; R0988 project formatting check passes; retained external counterexample follow-up6.5 and later gates keep their scopes |
| Original serial early final with unused slots | R0967 actual fixed completion image, capacities2/8 with one known source/consumed3/final1, exact Node/VM/TLS cleanup and full unresolved outer charge | Maximum pool allocation with one source only; serial fault lane6.3 passes through R0987, while full/API/remote gates and operator enablement remain; R0988 completes the scheduled formatter recheck |
| Actual central/PG, killed-process/restart, broad caps, relocation and rollback | Scoped fixture/stub and journal-reopen evidence; monitored direct-process capability/refusal contracts | Later batch `.3.3.4.6–.10`, first-failure review `.3.3.4.3`, full local/API `.3.38.3` and remote `.3.38.4`; no broad pass is implied |

Serial-slot advancement, Python execution and original Node execution/event
reception are implemented. Selected native success/early-final and fault lane6.3
now pass through R0987, including fresh root/later-call gates, uncertain cleanup,
protected inputs, real cuts and full-capacity denial. R0988 completes the
post-feature formatter recheck with a passing project check and explicitly
retained external counterexample. Full/API/remote/operator gates remain. A notice label alone may not advance a successful
slot. Native outer proof is scoped to the trusted host fixture goal; source,
managed or raw lifecycle data does not choose an outer outcome or qualify other hosts.

The legacy repair `.4.4.6` is complete within the selected supported scope;
selected original outer fixture proof now passes too. Full/API/remote
qualification still precedes trusted adapter opt-in. The existing broad parent
`.3.3.4` now has explicit child owners for central/PG, real restart/replay,
resource/profile refusal, relocated full writer and preserved rollback/custody.
Those stay in the feature-complete verification batch instead of becoming a
matrix run between implementation slices. A full checkpoint consumes those
required cases; its name alone does not supply missing native evidence.

The supported diagnostic guard is monitored and limited to the trusted direct
process. Sample gaps/overshoot remain measured; unavailable hard/tree/input-meter
requirements refuse before work, and unknown totals remain unknown. Successful
group signals or a reaped direct child do not prove hostile descendants cannot
escape. These explicit capability limits are not upgraded by a synthetic
positive, an owned HTTP stub, or a journal reopen. Evidence and sequencing:
`docs/tasks/PEER-COLLAB.md`, R0910.

### Planned successful serial calls

R0940's design below is implemented as an unselected internal serial family;
selected native success and fault controls pass through R0987. It does not
activate operator routes or mixed-provider swarm lifecycle management.

On the existing one-call route, each source bridge and reply pipe is consumed once. The source ends its
input direction, and the reply reader requires EOF after the body. Clearing a
parent slot cannot recreate those resources. That one-call turn serves
fixed denials after its first reply.

R0940 selects an internal design for a separate serial broker family: the
original Node creates a bounded pool of fresh per-call bridges and reply pipes
before broker startup. The fixed main adopts that pool only in its sole
quiescent startup, before threads or runtime execution. Active code never imports
new FDs. Each source uses fresh original ends and retains its existing one-shot
adoption, protected input binding and strict reply EOF.

The internal serial capacity is `min(original root call maximum, 8)`, or8 when that
dimension is absent. A zero-capacity serial configuration refuses before startup.
Eight bounds allocation. Native early-final capacity8 qualifies one source
with seven unused slots, not eight completed calls or an OS maximum. Operator
routes remain unselected. For example, a root maximum2
gives two separate pairs; using slot1 never resets or replaces it for slot2.
Larger budget maxima do not promise more than the route's capacity, and capacity
exhaustion grants no more work or time.

A successful next slot requires the original delivered reply/exchange and the
original Node controller's actual source Child/cleanup and Completed fact.
Matching lifecycle data can coordinate the local parent but cannot substitute
those owners, release resources or grant spending. Old Call/input/source leases
remain owned through cleanup. The next proposal still needs fresh original Node
authority, budget, cap, input and deadline checks. Unknown, refusal, malformed
input or pending cleanup cancels conservatively and never retries a source.

Original serial execution is **implemented with focused checks and unselected
for operators**. The component foundations, Python execution and original Node
composition are described below. Selected actual two-call native success and
later tool refusal, early final and fault/compatibility lane6.3 pass through
R0987; R0988 completes the scheduled formatting recheck, while broader gates
remain. Existing protocol1/2/raw and
qualified one-call routes remain unchanged; public SDK1/node7/terminal8 data do
not change. Original pool/slot custody, fixed bootstrap/typed owners, parent
state, atomic integration and eventual native qualification have separate owned
slices. No mixed-provider swarm feature is activated. The concrete private
framing, owner transitions and verification plan are in
`docs/decisions/2026-10-28_original-successful-serial-source-channel-plan.md`.

R0941 implements only the Rust resource pool in test scope. Its original paired
constructors provide bounded fresh channels; publisher/producer ownership splits
once, and failed role/flag checks retain the same original slot. Actual controls
show slot1 shutdown leaves slot2 usable and a failed source builder retains its
moved writer until teardown. These resource ordinals grant neither admission nor
successful sequencing. Fixed-main/Node-root composition, original source/child
transitions, parent state and active multi-call selection remain unimplemented.

The new test exposed a native observation boundary: after failed spawn and
parent writer close, peer EOF can become visible later. An independent C probe
reproduces the result without Rust or the pool. The corrected control observes
actual EOF instead of treating builder drop as an instantaneous receipt. This
adds no work time or cleanup authority and preserves unexpected-error failure.
The supported-host evidence and reproducible probe are in
`docs/decisions/2026-10-28_failed-spawn-peer-eof-observation.md`.

R0942 adds only a test-built fixed serial sender. It creates matching original
control pipes and pool, publishes ordered rights once with prefix/capacity/EOF,
and retains actual resources on failure. Actual capacity1/8 probes verify
control and distinct per-slot socket/pipe bytes and EOF, roles and flags. The
probe uses the existing sole-actor complete native import ledger; it is not the
product receiver. Actual adoption precedes source-byte I/O in this check. Local
publication is not Ready, actual child custody or work permission. The fixed
main and active serial integration remain pending.

The startup control now retains each original source socket after ending its
write direction until the receiver confirms every slot's bytes and EOF and the
actual probe child exits. Each original reply writer closes to expose pipe EOF.
Releasing sockets before that confirmation produced intermittent premature EOF
on the selected native runtime; shutdown alone did not remove the failure.
The fixed test keeps its byte, EOF, capacity, once-only and deadline assertions.
This corrects test-peer custody and establishes no new product or VM qualification.

The next complete checkpoint reproduced premature EOF despite retained producer
sockets. The original sender had already released the opposite publisher-side
copies after local publication, before the receiver adopted them. Independent
native I/O and transfer-lifetime contrasts separated these two owners.

The sender now retains its original slot publisher copies until actual child
control bytes arrive. The fixed serial/task/action main emits its first clock
bytes after complete quiescent slot adoption. Redundant publisher copies then
release once, before source work. Publication, expired/no-byte reads and failed
setup cannot release them by themselves. No descriptor, wire field, time window,
readiness permission, call allowance or usage receipt is added. The low-level
native behavior is not classified as an upstream kernel defect. Focused original
target/caller checks pass; a new complete checkpoint remains before publication.

Missing-input startup controls allow their fixture the same five-second window
as the existing startup caller. A one-second fixture lifetime caused actual
timeout refusals under the complete integration target's concurrency, despite
the related cases passing alone. Original ownership, missing-input refusal and
expired-startup checks remain; production startup, work and root cuts are
unchanged. Startup assertion failures now include the actual launch error and
whether the original child started. The original legacy failure discarded its
error, so its exact historical attribution cannot be recovered.

R0943 implements an unselected product receiver library. Its only factory,
`SerialStartup.from_stdio()`, takes no descriptor, role, command or capacity
arguments. Before any thread/query/exec it claims slot0 once, sharing that claim
with the one-call factory. It captures the original local start before waiting,
uses the complete native-import ledger, and requires the fixed prefix, bounded
capacity, exact first-byte rights and EOF. Signals remain blocked through receipt,
typed transfer and failed-adoption drain. Every imported role must have its
required flags, access and local identity; metadata authenticates no creator.

The resulting `control` is the exact existing `FixedDataControl` pipe owner.
Each `claim_slot(sequence)` returns its root-retained original source socket and
exact `GuestReplyReader` once. For example, a capacity2 factory has distinct
slot1/slot2 owners; claiming slot2 does not establish slot1 completion or permit
source2 work. The later parent/controller must enforce both conditions. A failed
local claim retains the same slot. No endpoint is replaced or reset, and an old
Call's binding must stay immutable in the later integration.

`close()` stops new claims/control writes while retaining read/slot custody.
The fixed caller must end every consumer/selector borrow and join the sole
control reader before `finish()` attempts all remaining closes. Each close is
claimed once; actual errors, including a reply close that failed earlier, remain
visible on repeated finish without touching reused descriptor numbers. A failed
cleanup is not a release receipt. This is an explicit trusted-caller contract,
not a general proof that arbitrary Python code has ended its borrows.

Focused native checks cover capacities1/8, actual control/slot bytes, malformed,
extra, late and unreported imports, interruption and close reuse. They start no
VM/provider and establish no original Node admission, fixed-main/clock flow,
active serial execution, pressure matrix, other-host or full-suite qualification.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_serial_startup.py
```

R0944 adds the unselected protocol3 preparation/Ready data foundation. Preparation
uses `kind: "prepare_guest_serial_broker"` and the existing bounded guest/provider
fields. Each provider maximum still has `calls: 1`; the actual pool supplies
capacity separately. The new parser first requires its own exact version/kind
and fields, then reuses the existing fixed one-call policy validation. Original
Node admission, per-call reservations and successful sequencing remain required.

Readiness is a four-byte big-endian length followed by strict JSON such as:

```json
{"protocol":3,"kind":"guest_serial_broker_ready","scope_id":"original-scope"}
```

There is no capacity, FD, command, grant or cleanup field. The test-built Rust
parser requires the matching scope and refuses extra/duplicate fields, foreign
families, noninteger versions and oversized input. Existing protocol1/2 parsers
refuse the serial family. A focused Rust-to-Python preparation/Ready exchange
passes with an actual isolated child; this is a data codec check, not fixed-main,
original Node/clock, VM/provider, active serial or full native qualification.
The eventual original caller must guard its actual preparation and derive
remaining time after the causal preface; the encoder itself grants no time.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_serial_broker.py
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --lib \
  serial_wire_ -- --nocapture --test-threads=1
```

R0945 adds the unselected protected-input boundary:

```python
with GuestBrokerInputs.from_serial_startup(
        payload, startup, deadline=original_deadline,
        cancel=original_cancel.is_set) as inputs:
    inputs.check_preparation()
    # No per-call slot has been claimed and no VM/provider has started.
```

`startup` must be the exact actual fixed factory result. It claims one
preparation attempt before parsing or opening files; malformed, expired,
cancelled or repeated preparation cannot retry. The payload must be strict
protocol3. Internal label normalization reuses the existing protected profile,
certificate, guest-session and inference-channel preparation; it adds no wire
fallback or permission. The shared legacy constructor still requires protocol2.

The root retains this exact startup/control association and original deadline/
cancel function. The cut must also fit `startup.startup_started` plus the offered
lifetime, so a later input constructor cannot renew time. Every source/reply
slot stays unclaimed. Per-call bindings must be added separately and remain
immutable for old Calls; root preparation grants no source or next-call work.

Closing inputs releases their protected local scopes and retains root read/slot
custody. Failed preparation additionally stops startup claims/control writes.
The original outer caller must join its reader/end consumers before finishing
startup; simultaneous preparation and cleanup causes are both retained.
Focused controls use actual native startup and protected small input fixtures,
with simulated runtime qualification and no VM, provider request or key read.
They do not establish actual fixed-main/clock or serial execution. The five
directly affected legacy input controls pass as well.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_serial_broker_inputs.py
```

R0946 introduced the preparation-only foundation of the private entrypoint
`scripts/harness_serial_broker_worker.py`. It requires `-I -B -S`, no arguments,
no extra inherited descriptors, and actual OS null stdout1/stderr2. It marks
stdio noninheritable, adopts the fixed serial bootstrap before threads, then
emits the existing literal `RB-GUEST-CLOCK-1` preface on its actual control pipe.
The original caller must calculate remaining time only after that preface.
This causal order is not launcher authentication or execution permission.

The preparation-only library flow accepts strict protocol3 preparation, opens
its actual protected root, emits readiness and waits on the original cut/Event.
Its reader stays unarmed: EOF ends preparation and later bytes refuse. R0955
adds original Node preparation launch; R0962 changes the fixed main to the actual
serial-parent execution flow described below. R0963 composes original Node
execution/control3 reception. No operator route or native qualification follows
from preparation or controlled component execution.

R0948 implements the unselected immutable per-call route foundation. A
`GuestBrokerCall` made from actual serial inputs claims its actual startup slot
once before reading a FIFO request and retains that slot's exact reply reader.
Legacy Calls freeze the existing legacy reader. The serial root reply field
stays `None`; constructing Call2 never changes Call1's reader, bridge, reply,
delivery owner or first-byte response cut. Every new partial-response cut is
still contained by the same original root deadline.

Reply receipt and exchange checks use the Call's retained reader. Serial source
publication requires that Call's exact slot socket; a substituted socket refuses
before export. During later work, root/slot/reader association is checked without
requiring an already consumed one-shot source socket to become writable again.
Failed construction cancels the actual serial Event and stops claims/control
writes, retaining root read/slot custody for joined cleanup. It does not reset
a slot or consume an unknown process/Node loan.

For example, controlled route checks build Call1 and Call2 from two actual
startup slots. Two fresh isolated test source processes adopt their respective
eight opened inputs before threads, send known data on distinct reply pipes,
and exit. Each exact Call reads its bound body/EOF and completes a local FIFO
write. Call1's earlier partial-response cut/reader/delivery remain unchanged
after Call2. The source probes are test peers, with no provider or original
Node authority. These route checks alone establish no original successful
parent retirement or fresh Node gates. Parent retirement is composed below;
original Node integration is implemented below and native qualification
remains pending. Two local deliveries do not qualify two authorized provider calls.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_serial_call_routes.py
```

R0949 implements the unselected serial lifecycle/proposal wire foundation. Every
message is bounded strict JSON with four-byte length and `protocol: 3`:

| Direction in the planned original flow | Exact kind | Fields beyond protocol/kind |
| --- | --- | --- |
| Node → broker | `execute_guest` | `scope_id` |
| Node → broker | `source_consumed` | `scope_id`, `sequence` |
| Node → broker | `guest_call_notice` | `scope_id`, `sequence`, `disposition` (`refused` or `unknown`) |
| Broker → Node | `guest_call` | `scope_id`, `sequence`, `work`, `request_bytes`, `output_tokens`, `request_sha256` |

For example, the consumed-source sequencing data is exactly:

```json
{"protocol":3,"kind":"source_consumed","scope_id":"original-scope","sequence":1}
```

There are no deadline, usage, cleanup, command, descriptor or authorization
fields. Sequence labels are positive signed64 integers; they do not enlarge the
actual root's capacity or bypass current-slot matching. Non-success notices
cannot claim Completed/Unused or release charge. Decoded consumed-source labels
are immutable data, freely representable as labels, not a source Child/fact or
cleanup proof. Only the later original parent receiver may consume a matching
message on its own channel, and only the original Node controller may generate
it after its actual completed source/cleanup transition.

Serial Calls now emit wire3 proposals from their original staged labels and
compare wire3 notices. Legacy Calls and their strict protocol2 parsers remain
unchanged. Source input capsules and response pipes still use protocol2. Rust's
new serial proposal decoder is test-built and reuses the typed field/policy
checks; its public protocol2 path stays strict. Cross-language controls exercise
all four kinds plus duplicate/foreign/numeric/policy refusal, without creating
a parent, original Node, provider call or consumption receipt. Parent state,
successful retirement and original Node generation/activation remain pending.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_serial_control.py
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --lib \
  serial_lifecycle_ -- --nocapture --test-threads=1
```

R0950 adds the unselected `SerialGuestParent(startup, deadline=original_deadline)`
library. This actual serial parent factory claims startup once before creating
its reader/thread. It retains the exact typed control, startup capacity and one
original cancellation Event/deadline. The owning flow opens serial inputs with
`cancel=parent.cancel.is_set` and the exact same cut. A different Event/root/cut
cannot arm execution. This is a trusted fixed-caller contract; it does not prove
that arbitrary host Python code has ended all other descriptor borrows.

The original inputs may arm one execution receipt before Ready and take its
matching protocol3 scope once. The current actual Call then arms before its
publication attempt. Reader eligibility is captured before receiving bytes;
data observed unarmed or before Call publication refuses. The same sole reader
and Event persist across those steps, with original root and first-readable
partial-frame cuts. No active socket/ancillary read or FD census is used.

`source_consumed_available` is separate from terminal-notice `available`.
A matching consumed-source message is retained for that exact Call and can be
inspected with `source_consumed_for(call)`. An early message leaves sequence1
and the active Call unchanged even when no reply/delivery exists yet. Duplicate,
foreign scope/ordinal, legacy or malformed data cancels conservatively and
retains the first accepted consumed data. Unknown/refused notice data cancels
and may be taken once for its original Call. EOF preserves retained data while
cancelling further work. Matching data alone advances nothing; successful
retirement below is a separate original-owner transition.

Closing this parent joins its original reader; it closes no Call, root slot or
Node loan. A pending join retains the same reader/owners and original errors
through explicit cleanup. Root finish remains after the joined boundary.
Actual typed-pipe/protected-fixture controls cover those bindings/refusals,
early data and pending join. Partial-frame expiry is tested with a controlled
clock, not a native late-frame qualification. No source process, provider or VM
runs in these parent controls. Original Node origin/generation/admission,
successful retirement and active serial routing remain pending.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_serial_parent.py
```

R0951 composes an actual serial exchange without caller sequence/socket data:

```python
exchange = GuestCallExchange(inputs, parent)
reply = exchange.receive_response()
inputs.reader.write_response(reply)
# The owning coordinator first waits for this parent's matching source data.
parent.retire_success(exchange)
```

The serial parent must already have consumed execution for those exact inputs.
The exchange uses only its next unused ordinal and actual startup slot bridge.
Caller bridge overrides or mixed legacy/serial owners refuse. Legacy exchange
construction keeps its existing explicit source bridge behavior.

Retirement requires the exact live original exchange/Call, its retained reply
and guarded full-FIFO delivery owner, no notice/error, and this same reader's
matching current source-consumed message. Missing delivery or source data,
closed/foreign state or replay cancels conservatively and advances nothing
further. Received labels alone cannot retire a Call. This local check still
depends on the original Node actor's later implementation to generate that
message only after actual source Child/known Completed/cleanup consumption.

Success retains the completed exchange and actual received message. It clears
only current sequencing fields/availability and selects exactly the next unused
ordinal. The original root, reader, cancellation Event and deadline stay the
same; cancellation is never cleared. No Call/input/slot/Node resource closes,
no allowance or time renews, and no fresh Node admission follows automatically.
After the last slot, `next_sequence` is `None`; another exchange refuses before
request consumption or source creation. The later coordinator owns bounded
capacity-refusal service while the original VM/root finishes.

Focused controls complete two actual local exchanges: fresh controlled source
processes adopt their original opened inputs, emit known pipe replies and are
waited by their exact test owner before source-consumed data. Both full FIFO
delivery owners then permit ordered retirement. Old exchanges/messages/leases
remain held, with the same reader/Event/cut. Missing-proof and replay controls
start no second source. These are controlled peers without original Node budget,
provider/VM execution or active-route qualification. Original controller/gates/
broker selection5 and post-feature native6/full verification remain pending.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_serial_retirement.py
```

R0952 extends the original Rust serial channel owner in test scope with bounded
shared control reads/writes and cancellation. Active I/O uses its held FIFO
ends only; all rights remain confined to fixed bootstrap. No endpoint/descriptor
constructor or runtime socket read is added. The caller supplies an original
absolute cut; writes also remain within the existing five-second message bound.
This does not renew the root or establish an actual Node call gate.

Cancellation marks the channel stopped, then takes its writer under the same
lock as each nonblocking write syscall. It retains the physical reader and
original producer pool through shared borrows. Repeated cancellation performs
no write/rights replay. Standard owned-FD drop gives no native close-status or
child-cleanup receipt. The original caller must retain any earlier error and
consume its actual child/borrow cleanup before releasing root custody.

Five focused controls cover actual capacity1/8 probe I/O and fixed-main
clock/refusal, publication failure/once guards, empty/oversized/expired/changed-
flag I/O and writer-borrow cancellation. A resource-only case sends bootstrap
to its held uninstalled builder endpoint; it does not create or qualify a
child. Cancellation cannot close that original writer until the test releases
its actual lock/borrow, and reader/pool custody remains. Actual Node preparation
launch, per-slot source/controller transition and active routing are still
pending. No source/provider/VM budget or cleanup proof follows.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --lib \
  source_bridge::serial_bootstrap::tests:: -- --nocapture --test-threads=1
```

Input cleanup precedes the original parent-reader join. A pending join keeps
startup and its slot descriptors held while the fixed main consumes cleanup;
it never retries preparation or renews the deadline. Root finish follows that
boundary. Exit0 means only parent-closed preparation; readiness/exit/cleanup
alone establish no known outcome, usage or release. Permanent unknown cleanup
can remain held, with no hard finish-time guarantee.

Focused controls distinguish their evidence: the actual test-built Rust sender
launches this fixed main with null stdio, observes its causal preface and
consumes exact child exit1 for legacy/incomplete serial preparation. A separate
actual-main post-entry seam verifies original typed startup/roles; protected
small-fixture flow controls verify Ready, EOF/extra input and interrupted join
with simulated runtime qualification. They do not jointly qualify an original
Node/VM/provider or active serial execution.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_serial_broker_worker.py
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --lib \
  serial_bootstrap_fixed_main_clock_ -- --nocapture --test-threads=1
```

R0954 provides explicit original Node preparation data for the serial family:

```rust
let sources = config.prepare_serial_broker_sources()?;
let prepared = original_control.prepare_guest_worker(sources)?;
let frame = prepared.serial_broker_preparation_frame(
    &policy, "target/private/certificate.pem",
)?;
let ready = prepared.parse_serial_broker_readiness(&payload)?;
```

These methods hold the fixed serial entrypoint and reuse the original
turn/source/interpreter checks before and after encoding or parsing. The source
hold checks only that entrypoint, not its import graph. The frame has protocol3,
the original scope and the existing one-call provider policy; it contains no
capacity, descriptor, command or allowance. Capacity belongs to actual startup
ownership. The eventual launcher must shorten the offered lifetime using its
original cut after the causal preface.

Each Ready method requires its exact version, kind and original scope.
`parse_serial_broker_readiness` refuses protocol1/2, while `parse_readiness`
and `parse_broker_readiness` refuse protocol3 and retain their own positive
cases. Duplicate/extra/missing fields, foreign scope, noninteger versions and
oversized input refuse. Parsing data consumes no channel receipt or execution
grant. A successful parse cannot authorize source work or settle a budget.

Focused original Node-to-Python data controls pass with the same original turn,
parent, root deadline and conservative charge retained. The Python child is a
codec peer, not the fixed serial main or a provider/VM. Actual original Node
preparation-only launch remains5.2.2; per-slot controller/active execution and
post-feature native qualification remain pending. Existing launch defaults and
capability advertisements do not select the serial family.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery \
  bound_serial_guest_preparation_keeps_original_root_and_strict_family \
  -- --nocapture --test-threads=1
```

R0955 adds explicit original Node serial launch and preparation:

```rust
let launch = prepared.launch_serial_broker(
    policy, "target/private/certificate.pem".into(), deadline,
).await;
```

The held source must be the fixed serial entrypoint. The launcher derives
capacity from its actual original root, creates the private pool, checks fresh
original startup admission, and installs the actual fixed isolated builder with
null stdout/stderr. Bootstrap is sent once before the causal guest-clock preface;
the later preparation duration can only shorten the original Node work cut.
Readiness receipt requires the exact protocol3 family and original scope.
Zero capacity, a source-family mismatch or closed startup admission refuses
before a child starts. No alternative script, descriptor or role map is accepted.

A successful launch retains its original worker. A launch error's `into_parts()`
returns the actual error and worker, including any installed builder or started
child. The caller must retain that custody and finish the same owner. Cancel
stops new I/O and closes only the writer under its syscall lock. Serial cleanup
keeps the physical reader and unused producer pool through actual direct-child
cleanup; a lost wait retains them with the error owner and is never retried.
Standard FD drop supplies no native close-status or accounting receipt.

Launch alone enables preparation. R0963 enables the separate original
`grant_execution` and source path for serial mode through actual fresh gates;
launch itself starts no VM or provider. Per-slot contexts, actual known-source
transition, Python execution and Node control are composed below. The operator
route stays unselected. Native multi-call/VM/provider qualification6 and full
gates remain after this feature implementation. A Ready payload or direct exit alone establishes no task outcome or
budget release.

The focused original-Node control uses root capacity2 and the real fixed main.
Its fixture records the reservation and cached decision in the measured
server clock. The journal keeps its local event timestamps and applies the
normal admission freshness checks.
Launch consumes its causal preface, while missing protected inputs refuse
readiness and the exact child exits1 and is reaped. Source mismatch, zero
capacity and closed admission start no child; closure retains its actual typed
journal cause. Execution and producer reservation refuse, original scope/
binding/deadline stay held, and no charge or root finalization is released.
The five promoted transport controls also pass. These checks do not include
positive qualified Ready, induced lost-wait recovery, VM/provider execution or
two admitted calls; those remain in the post-feature qualification task.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery \
  original_serial_preparation_launch_retains_root_and_refuses_unqualified_inputs \
  -- --nocapture --test-threads=1
```

The normal commit hook also caught a pinned formatter boundary: one successful
rustfmt pass produced output that failed its own next check. A reduced input
reproduces it. The local test now uses a separate cause binding and passes the
final formatting check; the mandatory hook remains. The retained reproducer,
limits and post-feature recheck6.1 are in
`docs/decisions/2026-10-28_pinned-rustfmt-success-needs-final-check.md`.

R0988 repeats the exact retained parser input on pinned rustc1.98.0 and
rustfmt1.9.0-stable. First format/check still exits0/1, then0/0, then an unchanged
third0/0. The project cargo formatting check exits0. This closes the scheduled
post-feature recheck, not the external formatter defect; local separate-binding
mitigation and the mandatory final check remain. Deferred native6.5 owns the
counterexample until a proposed toolchain update or candidate upstream fix is
evaluated. No pin change, external write, automatic repeat-format loop or waiver
follows. The probe is parser input only and is never compiled. Actual snapshots
and receipts are linked by R0988's task record.

### Original-call opened-input publication

The sender library exports the exact original staged call's eight source handles.
It accepts the original `GuestBrokerCall` and a dedicated anonymous bridge, with
no arbitrary descriptor, scope, sequence or renewed deadline arguments:

```python
sender = GuestInputSender(call, dedicated_bridge)
try:
    sender.publish()
    # Retain original call and inputs through their local consuming I/O/VM cleanup.
finally:
    sender.close()  # shuts down the bridge; original input cleanup is separate
```

Publication claims one export on the original call before checks or I/O. Creating
a new sender wrapper cannot export that call again. The original parent-control
socket and its descriptor alias are refused. Original Call and provider resource
locks retain the source handles across the send; guest session checks stay
outside the outer provider lock. Original source associations and immutable file
versions are checked before and after writes. Rights accompany only the first
successful byte write; remaining bytes carry no repeated rights. Partial writes
and transient interruptions share one send cut capped by the original root cut
and five seconds. Cancellation or failure shuts down the borrowed bridge while
retaining original Call/Inputs and the physical bridge descriptor.

Seven focused real FIFO/file/socket controls pass, including exact original source
identity at receipt, partial-write rights once, repeated-wrapper/control-alias
refusal, cancellation, backpressure and original close coordination. Receiver
custody also continues through final bridge shutdown: an interruption before the
capsule reaches its caller drains all received handles. That error path was
reproduced and fixed in the same focused bank. The controls read no key and
execute no provider/VM. A successful send proves neither peer receipt
nor actual producer-input binding, Node admission, cleanup or usage. Fixed Node
bridge, source entrypoint and exchange publication are implemented below; actual
broker VM execution remains separate. Socket shape alone is not creator/peer
authentication. Details:
`docs/decisions/2026-10-27_original-call-opened-input-publication.md`.

### Compare actual producer inputs before runtime or key access

The capsule can compare actual protected producer inputs with the received
original source handles. Matching request bytes, hashes and labels alone does
not suffice: a copied work directory or identical profile file has different
opened objects and is refused. All eight source roles must match their original
kernel identities and file versions, together with exact canonical request,
work, scope and sequence labels. The comparison returns no execution permit.

The protected fixture Session has an explicit source-bound library option:

```python
with capsule:  # received before watcher threads or runtime queries
    with FixtureWorkerSession(profile_path, work_path, fixture_port,
                              deadline=original_deadline, cancel=original_cancel,
                              input_capsule=capsule, call_offer=original_offer) as producer:
        producer.check()
        # Node admission and a fresh Dispatch are still required before transport.
```

Supply both capsule and offer, or neither for the existing fixture path. The
Session opens protected profile/work/body/CA, compares actual sources before
constructing either runtime or reading a key, checks again after runtime
preparation before key access, and rechecks on later use. The capsule remains
borrowed: retain it and the original broker Call/Inputs through actual producer
cleanup. Pending runtime cleanup still consumes its original owner before
protected sources unwind. For already opened protected objects, the read-only
`capsule.match_inputs(profile=..., work=..., body=..., certificate=...,
request=..., offer=...)` helper performs the same comparison and returns `None`.

Five focused controls pass with actual protected files and rights. Equal-byte
copies, foreign labels and closed/missing source custody refuse before runtime
or credential constructors. The positive control uses simulated runtime results
and reads one local synthetic key after matching; it performs no provider
transport. A synthetic pending-query control covers source lifetime during
cleanup. These library checks do not authenticate a bridge peer or enable the
fixed worker entrypoint by themselves. Original Node-created bridge and fresh
hold/Dispatch are implemented; the original native positive above separately
qualifies their selected VM/source/TLS composition. Other native faults and outer
proof remain open. Details:
`docs/decisions/2026-10-27_actual-producer-input-comparison-before-key-and-queries.md`.

### Separate system-provider source capsule

The system-provider library has a separate seven-source capsule. Its fixed order
is work directory, request file, provider profile file, profile directory,
credential directory, attempts directory and repository root. It carries neither
a CA file nor a credential-file handle. Closed `system_input_capsule` protocol1
DATA is distinct from the fixture's eight-source `guest_input_capsule` protocol2;
neither parser accepts the other family.

`SystemInputReceiver` borrows a dedicated original bridge and adopts once before
threads start. It uses the same quiescent native rights accounting as the fixture
receiver: claim every actual imported descriptor before interpreting labels,
require exactly seven rights with the first byte, refuse later or excess rights,
and drain all imports on refusal. The original deadline caps its five-second
receive cut. Adoption marks handles noninheritable and requires read-only,
protected, same-volume source objects with current exact file versions.

```python
receiver = SystemInputReceiver(dedicated_bridge, deadline=original_deadline)
with receiver.receive_for_response() as capsule:
    capsule.match_inputs(profile=profile, work=work, body=body,
                         request=request, offer=offer)
    # None: the comparison supplies no launch, source-origin or spending grant.
```

Here `profile`, `work`, `body` and `request` are the actual protected opened
producer inputs. Matching bytes and labels cannot substitute an equal-byte copied
work directory or profile. Matching checks all seven source identities and the
original file versions, canonical body, work, scope, sequence, byte count, output
limit and SHA before key access or runtime queries. `receive_for_response()`
retains the borrowed bridge's write direction; ordinary `receive()` requests both
shutdowns. Physical bridge close belongs to its caller. Keep the original source
owners and capsule alive through the actual consumer's cleanup; this example
performs comparison only. Capsule close claims its handles once before draining,
and preserves both an original check/use failure and a cleanup failure.

Eight focused actual file/socket/rights controls pass, including same-byte copy
refusal, missing/excess/truncated/late rights, an error after actual receive,
source mutation and first-cause preservation. They read no key and run no runtime
query, provider or VM. The original fixed Rust system-source path below now
selects these modules; shipped Worker/SDK/CLI selection remains integration work.
Socket shape and received labels do not establish original source or Node authority. The fixture route above keeps
its existing eight-source contract.

### Original system Task preparation and staged request

The system-provider preparation library accepts only its closed protocol5 kind
`prepare_guest_system_task_broker`. Its provider object has exactly `profile`,
`lifetime_ms` and `maximum`; there is no provider port, CA, endpoint, model, key or
command selector. The top-level port still names the fixed guest control port.
The protected operator profile owns endpoint, model and credential references.
The fixture endpoint is refused. Existing fixture preparation families remain
unchanged and refuse this new family.

Rust exposes the separate DATA contract on an actually prepared system Task:

```rust,ignore
let frame = prepared.system_task_preparation_frame(&system_policy)?;
let labels = prepared.parse_system_task_readiness(&ready_payload)?;
```

Both operations require the original Task, Task-input configuration and held
system entrypoint, with protected source/current-cut checks around the operation.
The policy is `HostGuestSystemCallPolicy`; no fixture CA or provider port is
accepted. Its finite maximum must fit the original configured root maximum and
its lifetime must fit the guest configuration. The frame identifies protocol5
directly, and Ready5 requires the exact system kind and original scope. Fixture
preparation/readiness1–4 remain separate and reject the system family.

The public preparation method is a configuration snapshot. It writes no channel
and consumes no grant; copying it establishes no original clock or admission.
The consuming launcher shortens configured guest/provider durations using the
remaining time after the causal guest-clock preface under its original cutoff.
Focused Rust/Python interoperability and original-Task association controls pass.
The isolated Python peer receives the canonical private empty bytecode lookup
explicitly under `-I`, so adjacent stale caches cannot supply that parser.
These checks qualify DATA composition; provider qualification remains separate.

An original system Task can now launch its fixed preparation child directly:

```rust,ignore
let worker = prepared.launch_system_task_broker(system_policy, startup_deadline).await?;
let ready = worker.receive_ready()?; // original Ready5, once, before execution
let stopped = worker.finish()?;     // original direct child actually reaped
let original_turn = stopped.into_turn();
```

The distinct launch mode retains `HostGuestSystemCallPolicy` directly. It
creates the original serial bootstrap, finite source-slot pool and control
pipes, then rechecks current original Node/Task admission and held sources before
spawning the fixed isolated Python child. The child receives Task4 records after
its causal clock preface and preparation5. Readiness is accepted only once on
the original control pipe, with the original work and startup cut still live.
A fixture source, excess policy maximum or revoked original admission refuses
before child creation, returning the original owner through the process error.

Cancellation closes original control; `finish()` retains the serial pool until
the exact direct child's wait succeeds. A wait failure returns that cleanup
owner. The original Task, scope, deadline and conservative parent charge remain;
Ready and joined child cleanup create no provider call, task answer, completion
or refund. To grant execution instead of stopping after preparation, receive
Ready5 once and grant before finishing:

```rust,ignore
let worker = prepared.launch_system_task_broker(system_policy, startup_deadline).await?;
worker.receive_ready()?;
worker.grant_execution().await?; // original once attempt, fresh Node/Task checks
// Retain this worker through its original execution and eventual cleanup.
```

The same original untouched serial slots, child/source custody and live work
cut are required before and after fresh Node admission and the bounded send.
The actual original Task command is checked again; changing its persisted bytes,
revoking the allow, closing the root or expiring the original work cut refuses.
The separate system child consumes existing closed serial execution3. It can
then start its retained VM coordinator, but the grant creates no provider call
hold or Dispatch. A failed, cancelled or repeated attempt closes original
control while retaining cleanup; a recorded full send does not prove peer receipt.
Post-send refusal or cancellation likewise leaves possible peer consumption
unknown even when the publication flag was never set.
Fixture producer/call selection stays separate. Original system producer
preparation/readiness is available below; per-call Node Dispatch/accounting,
SDK and CLI routing remain subsequent integration.

Focused original Node controls pass the three pre-child refusals. A selected
native check uses the existing pinned Task image and real fixed child to verify
the original staged Task bytes, Ready5, clean joined stop and missing-runtime
failure cleanup. The synthetic credential is removed before launch; no execution
grant is sent. These preparation checks do not qualify VM execution, provider
TLS, model calls, multi-agent LAN operation or the later full verification batch.

The selected native execution-grant bank passes six actual-child cases: local
full send followed by repeat refusal and immediate cancellation, withheld Ready,
changed original Task bytes, epoch revocation, closed root and expired original
work. Each retains the original Task, deadline, full parent charge and joined
cleanup, with no provider call hold, event or task terminal. The directly affected
fixture Task's edited-command grant refusal also passes. The successful send
case makes no VM execution or peer-consumption claim; actual provider and broader
verification remain separate.

The system policy can separately validate a proposed Call as DATA:

```rust,ignore
let proposal: GuestSystemCallOffer = system_policy.parse_call_offer(
    expected_scope,
    expected_sequence,
    payload_without_length_prefix,
)?;
let declared_request_bytes = proposal.request_bytes();
```

This direct method uses existing closed serial protocol3 and returns a distinct
`GuestSystemCallOffer`; it constructs no fixture policy and exposes no fixture
notice or source-conversion API. Its read-only scope, sequence, work, request
bytes, output limit and digest getters describe validated labels. Cloning those
labels proves no original Task, request bytes, channel, slot, Node hold or grant.

| Call DATA | Required bound |
| --- | --- |
| Scope | Exact expected label,1–256 ASCII letters/digits/underscore/hyphen |
| Sequence | Exact expected ordinal,1–2^63−1 |
| Request bytes | Positive, at most2 MiB and the host policy maximum |
| Output tokens | Positive, at most2048 and the host policy maximum |
| Work | Canonical repository-relative path; no file is opened |
| SHA256 | Exactly64 lowercase hexadecimal characters; actual body binding is later |

The payload excludes its four-byte length prefix and is at most4096 bytes.
Duplicate, unknown or missing fields, wrong types/families, selector/authority
fields and excess bounds refuse. Existing fixture public protocol2 and internal
serial3 acceptance remain unchanged. System and fixture serial Calls deliberately
share wire3 labels; neither those bytes nor this DATA parser authenticate source
origin. The original system receipt below binds a proposal to its real worker
and slot; its separate pending-input factory binds an actual Node hold before
later producer or Node spending boundaries.

Three focused Rust controls pass the current isolated Python serial frame,
strict family/field/type/extent/label/digest/host and fixed-schema bounds,
matching-label identifier/sequence edge cases and unchanged fixture2/serial3
acceptance. The Python peer explicitly retains the canonical private empty
bytecode lookup under `-I`. These are DATA checks, with no original worker
receipt, Task/request/source binding, Node reservation or provider operation.

The original system worker has a separate serial receipt API:

```rust,ignore
worker.receive_ready()?;
worker.grant_execution().await?;
match worker.receive_system_serial_event()? {
    GuestSystemSerialEvent::Call(proposal) => {
        // Retained original slot proposal; pending input/Node hold is still required.
        let request_bytes = proposal.request_bytes();
    }
    GuestSystemSerialEvent::ExecutionObserved(observation) => {
        // Complete Task answer, if received, remains worker.received_task_answer().
        // Lifecycle DATA is not a goal, provider usage or root-settlement proof.
    }
}
worker.cancel_guest(); // this inspection example stops before pending/provider work
let stopped = worker.finish()?;
```

This zero-argument method requires the actual system mode, original Ready5,
execution publication, held child and live original source/context/work cut.
It takes the expected scope, ordinal and maximum from the actual worker and its
original serial slot. The private physical reader is shared with fixture serial
receipt, while their mode, policy, event type and stored offer remain separate.
The fixture API remains `receive_serial_event()`; it does not opt into system
work. Public event labels alone prove no original receipt or spending authority.

One original reader lock and a pre-I/O once claim cover bounded Call reads and
the complete Task-answer/final-observation sequence. Source/context/time checks
surround I/O. Final sequence must equal the original guarded source-consumed
count. A stored unresolved system offer prevents another read and does not
advance that counter. Failure, repeat or concurrent receipt closes original
control while retaining actual Task/child/slot custody for cleanup.

`worker.received_system_call()` and `stopped.system_call()` expose retained system
labels after expiry or direct cleanup. The original slots never replace old
offers, and equal copied labels cannot become original pool membership. These
views create no pending call, source completion, reservation, Dispatch or refund.

A focused physical-slot control and selected native bank pass actual system and
fixture Task/VM first-Call receipt, staged request extent/digest, original Task
file bytes, unresolved-call repeat refusal, ungranted system refusal and joined
cleanup. Original scope/deadline/full parent charge remain, with held calls0 and
no event or terminal. The synthetic key is removed before launch; no source-producer
child or provider Dispatch runs. Successful final system answers and the
provider/accounting lifecycle remain later integration and qualification.

After an original system Call, reserve its pending input without caller selectors:

```rust,ignore
let input = worker.reserve_system_producer_input().await?;
input.check()?; // current original source/slot/cut/endpoint, no Dispatch permit
let held_call = input.hold().call_id.clone();
let proposal = input.offer(); // retained original system DATA

// Inspection stops before the future source/provider consumer.
worker.cancel_guest();
let pending = input.into_pending().unwrap(); // actual pending; hold remains charged
assert_eq!(pending.hold().call_id, held_call);
drop(pending); // no implicit retry, refund or settlement
let stopped = worker.finish()?;
```

`GuestSystemProducerInput` privately retains the original worker, stable slot,
exact stored system offer, actual pending call and sole producer endpoint. It
has no public constructor, clone, fixture-input conversion, raw descriptor or
caller pending-turn/maximum/label selector. The factory claims the original
slot's producer attempt before its first await and derives the finite maximum
from that worker's retained system policy. It uses the actual original Node
reservation, which checks canonical Task, current scope, admission, epoch,
closure/window and aggregate bounds. Fresh actual Task admission also surrounds
that journal boundary, with source/context/work-cut checks after waits and
around endpoint transfer. The retained slot and offer never become a replacement
current-offer lookup after await. Moving an endpoint does not advance the slot.

`input.check()` inspects current original custody and time; it does not re-run
asynchronous Node admission or grant provider work. `hold()` and `offer()` remain
DATA views. A repeated factory call closes original control and cannot reserve
again. The fixture factory remains separate and refuses system work; this system
factory likewise refuses fixture workers. Both keep their original policy types.

`GuestSystemProducerReserveError` distinguishes `BeforeReserve`, `Reservation`
and `AfterReserve`. Every variant retains original worker/root borrowing. A
journal error cannot prove that no hold committed. `AfterReserve` contains a
`GuestSystemProducerInputError`; its `into_parts()` returns the actual input and
error, including the known pending hold and any moved endpoint. Refusal or
cancellation closes control; no claim resets and conservative holds remain.
`into_pending()` returns `Ok` only for an actual retained pending call and
closes its moved endpoint then. After an uncertain or committed marker it returns
`Err` with the original boxed input. `into_dispatched()` similarly recovers only
the actual committed owner. Neither method rebuilds a capability from a saved
hold or fact. These recoveries authorize no refund or cleanup fact. Exclusive
worker finish requires these live loans to end; actual child cleanup remains
mandatory.

One selected native control passes seven actual original Node/Task cases:
successful exact-maximum reservation, premature and cross-family refusal,
canonical Task change before reservation, Task replacement in the actual hold
transaction, exhausted aggregate budget and repeated calls. Post-hold refusal
retains the known pending owner, with no extra hold on repetition. Original
Task/root/deadline/full parent charge survive joined cleanup, with no source
producer, call fact, event, terminal or synthetic key. The directly affected
fixture reservation-refusal control also passes. Original protected system
preparation and source-child readiness are documented below. Fresh Dispatch and
the full accounting lifecycle remain subsequent work; these focused controls
grant no provider or goal qualification.

An inert system call controller can retain this reservation outside its awaited
future:

```rust,ignore
let mut call = worker.prepare_system_source_call();
let phase = call.reserve().await;
let phase = call.prepare_checked().await;
let phase = call.launch_checked().await;
let phase = call.receive_ready();
let phase = call.record_dispatch_checked().await; // marker only, no grant bytes
let fact = call.dispatch_fact(); // original saved DATA, no usage proof
let ready = call.readiness(); // received DATA, no provider grant
let custody = call.custody(); // borrowed original owners, not copied authority
let error = call.reservation_error();
let preparation_error = call.preparation_error();

// Inspection stops here, preserving conservative journal/root charges.
let phase = call.finish(); // abort and join this source without a provider grant
drop(call);
let stopped = worker.finish()?;
```

`GuestSystemSourceCall` has no public constructor from a phase, custody, labels,
descriptor, maximum or fixture controller. Its private creation borrows the
actual worker before any async work. `GuestSystemSourceCallPhase` is ordinary
copyable DATA: `NotStarted`, `Reserving`, `InputReady`, `ReservationFailed`,
`Preparing`, `Prepared`, `PreparationFailed`, `Launching`, `Running`,
`LaunchFailed`, `Ready`, `ReadinessFailed`, `Dispatching`, `Dispatched`,
`DispatchFailed`, `Granting`, `Granted`, `GrantFailed`, `CompletionReceived`,
`CompletionFailed`, `Stopped`, `FinishFailed`, `RecordingFact`, `FactRecorded`,
`FactRecordFailed` and
synchronous `Transitioning`.
It authenticates no original Call, reservation result, provider work or cleanup.

An unpolled reservation future leaves `NotStarted`. On polling, the controller
stores `Reserving` before invoking the actual zero-argument system factory.
Success retains the original input, and refusal retains the exact reservation
error/worker/input custody. Canceling a polled future leaves the original worker
loan in `Reserving` outside that future; the factory's original attempt guard
closes control. Journal state remains uncertain and the root charge conservative.
Repeated controller operations report the existing phase without another factory
call, new reservation or retry. They also preserve a successful input's live
control, unlike directly attempting the spent factory again.

`into_custody()` transfers only this controller's actual original owners through
`GuestSystemSourceCallCustody`. Its input can continue through the existing
protected system preparation API; a retained reservation error preserves its
usual recovery path. `Reserving` offers no reconstructed pending call or proof
that a canceled journal write did not commit. Keep actual root/source owners for
cleanup and conservative resolution.

`prepare_checked().await` keeps the actual input in `Preparing` on this same
controller while Task admission and protected request preparation await. It
borrows that retained input rather than moving it into the future. Successful
assembly requires the exact original worker, slot and stored offer references,
live input/hold/endpoint, protected files and original remaining cut. Internal
preparation parts have no public constructor, clone, serde or permission role.
The standalone consuming preparation method uses the same checked operation.

An unpolled preparation future leaves `InputReady`. Canceling a polled wait
retains the actual pending input and endpoint in `Preparing`, with its attempt
spent and original control closed by the guard. Repetition reports that state
without a retry or renewed cut. Success stores the actual prepared source;
refusal stores `PreparationFailed` with its original input error.
`preparation_error()` and `into_custody()` preserve inspection/recovery.

`launch_checked().await` synchronously installs the actual source owner in
`Launching` before borrowing it across either fresh Task admission wait. The
owner retains its original preparation/input/hold, builder, directional control
and exact child once started. The standalone consuming launch method uses this
same checked driver. An unpolled future leaves `Prepared`; canceling a polled
wait leaves `Launching` and the actual owner on the controller. Its guard closes
original guest control, and cancellation at the post-clock wait also closes
source control while retaining close errors. Repetition reports that state
without another child, admission attempt or renewed cut.

Successful launch stores `Running`; `receive_ready()` validates and retains the
same strict original Ready2 and moves to `Ready`. Repeating the controller
operation simply reports its phase, preserving already received readiness.
Directly repeating the standalone source's once-only Ready method still refuses
and closes control. Launch/readiness errors retain their actual source owner in
`LaunchFailed`/`ReadinessFailed`.

`finish()` aborts this source and directly joins its exact child, retaining any
preceding launch/readiness/marker/grant/completion error alongside `Stopped` or
`FinishFailed` custody. Publication flags remain available, including through
finish errors; cleanup can follow partial or completed publication. It closes
the original guest too. This is the abort
path. Completed sources can use the separate checked retirement below; guarded
source-consumed publication and continuing pump integration follow it. Stopped custody can recover the same input after cleanup, without
restoring its spent attempts. No phase, Ready, status or cleanup result grants
Dispatch, completion, unused-work, settlement or refund authority.

`record_dispatch_checked().await` accepts only this controller's actual Ready
source. It claims the source's one marker attempt before checks and stores that
source in `Dispatching` before borrowing it across the original Node transaction.
The transaction freshly checks Node state, canonical Task, original scope,
admission/window/closure, held maxima and call lifecycle. Original source/Ready/
request/interpreter/context checks and the same absolute source cut surround the
wait. No caller marker, readiness, frame, descriptor or deadline enters.

Private input custody moves from its actual pending call to an uncertain original
hold snapshot and actual turn loan before the marker future takes ownership.
Success retains the actual `DispatchedHostCall`; ordinary error retains its
returned actual pending call with the source attempt spent. A canceled wait
cannot turn that snapshot into pending or dispatched custody. Its guards close
source and guest controls while the controller retains original child/input/
marker state for cleanup. Repeated controller calls report the same phase and
perform no new transaction. Errors retain the source in `DispatchFailed`.

`dispatch_fact()` exposes saved DATA only. No fact after cancellation is evidence
of no commit. A committed marker is a conservative dispatch intent, with no
provider grant bytes, completed request, usage, source-consumed proof or refund.
The separate exact system grant publication below freshly checks current
boundaries; the saved marker alone is insufficient.

Three focused Native cases pass actual marker commitment/recovery, canonical
Task refusal and directly witnessed pending SQLite cancellation. The successful
case retains exactly one original saved Dispatch fact and its dispatched owner;
the refusal recovers its returned actual pending call. Canceled custody refuses
both reconstructions, retaining full holds and no known fact while journal
commit remains conservative. Actual source/guest joins preserve the same Task,
root, cut, offer and full parent charge. No grant bytes or provider operation are
sent. The directly affected five-case standalone source bank passes too. These
are focused marker checks; provider publication, accounting and full
qualification remain separate.

Once the operator-selected provider profile and original Node grants authorize
execution, the controller can publish the separate provider grant:

```rust,ignore
// Actual source/Ready and committed marker are already retained by this call.
let phase = call.grant_checked().await;
let write_started = call.grant_write_started();
let published = call.grant_published();
// Keep the controller through completion, original cleanup and accounting.
```

The same zero-argument `grant_checked()` exists on the actual source worker.
It claims once, requires that source's stored Ready and actual dispatched owner,
and derives a complete bounded protocol2 `system_dispatch` frame from them. Its
seven fields are protocol, kind, scope_id, call_id, request_bytes, output_tokens
and response_bytes. Extents exactly match original Ready and remain within the
same actual offer/hold; caller-supplied frames, copied readiness, labels or a
new deadline cannot enter the publication method.

Before writing, the actual dispatched call acquires a fresh Node-state read
lock and immediate journal transaction. The latter rechecks canonical Task,
original scope/admission/window/closure, exact held maxima and latest original
Dispatch fact. A later call outcome or aggregate conservative charge above any
of the six root dimensions refuses publication. The same original source,
request, interpreter, context and remaining cut are checked around waits and
publication. These actual locks remain held through the bounded original pipe
write, then are explicitly consumed before a fresh post-publication check.
The wait is capped at five seconds within the existing absolute source cut;
partial writes and later observations never renew it. The check writes no new
marker, charge or budget allocation.

`DispatchedHostCall.check_current().await` exposes the same as-of inspection
without publication and releases its locks before returning. Its successful
return is no reusable permission. Only the private original-source path retains
the actual guards through its own write; there is no public guard constructor
or callback accepting another descriptor, operation or source.

The controller stores its actual source in `Granting` before borrowing it across
these waits. Success reports `Granted` after a complete bounded write and current
postchecks. Failure stores `GrantFailed` with the original error/source; canceled
observation leaves `Granting` with original custody. Repetition only reports the
phase. Directly repeating the source method refuses and closes control. Any
error/cancellation closes source and guest controls and preserves their close
causes. Original process/input/marker ownership survives for direct cleanup.

`grant_write_started()` records entry to the first write attempt, including
partial or ambiguous delivery. `grant_published()` records successful completion
of the bounded write, before commit and postchecks. A later check can therefore
fail with publication already observed. Neither flag, including a false value,
proves unused work, completion, usage or refund. They remain observations on the
same owner through stopped/error custody. Publishing may start the provider;
cleanup and accounting remain mandatory. Checked source-only retirement is
available below, followed by guarded consumption and the retained system pump.

Four actual Node/SQLite cases pass current-state inspection, canonical Task
change, later call state and aggregate overrun refusal without changing facts or
charges. A pure DATA bank passes exact system grant fields/framing and wrong
family/type/labels/extents/extra-field/oversize refusals. Four selected Native
cases pass direct source refusal without a marker, early completion refusal,
changed-Task refusal after a marker and directly witnessed canceled SQLite
publication-gate wait. No grant
bytes are written in those Native cases; original source/guest joins, marker,
Task/root/cut and full conservative holds remain. Positive provider publication,
provider/TLS/usage and end-to-end results remain the explicitly authorized
operator/provider cases after integration. These focused checks do not qualify
those operations or the later complete verification matrix.

Three focused native original Task cases pass retained preparation, canonical
Task refusal and directly witnessed pending cancellation under an owned SQLite
writer lock. They preserve actual input/hold/offer/turn, full parent charge and
joined guest cleanup, with no source child, Dispatch/fact/event/terminal or key.
The directly affected standalone preparation bank also passes. These checks do
not pinpoint an inner subwait or qualify broader cancellation/source/provider
behavior.

Four focused native controller cases pass Ready, canonical Task refusal and
directly witnessed pending cancellation before and after an actual source child
starts. They retain original source/input/hold/root custody through joined
cleanup, with no Dispatch/fact/event/terminal or provider operation. The affected
standalone compatibility bank passes all five cases under the same five-second
startup cut and pinned inputs. An earlier attempt times out at initial Task
readiness before reaching source launch. Its cause remains owned before affected
qualification; a later pass does not attribute it. Completion collection is
implemented below, followed by stopped accounting; continuing pump remains later.

`SystemBrokerInputs.from_task_startup` requires the actual `SerialStartup` that
received complete validated Task data. It claims preparation before parsing or
opening files, borrows that owner's original control and completed bytes, and
checks the original scope, startup clock, finite deadline and exact parent
cancellation Event. It does not accept replacement Task bytes. The existing Task
input records stay protocol4 and Task DATA stays version1/2; protocol5 identifies
only this separate preparation policy.

```python
# startup already owns the complete original Task input and imported endpoints.
with SystemBrokerInputs.from_task_startup(
        system_payload, startup, deadline=original_cut,
        cancel=original_cancel.is_set) as inputs:
    with SystemBrokerCall(inputs, 1) as call:
        labels = call.offer_frame()  # serial protocol3 DATA, no send or grant
        call.check_preparation()
```

The input owner opens the protected profile and prepares the fixed Task session,
including its original private Task file, images and inference FIFO. It performs
no runtime query or execution. A call claims this same startup's original source
slot and reply reader before reading one actual FIFO frame, then rechecks
startup/input/cancellation custody after the read and staging. The canonical
request is checked against the host byte and output limits before a fresh
exclusive attempt is created. Only an implicit output default may decrease to
the configured maximum; an explicit excess refuses. The staged directory holds
`request.json` alone, with no copied CA or credential.

Call close releases its owned request handles without closing the borrowed
startup, slot or profile. The outer input owner retains profile/session sources
through actual pending VM cleanup, and the caller retains startup until original
readers and consumers have joined before `finish()`. Construction failure stops
further root work while retaining borrowed read/slot handles for that joined
boundary. Primary failures and cleanup failures remain visible together.

Three focused controls pass, including19 isolated actors with actual native
bootstrap imports, completed Task bytes, original slots and FIFO staging.
They cover Task versions1/2, duplicate preparation/call, foreign/missing scope or
input, fixture/selector refusal, cancellation and root stop after a read, finite
clock limits, partial construction and original pending-child source lifetime.
Runtime/image results and the pending child are simulated. A process audit
refuses credential-file opens; no provider or VM runs. Current Workers and
shipped per-call launchers do not yet select this library. The fixed system Task
child and original Rust source API select its input/session preparation. Original
seven-source publication is available below, together with protected
Session/control and fixed producer
composition. Original reply/FIFO delivery follows here; exact system execution
coordination is available below; original Rust Task/source APIs are implemented
separately, while per-call Node Dispatch and SDK/CLI routing remain integration work.

### Original system reply and guest FIFO delivery

`SystemBrokerCall.receive_response()` reads only that call's claimed original
`GuestReplyReader`. It accepts no caller descriptor, bytes, result, labels or new
deadline. It consumes both call and physical reader attempts before checks or
I/O, and requires completed original seven-source export. The closed system
metadata family is protocol1/`system_source_response`; fixture metadata refuses.
The actual scope/sequence must match, and body length must fit both the shared
one-MiB ceiling and this original host call's response maximum. Complete body and
EOF are required; truncation, extra bytes and repeat attempts refuse.

The first received byte fixes a cutoff at the earlier of the original input
deadline and five seconds later. Subsequent reads and guest delivery retain that
same cutoff. Source, original slot/reader, cancellation and time checks surround
waits and I/O. Failure cancels original work while retaining the borrowed physical
reply reader, source bridge, call and input owners for their original cleanup.

```python
from harness_system_broker_response import write_response as write_system_response

# Used inside the original system execution/controller's retained source scope.
reply = call.receive_response()
delivery = write_system_response(inputs.reader, reply)
delivery.require_original(call, reply, inputs.reader)
```

`SystemCallReply` gives its bytes only to that exact original call. The separate
writer accepts only the actual guest inference channel belonging to that call's
input/session and that exact system reply type. Fixture channel reply APIs remain
closed. The writer takes no caller body, status, FD or replacement cutoff; it
encodes one bounded status200 inference response on the original protected FIFO.
It rechecks original custody and FIFO identity before and after waits and writes,
then records `SystemResponseDelivery` only after a complete successful write.
Foreign inputs refuse before consuming or cancelling the original delivery.

Delivery failure poisons and closes the channel's local FIFO duplicates after
leaving its I/O locks, retaining original use and cleanup failures together.
It releases no original call/input/startup/source or accounting owner. Reply and
delivery identity remain inspectable after closure as DATA. Full local write
counts prove neither guest consumption nor original Node/source completion,
cleanup, usage, budget release or permission for another call.

One focused bank passes across17 fresh actual native startup/slot/source-export/
reply-pipe/FIFO actors. It checks exact bytes and once-only ownership, immutable
receipts, bounded metadata, fixture/foreign refusal, fragmented reads and writes,
cancelled partial receipt, source replacement, actual full-FIFO backpressure at
the frozen first-byte cut, expiry without a write, retained root handles and
original write plus cleanup causes. Runtime/image fixtures are simulated;
credential opens, provider requests and VM starts are zero. Current Workers do
not select the system path. Original Rust Task/source readiness is available
separately; successful reply delivery, per-call Dispatch and SDK/CLI settings
selection remain later integration and qualification.

### Original system parent and exchange

`SystemSerialParent` claims the actual `SerialStartup` control reader and retains
its original finite cutoff, slot capacity and cancellation Event. It accepts only
`SystemBrokerInputs` from that same startup/control/cut and exact bound Event.
Fixture parent/exchange physical types remain closed. Startup imports and complete
Task input precede this reader; the owning flow retains startup through input and
consumer cleanup, joins its actual reader, then finishes physical root custody.

The parent arms execution against those exact input owners, receives one strict
protocol3 `execute_guest` frame on its original control pipe, and allows that same
input owner to consume it once. Copied frame labels and the local taken flag
supply no Node or spending authority. The actual Node route must separately
establish original source/admission and both budgets. Early, repeated, foreign or
malformed input cancels original work without renewing its cutoff.

Only after that consumed execution does `SystemCallExchange(inputs, parent)`
construct one original call at the parent's next actual slot. There is no caller
sequence, bridge FD, command, cutoff, result or permit argument. Construction
publishes nothing; its owner returns before the original FIFO/call/source exchange
starts. The consuming operation is:

```python
# Original execution owns inputs/parent/startup and has taken its received frame.
exchange = SystemCallExchange(inputs, parent)
received = exchange.receive_response()
# A SystemCallReply is delivered using the exact FIFO writer described above.
# A matching refused/unknown notice ends work without a retry or usage claim.
```

The exchange arms its exact current call before publishing its strict serial
protocol3 offer, exports only that call's actual seven sources, then receives its
original typed reply. Publication consumes once before source checks or I/O and
retains the original cutoff through backpressure. Failure sets the actual parent
cancellation Event; it leaves the live read/channel owner for the enclosing flow
to join and finish. A repeated publication cannot stop that owner under its
reader. Original publication and cancellation failures remain visible together.

Refused/unknown notices are matched against the current actual call and retained
on the exchange, including a notice racing a final source or reply guard. They
cancel work and shut down the borrowed source bridge without physically releasing
startup. Other errors retain original reply/call/input owners, stop local source
I/O, cancel and join the actual parent reader, preserving cleanup failures with
the original cause. Exchange close is explicit local cleanup; it grants no
source-child/VM cleanup, refund, accounting settlement or automatic retry.

Protocol3 `source_consumed` DATA may arrive early and stay held. It advances no
slot. `parent.retire_success(exchange)` requires that exact live attempted
exchange and original call, its completed original source export, its exact
`SystemCallReply` and full `SystemResponseDelivery`, no notice/error, plus this
reader's matching once-received source-consumed labels. It retains both actual
prior owners before advancing to the next originally imported slot. It resets
neither cancellation nor time and creates no new capacity or Node allowance.
Actual per-call Node grants and budgets remain mandatory. Retain retired
exchanges through joined execution cleanup before closing their local resources.

One focused bank passes across16 fresh actual native startup/control/slot/source
export/reply/FIFO actors. It covers complete and fragmented grants, foreign and
premature exchange refusal, repeated grant/take/publication, early/foreign/
duplicate source data, refused/unknown notices, full delivery before retirement,
capacity exhaustion and original export plus shutdown causes. Runtime/image
fixtures and reply peers are controlled; key opens, provider calls and VM starts
are zero. This qualifies the local parent/exchange library. System VM coordination
is available below and original Rust Task/source readiness is implemented
separately; per-call Dispatch and SDK/CLI selection remain later work.

### Original system VM and broker coordination

`SystemBrokerExecution(inputs, parent)` accepts only the actual system input and
parent owners above. Construction starts nothing and accepts no command, port,
source FD, caller result, replacement cutoff or permit. Its immutable
`SystemBrokerTurn` retains the actual thread before attempting native startup.
Start consumes that parent's once-received execution frame and requires the main
thread and standard signal handlers. SIGINT during startup is deferred until
native acknowledgement, then cancellation and joined cleanup preserve the cause.
An unconfirmed native start keeps ownership; no bounded cleanup time is claimed.

The system coordinator validates its actual running thread, turn, parent, input,
Session and original Task object/cut before consuming that Session once and using
its shared private VM execution code. The fixture coordinator's separate exact
type gate rejects the new type. The configured guest port comes only from
the original system input; the caller supplies no VM argument or fresh lifetime.

The broker thread waits on the actual protected request FIFO, retains each
original exchange before publication, delivers its exact reply, then waits for
that parent's matching source-consumed DATA and retires the same delivered call.
Only originally imported slots are available. After capacity is exhausted,
further bounded inference frames receive the fixed status403 capacity response,
up to16 frames; their body is not parsed or staged and no source/key/provider
attempt is created. Joined VM return can stop an idle or partial denial read.

A successful VM return does not cancel a first reply still finishing its original
write guard. The coordinator joins that broker under the existing cutoff, then
performs exception-aware Session/image cleanup while original exchanges, call
sources and outer profile remain held. It retains original pending VM children
through cleanup, including causes inside groups/chains, and preserves use, join
and cleanup failures. The caller explicitly closes the coordinator after `run()`
returns or raises inside the retained input scope. Local close joins before
closing exchanges; the outer fixed flow still owns the parent/root finish.

```python
execution = SystemBrokerExecution(inputs, parent)
try:
    execution.run()  # original parent must have actually received its frame
finally:
    execution.close()  # keep original input/profile/root scopes around cleanup
```

After actual coordinator, call, Session and outer input cleanup, the caller may
invoke `execution.publish_observation()` once under the original cutoff. Every
actual exchange must match a retained successful retirement and original local
reply/delivery owner. It publishes bounded protocol4 Task answer DATA followed by
protocol3 guest lifecycle observations on the original control pipe. Publication
refuses when there is no exchange, cleanup failed, delivery is missing, or the
attempt was already consumed. Provider usage and outer outcome remain unknown;
launch qualification remains false. These
records cannot settle Node accounting or establish goal completion, guest/source
cleanup, paid authority or permission for another execution.

One focused bank passes across13 fresh native startup/control/slot/FIFO/thread
actors with a simulated VM producer. Checks cover one/two calls and distinct
original slots, capacity denial, stopping a partial denial, successful VM return
during a held final reply guard, no-grant/custom-handler/post-native-start
refusal, original VM plus source-close failures, bad request and once-only
execution/observation. A controlled pending child is reaped once after broker
join while actual call/profile/VM source FDs remain open, before source cleanup.
Successful Task answer/observation bytes follow cleanup; zero-call and failed
runs publish none. Runtime/images/VM reports and reply peers are simulated;
credential opens, provider calls and VM processes are zero. Fixed system Task
startup is implemented below and original Rust Task/source readiness is
available separately; per-call Dispatch and SDK/CLI selection remain later work.

### Fixed system Task startup

`harness_system_task_broker_worker.py` is a separate fixed isolated main, with no
arguments or command, model, endpoint, credential, FD or lifetime selectors. It
requires Python isolation, no site loading and no bytecode writes. Before any
reader thread, the actual process must have only its three fixed stdio roles:
startup socket on stdin and OS null stdout/stderr. Extra open descriptors refuse.
It adopts the original bounded startup rights once and emits the causal
`RB-GUEST-CLOCK-1\n` preface on the imported control write pipe.

The worker receives closed preparation5 followed by complete validated Task4
records before constructing its sole system parent reader. It prepares the
protected input owner under that original startup clock, finite cutoff and exact
parent cancellation Event. Readiness is a separate closed family:

```json
{"protocol":5,"kind":"guest_system_task_broker_ready","scope_id":"example-scope"}
```

Readiness grants no execution. Only the original parent's actually received,
matching once-only protocol3 execution frame starts the system coordinator. A
parent close before execution releases preparation without starting a VM. The
original work cutoff is never renewed by readiness, an exchange or cleanup.

The fixed flow retains the input/profile while the coordinator joins its broker
and consumes original pending VM cleanup. It closes that coordinator even when
execution fails, retaining simultaneous use and close failures together. Only
after the outer input scope closes may a successful run publish its bounded Task
answer4 and observation3. The parent reader then joins before control/root
finish. Original pending-reader cleanup is consumed before final startup release;
the main returns a coarse status without writing diagnostics to stdio.

Focused controls enter this actual main in fresh child processes with real
startup rights, control/reply pipes and FIFOs. Runtime/image qualification, VM
execution, reports and the reply peer are explicitly simulated. They cover
ordinary/context/boundary Task input, success, expiry, parent closure, family and
image refusal, a foreign grant, VM failure, simultaneous close failure and pending
reader cleanup. They qualify local composition only: no actual VM, provider, key,
Node admission, system TLS trust, cross-harness or LAN exchange is exercised.
The prospective fixed-main source closure fits the unchanged128-file/1 MiB bounds;
original Rust Task/source selection is described separately. Shipped
SDK/Worker/CLI selection and paid-provider qualification remain separate tasks.

### Publish the original system call sources

`SystemInputSender(call)` accepts only the actual staged `SystemBrokerCall` and
captures that call's original claimed startup source bridge. It takes no bridge,
FD, path, scope, sequence or deadline arguments. The original Task input owner,
call and startup remain held by the trusted caller:

```python
sender = SystemInputSender(call)
try:
    sender.publish()  # original seven handles; no producer or Node grant
    # Keep original owners alive through their actual consumers and cleanup.
finally:
    sender.close()  # bridge shutdown only; startup owns physical close
```

Publication consumes the original call's export attempt before checks or I/O, so
a second wrapper cannot repeat it. Call and input locks retain the actual source
handles across the send. Session checks stay outside the provider lock; local
checks revalidate root/slot/reply, original cancellation, source associations and
file versions after waits. File pins must match their original held stamps;
a mutation between a source check and metadata capture cannot become a new
accepted version. One cut is capped by the original root deadline and five
seconds. Rights accompany only the first successful byte; interrupted attempts
and partial writes do not duplicate them.

Failure shuts down the borrowed bridge while retaining original handles and
records both the primary failure and an unexpected shutdown failure. Local
shutdown is not physical descriptor close or consumer cleanup. Success proves
bytes were sent, not peer adoption, original Node admission, spending authority,
provider completion or accounting release. The receiver above separately checks
actual source custody and protected producer inputs.

Two focused controls pass across13 isolated actual native startup/socket actors.
They cover exact seven original handles and protected-input comparison, partial
and interrupted writes, two wrappers sharing one original export, changed source
or flags, cancellation, real backpressure at the original cut, partial-rights
cleanup, root stop after a wait, a file-version capture race and original call
close coordination. Runtime/image fixtures are simulated; key opens, provider
calls and VM starts are zero. All helper threads join before quiescent receive.
The original Rust system source path below now starts this library through its
actual Node input. Worker/SDK/CLI selection and normal-entry qualification still
need integration; source readiness creates no provider Dispatch.

### Rust system producer configuration and source holding

The system producer has a separate Rust configuration and held-source type:

```rust,ignore
let config = HostSystemSourceConfig::new(
    "target/private/provider.json",
    "target/private/attempts/call-1",
    4000,
)?;
let sources = config.prepare_sources()?;
sources.check()?;
```

`HostSystemSourceConfig` accepts only distinct canonical repository-relative
profile and work paths and a lifetime of1–30000 whole milliseconds. It has no
fixture port, CA, scope, call ID, Task, endpoint, model, credential, command or
descriptor input. Construction opens no file. Its read-only getters return
configuration DATA, and cloning that DATA creates no original-call custody.

`prepare_sources()` consumes that configuration and returns
`SystemSourceWorkerSources`, holding only the fixed
`scripts/harness_system_source_worker.py` and the existing private work directory.
The original root/source/work guards apply: owned same-volume protected names,
regular single-link bounded source, no source writable by group or others,
symlink or changed stamp, and private work identity. Equal bytes or an equal
directory name cannot replace an already held source or work directory.
`check()` reopens protected
names and compares the original custody. The configured profile, request,
credential and runtime remain unopened; even a missing profile is allowed at
this source-holding stage. Imported modules and worker origin are not
authenticated by this entrypoint hold.

The source holder cannot be cloned and exposes no launch or grant method.
Configuration lifetime is a snapshot, with no running work cut to renew.
Actual original system Call/slot/pending-input association is available through
the separate factory described earlier; its Task-bound request preparation is
below. The original child path below supplies clock/Ready handoff; original
Node marker/current grant checks are described earlier, and stopped accounting
is described below. Existing fixture configuration, inputs
and producer selection stay separate; this configuration API converts none of them.

Three focused Rust controls pass actual current source/work holding and strict
configuration, source-family, equal-byte replacement, writable-source, symlink,
hard-link and replaced/private-work refusals. No profile/request/key open,
original Task/Call/source receipt, child, runtime query or provider operation is
part of this source-holding check. It qualifies this foundation; the original
input/preparation and fixed child path below are separate, with provider
execution/accounting still pending.

### Original system input prepares its staged Task request

The actual original system input has its own consuming preparation method:

```rust,ignore
let input = worker.reserve_system_producer_input().await?;
let prepared = input.prepare_system_source().await?;
prepared.check()?;
let frame = prepared.preparation_frame()?; // DATA only; no channel write
let snapshot = prepared.config();

// Inspection ends before the later fixed source child/consumer.
worker.cancel_guest();
let pending = prepared.into_input().into_pending().unwrap();
drop(pending); // the actual journal hold remains conservative
let stopped = worker.finish()?;
```

`PreparedGuestSystemSource` retains the actual pending input, original fixed
system source, private work directory and protected staged `request.json`.
Preparation checks the request's original extent, SHA256 and exact Task content,
then retains its descriptor and bytes. Later checks reopen the same protected
name and compare its original identity/version and bytes; equal-byte replacement
cannot substitute another inode. Fixture and system entrypoints are separately
typed and share the existing physical Task-request reader. System preparation
also requires the fixed system source family.

The preparation attempt is claimed before its first await or open. Fresh actual
canonical Task admission surrounds request holding, with current original input,
endpoint, source/context and work-time checks. Refusal returns the exact
`GuestSystemProducerInputError` owner with its pending call and endpoint; no
source child starts. Cancellation closes original control, and journal/root
holds remain conservative. `into_input()` retains the spent attempt: returning
the input cannot start another preparation or renew its time.

The profile path, work path and lifetime come solely from the retained original
system policy/offer. A private absolute cut is the earlier of the original work
cut and preparation-start plus policy lifetime, including admission/request
preparation waits. Whole milliseconds are rounded down. The config getter is
preparation-time DATA; every frame re-derives remaining time from that same cut.
Expired or sub-millisecond preparation refuses. Finite request/output/lifetime
bounds must fit the original pending hold. The bounded frame directly selects
`prepare_system_source`1, nested `prepare_system`1 and staged Call2; no fixture
policy or input is converted.

This stage holds the Task request and fixed source/work. Its profile path is
policy DATA: it opens no provider profile, credential, runtime or provider
connection. The original child path below supplies seven-source adoption,
causal source clock/Ready and direct child joins. Fresh provider Dispatch remains
following integration.
Frames and config copies supply no source-origin, usage, refund or goal proof.

A focused current isolated Python/Rust DATA control passes closed family and
selector refusal, frame extent and shortened-cut checks with explicit canonical
private empty bytecode lookup under `-I`. Five selected native original Task
cases pass preparation, changed request, changed canonical Task, equal-byte
request replacement, expiration and spent-attempt refusal. Exact original hold,
Task/root/deadline/full parent charge remain through joined Task-worker cleanup,
with no source child, Dispatch/fact/event/terminal or key. The directly affected
legacy protected-request reader control passes too. These are focused preparation
checks; source readiness is below and provider/accounting qualification remains later.

### Original fixed system producer child and readiness

The original prepared system source can start its fixed child:

```rust,ignore
let prepared = worker.reserve_system_producer_input().await?
    .prepare_system_source().await?;
let mut source = prepared.launch_system_source().await?;
let ready = source.receive_ready()?;
let call_id = ready.call_id().to_owned(); // original received DATA only

// Stop before provider Dispatch; this API does not grant provider work.
let stopped = source.finish()?;
assert_eq!(stopped.hold().call_id, call_id);
let pending = stopped.into_input().into_pending().unwrap();
drop(pending); // no automatic refund or settlement
let guest = worker.finish()?;
```

`GuestSystemSourceWorker` owns the actual preparation/input/call hold, sole
source/reply endpoints, private directional control, fixed interpreter/builder
and exact direct child. It accepts no caller program, command, descriptor,
profile, labels or deadline. Its checked Node marker sends no grant bytes;
`grant_checked()` is the separate current publication boundary described above.
The fixture owner/policy/Ready1 stay separate. Physical pipe creation, fixed installed
interpreter checks, bootstrap, causal source clock and spawn helper are shared.

Launch claims before awaiting original Task admission. Source/context/work-cut,
held request/source/work and interpreter checks surround child setup. Its fixed
isolated no-site/no-bytecode Python command uses an explicit private cache prefix,
repository-derived cwd/HOME/TMPDIR, cleared environment and only the trusted host
tool PATH. The builder owns each original endpoint before spawn, so setup errors
retain it with the original input. No caller command or diagnostic output channel
can replace stdout's source bridge or stderr's typed response pipe.

After bootstrap, the child must send the exact causal `RB-SOURCE-CLOCK-1` preface.
The parent freshly checks canonical Task admission and original source/cut before
deriving and publishing remaining preparation milliseconds. Spawn and queue delay
consume the same absolute cut. The original readiness cut is capped at five
seconds and never extended by partial reads or later checks.

The fixed child adopts and compares the original seven protected source handles
before runtime/key preparation. Readiness therefore can perform the public runtime
queries and protected key read; it performs no provider operation without the
separate actual dispatch. `GuestSystemSourceReady` accepts only strict system
Ready2 and exact actual scope/call/offer request/output extents, with positive
response extent bounded by the original hold. Unknown/duplicate fields, fixture
Ready1 or foreign labels/extents refuse. Its getters and retained `readiness()`
are DATA, with no usage, unused-work, source-consumed, refund or goal proof.

Ready receipt claims before I/O. Failure or repetition closes the source and
original guest controls, retaining actual owners. Launch/refusal/finish errors
return `GuestSystemSourceProcessError`; `into_parts()` preserves the error and
source owner. Cancellation or dropping an unretired source closes both controls and directly
waits for the exact source child. Interrupted waits retry; ownership loss is retained rather
than waiting again. No detached reaper or PID signal is used. Direct cleanup may
outlive the work cut. `StoppedGuestSystemSource` retains hold/status/Ready DATA
and recovers the same input only after cleanup; its moved endpoint and spent
attempts grant no retry. The guest worker remains borrowed until source/input
loans end, enforcing source cleanup before exclusive guest finish.

Five selected native original Node/Task/source cases pass actual Ready, clean
pre-dispatch source exit, repeated Ready refusal, missing synthetic key refusal,
changed canonical Task and expiry before source spawn. Original root/Task/cut and
exact conservative hold remain, with no Dispatch/fact/event/terminal/refund.
The fixture-owned key is explicitly synthetic; no real provider credential or
operation is used. Focused strict Ready DATA and shared clock checks pass too.
Original per-call marker and current grant/budget checks are described above.
Completion collection and stopped accounting are described next. Actual provider
publication and full source/terminal qualification remain subsequent work.

### Collect completion from the retained system source

The original system controller can collect its source's bounded metadata after
its own successful grant:

```rust,ignore
// The actual source and its original successful grant remain inside call.
let phase = call.receive_completion(); // only Granted performs the blocking read
if phase == GuestSystemSourceCallPhase::CompletionReceived {
    let data = call.completion().unwrap();
    let independent_input = data.input_tokens(); // None stays unknown
    let independent_output = data.output_tokens();
}
// Keep call through direct child cleanup and the subsequent accounting step.
// Current finish() is abort: it closes the guest as well as the source.
call.finish();
```

The same zero-argument `receive_completion()` exists on the actual source worker.
It claims its attempt before checks or I/O, requires that source's full grant
publication and actual committed marker, then reads only its held original
control. It accepts no caller frame, completion, labels, descriptor or deadline.
A single fresh wait of at most five seconds bounds metadata collection. This
renews no provider, source, Task, context or root spending time.

Before and after reading, the owner checks its actual retained worker/turn/slot,
stored offer, original hold and policy, Task-bound request, fixed source/work,
interpreter and guest source custody. These late metadata checks do not require
an unexpired spending cut or open guest control; they cannot be used as launch,
marker or grant predicates. They issue no fresh work. Existing live gates keep
all their current admission/context/time checks.

The shared strict completion1 parser requires exactly `completed`, the original
scope and call, `calls: 1` and both independent input/output token fields. Each
field must be explicit null or an integer from zero through2^63−1. Missing,
duplicate, unknown or malformed fields, wrong binding/family, oversized frames,
partial EOF and expired read waits refuse. System grant/Ready2 remain separate
from this deliberately shared sanitized metadata1 family.

`GuestSystemSourceCompletion` has no public constructor, clone or deserializer.
Its count getters and private debug presentation expose no source, request,
credential or response text. Unknown dimensions remain unknown: token metadata
cannot supply request/response bytes, wall time, money or a root settlement.
The source's original Python flow constructs counts from its bound completed
response, exits protected Session/capsule cleanup, attempts reply and completion
publication independently, then joins its actual parent watcher. Received counts
alone therefore prove neither successful reply delivery nor the final child join.

The controller stores `CompletionReceived` or `CompletionFailed` with the actual
source and first read error. Wrong-stage/repeated controller calls preserve
state without I/O. Directly repeating the source method refuses and closes both
controls, retaining previously collected data. Source/stop/process-error and
controller getters retain any actual completion and write-started/published
observations. Abort finish directly joins the original source, preserving any
prior completion error; it closes the guest and creates no known-source,
source-consumed, usage/refund or next-call proof. The separate checked source
retirement below can preserve the guest after original completion. Stopped
accounting, guarded consumption and the retained system pump follow.

Three selected shared-parser controls pass strict binding/schema/counts,
queued data after peer closure, framing and finite-read refusal. The four-case
actual Native bank above additionally checks early source completion refusal,
spent direct read, wrong-stage controller calls and absence of completion through
joined cleanup, preserving the original Task/root/cut/hold/full local charge.
Its verified key is synthetic, and it sends no grant bytes or provider request.
These checks compile both affected Rust targets and exercise actual refusal
custody; they do not qualify successful provider completion, late post-publication
receipts, storage accounting, continuing guest work or the later full matrix.

### Retire the completed original system source

A successfully collected original system completion can take a separate source
cleanup path while retaining its original live guest:

```rust,ignore
if call.receive_completion() == GuestSystemSourceCallPhase::CompletionReceived {
    let phase = call.retire_checked(); // original source-only cleanup and join
    if phase == GuestSystemSourceCallPhase::Stopped && call.source_retired() {
        call.record_fact().await; // original accounting, not another call
    }
}
// Keep the original controller, guest and root until guarded consumption/cleanup.
```

The same consuming `retire_checked()` exists on the actual source worker and
returns its original `StoppedGuestSystemSource` or `GuestSystemSourceProcessError`.
No caller completion, status, phase, child, labels, channel or cutoff enters.
The source claims its retirement attempt before checks. It requires its own
actual full grant publication, retained completion, Ready, original dispatched
owner and held started child. It checks exact original input/Task/slot/offer,
request, fixed source/work and interpreter custody, plus the original guest's
source/context/root work cut, before and after source cleanup. This renews no
spending time or budget and performs no provider operation.

Only the source control closes on this path. The same exact direct-child wait
used by abort consumes the original child, retrying interruptions and preserving
lost wait ownership rather than waiting again. Python metadata precedes its
watcher/direct-child exit, so the method additionally requires that actual
child's successful exit. Source close, wait, child failure or a final guard
failure aborts original guest control and retains the actual source and error.
It creates no replacement wait, detached reaper or PID signal.

A private retired disposition is set only after all successful checks and
cleanup. Dropping that already cleaned owner, or recovering its original input,
does not later abort the guest. Ordinary `finish()` and dropping an unretired
source keep their existing abort behavior. The guest stays borrowed while the
retired source/input/controller owns its original loans.

The controller accepts retirement only from actual `CompletionReceived`.
Success retains the same stopped owner; failure retains `FinishFailed` with its
actual process-error owner. Wrong-stage and repeated operations remain inert.
`source_retired()` on controller/stopped/error custody is a readonly cleanup
observation. Counts, a true flag, `Stopped`, a successful status or a copied fact
cannot publish source-consumed or advance an ordinal. The subsequent private
known-source proof below uses the actual retired owner, canonical Completed
fact and original controller/slot, with no earlier source error. The retained
serial pump below sequences those operations without replacing their owners.

One selected actual Native bank passes two original Task/source cases:
uncompleted direct retirement and repetition refuse while retaining actual
abort custody; wrong-stage controller retirement preserves its original phase
before and after marker/abort. Original source/guest joins, Task/root/cut/offer,
held call/full local parent and conservative Unused/Unknown accounting remain.
The verified key is synthetic, with no grant bytes, provider request, consumed
frame, slot advance or root terminal. The whole affected Rust target compiles.
These focused refusal/abort checks do not qualify successful provider retirement,
the preserved guest's positive continuation, late/fault cases, the later full
matrix or LAN use; actual provider cases remain separately authorized after
integration.

### Record the original stopped system call

After the original source's direct child has been joined, retain its controller
and record only that owner's accounting intent:

```rust,ignore
call.finish(); // abort source and guest; successful continuing retirement is later
let phase = call.record_fact().await;
if phase == GuestSystemSourceCallPhase::FactRecorded {
    let fact = call.recorded_fact().unwrap(); // may be OutcomeUnknown
}
// Keep this actual controller/root until original guest cleanup and finalization.
```

`StoppedGuestSystemSource.resolve().await` offers the same original stopped
operation directly. Neither entry accepts usage, receipt, reason, time, labels,
replacement call or serialized snapshot. The actual stopped owner retains the
original input/Task/slot/hold, child status, protected completion and publication
observations. Original evidence and its first resolution time freeze before
storage awaits; retries reuse them. A received completion contributes independent
input/output counts only. Unobserved byte and wall-time dimensions keep their
original maxima. Recorded overruns remain visible rather than being clamped.

The unchanged canonical immediate transaction compares the immutable original
scope, exact call/maximum and tracked boundary, then checks durable Dispatch and
appends the matching canonical lifecycle fact atomically:

| Original stopped evidence | Canonical fact and charge |
| --- | --- |
| Dispatch and protected completion | `Completed`; count observable dimensions, retain other maxima |
| Dispatch without protected completion | `OutcomeUnknown`; retain the whole call maximum |
| No Dispatch and original never-granted proof | `Unused`; zero call charge, retain the original hold row and full local parent |
| No Dispatch without original unused proof | Refuse; preserve conservative custody |

Never-granted proof for a started source additionally checks the actual retained
fixed source/work/Task request, interpreter and original input/guest custody.
A copied false publication flag, Ready or successful exit does not provide it.
A durable marker remains Unknown without completion even when this owner never
started a grant write. Canceling a marker wait supplies no fake Pending owner;
the same original retained hold/turn can be resolved only through this joined
source and the atomic durable lifecycle check.

This is late accounting, so original admission closure or an elapsed spending
cut does not authorize or prevent recording genuine retained evidence. The
transaction grants no fresh execution, retry or allowance. It does not delete
the original hold, settle/release the local parent or finalize the root. A
`FactRecorded` phase and copied record are DATA, with no successful source
retirement, source-consumed publication or next-slot authority.

The controller stores the stopped owner in `RecordingFact` before awaiting
storage. Cancellation retains that owner and frozen intent in place.
`FactRecordFailed` keeps the exact storage error, earlier source I/O cause and
stopped owner. Repetition reports failure without retrying or replacing a cause.
An explicit metadata retry transfers the storage error synchronously:

```rust,ignore
let first_storage_error = call.prepare_fact_retry(); // retain outside the future
let phase = call.record_fact().await; // same frozen metadata, no producer restart
```

`prepare_fact_retry()` changes only an actual failed record to `RecordingFact`;
other states remain unchanged. A subsequent failure stays with that same owner,
while the caller retains the prior transferred error. Successful recording
stores its canonical fact on the original stopped owner and controller;
repetition returns it without another append. Completion, marker, readiness and
publication observations remain inspectable through all recording states.
The original guest stays borrowed until those actual source/input loans end.

The selected canonical SQLite resolution control passes unused/unknown, late
independent counts and idempotent metadata replay. Both affected Rust targets
compile. The actual Native bank passes three original Node/Task/source cases:
Unused before any marker/grant, marker-without-completion Unknown, and a real
storage failure followed by directly witnessed Pending cancellation and same
frozen metadata retry. The first storage error remains inspectable outside the
retry future; the committed fact keeps the first frozen timestamp. Repetition
adds no fact. The full original hold row and local parent remain; Unused has
zero call charge and Unknown retains every maximum. Original Task/root/cut/offer,
source and guest joins are checked, with no event or root terminal. The first
Native compile caught a boxed stopped-owner loan in the test; an explicit
recovery scope ends it before exclusive guest finish. The same bank then passes.
Run these selected commands sequentially after host-memory admission:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --lib -j1 \
  bound_host_fixture_resolution_storage_unused_unknown_late_counts_and_replay \
  -- --nocapture --test-threads=1

REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/5aff2e1dd7604c499dded9e7a0894a53 \
REASONBRAID_NATIVE_GUEST_ASSETS=target/harness-gateway-probes/assets \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery -j1 \
  guest_native::system_fact::bound_native_system_facts_keep_original_unused_unknown_and_frozen_retry \
  -- --exact --ignored --nocapture --test-threads=1
```

The Native key is verified synthetic; no provider grant or request occurs.
These focused checks establish this bounded accounting behavior, not successful
provider completion, post-publication/late system receipts, continuing retirement,
source-consumed/pump/root settlement, Worker/CLI, LAN or the later full matrices.
Those remain separately owned. The earlier implementation-only checkpoint did
not establish these results; the subsequent focused checks do.


### Publish consumption from the known original system source

After original completion, checked source retirement and canonical accounting,
the same system controller can publish its lifecycle transition:

```rust,ignore
call.retire_checked();
call.record_fact().await;
let phase = call.publish_source_consumed();
let original_publication_error = call.source_consumption_error();
// Keep actual source/controller/guest/root custody, including any earlier cause.
```

`publish_source_consumed()` accepts no caller proof, completion, counts, fact,
labels, status, descriptor, ordinal or deadline. Its private borrowed
`KnownSystemSource` is constructed only from this actual controller's
`FactRecorded` owner with no prior source I/O error. It requires actual checked
retirement, started child with successful original wait, retained protected
completion and that owner's canonical `Completed` fact. It rechecks the exact
original source/input/request/work/interpreter, worker/turn and stable owned slot.
There is no public constructor, clone, deserializer or conversion from fixture
proofs or DATA flags.

The controller retains the actual slot reference when its original reservation
succeeds, before moving that input into custody. This anchor survives preparation,
launch, metadata waits and cleanup. It is not looked up again as a replacement
current offer. Proof checks compare original membership without locking the
current index; the publisher holds that sequencing mutex itself.

The separate system-mode worker publisher requires the exact same worker and
that slot at its current original index. It claims one publication, refuses a
prior notice, checks original live source/context/root work time, and derives
closed protocol3 `source_consumed` DATA from its actual scope and ordinal. Only
full bounded write and final proof/source/time checks advance that index. Old
slots, source owners, offers, claims, cancellation, time and capacity never reset.
The fixture publisher keeps its own exact proof and mode gate; only the existing
physical lifecycle encoder/writer is shared.

This lifecycle frame allocates no allowance and authorizes no next provider
operation. Original fresh Node admission and both budgets still gate the next
call. The Python parent can hold early matching labels, but separately requires
its actual successful source export, original reply and full FIFO delivery before
retiring that exchange. Local full publication alone proves neither peer
consumption nor a Task result or root terminal.

The controller stores `PublishingSourceConsumed` before validation/I/O, then
`SourceConsumed` after successful guarded local advancement or
`SourceConsumptionFailed` with the first original error. Failure closes original
guest control and retains the actual stopped source, canonical fact and prior
source cause. A partial or fully written but later failed publication is
uncertain and cannot be resent. Repeated or wrong-stage operations remain inert.
`source_consumption_error()` retains the first cause; `into_custody()` transfers
it together with the original stopped owner and earlier source I/O error through
`GuestSystemSourceCallCustody::SourceConsumptionFailed`. Readiness, marker,
completion, fact and retirement/publication observations remain available.

One selected actual Native bank passes original Unused and OutcomeUnknown cases.
Even with successful source exit, matching original labels and a saved canonical
fact, they refuse the private known-source prerequisite before publishing.
Wrong-stage/repeated calls and metadata reinspection preserve the phase, first
error, original owner/fact/hold/Task/root/full parent and joined cleanup. Verified
synthetic keys remain unchanged, with no grant bytes, provider request, consumed
frame, new slot or root terminal. The affected target compiles. These are focused
proof-refusal checks; successful provider-backed publication/advancement and
continuation, partial-write/fault matrices, Worker/CLI, LAN and full qualification
remain separately owned after integration and authority. The Node pump and owning
Task execution below are implemented at their focused refusal bars.

### Retained original system serial Node pump

`worker.prepare_system_serial_source_run()` claims one inert pump from the
untouched original system Task worker. Its exact mode, once claim and original
slot pool remain private. The fixture factory refuses this mode without claiming
the system pump; the new factory does not broaden fixture proofs or operations.
No hold, profile/key read, execution grant or producer starts at construction.
Original Ready and execution admission are still required before `step()` reads.

```rust,ignore
let mut pump = worker.prepare_system_serial_source_run()?;
// Receive original Ready and grant execution through this worker first.
match pump.step().await {
    GuestSystemSerialSourcePhase::SourceReady => {
        // The actual retired source and canonical fact are still held.
        // A later step attempts guarded source-consumed publication once.
    }
    _ => {
        // Inspect first_error() and the actual retained sources().
    }
}
pump.cleanup().await;
let original_parts = pump.into_parts();
// Keep pending original parts on their owning execution; they prove no goal.
```

Keep the pump on the original blocking turn thread. Each step borrows it while
all actual `GuestSystemSourceCall` controllers stay in its vector. A Call step
runs original reserve, checked preparation and launch, Ready, fresh marker and
checked grant, completion, checked source-only retirement and frozen accounting.
It returns `SourceReady` only after the private known retired source proof checks
that actual controller. The next separate step publishes consumption; only
successful guarded advancement returns `SourcePublished` and permits another
original event read. No caller-supplied count, labels, status or source selects
that transition. Every later call still needs original fresh Node admission and
both budgets.

An interrupted `RunningSource` stays with its actual controller and spent stage;
calling `step()` again cannot restart it. `first_error()` retains the first
receive, indexed source-stage or proof failure. The index refers to the retained
controller and original cause, rather than replacing them. Final
`ExecutionObserved` retains the original lifecycle DATA and every controller;
the worker separately retains the fully received original Task answer. Neither
observation nor `known_sources()` proves a goal, usage or root settlement.

`cleanup().await` stops new guest work, joins live original sources and records
only their original stopped/frozen facts. A canceled metadata wait retains
`RecordingFact` for that same operation. Failed metadata and lost native waits
stay pending for explicit recovery; cleanup does not silently retry them or
reset a producer, grant, lifecycle publication, clock or allowance.
`cleanup_ready()` is derived from actual original custody. Unstarted inputs or
an uncertain reservation retain their conservative holds; readiness supplies no
unused or refund proof. `into_parts()` transfers actual controllers and the first
error together. Drop requests stop and supplies no cleanup receipt. The owning
Task/report/root composition must resolve pending sources and end their loans
before consuming the actual guest.

One selected actual Native bank passes three cases through this pump: changed
canonical Task bytes refuse before reservation; a witnessed pending SQL
reservation survives cancellation without restart; and an actual missing-key
source readiness failure retains its first I/O cause, joins the source and
records canonical Unused. Repeated step/cleanup/transfer preserves the actual
worker, source/error, original Task/root/all scope fields/holds/full parent and
guest join. The affected target compiles without warnings. Verified synthetic
keys are removed before these operations, with no provider grant, consumed frame,
new slot, final observation, answer, event or root terminal. Successful
provider-backed continuation and the pending-fault matrices remain separately
owned. The owning Task execution below has focused refusal/recovery checks.
Provider TLS, live models, LAN and full CI require separate checks.

### Owning original system Task execution and finish

`GuestSystemTaskSerialExecution::spawn(original_attachment, guest, system_policy)`
creates one inert owning thread for the actual original Task. The host supplies
trusted `HostGuestConfig` and `HostGuestSystemCallPolicy` directly; no fixture
policy, CA, provider port, callback, descriptor or replacement root enters. Spawn
or unsupported-host refusal retains that attachment and both configuration
values. Both system Worker modes reach this component through original Work
and the system SDK binder.

```rust,ignore
let mut execution = GuestSystemTaskSerialExecution::spawn(
    original_attachment, guest, system_policy,
)?;
let control = execution.control().expect("original execution retained");
let observations = execution.take_observations();
control.start()?; // once; stop is intent, not a cleanup receipt
// Retain execution outside any cancelable observer future.
// Consume its blocking into_result() on an owning/blocking thread.
```

The thread begins the original attachment under its captured Task/context and
root cutoff, prepares the separate protected system Task sources, receives
Ready5, then applies original fresh execution admission. It runs the retained
system Node pump on that same stack. All actual source loans remain there
through cleanup and pending metadata recovery; they cannot cross a static joined
result. The bounded observation DATA and actual returned root/preparation custody
share existing representations. System source errors and the joined system
result remain distinct types with private result constructors.

A lost observer, stop, expired work or any source failure freezes the first
original uncertainty intent and time. `cleanup_pending()` and `body_finished()`
are hints. `retry_metadata()` signals only the same frozen record; the first
storage error is retained before awaiting retry, alongside earlier I/O/source
causes. The thread keeps driving its runtime while pending so storage maintenance
can progress. Neither the signal nor Drop restarts a producer, grant, consumed
publication or lost native wait. Unresolved native cleanup keeps the actual
stack and join held. CleanupPending notification retries queue pressure only;
it creates no recovery authority.

Only after actual source cleanup is safe are those original loans ended. The
thread retains the original complete Task answer, closes guest control, consumes
the exact guest wait, and returns stopped or original uncertain custody. Public
`join()`/`into_result()` consume the actual owning-thread join, including its
thread-local cleanup; a panic stays a join error. Drop requests stop and joins,
without detach or replacement success.

The privately produced `GuestSystemTaskSerialResult` exposes original Task,
answer, errors, known-source count and custody. Its separate `prepare_finish()`
requires error-free original stopped custody, a nonzero actual known-source
history, matching original Task and complete answer, published execution grant,
successful actual guest wait and matching original Ready/scope. Its retained
lifecycle must match the source sequence and show completed child/exit0, direct
reap, confirmed group signals, complete output, reverified input, original
deadline and delivered broker response. Counts or copied lifecycle/SDK data alone
cannot construct this result or satisfy that path. The goal here is execution of
the original work returning bounded opaque content, not semantic truth.

Refusal returns `GuestSystemTaskFinishError::Unverified` with the same actual
result, causes and recovery owner. Success only freezes the original
`FinishingHostTurn`; canonical terminal SQL and local settlement remain explicit
through existing original Task/recovery gates. No clock, admission or root is
renewed. The SDK bridge below keeps ownership through the Worker and CLI.

One selected actual Native bank passes four original cases: queued stop returns
untouched prepared attachment; observer loss returns recorded uncertainty;
missing synthetic key retains the original source I/O cause and joined Unused
accounting; a deliberately refused Unused metadata write holds the owning
execution pending until only that trigger is removed and same-owner metadata
recovery is signaled. The first budget/I/O/source causes survive actual source,
guest and thread cleanup. All cases refuse successful finish while returning the
same error allocation/result, retain original Task/all five canonical scope
fields/holds/full parent, and emit no provider grant, consumed frame, answer,
final observation, outer event or root terminal. The affected target compiles
without warnings. An earlier test-only missing getter and unused-import compiler
failure was fixed before these results; it started no runtime case. These focused
refusal/recovery checks do not qualify successful provider-backed Task finishing,
lost-wait/fault matrices, SDK/Worker/CLI, LAN or full CI. Positive operator/provider
cases and broader verification retain their later owners.

### Exact original system Task SDK bridge

`prepare_guest_system_task_sdk()` binds SDK request DATA to the command captured
by the original prepared host turn. The operation, contribution fields and
original deadline must match, with no budget hint or extra selector. Trusted
guest configuration and system policy stay out of band. Refusal retains the same
preparation and both configurations; no ordinary adapter fallback or second root
runs.

```rust,ignore
let (adapter, original_execution) = prepare_guest_system_task_sdk(
    original_prepared, &original_request, original_operation, guest, system_policy,
)?;
// Keep original_execution outside adapter.invoke() and its event stream.
// Consume its actual blocking join and original host finish separately.
```

For context work, `prepare_guest_system_context_task_sdk(actual_active_context,
guest, system_policy)` accepts only the actual already-active context Task. It
preserves that original attachment, context evidence, Dispatch and clock. Copied
context DATA or a fabricated SDK request cannot create that owner. The system
adapter's private context comparison checks consistency with its retained data;
the public Task parser remains version1. The system Task and context Workers
have focused refusal/recovery checks. The [system CLI](#explicit-system-task-cli)
selects these Workers through separate flags.

The distinct `GuestSystemTaskAdapter` owns data and control only. Invalid
invocations refuse before the once claim, so they do not consume its valid
original binding. A matching invocation starts that original inert execution
once. Acknowledgement waits for actual original known-source `SourceReady`
count1, before the separate source-consumed publication step; guest Ready alone
cannot acknowledge a provider call. If the observer closes before that proof,
the SDK keeps invocation pending. Canceling this observation requests stop
while the independent original execution/result/root remains held. Dropping an
unused adapter also stops its inert thread so the actual owner can join.

`GuestSystemTaskSdkExecution` exposes stop intent, same-owner metadata recovery,
pending/body hints and actual join/result. Only its consumed native join can
publish SDK completion DATA. It borrows the same private full original-result
predicate used by `GuestSystemTaskSerialResult::prepare_finish()`: original
error-free stopped Task/answer/Ready/scope/grant, known-source proof history,
actual successful wait and every strict lifecycle cleanup flag must agree.
This helper accepts no caller proof and is not a public boolean permit. A body
hint, buffered observation or copied count cannot publish completion. Every
other joined outcome publishes Unknown and retains actual host recovery custody.

Successful stream output is one complete bounded UTF-8 answer chunk followed by
one `Completed { usage: None }`; an actual empty answer still has an empty chunk.
The stream drains bounded observations so the producer can progress, but they
cannot publish answer or completion. Pending `next()` cancellation retains the
answer. Streaming, cancellation confirmation, idempotency, lookup, tools and
policy injection remain unsupported; cancel returns Ignored and lookup returns
Unsupported. Receipt fields normalize to unknown usage, including supplied zeros.
SDK completion itself creates no host terminal, report, settlement or claim that
the answer is true.

ACTION-BOUNDARY now reviews seven production Adapters, including this separate
system implementation. Exact system binding/invocation, actual join/full result
predicate, original Task/context factories and capability delegation are checked;
new SDK references are restricted to reviewed library sources and the exact
pinned explicit system Task Worker implementation. The reviewed CLI reaches the
two Worker constructors. Direct SDK reach from the CLI, other Worker factories,
and context-DATA reach refuse. Existing six Adapter pins, callers
and mutation controls remain. The real source check and its selected
mutation bank pass, including changed binding, Ready acknowledgement, lost join,
missing cleanup/error checks and lost context origin. This is source review,
not runtime confinement or operator selection qualification.

One selected actual Native bank passes two original SDK cases. Preparation and
five invocation mismatches preserve the original binding; unused adapter drop
returns the untouched prepared Task after actual thread join. A missing-key
source refusal is witnessed pending after the original body finishes, and stays
pending on another poll; canceling that observation preserves original source,
guest and supervisor joins and recorded uncertainty. A repeated invocation cannot
start work again. Both cases retain original Task/all five canonical scope
fields/holds/full parent, refuse successful host finishing with the same result,
and emit no provider grant, acknowledgement, output, completion, event or root
terminal. Synthetic keys were verified then removed. The target compiles without
warnings. These focused checks do not qualify actual positive provider
acknowledgement/output, live context transport, Worker/CLI/LAN or full CI; those
remain separately owned after integration and provider authority.

### Original system Task work custody

The separate `GuestSystemTaskWorkExecution` implementation connects settings3
DATA to original Node admission, the bound system SDK and frozen host finishing.
The affected Rust target compiles without warnings, and the selected actual
Native admission/refusal/recovery checks pass. The explicit system Worker has its
own passing focused refusal/recovery and affected compatibility checks.

The Work owns the actual Node, finite local ledger, operation, settings and
original `GuestTaskRun` before any asynchronous admission. Its deadline must
already fit the configured lifetime and cannot be renewed while queued. The
inert thread starts only through its original control:

```rust,ignore
let original = GuestSystemTaskWorkExecution::spawn(
    node, original_operation, original_run, system_settings3, local_ledger,
)?;
let control = original.control().expect("original Work retained");
control.start()?;
// Retain this join job outside any cancelable Worker observation future.
let actual_result = tokio::task::spawn_blocking(move || original.into_result())
    .await??;
let (original_custody, first_errors) = actual_result.into_parts();
```

`prepare_host_work()` runs on that owning stack with the original Task deadline
and actual local ledger; stop cannot cancel partially completed admission. Stop
after successful admission returns the same `PreparedHostTurn`. Binding consumes
that original preparation through `prepare_guest_system_task_sdk()`, without a
fixture conversion, fallback or second root. SDK observation carries no original
root. A separate blocking job consumes the actual SDK/native join even if an
acknowledgement observation stays pending or is canceled.

Only the actual joined result's private `prepare_finish()` can produce the
original frozen host finisher. Its `finish()` performs canonical terminal writing
and local settlement. A recording failure preserves the first error and the same
frozen finisher; `retry_recovery()` signals only same-owner metadata recovery,
never provider execution. Stop while terminal recovery waits returns that
original finisher. The result exposes `Unprepared`, `Prepared`, `Binding`,
`Completion`, `Finishing` or `Finished` custody, with the actual owner where one
was returned. `Unprepared` on a join/admission error does not prove that no durable
work exists. Phase, body and recovery flags are hints, not cleanup or goal proof.
Dropping the execution requests stop and consumes its actual owning join;
unresolved native cleanup can keep that join pending.

One selected actual Native test passes four cases: queued stop, local-parent
denial, stop during original SQLite admission, and a missing-key source with an
injected Unused-fact recording failure. It preserves the actual Prepared root
on admission stop and the original unverified result, uncertainty and first
errors after metadata repair. The fixture captures observations, rolls back the
SQL writer or removes the injected failure and signals recovery, then consumes
actual joins before checking captured observations. Original scope/Task/cut,
holds and full parent charge stay retained where admission occurred. No provider
grant, Dispatch, answer, report, terminal or local settlement runs. Repeat with
sufficient host headroom, one worker and one test thread:

```bash
env REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/5aff2e1dd7604c499dded9e7a0894a53 \
  REASONBRAID_NATIVE_GUEST_ASSETS=target/harness-gateway-probes/assets \
  python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery -j1 \
  guest_native::system_task_work::bound_native_system_task_work_retains_admission_refusals_and_original_recovery \
  -- --exact --ignored --nocapture --test-threads=1
```

The static source check and mutation bank pass the exact constructor, original
issuer/deadline, independent join, private finish, frozen recording recovery and
narrow library caller contracts. They retain seven production Adapters and
reject unreviewed Worker/CLI reach. These static controls and the focused Native
refusal/recovery pass do not qualify successful provider delivery, completed
root settlement, runtime confinement or LAN behavior. Explicit Worker selection
has separate focused validation below; positive provider and broader verification
remain separately owned after integration.

### Explicit original system Task Worker

`Worker<GuestSystemTaskAdapter>::new_guest_system_task()` adds a distinct system
Task mode using bounded settings3 and the actual finite local ledger. The
affected target compiles without warnings; one actual Native bank passes three
cases, and existing legacy-denial/default-delivery controls pass. The original
Work library's earlier four passing cases remain a separate result. Successful
system provider-backed finishing and report delivery remain later qualification.

```rust,ignore
node.reconcile().await?;
let worker = Worker::<GuestSystemTaskAdapter>::new_guest_system_task(
    node, system_settings3, local_ledger, Duration::from_millis(100),
)?;
// Retain this Worker across canceled ticks and reconnects.
worker.tick().await?;
// guest_system_task_phase() / guest_system_task_recovery_pending() are hints.
```

Construction refuses unsupported hosts and unbounded local headroom. Settings
remain out of band; no SDK request selector opts into this mode. Existing cached
admission, retry and schedulability checks precede a new original Task. The
Worker creates its bounded deadline once and passes the actual Node, operation,
settings and same local ledger to the original system Work owner. System
context settings4 has a separate explicit constructor below. See
[system CLI flags](#explicit-system-task-cli) for startup selection.

A separate private registry retains actual system Work results and custody. It
registers the owning blocking join before once-only start, without an await.
One unresolved entry blocks another root. Each process checks retained custody
before the host-scope skip; ticks progress original recovery before polling the
channel. Cancellation of either observation cannot remove the actual owner.
Only same-owner metadata/frozen terminal recording can retry.

After consuming the actual native join, the registry stores the original result
before awaiting delivery. Only actual `Finished` custody with its original
canonical receipt and local settlement may deliver that event. Existing journal
and reconcile rules own acknowledged, deferred or refused delivery under the
same event ID; removal checks the exact original slot. Unverified results retain
their actual causes/root and return `WorkerError::GuestTask` with a bounded
diagnostic, without inventing a report. Drop requests stop and consumes actual
owning joins, including on a current-thread runtime; pending cleanup can wait.

The actual Native control passes finite-ceiling refusal in each of three cases:
local admission denial; current-thread destruction during a held original SQLite
admission; and canceling an actual held HTTP poll while source-metadata recovery
stays retained. The source case verifies then removes the synthetic key before
startup, captures observations, repairs the injected failure/HTTP barrier, and
consumes actual joins before checking captured observations. Repeated process
and tick retain the same original first-cause diagnostic. Admitted cases retain
one original scope/attempt, Task/limits and full parent charge; no Dispatch,
event, root terminal or local settlement runs. The only canonical Unused fact
belongs to the repaired missing-key source. Existing legacy-denial and ordinary
successful-delivery controls also pass.

Apply host RAM admission before this single-worker check with pinned Native
inputs:

```bash
env REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/5aff2e1dd7604c499dded9e7a0894a53 \
  REASONBRAID_NATIVE_GUEST_ASSETS=target/harness-gateway-probes/assets \
  python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery -j1 \
  guest_native::system_task_worker::bound_native_system_task_worker_retains_poll_custody_and_original_refusals \
  -- --exact --ignored --nocapture --test-threads=1
```

The exact Worker impl and registry, current process/tick routing and existing
legacy/context function contracts pass source mutation checks. The CLI uses the
explicit Worker constructors. Direct CLI construction of SDK or Work refuses
the source check. Successful provider-backed answers, terminal settlement,
runtime confinement, LAN and full CI have separate qualification.

### Original system context Work custody

`GuestSystemContextTaskWorkExecution` adds the settings4 owning library flow.
**The focused six-case public-service test passes**, alongside Node library and
server-test type checks, formatting and static source/mutation controls. The
corrected test builds without warnings and consumes actual owning joins. Its
owned PostgreSQL workspace stops and is removed; selected source identities
remain unchanged. These controls cover refusal/cancellation/custody behavior;
successful system VM/provider execution and terminal/report delivery remain
separate later qualification.
The earlier system Task Work/Worker checks remain separate results. See the
[system CLI startup contract](#explicit-system-task-cli) and the system
context Worker controls below.

The constructor takes the actual Node, operation, original bounded `UtcTimestamp`,
typed settings4 and finite local ledger. It accepts no work/context DTO, source
selector, descriptor or caller callback:

```rust,ignore
let original = GuestSystemContextTaskWorkExecution::spawn(
    node, original_operation, original_deadline, system_settings4, local_ledger,
)?;
let control = original.control().expect("original queued context owner");
control.start()?;
// Retain this actual join job outside cancelable scheduling observations.
let result = tokio::task::spawn_blocking(move || original.into_result()).await??;
let frozen_input = result.run(); // Optional consistency DATA only.
```

The original deadline must already fit the configuration; queueing cannot renew
it. The fixed owning stack calls actual `prepare_host_work()` with that cut and
local ledger, derives context preparation from the returned original root, and
awaits its real context capture. Original command/role, session pair, context
bytes and cutoff checks remain in that owner. Stop cannot cancel admission,
capture or original start. A canceled observation owns no root.

After capture, the flow retains the actual context attachment through its
once-only `begin()` and `into_active()`. First start errors remain in that
attachment. Only the actual active context enters
`prepare_guest_system_context_task_sdk()`. A private settings4 handoff then
shares the existing system Work's SDK observation, independent actual join,
private joined-result finish and frozen recording recovery. The handoff moves
bounded settings DATA; it creates no context, grant or second root. There is no
fixture or ordinary adapter fallback.

| Returned context custody | Meaning |
| --- | --- |
| Unprepared | No original root returned here; storage/native failure can still leave uncertainty |
| Prepared | Actual admitted root retained after stop or context-preparation refusal |
| Context | Original capture owner, with input absent on failed capture or exact frozen input after capture |
| Attachment | Actual once-start owner, including its original first start error when present |
| Active | Original active context/root/session/cut retained before SDK handoff |
| Work | Actual system binding/completion/frozen finisher custody described above |

`run()` is absent before successful capture. Its presence or an empty top-level
error list cannot prove completion or unused work. Returned preparation and
nested errors retain their actual owners. Drop requests stop and consumes the
owning native join; unresolved cleanup can keep it pending.

The prepared public-service test uses real Node/Role enrollment, assignment,
admission, context reads and original start. Its six cases cover queued stop,
stop during a held SQLite admission, canceled capture observation, actual session
change, missing inspection authority, and missing system preparation inputs.
Barriers are released and actual joins consumed before captured assertions.
Rust holds the fixed worker entry point and interpreter; runtime/provider paths
remain DATA until the isolated child starts. The child opens the provider profile
before the runtime. With both paths absent, its pre-Ready failure retains the
first host readiness IO and the actual joined, recorded original uncertainty.
The original history is prepared → dispatched → outcome_unknown. No execution or
source grant, VM/provider request, terminal, unused proof or refund follows.
The first runtime run exposed an incorrect test expectation of active preparation
custody. The corrected six-case bank now passes with recorded uncertainty and
no terminal or refund in this startup-file refusal case.
The Node library check is `python3 -B
scripts/project_env.py cargo check --locked -j1 -p reasonbraid-node --lib`.
The selected server-test type check also passes with no warnings:

```bash
python3 -B scripts/project_env.py cargo check --release --locked -j1 \
  -p reasonbraid-server --test node_channel
```

This metadata check uses a separate6GiB admission budget with an estimated2GiB
job peak; that estimate is not an isolated process-memory measurement. Actual
service validation retains its8GiB admission floor. The selected runtime command,
in the canonical owned PostgreSQL environment, is:

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-server --test node_channel -- --exact \
  thread_context::task_capture::system_work::original_system_context_work_keeps_original_capture_fences_and_preparation_custody \
  --nocapture --test-threads=1
```

Every guarded retry uses a new ignored output name. Inventory the existing
attempt directories before choosing it; never reuse a spent name or overwrite
its receipt. Admission refusal before spawn leaves runtime validation pending.

The source boundary pins the entire context flow and original bounded DATA
handoff. It permits context Work only in its reviewed system registry; direct
Worker/CLI Work construction remains closed.
Existing legacy/context Work, system Task SDK/Work/Worker function contracts and
seven Adapter declarations stay intact. This source check grants no runtime
confinement, successful system provider execution, terminal/report delivery,
LAN or full CI qualification.

### Protected system producer Session

`SystemWorkerSession` requires an actual received seven-source capsule and fixed
call-offer DATA. There is no source-unbound mode. It opens the protected operator
profile, original attempt directory and canonical `request.json`, compares all
actual source identities before any runtime query, then checks again between
Python and system curl preparation and before reading the protected key.

```python
with capsule:  # adopted before watcher threads; original source owners stay held
    with SystemWorkerSession(profile_path, work_path,
                             deadline=original_cut, cancel=original_cancel,
                             input_capsule=capsule, call_offer=offer) as producer:
        producer.check()
        call = producer.call  # unused protected primitive; no dispatch here
```

The original cutoff and exact cancellation Event bound preparation and later
checks. Construction queries the fixed public runtimes and reads one
just-in-time credential lease into anonymous stdin; it starts no provider call.
Equal-byte copies, foreign labels and missing/closed custody refuse before
queries or key access. No CA file is opened or copied. The caller separately
establishes original Node/source authority and both budgets before the consuming
control uses this Session; the snippet grants none.

Its prepared call retains this exact Session and original profile, request,
body, work, lease, stdin and system runtime. One Session cannot bind a second
prepared source call. The existing call check also validates current received
custody, so the original pre-spawn callback refuses a capsule closed during an
engine wait. The primitive's single-use consumption and filtered completion stay
unchanged. The existing trusted-host primitive without a source Session retains
its prior contract; it cannot substitute for this fixed producer composition.

Keep the capsule and original exporting owners outermost through actual consumer
cleanup. The Session resolves original monitored or public pending-child owners,
including those inside exception groups, before closing any protected Session
source. It reuses a retained public cleanup owner and never retries execution.
Original use/query failures, cleanup causes and uncertain-child refusal remain
visible together. Session close borrows rather than closes the received capsule.

Seven focused Session controls and eleven directly affected existing transport
controls pass. They use actual protected files/rights and one local synthetic key
read on positive preparation, with simulated runtime queries, engine results and
pending children. Checks cover pre-key copies/labels/custody refusal, checks
between queries and after waits, exact original completion/single use, pending
query/transport source lifetime, grouped causes and released-close errors. These
are not actual provider, VM, billing, system trust or Node authority results.
Consuming control and fixed entrypoint composition are available below;
Original Rust source readiness above selects this Session. Per-call Node
Dispatch and shipped Worker/SDK/CLI routing remain integration work.

### Original system producer control

`SystemWorkerControl` binds the actual protected system Session, its one original
prepared source call, and the actual `ParentWatch` reading that same channel.
The Session must share the watcher's exact cancellation Event and deadline.
Scope comes from its source-bound offer; call ID remains bounded original
channel DATA. Socket shape and these labels do not authenticate a Node.

```python
# The enclosing fixed flow owns the channel, watcher, Session and capsule.
control = SystemWorkerControl(channel, producer, watcher, original_call_id,
                              ready_deadline=original_ready_cut)
control.announce()  # arms the original sole reader before sending readiness
```

| Phase | Protocol | Kind |
| --- | --- | --- |
| Protected system readiness | 2 | `system_ready` |
| Original system dispatch DATA | 2 | `system_dispatch` |
| Sanitized shared completion counts | 1 | `completed` |

Readiness consumes one attempt before checks or I/O and leaves the provider call
unused. Its finite cut cannot exceed the Session lifetime or a five-second
wait, and backpressure retains that same cut. Existing fixture readiness and
physical preparation types stay separate. The original fixed caller computes the
cut from its startup clock; this library cannot establish original Node origin.

After the sole watcher receives a frame, `control.dispatch()` accepts no frame,
result, response, process or fresh deadline arguments. It consumes its attempt
before checks, requires completed original readiness, validates closed system
fields and exact request/output/response maxima, and rechecks current original
Session/source/cancellation before invoking that same single-use call. Source
or cancellation loss after frame receipt prevents provider invocation. Failure
marks original cancellation and retains the live reader and protected inputs for
their owning cleanup.

`control.completion()` snapshots a single sanitized `WorkerCompletion` from its
own admitted result while sources remain valid. The enclosing flow sends that
shared count frame only after actual Session/capsule cleanup, while keeping the
original watcher alive until publication ends. Snapshot creation alone proves
neither cleanup nor Node usage/accounting release. Control stop never physically
closes a channel under a live reader; the enclosing flow joins the actual reader
and then finishes its original channel custody.

Seven focused controls pass with actual parent socket frames/readers, protected
files/rights and local synthetic key material. Runtime/engine/pending-child
results are simulated. Checks include exact readiness, one original received
dispatch, fixed fixture refusal, malformed/foreign/bool data, no caller result
substitution, post-frame source/cancel refusal, original-cut backpressure,
completion after source cleanup and pending-child source lifetime after control
cancellation. The accepted synthetic fixture reports one input and one output
token; these are fixture values, not provider billing. The original response
owner and fixed system entrypoint are available below. Original Rust source
readiness above selects this control; per-call Dispatch and shipped
Worker/SDK/CLI selection remain integration work.

### Original system response publication

The system source response has its own closed metadata family: protocol1 kind
`system_source_response`, with exactly scope, sequence and positive response byte
count. Its one MiB body ceiling matches the existing source-response contract;
this is distinct from the system transport's16384B diagnostic capture ceiling.
The DATA parser accepts neither fixture response metadata nor authority fields.
Matching labels alone do not admit a body or authenticate a Node.

The producer factory derives the result from the actual system control:

```python
# Original exporting owners and parent watcher stay outermost through send.
with capsule:
    with original_producer:
        # After the original control.dispatch() admits its result:
        response = prepare_response(receiver, control, pipe=original_reply_writer)
# Both actual context exits finish source cleanup before publication.
response.send()
```

The factory accepts no caller result, body, scope, sequence or deadline. It
requires the exact `SystemInputReceiver`, its original adopted capsule, and the
actual control's exact source-bound `SystemWorkerSession` and admitted result.
A separately received capsule with equal kernel source identities is still a
different owner and cannot replace that association. The original call must be
consumed, its Session current and the completed body bound to that exact request.
Preparation consumes the receiver's response attempt under its original claim
lock before checks, including simultaneous factory calls.

The returned `SystemSourceResponse` retains bounded admitted bytes, the receiver
and original cancellation Event/deadline. It retains no Session, control, result,
request or credential owner. Caller-owned cleanup happens before `send()`, which
consumes once before checks/I/O and uses the original cut capped by five seconds.
Cancellation, expiry, partial send or failure never permits retry. Actual bridge
identity and flags are checked around waits; replacing its FD cannot cause an
unrelated socket to be shut down on refusal. Primary and shutdown failures are
preserved together.

For socket delivery the receiver must retain its original write direction, and
successful publication shuts that direction down without physically closing the
borrowed descriptor. For fixed reply-pipe delivery it must have adopted the
original capsule and the caller supplies an exact `GuestReplyWriter` from fixed
stdio2 adoption. The owned writer duplicate closes after send; the original
stdio owner remains held. The factory and wire do not infer consumer receipt,
Node usage, cleanup/unused/refund or spending authority from sent bytes.

Nine focused controls pass with actual received rights, original parent control,
sockets, protected files and fixed-stdio pipe adoption. They cover admitted body
publication after source FD cleanup, wrong control/capsule association, unused or
closed Session, caller-result/fixture-family refusal, repeated preparation/send,
concurrent factory attempts, cancellation/expiry, partial-send first causes, replaced socket identity and
actual typed duplicate close. Runtime/engine results are simulated and keys are
local synthetic inputs; no external provider or VM runs. Fixed consuming flow is
available below; Node/SDK/CLI routing remains integration work.

### Fixed system source producer

`scripts/harness_system_source_worker.py` is an isolated, no-site, no-bytecode
entrypoint with no caller arguments. Its fixed roles are:

| Slot | Actual role |
| --- | --- |
| stdin0 | Original bootstrap socket adopting two directional control pipes |
| stdout1 | Dedicated anonymous source bridge receiving seven original handles |
| stderr2 | Typed response writer pipe; protocol DATA only |

Both output slots are protocol channels. The main emits no diagnostic text there;
status2 means invocation flags/arguments refused, status1 means preparation,
execution or cleanup failed, and status0 means completed publication or parent
closure before dispatch. These coarse statuses do not establish unused budget,
accounting release or successful delivery to a consumer.

After actual fixed-role adoption, the producer sends `RB-SOURCE-CLOCK-1\n` on
its original control write pipe. The preparation frame has a four-byte big-endian
length followed by at most4096B of closed JSON. Its separate system family is:

```json
{
  "protocol": 1,
  "kind": "prepare_system_source",
  "system": {
    "protocol": 1,
    "kind": "prepare_system",
    "scope_id": "original-scope",
    "call_id": "original-call",
    "profile": "target/private/provider.json",
    "work": "target/private/attempts/call-1",
    "lifetime_ms": 4000
  },
  "call": {
    "protocol": 2,
    "kind": "guest_call",
    "scope_id": "original-scope",
    "sequence": 1,
    "work": "target/private/attempts/call-1",
    "request_bytes": 1,
    "output_tokens": 1,
    "request_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
  }
}
```

The example describes wire shape; its illustrative body digest and extent do not
match a real staged request. Actual preparation must derive those values from
the original staged call. Scope/work must agree across the two nested records;
profile/work are canonical repository-relative paths and lifetime is1–30000ms.
Unknown fields, fixture CA/port selectors, endpoint/model/key overrides and the
old fixture preparation family refuse. The lifetime is anchored to the earlier
local channel start, including preparation waits; readiness also retains the
original five-second cap. The parent consumes the causal preface before computing
its remaining duration. Labels and timing DATA authenticate no Node.

The producer adopts and compares the actual seven-source capsule before starting
its sole parent reader. It then holds capsule, protected Session and original
watcher through readiness and one actual received system dispatch. The Session
finishes pending child cleanup before protected sources close. The flow snapshots
its admitted response/counts while sources are valid, exits both source contexts,
then attempts response and completion publication independently. A response-send
failure does not suppress the original count attempt; both causes remain visible.
Only afterward does it stop and join the original reader and finish its channel.
The borrowed source bridge is shut down by original identity and detached by main;
its stdio owner retains physical close. Original pending-reader ownership stays
held through cleanup before exit, including error paths.

Four focused controls pass, including seven fresh native descriptor actors,
fixed stdio adoption, closed-family/source/cut refusal, partial-construction
cleanup, parent closure and publication ordering/first causes. Their consuming
engine and runtime results are simulated with local synthetic key material.
A separate host-only probe launches the actual fixed script, reaches readiness
through both pinned local public runtime queries, sends no Dispatch, closes the
parent and observes status0 with no response bytes. Neither check makes a provider
request or starts a VM. The prospective fixed entrypoint closure is67 sources/
482087B under the existing128-file/one-MiB bounds. The original Rust system-source
path above now selects this fixed entrypoint. Shipped Worker/SDK/CLI selection,
authorized provider use and broader qualification remain later work.

### Fixed source-bridge broker startup

A separate fixed Python entrypoint, `harness_guest_source_broker_worker.py`,
prepares the same protocol2 broker while requiring a dedicated source bridge
in stdout's fixed slot. Stdin carries only the retired startup socket; actual
control uses the two original pipes adopted there. It accepts no arguments or
caller-selected descriptor/command and requires isolated/no-site/no-bytecode
execution. The existing broker entrypoint keeps its current behavior.

Before watcher threads or runtime queries, startup checks that the source
bridge is an anonymous connected Unix stream distinct from control and marks
it noninheritable/nonblocking. The startup prelude and first read share the
earliest preparation clock. Keep the bridge open through protected input
cleanup and watcher join, then shut it down while leaving physical close to
its caller. The fixed main detaches the socket wrapper borrowed from stdout,
so stdout's existing FileIO never competes with that wrapper to close its FD.
Read-only reply slot2 carries no diagnostics.

Preparation controls cover real fixed CLI children, control-alias/pipe/family/
flag refusal and actual source lifetime. R0905 replaces injected main binding
with actual bootstrap/pipe/reply roles on success and error. Those preparation
controls execute no VM/provider or source export.
The source entrypoint's complete explicit execution flow is described below.
Node endpoint creation/retention, held source-family selection and original
producer-input custody are implemented. The native original exchange above
qualifies the selected composition separately from these preparation controls. Anonymous socket shape
alone supplies no Node/peer origin. Details:
`docs/decisions/2026-10-27_fixed-source-bridge-broker-bootstrap.md`.

The synthetic preparation/cleanup control displays the isolated reader’s bounded
status and ordered native error records while retaining the original exception.
Historical8695f5b8 reports Linux reset104 after its parent closes with74 unread
readiness bytes. The fixture now receives and checks the complete bounded
protocol2 readiness/original scope before deliberate EOF. The same native queue
diagnostic changes74 unread bytes to0; all8 affected controls pass locally.
Actual published521c9c30 then passes the original repaired control on Linux
inside all1201 Python controls, plus full PG864/0/0 and all34 demo checks.
Source-bridge noninheritability, input cleanup, watcher join and caller physical
close assertions remain intact. Product readers still refuse native resets;
readiness grants no VM/provider execution or general runtime qualification.

### Node-created source bridge and explicit launch family

Node can now explicitly hold and launch the fixed source-broker entrypoint:

```rust
let sources = config.prepare_source_broker_sources()?;
let prepared = active.prepare_guest_control()?.prepare_guest_worker(sources)?;
let worker = prepared.launch_source_broker(policy, certificate, deadline).await?;
// Retain original worker/turn custody through its actual consumer lifecycle.
```

The source and launch families must agree. Legacy or ordinary-broker sources
cannot select this flow, and its held source cannot silently use either older
launcher. Node creates the anonymous source pair itself, checks noninheritability
of its retained handles, consumes the publisher once into fixed stdout, and
keeps the exact producer endpoint private. It accepts no arbitrary FD/command
and receives no descriptor rights. Python source-broker startup retains and
marks its fixed bridge before watchers or runtime queries.

Original policy, scope/control, installed interpreter, private environment and
fresh startup checks remain held. Source mode uses the protocol2 broker codecs;
it grants no call/VM/provider execution. Cancellation preserves the source bridge
while shutting down control. Exclusive direct-child finish closes any still-held
producer endpoint after successful wait; wait failure retains it in the returned
original owner. A transferred endpoint belongs to its input owner, whose original
worker loan must end before finish. That endpoint's lifecycle proves no producer/descendant cleanup,
usage or budget release.

One focused Node test passes four cases: an actual fixed missing-input child,
three family mismatches and original pending-turn loan/cancellation custody.
The child is reaped and the original turn returns without call facts, events
or added root debit; the reservation itself creates a held call. This qualifies creation and refusal, with actual held descriptor flag
checks. Positive protected readiness, source export/adoption and original
producer handoff are separately exercised by the native original exchange above;
selected source/legacy fault and original trusted-host outer fixture proof
subsequently pass in R0936–R0938; broader verification remains owned. Details:
`docs/decisions/2026-10-27_original-node-source-bridge-and-launch-family.md`.

### Original producer input retains the pending call

The library can move the original producer endpoint into an opaque owner that
also holds the actual pending Node call and borrows its original worker. Once
actual execution supplies the original readiness and received broker call:

```rust
let input = worker.reserve_producer_input().await?;
input.check()?; // original source/call/cut only; no Dispatch or spending permit
```

The no-argument reservation path below creates the actual pending call. An
already owned pending call can also use `worker.prepare_producer_input(pending)`;
it must belong to the exact same turn object and match the original configured
maximum. Matching copied scope labels alone does not suffice. One
handoff attempt is claimed before checks. A small mutex lets the endpoint move
without taking mutable access to the whole worker while the call borrows it.
The endpoint is never duplicated and no public raw-FD/command selector is offered.
The input owner retains the exact original stored offer and validates its actual
endpoint; consumed-slot markers alone prove no origin, cleanup or usage.

The refusal control builds the unrelated foreign Node fixture before starting
the original turn's clock. It reserves a foreign pending call before later setup
and retains that actual owner through refusal; the original call is reserved
directly after its worker starts. This avoids spending a live root on unrelated
fixture construction. The fixture's root cut remains twenty seconds, distinct
from its thirty-second wall-clock budget. Retaining an expired pending owner
does not authorize a fresh reservation or extend either turn's deadline.

R0956 places that offer and its receive/producer/notice once state in a private
original Call context. The reservation claim borrows the exact context before
await; the input and later source binding retain the same reference. Binding
checks require actual membership in the original worker and the exact stored
offer. They do not fetch a replacement current-offer view after await or during
late source-custody inspection. Failed attempts retain their owners and never
clear a claim. Context labels/flags alone grant no permission.

This slice keeps one context for the existing one-call path. Actual serial
context allocation and per-slot proposal/reservation/source integration remain
5.3.2; serial execution and source work still refuse. Focused legacy controller
checks and typed compilation do not qualify two successful serial sources or
repeat the earlier native positive. Post-feature native6 owns that verification.

R0958 now allocates the serial contexts from the actual original pool, in fixed
storage before fresh startup admission or child handoff. Each slot has a separate
offer and receive/producer/notice once state. Original serial proposal receipt
and non-success notices select protocol3; the source preparation/capsule/reply
stay2. A reservation claim selects the actual current context before await and
keeps it through input/source binding and exact original producer-slot transfer.
Fresh Node reservation, protected source/input checks and original cuts remain.
Metadata inspection of an old source requires actual retained membership and its
original offer, independent of the current slot. Equal copied labels refuse.

The diagnostic call/notice getters return the latest retained data; they grant
no current work permission and never replace an old input's stored references.
Moving an endpoint or receiving labels cannot advance the slot. There is no
general advance/reset API: R0959 gates advancement on actual source-controller
cleanup/known completion and guarded source-consumed publication. Original Node
execution/event reception and Python execution composition are now implemented
below with focused checks. Operator selection and native qualification stay
separate. Component resource/wire checks do not qualify two original sources.

A refusal returns an error containing the actual custody owner, preserving the
pending call and any already moved endpoint. Original control is cancelled and
conservative holds remain. Inspect `hold()`/`offer()` as data, or use the error's
`into_parts()` and the owner's `into_pending()` to abandon the unlaunched input
and recover the exact pending call. Abandonment closes its local endpoint and
authorizes no retry/refund. Retain original worker/call/source owners until their
actual consumer cleanup finishes; the worker's exclusive finish cannot run
through this live loan.

A standalone actual endpoint control and a selected two-case Node refusal
control pass. They cover once movement/CLOEXEC/EOF, premature or foreign actual
turns, repeated attempts, retained original pending ownership and shared control.
Reservations create held calls; no call facts, events or extra root debit follow
from these controls. Fresh hold binding, fixed producer startup and Dispatch
composition are implemented below; the native original exchange above separately
qualifies Node-bound transfer after an actual broker call. Other native faults
and outer proof remain open. Details:
`docs/decisions/2026-10-27_original-producer-input-and-pending-call-custody.md`.

### Fresh original Node reservation without caller selectors

`worker.reserve_producer_input().await` reserves and binds the original received
call using the original worker's retained host policy maximum. It accepts no
maximum, call/scope labels, descriptor, command or renewed deadline. It requires
the original source mode/readiness/call and current source/work/time guards,
then invokes the actual original Node's fresh reservation checks. After the
journal boundary, input binding rechecks actual original turn/call/policy/source
and endpoint custody. The entire configured maximum is held conservatively.

One private attempt crosses the await and is shared with the explicit-pending
input path. It cannot be reset by another wrapper or claimed a second time.
Abandoning an incomplete attempt cancels original control; it releases no root
charge. The resulting `GuestProducerInput` still requires actual protected input
comparison and a fresh Node Dispatch before provider bytes.

Errors distinguish refusal before reservation, a journal reservation error, and
failure after a known pending call exists. Every error retains original worker
borrowing; the last retains the actual pending/endpoint owner for recovery.
A journal error does not prove no hold committed and grants no automatic retry
or refund. Inspect the error as data and retain original custody for resolution.

Two focused selected controls pass over four actual Node cases. Premature,
wrong-family and repeated calls leave the public journal's held maximum exactly
at the pre-existing pending hold, and existing original/foreign-turn input
refusal still preserves ownership. Children are reaped; no call facts, events,
extra root debit, runtime query or provider work follow. The native original
exchange above separately exercises successful reservation after a real broker
call and the fixed producer/VM path. Suspended reservation/storage uncertainty
and other native fault branches retain their owners. Fixed source
execution consumes its matching original grant as described below. Details:
`docs/decisions/2026-10-27_fresh-original-producer-reservation-and-once-attempt.md`.

### Retain a source call before awaiting reservation

Return an inert original call controller before starting async work:

```rust,ignore
let mut call = worker.prepare_source_call();
let phase = call.reserve().await;
// Inspect call.custody() or call.reservation_error(); keep original owners.
```

`GuestSourceCall` marks Reserving before invoking the original no-selector
reservation factory. Its actual input or original error stays in the controller.
An abandoned suspended future leaves Reserving and the original worker loan
available; treat that as uncertain rather than guessing that no hold committed.
An unpolled future performs no step. Repeating the method reports its current
phase without making another reservation query or resetting the once claim.

`GuestSourceCallPhase` is data. InputReady grants no provider work or cleanup
permission, and a copied phase cannot construct a controller/input. `custody()`
borrows the actual retained variant; `into_custody()` transfers the exact
original input, error or worker loan for recovery. No copied journal snapshot,
FD/command selector, refund or redelivery route is accepted.

The original worker-wide reservation claim remains authoritative across wrapper
objects. Keep actual call/process owners through cleanup and use original
borrowed uncertainty when the journal or transport outcome is unresolved. One
selected Node control passes premature/wrong-family refusal, unpolled future,
original error/custody identity, repeated no-added-hold behavior and two reaped
children. Successful reservation is separately exercised by the native original
exchange above; suspended storage qualification remains open. Fixed setup and
running/source-fact choreography are implemented below, with outer proof separate. Details:
`docs/decisions/2026-10-27_retained-original-source-reservation-controller.md`.

### Retain fixed setup and readiness in the source controller

The same original controller now keeps each setup owner:

```rust,ignore
let mut call = worker.prepare_source_call();
call.reserve().await; // inspect the returned phase; it is data, not permission
call.prepare();       // only actual retained input can advance
call.launch();        // only actual fixed preparation can advance
call.receive_ready(); // original finite launch cut; blocking turn thread
```

Each method returns the current phase. Wrong-order or repeated calls leave the
actual state untouched and perform no setup retry. Preparation failure keeps the
actual input/error; launch failure keeps whole preparation or actual process
custody; readiness failure keeps the io error and exact producer owner. Borrow
`custody()` to inspect them or consume `into_custody()` for explicit recovery.
No copied phase, caller path/FD/command or renewed deadline can replace an owner.

`readiness()` exposes already-received original metadata without another read.
It creates no Dispatch/provider permission or cleanup/usage fact. Successful
setup still requires a fresh original Node marker before any private grant;
actual producer/guest cleanup and root resolution remain separate. If an
exceptional interrupted synchronous transition leaves Transitioning, retain
original uncertainty instead of retrying. The selected actual Node control passes
wrong-order/repeated steps before reserve and after refusal, same error/hold,
no readiness or extra work, and both guest children reaped. Successful original
source setup/readiness is separately exercised by the native broker-call/source
exchange above; later selected source/serial fault controls pass in their
recorded scopes through R0987, while broader native gates remain. Details:
`docs/decisions/2026-10-27_retained-original-source-setup-and-readiness.md`.

### Retain the producer across fresh Dispatch

`call.grant().await` now advances only the actual Ready producer. It accepts no
caller deadline, readiness, marker or replacement producer. The same producer
box stays inside Dispatching custody during the existing original fresh Node
marker/grant await. Success stores Granted; an io failure retains the actual
error and producer. If the future is abandoned, Dispatching remains uncertain;
repeating the step reports that state without another grant attempt.

The contained deadline comes from original retained time. Validation uses one
clock observation against an absolute cut: launch+configured life for the legacy
fixture, and original source deadline for source mode. A remaining payload sent
later cannot be rebased to the earlier launch time or treated as new time.
Expiry, source cut and five-second wait limits still hold, with original source
checks before/after fresh Dispatch and before any private grant byte.

Two clock false refusals were reproduced before correction: combining two
observations penalized an exact allowed deadline, and rebasing source remaining
payload shortened the original source cut. Three clock controls and the selected
two-case Node order/custody control pass after correction. Clock controls do not
qualify an actual positive Node source grant. The later native clock control
above reproduced and repaired the entry-origin gap: Node now waits for the fixed
source-clock-started preface before deriving remaining milliseconds. The earlier
helper controls establish no provider-boundary claim. The original native
positive and source-clock cancellation/late arms above supply their own evidence.
Completion/finish/source facts are implemented below. Selected guest/VM clock,
source/legacy fault and trusted-host outer fixture proofs pass at their recorded
scopes above; broader gates remain separately owned. Details:
`docs/decisions/2026-10-27_contained-grant-clock-and-retained-dispatch.md`.

### Collect original completion and finish the retained producer

The retained controller now has explicit collection and cleanup steps:

```rust,ignore
call.receive_completion(); // only actual Granted; finite metadata read
call.finish();             // only actual process states; exact child wait
// Inspect call.custody(); original fact/root resolution is still separate.
```

`CompletionReceived` keeps the original producer and collected data.
`CompletionFailed` keeps the actual io error and producer. Collection accepts no
caller receipt/usage/deadline and starts no new work; it is a finite read of the
existing original completion path. `completion()` is a readonly view of already
received metadata, not a provider or accounting capability.

Finish closes original control and waits for that exact child. It retains the
actual stopped owner and any previous readiness/grant/completion/launch error.
If wait fails, `FinishFailed` retains both that original wait-error owner and the
earlier io error. It never retries a lost wait. Wrong-order, no-process and
repeated finished steps leave custody unchanged; pre-launch preparation is not
invented child ownership.

Stopped/received phases prove no usage, global cleanup, unused call or root
settlement. Transfer actual `into_custody()` owners for original bound resolution
and trusted late proof after cleanup. The selected two-case Node control passes
wrong-order/repeated collection/finish, unchanged original error/hold and no new
producer/facts, with both guest children reaped. Positive source/VM/TLS and
source-clock integration are separately qualified above. Exit-before-completion is separately qualified above;
wait faults and remaining native faults stay open before opt-in. R0909 separately
qualifies the original guest/VM handoff. Details:
`docs/decisions/2026-10-27_retained-original-completion-and-finish.md`.

### Record the original stopped per-call fact

After actual producer finish, `call.record_fact().await` records only that
original stopped owner. It accepts no caller usage, receipt, reason, timestamp
or snapshot. The exact stopped owner and earlier io error remain in RecordingFact
through storage waiting. Existing resolution freezes original evidence/time
before I/O; cancellation can resume the same idempotent metadata intent.

FactRecorded retains that original canonical fact. It can be Unknown: the phase
does not establish known usage, outer success, cleanup, refund or root settlement.
`recorded_fact()` borrows the actual record. Original root finalization still
requires resolved inner lifecycles and trusted outer result/cleanup; actual VM
proof remains a later dependency.

A storage failure preserves HostBudgetError, actual stopped owner and previous
io error in FactRecordFailed. Repeating it does no automatic retry or cause
replacement. Use `into_custody()` to recover and inspect those exact objects;
resume the existing original stopped metadata API when appropriate. No work,
process or allowance is retried and no journal snapshot rebuilds a local owner.
The selected two-case Node control passes wrong-order/repeated fact steps,
unchanged phase/error/hold, no facts/events and both guest children reaped.
The native original exchange above separately records Completed, and selected
source cancellation/late arms record Unused/OutcomeUnknown. Canceled storage and
trusted outer proof remain open; these helper controls establish neither. Details:
`docs/decisions/2026-10-27_retained-original-stopped-call-fact.md`.

### Publish consumed source from the actual stopped controller

The original source controller now has an explicit serial consumption step
(R0959), after its actual stopped call has recorded a known completion:

```rust,ignore
source.record_fact().await;
let phase = source.publish_source_consumed();
// Inspect the retained owner and errors; phase alone grants no work.
```

The private proof borrows that actual controller and its stopped source owner.
It requires successful direct-child cleanup/exit, an original received completion,
the saved canonical Completed fact and no earlier I/O error. It compares the
actual source/turn/context/offer and rechecks held work/interpreter sources.
Copied facts, scope labels, exit flags or a `FactRecorded` phase cannot create
this proof. Recording or cleanup still in flight cannot publish it.

The original serial worker requires this proof and the exact current context,
claims one send, holds the sequencing lock and applies the original live cut.
Only full publication plus final source/cut checks advances to the next unused
ordinal. It retains every old context/offer and the actual source owner; it
resets no claim, resource, cancellation or deadline. The broker's separate
reader still needs the exact delivered exchange before retiring its side.
The lifecycle message grants no budget, fresh admission, outer result or refund.

`PublishingSourceConsumed` means an attempt remains uncertain; never resend.
Success reports `SourceConsumed`. A failure reports `SourceConsumptionFailed`,
retains the first publication error through `source_consumption_error()` and
cancels original control. The stopped custody still holds its canonical fact
and any earlier source I/O error. `into_custody()` transfers the publication
error, actual stopped owner and prior error together in
`GuestSourceCallCustody::SourceConsumptionFailed`; it does not rebuild an owner.
Wrong-order calls preserve their existing phase without work. No generic
advance/reset function or caller-supplied completion constructor is exposed.

Original Node execution/event reception5.6 and Python composition5.5 are
implemented below. Focused
wrong-order/custody and wire checks do not establish successful original serial
publication, unknown/lost-wait native fault coverage or two admitted calls;
post-feature native6 owns that qualification.

### Serial broker turn and retained exchanges

R0961 extends the same original `GuestBrokerTurn` with the exact
`SerialGuestParent` and its actual startup routes. A caller cannot supply a
replacement bridge or a copied execution permit. After consuming the original
execution receipt once, the turn observes FIFO readiness under the original
reader borrow before claiming the next slot. For example, a VM that uses one
request from capacity2 can finish and join while slot2 remains unused.

Each exchange is retained before publication. The turn writes its actual reply
through the original FIFO writer, waits for the matching received
`source_consumed` data and asks the actual parent to retire that exact delivered
exchange. It then waits for the next request under the same reader, cancellation
Event and original cutoff. All old exchanges, staged inputs, replies and delivery
owners remain retained until the broker has joined and local cleanup can close
them. Missing consumption data, unknown notice or error cannot advance a slot.

Once all actual slots retire, at most16 extra bounded raw frames receive the
fixed403 body `{"error":"source capacity exhausted"}`. This service stages no
Call, publishes no proposal and starts no source; the denial still has to fit the
original response bound. Join can stop idle readiness or this denial service.
It cannot interrupt an admitted reply's final delivery guard. Cancellation wakes
original routes while physical startup/control owners remain held by their
outer cleanup scope.

Eight focused resource controls cover two retirements, one/zero-request idle
join, idle cancellation, capacity denial, missing consumption, unknown notice
and absent execution grant. The existing VM denial control now inspects locked
FIFO counters after broker join; a deterministic next-read borrow reproduces
why reading them before the VM returns can deadlock the test. All original
count/response checks and product cut guards remain.
Their Node peer is controlled and their source
children are actual isolated processes; they establish no original Node budget,
VM/provider or outer result. Python execution/private-observation/fixed-main
composition is implemented in5.5.3 and original Node event reception in5.6;
native qualification remains6.

R0984 separately qualifies actual native capacity exhaustion through original
Node/VM/source/TLS ownership at capacities1 and2, using the default guest image.
All slots first complete actual source work and retire after original known
facts, consumed3 and guarded FIFO replies. Capacity1 then handles two extra raw
frames; capacity2 handles one. Each receives the fixed403 capacity body. A
bounded observer sees the successful bytes written on the actual turn's denial
FIFO:102 bytes for two complete51-byte frames, or51 bytes for one. This proves
local FIFO writes, not receipt or semantic acceptance by guest code.

At exhaustion the original next sequence is absent, retirement count equals
capacity, and frame/reply counters already equal the completed call count. The
service adds no JSON decode, Call construction, validation, staging or proposal
publication. Node holds and actual TLS requests remain exactly1 or2; no extra
source is prepared. Source controllers remain held through final reception,
actual direct waits and VM/TLS cleanup complete, and the full unresolved outer
charge/no terminal result remains. No slot, root cut or spending time is reset.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_capacity_exhaustion \
  -- --ignored --nocapture --test-threads=1
```

The observer's small control uses actual split pipe writes and actual JSON
decoding. An incorrect denial fails its byte match and a turn-thread decode
increments the counter; an unrelated thread's decode is excluded. Its labels
supply no broker authority. Original one-call exhaustion remains a direct native
regression. These are selected local macOS/arm64 monitored/synthetic controls;
the native guest exercises one or two extra frames, not the sixteen-frame bound.
The sixteen-frame product upper bound remains unchanged. Compatibility,
calibration-timeout investigation, formatter/full/API/remote and operator gates
remain separate. Actual receipts and limits: R0984 in `docs/tasks/PEER-COLLAB.md`.

### Serial execution and final local observation

R0962 connects the fixed serial main to the original VM execution coordinator.
It receives the original typed startup before threads, publishes the same causal
clock, prepares protected inputs and arms its exact serial parent before Ready3.
Only that parent's matching, once-received execution grant can start the broker
and original Session VM path. The same original port, cancellation Event and
cutoff apply to all calls; there is no command, bridge or renewed-time selector.
Original Node execution/event reception is implemented in5.6, described below.

After the VM returns, the coordinator joins the broker before unwinding VM and
input cleanup. Pending VM cleanup retains its actual exception/child and the
Call/body/CA/profile owners while the original cleanup consumes it. Local close
then closes all retained exchanges; root inputs close before final observation.
The parent reader joins before outer startup finish releases physical routes.
Neither a joined thread nor these local closes prove remote source cleanup,
provider accounting, budget settlement or goal completion.

A serial final observation uses protocol3 and the existing bounded fields. For
example, after both original exchanges retire:

```json
{"protocol":3,"kind":"guest_execution_observed","scope_id":"original-scope",
 "sequence":2,"child_outcome":"completed","child_exit":0,
 "direct_child_reaped":true,"group_signals_confirmed":true,
 "output_complete":true,"input_reverified":true,
 "original_deadline_applied":true,"stdout_bytes":32,"stderr_bytes":0,
 "broker_response_delivered":true,"provider_usage":null,"outer_outcome":null,
 "launch_qualified":false}
```

The coordinator compares every actual retained exchange with the actual parent's
retired list and each original delivery owner after cleanup. `sequence` is the
last retired ordinal; capacity2 with one request can therefore publish1 while
slot2 stays unused. Zero requests can clean up but produce no final observation,
preserving the existing at-least-one-Call contract. Unknown notice, missing
consumption, VM failure or cleanup failure cannot manufacture this observation.
The optional send claims once and remains within the original cutoff; failure
permits no retry. Console text contributes bounded byte counts, never usage or
outer result. Legacy observation2 stays separate.

Six focused cases pass using actual typed routes/protected inputs/source children
with a controlled Node peer and injected VM producer: two/one calls, zero calls,
no grant, VM error and pending cleanup. They establish local composition only;
original Node execution/control3 reception is implemented in5.6 and post-feature
native VM/provider qualification remains6. No operator/default or public protocol is widened.

The controlled fixture also handles failure before readiness. R1044 reproduces
an injected preparation exception whose peer kept waiting because this
in-process bootstrap retains creator pipe writers. Closing the fixture context
while that peer was in `select` caused secondary `EBADF` and thread assertions,
hiding the original exception. The repaired fixture signals flow stop, lets the
exact peer finish its empty wait, and joins it before closing its known objects.
Buffered protocol data still undergoes the original checks.

Two added failure cases verify both expected cause retention and unexpected
exception propagation, with the actual parent reader/fixture peer joined and
zero source children or VM calls. The original six cases still pass. These are
three Python test methods over eight controlled cases; they repair test custody
and diagnostics without changing worker runtime behavior or adding native
provider/VM qualification. Ownership: `PEER-COLLAB.4.3.3.5.4.1`.

### Original Node serial grant and event reception

R0963 connects the original serial worker to the existing fresh execution
admission. `grant_execution().await` claims once, checks the actual serial slot
storage is untouched, checks original held sources/cut, rechecks canonical Node
startup admission and publishes the fixed scope-only execution3 frame. It uses
no caller readiness, scope, command, ordinal or replacement deadline. A canceled
or failed attempt cancels control and retains the original worker/child/pool;
local full-send data establishes no peer consumption or source permission.

Use `receive_serial_event()` on the original owning blocking turn thread when
the VM may finish before using capacity. It returns borrowed data retained by
that same worker:

```rust,ignore
match worker.receive_serial_event()? {
    GuestSerialEvent::Call(offer) => {
        let sequence = offer.sequence();
        // Drive worker.prepare_source_call() through its retained lifecycle.
        // Keep the controller and inspect its actual phase/custody/errors.
    }
    GuestSerialEvent::ExecutionObserved(observed) => {
        let last_sequence = observed.sequence();
        // Data only: retain actual worker/source owners through cleanup.
    }
}
```

The receiver holds one channel-reader lock and claims the current context's
read attempt once. Another reader or an unresolved current offer refuses and
cancels. Waiting uses original work time; a partial frame gets the existing
contained first-byte cut. The next proposal must match the actual current
ordinal. The source controller must complete its actual Child/cleanup, save its
canonical Completed fact with no earlier error and publish consumed data before
that original index can advance. No received event or copied fact performs this
transition. Every later source still needs fresh Node reservation and Dispatch.

A final observation3 must match the original guarded consumed count and report
full broker delivery. For example, capacity2 after one known consumed source can
receive final sequence1 while slot2's producer stays unused. After both sources,
only final sequence2 is eligible; another Call cannot exceed actual capacity.
Zero-call, wrong-version, skipped/foreign/duplicate, false-delivery or accounting/
qualification claims refuse. Cleanup uncertainty fields remain data; no final
frame chooses an outer result, releases a hold or reconstructs original custody.
All old offers/contexts and source owners remain retained.

`receive_broker_call()` and `receive_execution_observation()` delegate to the
same receiver in serial mode. If the actual frame has the other variant, that
helper refuses and cancels while preserving the received data for diagnosis.
Use the event API to handle early finish. Legacy protocol2 behavior is preserved.
There is no receive/reset retry; an uncertain attempt keeps its once state.

Production paths compile and focused strict-family/ordinal/uncertainty controls
pass, as do actual pool/context/read-lock checks. The resource peer is an
uninstalled builder; these checks establish no actual serial Node grant or two
admitted sources. Integration5 is implemented with focused checks. Post-feature
native6 owns actual Node/VM/provider success, early final and failure qualification;
full/API/remote gates and operator enablement remain separately owned.

### Original serial native two-call control

R0964 passes a selected actual native control using the existing qualified guest
artifacts on the supported local profile. Capacity2 completes two original
Node-admitted calls: the guest's Codex request and its fixed additional HTTP
request. Each uses a fresh actual source child, exact source Ready/Dispatch,
received completion, direct cleanup, canonical Completed fact and guarded
`source_consumed` publication. The test retains both actual stopped controllers
and original offer references through final observation2. It checks the first
ordinal/digest remain unchanged after the second source.

The actual VM receives both replies. Final lifecycle data reports completed
exit0, direct reap, group cleanup, complete output, input readback, original cut
and delivery; the original worker's exact wait then consumes exit0. Independent
TLS state records exactly two authenticated TLSv1.3 POSTs matching the two actual
Call digests, with no credential in either body. Each source journal has its
Dispatch/Completed pair. TLS threads finish without handler errors. Original
scope and full local outer reservation remain, with no outer terminal or event.
These are synthetic provider requests, not real-provider or arbitrary-agent-goal
qualification, and no mixed swarm is activated.

A capacity4 arm completes the same two calls, then correctly refuses the existing
guest fixture's third request. That image deliberately runs a later Codex MCP
configuration control; the actual typed validator rejects it with
`remote or unknown tool refused`. The broker stops before a third proposal,
source or Node hold. It sends no final observation, cancels/cleans the actual VM,
and its original direct wait consumes exit1. Both known source facts and old
controllers survive until the caller inspects the refusal. The Node journal
retains exactly two call holds and the full outer reservation remains unresolved.

The initial native test mistakenly expected early VM completion at capacity4.
Actual fixed-main/coordinator/turn observers located the third typed refusal:
two retired exchanges, three frames, two replies, joined broker and the original
validation exception. A separate observer retained the exact underlying reason
without request contents. This is an expected contract refusal, not an early-final
pass or a reason to loosen tool validation. R0965/R0966 then provide the protected
completion fixture and R0967 qualifies actual early final, described below. Other
serial faults/fresh-authority/cap/cut/uncertain-cleanup qualification passes in
its recorded scopes through R0987; R0988 completes formatter recheck6.1.
Deferred external counterexample follow-up6.5 and full/API/remote/operator gates
remain separate.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_two_calls_and_later_typed_refusal \
  -- --ignored --nocapture --test-threads=1
```

The selected two-arm check passes. Original Node/VM/source/TLS ownership and
cleanup are exercised; the separate controlled-peer/injected-VM checks above
remain narrower evidence. The whole serial qualification task is still open.

### Fixed completion fixture for early-final qualification

R0965 adds an explicit fixed `serial-completion` program beside the default
`synthetic-controls` program. It shares the protected boot/root, physical checks,
HTTP bridge and original isolated Codex setup. After one isolated request, it
closes and waits for its listener and lets the VM finish naturally. The default
program's later exhaustion and MCP controls are absent. This supplies bounded
content for the owned early-final test; it is not an arbitrary program selector.

For example, the pure program constructor accepts this exact variant:

```python
from harness_guest_program import Program, PROFILE_ID, SERIAL_COMPLETION
value = Program(b'fixed synthetic input\n', 'target/private/canary',
                profile=PROFILE_ID, variant=SERIAL_COMPLETION)
```

Both variants use the same nine generated names, modes, UID/GID0, time0,
input/canary literal-file treatment and entry/body bounds. Only
`probe/additional-controls.sh` differs. There is no caller shell body, command,
extra generated path or role map. Original composite reconstruction rebuilds the
selected fixed program and compares exact entries, bodies and hashes before
opening sources or creating output.

The artifact diagnostic takes the same nine repository-relative input paths.
Insert `--serial-completion` after `scripts/probe_harness_guest_composite.py` to
select this fixed mode; its monitored encoder uses the fixed internal
`--serial-worker` mode. In Python, use
`probe(arguments, variant=SERIAL_COMPLETION)`. Full original source pins, bounded
encoding, independent generated/gzip/kernel/drivers/disk readback and child
cleanup remain required. Nondefault root and nested program receipts contain
`program_variant: serial-completion`; the judge reconstructs that same program.
Missing, mixed, unknown or wrongly typed variant labels refuse.

Omitting the variant preserves the default script bytes and complete Program
receipt exactly. The already-qualified default artifact still passes its judge.
Focused controls pass shell parsing, nine-entry/fixed-prefix checks, small-fixture
complete encoding/readback and relabel refusal. Those controls alone build no
actual new image and run no VM/provider. R0966 subsequently produces actual
artifacts and R0967 qualifies original native early final, as described next.
Old artifacts, operator defaults and strict tool validation are unchanged. The fixed program contract is in
`docs/decisions/2026-10-04_generated-guest-content-includes-its-http-bridge.md`.

### Actual fixed completion artifacts

R0966 produces the fixed serial-completion artifacts with the original supported
monitored encoder and existing pinned inputs. Actual child exit/cleanup and all
independent parent readbacks pass: source pins/EOF, generated newc bodies,
bounded single gzip member/extents/CRC/hash, kernel/drivers copies and complete
sparse zero-disk verification. The fresh artifact work is:

```text
target/harness-gateway-probes/guest-composite/0e083a8a6b614050a2ea8905d50d68f2
```

Its compressed file is165604659 bytes and decoded extents total440098048 bytes.
An independent reopening checks actual file size, binary gzip trailer size/CRC
and extent sum against the completed parent readback. Mutated receipt copies
with wrong variant, sizes or false parent verification refuse. The actual
outputs remain intact. A fresh `current-qualification.json` was created only
after native qualification and is reopened/compared with that exact result.

For the selected early-final native control, set
`REASONBRAID_NATIVE_GUEST_ARTIFACTS` to this repository-relative work. It is a
one-request completion fixture, so it does not replace the default artifact for
the separate two-call/later-tool control. The original default image remains
unchanged and qualified.

This qualifies fixed artifact production, not physical VM behavior, provider
execution, agent outcome or launch authority. No VM/provider ran in R0966;
primitive image/launch flags stay false. R0967 subsequently exercises actual
original Node/VM/TLS early final below; serial fault/fresh-gate lane6.3 now
passes through R0987. R0988 completes the formatter recheck; full/API/remote/
operator gates remain. R0966's task record owns the exact commands
and evidence; all new outputs stay on the repository volume and untracked.

### Actual original native early final with unused slots

R0967 runs the qualified fixed completion image through the actual original
Node/VM/source/TLS chain at capacities2 and8. The VM makes one isolated Codex
request and finishes naturally. Each arm receives one actual proposal, reserves
and freshly dispatches its original source, consumes completion and direct-child
cleanup, stores the canonical Completed fact and publishes consumed3 from that
actual controller. The Node then receives final observation1 through its original
next-or-final event path.

The original stopped controller and offer stay held through final reception.
The first and only offer retains its ordinal/digest; no later Call/source or
Node hold appears. At capacity2 one original source slot stays unused; at
capacity8 seven do. This exercises maximum pool allocation and adoption with
one source on the supported local profile. It does not qualify eight consecutive
provider calls, other-host descriptor headroom or arbitrary actor programs.

Both final observations report completed VM exit0, direct reap, group cleanup,
complete output, input readback, original deadline and full broker delivery.
Original direct guest wait then consumes exit0. Independent TLS state has exactly
one authenticated TLSv1.3 POST matching the actual Call digest, no credential in
its body, consumed threads and no handler errors. Actual source journal has one
Dispatch/Completed pair; original scope/full outer reservation remain unresolved
with no terminal/event. Console output chooses no usage or outer goal result.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0e083a8a6b614050a2ea8905d50d68f2 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_early_final_with_unused_slots \
  -- --ignored --nocapture --test-threads=1
```

The selected two-arm control passes. The shared native helper's original default-
image control also passes again: two actual sources/final2 at capacity2 and later
typed-tool refusal/no third source at capacity4. Each test explicitly selects its
own qualified artifact; the one-request image is not a replacement for the
default image's separate two-call/negative fixture.

Fixed-fixture/early-final task6.4 is complete in this supported monitored synthetic
scope. Serial native fault/fresh-authority/input/cap/cut/uncertain-cleanup lane6.3
passes through R0987, and R0988 completes the formatter recheck. Full local/API/
remote/operator gates remain. No real-provider, arbitrary-agent-goal or hard whole-tree guarantee
follows from these selected native positives.

### Fresh second reservation after a known first source

R0968 exercises the original native Node/VM/source/TLS chain through a known
first Call and guarded consumed3. It then closes that actual local scope or
raises its tenant revocation epoch before reservation2. The same guest stages
proposal2 as data, but the original canonical Node reserve_call refuses before
creating another hold. Success of source1 and a matching proposal never grant
spending for source2.

The controller retains the actual
`GuestProducerReserveError::Reservation(HostBudgetError, worker)`. The closure
case reports `host budget scope is closed`; the epoch case reports
`host cached allow is stale, future-dated or refused`. The referenced worker is
the exact original. Repeating reserve or prepare preserves the failed phase and
same error object without work. Original source1 controller, canonical Completed
fact and frozen ordinal/digest remain inspectable through the refusal.

Both native arms pass: one actual authenticated TLSv1.3 POST/fact/hold, no second
source/POST/hold or final observation, exact original guest/VM exit1 cleanup,
consumed TLS threads and no handler errors. Original scope and full local outer
reservation remain; no terminal or event is created. These mutations use the
owned local journal, not a live central issuer, federation or restart boundary.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_later_reservation_authority \
  -- --ignored --nocapture --test-threads=1
```

This closes later-reservation freshness6.3.1 in the supported synthetic native
scope. Second source Ready/fresh Dispatch6.3.2 and remaining unknown/prior-error,
cleanup/lost-wait/publication, cap/cut/input and full/operator gates stay owned.
No phase/error label reconstructs source, cleanup or budget authority.

### Fresh second-source Dispatch and consumed refusal

R0969 continues past actual reservation2 to the original second source's Ready
state. Source1 has already completed, cleaned, stored its canonical Completed
fact and published consumed3; its actual controller/offer remains held. Closing
the owned local scope or revoking its tenant epoch now refuses source2's fresh
Dispatch with the original canonical closure/stale-allow error. Earlier success,
reservation and actual Ready cannot replace that check.

Both native arms pass with no second POST or Dispatch fact. Original source2
cleanup consumes its exact Child and records one Unused fact with the prior grant
error. Calling `publish_source_consumed()` then reports `SourceConsumptionFailed`
before generating or writing a lifecycle frame. Unused or prior-error custody
cannot construct the actual known-success proof. This is an eligibility refusal;
it does not qualify native transport-write failure.

The same actual stopped owner and prior I/O error remain after this failed step.
Repeating it retains the same first publication error without another attempt.
`into_custody()` transfers that publication error, original stopped owner and
prior grant cause together as `GuestSourceCallCustody::SourceConsumptionFailed`.
The second source does not advance serial state; another event receive refuses.
No source, budget or cleanup owner is reconstructed from the error or fact labels.

The original first POST/digest/Dispatch/Completed and controller remain intact.
At the Dispatch boundary both original call holds stay conservative; the second
Unused fact releases no outer reservation. Actual original guest/VM exit1 and
TLS thread cleanup complete, with one authenticated TLSv1.3 POST, no credential
in body, no final observation and no outer terminal/event. Refactored later-
reservation negatives pass again. All closure/epoch transitions are owned local
journal evidence, not central issuer/federation/restart qualification.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_later_dispatch_authority \
  -- --ignored --nocapture --test-threads=1
```

This closes fresh Dispatch6.3.2. Actual Unknown-source eligibility remains6.3.3;
uncertain cleanup/lost-wait/native publication transport6.3.4, remaining cap/cut/
input6.3.5 and formatter/full/API/remote/operator gates remain separately owned.

### Actual canceled Unknown source cannot advance serial work

R0970 runs the original serial Node/VM/source chain to an actual held TLS POST.
Only after that independent arrival does the original borrowed uncertainty path
cancel work. It consumes the exact original source child before releasing the
held response, then stores the actual canonical `OutcomeUnknown` fact. Source
completion is absent and the source was canceled; cleanup alone cannot make it a
known successful predecessor.

The actual controller's consumed step reports `SourceConsumptionFailed` before
frame I/O. Its exact stopped owner and canonical Unknown stay held, repeated
calls preserve the same first publication error without another attempt, and
another serial event receive refuses. The Node retains proposal1 and receives
no final observation; no second source can start. A copied Unknown/exit/phase
label supplies no owner, successful proof or spending permission.

The selected native control passes with original source-before-response cleanup,
actual guest/VM/TLS consumption and the observed original VM PIDs gone after
direct guest wait. First outer uncertainty evidence/time remain unchanged across
later records, with one actual POST, full original root charge and no terminal
or result event. The directly shared original one-call held-POST cancellation
control passes again. This is supported local monitored/synthetic evidence.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_unknown_source_cannot_advance \
  -- --ignored --nocapture --test-threads=1
```

This covers actual canceled/incomplete source custody with a canonical Unknown
fact, alongside R0969's actual prior grant-error/Unused refusal. It does not
isolate an unknown-metrics/successful-child case, qualify transport-write failure
or a lost wait. Actual pending-cleanup/publication/lost-wait6.3.4, remaining cap/
cut/input6.3.5 and formatter/full/API/remote/operator gates stay separately owned.

### Serial channels survive actual pending VM cleanup

A failed serial Call borrows channels owned by the original startup root. Its
error path cancels work and joins the parent reader while the fixed outer main
retains physical control custody. A failed response similarly retains the used
slot's reply reader. The outer main drains those channels after VM and input
cleanup. Existing one-call error cleanup keeps its original ownership behavior.

R0971's native regression found and traced two early closes: generic exchange
cleanup drained control, then response cleanup closed the borrowed reply reader,
both before actual VM wait. Both paths are repaired. The test uses an actual
Node/serial broker/QEMU/source chain and one held TLS POST. Cancellation consumes
the original source before releasing the response, records canonical Unknown
and refuses consumed/next-source advancement. A labeled pre-signal refusal and
cleanup recovery interruption leave the actual pending VM Child and both first
cause objects retained. The broker joins before recovery; real TERM/KILL and one
direct wait precede image release. Call/CA/profile/work, control read and both
used/unused source/reply channel pairs remain held across all three cleanup
calls and through image cleanup. No next slot, result or final observation is
published. Original first uncertainty evidence/time and full charge remain.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_pending_cleanup_retains_channels \
  -- --ignored --nocapture --test-threads=1
```

The directly shared original one-call pending-cleanup control and six affected
Python banks pass. This is selected supported local monitored/synthetic evidence
with explicit injected cleanup faults and real child consumption. Native consumed
transport failure6.3.4.2 and lost-wait6.3.4.3 remain separately owned, followed by
remaining cap/cut/input and formatter/full/API/remote/operator gates.

### Native consumed publication can fail after a known source

A known successful source remains insufficient when its consumed frame cannot
reach the original serial broker. The controller retains its stopped source and
canonical Completed fact, stores the first native publication error, refuses
repeats and transfers the original owner/error together. The serial index does
not advance. A failed send cannot create a next source or final observation.

R0972 qualifies this with the actual Node/serial broker/source/TLS chain and the
fixed one-request completion image. A test-only observer waits for unchanged
VM execution to return completed with actual direct wait, group cleanup, complete
output, input revalidation and original deadline; it then writes bounded facts
and deliberately exits broker97. Node still owns the exact unreaped broker and
observes its zombie/parent identity before attempting publication. The actual
pipe write returns EPIPE. Original source/error identity survives repeat and
SourceConsumptionFailed transfer, no next event/hold/final appears, and original
broker/TLS waits consume cleanup. One actual authenticated POST, Dispatch+
Completed and full conservative outer charge remain; no outer result is inferred.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0e083a8a6b614050a2ea8905d50d68f2 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_consumed_transport_failure \
  -- --ignored --nocapture --test-threads=1
```

The shared actual early-final positive passes again at capacities2/8. This is
supported local monitored/synthetic evidence with a labeled broker process-crash
fault and real native transport failure. It supplies no native lost-wait or
graceful broker cleanup qualification. Lost-wait6.3.4.3, remaining cap/cut/input
and formatter/full/API/remote/operator gates retain their separate owners.

### Serial source cuts contain queued and buffered data

R0978 uses the actual serial root/Call and original source controller in four
native arms. With the fixed three-second source ceiling and 0.75s interpreter
delay, an in-cut positive reaches one real authenticated TLS POST, actual source
wait/Completed/consumed3 and final observation. Cancellation before Dispatch
records Unused with no POST. A grant queued while its exact source is stopped
cannot revive work when that source resumes after the original cut: it exits
before parent EOF, records Dispatch/Unknown and makes no POST. Zero POSTs do
not turn an admitted uncertain call into Unused or release the outer charge.

The fourth arm observes the original source already exited and unreaped before
reading completion. It collects the actual buffered frame inside the original
conservative source bound, checks that bound again, consumes the exact wait and
records known Completed before consumed/final. Exit or EOF alone grants none of
those results. Actual source/guest/VM/TLS cleanup, original root charge and no
outer terminal/event remain. The shared original one-call source-clock and
buffered-completion controls pass again on their default image.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0e083a8a6b614050a2ea8905d50d68f2 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_original_source_clock \
  -- --ignored --nocapture --test-threads=1
```

This is selected local macOS/arm64 monitored/synthetic source-cut evidence.
Actual serial partial-frame3.3, protected inputs/capacity/compat and formatter/
full/API/remote/operator gates remain separate. R0978 records exact run receipts;
individual run timings are observations, not promised latency.

### Actual parent frame window remains inside the root

R0979 sends the actual original Node execution grant through serial startup and
its sole parent reader. Full-grant calibration starts a real observed QEMU. A
test-only consumer-delay arm instead returns only the actual first byte and
holds the received remainder in memory. It fabricates no grant or permission,
changes no timer, and writes no held bytes to its facts file.

With an eighteen-second guest ceiling, the original partial-grant window ends
after at most five seconds. With a four-second ceiling, the earlier original
root clips that window. Node keeps its original control open until the actual
broker exits; EOF cannot supply the refusal. Both negative arms accept no
execution receipt, claim no slot and start no VM, Call hold, source or provider
work. Actual reader join, startup/slot cleanup, direct guest wait and full parent
charge remain, with no outer terminal/event. The full-grant positive separately
confirms actual VM entry and cleanup on the same original path.

At the shorter root, the main input guard may expire before the reader records
a reason. The native trace observes that exact original preparation guard after
the cut. The control therefore requires the actual root guard or reader expiry,
plus the same clipped cut/no-work/cleanup facts; a diagnostic string alone is
insufficient. The separate serial-parent resource/partial-clock bank also passes.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_original_frame_cut \
  -- --ignored --nocapture --test-threads=1
```

This is selected macOS/arm64 monitored evidence for an execution-grant frame
under labeled byte-consumption delay. It is not a kernel/network-fault or
all-frame/direction qualification. Protected inputs5.4, capacity/compat and
formatter/full/API/remote/operator gates keep separate owners. R0979 records the
failing diagnostic assumption, observed root cause and passing native receipts.

### A separate instrument for uncertain waits

Transport EPIPE and pending group cleanup do not prove wait-loss custody. R0973
first qualifies a test-only Darwin arm64 instrument: a private fixture arms one
exact original parent/child pair, and a blocking wait for that child gets labeled
EIO before entering the native wait. Unarmed, wrong-parent, wrong-PID and
nonblocking waits remain native. An existing private ledger counts selected
entries without copying process output or credentials. No product build links
this library or accepts a fault selector.

The real fork/pipe probe keeps its own child live, observes two labeled failures
with status unchanged, then disarms its known instrument, releases the child and
reaps it once. Other actual child waits remain normal. The same probe rejects a
fixed broken shim with rc1; a never-failing probe would supply no qualification.
The script control mapper includes native `.c` subjects and its inventory, so a
C-only edit selects this bank; its own positive mapping case covers that input.
Build outputs and logs stay under repository-local target directories. Installed
clang/SDK are read-only OS toolchain dependencies. [Apple's public interposition
interface](https://raw.githubusercontent.com/apple-oss-distributions/dyld/main/include/mach-o/dyld-interposing.h)
and [waitpid contract](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/waitpid.2.html)
are references; the actual local probe supplies the current platform evidence.

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py \
  --run test_native_wait_fault.py
```

R0973 qualifies the instrument only; the original owner result follows below.
Injected boundary EIO is not a kernel-origin EIO/ECHILD claim. The standalone
probe knows its selected calls never entered the kernel; it is not a production
controller retrying a lost wait.

### Original serial owner retains an uncertain wait

R0974 uses the qualified wait instrument on the actual original serial owner.
Actual known source/VM cleanup and broker exit97 precede real consumed EPIPE.
After source loans end, the test arms the exact original parent/child pair and
calls the original worker's finish. It returns labeled wait-boundary EIO with
the actual owner. The first error and frozen original Call survive ownership
transfer. Original root uncertainty is recorded; two subsequent finish calls
refuse while the native entry ledger remains exactly one. No second native wait,
new source/event/final, refund or confirmed guest wait is produced. Full charge
and conservative budget closure remain, with one actual authenticated POST and
Dispatch+Completed source fact.

The isolated test holds the original owner/error tuple until its process ends.
Its outer parent waits only for its own isolated Node, then observes the old
broker gone using read-only process inspection. This is test-fixture teardown,
not production cleanup confirmation or permission to retry an uncertain wait.
Source/VM/TLS cleanup is confirmed; guest wait remains unconfirmed in the owner.

```bash
REASONBRAID_NATIVE_GUEST_ARTIFACTS=target/harness-gateway-probes/guest-composite/0e083a8a6b614050a2ea8905d50d68f2 \
python3 -B scripts/project_env.py cargo test -p reasonbraid-node \
  --test worker_delivery bound_native_serial_lost_wait_retains_original_owner \
  -- --ignored --nocapture --test-threads=1
```

The original transport-only control passes again with its real broker wait.
These are supported Darwin arm64 monitored/synthetic results under an explicit
injected boundary fault. They do not qualify kernel-origin EIO/ECHILD or directly
measure every descriptor in the opaque Rust owner. Serial cap/cut/protected-
input/old-route lane6.3.5 passes through R0987; R0988 completes the formatter
recheck. Full/API/remote/operator gates remain separately owned.

### Source-bound producer preparation data

The fixed producer has a separate bounded `prepare_source_fixture` data
contract. Its protocol2 wrapper contains the existing fixture configuration and
the original guest-call labels. Scope and private work path must agree, the
provider profile differs from work, and the sequence is a positive signed
64-bit integer. R0957 extends this data rule beyond1 so a fresh producer can
describe a later ordinal. It carries no descriptor selector, command, key or model choice.
For example, the parser returns two data views:

```python
prepared = parse_offer(source_preparation_payload)
assert prepared.fixture.scope_id == prepared.call.scope_id
assert prepared.fixture.work == prepared.call.work
```

For example, a preparation with ordinal2 describes a fresh one-shot producer
for call2; it never resets or reuses producer1. The ordinal is data, not a slot
or allowance. Actual original Node binding, the received source capsule and
protected input comparison must agree on that exact ordinal, followed by fresh
Node Dispatch. The existing one-call Node path still emits1. Actual serial
slot/reservation wiring is implemented with focused checks; known-source
advancement has an actual-controller gate and Python execution is composed;
original Node execution/event reception is implemented, with native6 pending.
The codec's integer bound does not enlarge the serial route's capacity ceiling8.

The full JSON payload is1–4096 bytes, with strict duplicate/unknown-field,
scalar, path, count, hash and lifetime checks inherited from both schemas. Legacy
workers refuse the wrapper and the source parser refuses legacy preparation.
The result is frozen private-repr data; a copy creates no resource or permission.

Focused Python data controls and Rust-to-isolated-Python frames pass for later
ordinals while retaining the original bounds. The parser opens no protected
input or channel and starts no query, worker or provider. Actual fixed receipt of original source
handles, protected input matching and fresh Node Dispatch are still necessary.
The fixed receiver/producer and original Rust launch wiring are implemented
below. The native original Node/VM/source/TLS positive above supplies separate
integration evidence; the parser controls supply none. Details:
`docs/decisions/2026-10-27_source-fixture-preparation-data-contract.md`.

### Fixed source producer receives before threads and closes before completion

`harness_source_fixture_worker.py` is a separate fixed isolated/no-site/no-bytecode,
argument-free entrypoint. Startup socket0 transfers the two original control
pipes and retires; the original source bridge stays in stdout's fixed slot. It
accepts no alternative descriptor/command. Startup captures its earliest clock
before bootstrap waiting, then parses the bounded source
prepare frame, and adopts all eight source handles before watcher threads,
runtime queries or exec. Received scope/sequence must agree with preparation.

Then the protected Session compares actual profile/work/body/CA/directories with
the original source leases before querying runtimes or reading the key. The same
original fixture loop arms its sole parent reader before readiness and accepts
one exact private dispatch for that actual protected invocation. Source-data and
socket shape alone grant no Node authority; the fixed original Node launcher,
actual pending hold and fresh Dispatch remain mandatory before provider bytes.

Cleanup order is explicit: actual Session and pending child cleanup, received
source leases, then sanitized response-bound completion. The parent watcher stays
alive through both cleanup and completion publication. Source-close failure
prevents publication. The fixed main detaches its socket wrapper borrowed from
stdout so the existing FileIO remains physical owner. Default fixture CLI behavior
is preserved; no new source mode is selected automatically.

The original focused source and selected legacy/bridge controls use actual
file/rights/lifetime checks, one local synthetic key and simulated runtime/issuer/
response evidence. R0905 updates fixed CLI and normal/error binding controls to
actual bootstrap/pipe/reply roles; its source bank passes nine tests. A reproduced closed-peer OS error and invalid-argument cleanup
masking were fixed before signoff. The positive library flow demonstrates cleanup
ordering; it is not actual Node marker, provider/VM, process-tree or native usage
qualification. Original Rust preparation/launch and broker publication are
implemented below; the native original exchange above separately supplies the
selected actual positive integration.
Details: `docs/decisions/2026-10-27_fixed-source-producer-receipt-and-cleanup-order.md`.

### Original input prepares a fixed source fixture

The Rust preparation step accepts the original input itself and no caller
configuration, paths, descriptors, command or replacement deadline:

```rust,ignore
let input = worker.reserve_producer_input().await?;
let prepared = input.prepare_fixture()?;
prepared.check()?;
// Held preparation only; launch() below consumes this same original owner.
```

`PreparedGuestSourceFixture` retains the whole original input, including the
pending call, source endpoint and borrowed original worker/call. It holds the
fixed source entrypoint and actual private work directory. Profile and port come
from the retained host policy; work comes from the original call. Rechecks retain
the source family, so the ordinary fixture path remains separate.

The absolute cut is the earlier of original guest work time and the policy's
call lifetime measured from preparation entry. Source opens consume that time.
Remaining whole milliseconds round down; less than one millisecond refuses.
`config()` exposes preparation data, not a renewed lifetime. Later send/launch
must use the same absolute cut. Recovering `into_input()` or an error retains the
same input and spent preparation attempt; it grants no retry or refund.

The step reads no profile/key and starts no runtime, child, VM or provider. It
creates no Dispatch/usage/cleanup fact. Two focused library controls pass time/data,
actual held source/family/work replacement and symlink checks. One selected Node
control passes premature and foreign-turn custody recovery, with two children
reaped and no call facts/events. Frame generation, original pipe allocation and
fixed source launch are implemented below. The native original positive above
separately exercises this preparation; remaining native faults and outer proof
retain their owners. Details:
`docs/decisions/2026-10-27_original-input-fixed-source-preparation.md`.

### Source preparation frame retains original elapsed time

`prepared.preparation_frame()?` encodes the source wrapper from that actual
retained preparation. It accepts no replacement hold, call, configuration or
deadline. The nested fixture uses original pending scope/call and host-selected
profile/port/work; the nested call uses original validated scope/sequence/work,
request extent, output cap and hash. Associations and hold bounds must agree.

Lifetime is derived again from the same absolute cut, rounded down to remaining
whole milliseconds. The config view saved earlier cannot start a new lifetime.
The entire JSON wrapper fits1–4096 bytes plus its four-byte length prefix, and
original input/source/work/time are rechecked after encoding.

The returned bytes copy data. They send nothing, move no source handles and
start no worker or provider. Repeated encoding cannot renew the cut, and an old
frame cannot replace the original preparation in fixed launch. Control
allocation, pending/source handoff and launch are implemented below; the original
input stays whole until that boundary succeeds. One focused Rust control passes
actual isolated Python parsing/legacy refusal and association/cap/size checks.
Those data controls do not qualify actual Node/VM/provider execution. Details:
`docs/decisions/2026-10-27_original-source-preparation-frame.md`.

### Fixed source launch retains original input custody

The prepared original source input now has a fixed launch route with no caller
program, descriptor, labels or renewed deadline:

```rust,ignore
let prepared = worker.reserve_producer_input().await?.prepare_fixture()?;
let mut producer = prepared.launch()?;
producer.receive_ready()?;
// Fresh original Node grant, completion and explicit finish use this same owner.
```

Launch claims once, allocates Node control before splitting the actual input,
and retains the original pending call plus a private original worker/call/source
binding. `GuestSourceLaunchError::BeforeLaunch` keeps the whole preparation;
`Process` keeps the actual process owner for explicit finish. Recovery grants no
retry, new time, unused-work proof or refund.

The held fixed source worker receives the original startup bootstrap at stdin,
adopts its two control pipes before active reads, and keeps the original source
bridge at stdout. Command/environment remain host-selected and work stays
on the repository volume. A failed spawn keeps actual stdio in its retained
Command until cleanup; successful spawn installs the exact child then releases
parent copies, so child EOF remains observable. Finish closes control and reaps
that direct child before releasing failed-command resources or original loans.

Preparation is sent with life recomputed from the retained absolute cut. Startup
is bounded by that cut and five seconds. Readiness request/output extents must
match the original call, within original hold caps. Live original sources and
remaining time are checked before and after fresh Node Dispatch and before the
one private grant. Legacy fixture launch remains its existing fixed family.

Completion checks retained source custody without requiring a live spending
cut: collecting a late receipt starts no new work. The original guest worker
stays borrowed through producer finish and stopped resolution. Python completion
still follows actual Session and received source-lease cleanup. No receipt or
exit alone supplies root settlement/usage authority.

Positive original source launch and fixed source-broker execution/reply are
qualified by the selected original native exchange above. Selected inheritance
refusals and source-clock cancellation/late arms also pass after pipe activation;
the remaining native/process-tree/fault bank stays separate. A focused
actual socket/spawn-error control and selected legacy Node refusal control pass;
those local controls alone do not qualify a successful original source launch. Details:
`docs/decisions/2026-10-27_fixed-original-source-fixture-launch.md`.

### Retained original Node call reception

`worker.receive_broker_call()` attempts one first-call receive on that original
worker. It requires selected broker mode, original readiness and retained child,
then checks original source/program/environment and launched work time. It claims
the attempt before state checks or I/O. A repeated or invalid attempt shuts down
original control and retains its endpoint/worker/root owner for explicit cleanup.

Waiting for the first byte uses the original work cut. Header remainder and
payload share one five-second partial-frame cut contained by that work time.
Payload is 1–4096 bytes. Parsing compares the original scope, first sequence and
retained host policy maxima; it opens no offered body/work or CA. Valid labels
stay with the owner and `received_broker_call()` can inspect that data after work
expiry or a later channel failure. No label, hash or successful receive proves
original body custody, grants a Node hold/Dispatch, authorizes provider work or
settles usage. Original body/hold/producer binding remains separate.

This receive foundation serves explicit source-broker execution. The standalone
broker remains preparation-only; the source path emits a Call only after its
matching execution grant and actual guest FIFO request.
The selected original native exchange above separately qualifies Node/VM Call
integration; this receive control alone supplies no such proof.
The focused real anonymous-stream control and qualification limit are recorded
in `docs/decisions/2026-10-27_retained-original-node-broker-call-reception.md`.

### Original terminal notice publication

After that original receive, `worker.send_broker_notice(disposition)` sends one
`GuestCallNoticeKind::Refused` or `Unknown` frame from its retained call. Callers
supply no call snapshot, scope, sequence, channel or replacement work deadline.
The attempt is claimed before state checks or encoding; selected broker mode,
original readiness/child and retained source/environment/work time must hold.

The bounded frame uses one nonblocking send cut: the earlier of original work
time and five seconds from this send. Partial writes, interruptions and socket
backpressure stay under that same cut; they cannot renew time or repeat a notice.
A refusal shuts down original control and retains its endpoint/child/root/call
custody. Successful
local sending leaves those resources open for the owning controller's cleanup.
`published_broker_notice()` records a locally completed send only. Its absence
after an error does not prove that no bytes reached the peer; its presence proves
no peer consumption, producer cleanup, unused/known usage, task outcome or refund.
The original Python terminal notice remains conservative cancellation/data only.

Current preparation still starts no automatic call/provider/VM. Actual original
Node-to-Python/VM notice integration and body/hold/producer binding remain owned
separately. Validation: `docs/decisions/2026-10-27_original-terminal-node-broker-notice-publication.md`.

### Original staged broker call inputs

An original broker preparation can consume one FIFO request into held call input:

```python
with GuestBrokerCall(prepared, sequence=1) as call:
    frame = call.offer_frame()
```

This requires exact original `GuestBrokerInputs` and its original parent
`threading.Event.is_set` cancellation callback. The call retains that exact Event,
original absolute deadline, profile and reader; an arbitrary legacy preparation
callback cannot stage calls. A bounded sequence is a data label, not serial/once
or replay authority. The constructor reads one original FIFO frame, applies the
existing typed model/schema validator and host canonical request/output caps
before creating fresh call work, then holds canonical `request.json` and a
private `certificate.pem` copy from the original fixture CA.

Hold the parent preparation through its local I/O and VM cleanup. The call
owns only its staged body/work/copied-CA descriptors; closing releases those and
retains files and borrowed parent inputs. It is read-only, noncopyable and
nonserializable with a value-free representation. Metadata checks use original
sources; work checks and offer encoding also retain original cut/cancellation.
Provider/CA/local file operations use the broker lock; session metadata uses its
own state guard outside that lock. Source replacement or cancellation refuses
before returning an offer. Construction/offer encoding starts no key access,
runtime query, provider child, channel send, Node hold or dispatch. Explicit
bounded metadata publication is described below.

Focused actual FIFO/file controls pass exact canonical body/CA/offer
association, original Event/cut, missing key/no process, early callback/sequence/
canonical-cap/schema refusal, identical-byte CA replacement and cancellation
during copy with owned FD cleanup. The later Node producer must still bind its
opened body/CA to this original call; copied labels or matching lengths/digests
supply no producer or spending authority. Private publication, serial replies,
Node hold/Dispatch and native qualification remain separate work. Details:
`docs/decisions/2026-10-27_original-guest-broker-call-input-custody.md`.

### Bounded original call publication

A call whose parent preparation borrowed the original control channel can send
its metadata once:

```python
call.publish()
```

The method accepts no socket or descriptor argument. The protocol2 worker binds
its original anonymous channel to inputs during preparation; standalone inputs
without that binding cannot publish. Inputs borrow the channel: the worker keeps
its sole parent reader alive, joins it after input cleanup, and closes the
channel. Socket possession/shape grants no issuer or Node authority.

The original call claims its one attempt before validation/I/O. Sending checks
original call/input sources, cancellation, channel privacy/nonblocking state and
an absolute send cut capped at five seconds and the existing root deadline.
Partial writes retain that same cut. Failure closes the bound channel and never
resets/retries the attempt; call/input descriptors remain for caller cleanup.
Successful send leaves the borrowed channel and input scopes open. Repeated
`offer_frame()` remains data encoding; it does not reset publication state.

Five focused actual socket/FIFO/file controls pass exact frame delivery, second
attempt/unbound refusal, source/flag refusal before bytes, actual partial-send
cancellation with retained FDs and backpressure expiry without root-time renewal.
Success means metadata bytes sent, not Node acceptance, hold, Dispatch, producer
proof or usage. The standalone preparation loop never invokes publication;
the explicit source flow uses the retained exchange below. Actual positive
Node/VM qualification remains separate.
Details: `docs/decisions/2026-10-27_original-bounded-guest-call-publication.md`.

### Bounded non-success call notices

A validated fixture `GuestCallOffer` can encode non-success notice data:

```rust,ignore
let frame = offer.notice_frame(GuestCallNoticeKind::Refused)?;
```

The length-prefixed payload has exactly `protocol: 2`, `kind: guest_call_notice`,
`scope_id`, `sequence`, and `disposition`. The only dispositions are `refused`
and `unknown`; successful provider bodies require a separate protected path.
The strict Python parser accepts 1–4096 bytes and the existing identifier and
positive exact signed-64-bit sequence bounds, rejecting duplicate/extra/missing
fields, malformed JSON and success/usage/authority additions. Parsed labels are
immutable with a value-free representation.

`call.parse_notice(payload)` additionally compares its original scope/sequence
labels. This is data inspection and can still run after work expiry or resource
closure. It reads no channel, consumes no serial slot, releases no resource and
proves no producer cleanup, Node receipt, unused call, known usage or budget
settlement. Disposition names are not accounting facts. The original serial
reader/controller must own the actual receive and consumption.

Three focused Python controls and one selected Rust control pass, including
two actual isolated Python decodes of Rust frames with exact child cleanup,
hostile schema cases and original-label comparison after closure. No VM/provider/
Node/native qualification follows. Serial ownership and actual execution/reply
remain separately tracked. Details:
`docs/decisions/2026-10-27_bounded-guest-call-notice-data.md`.

### Original parent and terminal notice slot

The protocol2 preparation flow now keeps one `GuestNoticeParent` as its sole
parent reader. It retains the original anonymous channel, absolute root cut and
cancellation Event through input cleanup, then joins before caller-owned channel
closure. Its channel/cut/Event properties are read-only and it cannot be copied,
serialized or reinitialized. It starts unarmed. Standalone preparation leaves it
that way; source execution arms the original execution slot before readiness.

An original call can arm one notice slot before publishing:

```python
parent.arm_notice(call)
call.publish()
# The owning controller waits for data/cancellation, retaining call and inputs.
notice = parent.take_notice(call)
```

The slot requires the exact original Call, parent Event, bound channel, root cut
and first sequence, with no previous arm or publication. One bounded frame uses
the existing 1–4096-byte extent and a five-second partial-frame cut contained by
root time. Parsed notice labels must match that exact call. A valid non-success
notice cancels root work conservatively and becomes available once. It provides
no provider-cleanup or budget fact and closes no call/input resource. No success
advance or reset/retry is implemented; those require the separately protected
response/execution path. Invalid state/input, malformed/foreign notice, partial
EOF and expiry cancel, and the reader stops on terminal cancellation.

Seven focused actual socket/FIFO/file/thread controls pass, including original
identity/data/FD retention, before-send arm ordering, malformed/foreign/partial/
expiry refusal and a reproduced cancelled-reader linger fixed before completion.
The owning turn joins the reader; v1 and the fixture parent remain unchanged.
No actual VM/provider/Node/native qualification follows. Details:
`docs/decisions/2026-10-27_original-parent-and-terminal-call-notice-slot.md`.

### One execution grant on the original parent reader

The parent library can now receive an execution grant before its original Call
notice, without starting a second reader:

```python
parent.arm_execution(prepared)  # exact original GuestBrokerInputs
# Later coordinator publishes readiness and waits on execution_available.
parent.take_execution(prepared)  # consume once; returns no copied permit
parent.arm_notice(call)           # same original inputs, Event, channel and cut
```

The frame is a four-byte length followed by strict JSON:

```json
{"protocol":2,"kind":"execute_guest","scope_id":"original-scope"}
```

The payload is limited to 1–4096 bytes and must match the original scope. It
accepts no command, port, new deadline or allowance. Parsing returns data only;
actual origin and fresh Node admission require the separately owned publisher.
The exact original inputs arm and consume the slot once. Duplicate grants,
duplicate arm/take, foreign inputs, malformed frames or a call armed before
consumption cancel. Partial frames and EOF retain their original bounded wait.
No step renews time or closes original Call/input resources. The same reader and
cancellation Event handle the later terminal notice. The notice-only library
flow remains available without supplying any VM permission.

Twelve focused actual socket/FIFO/file/thread controls pass, including the seven
existing parent controls. The peer and runtime qualification are simulated; no
Node/provider/VM execution is qualified. Original publication, protected response
and VM/broker cleanup are composed in the fixed source flow below. Details:
`docs/decisions/2026-10-27_original-parent-execution-grant-slot.md`.

### Fresh original Node execution-grant publisher

The original source-broker worker exposes `grant_execution().await` with no
arguments. The host sequence being composed is original readiness, this one
fresh execution grant, then the first broker call. The fixed Python broker still
only prepares inputs; it does not yet arm execution or run the VM, so this API
alone does not provide a working VM/provider turn.

The method claims its one attempt before checks or admission await. It requires
the original source-broker family, received readiness, held child, no previous
call/producer attempt, live original control, held sources and original remaining
time. At this boundary it queries the original Node's current Schedulable state
and canonical admitted-scope startup checks. Earlier child startup admission is
insufficient. Live checks use the original work cut rather than demanding the
entire original preparation duration again after time has elapsed.

Only then can the original channel send the scope-only `execute_guest` frame.
The send is bounded by original work time and at most five seconds; sources and
time are checked again afterwards. There is no caller-selected command, scope,
channel, port or new lifetime. Receiving the broker call and attaching a producer
now also require this original owner's full-send diagnostic. Per-call reservation
and fresh provider Dispatch remain separate gates.

`execution_grant_attempted()` and `execution_grant_published()` expose local
state only. Full send does not prove peer consumption, VM completion or cleanup;
absence after failure does not prove no bytes arrived. An error or canceled
admission future closes control and leaves the actual root/child with the caller.
The attempt is never reset, and no hold, usage, refund or settlement is created.
An unpolled future has no effect.

Focused verification is recorded with its exact scope in:
`docs/decisions/2026-10-27_original-node-execution-grant-publication.md`.
Positive original grant consumption/VM execution still requires the fixed
coordinator and native qualification, including the owned clock-origin gate.

### Retained original call exchange

`GuestCallExchange(prepared, parent)` composes those original inputs and the
unarmed original notice parent. Before reading the FIFO it requires the exact
parent cancellation Event, borrowed channel object and root cut. Construction
stages one Call and returns its owner before any publication. The fixed source
flow can also bind its borrowed original Node bridge:

```python
exchange = GuestCallExchange(prepared, parent, source_bridge=original_source_bridge)
try:
    notice = exchange.run()  # arm, metadata, source handles, then wait/take
    # Keep exchange, prepared and parent through local I/O/VM cleanup.
finally:
    # The owning controller reaches here only after that cleanup is established.
    exchange.close()
```

The owner has no context auto-close. Neither operation closes Call/input
descriptors on a reply, notice or error. Its read-only `call`, `reply`, `notice`
and `error` views retain the
original objects; the owner cannot be copied, serialized or reinitialized. A
matching notice that races the sender's final cancellation guard is taken once,
with the original publication error retained for diagnosis. Other errors cancel
work and close the original control channel while preserving source custody.
The source sender is bound to this exact Call before construction returns and
publishes its eight source leases after metadata, before terminal waiting. A
terminal notice shuts down the borrowed bridge to wake a waiting receiver, while
its physical owner stays with the caller. `close()` drains sender shutdown then
Call-local cleanup and preserves every failure. A constructor binding failure
closes only its unpublished local Call; outer inputs remain held, and consuming
that FIFO frame grants no retry. Omitting `source_bridge` retains the original
metadata-only path. Socket shape alone is no Node creator or admission proof.
The caller retains parent inputs through local I/O/VM cleanup and joins
the original reader before closing them. Actual transferred source descriptors
and Node/process loans stay with their own owners through source cleanup.
Neither a notice nor a local close proves cleanup or releases Node budget.

The earlier ten-control exchange bank passes the original metadata cases plus source
publication, actual eight-handle receipt/identity/noninheritability, bridge loss,
constructor cleanup, terminal race and grouped close errors. Three isolated
receiver probes adopt before threads and are reaped; they simulate the consumer
and Node notice rather than qualify an actual Node producer/VM. One peer-loss
test setup was corrected after its retained constructor-error trace. This library
starts no producer/VM, adds no default execution route and grants no automatic
retry or success advance. The standalone broker remains preparation-only; the
source path composes the original protected response and VM reply flow.
Details: `docs/decisions/2026-10-27_retained-original-guest-call-exchange.md` and
`docs/decisions/2026-10-27_original-exchange-source-publication.md`.

For a bound original source and typed reply reader, the same owner now supports:

```python
result = exchange.receive_response()
reply = exchange.reply    # exact original Call's immutable transport data, if received
notice = exchange.notice # matching non-success data, if observed
error = exchange.error   # original operation/cleanup causes, if any
```

This shares the sole attempt slot with `run()`. A missing source/reader route
refuses before publication. The operation arms the original notice slot, publishes
Call metadata and source leases, then uses that Call's bounded pipe receiver.
A reply returns without waiting for a terminal notice, while the original parent
watcher stays active. A matching non-success notice may win before or just after
the body; a complete reply remains retained even when the method returns that
notice or a later cancellation raises. A later stop error is grouped with the
original operation error rather than replacing it. The final work guard uses
the same matching-notice error path, and the last notice/cancellation decision
observes one state under the original parent lock. No new reader, Event or
deadline is created, and neither operation can retry or switch modes afterward.

Returning data supplies no current guest-write permission: the later writer must
recheck its exact original Session, Event and deadline. EOF is also not producer
cleanup. The caller keeps exchange, Call, outer inputs and bridge through local
I/O/VM cleanup, then closes local copies explicitly. Actual source leases and
Node/process loans stay owned through their source cleanup. Eight focused
reply-exchange controls use original protected objects, actual stdio2 pipe roles,
pre-thread source-rights adoption and actual source-child waits. They include
both notice/body orders, a notice during the final guard, post-body cancellation,
malformed data, two preserved
causes and a source that closes its writers but remains alive: its inputs stay
held until the actual child is reaped. The prior ten controls and a new
pre-publication route-refusal control also pass. These are controlled peers with
simulated runtime/images; actual Node admission, provider key/query and VM
qualification remain separate. The fixed source main uses explicit original
execution; the standalone broker remains preparation-only.
Evidence and limits: `docs/tasks/PEER-COLLAB.md`, record
`REASONBRAID-REPAIR-0888`.

### Strict private guest preparation frames

The internal guest bootstrap library accepts one fixed preparation object:

```json
{"protocol":1,"kind":"prepare_guest","scope_id":"original-scope","runtime_profile":"target/private/runtime.json","artifacts":"target/private/artifacts","port":12345,"lifetime_ms":15000}
```

It returns immutable configuration labels with a private representation. Fields
must match exactly; duplicate, unknown, malformed, nonfinite, Boolean numeric,
invalid range and noncanonical path inputs refuse. The runtime-profile/artifact
paths must differ and follow the same canonical rules as `HostGuestConfig`.
Scope is an original label, never proof of issuer or spending authority.

`read_offer(channel, deadline=original_cut)` borrows an anonymous local Unix
stream and reads a four-byte big-endian length followed by 1–4096 JSON bytes. It
sets noninherit/nonblocking flags and keeps the supplied finite monotonic cut,
at most five seconds away, through header, payload and final parsing. Partial
frames, EOF, bad lengths and expiry refuse. The caller owns closure on refusal
and the sole later lifecycle reader; bytes after this frame remain for it.
Queued bytes after full peer exit remain readable. Raw receipt now launches
fixed isolated read attempts and consumes each helper before returning bytes;
typed managed pipes remain direct. Pair creation and pure JSON parsing launch
no process. Socket shape does not authenticate a worker.

Six focused data/actual-socket parser controls and the current reader controls
pass. Pure parsing starts no source/session, thread, process, VM or inference
and creates no readiness or grant. Fixed source
holding, original preparation and protected bootstrap readiness are described
below, including fixed Node child custody; actual broker/native qualification
remains separate.
Details: `docs/decisions/2026-10-26_strict-private-guest-prepare-parser.md`.

### Fixed held guest source preparation

Operator configuration can be consumed into fixed source preparation:

```rust,ignore
let sources = config.prepare_sources()?;
sources.check()?;
```

`GuestWorkerSources` holds the real fixed guest entrypoint and its repository
root while retaining read-only configuration data. It has a private Debug view
and cannot be cloned or reconstructed from copied labels. There is no alternate
script or descriptor selector. Runtime-profile/artifact paths remain unopened
data for later protected session construction.

The shared fixture/guest guard checks original held source metadata against
fresh protected names, including owner, volume, link, permission, ACL, no-follow
and bounded regular-file rules. The existing fixture guard also retains its
original private work directory. A changed entrypoint refuses even when its
replacement has identical bytes. This covers the entrypoint file only; imported
modules and worker origin are not authenticated by this check.

Source preparation creates no turn, interpreter, process, VM, dispatch or budget
fact. Original Node custody/fixed interpreter preparation and protected bootstrap
readiness and fixed Node child custody are described below. Actual broker/native
qualification remains separate. Details:
`docs/decisions/2026-10-26_fixed-held-guest-entrypoint-preparation.md`.

System Task source holding has a separate fixed selection:

```rust,ignore
let sources = config.prepare_system_task_broker_sources()?;
sources.check()?;
```

This holds only `scripts/harness_system_task_broker_worker.py` and marks the
retained configuration as Task input. It takes no script or descriptor override
and opens none of the configured runtime, artifact, provider or credential inputs.
The existing protected root/source checks apply, including identical-byte
replacement, writable-file, symlink and hard-link refusal. The fixture Task source
retains its own fixed name and original owner. This entrypoint hold does not
authenticate imported modules or the worker's origin.

Source holding starts no task, interpreter, child, VM or provider and creates no
admission, budget or dispatch fact. The existing fixture Task preparation path
still requires its exact fixture script and refuses this distinct system source.
Original system launch/readiness is described above; producer preparation and
per-call Node control remain separate integration work.

An actual original Task attaches that source through its explicit preparation
method:

```rust,ignore
let sources = config.prepare_system_task_broker_sources()?;
let control = active_task.prepare_guest_control()?;
let prepared = control.prepare_system_task_worker(sources)?;
prepared.check()?;
prepared.check_startup_admission().await?;
```

System preparation requires actual Task origin, Task-input configuration and the
exact held system entrypoint. A generic root, fixture Task source or ordinary
source paired with copied Task configuration refuses. The existing
`prepare_guest_worker` still refuses a system source. Each refusal returns the
actual original control and held source through `GuestWorkerPrepareError`.

The explicit method shares the original current-cut, protected source and fixed
interpreter checks before and after setup. It opens the interpreter read-only
without running it and opens no configured runtime, artifact, profile or key.
No worker, VM, source call, dispatch or budget fact is created by preparation.
Fixture launch methods still reject this distinct source before child creation;
the explicit system launch and closed preparation/readiness data are described
above.

### Original guest-worker preparation custody

The original guest controller can consume fixed held-source preparation:

```rust,ignore
let prepared = control.prepare_guest_worker(sources)?;
prepared.check()?;
let pending = prepared.turn().reserve_call(per_call_limits).await?;
```

`PreparedHostGuest` retains the exact original active turn, anonymous endpoints,
held entrypoint and fixed installed interpreter. It cannot be cloned, serialized
or reconstructed from copied labels. Its read-only turn/scope/config views keep
existing fresh per-call Node gates available. Interpreter selection reuses the
protected fixed `python3` finder and opens it read-only without executing it.

The requested lifetime must fit the original root wall allowance after original
elapsed time, both before and after setup and during checks. The original clock
keeps running; preparation renews no deadline. This is a preparation bound.
Fresh journal/admission checks at launch and every spending boundary remain
required. Source/interpreter metadata checks authenticate neither an import graph
nor a worker origin.

On refusal, `GuestWorkerPrepareError::into_parts()` returns the error and both
original control/source owners. Dropping preparation retains conservative root
charge and unknown recovery. No profile/artifact input opens, worker, VM, model,
extra hold, dispatch fact, terminal or event is created. Protected bootstrap
readiness and fixed Node child custody are described below; actual broker/native
qualification remains separate work.
Details: `docs/decisions/2026-10-26_original-guest-worker-preparation-custody.md`.

### Protected guest bootstrap readiness

The fixed guest bootstrap can prepare one protected `GuestSession` and send:

```json
{"protocol":1,"kind":"guest_ready","scope_id":"original-scope"}
```

This is a bounded lifecycle label. It carries no usage, task result, execution
grant or authenticated Node/source proof. The private worker lifetime begins
before reading the preparation frame, includes parsing and protected setup, and
is never restarted after parsing. The readiness write has at most five seconds
from that original entry, and checks the original session, cut and cancellation.
Original Node admission and clock checks remain separate at actual boundaries.

The sole parent watcher remains unarmed in this preparation-only phase. EOF or
expiry stops preparation; any further input, including grant-like bytes, also
cancels. The original session closes its held resources, then the watcher joins
and the original channel closes. Cooperative preparation sees the same parent
cancellation. No VM, broker or model is invoked.

The real internal CLI requires isolated, no-site, ignore-environment and
no-bytecode execution without arguments, using the original anonymous stdin
socket and fixed source directory. Its coarse exit status describes preparation
lifecycle only. Six small-resource/socket/thread/CLI controls pass with synthetic
runtime qualification. Fixed Node process custody is described below; actual
inference/broker binding and native VM qualification remain separate. Details:
`docs/decisions/2026-10-26_protected-guest-bootstrap-readiness.md`.

### Bound Node guest lifecycle data

The original Node preparation supplies the matching bounded data codec:

```rust,ignore
let framed_offer = prepared.preparation_frame()?;
let readiness = prepared.parse_readiness(json_payload)?;
assert_eq!(readiness.scope_id(), prepared.scope().scope_id);
```

The offer contains only the fixed `prepare_guest` fields above, using this
original scope and configuration, with a four-byte big-endian length and
1–4096 JSON bytes. Encoding writes no channel. The readiness parser accepts the
JSON payload without a prefix and requires exactly protocol 1, `guest_ready`
and the original scope label. Missing, duplicate, unknown, malformed, foreign,
invalid-type and oversized inputs refuse. Both operations preserve original
source, interpreter and remaining-wall checks.

`GuestControlReady` exposes immutable lifecycle labels with a private Debug
representation. These labels can be copied or deserialized as data; they do not
prove which worker/channel produced them, consume readiness, or grant execution,
usage or settlement authority. The fixed process owner described below binds the
original receive, timing and lifecycle separately. No process, VM, model, extra
hold or dispatch starts here. Details:
`docs/decisions/2026-10-26_bound-guest-lifecycle-data-codec.md`.

### Fresh original guest startup admission

Original preparation provides a fresh startup preflight:

```rust,ignore
prepared.check_startup_admission().await?;
```

It rechecks held source/interpreter and original remaining wall, the exact
original Node's schedulable state, and the canonical original journal gate.
That gate checks immutable scope/binding, closure, absolute deadline, dispatched
attempt state, fresh cached server-clock/admission/epoch and parent window.
The short transaction writes no logical row, hold, marker, terminal or event;
local root charge is unchanged.

A successful return is a current observation, not a permit stored for later.
The actual launcher must invoke this at its own startup boundary. Every inference
still needs its fresh original per-call allowance and dispatch marker. This
preflight starts no child, VM, model or broker and grants no settlement/refund.
Original preparation remains with the caller on refusal. Protected private
worker environment and exact child/transport/cleanup ownership are described below. Details:
`docs/decisions/2026-10-26_fresh-original-guest-startup-admission.md`.

### Fixed guest child and private environment custody

Original Node preparation can launch the fixed preparation-only guest child:

```rust,ignore
let mut worker = prepared.launch(startup_deadline).await?;
let readiness = worker.receive_ready();
let stopped = worker.finish()?;
let original_turn = stopped.into_turn();
```

Launch invokes fresh original admission itself, retains original held source/
interpreter and takes only the original worker endpoint. It starts fixed Python
with isolated/no-site/no-bytecode flags and the fixed guest script. A fresh
exclusive private directory under `target/guest-workers/` supplies cwd, HOME and
TMPDIR; the environment contains only fixed PATH/LANG and those derived paths.
Root/family/work remain held and same-volume/protected names are rechecked.
Project environment paths retained by the owner are repository-relative.
Standard output/error are
null, and peer data cannot select a command, source, descriptor or credential.

Readiness is received once on the actual original channel under the original
startup cut, using the bounded codec and nonblocking reader with original
source/interpreter/work checks. Failure closes the channel while retaining the
child. Labels prove no task success, provider usage, outer outcome or refund.
The current child accepts no execution grant and invokes no VM/model/broker.

Launch/finish refusal returns the original process owner. Finish/drop requests
EOF, then waits/reaps only its exact direct child, keeping preparation/work held.
Interrupted waits retry; lost wait ownership remains unqualified and is never
waited or signaled again. Cleanup can outlive startup expiry. There is no PID
signal or detached reaper, and this is no descendant-cleanup or hard-cap claim.
Private environments are retained; cleanup deletes no attempt or replacement.

`StoppedHostGuest` can transfer the exact original active turn after successful
direct cleanup. That transfer supplies custody for later explicit resolution;
it does not settle accounting or infer an outcome. Positive actual protected-session readiness and VM startup, process-tree/cap/
fault qualification and per-call broker wiring remain separate.
Details: `docs/decisions/2026-10-26_fixed-guest-child-and-private-environment-custody.md`.

### Protected canonical guest request staging

Host code can stage typed guest input against its original protected operator
provider profile before credential access:

```python
with GuestRequestInput(profile, guest_frame, deadline=original_cut,
                       cancel=original_cancel) as staged:
    staged.check()
    request_bytes = staged.request_bytes
    output_bound = staged.output_limit
```

The existing validator requires the operator's model, fixed request route and
allowed typed input schema. Validation precedes a fresh exclusive private call
directory under the original profile's attempts. Only canonical `request.json`
is written; an original held read-only body descriptor keeps its name/content
association. Guest bytes select no endpoint, credential, command or work base.
Collisions preserve earlier directories and bytes. The owner has immutable
private data views and cannot be copied, serialized or reinitialized.

Keep the original profile alive through its consumer. Closing releases only the
staged body's/work descriptors and retains private input files and the caller's
profile. Metadata/byte inspection remains valid after preparation expiry; that
supplies no renewed work allowance. Four focused file controls pass with no key
opens or runtime calls, malformed/expired/cancelled no-attempt behavior, collision
preservation and identical-byte source replacement refusal.

Staging is data preparation: it proves no FIFO/guest origin, Node allowance,
execution grant, provider usage or task result. Original FIFO/lifetime ownership,
actual Node per-call producer binding and guest execution follow. Details:
`docs/decisions/2026-10-26_protected-canonical-guest-request-staging.md`.

### Original staged-call metadata

A still-current protected request can encode metadata for its future private
Node exchange:

```python
frame = staged.offer_frame(original_scope_label, sequence=1)
# A four-byte big-endian payload length followed by bounded JSON data.
```

The new internal message is protocol2, kind `guest_call`, with exactly
`scope_id`, `sequence`, `work`, `request_bytes`, `output_tokens`, and
`request_sha256`. The original staged owner derives its work path, canonical
body length/output cap and SHA256 from held input, checking the original sources
and original preparation deadline/cancellation before and after encoding. No
body, model, endpoint or credential enters the message. Expired/cancelled input
can still be inspected for cleanup but cannot create a new offer frame.

The data parser requires 1–4096 bytes, strict JSON without duplicate/unknown
fields, the existing bounded scope/path rules, a positive sequence through the
exact signed 64-bit range, request bytes through the existing 2MiB input cap,
output tokens through the existing 2048 cap and a lowercase 64-digit digest.
Parsed labels are immutable and have a value-free representation.

Encoding sends nothing, reserves nothing and consumes no once/replay state.
Repeated encoding is permitted. Copied labels or a matching digest authenticate
no original FIFO, worker, turn, request or spending authority. The existing
protocol1 child remains preparation-only. Rust policy matching, original channel
consumption, fresh Node hold/Dispatch and protected producer binding remain
separate work. Four focused controls pass actual protected files without a key
or runtime, strict negative cases and original before/after source/cancel guards.
Details: `docs/decisions/2026-10-26_original-staged-guest-call-metadata.md`.

### Host policy matching for staged-call data

Rust host code can use `HostGuestCallPolicy` to decode a bounded fixture call
payload against policy and expected labels:

```rust,ignore
let offer = policy.parse_call_offer(
    expected_original_scope_label,
    expected_sequence,
    &frame_payload,
)?;
```

The payload excludes the four-byte length prefix. The decoder requires the exact
protocol2 schema and the same scope/path/digest/sequence and fixed input bounds
as the Python codec. Declared request bytes and output tokens must also fit the
host-selected per-call maxima. Larger policy maxima cannot enlarge the fixed
producer input schema. Missing, unknown, duplicate, malformed or mismatched data
refuses. Validated `GuestCallOffer` has private fields/read-only getters, a
value-free Debug view and Clone for data; its raw serde wire representation
remains private.
The separate direct system-policy method described above accepts serial3 and
returns `GuestSystemCallOffer`; shared labels supply no source-origin authority.

One selected Rust control passes the published wire example, expected-label and
host-policy mismatches, strict malformed/selector/type/path/digest cases and
positive/negative boundary cases. This is parsing and policy comparison. Expected
labels do not authenticate their source or consume replay state; no work/body
is opened, original channel received, hold reserved or producer granted. The
original channel, staged file/producer association and fresh Node gates remain
separate, as do actual VM/native qualification and later full API publication.
Details: `docs/decisions/2026-10-26_host-policy-matched-guest-call-decoding.md`.

### Inspecting original guest inputs during execution

Broker code can inspect original session inputs while the guest writes its
private disk:

```python
session.check_inference_inputs()
```

Before execution consumption this retains the initial disk snapshot guard.
During original execution it checks immutable boot sources, original protected
paths and two held private disk handles at the fixed size and same live file
identity. Contents and timestamps may change during legitimate guest writes;
a timestamp difference between snapshots does not identify a different file.
The existing initial and post-run checks keep their stronger snapshot rules.

Four small-file controls with an injected producer pass live mutation, actual
timestamp changes between snapshots, preserved initial/post-run refusals, and
foreign-disk/resize/immutable-source replacement refusal. This is input metadata
inspection, not actual VM, hard resource-cap, FIFO-origin, Node allowance or
inference authority. Original FIFO lifetime and actual broker integration follow.
Details: `docs/decisions/2026-10-26_explicit-original-live-guest-input-inspection.md`.

### Original guest request FIFO ownership

Before original execution, claim one bounded request-channel owner:

```python
reader = session.prepare_inference_channel(max_request_bytes)
guest_frame = reader.read_request()
```

It duplicates the original `inference.out` read FIFO and `inference.in` response
FIFO as private nonblocking CLOEXEC handles, retaining the original session/profile/work, absolute deadline
and cancellation. It accepts no arbitrary descriptor or renewed clock. Existing
`RBINF1` framing is reused. Successive reads serialize; malformed, oversized,
partial, expired, cancelled or replaced-source input poisons and closes rather
than resynchronizing. Recursive reads from a callback refuse before consuming
another frame. Raw bytes and frame counts authorize no Node/provider spending.

Close cancels first and waits for active I/O to relinquish both held descriptors.
A close from inside an active reader/writer defers physical close until that scope
unwinds. The owner starts no thread; the caller owns and joins its broker threads.
Original session state coordinates factory, one execution claim and closure.
Session closure keeps existing exception-aware VM cleanup before reader close,
so original pending child cleanup retains its input scopes and both FIFO copies. No new callback can
mask that pending exception before Images consumes it.

Eight focused actual FIFO/thread/small-file controls pass, with controlled clock
and injected VM producer/reaper. They cover original flags/identity, partial
cancellation/expiry, close ordering, named replacement, concurrent execution
refusal and the reproduced recursive-read correction. No actual VM, Node grant,
provider usage or task outcome is established. Actual per-call producer binding,
response/guest execution and native qualification follow. Details:
`docs/decisions/2026-10-26_original-guest-FIFO-reader-ownership.md`.

### One protected credential POST qualifies only the fixed TLS fixture

The repeatable diagnostic now makes an actual credential-bearing POST. It creates
its own synthetic key, validates input first, checks known-key reflection before
persisting request bytes, and holds private exact body and synthetic CA descriptors.
A FixtureRuntime binds installed provider-curl8.22.0/OpenSSL3.6.4 to its own consumed
version query; a raw executable or guest receipt cannot substitute for it.

The endpoint remains provider.example.invalid with loopback connect-to retaining
TLS hostname verification. Fixed32 arguments give curl the anonymous Authorization
stdin and exactly two held file descriptors. No header file/key argv/env/receipt/
repr/hash is created. HTTPS only/no proxy/no retry/no followed redirects/HTTP1.1/
strict TLS1.3 and finite curl timeouts are fixed. Sampled host CPU2s/current128MiB/
wall<=6s+lease/20ms/combined16384B are guards, not hard/peak/tree guarantees.

The wrapper rechecks held inputs after child cleanup and feeds the actual engine's
private output/evidence directly to AcceptedStream. Only admitted original bytes
return; refusal is coarse and no automatic retry follows ambiguity. Caller retains
all scopes and any actual pending child handle; the diagnostic consumes direct
reaping before closing inputs, even after a work deadline or interruption.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_fixture.py
```

Current native result: one exact169B Authorization POST/TLSv1.3, byte-exact six-event
2024B response, three children total/all groups/pipes/FDs/server threads consumed,
source bytes unchanged/no header file/stderr0. Eleven new/89 affected controls and
private current readback pass. Custom CA is fixture-only: system trust positive,
external provider spend, ID/usage semantics, VM launch and production/node opt-in
remain separate. The following sections qualify actual adverse response/lifecycle failures.
Exact bounds, ownership and retained native/current evidence:
Fixed credential TLS producer keeps output private (`docs/decisions/2026-10-04_fixed-credential-TLS-producer-keeps-output-private.md`).


### Separate system-trust transport primitive

`scripts/harness_provider_system.py` adds a separate trusted-host Responses call
primitive. The existing synthetic fixture still requires its fixed endpoint,
loopback route, custom CA and synthetic credential. Its runtime and the new
`SystemRuntime` are distinct physical types. Current Worker/CLI paths select
only the synthetic producer; no live provider is enabled by this addition.

The new runtime holds the pinned provider curl and performs its original bounded
version/backend query. A `PreparedSystemCall` borrows one actual protected
profile/request, just-in-time API-key lease, anonymous credential stdin, held
exact request body and private work directory. Its endpoint comes only from the
held operator profile's existing canonical HTTPS/DNS/443 `/v1/responses` field.
The model, credential reference and original request cannot be supplied by a
peer. The fixture hostname is refused, including explicit port443 spelling.

Trusted composition, after the caller has obtained and checked the applicable
original Node/source grant and both budgets, is:

```python
from harness_provider_system import SystemRuntime, PreparedSystemCall

# lease, source, body and work are the caller's original protected owners.
with SystemRuntime(work, deadline=original_cut, cancel=cancelled) as runtime:
    call = PreparedSystemCall(lease, source, runtime, body, work)
    assert not call.used  # No provider dispatch during this preparation.
```

This snippet describes preparation; it is not a standalone paid-run recipe or
an alternative Node grant. `call.dispatch_completed()` is the consuming I/O
boundary and belongs inside the original source owner's cleanup handling. The
caller retains all owners through any actual
`CleanupPending` and consumes that same child's cleanup before closing them.
Preparation starts no provider. Dispatch consumes the call before checks/I/O,
including refusals and concurrent attempts; constructing a new data object
cannot authorize another paid call. Original profile, request, stdin, runtime
and body are checked again after engine waits, immediately before spawn, and
after cleanup before response admission. When the exact protected system Session
owns the call, these same checks also require its current received seven-source
custody; a second call cannot bind that Session. Failure exposes a coarse error
and never retries automatically.

Curl receives the key only through original anonymous stdin and inherits only
the held body FD. It uses HTTPS/TLS1.3, system default trust, no proxy, redirect,
retry, caller CA or connection override. The monitor clears ambient curl/TLS/
proxy variables and binds HOME/TMPDIR to the original private work directory.
The original lease deadline still bounds work; curl's30-second ceiling adds no
allowance. Existing sampled CPU2s/128MiB guards and combined16384B capture remain
finite cooperative limits, not hard process-tree guarantees. The pinned
runtime's default trust store and OS/toolchain inputs are necessary read-only
external inputs, not project caches.

Eleven focused offline controls pass private binding, exact recipe, before-spawn
rechecks, changed/canceled/refused inputs, single-use concurrency, filtered
completion and original query/use/cleanup first-cause retention. A separate
actual constructor/version-query/check/close with the pinned local curl also
passes, with no provider request or VM. Runtime/engine results in the offline
controls are synthetic: they establish neither actual system trust,
a provider receipt/bill, a VM result nor Node authority. Explicit Task/context
and mailbox integration, real credentials, permitted disclosure/spend and
actual provider qualification remain owned by `PEER-COLLAB.4.3.4.2`–`.6`.

### Reflected and incomplete responses refuse through actual TLS children

The fixed local producer is now exercised with one positive and nine adverse
responses: raw key in a JSON value, Unicode-escaped key in a value or field name,
HTTP500, HTTP 302 to a forbidden follow target, wrong content type, duplicate JSON,
missing final SSE blank delimiter and output above the diagnostic cap. Every case
makes one exact171B POST with privately checked Authorization over TLS1.3.

The positive preserves six events/2024B. Nine adverse cases return only the coarse
refusal, no accepted data, followed redirect or retry. Raw reflected bytes remain
in trusted memory only, never a raw response file, public diagnostic or hash.
The actual oversized body triggers output_limit: retained16384B/observed16385B,
partial output/-15 child exit and confirmed group signals/reaping. It does not
claim a complete response or final accounting. Resource guards remain sampled.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_adverse_responses.py
```

Native result consumes all twelve children, ten server lifecycles and held FDs;
source key/body/CA unchanged, no header/raw response file/stderr0. Seven new/96
controls and current private readback with25 predicate refusals pass. Ten local
fixture POSTs are explicit, external provider/VM0. The matrix grants no provider
usage/ID/spend/production/node/launch authority. The next section qualifies
trust/lower-version/cancel/deadline/identity lifecycle. Exact counts, evidence and scope:
Actual TLS response refusals keep reflection private (`docs/decisions/2026-10-04_actual-TLS-response-refusals-keep-reflection-private.md`).


### Credential TLS failures stop before data admission

Actual synthetic credential transport now qualifies trust, hostname, lower TLS,
active cancellation, deadline and held identity failures. Three negative TLS
connections refuse before HTTP: untrusted CA/name exit60 and TLS1.2-only exit35.
A trusted positive makes one exact168B POST and returns six events/2024B.

Cancellation is ordered by a real arrival Event after an exact Authorization/body
POST. The fixture holds its response until the monitored child stops; cancellation
uses the exact lease Event. Actual150ms deadline also reaches a matching held POST
before stopping. Both exit-15 with zero stdout/diagnostic and no admitted data,
confirm group signals/reaping, then release and consume controller/server threads.
These are interrupted attempts, without completed response or final usage claims.

Seven admission failures start no child: invalid Boolean port, cancellation or
expiry before dispatch, and same-byte body/CA/key/profile name replacements.
Each replacement changes identity even though bytes match. Original/replacement
pairs are retained privately, and fresh snapshots isolate later cases. Current
readback verifies all four pairs and unchanged sources/stdin+EOF/closed FDs.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_lifecycle.py
```

Ten children and all owned groups/pipes/FDs/server/controller threads are consumed;
three local fixture POSTs, external provider/VM0. Seven new/103 affected controls/
22 predicate refusals/private source proof pass. Child error text remains private;
CLIstderr0. Sampled CPU/current/wall/output guards have no hard/peak/tree claim.
Local input/config/key/TLS fixture acceptance is complete; system trust positive,
host ID/usage/spend/journal and real operator dispatch remain distinct prerequisites.
Credential TLS lifecycle consumes failed attempts (`docs/decisions/2026-10-04_credential-TLS-lifecycle-consumes-failed-attempts.md`).


### Explicit original system context Worker

`Worker<GuestSystemTaskAdapter>::new_guest_system_context_task()` selects bounded
settings4 and the actual finite local ledger. **Focused service and Native
compatibility checks pass.** The [system CLI](#explicit-system-task-cli)
uses this constructor. Provider-backed delivery remains pending.

```rust,ignore
node.reconcile().await?;
let worker = Worker::<GuestSystemTaskAdapter>::new_guest_system_context_task(
    node, system_context_settings4, local_ledger, Duration::from_millis(100),
)?;
// Keep this actual Worker across canceled observations and reconnects.
worker.tick().await?;
```

The system registry keeps distinct typed settings3/settings4 and actual
Task/context result variants. It computes a context cut once after the existing
retry, cached-admission and schedulability gates, then hands actual Node,
operation, settings4 and the same local ledger to the original context Work.
Capture and once-only original start stay outside cancelable process/tick
futures. No context DTO or ordinary Task fallback creates the owner.

Registration retains the actual blocking join before once-only start. Both
system modes progress original recovery before channel polling and before the
host-scope skip. One unresolved slot prevents another root. First capture/start
causes and returned original custody remain held, with bounded diagnostics.
`guest_system_task_phase()` and `guest_system_task_recovery_pending()` cover both
system modes and remain scheduling hints. Drop stops and consumes actual joins.
Only actual Finished custody with its original receipt and local settlement can
deliver an event; cancellation cannot replace custody with a report or refund.

The real-service control passes four cases. It verifies held context capture
across a canceled HTTP poll, missing inspection authority, local-parent denial
and owning current-thread shutdown during SQLite admission. The poll fixture
signals both normal release and exit on client cancellation. The canceled poll
case observed the latter while preserving the original Work custody. The
independent SQLite writer releases before the Worker consumes its join.

The Native system Task compatibility check passes local denial, owning shutdown
and recovery across a canceled poll. Both exact commands and their results are
recorded under PEER-COLLAB.4.3.4.2.4.4.3.2.2. Provider-backed completion remains
unverified.
