# Recruitment transitions retain complete authority scopes

Date: 2026-10-05

Owner: `PEER-COLLAB.4.3.2.2.2.3.9.2.2`

Work unit: `REASONBRAID-REPAIR-0724`

## Decision and contract

Response and close acquire complete, canonical tenant authority guards before
locking the call and retain them through the protected writes and commit.
Minimal pre-probes read only routing identifiers; guarded reads recheck call,
respondent and execution bindings before policy evaluation. Responses use
Shared guards; close uses Exclusive for the call tenant and Shared for required
origin/node tenants. No guard upgrade, nested pool admission or automatic retry.

The private API transition module keeps the HTTP wrapper and Rust MCP core
interfaces. Admission, card minting, candidate evaluation and writes use the
borrowed transaction connection. Every response kind rechecks retirement after
guard acquisition; participation kinds additionally evaluate eligibility.
Storage errors propagate, rolling back provisional admission and domain writes.
Business refusals commit close's admission records, including both checks for
a named initiator, while leaving the call open and panel absent as appropriate.

Only local identities supply panel candidates. An offered foreign join remains
a card-bearing request, with no automatic local identity, grant or seat. A local
import executing on its origin node requires effective origin consent and its
origin/node scope; a locally executing import does not require its former
origin scope. Scopes deduplicate, retaining the strongest requested mode.

## The eight-scope bound

The canonical primitive supports eight tenant scopes. Participant counts are
uncapped by this rule. Close with nine required scopes admits the caller under
only the call tenant's Exclusive guard, recomputes the current routing count
and returns400 `invalid_command`, with the exact message:

```text
the call requires 9 tenant scopes; one close supports at most 8
```

This refusal performs no foreign policy evaluation or panel write. Admissions
remain; an unauthorized caller receives403 without the count. Ten local joins
can close within one scope. A newly joined origin-bound identity outside the
predeclared set produces409 `invalid_transition` with no panel; the caller must
inspect and explicitly retry. Response rejects changed routing before effects.

## Actual qualification

Historical R0722 and R0723 records preserve their exact original inputs and
desired-order failures. The repaired ordinary suite includes17 new controls,
without production pause hooks. Actual PG command:

```bash
RB_DEMO=0 python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py profiles cards federation mcp_write retirement authority
```

Six suites pass179/0failed/0ignored/0filtered: profiles124 (107 existing plus17),
cards12, federation6, MCP write7, retirement8 and authority22. All369 frozen
implementation inputs match after the run. Both close cases observe guard waits
before a separate call-row NOWAIT probe succeeds. In the minimum case, guard
holder69756 blocks close69755 and response69768 waits on the close's guard;
close409 leaves the call open, response200 writes one response. In the success
case, holder69783 blocks close69782 and response69784 waits on its guard;
close200 writes one panel and response409 writes nothing new. Both admissions
counts increase6→8. These are actual backend observations, not duration oracles.

Controls also cover each direction's response-first/writer-first/live order,
retirement queued before decline, response→retirement→close, respondent/origin
third scope, scope8/9/dedup/local10, new-origin explicit retry, tenant-routing
drift, legacy foreign-kind-join exclusion, candidate SQL failures and admission/
panel storage rollback. Rust MCP retired decline returns the same retirement
refusal with zero domain rows while retaining its separate quota admission1.
That does not qualify the proposal path or a network MCP transport.

Strict server all-target Clippy passed on both the runtime-qualified inputs
(43m56) and final comment-corrected source (11m27), both tool jobs consumed0.
Fresh native library job13478 consumed0:293pass/0fail/four declared default
ignores/0filtered/45.12s. Three ignores are schema writers, the fourth is a Git
probe driven by its passing parent. All final compiler-bank inputs match.
Final book and commit-hook checks complete the per-leaf closure.

Subsequent principal review in R0728 finds a separate source-only close concern:
closing-role identity scope and fresh retirement are not covered by the call/
local-joiner guard set qualified here. P1 `PEER-COLLAB.4.3.2.2.2.3.18` owns
its immutable qualification and repair after open/cap work. The actual open
retirement results in `docs/decisions/2026-10-05_open-can-commit-after-its-foreign-role-is-retired.md`
do not qualify a close race or withdraw the call-row/admission/panel controls.

## Re-derive, falsify, preserve

The first commit attempt was refused by the mechanical census, with no commit
created. The moved private API functions exposed missing nested-module and
function re-export reach. Admission now follows only declared API children at
the same index or historical revision as its root. Function namespaces prevent
an unrelated API helper from lending its gate to an opaque service call.

Two admission labels change across the complete 140-route corpus: close's
pool tenant-admin becomes guarded transaction after the code repair;
`GET /v1/evaluations/runs` becomes identity only after correcting the old
classifier's mistaken credit for the unrelated API `list_runs` helper.
The evaluation read's production behavior is unchanged. Response remains
identity-only admission while separately retaining its complete guards.

The write walk now preserves nested crate-alias prefixes. Five macro-generated
site evaluation functions cannot be precisely traversed by this lexical tool;
their module-reach arm names all seven evaluation tables as an over-approximation.
The two handwritten evaluation delegates remain precise. Resolver registration
now reaches its exact insert instead of requiring module-reach. Together with
close's admission change, these are the seven adjudicated baseline row changes.
All 43 writer routes remain. Precise writers change 26→22, including 9 on identity
alone across 10 site-global tables, with zero unadjudicated tables. The earlier
intermediate assertion that 26 precise writers persisted is withdrawn.

Shared census self-controls45/45 and its baseline gate pass; admission
self-controls7/7 and18 focused namespace/module/re-export/ambiguity controls
pass. Full evidence is in `target/peer_recruitment_guards_census_adjudication.json`
and distinct retained attempt logs. All six declared restating documents were
censused; current records use22/9/10/0 and dated measurements retain their
historical scope. The book's 118-route table is explicitly historical and no
longer certifies runtime guard retention from a lexical admission label.

The second hook attempt consumed1 without a commit: the task index lacked its
owner cell, and the deeper write reach exposed two fixture obligations. The
owner cell is restored. Migration0056 defines persistent full-tenant coordination
keys without a tenant FK or authority payload and explicitly forbids deletion
during authority use. `census_fixture_write_reach.py` now reports their exact
named retention separately from seeded-reference exemptions. Positive and
negative controls prove that ordinary tables and other anchor names acquire
no exception. All35 fixture plans parse and pass;13 fixture self-controls and
21 focused controls pass, including the original18 namespace controls.

The conservative generated evaluation reach also charges routing with four
additional tables. Its purge plan now names trial results, gate results,
calibrations and gates before the existing evaluation tables. This is the sole
later Rust delta: deleting these exact four inserted lines reconstructs the
earlier qualified routing source hash and byte count; all323 other compiler
inputs remain exact. Production behavior and its179-PG/native-library evidence
are unchanged. Fresh routing5/evaluation3 PostgreSQL tests pass with zero
failures, ignored or filtered tests (job12508 consumed0). Final strict all-target
server lint passes (job32621 consumed0,39m12 including build-lock waits). All324
current compiler inputs match. The public runner stopped and removed
`target/pg-tests/run-2ww886ge`; independent native inventory finds neither exact
PG86146 nor an exact-workspace PostgreSQL process, and loopback54017 refuses61.

The read-reach baseline is separately adjudicated across all31 tables. Its
recruitment-offer row changes only reader order because the response helper
moved files; the exact reader/predicate set is unchanged. Recruitment responses
gains the private `joiner_ids` reader: it selects only join respondents keyed by
call ID for minimal pre-guard routing and the fresh guarded close recheck.
The prior close derived the same join IDs from `recruitment::responses`.
The schema still derives both tables' tenant through `recruitment_calls`.
This adds no public reader or cross-tenant disclosure contract, and does not
resolve the separately owned hidden-target contrast in `.3.10`. All29 other
baseline rows and all31 table/derivation identities match; the five restating
documents were censused. The lexical `!` marks a statement without a tenant
predicate, not an adjudicated defect or runtime admission proof.

The tracked ordinary support module reproduces the repaired order and adverse
effects. Canonical held guards and actual PostgreSQL blocking queries separate
guard ownership from call-row ownership; fixtures release and consume requests
before assertions. Positive controls exercise live imports and scope boundaries;
fault controls distinguish committed business refusals from storage rollback.
Historical producers remain under `docs/tasks/artifacts/peer-collab/`.

Full logs, frozen input hashes and prior consumed attempts remain machine-local
in `target/peer_recruitment_guards_proof.json` and its three prior-attempt records.
Final PG job6347 consumed0. The successful `target/pg-tests/run-r6kzp_52` cluster
was stopped and removed by the published runner. Independent native inventory
finds no PostgreSQL process for that exact workspace; loopback50619 refuses61.
The deleted receipt supplies no final PID, so none is invented.

The interrupted pre-test attempt consumed130; the next build consumed101 with
two String-type errors, then a122pass/2fixture-failure run consumed101. Distinct
publicly written origin labels, String conversions, the seeded quota update and
required legacy response ID were repaired before the final179-pass run. The
obsolete private unscoped locking helper was removed rather than lint-suppressed.
An earlier optional native sampler consumed143 without a usable stack. A new
bounded sample of the exact lint process terminated and reaped only its owned
sampler after25.018s, signal15; its wrapper consumed0 without a stack file. The
required lint processes were untouched. Two executable/crate matches were
sleeping at28m18 with0percentCPU in the current observation. Current compiler
sleep/FD observations do not establish an exact blocking file, kernel cause or
whole-span attribution; `.3.16` retains root-cause/workaround ownership.

The first library attempt consumed101 with274passes/19failures/four ignores.
Examined fetcher/Git/UI sections showed denied local binds. An archive predicate
failed before writing; the orchestrator then started a dependent retry without
checking success, overwriting that first log. Its full raw output is unavailable.
The initial all19-bind-denials claim is withdrawn; only the observed summary
and representative excerpts remain. The unchanged native full rerun passes293.
A unique, exact fetcher sandbox control independently reproduces one denied
bind (expected101,0pass/1fail/296filtered); its complete bytes were preserved
and verified before parsing. Future attempts use distinct paths and dependent
mutations require an explicit consumed successful predecessor result. Final
qualification relies on the complete native log, not the lost first log.

Changelog rotation74 retires13/keeps123 at the unchanged96000 threshold.
Independent full retired bodies match HEAD; all123 retained bodies matched the
pre-rotation copy, including122 historical bodies. The whole95684B pre-rotation
file reconstructs; immediate rotated size87121B. Only the current new entry is
then refined for final results. Post-rotation runway passes.

The book’s blanket every-route retirement promise was narrowed to the actual
early HTTP gate and guarded response recheck. Authority/glossary/profile/MCP
passages now state the remaining qualification limits alongside their contracts.
The source-valid historical producer hyperlink rendered to a nonexistent
outside-book HTML target; the chapter now gives its tracked repository path
as text, verified in the rendered output.

Remaining separate owners: open admission/fan-out time `.3.14`, profile-write
retirement `.3.15`, MCP proposal identity `.3.17`, hidden-call equivalence `.3.10`,
acceptance expiry `.3.11`, native trust setup `.3.8` and presence lease time
`.3.12`. Their effects remain unqualified here. No provider execution, live
credentials, blanket recruitment completion or standing-category/G6/G7/G8
promotion follows from this repair.
