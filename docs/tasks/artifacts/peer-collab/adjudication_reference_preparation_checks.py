"""DOC0308: qualify committed preparation without claiming a lost outer exit.

This post-native reader is separate from both immutable native banks. The
actual fresh confirmation belongs to DOC0309 and reuses the frozen readers.
"""
from pathlib import Path
import json
import runpy
import sys

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
ORIGINAL = ROOT / 'target/peer_adjud_reference_doc0308'
OUT = ROOT / 'target/peer_adjud_reference_doc0308_replay'
CHECK = runpy.run_path(str(ART / 'adjudication_reference_verify.py'))
PREPARE = runpy.run_path(str(ART / 'adjudication_reference_prepare.py'))
RECOVERY = runpy.run_path(str(ART / 'adjudication_reference_recovery.py'))
PIN, MANIFEST = CHECK['pin'], CHECK['manifest']


def read(path):
    return json.loads(path.read_text())


def main():
    assert not (OUT / 'preparation_checks.json').exists(), 'preserve completed preparation evidence'
    old, bank = (read(path / 'inputs.json') for path in (ORIGINAL, OUT))
    CHECK['verify_inputs'](old)
    CHECK['verify_inputs'](bank)
    RECOVERY['inherited'](old, bank)
    original = read(ORIGINAL / 'docs_result.json')
    closed = read(ORIGINAL / 'recovery/closed.json')
    assert original['returncode'] == 0 and original['diagnostic_error'] is None
    assert original['raw'] == PIN((ORIGINAL / 'docs.log').read_bytes())
    assert closed['original_tool_exit_code'] is None
    assert closed['observed_public_child_returncode'] == 0 and closed['artifact_complete'] is True
    assert closed['writer_lock_absent'] is True
    assert closed['producer'] == PIN((ART / 'adjudication_reference_recovery.py').read_bytes())
    assert read(ORIGINAL / 'tool_session_unavailable.json')['original_tool_exit_code'] is None
    assert not (ORIGINAL / 'docs_tool_result.json').exists(), 'do not invent original success metadata'
    actual = read(ORIGINAL / 'recovery_tool_result.json')
    assert actual['exit_code'] == 0 and actual['consumed'] is True
    controls = read(OUT / 'recovery_controls.json')
    assert controls['returncode'] == 0 and controls['original_outer_exit_stays_unknown'] is True
    assert controls['copied_faults'] == ['code_inputs', 'publication_inputs', 'historical_producers', 'producers', 'outer_exit']
    source = MANIFEST(OUT / 'before/source')
    book = MANIFEST(OUT / 'before/book')
    published = MANIFEST(OUT / 'before/book/api')
    saved = read(ORIGINAL / 'artifact_manifests.json')
    for label, files in [('source', source), ('publication', published), ('book', book)]:
        assert {name: PIN(raw) for name, raw in files.items()} == saved[label]
    assert MANIFEST(ORIGINAL / 'artifact') == book
    inventory = read(OUT / 'inventory.json')
    assert inventory == bank['libraries'] and len(inventory) == 9
    graph = CHECK['OLD']['graph_controls'](source, published, book, original, inventory)
    prune = CHECK['OLD']['semantic_controls'](source)
    caller = CHECK['caller_controls'](source)
    coverage = CHECK['link_controls'](MANIFEST(CHECK['PRIOR']), source)
    checked, bad, schemes = CHECK['GRAPH']['navigation'](book)
    assert not bad
    archive = read(ORIGINAL / 'recovery/preflight_preservation.json')
    assert archive['producer'] == PIN((ART / 'adjudication_reference_prepare.py').read_bytes())
    for name in ('source', 'preserved'):
        assert PREPARE['custody'](ROOT / archive[name], PIN) == archive['files']
    # A first artifact plus a real public-child exit cannot qualify a new
    # execution: the unchanged reader still requires fresh actual metadata.
    reader = runpy.run_path(str(ART / 'adjudication_reference_verify.py'))['main']
    reader.__globals__['OUT'] = OUT
    argv = sys.argv
    sys.argv = [str(ART / 'adjudication_reference_verify.py')]
    try:
        assert reader() == 2
    finally:
        sys.argv = argv
    report = dict(returncode=0, original_public_child_returncode=0, original_outer_tool_exit=None,
        original_sampled_identities_absent=closed['sampled_identities_absent'],
        source_inputs=len(bank['code_inputs']), publication_inputs=len(bank['publication_inputs']),
        archives=len(bank['historical_producers']), native_provenance=len(bank['producers']),
        protected_files=len(bank['protected_custody']), prior_complete_artifacts=len(bank['prior_artifacts']),
        files=dict(source=len(source), publication=len(published), book=len(book)),
        local_references=checked, bad_references=bad, external_schemes=schemes,
        graph_faults=graph, prune_faults=prune, caller_faults=caller, coverage_faults=coverage,
        inherited_faults=controls['copied_faults'], preflight_files_preserved=len(archive['files']),
        fresh_missing_result_refuses=2, bank=PIN((OUT / 'inputs.json').read_bytes()),
        first_bank=PIN((ORIGINAL / 'inputs.json').read_bytes()),
        producer=PIN(Path(__file__).read_bytes()),
        scope='preparation/readers and retained original child/artifact/closure only; no original outer success or fresh native confirmation')
    with (OUT / 'preparation_checks.json').open('x') as stream:
        stream.write(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
