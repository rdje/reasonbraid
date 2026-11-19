"""Check the narrow R0757 source-preservation contract without a stored patch.

No arguments checks the current checkout against DOC0300, intended only at the
R0757 checkpoint. --from-git checks that named original/repaired pair today.
Neither mode compiles Rust, runs PostgreSQL or qualifies later sibling repairs.
"""
from pathlib import Path
import hashlib
import json
import subprocess
import tempfile
import sys

import admin_prune_recipe as recipe
from pg_preparation_profiles_inputs import output_path


ROOT = Path(__file__).resolve().parents[4]
ORIGINAL_UNIT = "REASONBRAID-DOC-0300"
REPAIRED_UNIT = "REASONBRAID-REPAIR-0757"
NODE = "crates/reasonbraid-server/src/authority/node_admin.rs"
API = "crates/reasonbraid-server/src/api.rs"
AUTHORITY = "crates/reasonbraid-server/src/authority.rs"
MAIN = "crates/reasonbraid-server/tests/administrative_effects.rs"
CONTROLS = "crates/reasonbraid-server/tests/support/admin_prune_retirement.rs"
FUNCTION = b"pub(crate) async fn prune_node_inbox_in_one_transaction("
NOW = b"            let at = tx.database_now().await?;"


def pin(data):
    return {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def check(original, current, expected_main, original_controls):
    old, new = original[NODE], current[NODE]
    old_body = old.index(NOW, old.index(FUNCTION))
    new_body = new.index(NOW, new.index(FUNCTION))
    old_prefix = old.index(
        b"/// Prune delivered inbox rows older than a window, in ONE shared-guard"
    )
    new_prefix = new.index(b"/// Prune calling-role refusals precede admission")
    assert old[:old_prefix] == new[:new_prefix], "preceding siblings changed"
    assert old[old_body:] == new[new_body:], "prune body or following siblings changed"
    following = old.index(b"/// The per-command operation", old_body)
    body = old[old_body:following]

    api = current[API]
    start = api.index(b"impl From<authority::PruneError> for ControlApiError {")
    end = api.index(b"impl From<ApplyError> for ControlApiError {", start)
    assert api[:start] + api[end:] == original[API], "HTTP siblings or handler changed"

    marker = b"pub(crate) use node_admin::{"
    old_exports, new_exports = original[AUTHORITY], current[AUTHORITY]
    old_start, new_start = old_exports.index(marker), new_exports.index(marker)
    old_end = old_exports.index(b"};", old_start)
    new_end = new_exports.index(b"};", new_start)
    assert old_exports[:old_start] == new_exports[:new_start]
    assert old_exports[old_end:] == new_exports[new_end:]
    old_names = [name.strip() for name in
                 old_exports[old_start + len(marker):old_end].split(b",") if name.strip()]
    new_names = [name.strip() for name in
                 new_exports[new_start + len(marker):new_end].split(b",") if name.strip()]
    assert new_names.count(b"PruneError") == 1
    new_names.remove(b"PruneError")
    assert old_names == new_names, "a sibling re-export changed"

    assert current[MAIN] == expected_main, "ordinary existing test source changed"
    assert pin(original_controls) == {
        "bytes": 24646,
        "sha256": "5562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f",
    }, "the named original four cases do not match the baseline"
    assert current[CONTROLS].startswith(original_controls), "original four cases changed"
    return {"original_body": pin(body), "original_four_cases": pin(original_controls),
            "promoted_four_cases": pin(original_controls), "borrow_operators_removed": 0}


def source_pair(root, from_git):
    base = recipe.driver.resolve(root, ORIGINAL_UNIT)
    original_source = recipe.driver.GitSources(root, base)
    original = {name: original_source.read(name) for name in (NODE, API, AUTHORITY, MAIN)}
    repaired = recipe.driver.resolve(root, REPAIRED_UNIT)
    candidate_source = recipe.driver.GitSources(root, repaired)
    current = {name: candidate_source.read(name) if from_git else (root / name).read_bytes()
               for name in (*original, CONTROLS)}
    return original, current, base, repaired if from_git else None, candidate_source.read(CONTROLS)


def check_with_faults(original, current, expected_main, original_controls):
    facts = check(original, current, expected_main, original_controls)
    positions = {
        "preceding_sibling": (NODE, 0),
        "prune_body": (NODE, current[NODE].index(NOW, current[NODE].index(FUNCTION))
                        + len(NOW) + 1),
        "following_sibling": (NODE, len(current[NODE]) - 2),
        "HTTP_source": (API, len(current[API]) - 2),
        "authority_exports": (AUTHORITY, 0),
        "sibling_reexport": (AUTHORITY, current[AUTHORITY].index(b"NodeRevokeResult,") + 3),
        "ordinary_test_source": (MAIN, 0),
        "original_four_cases": (CONTROLS, 0),
    }
    refused = []
    for label, (name, offset) in positions.items():
        changed = current.copy()
        data = changed[name]
        changed[name] = data[:offset] + bytes([data[offset] ^ 1]) + data[offset + 1:]
        try:
            check(original, changed, expected_main, original_controls)
        except AssertionError:
            refused.append(label)
        else:
            raise AssertionError(f"copied-source mutant was not refused: {label}")
    return facts, refused


def prepare_report(root, destination=None, *, from_git=False):
    if destination is None:
        parent = output_path(root, Path('target/peer_prune_r0757/repair/final/source-receipt')).parent
        work = Path(tempfile.mkdtemp(prefix='git-source-proof-', dir=parent))
        output = work / 'verified.json'
    else:
        output = output_path(root, destination)
        if output.exists() or output.is_symlink():
            raise ValueError('fresh source-preservation receipt required')
        work = Path(tempfile.mkdtemp(prefix='git-source-proof-', dir=output.parent))
    report = {'qualified': False, 'proof_directory': work.relative_to(root).as_posix(),
              'mode': 'named historical Git pair' if from_git else 'current checkout',
              'scope': 'Own source preservation only; copied-source controls are not native tests, '
                       'and historical Git-pair success qualifies no current production or PostgreSQL result.'}
    try:
        original, current, base, repaired, authored = source_pair(root, from_git)
        report.update(base=base, repaired_revision=repaired,
                      current_inputs={name: pin(data) for name, data in current.items()},
                      producer=pin(Path(__file__).read_bytes()))
        reconstruction = recipe.generate(root, (work / 'original.patch').relative_to(root))
        report['source_reconstruction'] = reconstruction
        original_controls = recipe.experiment_source(authored)
        registration = b'\n#[path = "support/admin_prune_retirement.rs"]\nmod admin_prune_retirement;\n'
        expected_main = original[MAIN] + registration
        assert reconstruction['qualified']
        assert reconstruction['before'][MAIN] == pin(original[MAIN])
        assert reconstruction['after'][MAIN] == pin(expected_main)
        assert reconstruction['after'][CONTROLS] == pin(original_controls)
        facts, refused = check_with_faults(original, current, expected_main, original_controls)
        report.update(facts=facts, copied_source_mutants_refused=refused, qualified=True)
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        report['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(report, stream, indent=2)
            stream.write('\n')
    return report


def main(arguments):
    if arguments and (len(arguments) != 2 or arguments[0] != '--from-git'):
        print('usage: prune_source_identity.py [--from-git target/FRESH/source.json]', file=sys.stderr)
        return 2
    try:
        result = prepare_report(ROOT, Path(arguments[1]) if arguments else None, from_git=bool(arguments))
        print(json.dumps(result, sort_keys=True))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'source preservation refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:]))
