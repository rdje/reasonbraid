---
answers:
  - Which of the thirty site-global tables did the evidence decision never name?
  - Is a table with no tenant_id column necessarily an ownerless table?
  - What is the difference between shared evidence and a shared control surface?
  - Why does binding the read not repair the policy registry?
  - Can one tenant change another tenant's default deliberation workflow?
  - How many evaluation tables are there, and why did the earlier record say six?
  - Is .3.2's closed set of six site actions still the closed set?
  - Which of the seventeen tables are a live defect and who owns each?
---
# The policy registry is a shared CONTROL surface; the evidence decision's remedy does not reach it

- **Type:** decision
- **Status:** accepted
- **Owner:** `SIGNOFF-REPAIR.7.1.2`
- **Date:** 2026-09-19
- **Extends:** `docs/decisions/2026-09-16_evidence-is-shared-the-read-is-tenant-bound.md` (DOC-0029, `SIGNOFF-REPAIR.11.14`)
- **Defers to by name:** `SIGNOFF-REPAIR.6.1.5`

## Why this record exists at all

`SIGNOFF-REPAIR.7.1.1` censused the WRITE side and published a population: **42 of
72 mutating routes write a table carrying no tenant dimension, 33 of them
admitted on enrolment alone, across 30 distinct tables.** It deliberately judged
none of them and routed the adjudication here.

⛔ **It should first have asked whether the question was already answered, and it
was — for thirteen of the thirty.** DOC-0029 is `done` and decides the site-global
data model: the evidence chain is content-addressed **by design**, no table is
decided tenant-owned, and what ROADMAP §16.8 requires is that the DISCLOSURE
decision names the tenant. `docs/CLAIM_VERIFICATION.md` leg 2 says the cheapest
oracle is the project's own history and that an earlier ruling wins unless the
difference is named.

⭐ **The difference is named, and it is a number.** DOC-0029 decided **twelve**
tables. A census derived from the producers finds **thirty**, and **seventeen are
not named anywhere in that record**:

```bash
python3 -B scripts/census_shared_registry_writes.py --json   # the 30, under `identity only`, arm `walk`
grep -oE '`[a-z_]+`' docs/decisions/2026-09-16_evidence-is-shared-the-read-is-tenant-bound.md
```

⛔ **And the cause is a shape this repair keeps finding.** DOC-0029's census was
*"of the twelve policy, evaluation, deployment and evidence tables"* — a
population scoped by **family name**, taken as given. A population derived from
the producers (every mutating route, every table its call walk writes, every
migration) is thirty. A family-scoped census answers a question about the family,
not about the surface.

## The instrument

`scripts/census_registry_read_reach.py`, which supplies the two facts an
adjudication needs and that a second reading cannot be trusted to reproduce:

```bash
python3 -B scripts/census_registry_read_reach.py             # 40 tables, readers and derivations
python3 -B scripts/census_registry_read_reach.py --check      # the pinned set
python3 -B scripts/census_registry_read_reach.py --self-test
```

It reuses `census_get_route_binding.tenant_dimensioned_tables()` and
`census_shared_registry_writes.collect()` rather than re-deriving either, so
there is one answer to *does this table carry a tenant dimension*, not two that
can drift. The current gate reconstructs the fixed adjudicated R1486 Rust/SQL
base and the reviewed R1487 and R1687 authored source blobs through
`scripts/registry_baseline_source.py`, with pinned current
detectors. The generated TSV is removed/ignored; its authored comments remain
in `docs/registry_baseline_adjudications.md`. Missing source and exact-set drift
refuse. This storage change adds no runtime or historical replay qualification.

⛔ **It classifies nothing.** Whether a row is evidence or control is a judgement
about what a decision MEANS; a script that guessed it would repeat `.11.14`'s
defect one layer down. The census reports readers and derivations; the verdicts
are below.

## The two facts the adjudication turns on

### Fact 1 — a column-less table is not necessarily an ownerless one

⭐ **This is the correction DOC-0029 most needs, and it is not a disagreement with
its reasoning — it is a limit on its reach.** That record's argument is about
CONTENT-ADDRESSED rows: `UNIQUE (original_locator, expected_digest)` makes two
tenants share one row *by construction*, so no scalar column can hold an owner.
That argument is correct and it is why `evidence_snapshots` and `derivations` get
no `tenant_id`.

⛔ **It never reached a table whose primary key is a FOREIGN KEY into a
tenant-dimensioned table.** One join recovers the tenant there, and four of the
seventeen are exactly that shape:

| Table | Derivation the census walks | Recovers |
| --- | --- | --- |
| `agent_profiles` | `agent_profiles.role_id → agent_roles` | `agent_roles.tenant_id` |
| `profile_versions` | `profile_versions.role_id → agent_roles` | `agent_roles.tenant_id` |
| `quota_events` | `quota_events.quota_id → usage_quotas` | `usage_quotas.tenant_id` |
| `recruitment_responses` | `recruitment_responses.call_id → recruitment_calls` | `recruitment_calls.tenant_id` |

So "site-global by data model" — the phrase `tenant_dimensioned_tables()`'s own
doc comment uses, correctly, about the schema — must never be read as
"ownerless". Nine of the forty site-global tables carry a derivation.

### Fact 2 — who reads it decides what it is

**The question, stated so the classification is not a matter of taste:** does the
table only describe its writer, or does another tenant's resolution, routing or
policy decision READ it?

- A row nobody else's decision consults is **shared evidence**, and DOC-0029's
  remedy fits it exactly: bind the READ.
- A row that binds another tenant's outcome is a **shared CONTROL surface**, and
  DOC-0029's remedy does not touch it. ⛔ A control surface's problem is the
  WRITE. Binding its read would hide rows from their own author — the trap
  `.6.1.5` already states in full — while leaving the defect entirely in place.

## The decision, per table — all seventeen

### A. Tenant-owned by derivation — four tables, no migration owed

⛔ **None of these four gains a `tenant_id` column**, for a different reason from
DOC-0029's: not because no column could hold the owner, but because a column
would DUPLICATE one the schema already derives.

| Table | Verdict | The reading path |
| --- | --- | --- |
| `quota_events` | **tenant-owned, and the read is ALREADY bound** | `quota::check_in_tx` selects `count(*) … WHERE quota_id = $1`, and that `quota_id` comes from the statement immediately above it: `SELECT quota_id … FROM usage_quotas WHERE tenant_id = $1 AND scope_kind = $2 AND scope_id = $3`. ⚠️ The census marks the second statement `NO tenant predicate` and it is right to — the binding is upstream, in a different statement, which is precisely why a per-statement predicate scan must never be read as a verdict |
| `recruitment_responses` | **tenant-owned by derivation**; the read is bound by its call | `recruitment::responses` selects `WHERE call_id = $1`; `recruitment_calls.tenant_id` is `NOT NULL REFERENCES tenants`. The control `a_response_is_bound_to_the_calls_own_tenant` already asserts it |
| `agent_profiles` | **tenant-owned row, site-wide read BY DESIGN, bound at FIELD level** | see below |
| `profile_versions` | same | see below |

⭐ **The directory pair is the interesting one, and it is a fourth shape neither
record had.** `api::directory_match` and `api::directory_presence` read
`profile_versions JOIN agent_profiles` over `node_presence` with **no tenant
predicate on the rows** — deliberately. The product premise is that an authorized
caller asks a durable network a question *without knowing who is online*; a
directory that returned only one tenant's roles would not be a directory. What
binds the disclosure is not the row set but the FIELDS: both handlers derive a
`ReaderClass` (`Full` for a tenant admin, else `Tenant` or `Network`), clamp the
request's scope against it, and pass every profile through
`profiles::filter_profile(&profile, reader)`.

⛔ **So §16.8 is satisfied here, not violated — by field-level disclosure rather
than by row-level scoping**, and that is a design position this project had taken
in code without ever writing down. It is written down now. It is consistent with
`docs/decisions/2026-09-18_node-presence-is-read-by-its-own-tenant.md`, which
bound `GET /v1/nodes/presence` — that route answers about ONE named node, where a
foreign answer is an existence oracle; the directory answers about the network,
where the set is the point and the fields are the secret.

The mailbox directory adds a role-only reader in R1661. It selects
announced roles from the caller's tenant before joining the current
profile. The existing tenant field policy governs the displayed label.
Those rows and labels support discovery, and the role ID addresses mail.

R1687 adds an exact mailbox address reader of `agent_profiles` and
`profile_versions`. It derives tenant membership from the acting role,
requires `message_send` under the tenant guard, and considers other active
roles only in that tenant. The same tenant field policy filters candidate
labels. It returns one role address or a refusal. Ownership derivations and
the 31-table population remain intact. The owning task records the native
scope tests and the two exact reader changes.

R2071 adds `addresses` as a reader of both profile tables. The handler
derives the acting role's tenant and retains the shared tenant authority
guard throughout `message_send` authorization and the roster query. The
query reads other active roles in that tenant. The same tenant profile
filter supplies only the visible label for matching and page calculation.
The roster returns enrollment names, optional labels and a cursor. The
enrollment-only lookup reuses the already adjudicated `resolve` reader.
The profile ownership derivations and the 31-table population are
unchanged. The ledger records the isolated projection check and scheduled
PostgreSQL route verification.

### B. Within DOC-0029's decision — one table the record undercounted

| Table | Verdict | Why |
| --- | --- | --- |
| `evaluation_trial_results` | **site-wide by design, gated by SITE-OPERATOR grants** — DOC-0029's `evaluation_*` verdict, unchanged | It is read only by `evaluation::list_trial_results`, keyed on its trial |

🔎 **DOC-0029 says "the six `evaluation_*` tables". There are SEVEN.** It names
`evaluation_corpora`, `evaluation_runs`, `evaluation_trials`,
`evaluation_calibrations`, `evaluation_gates`, `evaluation_gate_results` — and
misses `evaluation_trial_results`, which `migrations/0034_evaluation_trials.sql`
creates in the same file as `evaluation_trials`. ⛔ A record that counted tables
per FILE would see six; the seventh is the second `CREATE TABLE` in a file named
for the first. The verdict is unchanged and extends to it by the same reasoning,
and `.8.2`'s attached clause — *they admit any enrolled principal today* — extends
to it too.

### C. Shared journal, disclosure-only — two tables, DOC-0029's remedy fits

| Table | Verdict | The reading path |
| --- | --- | --- |
| `routing_resolutions` | **site-wide row, TENANT-BOUND READ owed** | Written by `routing::record_resolution` as an append-only audit row carrying `caller` and `surface`. Read by exactly one function — `routing::list_resolutions`, `ORDER BY resolved_at DESC` with **no predicate of any kind**. ⛔ `routing::resolve` does NOT read it; the routing decision reads `routing_rules` and `workflow_profiles`, so this table binds nobody's outcome |
| `routing_recommendations` | **site-wide row, TENANT-BOUND READ owed** | Written by `routing::record_recommendation`; read only by `routing::list_recommendations`, no predicate. `evidence_ref` and `case_class` describe who was routed where |

⚠️ **Stated at its real width:** this is a DISCLOSURE path, exactly the shape
DOC-0029 measured on `snapshots::stale` — any enrolled principal in any tenant
reads every tenant's routing trail. It is not a write defect and not an oracle.
Owner: `SIGNOFF-REPAIR.7.1.2.2`.

### D. Shared CONTROL surfaces — ten tables

⛔ **These are the seventeen's sharp end, and DOC-0029's remedy reaches none of
them.** Nine are the policy lifecycle; the tenth is the workflow registry.

#### D1 — the policy lifecycle is ONE control chain, not nine tables

`policy_versions` → `policy_proposals` → `policy_decisions` → `policy_approvals` →
`policy_projections` → `policy_publications` → `policy_drift` / `policy_outcomes`
/ `policy_corrections` → `policy_reviews`.

Every link is keyed on an opaque string id with no tenant dimension; every write
admits on enrolment alone; and **each stage READS the previous stage's row in
order to decide**. Two sites make that concrete:

- `publications::stage` reads `policy_proposals.status`, then
  `policy_decisions.proposal_id`, then `policy_approvals.proposal_id`, then
  `EXISTS(policy_projections)`. It checks that the decision and approval belong to
  the named PROPOSAL — `ForeignRecord` is a real, typed refusal — and it never
  checks that the proposal belongs to the caller. ⛔ So the chain is internally
  consistent and externally unowned.
- `reviews::schedule_reviews` reads `policy_outcomes`, `policy_drift` and
  `policy_corrections` **with no predicate at all**, across every publication in
  the site, and INSERTS a `policy_reviews` row per `(publication, trigger)` pair.
  ⛔ One tenant's drift row schedules a review on another tenant's publication.

And the registry's own write is unowned by construction. `policy::register`
requires `owning_authority` to be a live grant — the comment in that function is
explicit that it does **not** require the registrar to hold it:

> ⛔ What this does NOT decide: whether the owning authority must be a grant the
> REGISTRAR holds. […] that binding is a semantic question and stays
> `SIGNOFF-REPAIR.9.1`'s.

With `PRIMARY KEY (policy_id, version)` over a site-global namespace, that makes
the registry first-come: any enrolled principal may take `(policy_id, version)`
and attribute it to any live grant in the site.

| Table | Verdict | The decision that reads it |
| --- | --- | --- |
| `policy_versions` | **shared control surface** | `policy::resolve` — the seven-step fail-closed resolution |
| `policy_proposals` | **shared control surface** | `publications::stage`, `lifecycle::record_decision`, `lifecycle::record_approval` |
| `policy_decisions` | **shared control surface** | `publications::stage`, `lifecycle::record_approval` |
| `policy_approvals` | **shared control surface** | `publications::stage` |
| `policy_projections` | **shared control surface** | `publications::stage`, `projections::load` |
| `policy_drift` | **shared control surface** | `reviews::schedule_reviews` (unpredicated) |
| `policy_outcomes` | **shared control surface** | `reviews::schedule_reviews` (unpredicated) |
| `policy_corrections` | **shared control surface** | `reviews::schedule_reviews` (unpredicated) |
| `policy_reviews` | **shared control surface** | `reviews::schedule_reviews`, `reviews::mark_done` |
| `policy_publications` | *already deferred to `.6.1.5` by DOC-0029* | `deployments::assign`, `corrections::publication_exists`, `publications::mark_effective` / `mark_failed` |

⭐ **This is how `.6.1.5` is answered: by re-scoping it, not by pre-empting it.**
DOC-0029 deferred `policy_publications` and `deployment_assignments` to `.6.1.5`
**by name**. The chain shows that deferral was right and too narrow — the surface
`.6.1.5` must decide is a **registry of ten tables**, not `policy_versions` and
its six SQL sites. `.6.1.5`'s own text already forbids the shortcut ("Do not
answer this by adding a filter to one read"); this record supplies the population
that shortcut would have missed, and `.6.1.5` remains the owner of the design
decision. ⛔ This record does NOT decide whether a policy belongs to a tenant.

#### D2 — `workflow_profiles`: a live cross-tenant control defect

🔴 **The sharpest finding in the seventeen, and it is not a disclosure question.**

- `workflows::resolve(pool, profile_id)` selects
  `SELECT version, steps FROM workflow_profiles WHERE profile_id = $1 ORDER BY version DESC LIMIT 1`
  — the highest version, site-wide, with no `built_in` filter and no tenant predicate.
- `workflows::register(pool, profile_id, steps)` computes
  `COALESCE(MAX(version), 0) + 1` for **any** `profile_id` and inserts. It accepts
  the id of an existing profile, including one of the eight §13.1 built-ins.
- `api::register_workflow_profile` (`POST /v1/workflow-profiles`) admits on
  `reader_tenant(&state.pool, &principal).await?.is_some()` — **enrolment alone**.
- `workflows::resolve` is called from `api::create_thread` (`POST /v1/threads`)
  and `api::create_thread_auto` (`POST /v1/threads/auto`), and
  `DEFAULT_PROFILE_ID` is `quick_advice` — the profile a bare thread runs.

⛔ **So any enrolled principal in any tenant can register `quick_advice` at a
higher version and change the steps every other tenant's next bare thread will
execute.** The vocabulary is closed (`validate_steps` admits only the thirteen
step kinds and requires a terminal last), so this is not a capability escape — it
is a control-plane override: the attacker chooses the deliberation shape, and can
for instance drop `blind_solicit` or `critique` from every tenant's default.

⚠️ **SOURCE-MEASURED; runtime reproduction is owed before the repair, not after**
— `.7.2.2`'s standard, which observed the unrepaired client actually dial. This
record claims the mechanism at four sites; it does not claim an end-to-end
observation. Owner: `SIGNOFF-REPAIR.7.1.2.1`, whose acceptance requires the RED
control first.

⭐ **And this instance is not new — it was known by name and its significance was
not.** `.7.1`'s attached clause 2 already cited *"`POST /v1/workflow-profiles` on
enrolment alone"* as one of the two examples proving `.3.2`'s closed set was
designed without a census. It was read as an admission gap. It is a
control-plane takeover, and the difference is that nobody had read
`workflows::resolve` next to `workflows::register`.

## `.3.2`'s closed set of six site actions — SUPERSEDED IN SCOPE

`SIGNOFF-REPAIR.3.2` pinned six: `registry_inspect`, `adapter_allow`,
`adapter_revoke`, `region_declare`, `region_pair`, `region_unpair`.

**Upheld as a set of ACTIONS; superseded as THE set of site actions.** Each of the
six remains correct, explicitly issued and audited, and nothing here reopens the
site-authority service. ⛔ But the six cover **none** of the thirty site-global
tables, and this record names ten of them as control surfaces that bind other
tenants' outcomes. A seventh and eighth action — over the policy registry and the
workflow registry — are the missing members, and naming them is `.6.1.5`'s and
`.7.1.2.1`'s respectively, because an action is only definable once the surface
it guards has been decided.

⛔ **The general lesson is `.7.1`'s clause verbatim, now with its evidence:** a
rigorous closed set is still the wrong closed set if its scope was never
measured.

## What this record does NOT say

- It does not say a policy belongs to a tenant. That is `.6.1.5`'s to decide, and
  this record hands it the population instead of the answer.
- It does not claim the workflow takeover has been observed at runtime. It has
  been measured at four source sites; `.7.1.2.1` owes the control.
- It does not re-open the thirteen DOC-0029 already decided, except to record
  that the evaluation family is seven and not six.
- It does not repair anything. Every finding names an owner, and the owners are
  leaves, not this file.

## Owners

| Finding | Owner |
| --- | --- |
| `workflow_profiles` — the cross-tenant default-workflow override | `SIGNOFF-REPAIR.7.1.2.1` |
| `routing_resolutions` / `routing_recommendations` — the unpredicated journal read | `SIGNOFF-REPAIR.7.1.2.2` |
| the nine-table policy lifecycle — the design decision | `SIGNOFF-REPAIR.6.1.5`, re-scoped by this record |
| `evaluation_trial_results` — the seventh evaluation table's site-operator gate | `SIGNOFF-REPAIR.8.2`, by its existing attached clause |
| the directory's field-level disclosure — now stated rather than implied | this record; `docs/book/src/site-authority.md` |

## Proposal reader extraction — 2026-10-25

R0764 moves the existing proposal lookup of policy_versions into the borrowed
register_proposal_in_tx helper. Its policy/version predicate and shared-catalog
purpose are unchanged; the public register_proposal wrapper delegates to it.
HTTP/MCP retain caller scopes around registration, without changing policy-register
write authority or adding a registry reader purpose. The reader-name baseline
follows this extraction. Details:
docs/decisions/2026-10-25_policy-proposal-caller-coordination.md.

## Call-offer visibility reader — 2026-10-25

R0766 adds close_call_core's EXISTS lookup of recruitment_offers for the guarded
call_id and acting role_id. Offers derive ownership through recruitment_calls;
the call is bound to the retained target guard before this query. Its result
chooses the denied-close response shape for a role that already has an offer.
Actual close admission still precedes state disclosure and every panel effect.
This is a recipient-pinned visibility read, with no new grant or shared-control
write authority. The reader baseline records the added function; table ownership
and the population remain unchanged. Details:
docs/decisions/2026-10-25_recruitment-hidden-target-answers.md.


## Additional Handle request history — 2026-10-31

R1118 adds complete_history's EXISTS read of site_audit. This is original
issuance evidence for one own-tenant request, not a site-wide policy selector.
It matches the whole target JSON constructed from guarded tenant plus strict
operation/body, actual requesting human, submitted reason, original grant start,
allowed/Applied and non-null original root references. The lexical census marks
this complete-target comparison with ! because no tenant identifier appears in
the SQL literal; the bound target value carries the exact tenant. That limitation
is recorded rather than hiding the read or changing the detector.

The admitted domain callback also checks for surviving Applied root history
by explicit target tenant and request id when recognizing original issuance.
Together with own-tenant NoOp tenant effects, this can only force refusal when
primary original children are missing. It cannot supply a grant, reconstruct
consent or make a request current. Independent current site grant/actual parent
and own enrolled-human TenantAdmin still precede either replay or issuance on
the same actual retained tenant/site guards. The current root evaluator and
protected operator write authority are unchanged. One tenant's audit is never
used to grant another tenant's permission. Database administration remains the
trust root; no history rewrite/repair API is introduced.

The table population and ownership verdicts stay unchanged. Refresh only the
observed reader names after recording this judgment. Focused root-missing,
root-only and tenant-NoOp-only controls belong to the R1118 owning leaf; the
registry instrument and its corpus are not weakened.


## Public additional Handle audit producer — 2026-10-31

R1119 exposes POST /v1/admin/mailbox/handle-grants over the existing current
enrolled-human root/admin service. It writes the site-global site_audit journal
for the guarded own tenant and exact request, alongside tenant grant/effect data.
It selects no other tenant's policy and widens no root or enrollment boundary.
Current specific site capability/actual parent and own administration remain
independent at one post-site-wait instant. Confirmed wire receipts follow actual
caller commit; missing historical children refuse rather than recreate authority.

The typed local API wrapper, unique mailbox_admin child and explicit existing
service/callback/audit paths make that actual producer visible to the bounded
write walk. This changes no evaluation, clock or transaction behavior. The
API-bounded admission label recognizes only the exact called
crate::mailbox::grants::issue_in_tx service convention, with comment/literal/
function-value/other-module negative controls. That lexical label proves neither
branch execution nor caller guard retention; focused actual root/admin/rollback
and HTTP controls are the runtime evidence.

The write set gains exactly this one site-authority site_audit route; no earlier
row vanishes or changes, no new table or identity-only route appears. Precise
writer population22→23 with identity-only9 unchanged; total pinned writer rows
43→44. The old baseline and old current-count self-test refuse the observed
delta before the documented refresh. The original site_audit read/ownership
judgment above still applies. Evidence and limits live in R1119's owning leaf.


## Prepared mailbox caller routing — 2026-10-31

R1126 adds mailbox_route_snapshot as a reader of node_leases and
node_certificates. Both retain their existing ownership derivation through
nodes. The snapshot binds the actual node plus server-issued fencing token and
epoch, joins the node and sole role_execution result on tenant, and explicitly
excludes every card_import, including an import with local execution. Current
lease and usable registered credential predicates use the same SQL clock sample.
There is no supplied Role, tenant or development-principal header.

This is bounded caller-routing metadata, not another tenant's policy selector
or a permission result. Existing principal coordination may create a minimal
guard anchor and wait; the method rereads the original binding, lease and
credential after that wait. Complete guard retention, current role/retirement
admission and callback/domain freshness remain separately owned by child2 and
later claim/report composition. The returned IDs can stale immediately and
cannot authorize disclosure or mutation. No HTTP route, message body, handling
grant, imported execution authority or channel activation is added.

The actual signed-session control checks own, foreign, imported-local and
unusable-credential selectors, original token/epoch replacement, and a real
tenant-guard wait crossing lease expiry. Its evidence and mutation control live
in PEER-COLLAB.4.4.4.1.2.2.1. The read census first refuses exactly these two added
reader names. After this scope judgment and focused controls, refresh only those
names: all 31 tables and both ownership derivations remain unchanged. Neither
the lexical tenant label nor the reader count proves runtime guard retention.


## Guarded mailbox caller lease lock — 2026-10-31

R1127 adds the private callback context's revalidate reader of node_leases.
Its locking SQL binds only the original node and server-issued token/epoch,
so the lexical census marks revalidate! as lacking a tenant predicate. This is
an exact caller-session row lock, not an unbounded policy read. Before it runs,
the own-pool runner retains every sorted principal coordination guard and
rechecks the original Role route/liveness. The separate mailbox_route_snapshot
then verifies the exact original node/tenant/Role binding and explicit no-import
rule, current lease and usable credential on the SAME transaction at one fresh
clock. The lock statement itself projects no clock or expiry comparison.

The context repeats validation before/after callback work. It lends only its
actual guarded home-tenant transaction, with no cached-route constructor or
second pool; the original runner owns commit, whole rollback and uncertainty.
Domain callbacks remain trusted internal code and must not control transactions,
upgrade guards or perform external work. Later claim/report composition must
still place final domain predicates at its actual post-wait clock. No metadata
or callback context grants BODY, H, custody, new enrollment or import authority.

Ownership continues through nodes; the 31-table population is unchanged. The
precheck refuses exactly the one added reader name. Refresh only that name after
this scope judgment and the owning leaf's focused signed-session/wait/rollback
controls; keep the instrument, corpus, derivation and count unchanged. A lexical
label is not evidence of guard retention or when a SQL plan samples time.


## Mailbox session window reader extraction — 2026-10-31

R1130 extracts revalidate's SAME matching node/token/epoch lease row lock into
revalidate_window; the old method delegates and returns its first clock value.
The actual caller's complete sorted coordination scopes and principal liveness
still precede the exact original-session lock, then the separate same-transaction
snapshot validates original local binding/lease/usable credential. That snapshot
also returns the actual lease expiry as restrictive DATA. It cannot renew the
lease, lengthen original work or grant permission. No caller-selected pool or
Role/tenant pair, new HTTP route or imported authority is introduced.

Potential source capture borrows this actual caller only, requires current H
before source metadata and rechecks caller/H after source-query waits. Metadata
hints/cursors never become a guard receipt, execution owner, body permission or
finite admission. Actual allocation/root/source/handling/spend composition stays
separately owned. Focused native scope/window/H-query-wait evidence belongs to
PEER-COLLAB.4.4.4.2.2.2.1.

The precheck refuses exactly revalidate! -> revalidate_window! on node_leases.
Refresh only that reader name after this unchanged own-session scope judgment
and final focused controls. All31 tables, ownership derivations and other
readers stay unchanged; the no-tenant-literal ! marker still records the bound
node key's lexical form, not unbounded authority. The detector/corpus is unchanged.


## Original signed lease protocol metadata — 2026-11-21

R1487 adds lease_protocol_version as a reader of node_leases. Its SQL binds
the exact original node, token and epoch, requires the actual lease to be
unexpired, and matches its stored signed version/token digest/bound epoch.
Legacy unversioned issuance or token/epoch replacement cannot borrow a prior
signed version. Ownership still derives through nodes. The census correctly
marks lease_protocol_version! because the SQL has no literal tenant predicate.

This is narrowly scoped session metadata. It accepts no tenant or Role
selector and reads no other tenant's policy. It does not check current usable
credentials, retain tenant guards, grant H/BODY or authorize a mailbox action.
The value can stale immediately. Later mailbox admission must independently
retain/revalidate its original caller and current domain permissions; a body
declaring9 cannot substitute for a verified signed9 lease. Saved per-event
protocol context remains independent. Current public8/7 behavior, prepared
mailbox route mounting and paid execution authority do not change here.

The first normal commit gate refuses exactly this added reader. After this
scope judgment, refresh only its name: all31 table identities, ownership
derivations and other readers remain unchanged. The committed R1486 source
base reproduces the prior R1130 set; two explicitly reviewed normal authored
R1487 Rust/SQL blobs supply the delta. Both complete source identities are
pinned, without executing historical Python, storing generated rows or reading
the candidate as its own baseline. Detector identities and the write epoch
stay unchanged. Five restating documents require no current count correction;
historical figures keep their original revision scope. Actual signed8/7
HTTP/PostgreSQL evidence and provider refusal controls belong to
PEER-COLLAB.4.4.7.3.1; neither lexical markers nor hashes prove runtime admission.
