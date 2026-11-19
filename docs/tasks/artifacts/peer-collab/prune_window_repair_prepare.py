"""Freeze original8948249a and seal the bounded R0758 candidate, without cache discovery."""
from pathlib import Path
import argparse
import hashlib
import json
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
EXPECTED_SCOPE = 'Source-derived PG and authenticated retained-library expectation metadata only; no new Rust/PG result or full seal.'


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
    assert not (OUT / 'inputs.json').exists(), 'preserve the existing native input bank'
    original = json.loads((OUT / 'original_inputs.json').read_text())
    verify_capture(original, json.loads((OUT / 'archive_source_regeneration.json').read_text()))
    candidate = {name: pin((ROOT / name).read_bytes()) for name in original['inputs']}
    assert sorted(name for name in candidate if candidate[name] != original['inputs'][name]) == CHANGED
    candidate[MODULE] = pin((ROOT / MODULE).read_bytes())
    check(original['historical_producers'])
    producers = {p.relative_to(ROOT).as_posix(): pin(p.read_bytes()) for p in
                 (ROOT / ART).glob('prune_window_repair_*.py')}
    producers.update(capture_sources())
    for name in ('archive_source_regeneration.json', 'matched_original_module.rs', 'original_inputs.json'):
        producers[(OUT / name).relative_to(ROOT).as_posix()] = pin((OUT / name).read_bytes())
    import prune_window_expectation_custody as expectations
    expected_source = expectations.prepare(ROOT, (OUT / 'expectation_custody.json').relative_to(ROOT))
    expected = expectations.verified(ROOT, expected_source)['pg']
    producers.update(expectations.producer_files(ROOT, expected_source))
    import rust_gate_expected_sources as rust_source
    rust_expected_source = rust_source.prepare(ROOT, (OUT / 'rust_expected_source.json').relative_to(ROOT))
    rust_expected = rust_source.verified(ROOT, rust_expected_source)
    assert rust_expected == expectations.verified(ROOT, expected_source)['library']
    producers.update(rust_source.producer_files(ROOT, rust_expected_source))
    bank = dict(base=BASE, inputs=dict(sorted(candidate.items())), original_inputs=original['inputs'],
                historical_producers=original['historical_producers'], producers=producers,
                expected_suites=expected, expected_source=expected_source,
                rust_expected=rust_expected['named_results'], rust_expected_source=rust_expected_source,
                changed_original_inputs=CHANGED,
                source_identity=dict(path='target/peer_prune_window_r0758/repair/source_identity.json',
                    **pin((OUT / 'source_identity.json').read_bytes())),
                original_native=dict(path='target/peer_prune_window_r0758/original/command-1.log',
                    bytes=137509, sha256='9bf0de505ba71a05b5d655ca8453d2023dc5621801aa2a7b2b5e5a803010e480'))
    expectations.verify_bank(ROOT, bank)
    rust_source.verify_bank(ROOT, bank)
    (OUT / 'inputs.json').write_text(json.dumps(bank, indent=2) + '\n')
    (OUT / 'native/before_runs.json').write_text(json.dumps(sorted(
        p.name for p in (ROOT / 'target/pg-tests').glob('run-*')), indent=2) + '\n')
    print('Sealed candidate520/history21; expected native136 across three suites')


def expected_only(destination):
    # Archive-only capture does not load these unrelated expectation producers.
    import prune_window_expected_sources as expectations
    output = expectations.registry.output_path(ROOT, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh expectation directory required')
    output.mkdir(mode=0o700)
    report = {'qualified': False, 'native_qualification': False,
        'work': output.relative_to(ROOT).as_posix(),
        'scope': EXPECTED_SCOPE}
    try:
        sources = expectations.producer_inputs(ROOT)
        report['source_inputs'] = sources
        report['expectations'] = {}
        for profile in ('pg', 'library'):
            receipt = expectations.generate(ROOT, (output / (profile + '.json')).relative_to(ROOT), profile)
            report['expectations'][profile] = receipt
            expectations.verified(ROOT, receipt, profile)
        if expectations.producer_inputs(ROOT) != sources:
            raise ValueError('expectation writer inputs changed during generation')
        report['qualified'] = True
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        report['error'] = str(error)
        raise
    finally:
        with (output / 'receipt.json').open('x') as stream:
            json.dump(report, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return report


def expected():
    print(json.dumps(expected_only((OUT / 'expected').relative_to(ROOT)), sort_keys=True))


def expectations_only(destination):
    import prune_window_expectation_custody as expectations
    return expectations.prepare(ROOT, destination)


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
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--source-only', metavar='target/FRESH/source.json')
    modes.add_argument('--expected-only', metavar='target/FRESH/expectations')
    modes.add_argument('--expectations-only', metavar='target/FRESH/custody.json')
    args = parser.parse_args(arguments)
    if args.source_only is not None or args.expected_only is not None or args.expectations_only is not None:
        if args.command is not None:
            parser.error('choose a repair command or one bounded preparation mode')
        try:
            if args.source_only is not None:
                result = source_only(args.source_only)
            elif args.expected_only is not None:
                result = expected_only(args.expected_only)
            else:
                result = expectations_only(args.expectations_only)
            print(json.dumps(result, sort_keys=True))
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'repair preparation refused: {error}', file=sys.stderr)
            return 1
        return 0
    if args.command is None:
        parser.error('a repair command or one bounded preparation mode is required')
    return commands[args.command]() or 0


if __name__ == '__main__':
    raise SystemExit(main())
