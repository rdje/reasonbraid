"""Freeze the qualified eleven-suite plan and observer sources before PG launch."""
from pathlib import Path
import hashlib
import json

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'


def pin(path):
    raw = path.read_bytes()
    return dict(bytes=len(raw), sha256=hashlib.sha256(raw).hexdigest())


def main():
    assert not (OUT / 'inputs.json').exists(), 'retain the earlier candidate before a separately owned replay'
    source = json.loads((OUT / 'source_inputs.json').read_text())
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
    manifest = ART / 'prune_adjacent_expected_results.json'
    with manifest.open('x') as output:
        output.write(json.dumps(population['expected_suites'], indent=2) + '\n')
    producers = sorted(ART.glob('prune_adjacent_*.py'))
    assert len(producers) == 8
    producers += [manifest]
    archive = 'docs/tasks/artifacts/peer-collab/admin_prune_retirement_baseline.patch'
    bank = dict(source, expected_suites=population['expected_suites'],
                expected_manifest=pin(manifest), producers={path.relative_to(ROOT).as_posix(): pin(path) for path in producers},
                archive=dict(path=archive, **source['historical_producers'][archive]),
                metadata_population=pin(OUT / 'populations_verified.json'),
                metadata_raw=pin(OUT / 'metadata_listing.log'),
                scope='519 direct/runtime inputs,20 archives; eleven fresh suites planned260, focused87 reused separately')
    (OUT / 'inputs.json').write_text(json.dumps(bank, indent=2) + '\n')
    (OUT / 'before_runs.json').write_text(json.dumps(sorted(path.name for path in
        (ROOT / 'target/pg-tests').glob('run-*')), indent=2) + '\n')
    print('Frozen519/history20/observers9 and eleven exact suites260; no PG outcome claimed')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
