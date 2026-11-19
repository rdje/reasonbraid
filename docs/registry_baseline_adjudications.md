# Registry baseline adjudications

These are the authored scope judgments and historical observations formerly
stored beside the generated registry baseline rows. This document is their
canonical home. Mechanical TSV rows are regenerated locally and never tracked.
The dated counts below describe their original revisions; they are not new
runtime evidence or a claim that every older measurement has been replayed.

The current default gates compare the candidate against fixed authored data:
R1130 for reads and R1119 for writes. The complete unit-plus-leaf subjects,
selected Rust/SQL membership and bytes, and six current detector sources are
bound in `scripts/registry_baseline_source.py`. Full Git history is required.
No historical Python or generated TSV blob supplies those rows. A changed
source epoch needs adjudication; a changed detector needs explicit review.
Neither is refreshed automatically from the candidate.

Use the canonical launcher for current operations:

```bash
python3 -B scripts/project_env.py python3 -B scripts/census_registry_read_reach.py --check
python3 -B scripts/project_env.py python3 -B scripts/census_shared_registry_writes.py --check
python3 -B scripts/project_env.py python3 -B scripts/registry_baseline_source.py read
python3 -B scripts/project_env.py python3 -B scripts/registry_baseline_source.py write
```

The last two commands emit derived rows on stdout; keep any saved output under
ignored `target/`. An explicit local path or comparison list is a programmatic
control seam; the CLI always requires the fixed adjudicated source. Unavailable
history, changed source or detector bytes, or added/removed/changed rows refuse.
A same-count substitution is still drift. Unknown write reach still refuses.

The read scan is lexical and does not see arbitrary runtime-built SQL or prove
predicate correctness. The writer's module-reach arm remains an explicitly
labelled over-approximation. These instruments grant no runtime authority or
proof that guards are held. Earlier dated measurement replay remains separately
owned by `GENERATED-ARTIFACTS.4.1`; only the two current fixed epochs are supplied
by this recipe.

## Retained read-surface judgments

REGISTRY-READ-REACH baseline — scripts/census_registry_read_reach.py

Every site-global table a mutating route reaches, as
    table<TAB>tenant-derivation<TAB>readers

⭐ THE SET, NOT THE COUNT — `.7.1.1.1`'s rule applied to the read side. A
reader added and a reader removed holds every published number while the
surface moves underneath it.

⛔ `-` in column 2 means NOTHING IN THE SCHEMA NAMES AN OWNER. A path there
means the tenant is recoverable by a foreign key, which is why a column-less
table must never be read as an ownerless one.

⛔ `!` after a reader means that STATEMENT carries no tenant predicate. It is
not by itself a defect: `check_in_tx!` resolves its `quota_id` from a
tenant-predicated statement one line above. The verdicts are in
docs/decisions/2026-09-19_the-policy-registry-is-a-shared-control-surface.md.

Re-adjudicated by PEER-COLLAB.4.3.2.2.2.3.9.2.2 (R0724,2026-10-05):
same31 tables/derivations; offers reader order changes with file relocation,
responses gains internal call-keyed joiner_ids! (routing probe plus guarded
recheck). No new public read/disclosure contract; see complete-scopes record.

Recorded by `SIGNOFF-REPAIR.7.1.2`. Refresh only with a re-adjudication:
    python3 -B scripts/census_registry_read_reach.py --check

⭐ RE-ADJUDICATED at `SIGNOFF-REPAIR.7.1.6` (2026-09-25), 29 → 31 tables. The
census had drifted unguarded because its `--check` ran in no gate. Two tables
entered (`node_ambiguous_attempts`, `node_inbox_cursors`) and nine readers
without a tenant predicate appeared; each was judged, none is a defect:
  - keyed by the CALLER's own node or role id (the node channel authenticates
    the node; under the dev rule its id is its role id): `replay!` on
    agent_profiles/profile_versions, `operator_verdict!`,
    `result_receipt_for_attempt!`, `undelivered_in_tx!`, `offers_pending!`,
    and `respond_to_call_core!` (an offer to the caller's own role);
  - site-wide BY DECISION: `record_gate!` on evaluation_corpora (DOC-0029, a
    site act), `load_ca_generations!` and `renew_if_due!` on server_ca
    (the CA is the site's, DOC-0159);
  - `external_identity!` on evidence_snapshots: the submission is produced by
    the server's own git acquisition after THIS tenant's registration gate,
    and replays the commit the server just re-acquired — the byte snapshot's
    verdict (docs/decisions/2026-09-16_evidence-is-shared-the-read-is-tenant-bound.md).
One reader LEFT for a reason: `register_resolver!` on resolver_capabilities,
which `.7.1.3.1` moved into the `resolver_register` site act.

⭐ RE-ADJUDICATED at `SIGNOFF-REPAIR.9.1.4` (2026-09-25): one reader ENTERED,
`registered!` on policy_versions, which reads each policy a projection names
so the SERVER writes the policy.lock. It has no tenant predicate for the reason
`list!`, `resolve!` and `impact!` have none: the library is site-wide and
readable by every enrolled principal BY DECISION (DOC-0071), and this reader
discloses nothing `GET /v1/policies` does not already return to the same
caller. Not a defect; the control surface's defect was always the WRITE, now
a site act with a held owning grant (`.6.1.5.4`, `.9.1.2`).

⭐ RE-ADJUDICATED at `SIGNOFF-REPAIR.7.4.9` (2026-09-26): no reader entered or
left, and the count stays 31. `stale_for_tenant` on evidence_snapshots LOST its
`!` without its predicate changing: it always bound the tenant through the
`CITED_BY_TENANT` fragment, which a lexical scan of string literals cannot see.
The freshness horizon moved to the tenant's citation, and the statement now
spells `h.tenant_id = $2` inline, so the scan sees what was already there.
`get_for_tenant!` keeps its mark for the same reason: its predicate is the
fragment, and its new horizon subquery lives in `SNAPSHOT_COLUMNS`, outside
the function the scan reads.

⭐ RE-ADJUDICATED at `PHASE-8.5.4.3.1` (2026-09-29): two readers ENTERED on
evidence_snapshots, both unattributed (`None`): the tenant export's predicates in
`tenant_export::shared`, module constants outside any function. They read only
the snapshots ONE tenant cites or assesses, bound through its own rows
(`evidence_citations.tenant_id = $1`, `claim_assessments.authored_by_tenant = $1`),
the `CITED_BY_TENANT` shape `get_for_tenant` uses, to carry that tenant's evidence
out of the site (DOC-0214). Not a defect.
⚠️ And a blind spot, stated: `tenant_export::collect` reads EVERY carried table,
the shared ones included (derivations, snapshot_objects, resource_references,
policy_versions, agent_profiles, profile_versions, quota_events, the recruitment
tables), through one `format!`-built statement this lexical scan cannot see. Each
read is bound to the tenant by its predicate in `tenant_export::CARRIED`, and the
live control `tests/tenant_export.rs` asserts no other tenant's id travels.

⭐ RE-ADJUDICATED at `PHASE-8.6.4.5.1` (2026-10-01): one reader ENTERED on
node_keys, `enroll!`, and it is a DELETE, not a read: a version-6 enrolment stores
no dev secret, and a version-6 replacement removes the lost machine's. It is keyed
by the node id the one-time token is bound to, inside the enrolment transaction,
after the token is validated and after a node owned by another tenant is refused,
so it reaches only the enrolling tenant's own node; nothing is returned and
nothing decides on it. Not a defect, and node_keys stays read by no decision.

RE-ADJUDICATED at PEER-COLLAB.4.3.2.2.2.3.6.2.2 (2026-10-04), REPAIR-0720:
31 tables remain31, no table/derivation/predicate marker entered or left.
The existing own-node wake/profile and live-certificate reads moved from
replay to replay_prefix_in_tx; each keeps the 2026-09-25 verdict above.
Complete Exclusive tenant guards and rechecked node/role owner bindings
precede those reads. Profiles are keyed by the authenticated caller's own
node/role; certificates derive that same tenant through nodes. No new policy
library reader or disclosure scope is added. Three reader labels renamed;
all remaining rows are byte-identical. The named five-document restating
corpus was checked; historical counts keep their dated qualifications.
Detail: docs/decisions/2026-10-04_offered-work-retains-central-allowance.md.
R0730 open .14.3.2.2: same31 table/derivation identities; two current profile
reader names become offer_to_scoped_subscribers, with namespace restriction
before logical policy evaluation. See complete open implementation record.

## Retained write-surface judgments

R0730 open .14.3.2.2: one admission label changes to guarded transaction;
same offer reach/43 writer routes/22 precise/9 identity-only/10 tables/residue0.
The lexical label is not runtime retention proof; see complete open record.
SHARED-REGISTRY-WRITES baseline — scripts/census_shared_registry_writes.py

Every route whose reach includes a table with no tenant dimension, as
    route<TAB>admission<TAB>tables<TAB>arm

⭐ THE SET, NOT THE COUNT. A count is not an identity: one route added and one
removed holds the number while the population changes underneath it. The
historical figures below belong to their recorded revisions. Current figures
are re-derived FROM these rows; do not carry a historical number forward.

⛔ `arm` says WHICH instrument answered. `walk` is the precise call walk and
counts only that arm; `module-reach` is the labelled
over-approximation used only where the walk reached no write at all, and a row
carrying it is a reach, not a statement the route issues.

Recorded by `SIGNOFF-REPAIR.7.1.1.1`. Refresh only with an adjudication:
    python3 -B scripts/census_shared_registry_writes.py --check

⭐ `site authority` JOINED THE VOCABULARY at `SIGNOFF-REPAIR.7.1.2.1`. All TEN
routes reaching a site-authority response had been classified `identity only`
— the weakest label — because every one reaches `resolve_principal` and none
of the other needles. Eight are mutating and appear below. The published
figures moved 42 → 41 and 33 → 32 for ONE reason: `POST /v1/workflow-profiles`
was repaired and left both sets; the other seven were already `module-reach`,
so they were never in the precise count, only mislabelled in this file.

⭐ `POST /v1/policies` took the SAME step at `SIGNOFF-REPAIR.6.1.5.4`, for the
same reason and with the same two consequences in one change: the policy
LIBRARY became a `policy_register` site act, so the route left `identity only`
AND left the precise walk, because its handler now delegates across a module
boundary. The published figures move 26/17 → 25/16 — one movement, one cause,
and a defect population going DOWN because the defect was fixed.

⭐ `POST /v1/resolvers` took the same step at `SIGNOFF-REPAIR.7.1.3.1`: it
admitted on TENANT administration and wrote `resolver_capabilities`, a table
every tenant's resolution ranks, and is now the `resolver_register` site act.
Its row moves `pool tenant-admin`/`walk` → `site authority`/`module-reach`
(the insert now runs inside the act, across a module boundary). It was never
`identity only`, so the identity-alone figures do not move; the precise-walk
writer count drops by this one route, for this one reason.

⭐ TWO MORE PUBLISHED FIGURES COME OUT OF THESE ROWS since
`SIGNOFF-REPAIR.7.1.2.2.3`, and neither had a producer before it. `N tables`
is the DISTINCT site-global tables over the rows that are both `identity only`
and `walk`; `residue N` is those of them that no adjudicating decision record
names (the list is in the script, with the reason the definition had to widen
beyond DOC-0029 and the measurement that rejected scanning all of
`docs/decisions/`). Every value ever published re-derives from the baseline
pinned at its own commit: 30/17 at `e4604ad`, 29/16 at `4c36840`, 27/14 at
`d1ba384`, 18/6 at `cc6e640`, and 17/0 at the original recording. ⛔ `.6.1.5.3.1` could not
reproduce `29 tables → 27` and recorded it as unreproducible rather than
wrong; it was right, and only its producer was missing.
REPAIR-0724 / PEER-COLLAB.4.3.2.2.2.3.9.2.2 adjudication (2026-10-05):
close admission is now guarded; response remains identity-only admission.
Exact nested alias paths move five macro-generated evaluation writes to the
module-reach arm and resolver registration to the precise walk. No writer
route is added or removed. Current precise22 / identity-only9 / tables10 /
unadjudicated0; these figures do not certify policy or runtime isolation.
