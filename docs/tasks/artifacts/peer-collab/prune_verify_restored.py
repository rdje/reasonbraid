"""Independently recheck DOC0299's restored source and completed evidence."""
import ast
import errno
import hashlib
import json
from pathlib import Path
import re
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757'
ARTIFACTS = ROOT / 'docs/tasks/artifacts/peer-collab'
MODULE = 'crates/reasonbraid-server/tests/support/admin_prune_retirement.rs'


def pin(data):
    return {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}


def verify_original_source(regenerated, source, mechanics):
    assert regenerated['qualified'] and regenerated['scope'].startswith('Source reconstruction')
    old_module = 'crates/reasonbraid-server/tests/support/admin_node_retirement_baseline.rs'
    assert regenerated['after'][old_module] == pin(source)
    assert mechanics == regenerated['mechanics']
    assert len(mechanics) == 6 and all(item['returncode'] == 0 for item in mechanics)


def main():
    original = json.loads((OUT / 'original_inputs.json').read_text())
    candidate = json.loads((OUT / 'baseline_inputs.json').read_text())
    verified = json.loads((OUT / 'baseline_verified.json').read_text())
    restored = json.loads((OUT / 'restored.json').read_text())
    closed = json.loads((OUT / 'native_closed.json').read_text())
    assert json.loads((OUT / 'driver_tool_result.json').read_text())['exit_code'] == 101
    assert verified['returncode'] == restored['returncode'] == closed['returncode'] == 0
    assert verified['summary'] == ['FAILED', '82', '2', '0', '0', '0']
    for name, saved in original['inputs'].items():
        data = (ROOT / name).read_bytes()
        assert pin(data) == saved, name
        assert data == subprocess.check_output(['git', 'show', original['base'] + ':' + name], cwd=ROOT), name
    for name, saved in original['historical_producers'].items():
        assert pin((ROOT / name).read_bytes()) == saved, name
    for name, saved in candidate['producers'].items():
        assert pin((ROOT / name).read_bytes()) == saved, name
    assert not (ROOT / MODULE).exists()
    assert pin((OUT / 'candidate.rs').read_bytes()) == candidate['inputs'][MODULE]
    archive = candidate['archive']
    assert pin((ROOT / archive['path']).read_bytes()) == {key: archive[key] for key in ('bytes', 'sha256')}
    assert pin((OUT / 'command-1.log').read_bytes()) == {key: verified[key] for key in ('bytes', 'sha256')}
    assert pin((OUT / 'pg.log').read_bytes()) == verified['outer']
    reader = runpy.run_path(str(ARTIFACTS / 'prune_readbacks.py'))
    parsed = reader['native'](OUT / 'command-1.log', candidate['expected_suites'][0]['named_results'])
    for row in parsed['readbacks']:
        (reader['desired'] if row['order'] in ('Live', 'FreshRetired') else reader['unsafe_original'])(row)
    history = json.loads((OUT / 'historical_controls.json').read_text())
    assert history['returncode'] == 0 and len(history['copied_state_faults']) == 12
    assert len(history['synthetic_protocol_faults']) == 6
    assert history['producer_sha256'] == hashlib.sha256((ARTIFACTS / 'prune_historical_controls.py').read_bytes()).hexdigest()
    scope = json.loads((OUT / 'git_input_scope_verified.json').read_text())
    assert scope['returncode'] == 0 and scope['git_inputs'] == len(original['inputs'])
    assert scope['exact_membership'] and scope['declared_source_inverse_exact']
    assert scope['legacy'] == pin((ARTIFACTS / 'prune_baseline_setup.py').read_bytes())
    assert scope['git_replayer'] == pin((ARTIFACTS / 'prune_baseline_setup_from_git.py').read_bytes())
    assert len(restored['public_git_operations']) == 6
    assert all(item['returncode'] == 0 for item in restored['public_git_operations'])
    regenerated = json.loads((OUT / 'original_source_regeneration.json').read_text())
    verify_original_source(regenerated, (OUT / 'r0747_original_controls.rs').read_bytes(),
                           json.loads((OUT / 'original_mechanics.json').read_text()))
    for name, saved in regenerated['source_recipe_inputs'].items():
        assert pin((ROOT / name).read_bytes()) == saved, name
    mechanics = json.loads((OUT / 'candidate_mechanics.json').read_text())
    assert len(mechanics) == 4 and all(item['returncode'] == 0 for item in mechanics)
    # Re-derive the bounded original writer/handler identity from named Git,
    # using only the lexical helper definitions, never top-level producer writes.
    tree = ast.parse((ARTIFACTS / 'prune_baseline_projection.py').read_text())
    helpers = {'re': re}
    exec(compile(ast.Module(body=[node for node in tree.body if isinstance(node, ast.FunctionDef)],
                            type_ignores=[]), '<source-boundaries>', 'exec'), helpers)
    bodies = json.loads((OUT / 'prune_original_identity.json').read_text())
    for name, marker in (
        ('crates/reasonbraid-server/src/authority/node_admin.rs', 'pub(crate) async fn prune_node_inbox_in_one_transaction('),
        ('crates/reasonbraid-server/src/api.rs', 'async fn prune_node_inbox('),
    ):
        old = subprocess.check_output(['git', 'show', '7297008504fc9897e5b01102c091e6d72c5a902d:' + name], cwd=ROOT).decode()
        left = helpers['block'](old, marker).encode()
        right = helpers['block']((ROOT / name).read_text(), marker).encode()
        assert left == right
        assert pin(right) == {key: bodies[name][key] for key in ('bytes', 'sha256')}
    assert closed['remaining'] == [] and closed['own_ps_visible'] and closed['known_repo_file_visible']
    assert closed['retained_stopped_receipt']['command_exit'] == 101
    assert closed['port_connect_ex'] == errno.ECONNREFUSED
    assert 'handoff: OK' in (OUT / 'handoff_restored.log').read_text()
    result = {'returncode': 0, 'actual_consumed_exit': 101,
              'restored_git_inputs': len(original['inputs']),
              'historical_producers': len(original['historical_producers']),
              'temporary_module_absent': True, 'bounded_prune_readbacks': len(parsed['readbacks']),
              'source_reader_archive_raw_pins_exact': True, 'native_and_handoff_closed': True,
              'git_only_replay_scope_exact': True, 'qualifier': pin(Path(__file__).read_bytes())}
    (OUT / 'restored_verified.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
