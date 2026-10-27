---
answers:
  - How does fixed source launch preserve original pending and endpoint custody?
  - What is checked before granting an original source producer and collecting its late completion?
  - Who retains source stdio after a failed fixed producer spawn?
---
# Fixed original source fixture launch

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.4; REASONBRAID-REPAIR-0869.
Parent249daa7b/R0868 supplies original held source preparation and bounded data.
This adds Rust launch/control wiring; broker source publication5 and actual
VM execution/reply4.3.4.4 plus complete native4.4 remain separate. No adapter opt-in.

PreparedGuestSourceFixture.launch() accepts no descriptor, command, labels,
configuration or new deadline. Claim its launch attempt before checks. Allocate
the Node control pair while the whole original input remains held; recheck
before moving actual PendingHostCall into HostCallControl. Private
SourceFixtureBinding retains original worker and actual stored call references,
source endpoint and original absolute cut. No copied hold/offer can construct it.
BeforeLaunch errors retain whole preparation/spent attempt; Process errors retain
the same HostFixtureWorker with original control, source binding and any child.

Ordinary PreparedHostFixture has no source binding and retains its fixed mode.
The source path uses held harness_source_fixture_worker.py, isolated/no-site/
no-bytecode fixed args, original Node control at stdin0 and original source
bridge at stdout1. Runtime cwd/HOME/TMP remain original repository-derived work.
Install Command in the owner before moving either stdio; failed spawn retains
that actual Command/FD custody until finish. Successful spawn installs exact
Child before dropping Command, so parent copies do not suppress child EOF.
finish closes control, consumes exact direct-child wait, then drops any failed
Command. Wait failure retains conservative ownership and supplies no cleanup fact.

Send strict source preparation with whole remaining life recomputed from the
same absolute cut after spawn, not a stored config renewed at process start.
Readiness deadline is min(original cut,launch+5s). Source binding checks exact
original turn pointer/stored offer pointer/mode/policy maximum and current held
sources. Readiness extents must equal original request bytes/output tokens;
existing hold response cap remains required. Live source/control/time and exact
extents are rechecked before and after the actual original fresh Node Dispatch
await, before any private provider grant. Failure keeps marker/hold uncertainty;
no retry/refund or usage follows from an exit/readiness/metadata marker.

Completion uses the existing original granted-response path. Before/after its
read, check original source/binding custody without requiring an unexpired
spending cut or live broker control. A late receipt starts no work and does not
renew admission. Existing sanitized response-bound completion was sent only
after actual Python Session and received input leases closed. Retain the Rust
original guest-worker/call loan through producer cleanup and stopped resolution;
it prevents exclusive guest finish. No-grant source resolution also checks held
original custody. Actual broker/VM result propagation/accounting remains later.

Owned small documentation mismatch while reviewing9aedd0: control/process.rs
header claimed no grant API although process/grant.rs exposes grant. Impact was
misleading module summary; corrected it to match grant/completion/cleanup.
No runtime behavior is inferred from that documentation repair.

Focused sequential commands through project_env: cargo test -p reasonbraid-node
 --lib source_launch_spawn_error_retains_actual_stdio_until_explicit_cleanup
 -- --nocapture; cargo test -p reasonbraid-node --test worker_delivery
 bound_host_fixture_process_refusal_and_prestart_error_keep_original_custody
 -- --nocapture. Wrapper1f6df0/0595c3 exit=0/full. Library1pass71filtered0.07s/
26.09s compile; Node1pass38filtered0.15s/1m23s compile. cargo fmt --all f15233
exit=0. Raw/native results target/source_fixture_2026-10-27/spawn-1 and
legacy-launch-1. Own scoped diff396520/b0f8b9 reviewed before signoff.

The socket control uses an actual absent interpreter path and two real anonymous
pairs installed at stdin/stdout. Spawn returns NotFound and no child; both peer
reads time out while Command retains descriptors, then both observe EOF only
after explicit builder drop. It proves this failure custody, not a Node source
origin or actual source child. Selected existing Node control reaps one actual
legacy child after missing profile, refuses grant without Dispatch/facts/events,
and returns exact original pending on pre-start expiry. Conservative local/root
state stays unchanged. No key/runtime query/provider/VM or broad manual suite.

Positive original Node source ready/call/endpoint launch, exact source readiness,
source fresh-grant/cancel/late-completion branches and allocation-error recovery
are not qualified while broker remains preparation-only; no private ready/call
state is fabricated. Actual Node/VM/provider/cancellation/expiry/process-tree/
fault qualification remains4.4, full CI/fresh API38.3 and remote38.4. A type check
and selected legacy runtime pass do not supply that missing positive evidence.

Scoped launch/custody/time contract promoted, no general lesson. Canonical+
INDEX/book/core live/task/pointer synchronized; product wire/SDK/schema/macros
and README objectives/layout/standard commands remain unchanged.
