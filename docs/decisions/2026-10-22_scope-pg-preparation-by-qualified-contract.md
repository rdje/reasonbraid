---
answers:
  - Which PostgreSQL suites are candidates for narrower binary preparation?
  - Does Cargo prepare a selected package's binary targets for integration tests?
  - How will scoped preparation preserve the extraction worker requirement?
  - What evidence must precede closing scoped PostgreSQL preparation?
  - How do mixed or remapped PostgreSQL targets affect preparation?
  - How are wrapper inventory controls isolated from concurrent qualification?
  - Do protected profiles controls refuse an absent required worker?
---
# Scope PostgreSQL preparation by a qualified contract

- **Type:** bounded preparation implementation and qualification
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.26.2
- **Contract leaf:** PEER-COLLAB.4.3.2.2.2.3.26.2.1
- **Work unit:** REASONBRAID-DOC-0286
- **Date:** 2026-10-22
- **Named original:** 164fdac1116c362eda3c9f87d117d657bfcec54c
- **Custody:** target/peer_pg_preparation_contracts/
- **Implementation:** REASONBRAID-REPAIR-0752, PEER-COLLAB.4.3.2.2.2.3.26.2.2
- **Qualification leaf:** PEER-COLLAB.4.3.2.2.2.3.26.2.3, REASONBRAID-DOC-0287
- **State:** bounded implementation, selected native population and protected worker presence/absence qualified; parent complete.

## The boundary being qualified

At the named original, R0751 makes metadata and argument errors finish before
preparation. Every valid wrapper run requests
`cargo build --workspace --bins --locked`. The original baseline below records
that behavior. R0752 implements only the bounded change defined here; DOC-0287
completes its native qualification below.

Cargo prepares a selected package's binary targets when it builds an integration
test. That differs from preparing all workspace packages. The published
[Cargo target-selection contract](https://doc.rust-lang.org/cargo/commands/cargo-test.html#target-selection)
states the former behavior. The installed pinned Cargo's public metadata lists
rb-reconciler, rb-server and rb-site as reasonbraid-server's binary targets,
without required features. R0750 also directly observed those targets compiled
during its first selected integration command. Omitting the extra workspace
preparation must not suppress Cargo's own preparation of selected targets.

The metadata was inspected for the repository-owned server package only; no
submodule implementation was inspected. cargo_server_targets.json retains the
normalized package target evidence. The installed public HTML reference was
absent, so the Cargo reference above is an external read-only documentation input;
it is not a build dependency or pinned-toolchain runtime result.

## Candidate suite contracts

These are R0750's exact ten suites and independently retained named populations.
The reviewed boundaries are their fixture constructors, public library entrypoints
and included support modules. A text search was used to locate those interfaces,
not as proof that all transitive code lacks executable dependencies.

| Suite | R0750 passes | Reviewed launch/fixture contract | Primary repository entrypoint |
| --- | --- | --- | --- |
| administrative_effects | 66 | Direct SQL/guard primitives and an in-process control API; included administrative lifetime controls use that same HTTP server. | crates/reasonbraid-server/tests/administrative_effects.rs:741 |
| node_enrollment | 26 | In-process control/node routers with library CA generations; HTTP enrollment and certificates. | crates/reasonbraid-server/tests/node_enrollment.rs:125 |
| node_channel | 60 | In-process HTTP server, library Node::open and repository-volume journal fixtures. | crates/reasonbraid-server/tests/node_channel.rs:240 |
| node_replacement | 2 | Library nodes/journals and explicit FakeAdapter instances passed to Worker::new for lost, fenced and completing dispatches. | crates/reasonbraid-server/tests/node_replacement.rs:134 |
| retirement | 34 | In-process control/node routers and role/cleanup support using guarded database and HTTP operations. | crates/reasonbraid-server/tests/retirement.rs:121 |
| authority | 22 | Database-backed public authority/authorized-command APIs, without a server process launcher. | crates/reasonbraid-server/tests/authority.rs |
| authority_transaction | 16 | The actual guard module with owned SQL fixtures and asynchronous transaction tasks. | crates/reasonbraid-server/tests/authority_transaction.rs |
| command_api | 46 | In-process api_router over an ephemeral loopback listener; HTTP command envelopes. | crates/reasonbraid-server/tests/command_api.rs:141 |
| command_ordering | 7 | In-process api_router plus actual database guard holders and HTTP admissions. | crates/reasonbraid-server/tests/command_ordering.rs:130 |
| mcp_write | 7 | Direct mcp_write_internal library seams plus an in-process HTTP server and site-role SQL fixture. | crates/reasonbraid-server/tests/mcp_write.rs:141 |

The common pool helper validates the owned PostgreSQL receipt before connection;
cleanup helpers act on that pool. The public api_router constructs ApiState,
whose default fetcher retains production system-root policy. Node::open creates
the journal and outbound channel in the caller's process. These contracts do not
remove installed PostgreSQL, compiler, native trust or other system dependencies.
This review does not qualify all possible application routes or claim an
exhaustive transitive executable census.

## The original preparation requests

The actual unchanged wrapper was exercised with the ordinary R0751 compiler spy:
each of the ten suites separately; their combined selection; profiles; mixed
authority/profiles; cli_end_to_end; default selection; and authority with --demo.
All 16 cases request exactly one full locked workspace-bin build and propagate
the spy's 43. No real compiler or PostgreSQL starts, and the cluster directory
names/inodes remain exact. The capture tool consumes exit 0.

baseline_preparation_requests.json retains every argument list, actual request,
status and output. baseline_verified.json independently checks all 16 cases and
the exact R0750 populations totaling 286. The wrapper and ordinary spy at the
named original are the durable behavior producers; capture_preparation.py in
custody merely orchestrates those public invocations. The frozen 507 own inputs
include the current wrapper, ordinary controls and prior product input bank.

## Qualified implementation

R0752 omits the extra build only for an explicit nonempty selection entirely
inside the reviewed ten-suite group, without demonstration. The registered
package/test mapping must still be the reviewed server target; a remapped target
conservatively requests the full build. The selector also fails conservatively
for a removed/unknown target, while ordinary CLI validation still refuses unknown
suite names before preparation. Other registered suites,
mixed/unqualified selections, defaults and demonstrations retain full preparation.
The shell wrapper and entire cluster/dispatch/cleanup suffix remain byte-exact.
Existing lifecycle helper definitions and the original 15 controls retain exact
ASTs. Of 506 frozen product/build/control inputs, 504 are unchanged; only the
runner and control module intentionally differ. Rust/product inputs are unchanged.

All 38 focused controls pass, as do the five modules derived by SCRIPT-CONTROLS.
The real-wrapper controls cover 12 selected combinations reaching PG preflight
without an extra build and 46 fallback cases retaining the exact Cargo request.
Metadata/refusal behavior remains covered. The same current selected-control
producer on isolated exact original sources fails at all 12 intended extra-build
assertions. Exact wrapper copies run under isolated local roots with quotes,
keeping inventory assertions independent of concurrent owned gates. The component
fixture was refined after native launch and requalified: all 505 actual native
runtime inputs remain unchanged, while its initial 506-input/component snapshot
and current component producer have separate pins in custody.

The native effects command has now completed successfully: 66 exact named passing
outcomes and four bounded quarantine readbacks qualify through the unchanged,
independently falsified R0750 reader. The complete ten-suite and protected worker
qualifications are recorded separately below.

The selected ten-suite native runner and collector consume exit 0: 286 passes,
zero failed, ignored or filtered, with every named result matching R0750.
All ten full command logs occur exactly once in the 669771-byte outer log,
SHA256 c4d8cc4419dabad05129079c5705863bd0f5f1dcb32750f7a6e5b24062bba869.
The controlled nonexistent R2_WORKER_BIN stays absent. Native closure finds
all 12 sampled IDs and the collector absent, port 54501 refusing with errno 61,
and the successful cluster/postmaster.pid absent. The native background checker
consumes exit 0. This is sampled project closure, not an exhaustive historical
or transitive compiler census. selected_pg_verified.json and
selected_native_closed.json bind the actual results and source/raw custody.

DOC-0287 also consumes the protected profiles proof driver with actual exit 0.
The full locked workspace-bin preparation succeeds before the two exact ordinary
tests named below. Each passes with the prepared worker (exit 0, one passed),
then fails with the controlled nonexistent R2_WORKER_BIN (exit 101, one failed).
Both intended negatives reach require_extraction_worker's assertion at
crates/reasonbraid-server/tests/profiles.rs:8796 and name the controlled path.
Each invocation filters 187 other cases; this is four targeted invocations,
not a full profiles-suite result or four passing tests.

The prepared target/debug/reasonbraid-extract remains a regular same-volume file,
11636456 bytes, mode 0700, SHA256
fb66d4901b21177d27d1d08ed784a9d56de4dfbb949ca05d4eb855e6c156fc1c.
Its bytes/mode and all 506 current source/control inputs are checked after every
case; the 505 native runtime inputs and three historical producers remain exact.
No existing worker is moved or deleted. All four full raw logs match the retained
cluster's numbered logs and occur once in the 3609-byte outer worker_proof.log,
SHA256 e10c4145502f3bd10099c69382141d8b5daf46496e6ab629427865c7ebd32a3a.
worker_proof_verified.json independently binds actual exits, exact names,
summaries, assertion locations and source/worker custody.

Native closure finds all nine positively sampled identities absent and port
56625 refusing with errno 61. target/pg-tests/run-hv3_d527 is retained stopped
intentional-negative evidence, with postmaster.pid absent; its last command's
101 is expected. worker_native_closed.json records the sampled closure and the
native background checker consumes exit 0. This is bounded cohort closure.

The exact executed 8557-byte driver is archived as
docs/tasks/artifacts/peer-collab/pg_preparation_profiles_worker_proof.py,
SHA256 9e4adda07787ac3c651f5d197a9c91abc835c3b6ace5e9f6f9e4f8b6052509f2.
At qualification its consumed506-entry generated bank was85531 bytes, SHA256
d2303a9f9776bd0b339e23d9517bc856099482b76e03a9e74083daf83ae8e635.
That generated bank is no longer tracked. The source-driven replacement is
`docs/tasks/artifacts/peer-collab/pg_preparation_profiles_inputs.py`, owned by
GENERATED-ARTIFACTS.3.2.1; it recovers459 historical authored inputs and regenerates
47 schemas from their reviewed source profiles. Exact bank reconstruction is a
separate focused check, not a new native historical PostgreSQL result.
Byte comparison and an AST check establish that the driver reads only the
unchanged inputs projection, not the omitted supplemental custody metadata.
The artifact README gives the expected target locations and named-implementation
replay contract. The authored driver and regeneration recipe survive loss of machine-local custody;
they correctly refuse changed source inputs rather than qualifying later code.

Custody: target/peer_pg_preparation_r0752/. Parent .26.2 and preparation activity
.26 are complete. No timing-saving or exhaustive executable-absence claim follows
from these results. Plain replay .20.6.4.2 resumes after the clean commit.

## Required proof before closure

The following acceptance requirements are discharged by the component and native
results above. They remain here as the qualification contract, not open work.

Implementation may omit only the extra workspace-wide build for an explicit,
nonempty selection drawn entirely from these ten suites, without a demonstration.
Every other registered suite, mixed/unqualified selection, default collection
and explicit demonstration must retain conservative full preparation. Metadata
and invalid-input behavior remain R0751's contract. Normal Cargo test commands,
suite order/deduplication, environment, PG ownership and cleanup stay intact.

The protected counterexample is profiles. The published server worker_path API
uses R2_WORKER_BIN or the deployed reasonbraid-extract location. The ordinary
profiles R2 controls call require_extraction_worker and fail on an absent worker;
they must not become skips. This is the published integration requirement from
SIGNOFF-REPAIR.11.34, not knowledge of the worker's implementation.

The native qualification must run all ten suites against unchanged Rust inputs,
retain all 286 exact named outcomes and bounded effects readbacks, and bind the
complete raw logs and actual runner exit. A controlled nonexistent R2_WORKER_BIN
can qualify that named worker's absence without moving or deleting existing
artifacts. That observation must stay scoped to the named requirement; it is not
proof that every executable on the host is absent.

The two protected profiles controls need matched native presence/absence evidence:
`the_r2_acquisition_persists_the_served_document_s_own_evidence` and
`the_r2_mismatch_refusal_persists_neither_snapshot_nor_derivation`.
The ordinary real-worker cases pass, while the controlled missing-worker cases
fail at their intended worker assertion under an actual owned PostgreSQL fixture.
The existing worker and source hashes must remain intact. The selected group's
absence result alone cannot qualify those deliberately excluded consumers.

Ordinary Python controls must cover the complete registered selection boundary,
fallback/default/demo behavior and actual wrapper build requests. Finish native
sampled-process/port/cluster closure and book/live/source custody before marking
the parent qualified. No timing saving follows from this baseline or plan.

Implementation and final native qualification have separate task-tree children,
.26.2.2 and .26.2.3, with a commit after each completed unit. If the native run is
still in flight after a verified implementation checkpoint, its exact jobs,
artifacts and unconsumed requirements remain owned by the qualification child.
