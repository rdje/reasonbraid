---
answers:
  - Which administrative writers are qualified against a foreign caller's retirement?
  - Does the role-retirement repair qualify its later thread settlement?
  - Where are the remaining administrative principal-lifetime qualifications owned?
---
# The administrative writer retirement census

- Date: 2026-10-06.
- Work unit: REASONBRAID-REPAIR-0739.
- Owner: `PEER-COLLAB.4.3.2.2.2.3.20.3`.
- Base: `3ebf32f4af8aa2b4e43b58dfe10e3e2001534e31` (qualified R0738).
- Status: qualified bounded source census and comment corrections; sibling runtime contracts and the reproduced classifier defect retain separate P1 owners.
- Requirements: ROADMAP4.1–4.5/8.1/10.5/10.7 and canonical tenant-authority transaction order.

## Population and method

The population is the closed `AdministrativeOperation` vocabulary in
`crates/reasonbraid-core/src/authority/effect.rs`, its direct constructors in
own authority modules, and the own registered HTTP routes reaching those writer
entry points. It contains17 effect kinds,15 writer entry points and16 distinct
HTTP routes. Plain and possible-duplicate replay share one route; grant/boundary
revocation and breaker arm/reset each share one writer. These are three different
counts, not interchangeable definitions of an administrative operation.

The independent declaration/constructor sets agree for all17 variants. Actual
API-local lexical route closure maps all15 named writer functions to their
registered callers. The existing public route census returns140 registered
routes across all gates; that wider count is not the17-kind population.
The generated mixed census report has been retired from Git. Re-derive its
complete operation, source/writer and route/writer populations from authored
sources with:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_writer_populations.py target/FRESH-admin-populations/populations.json
```

The recipe resolves the unique REASONBRAID-REPAIR-0738 source revision, reads
its closed operation vocabulary and public transaction writers, and uses the
existing API-local parser for potential caller reach. The generated result
preserves the measured populations and route/writer pairs. The authored guard,
qualification and ownership judgements remain in this canonical record's table
and settlement/exclusion sections; they are not inferred by the recipe. The
old report's mixed editorial JSON encoding is not re-exported. This is source
reconstruction, with no new historical native execution or runtime qualification.
External service calls are matched by terminal name, not Rust callable binding;
operation-to-writer dataflow is not established by these separate populations.

Re-derive the existing instruments at the named base:

```bash
python3 -B scripts/census_authority_paths.py 3ebf32f4af8aa2b4e43b58dfe10e3e2001534e31
python3 -B scripts/census_admission_paths.py 3ebf32f4af8aa2b4e43b58dfe10e3e2001534e31 --json
rg -n 'AdministrativeOperation::|transact\(|transact_with|GuardMode::|principal_route|role_retired' crates/reasonbraid-server/src/authority
```

The named-call instrument's actual baseline reads155 tracked own Rust source
files/3822147 bytes, corpus SHA256
`974b6e5de363da9a2f670dd2c35100218a6bfbdff9e2e7b8799f8d0616e3049f`,
and reports32 direct named-call locations. Its fixed name list is a bounded
supplement; it does not define the administrative population. The route tool
follows API-local functions/declared children and retains namespaces. Neither
is an AST pass, neither sees arbitrary runtime SQL/dynamic dispatch, and gate
reachability does not establish that a gate is correct. Additionally, an actual
comment-induced defect below invalidates some gate labels: this inventory
uses route/handler rows and independently reviewed writer calls, without
using those labels as authorization evidence. The sources establishing
actual guard/admission/effect ordering are reviewed separately.

## Qualification and concrete ownership

| Family | Effect kinds | Writer entries | Source guard declaration | Foreign-caller qualification / owner |
| --- | ---: | ---: | --- | --- |
| Grant/boundary revoke | 2 | 1 | Target Exclusive. | Source-only caller-coordination gap; `.20.5.1` public baseline, `.20.5.2` bounded repair if confirmed. |
| Breaker arm/reset | 2 | 1 | Target Exclusive. | Source-only gap; `.20.5.1` public baseline, `.20.5.3` repair if confirmed. |
| Node administration | 7 | 7 | Node revoke uses target Exclusive; token issue, replay, quarantine, prune and adjudication use target Shared. | Source-only gap; `.20.6.1` baseline, token `.20.6.2`, revoke `.20.6.3`, individual inbox/attempt lanes under `.20.6.4`. |
| Profile attest/card import | 2 | 2 | Attest target Shared; import target Exclusive and parseable card-origin Shared, strongest merged. | Source-only gap; `.20.7.1` baseline, attest `.20.7.2`, import `.20.7.3`. |
| Federation propose/accept/revoke | 3 | 3 | Target Exclusive. | Source-only gap; `.20.8.1` baseline, bounded verb repairs under `.20.8.2`. Counterpart clock remains separate `.11`. |
| Role retire | 1 | 1 | Target Exclusive plus complete caller identity/retirement Shared scopes, strongest merged; Human direct Exclusive. | Administrative commit qualified by R0738 `.20.2`; later settlement separately `.20.4`. |
| Total | 17 | 15 | Counts derive from the closed snapshot. | One administrative writer qualified; sibling public effects are not inferred. |

The14 sibling writer entry points do not route the acting principal or perform
R0738's fresh caller-retirement predicate. Their existing target guards still
order target authority changes. Card-origin coordination is not a substitute
for principal coordination: the acting principal may belong to a third tenant.
Coincident scopes can provide some ordering, so the census does not declare
every invocation unsafe. It identifies the missing general foreign-caller
contract from source, without claiming a public post-retirement effect in each
sibling. Shared node-inbox macro and federation admission helper are included
in this review; a helper name alone does not supply liveness.

Each pending P1 lane must first qualify actual trusted foreign issuer/boundary
premises, live/fresh/queued/earlier controls and actual PostgreSQL wait edges,
then compare committed admissions/effects/domain rows/epochs. Preserve exact
falsifiers if a public premise fails. Only a demonstrated defect authorizes its
minimal bounded repair; no speculative family-wide production rewrite lands
in this census. Ordinary controls and per-leaf commits follow each repair.

## Separate post-commit settlement lifetime

`api.rs::retire_role` waits for the administrative transaction to commit, then
calls `settle_retired_threads` for Retired and AlreadyRetired results. The latter
queries open threads with invited/accepted target roles and invokes
`run_thread_command` with TenantAdmin, the original administrator as author,
and a stable `retire:{role}:{thread}` key. Each removal is a new transaction.

`run_thread_command` retains target Shared, claims the idempotency key, then
admits on the same connection. It does not carry R0738's complete acting-principal
guards/fresh retirement check. Fresh per-thread writes and successful same-key
historical replays are distinct: a replay returns its stored result rather than
reapplying a new effect. This census asserts no new post-retirement removal.
The foreign controls in R0737/R0738 have no invitations or seats, so their
threads_removed0 qualifies none of this later lifetime. The existing normal
settlement control explicitly enrolls a Human administrator, creates one invited
and one accepted seat, and asserts two removals and corresponding events. Its
actual R0738 pass qualifies that local Human premise; it is not a foreign/self
Role-administrator settlement control.

`.20.4.1` now owns the immutable public foreign-seat/invitation baseline and
commit/settlement gap, with `.20.4.2` owning a bounded demonstrated repair.
The same-tenant self-admin case is also source-only and owned by .20.4.1:
retirement revokes its own selected admin grant, while later removals re-admit
that caller. R0738 self-retirement has no threads, so it does not qualify
settlement after that authority loss. Actual seats/invitations and omitted
removals must be tested before any repair or product guarantee.

A later settlement error cannot roll back the already committed retirement;
qualification must inspect both phases instead of reading an HTTP failure as
nothing changed. Source also returns a settlement error through `?` before
constructing the normal receipt-bearing HTTP response; a committed retirement
alone does not guarantee a receipt on every later HTTP error. This exact
header/commit boundary belongs to .20.4.1, without a new runtime claim. `.20.9` owns the other direct command callers before broader
command-path claims. The census itself does not change settlement behavior.

## Exclusions and neighboring owners

This closed effect vocabulary is not every privileged write. It excludes
bootstrap/trusted issuance, ordinary/delegated thread commands and synthetic
node transitions, message/recruitment/profile self-writes, tenant-admin-subsumed
governance policy/publication/deployment verbs, site-global authority writers,
and administrative reads/inspections. An admission audit from a GET does not
make it one of these administrative effect kinds. Site authority is its own
public contract; no inference about its correctness comes from tenant grants.

The adjacent direct command/non-effect authority census is `.20.9`. Existing
self-profile `.15`, MCP proposal identity `.17`, hidden-target `.10`, federation
counterpart time `.11` and legacy call-open `.14.5` retain their concrete owners.
This record does not claim those excluded populations were exhaustively inspected
or safe, and does not extend the source-only census into a runtime guarantee.
No submodule implementation is inspected and no submodule pin changes.

## Scoped source-comment corrections

Role retirement now describes revocation of grants in the administered tenant
and tenant-bound certificates, complete caller guards, and no-op protected
retirement state/epoch distinct from the committed admission/effect. The HTTP
comment describes receipts for committed result variants, with none fabricated
for pre-admission refusal/transaction failure, and the separate later settlement.

The metrics-admission comment's earlier only-two-producers premise is false:
R0737 publicly qualified trusted finite TenantAdmin issuance to a real foreign
role. The comment now states that foreign authority alone does not pass the
intentional own-tenant metrics gate. That gate and its process-wide counters
remain unchanged; no new metrics runtime qualification is claimed.
The deployment book carried the same false all-principals-own-tenant premise;
it now records legitimate foreign issuance and the unchanged intentional gate.
Its audit claim is scoped to ordinary own-tenant admissions, since preliminary
identity/retirement/tenant refusals can precede that gate. This corrects current
product documentation without adding a new foreign-metrics runtime result.

All nonblank non-whole-line-comment source bytes in the two edited Rust files
match their pre-edit snapshots. No executable behavior changes in this slice.

## Evidence custody and verification

Master: `target/peer_admin_family_proof.json`. The source census freezes22
explicit own source/tool inputs in `target/peer_admin_family_source_bank`;
this is not the complete155-file named-call corpus bank. The full corpus is
bound to the named reachable base and its fingerprint. Existing raw instrument
outputs are saved/pinned before interpretation. Independent17-variant set
comparison and direct writer/route mapping are retained in the master.

The final comment source freezes362 scoped compiler inputs separately in
`target/peer_admin_family_verification_source_bank_2`; ten historical producers
remain exact. Final-source strict all-target server lint, library verification
and formatting pass. Book/pages/links/docpaths and ledger runway pass. No new PG runtime result,
all-writer safety, whole compiler-delay cause or G6/G7/G8 promotion is asserted.
The entire permanent LIVE_STATUS section remains unchanged.

## Routine changelog rotation

The initial public runway check consumes1 as intended:771B headroom below
derived p90 1164B. A capture helper incorrectly labeled that result0, corrected
to actual1 before signoff; full diagnostic is retained and no passing claim
uses it. Public plan/apply consume0, continuing the seventy-sixth rotation:
16 records retired/109 kept,83955B immediate output. The complete95229B dirty
input is frozen before mutation, SHA256
`d52aa6ea79d1b7639564a5ae8f96813a90c26df1769ed2322fb75b46f7018501`.
The retained82432B prefix plus exact12797B suffix from named predecessor
`3ebf32f4af8aa2b4e43b58dfe10e3e2001534e31:CHANGELOG.md` reconstructs
every original byte. Git show/cat-file agree for blob
`0d9effc564f99a5ebadc7b9ef8a3d047b10442be`; predecessor93993B SHA256
`ab8041167cb4152034d7178bbafcfb8b4a80da06b33051e469f0966b0f593b8d`.
Immediate output SHA256
`043c6747ebdebb6ef3a4aa2df82fbf5a996b10c770accf1034b48490752b7aad`
is a transition capture, not the final live size after later notes.
Full record: `target/peer_admin_family_changelog_rotation_verified.json`.
The subsequent public runway check consumes0. No cap/runway policy is relaxed.

The whole permanent LIVE_STATUS5279B section and16 raw table rows remain
byte-exact at SHA256
`c5580beda67ebcc98ab3a7a8881d411afa03447099a5378aa620a94b954dd9ae`.
Book/pages/links/docpaths consume0. Final-source strict/library qualification
is recorded below; the initial-source lint pass is historical evidence only.

## Verified route-census label defect and repair owner

The actual baseline JSON labels metrics and backups as pool tenant-admin
inspection. Their shared admit_own_tenant_admin calls ordinary authorize_guarded;
its comment explicitly says the frozen-boundary inspection exception is unused.
The classifier searches raw reached body text for GATES needles, including
comments. A minimal actual control with identical resolve_principal and
authorize_guarded calls changes from pool authorize to pool tenant-admin
inspection solely when that negative comment is present. This reproduces the
wrong stronger label; it is not a repaired classifier qualification. Existing
seven self-controls pass without covering that case. Full raw witness:
`target/peer_admin_family_census_comment_reproduction.log`, pinned in the master.

P1 `.20.10.1` owns original red controls, bounded call-based classification,
mention/namespace siblings, ordinary script/self-controls and re-derivation of
affected maintained claims. It is next before wider classifier use. The17-kind
declaration/constructor sets and reviewed15-writer/16-route mapping remain
bounded evidence; no gate-label safety or actual sibling effect is inferred.

## Scoped comment completion and final-source requalification

Initial-source strict all-target server lint consumes0 in27m05; complete183B
raw is pinned before interpretation and all28 observed PIDs/one group close.
The later middleware comment still overstated revocation of foreign grants
and router coverage. Owned before editing, that related source correction
makes the initial library check stale. Its verified native group88903 receives
SIGINT and the actual tool consumes130 at compilation, with109B full raw and
no runtime result. Observed native library PIDs/groups are absent before edits.
Exact prior-source custody: `target/peer_admin_family_attempt_1_proof.json`.
No elapsed-time or whole compiler-delay cause is the stopping rationale.

Final comments scope the control-router preliminary principal fence, foreign
grants that remain active, normal retirement receipts versus later settlement
errors, and irreversible seat removal without a blanket settlement guarantee.
All nonblank noncomment source bytes still match the original two files. Final
attempt2 freezes362 inputs in the fresh bank_2 with ten producers unchanged;
fmt --check consumes0. Final-source strict48536 consumes0 in10m11, complete
183B raw pinned before interpretation; all observed native PIDs/groups are absent.
Library80647 consumes0:293 passed/0 failed/four unchanged default ignores/
0 filtered,45.30s; compilation completed in21m22. Full24612B raw SHA256
`6b69c9715107e20d9f4fa26f1e4f2594d907773a513b3d25e483ebba57b83b62`
is retained at `target/peer_admin_family_library_2_saved.log`. Frozen362
inputs/ten producers remain exact; all observed library PIDs/groups are absent.
No initial-source lint pass is reused as final-source qualification.


## Ancillary diagnostic closure

The read-only sampler57722 captured one second of compiler89336 and continued
processing symbols. It is not an acceptance instrument for the source census.
After the required library result consumed0, the exact sampler group74710 was
verified from full native argv before SIGINT and, when still present, SIGTERM.
Actual tool exit143 is consumed; both observed sampler PIDs74710/74735 and the
whole observed group are absent. Full driver and stop/native records remain in
`target/peer_admin_family_library_2_sample_driver.log`,
`target/peer_admin_family_library_2_sample_stop.json` and
`target/peer_admin_family_library_2_sample_absence.json`, pinned in the master.
No processed-symbol report, successful diagnostic result or whole compiler-delay
cause is claimed; existing P2 .16 retains that investigation. No compiler or
test process was signalled. A dependent capture read the absent report before
sampler completion (actual1/FileNotFoundError); its correction is retained in
the master and no interpretation used that failed read.

Final-source Rust changes remain comments only. R0738 PG309 is historical
qualification of that executable source, not a fresh R0739 runtime result.
The17-kind/15-writer/16-route source census is complete within its declared
population; the unresolved comment-sensitive classifier is .20.10.1 next,
then .20.4.1 qualifies foreign and self-administrator settlement.

## Subsequent classifier qualification (R0740)

The defect above is repaired by `.20.10.1`/R0740. Comments, literals and
following items no longer supply gate credits or API-local graph edges. On
named305dbb50 source, route keys140 and declared mutations73 remain; four read
labels and20 other closure counts change. The original32-control red producer
and its replay are preserved; final36 ordinary/18 admission/17 token controls
pass. The frozen R0739 snapshot and its recorded defect remain historical;
its17-kind/15-writer/16-route inventory is unchanged. No new sibling/settlement
runtime qualification follows. Method, full row census and limits:
`docs/decisions/2026-10-06_route-gate-labels-require-call-tokens.md`.

## Settlement qualification follow-up — 2026-10-06

R0741 qualifies actual post-commit foreign/self-administrator settlement with
HTTP invitations/seats:16 pass/three desired failures, including a self-retiring
administrator's two denied stable keys and failed eligible-human retry.
The broad recovery promise is not established for that case. The administrative
commit remains independently durable and R0738-qualified. Immediate P1 repair
`.20.4.2` owns the measured ordering, self-settlement and retry defects.
Full baseline, immutable producer, restoration and limits:
`docs/decisions/2026-10-06_retirement-settlement-re-admits-a-retired-administrator.md`.


## Subsequent settlement and revocation/breaker qualification

R0743 implements and qualifies owner-accepted restricted retirement cleanup:
142 focused PG tests, strict lint0/library293+4, original actor/cause and isolated
recovery keys; original R0741 failures remain historical. Contract:
`docs/decisions/2026-10-06_retirement-cleanup-is-a-restricted-committed-consequence.md`.

R0744/.20.5.1 qualifies all four grant/boundary/breaker public branches against
actual B caller retirement under a trusted finite A grant.34 pass/eight desired
race failures, all26 old+live/fresh positives pass; preliminary fresh403 works,
queued200 effects after retirement and earlier action missing B coordination are
qualified. Original sources restored and23594B immutable producer retained.
Immediate P1 .20.5.2 revocation and .20.5.3 breaker repairs replace their prior
conditional source-only status. Other sibling populations remain unqualified.
Record: `docs/decisions/2026-10-06_revocation-and-breakers-need-their-foreign-administrators-lifetime.md`.

## Subsequent revocation qualification — R0745

R0745/.20.5.2 qualifies complete principal coordination and fresh eligibility for
the one grant/boundary revocation writer. Its two original public race orders now
pass, alongside live/fresh, strongest self-source and invalid-reason controls:
ten new/36 administrative-effect controls,168 required PG tests, strict lint0
and library293 with four unchanged ignores. Every original producer remains
exact; current source/full raw/native closure is qualified. The frozen original
17-kind/15-writer/16-route census remains historical. Breaker .20.5.3 is next;
remaining sibling and ordinary-command populations keep their own qualifications.
Record: `docs/decisions/2026-10-06_revocation-retains-its-administrators-coordination.md`.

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

## Node-administration qualification follow-up — R0747

R0747/.20.6.1 qualifies the seven node-admin kinds/seven writers/six routes
against actual public B caller retirement under finite trusted A TenantAdmin
issuance. Native101:60 pass/exact14 desired failures, all46 existing/live/fresh
positives pass. Every queued branch applies200 after independently committed B
retirement; every earlier branch fails to retain B's lifetime, with B retirement
visible while A's effect is held. All28 bounded source/domain/receipt/epoch
readbacks agree; stored inbox fixtures qualify no runnable dispatch/provider/
journal/billing. Original366 sources restored and immutable42614B replay with
full raw/native closure retained. The original17/15/16 census is unchanged.
Immediate P1 .20.6.2/.20.6.3/.20.6.4.1–.5 own separate verb repairs. Other
families retain their own qualifications. Record and custody:
`docs/decisions/2026-10-06_node-administration-caller-retirement-baseline.md`.
