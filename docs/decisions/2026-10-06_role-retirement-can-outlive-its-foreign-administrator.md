---
answers:
  - Can a foreign administrator retire a role after its own retirement?
  - Does the early HTTP retirement gate fence a queued administrative writer?
  - How is the privileged role-retirement baseline replayed?
---
# Role retirement can outlive its foreign administrator

- Date: 2026-10-06
- Work unit: REASONBRAID-REPAIR-0737
- Owner: `PEER-COLLAB.4.3.2.2.2.3.20.1`
- Status: qualified negative baseline; P1 `.20.2` owns the repair.
- Base: `a246f01b6ad2e72c667a88bffd5b0cf254b3441b` (R0736).
- Requirements: ROADMAP4.1–4.5/8.1/10.5/10.7, ADR015, canonical tenant-authority transaction order and the book's retirement contract.

## Public premise and actual results

The trusted public Rust `reasonbraid_server::create_grant` service issues a
finite A TenantAdmin grant to a real enrolled B role. The issuer is A's actual
enrolled human, under A's active boundary whose actual action ceiling includes
TenantAdmin. The grant's live window is contained in that parent window; its
selector is TenantWide and it is not delegable. Issuance and the full grant are
printed before the actions. No raw grant insertion, untrusted HTTP issuance,
live deployment, provider credential or model spending is involved.

The role's HTTP principal is its canonical actor. A public retirement request
then retires a real A target, with an allowed TenantAdmin admission naming the
exact A grant/boundary and a coupled applied role-retire effect. This qualifies
the privileged premise independently of the invitation-grant controls.

Four new controls accompany all eight existing retirement tests:

| Control | Actual result | Required behavior |
| --- | --- | --- |
| Live foreign administrator | A retirement200, one A admission/effect, A epoch+1 | Passes |
| B retires its caller before a fresh A request | A403 unauthorized, no A admission/effect or epoch change | Passes |
| A request passes middleware and queues at A's guard; B retires its caller before release | B200 while held; A then200, target retired/admission/effect/epoch+1 | Freshly refuse403 before A admission |
| Earlier A request is held at its actual administrative-effect INSERT; B retirement starts | B200 while A remains held; A then200 | B must wait behind A's retained principal guard through commit |

Queued A backend7888 waits on A guard holder7887 at
`tenant_authority_guards ... FOR NO KEY UPDATE`, with explicit PostgreSQL
blocker membership. The public B writer finishes before release; the during
snapshot contains B's committed retirement, revoked own grant and epoch+1,
and no A action. After release A admits the retired B caller and retires its
target. Earlier A backend7896 waits on advisory holder7894 at the actual
`INSERT INTO administrative_effects`. The fixture trigger selects only A's
target-role effect, so it does not manufacture a B wait. B finishes during the
hold; the scoped wait query reports no B writer waiting behind A. Holders,
HTTP jobs, trigger removal and function removal finish before desired assertions.

In both negatives the selected A grant remains active, with all nine captured
fields unchanged: tenant, subject kind/id, boundary, actions, selector, status,
valid-from and expiry. This is not a full database-row equality claim. B's own
grant is revoked and B's epoch advances once. A's target grant is revoked and
A's epoch advances once after its successful request. Each retirement effect
is joined to its actual allowed TenantAdmin authorization record. The controlled
roles have no thread seats or pending invitations; `threads_removed` is zero.
Post-commit thread settlement and route-wide lifetime safety remain separately
owned by `.20.3`.

Actual focused attempt4 consumes101: **10 passed, exactly two desired failures,
zero ignored or filtered tests**, 47.70s runtime after a 1m08s build. All eight
existing tests and both new positive controls pass. The two failures are
`c_foreign_admin_queued_writer_first` (200 versus required403) and
`d_foreign_admin_earlier_action_first` (retirement failed to wait). The complete
output contains no compiler warning. Production is unchanged by this baseline.

## Root cause and relevant history

`authority/role_admin.rs::retire_role_in_one_transaction` retains only the
administered tenant's Exclusive guard. It passes the principal to
`authority::authorize_in_tx` without retaining the caller's enrollment/retirement
tenant or freshly checking global retirement. That evaluator checks actual
grant subject, action, tenant, boundary and ceilings; it does not impose role
liveness. Retirement revokes subject grants in the retiring tenant, so B's
retirement does not revoke the legitimate A grant. The early HTTP check reads
before the later target-guard wait. B's Exclusive writer therefore has no
conflicting guard with the A operation in this sample.

Relevant introductions were reviewed by scoped history: R0674
`bcc62abd4fe92bdd1f2a3dc920866c99b02ded8f` introduced the target-only retirement
writer; R0676 `8be2586937759d3be620671a4c7dcbba36d0155f` added the early HTTP
gate; R0677 `0720201972e0eecfbc96c62b97ec804e44143949` added quarantine and
post-commit settlement without caller coordination. This is a scoped relevant
audit, not a whole-history audit. Full local captures:
`target/peer_admin_role_history.log` and
`target/peer_admin_role_history_settlement.log`.

## Capture and replay custody

Master: `target/peer_admin_role_proof.json`. Attempt4 freezes **362 declared
inputs (361 originals plus the temporary module)**, including the tracked core
inputs, and preserves nine historical qualified producers. The declared bank
is not a complete transitive dependency claim. Full progress captures and
input comparisons precede interpretation; complete final captures match:

| Capture | Bytes | SHA-256 |
| --- | --- | --- |
| `target/peer_admin_role_attempt_4_command_saved.log` | 22904 | `558fc7dcc771ae5c9ed542acd6114e64c8169f7ef90b3805f1594a66a9b0e57d` |
| `target/peer_admin_role_attempt_4_outer_saved.log` | 23167 | `556902a923cd2facd6950a7fbd40a10707e52f2347021ec203127547443889c0` |
| `target/peer_admin_role_attempt_4_receipt_saved.json` | 348 | `f551c459f8fd9345a2ea046fb62098162c847ce2d4d23a1fc890a5cfbc61dcfb` |

Runner2901/PG2936/Cargo2967/test4391 and all observed children/groups are absent
after consumption. The compiler PID was not individually observed. Port50983
refuses61, no postmaster.pid remains, and the stopped workspace
`target/pg-tests/run-nwhkjgo_` is retained. The bounded optional test sample
consumes its child with -15 after timeout; no complete sample exists, so it
supports no causal interpretation. Its observed PID/group7610 is also absent.
The final lsof test probe returns1 with an empty log; it is not recorded as a
successful FD census. Native evidence:
`target/peer_admin_role_attempt_4_absence.json`.

Profiles prototypes1/2 consume130 before compilation finishes, with no runtime
control qualification. Attempt1's completed sample shows a macro-library-load
dyld/fcntl wait at the sampled instant; the whole delay cause remains P2 `.16`.
Attempt2's sample is interrupted/consumed143 without a complete sample; a
bounded readonly dtruss child refuses1 because sudo requires a password, with
no trace collected. Identical-source attempt3 consumes130; its complete final
260B command shows compilation finished in 8m39s and the test executable
launched, with no running-tests line or control output. It is not a compile-only
result and supplies no runtime test qualification. All observed PIDs/groups
are absent and ports49922/50062/50758 refuse61. Stopped workspaces
`target/pg-tests/run-ygsslwzl`, `target/pg-tests/run-3bmu4p_y` and
`target/pg-tests/run-0s1fx8ge` stay protected, together with their full banks,
raw captures and candidate patches. Each attempt's exact phase and diagnostic
limits are retained in `target/peer_admin_role_attempt_1_proof.json`,
`target/peer_admin_role_attempt_2_proof.json` and
`target/peer_admin_role_attempt_3_proof.json`. No permission-mode or whole-delay
cause is inferred. The profiles source was publicly reversed and all361 original
inputs restored before the focused retirement fixture was created.

The generated producer diff is now untracked. Recover its four original
controls from authored R0738 fixture source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_role_recipe.py target/FRESH-admin-role/role.patch
```

The recipe restores the original Exclusive holder and removes the two later
self-retirement/reason controls, preserving trusted TenantAdmin issuance and
all four original cases. Against R0736 retirement.rs, cold generation with the
archive absent reproduces all 24,086 raw/published bytes, SHA-256
`48bcbb4919861afde75c782b39ebdcd17289805bfe447dceb1ca0d1fbe369063`.
No blank context spaces are normalized. Six standalone Git operations verify
complete source populations and byte identities, including module deletion/
recreation. The ignored receipt records actual revisions, full fingerprints
and native mechanics. No patch blob or production mutation is used. This new
source-only result does not repeat Rust/PostgreSQL qualification; a fresh native
replay needs separately owned historical build/schema provisioning.

At original completion, public reverse restored all361 inputs exactly and
removed the temporary module after final raw capture/native absence proof.
The prior nine producers retained their own historical qualifications. Current
source-only instructions are in `docs/tasks/artifacts/peer-collab/README.md`.

Re-derive: published runner on the named base and producer. Falsify: live
privileged effect and fresh-retired refusal controls distinguish valid authority
from a stale or impossible premise; actual wait edges/during snapshots distinguish
ordered work from an unstarted request. Durability: immutable whole-file replay,
canonical record, task owner and promoted ordinary controls in the repair.
No whole-writer-family, thread-settlement or live-provider claim follows.

## Immediate repair ownership

P1 `.20.2` retains complete strongest sorted guards for the target and actual
caller identity/retirement scopes, freshly checks retirement after waits and
before admission, and keeps the coordination through the same writer commit.
Reuse the minimal current principal router where appropriate. Preserve target
privacy, reason/admission ordering, effect coupling, epoch/no-op semantics,
bounded scope/refusal behavior, typed rollback and uncertain commit; no guard
upgrade, automatic retry or authority widening. Promote the four matched
controls, run focused and warranted adjacent PG, strict server lint/library/fmt,
then book/live/canonical sync and a clean per-leaf commit. `.20.3` owns the
writer/caller census and settlement lifetime, including the existing source
comment's tenant-wide grant-revocation overstatement. Standing status and
G6/G7/G8 remain unchanged.
