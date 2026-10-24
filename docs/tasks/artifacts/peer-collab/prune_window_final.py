"""Join restored DOC0302 sources, native results, observer inverse and closure."""
import ast
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/original'
ART = 'docs/tasks/artifacts/peer-collab/'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def check(bank, actual, restored, closed, revision):
    assert len(bank['original_inputs']) == restored['original_inputs'] == 519
    assert len(bank['inputs']) == 520 and len(bank['historical_producers']) == 20
    assert restored['temporary_module_absent'] is True
    assert not (ROOT / 'crates/reasonbraid-server/tests/support/prune_window.rs').exists()
    for field in ('original_inputs', 'producers', 'historical_producers'):
        for name, expected in bank[field].items():
            assert pin((ROOT / name).read_bytes()) == expected, name
    archive = bank['archive']
    assert pin((ROOT / archive['path']).read_bytes()) == {key: archive[key] for key in ('bytes', 'sha256')}
    for field in ('inputs', 'original_inputs', 'historical_producers'):
        assert bank[field] == actual[field]
    publication_path = ROOT / bank['publication_record']['path']
    assert pin(publication_path.read_bytes()) == {key: bank['publication_record'][key] for key in ('bytes', 'sha256')}
    publication = json.loads(publication_path.read_text())
    assert publication['returncode'] == 0 and publication['candidate_payload_exact'] is True
    assert publication['executed_archive'] == actual['archive']
    assert publication['published_archive'] == bank['archive']
    assert publication['zero_based_context_positions'] == [7, 13] and publication['removed_bytes'] == 2
    assert len(publication['public_git_operations']) == 6
    assert all(row['returncode'] == 0 for row in publication['public_git_operations'])
    assert len(publication['copied_faults']) == 4
    published = (ROOT / bank['archive']['path']).read_bytes()
    reconstructed = published.splitlines(keepends=True)
    for position in (7, 13):
        assert reconstructed[position] == b'\n'
        reconstructed[position] = b' \n'
    executed = b''.join(reconstructed)
    assert pin(executed) == {key: actual['archive'][key] for key in ('bytes', 'sha256')}
    assert executed == (OUT / 'publication/archive_v1.patch').read_bytes()
    for name in ('crates/reasonbraid-server/tests/node_inbox.rs', 'crates/reasonbraid-server/tests/support/prune_window.rs'):
        assert pin((OUT / 'publication/public_replay' / name).read_bytes()) == bank['inputs'][name]
    assert closed['returncode'] == 0 and not closed['remaining']
    assert closed['sampled_identities_absent'] > 0
    assert closed['own_ps_visible'] is True and closed['known_repo_file_visible'] is True
    assert closed['port_connect_ex'] == 61
    receipt = closed['retained_stopped_receipt']
    assert receipt['state'] == 'stopped' and receipt['command_exit'] == 101
    assert receipt['workspace'] == closed['cluster']
    assert (ROOT / closed['cluster']).is_dir()
    assert not (ROOT / closed['cluster'] / 'data/postmaster.pid').exists()
    for key in ('old_native_refused', 'new_native_accepted', 'unchanged_state_predicates',
                'all_seven_states_pass_both_readers'):
        assert revision[key] is True, key
    assert revision['actual_bank'] == pin((OUT / 'inputs.json').read_bytes())
    assert revision['qualified_bank'] == pin((OUT / 'inputs_qualified.json').read_bytes())


def main():
    bank = json.loads((OUT / 'inputs_published.json').read_text())
    actual = json.loads((OUT / 'inputs.json').read_text())
    restored = json.loads((OUT / 'restored.json').read_text())
    closed = json.loads((OUT / 'native_closed.json').read_text())
    revision = json.loads((OUT / 'observer_revision_verified.json').read_text())
    check(bank, actual, restored, closed, revision)
    assert not subprocess.check_output(['git', 'diff', '--', 'crates', 'migrations'], cwd=ROOT)
    reader = runpy.run_path(str(ROOT / ART / 'prune_window_readbacks.py'))
    expected = json.loads((ROOT / ART / 'prune_window_expected.json').read_text())
    result = json.loads((OUT / 'result.json').read_text())
    tool = json.loads((OUT / 'driver_tool_result.json').read_text())
    assert tool['consumed'] is True
    raw, outer = ((OUT / name).read_bytes() for name in ('command-1.log', 'pg.log'))
    parsed = reader['completed'](result, tool, raw, outer, expected)
    saved = json.loads((OUT / 'verified.json').read_text())
    assert saved['returncode'] == 0 and saved['raw'] == pin(raw) and saved['outer'] == pin(outer)
    assert saved['named_results'] == parsed['named_results'] and len(saved['copied_faults']) == 15
    replay = json.loads((OUT / 'public_replay.json').read_text())
    assert len(replay) == 6 and len(restored['operations']) == 2
    assert all(row['returncode'] == 0 for row in replay + restored['operations'])
    # Reconstruct V1 from tracked transformations, independently of local V1 copies.
    tree = ast.parse((ROOT / ART / 'prune_window_qualify_observer.py').read_text())
    literals = {node.targets[0].id: ast.literal_eval(node.value) for node in ast.walk(tree)
                if isinstance(node, ast.Assign) and len(node.targets) == 1
                and isinstance(node.targets[0], ast.Name)
                and node.targets[0].id in ('old_frame', 'new_frame', 'old_control', 'new_control', 'old_bank', 'new_bank')}
    assert len(literals) == 6
    for name in ('prune_window_readbacks.py', 'prune_window_checkpoint.py'):
        text = (ROOT / ART / name).read_text()
        replacements = [('old_frame', 'new_frame'), ('old_control', 'new_control'), ('old_bank', 'new_bank')]
        if name.endswith('checkpoint.py'):
            replacements = replacements[-1:]
        for old, new in replacements:
            assert text.count(literals[new]) == 1
            text = text.replace(literals[new], literals[old])
        assert pin(text.encode()) == actual['producers'][ART + name]
        assert (OUT / 'observer_revision' / name).read_text() == text
    faults = []
    for label in ('source', 'module_absence', 'restored_count', 'socket', 'visibility', 'observer_inverse'):
        changed_bank, changed_restore, changed_close, changed_revision = map(deepcopy, (bank, restored, closed, revision))
        if label == 'source': changed_bank['original_inputs']['Cargo.lock']['sha256'] = '0' * 64
        elif label == 'module_absence': changed_restore['temporary_module_absent'] = False
        elif label == 'restored_count': changed_restore['original_inputs'] -= 1
        elif label == 'socket': changed_close['port_connect_ex'] = 0
        elif label == 'visibility': changed_close['known_repo_file_visible'] = False
        else: changed_revision['old_native_refused'] = False
        try: check(changed_bank, actual, changed_restore, changed_close, changed_revision)
        except AssertionError: faults.append(label)
        else: raise AssertionError('missed final-join fault ' + label)
    report = dict(returncode=0, original_inputs=519, candidate_inputs=520, historical_archives=20,
                  summary=parsed['summary'], exact_prior_names=12, window_states=7, healthy_recoveries=7,
                  raw=pin(raw), outer=pin(outer), reader_faults=saved['copied_faults'], final_faults=faults,
                  sampled_identities_absent=closed['sampled_identities_absent'], public_git_operations=14,
                  executed_archive_operations=8, published_archive_operations=6,
                  observer_v1_reconstructed_from_tracked_inverse=True,
                  producer=pin(Path(__file__).read_bytes()),
                  inputs={name: pin((OUT / name).read_bytes()) for name in (
                      'inputs.json', 'inputs_qualified.json', 'inputs_published.json', 'result.json',
                      'driver_tool_result.json', 'observer_revision_verified.json', 'verified.json',
                      'native_closed.json', 'restored.json', 'public_replay.json', 'publication/verified.json')})
    (OUT / 'final_verified.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
