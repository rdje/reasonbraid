---
answers:
  - Can a foreign role administrator revoke authority after its own retirement?
  - Do breaker arm and reset retain the acting role's retirement coordination?
  - How is caller retirement distinguished from revocation of the selected grant?
  - How can the original four-verb retirement baseline be reproduced?
---
# Revocation and breakers need their foreign administrator's lifetime

- **Type:** qualified bounded historical baseline; subsequent R0745/R0746 repairs qualified below
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.20.5.1`
- **Work unit:** `REASONBRAID-REPAIR-0744`
- **Date:** 2026-10-06
- **Original source:** `fcd25ebfae8a3a591bdcc1bad47fde5fd9d01eb0`
- **Requirements:** ROADMAP4.1–4.5/8.1/10.5/10.7 and the canonical tenant-authority transaction order.

## Named population and source contract

The population is four administrative effect kinds and two writer entries:
`grant_revoke`/`boundary_revoke` in `authority/revocation.rs`, and
`breaker_arm`/`breaker_reset` in `authority/breaker.rs`. Their public routes
first apply the preliminary `refuse_retired_principal` router gate, resolve the
supplied principal in the handler, then invoke those writers. Each writer declares
only the target tenant Exclusive guard, samples database time after acquisition,
and admits through `authorize_in_tx` before protected mutation/evidence. The
shared evaluator selects the grant and its actual parent under that target.
This is source evidence about those named entries, not a census or safety claim
for the wider command population. R0739 owns the closed17-kind source inventory.

A current grant selecting A and the caller's own role lifetime in B are separate
facts. B retirement revokes grants in B; a trusted grant issued in A to that
role remains in A. A target guard orders A authority changes, and does not itself
order B retirement. The producer tests the two actual public race orders rather
than treating a surviving grant as proof of a live principal.

## Public premise and independent observations

Every control enrolls Human-owned A and B, and a real role in each, through HTTP.
The published trusted Rust `create_grant` service gives B's role finite,
nondelegable TenantAdmin authority under A's actual permitted active enrollment
boundary. Exact grant/parent windows, subject, tenant, action and selector are
retained before requests. This is not untrusted HTTP grant issuance.

Each verb has four controls: live caller, retirement committed before a fresh
request, request queued at A's target guard while B retires, and admitted A action
held at its final effect INSERT while B tries to retire. Queue controls observe
`pg_blocking_pids` against the actual Shared holder. Earlier-action controls use
an advisory trigger limited to A and that operation kind, so it cannot hold B's
role-retirement evidence. All holders/triggers and spawned HTTP tasks are consumed
before assertions. Separate pool readbacks observe only committed target rows,
source grant/parent, B retirement/local grant, epochs and the controlled actor's
admission/effect records. Transaction timestamps are not commit clocks.

Grant revocation targets A's local role grant. Boundary revocation deliberately
targets A's selected parent, which stays active until A commits: its subsequent
revocation is the requested domain effect, not the cause of B retirement.
Breaker reset uses the existing HTTP arm plus raw trip fixture; its setup effect
is authored by A's Human and excluded from the controlled B role-actor rows.

## Native result

Actual native exit101:34 pass/exactly eight desired failures,0 warnings,
ignored or filtered controls. All26 old controls and four live/four fresh-retired
controls pass. Compile15m15s and runtime56.65s finish; no timeout is interpreted
as a desired policy failure. Fresh public requests are refused403 without a
receipt by the preliminary router fence. This positive case disproves any claim
that freshly retired HTTP callers are unconditionally admitted by these routes.

| Verb | Caller retirement first while A is queued | Admitted A action first at effect INSERT |
| --- | --- | --- |
| Grant revoke | B retires200; A later200, active grant becomes revoked, one allowed admission/applied effect and one A epoch increment. | B retirement finishes200 while A's final effect INSERT is held; A later200 with the same mutation/evidence/epoch. |
| Boundary revoke | B retires200; A later200, active parent becomes revoked, one allowed admission/applied effect and one A epoch increment. | B retirement finishes200 while A's final effect INSERT is held; A later200 with the same mutation/evidence/epoch. |
| Breaker arm | B retires200; A later200, threshold calls17 is armed, one allowed admission/applied effect, no A epoch increment. | B retirement finishes200 while A's final effect INSERT is held; A later200 with that armed threshold/evidence. |
| Breaker reset | B retires200; A later200, trip is cleared, one allowed admission/applied effect, no A epoch increment. | B retirement finishes200 while A's final effect INSERT is held; A later200 with the cleared trip/evidence. |

Queue controls observe the actual target guard wait before B retires. Earlier
controls observe the exact A effect INSERT wait; `writer_wait` is absent and the
B request is finished, with its retirement already visible in the during snapshot.
A's independent target read remains unchanged while that transaction is held.
After release, its successful result retains a real receipt and linked applied
effect. The actual assertion failures are four200-vs403 queued refusals and four
missing B-retirement guard waits, not fixture or unrelated ordinary failures.
The selected A source stays unchanged during B retirement; B's own role grant
is revoked and B's epoch advances once. Every held resource is released before
these assertions.

The generated diff is untracked. Regenerate the original experiment:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_revoke_breaker_recipe.py target/FRESH-revoke-breaker/baseline.patch
```

The two authored R0745/R0746 fixtures at R0746 retain shared setup, requests,
readbacks and the sixteen original cases. The recipe recombines both families,
restores the original weaker refusal assertion and retains the replaced original
holder-discovery statements as readable source in `admin_revoke_breaker_inputs.py`.
Those statements are authored inputs, not an encoded patch or measured output.
It registers the original module against the exact R0743 suite. Cold generation
with the archive absent reproduces every 23,594 raw/published byte, SHA256
`ed73a06551aba01a9b395efe575d26ca053df86ad9ac8d4cc22ca171da787202`,
without context normalization. All six standalone Git operations pass with whole
source/extent identities, including module deletion and recreation. The ignored
receipt fingerprints both authored fixtures. This is source/mechanical recovery;
no new Rust compilation, PostgreSQL or current production qualification follows.
Fresh native replay requires separately owned historical build/schema setup.

## Root cause, impact and repair ownership

The preliminary router check explains the passing fresh-retired controls. It
performs a pooled retirement read before handler waits, without retaining writer
coordination. Both named writer entries then hold only A, and the guarded
admission selects surviving A authority without a fresh B retirement predicate.
Consequently a prechecked queued request can acquire and act after B retires;
an admitted A transaction cannot hold B retirement until its effect commits.
The surviving source is not evidence that its principal still exists as eligible.

P1 `.20.5.2` immediately owns grant/boundary repair after this clean baseline
commit; `.20.5.3` follows for both breaker branches. Preserve target binding,
reason/threshold/privacy/no-op/epoch/effect and unconfirmed-commit contracts,
while retaining complete principal scopes and fresh eligibility through the
local transaction. Ordinary commands and other administrative families keep
their own qualification owners. This baseline makes no production repair claim.

## Custody and scope

`target/peer_admin_revoke_breaker_proof.json` freezes364 original and365 producer
inputs,12 prior immutable producers and the published patch before native launch.
These enumerate own source/build/test/schema/runner inputs, not complete transitive
compiler/toolchain identity. Five actual reverse-check/reverse/apply-check/reapply/
reverse-check operations pass; all364 originals are exact during reversal.
The native runner is bound by exact ancestry and its explicit owned receipt,
never by choosing the newest PostgreSQL directory. Full185373B outer/185026B command raw is pinned before final interpretation.
Actual native101 is consumed; stopped receipt matches the owned run-gmqc9lr1
cluster, postgres35412/-D argv and ancestry. Ten observed owned PIDs/eight groups
are absent, port53780 refuses61 and postmaster.pid is absent. The stopped failure
cluster is retained as evidence. Actual reverse-check/reverse0 restores every
original364 input; the temporary support module is absent. No Rust/script change
or fresh strict/library result is retained. Committed named sources and the exact
producer make the result reproducible from a fresh checkout.
No production repair is part of this baseline. Conditional immediate P1 repair
owners remain .20.5.2 for revocation and .20.5.3 for breakers.

## Current documentation alignment

This leaf also corrects ROADMAP4.5's stale pending-implementation label to the
completed R0743 restricted cleanup qualification. Policy and roadmap scope do
not change. R0741 history and every immutable producer remain unchanged.

## Subsequent revocation repair — R0745

The named original source, immutable producer and all eight historical failures
above remain unchanged. R0745/.20.5.2 now qualifies the two revocation branches:
minimal principal routing, complete target Exclusive/principal Shared guards,
fresh binding/retirement before admission and one operation budget. Queued
retirement-first returns403 without receipt/admission/effect; an earlier admitted
action holds actual B retirement until A commits. Strongest same-tenant source
revocation and invalid-reason audit also pass. Ten new/36 administrative-effect
controls and all168 required PG tests pass, strict lint0/library293+4 qualify,
full source/raw/native closure is retained. Breaker branches retain their measured
gaps and immediate P1 .20.5.3; other families are not inferred. Complete current
contract and limits:
`docs/decisions/2026-10-06_revocation-retains-its-administrators-coordination.md`.

## Subsequent breaker qualification — R0746

R0746/.20.5.3 qualifies complete principal coordination and fresh eligibility
for breaker arm/reset. All eight archived breaker controls pass as ordinary
coverage, with same-tenant Exclusive waits and threshold/idle-reset audits:
ten new/46 administrative-effect controls, 192 focused PostgreSQL tests,
strict lint0/library293+four unchanged ignores. Original threshold/reset/no-op/
effect/epoch contracts remain; queued retired callers receive403 without an
invented receipt and earlier admitted actions hold actual B retirement until
commit. Original R0744 source, failed observations and23594B producer remain
historical and byte-exact. Other families retain their separate qualification
owners; next is node administration .20.6.1. Current contract and custody:
`docs/decisions/2026-10-06_breaker-administration-retains-its-callers-coordination.md`.
