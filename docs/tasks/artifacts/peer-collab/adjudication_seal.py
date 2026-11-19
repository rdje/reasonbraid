"""Seal DOC0305's prepared provenance before its first public native run."""
from pathlib import Path
import json
import runpy

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/original'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
helpers = runpy.run_path(str(ART / 'adjudication_baseline.py'))
pin = helpers['pin']


def main():
    assert not (OUT / 'started.json').exists() and not (OUT / 'baseline_inputs_preseal.json').exists()
    raw = (OUT / 'baseline_inputs.json').read_bytes()
    bank = json.loads(raw)
    helpers['verify'](bank)
    assert bank['original_controls'] == pin((OUT / 'r0747_original_controls.rs').read_bytes())
    regeneration = json.loads((OUT / 'original_source_regeneration.json').read_text())
    helpers['verify_original_source'](regeneration, (OUT / 'r0747_original_controls.rs').read_bytes())
    for name, saved in regeneration['source_recipe_inputs'].items():
        assert pin((ROOT / name).read_bytes()) == saved, name
    assert bank['projection'] == pin((OUT / 'projection.json').read_bytes())
    module = (ROOT / helpers['MODULE']).read_bytes()
    assert module == (OUT / 'candidate.rs').read_bytes()
    projected, report = runpy.run_path(str(ART / 'adjudication_projection.py'))['project'](
        (OUT / 'r0747_original_controls.rs').read_text())
    assert projected.encode() == (OUT / 'candidate_unformatted.rs').read_bytes()
    assert report == json.loads((OUT / 'projection.json').read_text())
    assert (ROOT / helpers['MAIN']).read_bytes() == (OUT / 'before_tree' / helpers['MAIN']).read_bytes() + helpers['APPEND']
    assert (OUT / 'after_tree' / helpers['MAIN']).read_bytes() == (ROOT / helpers['MAIN']).read_bytes()
    assert (OUT / 'after_tree' / helpers['MODULE']).read_bytes() == module
    assert pin((ROOT / helpers['ARCHIVE']).read_bytes()) == {key: bank['archive'][key] for key in ('bytes', 'sha256')}
    with (OUT / 'baseline_inputs_preseal.json').open('xb') as stream:
        stream.write(raw)
    names = ['baseline_inputs_preseal.json', 'original_source_regeneration.json',
             'r0747_original_controls.rs', 'projection.json',
             'candidate_unformatted.rs', 'candidate.rs', 'rustfmt.log', 'rustfmt_result.json',
             'generated_raw.patch', 'executed_raw.patch', 'replay_operations.json',
             'controls.json', 'historical_rows.json', 'synthetic_native.log']
    for name in names:
        path = OUT / name
        bank['producers'][path.relative_to(ROOT).as_posix()] = pin(path.read_bytes())
    for path in (Path(__file__).resolve(), ROOT / 'target/peer_node_admin_retirement_proof.json'):
        bank['producers'][path.relative_to(ROOT).as_posix()] = pin(path.read_bytes())
    historical = json.loads((OUT / 'controls.json').read_text())['historical_source']
    path = ROOT / historical['path']
    assert path.resolve().is_relative_to(ROOT) and path.stat().st_dev == ROOT.stat().st_dev
    assert pin(path.read_bytes()) == {key: historical[key] for key in ('bytes', 'sha256')}
    bank['producers'][path.relative_to(ROOT).as_posix()] = pin(path.read_bytes())
    (OUT / 'baseline_inputs.json').write_text(json.dumps(bank, indent=2) + '\n')
    helpers['verify'](bank)
    result = dict(returncode=0, prepared_bank=pin(raw), sealed_bank=pin((OUT / 'baseline_inputs.json').read_bytes()),
                  source_inputs=len(bank['inputs']), historical_archives=len(bank['historical_producers']),
                  producer_and_provenance_pins=len(bank['producers']), rust_payload_unchanged=True,
                  scope='prelaunch provenance binding; no native PG result or runtime change')
    (OUT / 'sealed.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result))


if __name__ == '__main__':
    main()
