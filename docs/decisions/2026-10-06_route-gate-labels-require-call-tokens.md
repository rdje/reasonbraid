---
answers:
  - Why did the admission census credit an unused inspection gate on metrics and backups?
  - How can the original route-classifier failures be reproduced without replacing production sources?
  - Which route labels changed when comments and following items were excluded?
  - Does a route gate label establish retained authorization or caller lifetime?
---
# Route gate labels require call tokens

- Date: 2026-10-06.
- Work unit: REASONBRAID-REPAIR-0740.
- Owner: `PEER-COLLAB.4.3.2.2.2.3.20.10.1`.
- Source base: `305dbb509d578b4f520781634a58dfe2ad9ec59d` (R0739).
- Requirements: ROADMAP4.1–4.5/8.1/10.5/10.7, claim verification and API-local census contracts.
- Status: bounded instrument repair; server behavior unchanged.

## Root cause and repair

The original `scripts/census_admission_paths.py` labels a gate when its name
appears anywhere in a reached source slice. The negative comment in
`admit_own_tenant_admin` names the inspection exception it deliberately avoids.
That text falsely labels metrics/backups as tenant-admin inspection, although
the executable call is `authority::authorize_guarded`.

The original function splitter extends each function to the next top-level
declaration. Following documentation, implementations and the last function's
test modules therefore become part of its supposed body. Call-shaped comments
and literals also add false API graph edges. Namespace preservation alone
does not repair these defects.

The corrected splitter masks comments and ordinary/byte/C/raw strings and
characters, preserving offsets, newlines and lifetimes. It balances the
signature and function body, excluding following items. The scanner recognizes
call-shaped bare/scoped tokens and balanced turbofish types, excludes function
declarations, dotted methods and longer-name substrings, and retains single
colons preceding struct-field value calls. Module/import/route registrations
ignore comments and literals. The shared string-continuation lexer adds C
string vocabulary, with matched controls.

The walk still follows only API functions and declared API children at one
revision. Existing namespace, re-export, missing/ambiguous child refusal and
opaque-service controls remain. Gate names match terminal callable tokens;
`_in_one_transaction` remains an explicit suffix convention. Reporting priority
chooses a label when several conventions occur; it is not an ordering of
authority strength.

This is a lexical instrument, not Rust name resolution or an AST pass. A
call-shaped token can name a local callable or a shadowed identifier. The tool
does not evaluate conditional execution/compilation, dynamic dispatch or SQL.
It measures potential API-local reach and declared HTTP verbs; it cannot
certify runtime admission correctness or guard retention through commit.

## Re-derived population and individual changes

At the same source base, the route keys remain exactly140 and the declared
non-GET mutation rows remain73. Exactly24 rows change: four gate labels and
20 closure counts with their labels unchanged.

| Read | Original label | Corrected label | Source witness |
| --- | --- | --- | --- |
| `GET /v1/admin/metrics` | pool tenant-admin inspection | pool authorize | `admit_own_tenant_admin` calls `authority::authorize_guarded`; negative comment named the unused exception. |
| `GET /v1/admin/backups` | pool tenant-admin inspection | pool authorize | Same admission helper and negative comment. |
| `GET /v1/admin/breakers` | command path | pool tenant-admin inspection | Actual inspection helper; following item's documentation named `run_thread_command`. |
| `GET /v1/resources/{resource_id}` | command path | identity only | Identity/reader tenant and tenant-scoped resource read; following create-thread documentation named `run_thread_command`. |

The corrected label populations are23 guarded transaction,68 identity only,
7 pool authorize,9 pool tenant-admin,12 pool tenant-admin inspection and21
site authority. These are source classifications at the named base, not a
new qualification of those routes' effects.

The20 closure-only changes remove edges introduced by following error
conversion implementations, following documentation (`inspect`, `citer`),
and test modules following `list_threads`. For example, the old `unrepresentable`
slice contains later `From` implementations and wrongly acquires three error
helpers; `list_threads` acquires nine unrelated nodes from later tests. The
retired measurement recorded all140 rows for both predicates and each24-row
difference, with first lost-edge witnesses from retained API nodes. A real call
inside an unreached helper is not itself a false call.

Regenerate the comparison from the exact authored original/corrected instruments:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admission_predicate_comparison.py target/FRESH-admission-comparison/comparison.json
```

The recipe resolves R0739/R0740 by work unit, copies their own Python predicate
and lexer sources into a fresh ignored local workspace, and invokes both --json
interfaces against the same historical API revision. Both complete140-row
populations, all24 before/after differences and both eleven-input fingerprint
sets reproduce. No report or patch blob is read; fingerprints are recomputed
from authored Git sources. Temporary tool copies are removed after both children
finish; the result is an exclusive fresh file under target.

The old report's editorial/auxiliary witness JSON encoding is retired rather
than promised as exact re-export. The root causes, named source witnesses and
original native/control results remain in this canonical record and authored
source history. This reconstruction re-executes source classification only,
with no new original red-patch, product, PostgreSQL or runtime qualification.
The R0739 administrative17-kind/15-writer/16-route population remains unchanged;
it uses reviewed writer calls rather than gate labels.

## Falsification, regression and original producer

The original21 ordinary controls all pass. Eleven added test methods produce
32 total tests, with20 failed assertions/subtests and one error (a literal
`mod ghost;` causes a nonexistent child load); overall exit1. Those are20
assertions, not20 failing methods. The original seven self-controls pass and
do not cover the reproduced defect.

The original red producer was5045 published bytes, SHA256
`951bccc824831b3d407accaa4d428886b13022628e6d0f242021b799cd8d9f95`.
Its generated patch is no longer tracked. Reconstruct it from the original
authored R0739 test file and the original helper/eleven selected methods preserved
unchanged in R0740, then replay the Python controls:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admission_baseline_recipe.py target/FRESH-admission-baseline/baseline.patch --replay
```

The source recipe reproduces both raw5047B and published5045B identities exactly,
performs six standalone Git check/apply/reverse/reapply operations, and verifies
all before/after source bytes. No stored patch blob is read and no Git index is
created. Its isolated source-image replay consumes actual original21/OK/native0
and expanded32/20-failures/one-error/native1 results. Complete named outcomes and
native logs are retained under ignored target storage. The initial new replay
refused because a literal importlib sibling loader was omitted from the image;
the corrected recipe explicitly includes that authored root and its transitive
flat imports. Failed receipt preservation has a focused control too. These are
new source reconstruction and Python-control results, with no native product,
PostgreSQL, worker/provider or runtime admission qualification.

The following describes the original historical qualification.
Its base is the full305dbb50 commit above. A project-local isolated replay
checks/applies, checks/reverses, then checks/reapplies the patch: all six Git
commands return0. Reverse bytes equal the original test source; reapplied bytes
equal the frozen original red source. Running against the frozen original
classifier reproduces32 tests/20 failed assertions/one error/exit1. Production
sources are never restored or overwritten by that replay.

A later draft wrongly excludes any preceding colon, dropping genuine
`site_name` calls in four administrative struct values. Whole-row review
catches this. The added struct-field positive control yields exactly one
failure among36 tests before repair. Excluding double colons and methods,
while retaining a single field colon, restores all four real edges. The draft
28-row difference is withdrawn; the final24-row output agrees with the first
nonregressed repair. Draft source/raw remain preserved separately.

Final ordinary controls:36 pass. Admission self-controls:18/18. Shared token
self-controls:17 pass; default string-continuation check exit0. The unchanged
shared-registry census self-controls pass45/45 and its check still reports80
classified mutating routes,22 precise site-global writers,9 identity-only
writers across10 tables and zero unadjudicated tables. These are the existing
registry population definitions, not the admission tool's73 rows.

## Reproduce and interpret

Retrieve the immutable patch from the R0740 commit and apply it in an owned,
project-local checkout at the named base, following the artifact README.
Compare the original tool at that base with the corrected tool on the same
source revision. Current controls and current-source census:

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover -s scripts/tests -p test_recruitment_census.py
python3 -B scripts/census_admission_paths.py --self-test
python3 -B scripts/check_string_continuation.py --self-test
python3 -B scripts/census_admission_paths.py 305dbb509d578b4f520781634a58dfe2ad9ec59d --json
python3 -B scripts/census_shared_registry_writes.py --check
```

Original/final banks retain eleven explicit inputs, including the classifier,
token helper, dependent census/controls, environment wrapper and four API
sources. This is not a complete transitive script/compiler corpus. Complete
raw results, patch mechanics, draft correction and tracked-claim census are
pinned in `target/peer_admission_mentions_proof.json`. Ten historical producers
and the R0739 frozen census remain byte-exact. Ignored raw evidence supplements
the tracked producer, tests, instrument and historical measurement.

## Maintained claim adjudication

The named-base tracked Markdown census reads635 files/13600472 bytes, SHA256
`a9a2dfe01c3121fd6109b085252077ca6a46864be17c76f2d4efdb758d69ecaa`.
Its89 matching lines across26 files are candidates, not89 defects. The pattern
names the instrument, changed gate vocabulary and affected read paths. Route
contracts/runbooks remain unchanged; dated baseline tables, closed leaves and
the frozen R0739 artifact remain historical measurements of their original
predicates. Current authority/book/knowledge guidance now names the correction
and its limits. A source commit without its instrument version does not define
an equivalent lexical measurement.

The book blockers A1 restater additionally asserted "no broken caller" from
the principal's own tenant. R0737 trusted issuance proves that a legitimate
foreign tenant-admin grant can exist. Such a grant alone does not satisfy the
deliberate own-tenant metrics gate. That compatibility inference is withdrawn;
the gate and its process-wide counters stay unchanged. This is the already
qualified source-premise correction, not a new runtime metrics test.

The separate settlement baseline is `.20.4.1`. No census label qualifies its
foreign/self-administrator behavior, sibling administrative writers, or the
broader command population owned by `.20.9`.

Final staged `python3 -B scripts/check_script_controls.py` returns0: one asked
module, `test_recruitment_census.py`, passes. Book generation/check, native
mdBook build, links/docpaths and ledger runway return0; renderer682 headings,
zero missing anchors. The permanent status section remains byte-exact5279B
with16 raw table rows; G6/G7 and G8 qualification limits stay unchanged.

### Producer whitespace normalization

The final `git diff --cached --check` returns2 for exactly two blank context
spaces in the new patch. The identical R0725 case was already adjudicated as
lossless normalization. Raw original5047B remains immutable at
`target/peer_admission_mentions_original_producer.patch`, SHA256
`427402f03b6bc5ff872dcf912874c3766c91c8d8e5c914d527b505114d8f044f`.
The published5045B patch above removes only those two context spaces; its red
assertion payload does not change. Six additional mechanical commands0 verify
exact base bytes after reverse and exact original red bytes after reapply. Its
own replay again returns32 tests/20 failed assertions/one error/exit1. Neither
the failing whitespace check nor the original raw producer is overwritten.
