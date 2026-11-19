"""Replay DOC0299's current-original four-case prune checkpoint from Git.

Run once from the project launcher. Outputs and proof copies remain on-volume;
all Git apply operations stay inside this repository, with no nested Git repo.
"""
import ast
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys

import admin_node_projection as source_preparation
import prune_baseline_outputs as baseline_outputs

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757'
BASE = '7ed2424c397d5a3c2c771961148aa58404a900c1'
ARTIFACTS = 'docs/tasks/artifacts/peer-collab'
ARCHIVE = 'target/peer_prune_r0757/admin_prune_retirement_baseline.patch'
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
MODULE = 'crates/reasonbraid-server/tests/support/admin_prune_retirement.rs'
PROJECTION = ARTIFACTS + '/prune_baseline_projection.py'
READER = ARTIFACTS + '/prune_readbacks.py'


def pin(data):
    return {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def directory(path):
    current = ROOT
    for part in path.relative_to(ROOT).parts:
        current /= part
        current.mkdir(mode=0o700, exist_ok=True)
        info = current.lstat()
        assert stat.S_ISDIR(info.st_mode) and info.st_dev == ROOT.stat().st_dev
        assert not os.path.lexists(current / '.git'), 'nested Git boundary'


def save(name, data):
    (OUT / name).write_text(json.dumps(data, indent=2) + '\n')


def apply_four(archive, proof, original_main, expected_main, module, expected_module):
    directory(proof / Path(MAIN).parent)
    (proof / MAIN).write_bytes(original_main)
    results = []
    for flags in (['--check'], [], ['--reverse', '--check'], ['--reverse']):
        argv = ['git', 'apply', '--directory=' + proof.relative_to(ROOT).as_posix(), *flags, archive]
        child = subprocess.run(argv, cwd=ROOT, capture_output=True, text=True)
        results.append({'argv': argv, 'returncode': child.returncode,
                        'stdout': child.stdout, 'stderr': child.stderr})
        assert child.returncode == 0, results[-1]
        if not flags:
            assert (proof / MAIN).read_bytes() == expected_main
            assert (proof / module).read_bytes() == expected_module
    assert (proof / MAIN).read_bytes() == original_main and not (proof / module).exists()
    return results


def main():
    assert git('rev-parse', 'HEAD').decode().strip() == BASE
    assert not OUT.exists() and not (ROOT / MODULE).exists() and not (ROOT / ARCHIVE).exists()
    directory(OUT)
    original_controls, regenerated = source_preparation.reconstruct_original(
        ROOT, (OUT / 'r0747_original.patch').relative_to(ROOT))
    (OUT / 'r0747_original_controls.rs').write_bytes(original_controls)
    save('original_mechanics.json', regenerated['mechanics'])
    save('original_source_regeneration.json', regenerated)
    subprocess.run(['python3', '-B', PROJECTION], cwd=ROOT, check=True)
    unformatted = (OUT / 'candidate.rs').read_bytes()
    (OUT / 'candidate_unformatted.rs').write_bytes(unformatted)
    subprocess.run(['rustfmt', '--edition', '2021', str(OUT / 'candidate.rs')], cwd=ROOT, check=True)
    candidate = (OUT / 'candidate.rs').read_bytes()
    projection = json.loads((OUT / 'projection.json').read_text())
    tree = ast.parse((ROOT / PROJECTION).read_text())
    definitions = [node for node in tree.body if isinstance(node, ast.FunctionDef)]
    helpers = {'re': re}
    exec(compile(ast.Module(body=definitions, type_ignores=[]), '<projection-helpers>', 'exec'), helpers)
    for marker, expected in projection['common_helpers'].items():
        assert hashlib.sha256(helpers['block'](candidate.decode(), marker).encode()).hexdigest() == expected, marker
    assert candidate.count(b'#[tokio::test]') == 4
    assert b'ADMIN_PRUNE_JSON' in candidate and b'"min_age_seconds"' in candidate
    assert not re.search(rb'#\[\s*(?:allow|ignore)\b|Verb::|BudgetDimensions|original_reservation', candidate)

    # Re-derive the exact frozen input membership from named Git source paths
    # and explicit runtime roots. It is not a transitive-toolchain census.
    root_inputs = [
        '.cargo/config.toml',
        'Cargo.lock',
        'Cargo.toml',
        'Makefile',
        'cargo-generate.toml',
        'deny.toml',
        'docs/book/book.toml',
        'rust-toolchain.toml',
        'scripts/project_env.py',
        'scripts/run_pg_tests.py',
        'scripts/run_pg_tests.sh',
        'scripts/rustdoc_reference.py',
        'scripts/tests/test_pg_runner.py',
        'scripts/tests/test_rustdoc_reference.py',
    ]
    tracked = git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'crates', 'migrations')
    names = sorted(set(root_inputs) | {name.decode() for name in tracked.split(b'\0') if name})
    original_inputs = {}
    for name in names:
        data = (ROOT / name).read_bytes()
        assert data == git('show', BASE + ':' + name), name
        original_inputs[name] = pin(data)
    historical = {name: pin((ROOT / name).read_bytes()) for name in
                  git('ls-files', ARTIFACTS).decode().splitlines() if name.endswith('.patch')}
    for name, expected in historical.items():
        assert pin(git('show', BASE + ':' + name)) == expected, name
    save('original_inputs.json', {'base': BASE, 'inputs': original_inputs,
                                 'historical_producers': historical})
    for name in (MAIN, 'crates/reasonbraid-server/src/authority/node_admin.rs',
                 'crates/reasonbraid-server/src/api.rs', 'crates/reasonbraid-server/src/authority.rs'):
        destination = OUT / 'original' / name
        directory(destination.parent)
        destination.write_bytes((ROOT / name).read_bytes())
    original_main = (ROOT / MAIN).read_bytes()
    registration = b'\n#[path = "support/admin_prune_retirement.rs"]\nmod admin_prune_retirement;\n'
    new_main = original_main + registration
    prior_expected = json.loads((ROOT / ARTIFACTS / 'duplicate_replay_repaired_expected_results.json').read_text())
    outputs = baseline_outputs.write_outputs(ROOT, Path(ARCHIVE), original_main, candidate, prior_expected)
    published = (ROOT / ARCHIVE).read_bytes()
    mechanics = apply_four(ARCHIVE, OUT / 'candidate_replay', original_main, new_main, MODULE, candidate)
    save('candidate_mechanics.json', mechanics)
    expected = outputs['expected']
    # Install only after all source/patch checks; preserve the original bytes
    # and full bank for interrupted-session recovery or the public reverse.
    with (ROOT / MODULE).open('xb') as output:
        output.write(candidate)
    assert (ROOT / MAIN).read_bytes() == original_main
    (ROOT / MAIN).write_bytes(new_main)
    inputs = dict(original_inputs)
    inputs[MAIN] = pin(new_main)
    inputs[MODULE] = pin(candidate)
    bank = {'base': BASE, 'inputs': inputs, 'historical_producers': historical,
            'expected_suites': [{'suite': 'administrative_effects', 'named_results': expected}],
            'archive': {'path': ARCHIVE, **pin(published)},
            'producers': {name: pin((ROOT / name).read_bytes()) for name in (PROJECTION, READER,
                          ARTIFACTS + '/prune_baseline_setup_from_git.py') + baseline_outputs.SOURCE_FILES},
            'projection': projection, 'candidate': pin(candidate),
            'scope': 'recorded own runtime/direct inputs; only test registration and new four-case module differ'}
    save('baseline_inputs.json', bank)
    save('before_runs.json', sorted(path.name for path in (ROOT / 'target/pg-tests').glob('run-*')))
    print('original inputs', len(original_inputs), 'candidate', len(inputs), 'history', len(historical),
          'expected native82 pass/two desired failures; production unchanged')


def source_only(destination):
    return baseline_outputs.prepare(ROOT, Path(destination))


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--source-only':
        raise SystemExit(source_preparation.run_cli(source_only, sys.argv[2]))
    if len(sys.argv) != 1:
        print('usage: ' + Path(__file__).name + ' [--source-only target/FRESH/source.json]', file=sys.stderr)
        raise SystemExit(2)
    main()
