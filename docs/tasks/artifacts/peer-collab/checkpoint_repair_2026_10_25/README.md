# Checkpoint command repair — October 25, 2026

Owner: `PEER-COLLAB.4.3.2.2.2.3.38.2`, REASONBRAID-REPAIR-0760.
Original committed baseline: `5f1ab8125d99ae274f40b8849e3c6957b76212e4`.
Custody: `target/checkpoint_repair_2026-10-25/`.

Only the two configured command tuples change in scripts/run_checkpoint.py:
04-pg-demo uses project_env.py and CI's required ci_browser.py launcher before
bash scripts/run_pg_tests.sh --demo; 08-book uses make docs. The eight public
identifiers, unset variables, six other commands and all module AST outside
STEPS are unchanged. Clean-revision binding, explicit dirty/resumed scope,
exclusive run directories, full logs, child receipts and stop-first-failure
behavior retain their existing implementation.

## Ordinary controls and the original failure

The tracked scripts/tests/test_run_checkpoint.py executes the actual configured
steps and actual Makefile recipes with local tool spies. No real Cargo build,
PostgreSQL collection or browser executes. It checks environment/browser/PG
ordering, current CI's browser arguments and explicit demo, combined reference
dispatch, both required-preflight failures stopping before later work, and the
preserved public plan. The workflow oracle derives literal commands from the
current workflow and fails closed on missing, duplicate or unsupported forms.
The compatibility fixture is the exact eight-command original plan from the
frozen DOC0312 input, with its source revision and digest.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover -s scripts/tests -p test_run_checkpoint.py -v
python3 -B scripts/project_env.py python3 -B scripts/run_checkpoint.py --self-test
python3 -B scripts/project_env.py python3 -B scripts/run_checkpoint.py --list
```

The first command was observed on the unchanged original before production
edits: actual exit1, five tests, four intended assertion failures, one preserved
compatibility pass and zero errors. Its exact test/source copies, full raw log,
consumed tool receipt and all failed fixture directories remain. The identical
test bytes now yield five passes/exit0. Browser refusal37 and reference refusal43
are deliberate spy outcomes, not failures of native application dependencies.
implementation_identity.json records the source AST and identical-test checks;
fixed_public_list.log preserves the actual repaired public list.

The existing driver self-test passes seven cases. Adjacent ordinary browser17,
environment5 and reference7 controls also pass: 34 ordinary tests across four
modules, plus the seven driver cases. All full logs remain in custody. These
component controls do not qualify a complete local checkpoint or remote CI.
The due clean full local run and push/remote consumption are .38.3 and .38.4.

## Documentation and cached publication

COMMIT.md, docs/ci.md and the book follow the director's current startup §16:
full local CI before every push, focused checks for ordinary slices, and consumed
remote evidence afterwards. The historical cheap-local-only policy is explicitly
superseded; the remote-red exception changes cadence, not the local requirement.

After current narrative rendering, this leaf's publish_reference.py composes the
book with unchanged qualified DOC0309 API bytes. It is an exact namespace/owner
derivative of the DOC0312 publisher; its inverse restores that producer byte for
byte. All previous producers, input banks and outputs remain immutable. The new
publisher checks all 521 runtime inputs and the complete archived API, holds the
exclusive writer lock, publishes the index last, checks local targets before and
after publication and qualifies four copied faults. It creates a fresh output
namespace and refuses overwrite. This is cached composition, not fresh Rustdoc.

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/checkpoint_repair_2026_10_25/publish_reference.py
```

Run only after the narrative renderer finishes. A subsequent standalone make
book intentionally restores API build instructions and requires a separately
owned composition. Full native CI will use make docs instead. No external app,
other repository or submodule implementation is changed by this repair.

The final tracked verify_repair.py checks the exact original Git/fixture/test
identities, AST outside the single annotated STEPS declaration, a copied
non-step fault, identical live records, unchanged permanent status and current
complete-book manifest/absent writer lock. Its successful result is
final_precommit.json. An earlier inline reader handled Assign instead of the
actual AnnAssign and failed before output creation; its refusal/root cause is
preserved separately. It did not change production or invalidate the earlier
correct AST comparison. Run the final reader only once per owned output:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/checkpoint_repair_2026_10_25/verify_repair.py
```
