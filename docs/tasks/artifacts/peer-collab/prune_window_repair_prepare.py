"""Freeze original8948249a and seal the bounded R0758 candidate, without cache discovery."""
from pathlib import Path
import argparse
import hashlib
import json
import re
import subprocess
import sys
import tempfile

import prune_window_archive_source as archive_source

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/repair'
BASE = '8948249acc59898d52f86aa0d8b7e65640a2c6ca'
ART = 'docs/tasks/artifacts/peer-collab'
ARCHIVE = 'target/peer_prune_window_r0758/repair-source/prune_window_original.patch'
MODULE = 'crates/reasonbraid-server/tests/support/prune_window.rs'
ROOT_INPUTS = [
    '.cargo/config.toml', 'Cargo.lock', 'Cargo.toml', 'Makefile',
    'cargo-generate.toml', 'deny.toml', 'docs/book/book.toml',
    'rust-toolchain.toml', 'scripts/project_env.py', 'scripts/run_pg_tests.py',
    'scripts/run_pg_tests.sh', 'scripts/rustdoc_reference.py',
    'scripts/tests/test_pg_runner.py', 'scripts/tests/test_rustdoc_reference.py',
]
CHANGED = ['crates/reasonbraid-server/src/api.rs',
           'crates/reasonbraid-server/src/authority/node_admin.rs',
           'crates/reasonbraid-server/tests/node_inbox.rs']


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def check(pins):
    for name, expected in pins.items():
        assert pin((ROOT / name).read_bytes()) == expected, name


def capture_sources():
    return dict(archive_source.producer_inputs(ROOT),
        **{Path(__file__).relative_to(ROOT).as_posix(): pin(Path(__file__).read_bytes())})


def historical_inputs():
    names = [name.decode() for name in git('ls-tree', '-r', '-z', '--name-only', BASE, '--', ART).split(b'\0')
             if name.endswith(b'.patch')]
    selected = [name for name in names if Path(name).name == 'prune_window_original.patch']
    assert len(names) == len(set(names)) == 21 and len(selected) == 1, 'twenty-one historical archives with one prune-window entry required'
    return {name: pin(git('show', BASE + ':' + name)) for name in names if name != selected[0]}


def verify_capture(original, regeneration):
    assert original['archive_source_inputs'] == capture_sources()
    assert archive_source.materialize(ROOT, Path(original['archive']['path']), regeneration, 'published') == original['archive']
    module = archive_source.original_module(ROOT, regeneration)
    assert archive_source.archive_path(ROOT, original['matched_original_module']).read_bytes() == module


def freeze():
    assert not OUT.exists(), 'preserve existing custody; own a separate replay'
    names = sorted(set(ROOT_INPUTS) | {name.decode() for name in
        git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'crates', 'migrations').split(b'\0') if name})
    inputs = {name: pin(git('show', BASE + ':' + name)) for name in names}
    archives = historical_inputs()
    assert len(inputs) == 519 and len(archives) == 20
    check(inputs)
    check(archives)
    assert not (ROOT / MODULE).exists()
    OUT.mkdir(parents=True)
    (OUT / 'native').mkdir()
    regeneration = archive_source.prepare(ROOT, (OUT / 'archive_source_regeneration.json').relative_to(ROOT))
    archive = archive_source.materialize(ROOT, Path(ARCHIVE), regeneration, 'published')
    matched = archive_source.retain(ROOT, (OUT / 'matched_original_module.rs').relative_to(ROOT),
        archive_source.original_module(ROOT, regeneration))
    archives[archive['path']] = {key: archive[key] for key in ('bytes', 'sha256')}
    (OUT / 'original_inputs.json').write_text(json.dumps(dict(base=BASE, inputs=inputs,
        historical_producers=archives, archive=archive, matched_original_module=matched,
        archive_source_inputs=capture_sources()), indent=2) + '\n')
    print('Frozen original519/history21 Git-exact at8948249a; no temporary module')


def seal():
    original = json.loads((OUT / 'original_inputs.json').read_text())
    verify_capture(original, json.loads((OUT / 'archive_source_regeneration.json').read_text()))
    candidate = {name: pin((ROOT / name).read_bytes()) for name in original['inputs']}
    assert sorted(name for name in candidate if candidate[name] != original['inputs'][name]) == CHANGED
    candidate[MODULE] = pin((ROOT / MODULE).read_bytes())
    check(original['historical_producers'])
    producers = {p.relative_to(ROOT).as_posix(): pin(p.read_bytes()) for p in
                 (ROOT / ART).glob('prune_window_repair_*.py')}
    for name in ('prune_window_readbacks.py', 'prune_window_expected.json',
                 'prune_window_repair_expected.json', 'prune_window_repair_library_expected.json'):
        producers[ART + '/' + name] = pin((ROOT / ART / name).read_bytes())
    producers.update(capture_sources())
    for name in ('archive_source_regeneration.json', 'matched_original_module.rs', 'original_inputs.json'):
        producers[(OUT / name).relative_to(ROOT).as_posix()] = pin((OUT / name).read_bytes())
    expected = json.loads((ROOT / ART / 'prune_window_repair_expected.json').read_text())
    assert [row['suite'] for row in expected] == ['node_inbox', 'node_work', 'administrative_effects']
    assert [len(row['named_results']) for row in expected] == [21, 28, 87]
    assert all(set(row['named_results'].values()) == {'ok'} for row in expected)
    bank = dict(base=BASE, inputs=dict(sorted(candidate.items())), original_inputs=original['inputs'],
                historical_producers=original['historical_producers'], producers=producers,
                expected_suites=expected, changed_original_inputs=CHANGED,
                source_identity=dict(path='target/peer_prune_window_r0758/repair/source_identity.json',
                    **pin((OUT / 'source_identity.json').read_bytes())),
                original_native=dict(path='target/peer_prune_window_r0758/original/command-1.log',
                    bytes=137509, sha256='9bf0de505ba71a05b5d655ca8453d2023dc5621801aa2a7b2b5e5a803010e480'))
    assert not (OUT / 'inputs.json').exists()
    (OUT / 'inputs.json').write_text(json.dumps(bank, indent=2) + '\n')
    (OUT / 'native/before_runs.json').write_text(json.dumps(sorted(
        p.name for p in (ROOT / 'target/pg-tests').glob('run-*')), indent=2) + '\n')
    print('Sealed candidate520/history21; expected native136 across three suites')


def expected():
    path = ROOT / ART / 'prune_window_repair_expected.json'
    library_path = ROOT / ART / 'prune_window_repair_library_expected.json'
    assert not path.exists() and not library_path.exists()
    names = json.loads(git('show', BASE + ':' + ART + '/prune_window_expected.json'))
    inbox = {name: 'ok' for name in names}
    inbox.update({'prune_window::h_supported_bc_window': 'ok', 'prune_window::i_store_boundary_codec': 'ok'})
    adjacent = json.loads(git('show', BASE + ':' + ART + '/prune_adjacent_expected_results.json'))
    work = next(row['named_results'] for row in adjacent if row['suite'] == 'node_work')
    effects = json.loads(git('show', BASE + ':' + ART + '/prune_repaired_expected_results.json'))
    path.write_text(json.dumps([dict(suite=suite, named_results=values) for suite, values in
        [('node_inbox', inbox), ('node_work', work), ('administrative_effects', effects)]], indent=2) + '\n')
    # This is the previously qualified full library corpus, not a fresh test run.
    prior = json.loads((ROOT / 'target/peer_prune_r0757/repair/library_expected.json').read_text())
    raw = (ROOT / prior['path']).read_bytes()
    assert pin(raw) == {key: prior[key] for key in ('bytes', 'sha256')}
    observed = dict(re.findall(rb'^test (\S+) \.\.\. (ok|FAILED|ignored)(?:,.*)?$', raw, re.M))
    observed = {name.decode(): result.decode() for name, result in observed.items()}
    assert observed == prior['named_results'] and len(observed) == 297
    unit = 'authority::node_admin::prune_window_tests::cutoff_checks_ranges_and_preserves_the_finite_timestamp_edges'
    assert unit not in observed
    observed[unit] = 'ok'
    library_path.write_text(json.dumps(dict(named_results=observed, new_unit=unit,
        prior_native=dict(path=prior['path'], **pin(raw))), indent=2) + '\n')
    print('Expected136 PG names and298 library names (297 qualified prior plus one range-edge unit)')


def source_only(destination):
    output = archive_source.output_path(ROOT, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh repair capture source receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-window-capture-'))
    receipt = {'qualified': False, 'work': work.relative_to(ROOT).as_posix(),
        'scope': 'Archive and matched-original module capture only; no full input bank, source inverse, Rust or PostgreSQL execution.'}
    try:
        sources = capture_sources()
        receipt['source_inputs'] = sources
        regeneration = archive_source.prepare(ROOT, (work / 'archive.json').relative_to(ROOT))
        receipt['archive_source'] = regeneration
        archive = archive_source.materialize(ROOT, (work / 'original.patch').relative_to(ROOT), regeneration, 'published')
        matched = archive_source.retain(ROOT, (work / 'matched_original_module.rs').relative_to(ROOT),
            archive_source.original_module(ROOT, regeneration))
        receipt.update(archive=archive, matched_original_module=matched)
        verify_capture({'archive_source_inputs': sources, 'archive': archive, 'matched_original_module': matched}, regeneration)
        receipt['qualified'] = True
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def main(arguments=None):
    commands = {'freeze': freeze, 'expected': expected, 'seal': seal}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', nargs='?', choices=commands)
    parser.add_argument('--source-only', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    if args.source_only is not None:
        if args.command is not None:
            parser.error('choose a repair command or --source-only')
        try:
            print(json.dumps(source_only(args.source_only), sort_keys=True))
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'repair capture source preparation refused: {error}', file=sys.stderr)
            return 1
        return 0
    if args.command is None:
        parser.error('a repair command or --source-only is required')
    return commands[args.command]() or 0


if __name__ == '__main__':
    raise SystemExit(main())
