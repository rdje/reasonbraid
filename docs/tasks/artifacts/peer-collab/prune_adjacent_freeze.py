"""Freeze the qualified eleven-suite plan and observer sources before PG launch."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import sys
import tempfile

import prune_archive_source
import adjacent_collector_custody as collector
import prune_adjacent_expected_sources as plans
from pg_preparation_profiles_inputs import output_path

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
ORIGINAL_PLAN = 'docs/tasks/artifacts/peer-collab/prune_adjacent_expected_results.json'
# Preserve the original native observer set; support producers share its prefix.
OBSERVER_FILES = tuple('docs/tasks/artifacts/peer-collab/' + name for name in (
    'prune_adjacent_close_native.py', 'prune_adjacent_freeze.py', 'prune_adjacent_list.py',
    'prune_adjacent_populations.py', 'prune_adjacent_prepare.py', 'prune_adjacent_reader_controls.py',
    'prune_adjacent_run_and_collect.py', 'prune_adjacent_verify.py',
))
SOURCE_FILES = tuple(dict.fromkeys((*prune_archive_source.SOURCE_FILES, *collector.SOURCE_FILES,
    'docs/tasks/artifacts/peer-collab/prune_adjacent_freeze.py')))


def pin(path):
    raw = path.read_bytes()
    return dict(bytes=len(raw), sha256=hashlib.sha256(raw).hexdigest())


def producer_files(root, expected_source, collector_source, controls_source=None):
    producers = {name: pin(root / name) for name in (*OBSERVER_FILES, *prune_archive_source.SOURCE_FILES)}
    if collector_source['expected_source'] != expected_source:
        raise ValueError('collector and freeze plan receipts must agree')
    producers.update(collector.producer_files(root, collector_source))
    if controls_source is not None:
        if controls_source['expected_source'] != expected_source:
            raise ValueError('freeze must use the plan verified by full controls')
        producers.update(collector.controls.producer_files(root, controls_source, full=True))
    return producers


def bind_archive(root, source):
    assert source['archive_source_inputs'] == prune_archive_source.producer_inputs(root), 'archive source pins changed'
    reconstruction = prune_archive_source.prepare(root)
    archive = prune_archive_source.materialize(root, Path(source['archive']['path']), reconstruction)
    assert source['archive'] == archive, 'source bank archive identity changed'
    assert source['historical_producers'][archive['path']] == {key: archive[key] for key in ('bytes', 'sha256')}
    return archive


def freeze():
    assert not (OUT / 'inputs.json').exists(), 'retain the earlier candidate before a separately owned replay'
    source = json.loads((OUT / 'source_inputs.json').read_text())
    archive = bind_archive(ROOT, source)
    for group in ('inputs', 'historical_producers'):
        for name, expected in source[group].items():
            assert pin(ROOT / name) == expected, name
    assert len(source['inputs']) == 519 and len(source['historical_producers']) == 20
    population = json.loads((OUT / 'populations_verified.json').read_text())
    assert population['actual_consumed_exit'] == 0 and population['expected_total'] == 260
    assert len(population['expected_suites']) == 11 and len(population['copied_faults']) == 4
    closed = json.loads((OUT / 'metadata_closed.json').read_text())
    assert closed['returncode'] == 0 and closed['remaining'] == []
    assert closed['own_ps_visible'] and closed['known_repo_file_visible']
    controls_source = json.loads((OUT / 'reader_controls_verified.json').read_text())
    expected = collector.controls.verified(ROOT, controls_source, full=True)
    assert len(controls_source['copied_faults']) == 8
    expected_source = controls_source['expected_source']
    assert population['expected_suites'] == expected, 'actual metadata population must match checked source plan'
    collector_source = collector.prepare(ROOT, (OUT / 'collector_source.json').relative_to(ROOT), expected_source)
    bank = dict(source, expected_suites=expected, expected_source=expected_source,
                expected_manifest=expected_source['result'], collector_source=collector_source, controls_source=controls_source,
                producers=producer_files(ROOT, expected_source, collector_source, controls_source),
                archive=archive,
                metadata_population=pin(OUT / 'populations_verified.json'),
                metadata_raw=pin(OUT / 'metadata_listing.log'),
                scope='519 direct/runtime inputs,20 archives; eleven fresh suites planned260, focused87 reused separately')
    collector.verify_native_bank(ROOT, bank)
    (OUT / 'inputs.json').write_text(json.dumps(bank, indent=2) + '\n')
    (OUT / 'before_runs.json').write_text(json.dumps(sorted(path.name for path in
        (ROOT / 'target/pg-tests').glob('run-*')), indent=2) + '\n')
    print('Frozen519/history20/eight observers plus manifest/source recipes; eleven exact suites260; no PG outcome claimed')
    return 0


def source_only(destination):
    output = output_path(ROOT, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh adjacent source/manifest receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-freeze-'))
    receipt = {'qualified': False, 'native_qualification': False, 'scope': 'Archive source and checked retained/source plan only; '
        'no fresh native listing, input-bank qualification, Rust compilation or PostgreSQL result.'}
    try:
        sources = {name: pin(ROOT / name) for name in SOURCE_FILES}
        receipt['source_inputs'] = sources
        receipt['archive_source'] = prune_archive_source.prepare(ROOT, (work / 'archive.json').relative_to(ROOT))
        assert receipt['archive_source']['qualified'], 'archive source did not qualify'
        receipt['expected_source'] = plans.generate(ROOT, (work / plans.FILENAME).relative_to(ROOT))
        suites = plans.verified(ROOT, receipt['expected_source'])
        receipt['manifest'] = receipt['expected_source']['result']
        receipt['collector_source'] = collector.prepare(ROOT, (work / 'collector.json').relative_to(ROOT), receipt['expected_source'])
        collector.verify_bank(ROOT, {'expected_source': receipt['expected_source'],
            'collector_source': receipt['collector_source'],
            'expected_suites': suites, 'expected_manifest': receipt['manifest'],
            'producers': producer_files(ROOT, receipt['expected_source'], receipt['collector_source'])})
        if sources != {name: pin(ROOT / name) for name in SOURCE_FILES}:
            raise ValueError('adjacent source/plan inputs changed during generation')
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
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-only', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    try:
        if args.source_only is not None:
            print(json.dumps(source_only(args.source_only), sort_keys=True))
            return 0
        return freeze()
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'adjacent freeze refused: {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
