---
answers:
  - Which guards does node revocation retain for a foreign calling role?
  - Does node revocation preserve its Exclusive target guard?
  - What happens when a node administrator retires while revocation waits?
---
# Node revocation retains its caller's coordination

- **Type:** implementation and native qualification
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.20.6.3
- **Work unit:** REASONBRAID-REPAIR-0749
- **Date:** 2026-10-21
- **Named original:** 112c87bd244eb26468bf3c4f321368f3d6bda333
- **Custody:** target/peer_admin_node_revoke_r0749/

## Reproduced defect

R0747's seven-kind original baseline remains unchanged. Its node-revoke
branch has the same gap as the already repaired token branch: preliminary
middleware eligibility precedes the handler's guard wait, and the original
writer retains only the administered tenant's Exclusive guard. Retirement in
the acting role's own tenant does not revoke its separately issued foreign
TenantAdmin grant.

The narrower R0749 baseline promotes four node-revocation orders into ordinary
effects-suite machinery over unchanged production. Both worlds enroll their real
Human and Role over HTTP; the published trusted Rust grant API issues B's Role
finite TenantAdmin authority under A's actual parent. This is not an untrusted
HTTP grant-issuance claim. A real certificate is minted
through the public CA interface; SQL supplies its stored host/node/certificate
fixture. These controls establish no enrollment, handshake, provider call or
node-journal result. Actual public B retirement, PostgreSQL blocker edges and
independent before/during/after source/parent/certificate/grant/epoch/admission/
effect snapshots distinguish the two races.

The unfiltered baseline consumes exit 101: 56 controls, 54 passed and exactly two desired
failures, zero ignored or filtered. Live 200 and fresh-retired 403 pass. The queued
request returns 200 and revokes one certificate after actual B retirement 200.
An earlier A request held at its effect INSERT also lets B retirement 200 finish;
the desired B-wait assertion fails. All 52 pre-existing controls pass. The
complete 385039-byte outer raw contains its exact retained command log; its
summary, both named failure locations and four bounded control headers were
inspected. Original 500 explicit own source/build/test inputs remain exact.

## Retained writer contract

A Human preserves the original direct target Exclusive acquisition. For a Role,
minimal routing under target Shared discovers identity/retirement tenant IDs.
The final transaction acquires complete sorted/deduplicated scopes: target
Exclusive and each distinct principal scope Shared. Coincident scopes retain
the strongest mode. Fresh routing must preserve enrollment and introduce no
unheld scope; retirement is checked after those waits, before admission.

A retired caller receives 403 and changed bindings 409, without an admission,
effect or fabricated authorization receipt. These private NodeRevokeError
variants delegate storage, deadline and unconfirmed-commit errors to the
canonical API mapping. Confirmed admitted outcomes retain their real receipt.
Routing and the final transaction share one 15-second operation budget; the
existing token deadline helper is renamed for reuse without changing its policy.

The original 6490-byte postguard revocation body is exact, SHA256
51e1eb42118d1346fb26d104f30a95407f4f22dd7f86110deac35d50155d055c.
It retains admission-before-reason-validation, tenant-bound node selection,
tenant-bound certificate mutation, certificate counts, repeated/no-certificate
outcomes, one epoch increment only on change, and coupled admission/effect/
response timestamps. The original 8239-byte token body and 45475-byte inbox-admin
suffix are exact too. No public request, response or result type is widened.

## Qualified candidate

Fixed-v1 freezes 501 explicit source/build/test inputs and 15 historical producers,
including this leaf's archived baseline, and passes strict all-target Clippy.
Fixed-v2 changes only the default-role fixture comment and the compatible-holder
control's actual open-transaction predicate; production source is exact from v1.
The corrected v2 manifest changes an inherited descriptive path list from four
to the derived five; both source/history hash banks remain identical.

V2 strict all-target Clippy consumes exit 0 with -D warnings. Native library
qualification consumes exit 0: 293 passed/four unchanged ignored, zero failures
or filters, with all 297 named results agreeing. Formatting consumes exit 0.
The ten unfiltered PostgreSQL suites consume 279 passes, zero failures, ignores
or filters: effects 59, enrollment 26, channel 60, replacement 2, retirement 34,
authority 22, transactions 16, command API 46, ordering 7 and MCP writes 7.
Every suite's unique named results agree with its summary. All 52 original
effects names and seven new node-revocation controls pass.

Four structured JSON readbacks independently verify active unchanged
source/parent, finite authority at decision, actor/tenant/grant/receipt/target/
effect/time coupling and exact certificate/epoch transitions. Fresh and queued
403 leave no admission/effect/receipt or A change. Earlier B retirement actually
waits on A's backend, remains unfinished and uncommitted during the hold, then
both operations return 200. Human and same-tenant Role controls retain the
Exclusive target; the distinct caller's Shared holder stays in an open
transaction while revocation completes.

The complete 579555-byte outer raw, SHA256
f8213dcc005f7d8f354bf02c748c752b93752e8d24b12708bde499947da30cf9,
contains each of ten independently retained command logs exactly once.
`fixed_v2_pg_verified.json` binds their hashes, summaries and named populations;
`fixed_v2_four_order_verified.json` binds the bounded readbacks. The aggregate
verifier first refuses the actual unfinished log and writes no success result.
Final source 501/history 15 and all three original code ranges recheck exact.
These banks bind their explicit own-input population; complete transitive
compiler identity and complete debug-dump inspection are not claimed.

The candidate patch is independently reversed and reapplied on task-owned
copies, without touching the live source used by the gate. All five changed
original files restore to the named original, the other 495 original inputs
remain exact, and all six candidate files restore exactly. Each reverse/check/
apply command consumes exit 0. The 40849-byte patch has SHA256
3737354963c97f3b3179c2501f1fe77de50fe60cf7d8f4017b17ccc7323008b3;
`fixed_v2_candidate_replay.json` records the commands and unchanged 501/history 15
banks. This source continuity proof is separate from a runtime verdict.

## Durable baseline replay

The generated diff is untracked. Reconstruct the four-case experiment from
the authored repair fixture:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_node_revoke_recipe.py target/FRESH-node-revoke/baseline.patch
```

The recipe selects the original 592-line prefix, removes only the later JSON
observer and two Serialize derives, and registers that module against DOC0282.
The four original requests, assertions and certificate/epoch observations stay
unchanged; later guard-mode controls are excluded. With the archive absent,
all 23,842 published bytes reproduce, SHA256
`384a4c3de2313164df11e31effe4c36451d4412df1fb0f48534f611050c0b493`.
The raw 23,843-byte form differs by one blank context space, with unchanged
payload. All six standalone Git operations pass with complete suite/source
identities, including module deletion/recreation. The ignored receipt identifies
the authored fixture and raw/published forms. No stored patch blob or production
mutation is used. This source/mechanical result adds no Rust compilation,
PostgreSQL or new runtime qualification; fresh native replay needs separately
owned historical build/schema setup.

The original native baseline and its two intended failures remain historical.
Its earlier reverse/check/apply operations restored all 500 explicit own inputs;
the repaired tree's seven ordinary controls remain the green regression suite.
The narrowed historical experiment is kept separate from that suite.

## Native custody

The baseline's stopped-101 runner receipt belongs to
`target/pg-tests/run-c2sv7ve5`, port 51816. All 12 positively observed native IDs
are absent, the own port refuses with errno 61, and postmaster.pid is absent.
The retained cluster is directly cited by the owning task before cleanup.

Candidate runtime custody belongs to `target/pg-tests/run-d82y2ib9`, port 54188.
Its running receipt and actual postmaster 73749 agree; the first native capture
positively observes ten runner/compiler/PostgreSQL IDs through their ancestry.
The owning task cites this workspace before any cleanup. The runner consumes
exit 0, stops and removes the cluster; the repaired collector consumes exit 0.
All 206 positively observed native IDs and 174 groups are absent, the own port
refuses with errno 61, and the workspace/postmaster.pid are absent.
`fixed_v2_pg_native_closed.json` records this sampled identity closure; it is not
a complete transitive process census.

The first collector consumes exit 1 when strict UTF-8 decoding encounters a
non-UTF8 byte in host ps output. Its partial log and actual failure are retained.
The replacement decodes bytes with backslashreplace, passes the invalid-byte
positive control, handles two further actual host samples and retains all ten
complete logs. It changes no frozen source or running test state.

The long initial compiler wait was diagnosed without changing source: LLDB
captures the rustc worker in proc-macro dlopen, dyld Loader::mapSegments/
FileValidationInfo and __fcntl while main waits on that worker. It detached
successfully. Repeated near-fixed compiler CPU and active syspolicyd match the
repository's documented host-validation signature. The optional sampler reached
symbol processing, was stopped only after fresh exact-command identification,
and its session consumed exit 143; no sampler result is claimed. These are historical
host observations, not a build-duration guarantee.

Native diagnostics use the installed OS/SDK and pinned compiler as read-only
platform inputs; their captures stay under this repository's target directory.

## Reproduce candidate checks

```bash
python3 -B scripts/project_env.py cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib --locked
RB_DEMO=0 bash scripts/run_pg_tests.sh administrative_effects node_enrollment node_channel node_replacement retirement authority authority_transaction command_api command_ordering mcp_write
python3 -B scripts/project_env.py cargo fmt --all -- --check
```

Re-derivation uses the native baseline/candidate summaries, independent named
populations and bounded readbacks. Falsification is the two actual desired-order
failures against unchanged production and refusal of unfinished gate evidence.
The authored source recipe, named original and ordinary controls provide durable
producers. Five inbox/attempt repairs remain owned under .20.6.4; this record
qualifies only node revocation.
