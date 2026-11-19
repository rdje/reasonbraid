"""DOC0302 original-window custody, public replay, and source restoration.

Run through scripts/project_env.py. No foreign workspace or runner mutation.
The separate reader qualifies actual HTTP/storage outcomes, never just failure.
"""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import sys

import prune_window_archive_source as archive_source
import prune_window_original_expectations as expectations

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/original'
BASE = '9adcbfa8c0d0ad66c2155def2884bbacd12b1c45'
ART = 'docs/tasks/artifacts/peer-collab'
PATCH = 'target/peer_prune_window_r0758/archive-source/prune_window_original.patch'
TEST = 'crates/reasonbraid-server/tests/node_inbox.rs'
MODULE = 'crates/reasonbraid-server/tests/support/prune_window.rs'
ROOT_INPUTS = [
    '.cargo/config.toml', 'Cargo.lock', 'Cargo.toml', 'Makefile',
    'cargo-generate.toml', 'deny.toml', 'docs/book/book.toml',
    'rust-toolchain.toml', 'scripts/project_env.py', 'scripts/run_pg_tests.py',
    'scripts/run_pg_tests.sh', 'scripts/rustdoc_reference.py',
    'scripts/tests/test_pg_runner.py', 'scripts/tests/test_rustdoc_reference.py',
]


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def git(*args, cwd=ROOT):
    return subprocess.check_output(['git', *args], cwd=cwd)


def save(name, value):
    (OUT / name).write_text(json.dumps(value, indent=2) + '\n')


def original():
    names = sorted(set(ROOT_INPUTS) | {name.decode() for name in
        git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'crates', 'migrations').split(b'\0') if name})
    return {name: pin(git('show', BASE + ':' + name)) for name in names}


def check_current(bank):
    for name, expected in bank.items():
        assert pin((ROOT / name).read_bytes()) == expected, name


def archive_path(bank):
    return archive_source.archive_path(ROOT, bank['archive'])


def freeze():
    assert not OUT.exists(), 'preserve existing custody; separately own any replay'
    inputs = original()
    assert len(inputs) == 519
    check_current(inputs)
    assert not (ROOT / MODULE).exists()
    archives = {name.decode(): pin(git('show', BASE + ':' + name.decode())) for name in
        git('ls-tree', '-r', '-z', '--name-only', BASE, '--', ART).split(b'\0') if name.endswith(b'.patch')}
    assert len(archives) == 20
    check_current(archives)
    OUT.mkdir(parents=True)
    save('original_inputs.json', dict(base=BASE, inputs=inputs, historical_producers=archives))
    save('before_runs.json', sorted(p.name for p in (ROOT / 'target/pg-tests').glob('run-*')))
    print('Frozen Git-exact original519 and historical20; temporary module absent')


def seal():
    assert not (OUT / 'inputs.json').exists(), 'preserve existing native bank'
    bank = json.loads((OUT / 'original_inputs.json').read_text())
    originals = bank['inputs']
    assert original() == originals
    candidate = {name: pin((ROOT / name).read_bytes()) for name in originals}
    candidate[MODULE] = pin((ROOT / MODULE).read_bytes())
    assert {name for name in originals if originals[name] != candidate[name]} == {TEST}
    check_current(bank['historical_producers'])
    proof = OUT / 'public_replay'
    assert not proof.exists(), 'preserve existing public replay custody'
    expected_source = expectations.prepare(ROOT, (OUT / 'expected_source.json').relative_to(ROOT))
    regeneration_path = OUT / 'archive_source_regeneration.json'
    regeneration = archive_source.prepare(ROOT, regeneration_path.relative_to(ROOT))
    archive = archive_source.materialize(ROOT, Path(PATCH), regeneration, 'executed')
    # A fresh same-project proof directory has no .git and no foreign-repo writes.
    (proof / Path(TEST).parent).mkdir(parents=True)
    (proof / Path(MODULE).parent).mkdir(parents=True, exist_ok=True)
    (proof / TEST).write_bytes(git('show', BASE + ':' + TEST))
    operations = []
    for args in [('apply', '--check'), ('apply',), ('apply', '--reverse', '--check'),
                 ('apply', '--reverse'), ('apply', '--check'), ('apply',)]:
        command = ['git', *args, '--directory=' + proof.relative_to(ROOT).as_posix(), archive['path']]
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        operations.append(dict(command=command, returncode=result.returncode,
                               stdout=result.stdout, stderr=result.stderr))
        assert result.returncode == 0, result.stderr
        if args == ('apply', '--reverse'):
            assert pin((proof / TEST).read_bytes()) == originals[TEST]
            assert not (proof / MODULE).exists()
        elif args == ('apply',):
            assert pin((proof / TEST).read_bytes()) == candidate[TEST]
            assert pin((proof / MODULE).read_bytes()) == candidate[MODULE]
    producers = {p.relative_to(ROOT).as_posix(): pin(p.read_bytes()) for p in
                 (ROOT / ART).glob('prune_window_*.py')}
    producers.update(expectations.producer_files(ROOT, expected_source))
    producers.update(archive_source.producer_inputs(ROOT))
    producers[regeneration_path.relative_to(ROOT).as_posix()] = pin(regeneration_path.read_bytes())
    bank.update(inputs=candidate, original_inputs=originals, producers=producers,
                archive=archive,
                expected_source=expected_source,
                expected_suites=[dict(suite='node_inbox', named_results=expectations.verified(ROOT, expected_source))])
    save('public_replay.json', operations)
    save('inputs.json', bank)
    print('Sealed520 candidate inputs; narrow archive six public operations0')


def restore():
    bank = json.loads((OUT / ('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())
    expectations.verify_bank(ROOT, bank)
    check_current(bank['inputs'])
    check_current(bank['producers'])
    check_current(bank['historical_producers'])
    archive_path(bank)
    patch = bank['archive']['path']
    operations = []
    for args in [('apply', '--reverse', '--check'), ('apply', '--reverse')]:
        result = subprocess.run(['git', *args, patch], cwd=ROOT, capture_output=True, text=True)
        operations.append(dict(command=['git', *args, patch], returncode=result.returncode,
                               stdout=result.stdout, stderr=result.stderr))
        assert result.returncode == 0, result.stderr
    check_current(bank['original_inputs'])
    assert not (ROOT / MODULE).exists()
    assert not git('diff', '--', 'crates', 'migrations')
    save('restored.json', dict(original_inputs=len(bank['original_inputs']), temporary_module_absent=True,
                               operations=operations, archive=bank['archive']))
    print('Original519 restored exactly; no crates/migrations diff or temporary module')


def source_only(destination):
    return archive_source.prepare(ROOT, Path(destination))


def main(arguments=None):
    commands = {'freeze': freeze, 'seal': seal, 'restore': restore}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', nargs='?', choices=commands)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--source-only', metavar='target/FRESH/source.json')
    modes.add_argument('--expectations-only', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    if args.source_only is not None or args.expectations_only is not None:
        if args.command is not None:
            parser.error('choose a checkpoint command or one bounded source mode')
        try:
            result = (source_only(args.source_only) if args.source_only is not None
                      else expectations.prepare(ROOT, args.expectations_only))
            print(json.dumps(result, sort_keys=True))
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'checkpoint source preparation refused: {error}', file=sys.stderr)
            return 1
        return 0
    if args.command is None:
        parser.error('a checkpoint command or bounded source mode is required')
    return commands[args.command]() or 0


if __name__ == '__main__':
    raise SystemExit(main())
