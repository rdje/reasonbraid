"""R0759: preserve the named original inputs before the caller repair."""
from pathlib import Path
import hashlib
import json
import subprocess


ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/repair'
BASE = 'aa553522c2413e92e2b1c84ea571fd132e52d2c9'
BASELINE = ROOT / 'target/peer_adjud_r0759/original'
ART = 'docs/tasks/artifacts/peer-collab'
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
BASELINE_MODULE = 'crates/reasonbraid-server/tests/support/admin_adjudication_retirement_baseline.rs'
MODULE = 'crates/reasonbraid-server/tests/support/admin_adjudication_retirement.rs'
ARCHIVE = ART + '/admin_adjudication_retirement_baseline.patch'
CHANGED = (
    'crates/reasonbraid-server/src/authority/node_admin.rs',
    'crates/reasonbraid-server/src/authority.rs',
    'crates/reasonbraid-server/src/api.rs',
    MAIN,
)
ROOT_INPUTS = (
    '.cargo/config.toml', 'Cargo.lock', 'Cargo.toml', 'Makefile',
    'cargo-generate.toml', 'deny.toml', 'docs/book/book.toml',
    'rust-toolchain.toml', 'scripts/project_env.py', 'scripts/run_pg_tests.py',
    'scripts/run_pg_tests.sh', 'scripts/rustdoc_reference.py',
    'scripts/tests/test_pg_runner.py', 'scripts/tests/test_rustdoc_reference.py',
)


def pin(raw):
    return {'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def main():
    assert git('rev-parse', 'HEAD').decode().strip() == BASE
    assert not OUT.exists() and not (ROOT / MODULE).exists()
    assert not (ROOT / BASELINE_MODULE).exists()
    tracked = git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'crates', 'migrations')
    names = sorted(set(ROOT_INPUTS) | {name.decode() for name in tracked.split(b'\0') if name})
    prior = json.loads((BASELINE / 'original_inputs.json').read_text())
    assert set(names) == set(prior['inputs'])
    inputs = {}
    for name in names:
        raw = (ROOT / name).read_bytes()
        assert raw == git('show', BASE + ':' + name), name
        assert pin(raw) == prior['inputs'][name], name
        inputs[name] = pin(raw)
    historical = {}
    for raw_name in git('ls-tree', '-r', '-z', '--name-only', BASE, '--', ART).split(b'\0'):
        if not raw_name.endswith(b'.patch'):
            continue
        name = raw_name.decode()
        raw = (ROOT / name).read_bytes()
        assert raw == git('show', BASE + ':' + name), name
        historical[name] = pin(raw)

    native = json.loads((BASELINE / 'final_verified.json').read_text())
    assert native['returncode'] == 0 and native['original_source_restored'] == len(inputs)
    assert json.loads((BASELINE / 'tool_result.json').read_text())['consumed'] is True
    archive = (ROOT / ARCHIVE).read_bytes()
    assert pin(archive) == {key: native['archive'][key] for key in ('bytes', 'sha256')}
    assert historical[ARCHIVE] == pin(archive)

    OUT.mkdir(mode=0o700)
    source = Path(__file__).read_bytes()
    (OUT / 'prepare_producer.py').write_bytes(source)
    for name in CHANGED:
        path = OUT / 'original_tree' / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(git('show', BASE + ':' + name))
    original = {
        'base': BASE,
        'inputs': inputs,
        'historical_producers': historical,
        'prepare_producer': pin(source),
        'qualified_baseline_bank': pin((BASELINE / 'baseline_inputs.json').read_bytes()),
        'qualified_baseline_final': pin((BASELINE / 'final_verified.json').read_bytes()),
        'archive': {'path': ARCHIVE, **pin(archive)},
    }
    (OUT / 'original_inputs.json').write_text(json.dumps(original, indent=2) + '\n')
    proof = OUT / 'baseline_replay'
    path = proof / MAIN
    path.parent.mkdir(parents=True)
    old_main = git('show', BASE + ':' + MAIN)
    path.write_bytes(old_main)
    operations = []
    for flags in (['--check'], [], ['--reverse', '--check'], ['--reverse']):
        command = ['git', 'apply', '--directory=' + proof.relative_to(ROOT).as_posix(), *flags, ARCHIVE]
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        operations.append({'command': command, 'returncode': result.returncode,
                           'stdout': result.stdout, 'stderr': result.stderr})
        (OUT / 'baseline_replay_operations.json').write_text(json.dumps(operations, indent=2) + '\n')
        assert result.returncode == 0
        if not flags:
            payload = (proof / BASELINE_MODULE).read_bytes()
            expected = json.loads((BASELINE / 'baseline_inputs.json').read_text())['inputs'][BASELINE_MODULE]
            assert pin(payload) == expected and payload == (BASELINE / 'candidate.rs').read_bytes()
            (OUT / 'original_four_cases.rs').write_bytes(payload)
    assert path.read_bytes() == old_main and not (proof / BASELINE_MODULE).exists()
    assert Path(__file__).read_bytes() == source
    for name, expected in inputs.items():
        assert pin((ROOT / name).read_bytes()) == expected, name
    report = {'returncode': 0, 'original_inputs': len(inputs),
              'historical_producers': len(historical), 'public_git_operations': len(operations),
              'original_four_cases': pin((OUT / 'original_four_cases.rs').read_bytes()),
              'scope': 'original-source capture and copied baseline replay; no repair or new native outcome'}
    (OUT / 'prepared_original.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
