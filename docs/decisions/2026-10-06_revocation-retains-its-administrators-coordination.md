---
answers:
  - How does grant or boundary revocation retain a foreign administrator's lifetime?
  - Which guard modes does self-revocation acquire?
  - Which revocation refusals carry an authorization receipt?
  - Does routing add another complete transaction deadline or weaken Human ordering?
---
# Revocation retains its administrator's coordination

- **Type:** bounded implementation and native qualification
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.20.5.2`
- **Work unit:** `REASONBRAID-REPAIR-0745`
- **Date:** 2026-10-06
- **Original source:** `6c69d09775de7cbb6224a1e96d4e1a2c84a09d12`
- **Original qualified defect:** `docs/decisions/2026-10-06_revocation-and-breakers-need-their-foreign-administrators-lifetime.md`

## Restricted writer integration

R0744 qualifies two race orders for each public revocation branch: a queued
request applies after its B caller retires, and an admitted A action does not
hold B retirement while its final effect INSERT waits. The preliminary router
correctly refuses fresh-retired requests, but its read precedes handler waits.
R0745 integrates the already qualified R0738 principal-routing pattern into the
one grant/boundary revocation writer. Breaker integration remains separate.

A Role caller first discovers only identity/retirement tenant IDs under target
Shared, without evaluating foreign policy. The final context acquires complete
sorted scopes: target Exclusive, each other principal scope Shared. Duplicates
retain the target's strongest mode. Human callers keep the original direct
Exclusive context, with no Shared discovery stage. At most three scopes are
discovered, within the canonical eight-scope bound.

Under retained final guards, the writer rereads the route, rejects changed
enrollment or an uncovered scope, checks actual role retirement, then samples
current database time and admits through the existing strict grant/parent
selection. It keeps those guards through target locking, mutation, epoch, token
voiding, final effect and commit. No guard upgrade, automatic retry, additional
grant or authority inference is introduced. Both contexts spend one budget of
15 seconds; remaining lock/statement limits stay within 5/10 seconds and the
remaining total, including pool acquisition and commit acknowledgements.

## Refusal, receipt and compatibility

Private `RevocationError` carries retired principal, changed routing or the
original canonical transaction error. The first two abort before admission:
403 unauthorized or 409 invalid_transition, with no invented authorization
receipt or effect. The API uses its existing retired-principal response.
Storage/deadline and unconfirmed commit errors retain their original mapping;
a failed commit acknowledgement is not a rollback claim or retry permission.

Committed ordinary outcomes remain unchanged: authority denial records its
actual admission; reason validation follows eligible admission; missing/foreign
targets share 404 with a refused effect; repeat revocation returns 409/no-op with
no extra epoch; applied revocation writes status/revoked_at once, advances one
epoch, voids only affected enrollment tokens and couples the applied evidence.
No public trusted Rust authority service or effect schema changes.

## Matched ordinary controls

The eight grant/boundary controls are promoted from the immutable R0744 producer
into `crates/reasonbraid-server/tests/support/admin_revocation_retirement.rs`.
The original four-verb patch remains exact; breaker controls remain archived
and separately owned by .20.5.3. Queued/fresh assertions additionally require
absence of any provisional admission and receipt. An explicit backend returned
by the canonical target holder replaces discovery by fixture-wide idle-transaction
inventory. Both race orders keep actual blocker/effect wait observations and
independently committed during/after snapshots. HTTP tasks, holders and scoped
triggers are consumed before assertions.

All ten new controls and all 26 existing administrative-effect controls pass:

- Live grant/boundary actions return 200 with real linked admissions/effects.
- Fresh and queued retired callers return 403 without receipts, admissions,
  effects, target changes or A epoch increments. Public B retirement commits 200;
  the selected A source remains unchanged during that retirement.
- Earlier actions wait at their actual effect INSERT. B retirement has an actual
  Exclusive guard wait blocked by that action, remains unfinished and invisible
  in the committed during snapshot, then finishes after A is released and commits.
  A returns 200 with its linked applied effect and one epoch increment.
- Same-tenant self-revocation waits at the final `FOR NO KEY UPDATE` behind the
  held Shared guard, then revokes its selected admin grant with one real admission,
  applied effect and epoch increment. Coincident scopes keep the strongest mode.
- Blank, 1025-byte and control-character reasons each return 400 invalid_command
  with their actual allowed admission and no effect or protected-state change.

Existing controls cover target privacy, source expiry/revocation, denial,
malformed evidence, rollback, no-op/epoch and breaker behavior. The writer body
from its post-guard time sample through admission/reason/target/status/epoch/token/
effect and function end is byte-exact against the original bank. This preserves
token-voiding source; no additional token-specific runtime qualification follows.
These matches qualify the measured revocation races; they do not qualify every
administrative family or every possible routing mutation.

## Required verification and custody

Actual native PostgreSQL session10869 consumes 0: 168 passed, zero failures,
ignored or filtered tests. Named suites independently sum to 168:
administrative_effects36, retirement34, authority22, authority_transaction16,
command_api46, command_ordering7 and mcp_write7. Strict server all-target lint
session11260 consumes 0 with `-D warnings`; full 237-byte raw is retained
(45m30s includes build-lock waits). Library session30460 consumes 0: 293 passed,
zero failures, four unchanged default ignores and no filters; full 24666-byte,
306-line raw is read after pinning, with 45.39s actual test runtime. Formatting
passes at the same frozen Rust source. Generic transaction controls also qualify
commit uncertainty and deferred failure; no new revocation-specific lost-ack
fault-injection claim is made.

`target/peer_admin_revocation_repair_proof.json` retains 364 original and 365
revised source/build/test/schema/runner inputs, with 13 immutable historical
producers. Every original bank pin, current/revised bank pin and producer matches
before final interpretation. These are explicit own input custody, not complete
transitive compiler/toolchain identity. Full 263403-byte outer raw and all seven
complete command logs are retained. The six copied closed command logs exactly
match their segments in the complete outer replay; the final 835-byte MCP raw
is recovered from that same exact runner replay. Administrative-effect raw is
127868 bytes; retirement raw is 122116 bytes. Bounded case readbacks and all
summaries are inspected; no full reading of every debug dump is claimed.

Saved running receipts bind the actual `target/pg-tests/run-gh6rcm3k` workspace,
postgres17371, exact `-D` argv, ancestry and port55596. The successful runner
removes its final receipt/cluster by contract: no retained stopped receipt is
claimed. All 55 observed owned PIDs and 15 groups are absent; port55596 refuses
61, postmaster.pid and workspace are absent. Actual exits, the runner's reaping
contract and final handoff check close the jobs; this is not a complete sampled
PID-population claim. The existing P2 .16 retains native/compiler delay work,
without a whole-cause claim or cancellation of required checks.

Book/live/canonical/task records agree. The permanent 5279-byte status section
remains exact; G6/G7/G8 are unchanged. Next: .20.5.3 breaker repair after this
clean per-leaf commit. All historical producers and failed baselines remain exact.

## Routine lossless changelog containment

The initial final-doc runway check consumes1:868B headroom is below1385B p90.
Public plan/apply consume0, continuing rotation77:16 records retired,100 kept;
no cap or mechanism change. Complete95132B dirty input is frozen before mutation,
SHA256 `8d4d8d8476a47423bd3beadeeb55257eeee16f681ec4aa2e872a3c3e4e835c49`.
The retained80334B prefix plus14798B suffix from named predecessor
`6c69d09775de7cbb6224a1e96d4e1a2c84a09d12:CHANGELOG.md` reconstructs every
original byte. Independent Git show/cat-file agree for predecessor blob
`3bf7705e59e4677f5439e11cf5232b11351e0f39`; all16 retired headings are in it.
Truncation and omission falsifiers differ. Immediate81861B output is captured;
the retained payload stays exact. The existing public footer owns the changelog
transition, with this record/work tree holding additional custody details.
Full evidence: `target/peer_admin_revocation_repair_proof.json` / changelog_rotation.
