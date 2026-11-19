"""Freeze unchanged R0757 runtime inputs and prior adjacent populations for DOC0301."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess

import prune_archive_source

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'
BASE = '2fe5fa14a27ae1bddad5a7011738f4f52d029841'
ART = 'docs/tasks/artifacts/peer-collab'
ARCHIVE = 'target/peer_prune_r0757/adjacent-source/admin_prune_retirement_baseline.patch'
ROOT_INPUTS = [
    '.cargo/config.toml', 'Cargo.lock', 'Cargo.toml', 'Makefile',
    'cargo-generate.toml', 'deny.toml', 'docs/book/book.toml',
    'rust-toolchain.toml', 'scripts/project_env.py', 'scripts/run_pg_tests.py',
    'scripts/run_pg_tests.sh', 'scripts/rustdoc_reference.py',
    'scripts/tests/test_pg_runner.py', 'scripts/tests/test_rustdoc_reference.py',
]


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def archive_inputs():
    names = [name.decode() for name in
        git('ls-tree', '-r', '-z', '--name-only', BASE, '--', ART).split(b'\0') if name.endswith(b'.patch')]
    selected = [name for name in names if Path(name).name == Path(ARCHIVE).name]
    assert len(names) == len(set(names)) == 20 and len(selected) == 1, 'exact original twenty-archive membership required'
    # The old path is metadata only: do not retrieve its generated Git blob.
    archives = {name: pin(git('show', BASE + ':' + name)) for name in names if name != selected[0]}
    reconstruction = prune_archive_source.prepare(ROOT)
    archive = prune_archive_source.materialize(ROOT, Path(ARCHIVE), reconstruction)
    assert archive['path'] not in archives
    archives[archive['path']] = {key: archive[key] for key in ('bytes', 'sha256')}
    return archives, archive, reconstruction['producer_inputs']


def prepare_full_bank():
    assert not OUT.exists(), 'preserve existing custody; use a separately owned replay'
    names = sorted(set(ROOT_INPUTS) | {name.decode() for name in
        git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'crates', 'migrations').split(b'\0') if name})
    inputs = {}
    for name in names:
        data = (ROOT / name).read_bytes()
        assert data == git('show', BASE + ':' + name), name
        inputs[name] = pin(data)
    component = ROOT / 'target/peer_prune_r0757/repair'
    bank = json.loads((component / 'inputs_qualified.json').read_text())
    assert inputs == bank['inputs'] and len(inputs) == 519
    archives, archive, archive_sources = archive_inputs()
    assert len(archives) == 20
    for name, expected in archives.items():
        assert pin((ROOT / name).read_bytes()) == expected, name
    previous = ROOT / 'target/peer_duplicate_replay_r0756/adjacent'
    old = json.loads((previous / 'verified.json').read_text())
    assert old['consumed_driver_exit'] == 0 and old['adjacent_passed'] == 220
    prior = []
    for index, row in enumerate(old['adjacent'], 1):
        path = previous / f'command-{index}.log'
        assert pin(path.read_bytes()) == row['raw']
        source = f'crates/reasonbraid-server/tests/{row["suite"]}.rs'
        previous_bank = json.loads((previous / 'inputs.json').read_text())
        assert inputs[source] == previous_bank['inputs'][source]
        prior.append(dict(suite=row['suite'], summary=row['summary'], named_results=row['named_results'],
                          previous_raw=dict(path=path.relative_to(ROOT).as_posix(), **row['raw'])))
    assert len(prior) == 9 and sum(len(row['named_results']) for row in prior) == 220
    OUT.mkdir()
    (OUT / 'source_inputs.json').write_text(json.dumps(dict(base=BASE, inputs=inputs, historical_producers=archives,
        archive=archive, archive_source_inputs=archive_sources,
        focused_bank=dict(path=(component / 'inputs_qualified.json').relative_to(ROOT).as_posix(), **pin((component / 'inputs_qualified.json').read_bytes())),
        focused_signoff=dict(path=(component / 'signoff_verified.json').relative_to(ROOT).as_posix(), **pin((component / 'signoff_verified.json').read_bytes())),
        prior_verification=dict(path=(previous / 'verified.json').relative_to(ROOT).as_posix(), **pin((previous / 'verified.json').read_bytes()))), indent=2) + '\n')
    (OUT / 'prior_suites.json').write_text(json.dumps(prior, indent=2) + '\n')
    print('Frozen519 Git-exact runtime inputs/20 archives; prior nine actual suites220 exact source/names/raw')


def source_only(destination):
    return prune_archive_source.prepare(ROOT, Path(destination))


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-only', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    if args.source_only is not None:
        print(json.dumps(source_only(args.source_only), sort_keys=True))
    else:
        prepare_full_bank()


if __name__ == '__main__':
    main()
