"""Freeze the qualified eleven-suite plan and observer sources before PG launch."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import tempfile

import prune_archive_source
from pg_preparation_profiles_inputs import output_path

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
ORIGINAL_PLAN = 'docs/tasks/artifacts/peer-collab/prune_adjacent_expected_results.json'
SOURCE_FILES = prune_archive_source.SOURCE_FILES + (
    'docs/tasks/artifacts/peer-collab/prune_adjacent_freeze.py',
    'docs/tasks/artifacts/peer-collab/prune_adjacent_verify.py', ORIGINAL_PLAN,
)


def pin(path):
    raw = path.read_bytes()
    return dict(bytes=len(raw), sha256=hashlib.sha256(raw).hexdigest())


def write_manifest(root, destination, suites):
    manifest = output_path(root, destination)
    if manifest.exists() or manifest.is_symlink():
        raise ValueError('fresh ignored adjacent manifest required')
    assert len(suites) == 11 and len({row['suite'] for row in suites}) == 11
    assert sum(len(row['named_results']) for row in suites) == 260
    for row in suites:
        assert row['summary'] == ['ok', str(len(row['named_results'])), '0', '0', '0', '0']
        assert set(row['named_results'].values()) == {'ok'}
    with manifest.open('x') as output:
        output.write(json.dumps(suites, indent=2) + '\n')
    return {'path': manifest.relative_to(root).as_posix(), **pin(manifest)}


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
    controls = json.loads((OUT / 'reader_controls_verified.json').read_text())
    assert controls['reader'] == pin(ART / 'prune_adjacent_verify.py')
    assert len(controls['copied_faults']) == 8
    manifest = write_manifest(ROOT, (OUT / 'prune_adjacent_expected_results.json').relative_to(ROOT),
                              population['expected_suites'])
    producers = sorted(ART.glob('prune_adjacent_*.py'))
    assert len(producers) == 8
    producers += [ROOT / manifest['path']] + [ROOT / name for name in prune_archive_source.SOURCE_FILES]
    bank = dict(source, expected_suites=population['expected_suites'],
                expected_manifest=manifest, producers={path.relative_to(ROOT).as_posix(): pin(path) for path in producers},
                archive=archive,
                metadata_population=pin(OUT / 'populations_verified.json'),
                metadata_raw=pin(OUT / 'metadata_listing.log'),
                scope='519 direct/runtime inputs,20 archives; eleven fresh suites planned260, focused87 reused separately')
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
    receipt = {'qualified': False, 'scope': 'Archive source and original plan regeneration only; '
        'no fresh native listing, input-bank qualification, Rust compilation or PostgreSQL result.'}
    try:
        sources = {name: pin(ROOT / name) for name in SOURCE_FILES}
        receipt['source_inputs'] = sources
        receipt['archive_source'] = prune_archive_source.prepare(ROOT, (work / 'archive.json').relative_to(ROOT))
        assert receipt['archive_source']['qualified'], 'archive source did not qualify'
        suites = json.loads((ROOT / ORIGINAL_PLAN).read_text())
        receipt['manifest'] = write_manifest(ROOT, (work / 'prune_adjacent_expected_results.json').relative_to(ROOT), suites)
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
    if args.source_only is not None:
        print(json.dumps(source_only(args.source_only), sort_keys=True))
        return 0
    return freeze()


if __name__ == '__main__':
    raise SystemExit(main())
