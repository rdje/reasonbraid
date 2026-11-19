# Retirement settlement re-admits a retired administrator and can strand participation

- **Type:** qualified original baseline and immediate repair ownership
- **Status:** historical original baseline; bounded R0743 cleanup repair qualified under its separately accepted contract
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.20.4.1`; qualified follow-up `.20.4.2.2.2` (R0743)
- **Work unit:** `REASONBRAID-REPAIR-0741`
- **Date:** 2026-10-06
- **Named original base:** `55138bf6a75b1603ef96c214f80aa35c5cc274e8`

The later restricted-consequence contract and existing qualification are in
`docs/decisions/2026-10-06_retirement-cleanup-is-a-restricted-committed-consequence.md`.
The original fresh-admission failure below remains historical; this source-only
migration adds no runtime qualification.

## Context and public premise

R0738 qualifies role retirement's administrative transaction. Its foreign and
self-admin controls have no actual pending invitation or accepted seat. The
separate post-commit settlement invokes `run_thread_command` for each open
thread, using the original administrator, fresh TenantAdmin admission and
`retire:{role}:{thread}`. This baseline qualifies that separate path.

The fixture uses the published trusted Rust grant service to issue finite A
TenantAdmin authority to a real B role, under A's enrolled human and permitted
parent boundary. It establishes no untrusted HTTP issuance. Each case creates
two actual open threads through HTTP, invites the A target into both and has
that target accept the second. Readback proves one `invited` and one `accepted`
participant, with no prior removal events or retirement keys. The self case
issues the same authority to the actual A role it retires.

## Actual original results

`RB_DEMO=0 bash scripts/run_pg_tests.sh retirement` consumes **101**:
**16 pass, exactly three desired assertions fail, zero compiler warnings,
ignored or filtered tests**. All14 existing tests remain green. The live and
fresh-retired positives also pass. The baseline changes no production code.

| Case | Actual HTTP and committed state |
| --- | --- |
| Live foreign administrator | A200, receipt matches its stored retirement record, `threads_removed=2`; two authored removal events, two matching successful keys, both participants `revoked`. Three TenantAdmin admissions select the original grant/boundary. |
| B caller retired before a fresh A request | B200; A403 with no receipt and no A admission/effect/retirement/epoch change, removal event or key. Both original participant states remain. |
| First removal queued at its idempotency INSERT | A retirement already committed, no removal visible while held; B200 completes before release. A then200/removes2, with both fresh admissions still selecting its active A grant after B retirement. Required refusal assertion fails. |
| First admitted removal held at its event INSERT | A retirement already committed, first thread event uncommitted; B200 completes while held, with no B guard wait. A then200/removes2. Required earlier-command coordination assertion fails. |
| A role administrator retires itself | Retirement200 and own grant revocation commit, but `threads_removed=0`. Two later denied admissions and two stored denied keys leave the invitation and seat unchanged. Required completion assertion fails. |

The two foreign holds are actual PostgreSQL wait edges, scoped to the first
sorted A thread/key, after administrative commit. The queued waiter18314 is
blocked by18278 at `INSERT INTO idempotency`; the earlier waiter18330 is
blocked by18318 at `INSERT INTO event_log`. Committed during-hold snapshots
include A's retirement and B's completed retirement while neither A removal
is visible. All HTTP jobs and the holder/trigger are consumed before assertions.
Event `committed_at` defaults to transaction time and is not a commit-order
clock; the held INSERT, readback and consumed B response establish the order.
The nine measured foreign grant fields remain unchanged in all foreign cases.

## Self-retirement recovery is also affected

Before its desired assertion, the self case retries as A's eligible enrolled
human. That request409 carries an authorization receipt and commits an allowed
`role_retire` no-op. It says its threads were settled again, with0 removed.
Both participants and both original denied idempotency results remain unchanged.
The retirement is permanent and its epoch remains1 throughout the retry.

This is a measured failure of the broad retry promise, not merely a source
risk. The root follows the command inputs and claim branch: `api::request_hash`
binds `principal.describe()` while the stable key binds only role/thread.
The actual Role hashes reproduce both stored hashes; independent derivation
for the actual Human retry yields different hashes for both keys.
`agg::claim_in_tx` refuses a different hash before authorization. Settlement
ignores non-server errors, so neither that conflict nor the initial denial
reaches the final retirement response as a thread error. The internal conflict
mechanism is source-derived and hash-verified; no separate intercepted internal
error response or additional recovery variant is claimed.

## Root and repair boundary

- `api::retire_role` commits the administrative act, drops its complete guards,
  then calls `settle_retired_threads` before building the normal receipt response.
- `api::run_thread_command` retains only target A Shared, claims the key, samples
  fresh database time and admits the original administrator. It lacks the
  retained foreign principal coordination and fresh retirement check qualified
  for the administrative writer. A surviving foreign A grant can still allow.
- Self-retirement revokes the caller's own A grant before those fresh admissions.
  Their stored denials also prevent a different eligible caller from recovering
  the same stable keys. This affects invitations and accepted seats despite
  the already committed permanent retirement.

P1 `.20.4.2` owns the demonstrated ordering, self-settlement and recovery
failures immediately after this clean baseline commit. The repair must resolve
fresh caller action versus an already admitted retirement consequence, preserve
retired-principal refusal, authored audit/history and historical replay, and
use the shared thread command path. This record does not choose a new authority
contract or claim every direct command caller is safe; `.20.9` owns that census.
A later storage failure leaves retirement committed and can return through `?`
before the normal authorization header is built. That error-header boundary is
source evidence, without an injected-storage-failure runtime qualification.

## Re-derive, falsify and durability

The generated producer diff is now untracked. Recover the original experiment:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_settlement_recipe.py target/FRESH-admin-settlement/settlement.patch
```

The shared R0743 setup and first five tests retain much of the original authored
source. Its accepted contract replaced the original foreign observer and fresh-
admission assertions; those unique hand-written statements are preserved in
`admin_settlement_inputs.py`. They are source inputs, not observed result data
or an encoded patch. The recipe restores old `retire:` keys, original test names
and fresh-admission expectations, and appends 509 lines to the exact R0740 file.
Cold generation with the archive absent reproduces all 19,750 raw/published bytes,
SHA-256 `bef24dae4159d29fd41eb2aec7482676103a4b828dbdb0b3866b26192fc86a16`,
without context normalization. Six standalone Git operations verify both whole
file versions at every state. Revisions, source/seam fingerprints and native
mechanics remain in the ignored receipt. No patch blob or production mutation
is used. This source-only result does not repeat Rust/PostgreSQL qualification;
a fresh native replay needs separately owned historical build/schema setup.

Before runtime, original and test banks each freeze362 explicit own
compiler/test/build/schema/runner inputs;11 historical producers remain exact.
This is not complete transitive compiler/toolchain dependency identity.
Six isolated apply/reverse/reapply mechanics consume0 and reproduce both whole
support files exactly. After the actual runtime and independent native closure,
public reverse-check/reverse consume0 in the working tree and restore all362
original inputs. The producer, original raw and11 historical producers match.

Full outer79214B SHA-256
`5bb255c2a27c6b31af8bc680a6eeb5c328041e65e2a3bb93a464c2d146620939`
and command78120B SHA-256
`4fee9b58a19b28d3562ab584ef9e9ec866e97561c5caaaffd3496e2bd2aad7cf`
are pinned before interpretation, then read whole. Native runner33339/root85617
consumes101; current receipt matches native PG45177's exact workspace argv and
owned cargo45319. Observed34 native IDs/12 groups are independently absent,
62854 refuses61, and stopped `target/pg-tests/run-u6am8ops` is preserved without
`postmaster.pid`. No required job remains. Full custody and source-derived
retry hashes: `target/peer_admin_settlement_proof.json`.

The producer and named base make this historical original result reproducible;
it is not a current-tree regression gate until controls are promoted by the
repair. Formatting passes; no fresh strict/library qualification is claimed for
this docs/producer-only commit after every temporary Rust byte is restored.
Book/live/canonical records qualify the retry promise and distinguish this
settlement baseline from R0738's already qualified administrative commit.
