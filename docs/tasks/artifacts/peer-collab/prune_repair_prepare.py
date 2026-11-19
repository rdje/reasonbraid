"""Re-derive R0757's declared input bank without earlier input-bank discovery."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import tempfile

import prune_archive_source
import prune_repair_expectation_custody as expectations

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/repair'
BASE = 'acc737450534e13219e241d8576c3763e54e70c0'
ART = 'docs/tasks/artifacts/peer-collab'
ROOT_INPUTS = [
    '.cargo/config.toml', 'Cargo.lock', 'Cargo.toml', 'Makefile',
    'cargo-generate.toml', 'deny.toml', 'docs/book/book.toml',
    'rust-toolchain.toml', 'scripts/project_env.py', 'scripts/run_pg_tests.py',
    'scripts/run_pg_tests.sh', 'scripts/rustdoc_reference.py',
    'scripts/tests/test_pg_runner.py', 'scripts/tests/test_rustdoc_reference.py',
]
MODULE = 'crates/reasonbraid-server/tests/support/admin_prune_retirement.rs'
ARCHIVE = 'target/peer_prune_r0757/repair-source/admin_prune_retirement_baseline.patch'
CHANGED = [
    'crates/reasonbraid-server/src/api.rs',
    'crates/reasonbraid-server/src/authority.rs',
    'crates/reasonbraid-server/src/authority/node_admin.rs',
    'crates/reasonbraid-server/tests/administrative_effects.rs',
]


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def build(expected_source=None):
    if expected_source is not None:
        expectations.verified(ROOT, expected_source)
    tracked = git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'crates', 'migrations')
    names = sorted(set(ROOT_INPUTS) | {name.decode() for name in tracked.split(b'\0') if name})
    assert len(names) == 518
    current = {name: pin((ROOT / name).read_bytes()) for name in names}
    changed = [name for name in names if current[name] != pin(git('show', BASE + ':' + name))]
    assert changed == CHANGED
    current[MODULE] = pin((ROOT / MODULE).read_bytes())
    historical = {name.decode(): pin(git('show', BASE + ':' + name.decode())) for name in
                  git('ls-tree', '-r', '-z', '--name-only', BASE, '--', ART).split(b'\0')
                  if name.endswith(b'.patch') and Path(name.decode()).name != Path(ARCHIVE).name}
    assert len(historical) == 19
    for name, expected in historical.items():
        assert pin((ROOT / name).read_bytes()) == expected, name
    producers = [ART + '/' + name for name in (
        'prune_repair_run_and_collect.py', 'prune_source_identity.py',
        'prune_shared_readbacks.py', 'prune_readbacks.py',
        'duplicate_replay_readbacks.py')]
    original_raw = ROOT / 'target/peer_prune_r0757/command-1.log'
    assert pin(original_raw.read_bytes()) == dict(bytes=852837, sha256='e0cbbbbea3758423bc36897ab08eb62629e0d3875a4cd8ae4aca697826a4a8f1')
    if expected_source is None:
        work = Path(tempfile.mkdtemp(dir=ROOT / 'target', prefix='prune-repair-expectations-'))
        expected_source = expectations.prepare(ROOT, (work / 'source.json').relative_to(ROOT))
    expected = expectations.verified(ROOT, expected_source)['repaired']
    reconstruction = prune_archive_source.prepare(ROOT)
    archive = prune_archive_source.materialize(ROOT, Path(ARCHIVE), reconstruction)
    producer_pins = {name: pin((ROOT / name).read_bytes())
                     for name in producers + list(prune_archive_source.SOURCE_FILES)}
    producer_pins.update(expectations.producer_files(ROOT, expected_source))
    return dict(base=BASE, inputs=dict(sorted(current.items())), historical_producers=historical,
                producers=producer_pins,
                expected_source=expected_source,
                archive=archive,
                expected_suites=[dict(suite='administrative_effects', named_results=expected)],
                qualified_baseline=dict(raw=pin(original_raw.read_bytes())), changed_original_inputs=changed)


def source_only(destination):
    return prune_archive_source.prepare(ROOT, Path(destination))


def expectations_only(destination):
    return expectations.prepare(ROOT, Path(destination))


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check-existing', action='store_true')
    mode.add_argument('--source-only', metavar='target/FRESH/source.json')
    mode.add_argument('--expectations-only', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    if args.source_only is not None:
        print(json.dumps(source_only(args.source_only), sort_keys=True))
        return
    if args.expectations_only is not None:
        print(json.dumps(expectations_only(args.expectations_only), sort_keys=True))
        return
    if args.check_existing:
        bank_path = OUT / 'inputs_qualified.json'
        existing = json.loads((bank_path if bank_path.exists() else OUT / 'inputs.json').read_text())
        expectations.verify_bank(ROOT, existing)
        assert existing == build(existing['expected_source'])
        print('existing bank exactly rederived: source519/history19/expected87')
    else:
        bank = build()
        # A fresh run gets exclusive custody; existing raw evidence is never overwritten.
        OUT.mkdir(exist_ok=False)
        (OUT / 'native').mkdir()
        (OUT / 'inputs.json').write_text(json.dumps(bank, indent=2) + '\n')
        (OUT / 'native/before_runs.json').write_text(json.dumps(sorted(
            path.name for path in (ROOT / 'target/pg-tests').glob('run-*')), indent=2) + '\n')
        print('prepared fresh source519/history19/expected87 custody')


if __name__ == '__main__':
    main()
