# Prune caller-lifetime checkpoint instruments

Owner: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.1` / DOC0299.
Named original: `7ed2424c397d5a3c2c771961148aa58404a900c1`.
Generated custody: `target/peer_prune_r0757/`.

The immutable R0747 producer remains unchanged. This checkpoint selects only
its four prune orders: live, already retired, retirement committed while the
request waits, and an earlier admitted action held at its effect INSERT.
The stored inbox has one old acknowledged row to delete and one old acknowledged
quarantined row to retain. No node dispatch, provider, journal or billing result
is established. The original's two unsafe orders are expected failures, not a
qualified repair.

Recover the narrowed producer directly from the authored R0757 fixture and
DOC0298 registration source in the current checkout:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_prune_recipe.py target/FRESH-prune-recipe/baseline.patch
```

The recipe keeps the exact original660-line prefix and excludes only later
Shared-holder controls. It reproduces the original26036-byte published diff,
including the historical difflib headers, and verifies six complete source/extent
states through standalone Git apply/reverse operations. Fresh ignored patch and
receipt paths refuse overwrite. This is source/mechanics verification only;
no Rust compilation, PostgreSQL or new runtime qualification is established.
The generated archive is no longer tracked. The recipe and all maintained
scoped prune entry points regenerate it in ignored target storage, with the
source-path archive permanently absent.

Apply the regenerated patch only at the named original in an owned workspace of
this same project, after committing the current task. Never apply it over later
promoted controls. Retain the output when selecting the named original:

```bash
git apply --check target/FRESH-prune-recipe/baseline.patch
git apply target/FRESH-prune-recipe/baseline.patch
RB_DEMO=0 bash scripts/run_pg_tests.sh administrative_effects
git apply --reverse --check target/FRESH-prune-recipe/baseline.patch
git apply --reverse target/FRESH-prune-recipe/baseline.patch
```

Consume the public runner and preserve its complete raw logs and stopped failed
fixture before restoration. An expected assertion failure is accepted only when
all exact native names/outcomes and complete bounded states agree.
`docs/tasks/artifacts/peer-collab/prune_baseline_expected_results.json` freezes
the original population separately from any future repaired checkpoint.

The preservation checker also regenerates these controls. Its current named
DOC0300/R0757 pair and unchanged eight-fault boundary are documented in
`docs/tasks/artifacts/peer-collab/prune-repair.md`; later checkout changes remain
outside that narrow source contract.

Both current setup entry points prepare the original four-case source without
reading the broad-node archive or requiring old generated proof banks:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_baseline_setup.py --source-only target/FRESH-prune-source/legacy.json
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_baseline_setup_from_git.py --source-only target/FRESH-prune-source/git.json
```

Each receipt owns a fresh ignored workspace, regenerates the original R0747
source and its six complete Git states, runs the pure prune projection and
consumes rustfmt. Both recover all24,646 original formatted module bytes;
seventeen shared helpers remain exact before formatting. The same writer used
by the historical initializer then produces the raw/published narrow diff and
84-name expected-result map under that workspace. Its published26036 bytes
match the original, and six further complete Git states check the actual output.
The outer receipt records these paths under `outputs`, with projection custody
under `projection_receipt`; it qualifies only after the output stage passes.
It fingerprints the explicit own source closure and predecessor expectation
input. Existing output/receipt paths refuse overwrite; failed projection,
formatting or writing never qualifies. No production source, PostgreSQL, node,
provider or journal is touched by this mode.

The no-argument historical initializers still require their exact named base,
old custody prerequisites and separately owned build/schema setup. Their patch, raw diff and generated expectation map now stay under
`target/peer_prune_r0757/`; the writer cannot open source-directory destinations.
The existing tracked expectation maps remain read-only inputs pending separate
classification under GENERATED-ARTIFACTS.3.2.4. Their broad
source retrieval uses the recipe and saves its truthful six-state receipt;
the restored verifier checks that receipt and its source identity. The original
executed initializer remains available in DOC0299 history. A fresh full native
replay has not been run, and no old proof bank is recreated or treated as a new
result. Narrowed-archive/direct-consumer migration is complete under
GENERATED-ARTIFACTS.3.2.3.3.9; other historical-input/build restoration stays
.3.2.5/.4.1.
Adjudication continues to use its exact historical lexer independently of the
current pure prune entry point.

The repair preparer also has a current `--source-only` archive mode, documented
in `docs/tasks/artifacts/peer-collab/prune-repair.md`. Full repair preparation
regenerates its separate target archive rather than reading the old prune Git
blob. Other historical producers/raw prerequisites remain strict and have not
been replayed here.

`docs/tasks/artifacts/peer-collab/prune_readbacks.py` independently checks all
before/during/after fields, caller/parent/receipt/effect, deletion classes,
quarantine retention, cutoff clocks and every unaffected stored target field.
It reuses the existing pure foreign-caller foundation reader.
`docs/tasks/artifacts/peer-collab/prune_historical_controls.py` reconsumes four
retained R0747 states and refuses copied state/protocol faults; those are not
new native tests.

`docs/tasks/artifacts/peer-collab/prune_run_and_collect.py` captures public runner
output through held descriptors and records a sampled native cohort. After
consuming the tool result, write its actual exit to the custody's
`driver_tool_result.json`, then run the qualifier and native closure instruments
before the public restore/replay/restore. The restored verifier checks fresh
Git identities, all receipts, archive/source/raw pins and public handoff.
A pending actual result must refuse qualification. Preserve the failed fixture;
no manual PostgreSQL/cache cleanup is part of this checkpoint.

The separate large-window input finding is owned by the prune parent's `.4`
child. It does not change this frozen caller baseline or qualify an HTTP outcome.
