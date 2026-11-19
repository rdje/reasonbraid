---
answers:
  - Which node administration branches are tested against foreign caller retirement?
  - Does possible-duplicate replay qualification invoke a provider?
  - Which target fixtures bound the node-administration retirement baseline?
---
# Node administration caller-retirement baseline

- **Type:** public baseline qualification + owned defects; no production repair
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.20.6.1`
- **Work unit:** `REASONBRAID-REPAIR-0747`
- **Date:** 2026-10-06
- **Named original:** `7297008504fc9897e5b01102c091e6d72c5a902d`
- **Custody:** `target/peer_node_admin_retirement_proof.json`

## Closed branch population

The original source census owns seven node-administration effect kinds, seven
writer entries and six HTTP routes. Both replay writers share one route:

| Effect kind | HTTP route | Original target guard |
| --- | --- | --- |
| node_enroll_token_issue | POST /v1/nodes/enroll-tokens | Shared |
| node_revoke | POST /v1/nodes/revoke | Exclusive |
| node_command_quarantine | POST /v1/nodes/quarantine | Shared |
| node_command_replay | POST /v1/nodes/replay, ordinary branch | Shared |
| node_command_replay_possible_duplicate | POST /v1/nodes/replay, explicit flag and reason | Shared |
| node_inbox_prune | POST /v1/nodes/inbox/prune | Shared |
| node_attempt_adjudicate | POST /v1/admin/nodes/ambiguous-attempts/adjudicate | Shared |

The shared inbox admission macro constructs the actual TenantAdmin request,
selects grant/parent authority and persists an admission on the same connection.
Those original target guards order target authority; they declare no distinct
acting-role principal scopes. The preliminary HTTP retirement read precedes
handler waits. The actual public controls below reproduce both lifetime gaps in every branch.

## Caller premise and matched orders

Both A and B are public Human/Role enrollments. Published trusted Rust grant
issuance gives B's actual role finite A TenantAdmin authority under A's actual
parent boundary and issuer. This establishes no untrusted HTTP grant issuance.
The selected A grant/parent are read independently from B's local role grant.
B retirement uses its public HTTP route and real B Human administrator.

Every branch has a live, fresh-retired, queued-retirement-first and earlier
admitted-action control. An owned target Exclusive holder blocks either original
writer mode; its returned backend and PostgreSQL blocker edge identify the wait.
A scoped effect trigger holds only A and the selected operation INSERT, then
observes B's retirement order. Independent committed before/during/after
snapshots cover caller retirement, grants, admissions, effects, epochs and exact
target state. Every HTTP task, holder and trigger is consumed before assertions.

## Target fixtures and precise limits

These are stored-target administration controls. They do not invoke a provider,
run a node journal or claim a real handshake reported their simulated state.
Ordinary enrollment/handshake/worker suites separately own those workflows.

- Token issuance begins with an absent node/token. The request uses a valid
  node identity, host claim and bounded TTL; issued-under receipt/nonce/host and
  token state are read back.
- Revocation has an A host/node and a real certificate minted through the
  public CA API. Only its revoked timestamp and A epoch may change.
- Inbox rows use the public channel enqueue API with an A node/thread scope.
  The enqueue fixture has NULL work-admission metadata and does not qualify runnable
  node dispatch. Quarantine changes only its quarantine fields. Plain replay reverses the
  explicit stored quarantine and advances the durable cursor/decision clock.
- Possible-duplicate replay has the exact simulated retry-requires-authorization
  quarantine, an original active reservation marked as an unknown outcome and
  a finite public ceiling. The HTTP request explicitly accepts the fixture's
  possible duplicate with a reason. A successful write must retain the original
  row exactly, buy a fresh bounded hold and carry its new reference and flag.
  It establishes no provider retry or billing outcome.
- Prune begins with an old acknowledged row and an equally old quarantined row.
  Its delivered-only count and retained quarantine/cursor are checked precisely.
- Adjudication begins with one open stored attempt. It records failed_known
  with its actual receipt/reason/time while remaining open for the node to apply;
  no node application or journal transition is inferred.

Unchanged domain families are compared byte-for-byte as JSON snapshots. Selected
A authority stays exact; only node revocation increments A's epoch. Public B
retirement independently revokes B's local grant and increments B's own epoch.
Admitted outcomes must bind the real response receipt to the selected A grant,
boundary, actor, TenantAdmin admission and the exact applied effect kind/target.

## Receipt wording correction

The book previously promised a receipt on every answer, or on every request
that reached admission. The source's preliminary retirement fence returns before
admission; canonical transaction/storage/unconfirmed-commit errors return
without that header. A confirmed admitted outcome carries its real receipt.
This correction changes documentation, not the baseline source or wire behavior.
R0745/R0746 pre-admission controls and canonical uncertainty checks preserve the
adjacent falsifiers; all seven node-specific fresh-retired controls also pass403 without a receipt here.

## Measured public outcomes and root cause

The unfiltered public PostgreSQL run2559 consumes101:74 tests,60 passed and
exactly14 desired race failures,0 warnings/ignored/filtered,88.92 seconds in the
harness. Independently counted named results agree with the summary. All46
original test names still pass, as do seven live and seven fresh-retired controls.
Each of the seven kinds in the closed population has the same measured pair:

| Order | Public and independently committed outcome |
| --- | --- |
| Live caller | A200, one allowed TenantAdmin admission and exact applied effect; B stays eligible. |
| Caller already retired before request | A403, no receipt/admission/effect/domain change or A epoch increment. |
| A queued behind its target guard; B retires first | Real B200 retirement/local-grant revocation/B epoch+1 is visible during the hold. A then200 with its real receipt, allowed A admission and exact applied effect. Desired403 assertion fails. |
| A admitted and held at its own effect INSERT | Real B200 finishes, local grant is revoked and B epoch+1 is visible while A's uncommitted target/admission/effect remain invisible. No B wait on A is observed; writer is finished. A then200/applies its exact effect. Desired B-wait assertion fails. |

These are14 distinct failing cases, two orders per kind. All28 structured
before/during/after readbacks were parsed from the complete saved raw and their
bounded fields independently inspected:21 applied outcomes bind response receipt,
actor derived from actual B role, selected A grant/parent/tenant, decision and
exact effect kind; seven fresh refusals precede admission. All unaffected domain
families and selected A authority stay exact. Only node revocation adds1 to A's
epoch. B's independently committed retirement is read directly in every race;
its completion is not inferred merely from an absent wait.

Queued readbacks additionally confirm every precise target transition: the new
token/nonce/issued-under, one certificate revocation at the admission clock,
quarantine fields only, replay quarantine/cursor/decision-clock changes,
duplicate replay's distinct fresh bounded reservation plus byte-exact original
unknown-outcome hold, delivered-only prune1 with quarantine retained, and the
operator verdict/receipt/clock while the attempt remains open. The stored fixture
limits above apply to every result.

The root is the same reviewed source mechanism in all seven branches. The
preliminary router retirement query runs before handler waits. Each original
writer declares only A's target guard (Shared in six entries, Exclusive for
revocation); neither its direct admission nor admit_or_return macro retains
B's principal lifetime or rechecks retirement after that wait. B retirement
coordinates its own Exclusive scopes; it does not revoke the independently
issued A grant. Fresh403/live positives falsify broader refusal claims. The
original source census remains17 kinds/15 writers/16 HTTP routes; this record
qualifies only its seven-kind node-admin subset, not other caller families.

## Source recovery and historical native custody

Recover the original combined experiment from authored program inputs:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_node_recipe.py target/FRESH-broad-node/baseline.patch
```

The R0748 token fixture retains shared setup/helpers and run logic. The original
combined dispatch, fixture budgets/setup, domain SQL and cross-family assertions
are preserved as readable hand-written source inputs in `admin_node_inputs.py`;
per-verb promotion narrowed or replaced that original structure. These are
program inputs, not measured outputs, an encoded patch or a generated snapshot.
The recipe restores original shared sites and enumerates seven verbs by four
orders. With the archive physically absent, all 40,715 source bytes and exact
42,615-byte raw/42,614-byte published diffs reproduce. All six standalone Git
operations pass with complete original/expanded source and module extent at
every state. The ignored receipt fingerprints the authored fixture and both
forms. This adds no Rust compilation, PostgreSQL or production qualification.
Fresh native replay requires separately owned historical build/schema setup.
Both prune consumers and adjudication now regenerate source and their exact
four-case projections without the archive. The broad generated patch is now
untracked/ignored. A final cold run with it permanently absent confirms the
exact original diff and all three complete projected modules. The original
measurements below remain historical.

Named original366 inputs and all13 historical producers were frozen before
temporary controls. Candidate v2 freezes367 explicit own source/build/test/
schema/runner inputs, including the temporary module. No complete transitive
compiler identity is claimed. Both banks and historical producers were reverified
before interpretation. Five actual reverse-check/reverse/apply-check/reapply/
reverse-check operations pass before launch; every original is exact during
reversal and every reapplied candidate matches its bank.

Raw v2 producer:42615 bytes, SHA256
261985f47543231808dc5f80aeea51c78a6b0541e2d2bd4db4878c2089e5d509,
historically retained as target/peer_node_admin_retirement_baseline_v2_raw.patch.
The regenerated published form is42614 bytes, SHA256
8913820bcd82f5e82d75adfd8b7d3fe639ca825796cd349813b99b9511f52ac4.
One blank context space alone is removed for archival whitespace; test payload
is unchanged. Six actual archived reverse-check/reverse/apply-check/reapply/
reverse-check/reverse operations0 reconstruct the exact candidate and restore
all366 original current inputs. The temporary module is absent and retained
Rust diff is empty. All13 earlier producers remain byte-exact; the new artifact
has its own pin and named-base replay instructions.

Complete676877B outer SHA256
ca1802b79e53b4241fd6a2ae5b92d3c6d27b005de5997f6016b2ff556f9aa4c3
and676530B command SHA256
0d73749dc0bece2cd2d4a40fa0fe63cd36803070f2d7139c6294cbd7f5343242
were saved/pinned before interpretation; the entire command is byte-exact in
the outer replay. Summaries, every failure section and bounded case readbacks
were inspected; no full debug-dump inspection claim is made.

Own running receipts, postgres9790/-D and observed ancestry bind
target/pg-tests/run-4jmuipby/62605 to native2559. Its own final receipt is
stopped/command_exit101. All12 observed IDs/ten groups are absent,62605 refuses
with61 and postmaster.pid is absent. The failed cluster is protected evidence.
Per-attempt native custody: target/peer_node_admin_retirement_v2_proof.json;
master source/raw/readback/mechanical custody:
target/peer_node_admin_retirement_proof.json. No required job was cancelled.

V1 is a separate compile-only failure, not a runtime baseline. Native48660
consumed101: one missing Arc import and five private-module path errors. Full
3997B outer/3650B command were pinned/read; own stopped receipt, ten observed
IDs/eight groups absent,61954 refused61 and postmaster.pid absent close v1.
Protect target/pg-tests/run-5cr683zr and its42033B producer/source bank. Public
root exports and explicit fixture dimensions fixed the controls, with no
production API visibility change. Fixture ceiling3 calls/6000 input/6000 output/
360 seconds covers original and expected fresh1/2000/2000/120 holds, matching
the reviewed named-original replay policy.

## Immediate owned repairs and final checks

All measured defects are P1 and scheduled immediately: token issue .20.6.2,
node revoke .20.6.3, quarantine .20.6.4.1, plain replay .20.6.4.2, possible-
duplicate replay .20.6.4.3, prune .20.6.4.4 and adjudication .20.6.4.5. Each
must promote only its own archived controls, retain complete caller coordination
and fresh liveness, preserve its declared target mode/one operation budget and
existing domain/refusal/receipt/epoch contracts, and qualify adjacent ordinary
suites plus strict lint/library/fmt/book/live sync before its separate commit.
No production repair, provider/billing/journal guarantee or all-caller guarantee
is claimed here.

Final original-source fmt0, book/pages0, renderer688 headings/zero missing
anchors, links/runway/diff0 qualify the documentary leaf. Complete logs are
pinned/read in the master. Staged docpaths/acceptance/hooks and native handoff
bind the per-leaf commit. Permanent5279B live-status snapshot and G6/G7/G8 stay unchanged. Final
check results are recorded in the owning leaf before commit; next .20.6.2 can
activate only from that clean committed state.
