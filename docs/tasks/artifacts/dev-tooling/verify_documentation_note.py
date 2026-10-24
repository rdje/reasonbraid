"""Independently verify the bounded narrative refresh and reconstruct its output."""
import copy
import hashlib
import json
from pathlib import Path
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[4]
BASE = ROOT / 'target/dev_tooling/docs_confirmation'
OUT = BASE / 'narrative_refresh'
reader = runpy.run_path(str(ROOT / 'docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py'),
                        run_name='note_reader')
manifest = reader['manifest']
navigation = reader['navigation']
identity = reader['identity']


def qualify(original, final, delta, saved_manifest, before, after):
    assert {name: identity(data) for name, data in final.items()} == saved_manifest
    rebuilt = {name: delta[name] if name in delta else original[name] for name in saved_manifest}
    assert rebuilt == final
    assert {name: data for name, data in original.items() if name.startswith('api/')} == {
        name: data for name, data in final.items() if name.startswith('api/')}
    assert not navigation(final)[1]
    marker = b'\n\nRustdoc can emit unresolved references'
    old_start = before.index(b'Compilation and complete API asset copying')
    new_start = after.index(b'The complete default-feature reference')
    assert before[:old_start] == after[:new_start]
    assert before[before.index(marker):] == after[after.index(marker):]
    assert before[old_start:before.index(marker)] != after[new_start:after.index(marker)]


def main():
    original = manifest(BASE / 'project_run/artifact')
    final = manifest(ROOT / 'docs/book/book')
    delta = manifest(OUT / 'artifact_delta')
    saved = json.loads((OUT / 'artifact_manifest.json').read_text())
    before = (OUT / 'annex_before.md').read_bytes()
    after = (OUT / 'annex_after.md').read_bytes()
    assert after == (ROOT / 'docs/book/src/annex-building.md').read_bytes()
    revision = json.loads((BASE / 'input_revision.json').read_text())['commit']
    assert before == subprocess.check_output(
        ['git', 'show', revision + ':docs/book/src/annex-building.md'], cwd=ROOT)
    code = json.loads((BASE / 'candidate_inputs.json').read_text())['files']
    for name, saved_input in code.items():
        assert identity((ROOT / name).read_bytes()) == saved_input, name
    old_publication = json.loads((BASE / 'publication_inputs.json').read_text())
    new_publication = json.loads((OUT / 'publication_inputs_final.json').read_text())
    changed = []
    for name, saved_input in new_publication.items():
        assert identity((ROOT / name).read_bytes()) == saved_input, name
        if saved_input != old_publication[name]:
            changed.append(name)
    assert changed == ['docs/book/src/annex-building.md']
    qualify(original, final, delta, saved, before, after)
    refused = []
    api_asset = next(name for name in final if name.startswith('api/') and name.endswith('.css'))
    for fault in ('api_bytes', 'missing_delta', 'wrong_manifest', 'missing_target', 'source_tail'):
        candidate = dict(final)
        candidate_delta = dict(delta)
        candidate_saved = copy.deepcopy(saved)
        candidate_after = after
        if fault == 'api_bytes':
            candidate[api_asset] += b'corrupt'
            candidate_delta[api_asset] = candidate[api_asset]
            candidate_saved[api_asset] = identity(candidate[api_asset])
        elif fault == 'missing_delta':
            del candidate_delta[next(iter(delta))]
        elif fault == 'wrong_manifest':
            candidate_saved[next(iter(saved))]['sha256'] = '0' * 64
        elif fault == 'missing_target':
            candidate['annex-building.html'] += b'<a href="absent.html">bad</a>'
            candidate_delta['annex-building.html'] = candidate['annex-building.html']
            candidate_saved['annex-building.html'] = identity(candidate['annex-building.html'])
        else:
            candidate_after += b'undeclared change'
        try:
            qualify(original, candidate, candidate_delta, candidate_saved, before, candidate_after)
        except (AssertionError, KeyError):
            refused.append(fault)
        else:
            raise AssertionError('missed narrative corruption: ' + fault)
    count, missing, _ = navigation(final)
    result = {'returncode': 0, 'final_files': len(final), 'api_files_unchanged': sum(name.startswith('api/') for name in final),
              'delta_files': len(delta), 'local_reference_occurrences': count,
              'missing_or_invalid_targets': len(missing), 'changed_publication_inputs': changed,
              'direct_inputs_exact': len(code), 'annex_change_bounded_and_inverse_exact': True,
              'reconstructed_artifact_exact': True, 'copied_faults_refused': refused,
              'qualifier': identity(Path(__file__).read_bytes())}
    (OUT / 'independent_verified.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
