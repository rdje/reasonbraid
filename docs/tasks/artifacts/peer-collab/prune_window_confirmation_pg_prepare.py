"""DOC0303: freeze committed checked-prune inputs and qualify adjacent readers."""
from pathlib import Path
import hashlib
import json
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
OUT = ROOT / 'target/peer_prune_window_r0758/confirmation/adjacent'
BASE = '5ee04ff3adb277dc06fda961ce4858141da194f9'
PRIOR = '2fe5fa14a27ae1bddad5a7011738f4f52d029841'
REPAIR = ROOT / 'target/peer_prune_window_r0758/repair'
SUITES = ['node_enrollment', 'node_channel', 'node_replacement', 'retirement',
          'authority', 'authority_transaction', 'command_api', 'command_ordering', 'mcp_write']


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def main():
    assert git('rev-parse', 'HEAD').decode().strip() == BASE
    assert not OUT.exists(), 'preserve prior custody; own a separate replay'
    repair = subprocess.run(['python3', '-B', 'scripts/project_env.py', 'python3', '-B',
                             ART + 'prune_window_repair_verify.py', '--final'],
                            cwd=ROOT, capture_output=True, check=False)
    assert repair.returncode == 0, repair.stdout + repair.stderr
    old = json.loads((REPAIR / 'inputs_qualified.json').read_text())
    for field in ('inputs', 'historical_producers', 'producers'):
        for name, expected in old[field].items():
            assert pin((ROOT / name).read_bytes()) == expected, name
    for field in ('inputs', 'historical_producers'):
        for name, expected in old[field].items():
            assert pin(git('show', BASE + ':' + name)) == expected, name
    assert len(old['inputs']) == 520 and len(old['historical_producers']) == 21
    population = ART + 'prune_adjacent_expected_results.json'
    source = (ROOT / population).read_bytes()
    assert source == git('show', BASE + ':' + population)
    rows = json.loads(source)[:len(SUITES)]
    assert [row['suite'] for row in rows] == SUITES
    assert sum(len(row['named_results']) for row in rows) == 220
    assert all(set(row['named_results'].values()) == {'ok'} for row in rows)
    registry_inputs = {}
    prior_logs = []
    for row in rows:
        name = 'crates/reasonbraid-server/tests/' + row['suite'] + '.rs'
        current = (ROOT / name).read_bytes()
        assert current == git('show', PRIOR + ':' + name), name
        registry_inputs[name] = pin(current)
        previous = row['previous_raw']
        raw = (ROOT / previous['path']).read_bytes()
        assert pin(raw) == {key: previous[key] for key in ('bytes', 'sha256')}
        prior_logs.append(raw)
    verifier = runpy.run_path(str(ROOT / ART / 'prune_window_confirmation_pg_verify.py'))
    expected = [dict(suite=row['suite'], named_results=row['named_results']) for row in rows]
    checked = verifier['controls'](expected, prior_logs)
    assert checked['native_named_outcomes'] == 220
    producers = dict(old['producers'])
    producers[population] = pin(source)
    for suffix in ('prepare', 'run', 'verify', 'close'):
        name = ART + 'prune_window_confirmation_pg_' + suffix + '.py'
        producers[name] = pin((ROOT / name).read_bytes())
    prior_names = ['inputs_qualified.json', 'final_verified.json', 'rust_tool_result.json',
                   'rust_verified.json', 'pg_tool_result.json', 'native/native_closed.json']
    prior_repair = {(REPAIR / name).relative_to(ROOT).as_posix(): pin((REPAIR / name).read_bytes())
                    for name in prior_names}
    OUT.mkdir(parents=True)
    (OUT / 'native').mkdir()
    (OUT / 'reader_controls.json').write_text(json.dumps(checked, indent=2) + '\n')
    (OUT / 'repair_reconsumed.log').write_bytes(repair.stdout + repair.stderr)
    bank = dict(base=BASE, inputs=old['inputs'], historical_producers=old['historical_producers'],
                producers=producers, prior_repair=prior_repair, expected_suites=expected,
                verification_environment={'CARGO_BUILD_JOBS': '1'},
                registry_inputs_unchanged_from=PRIOR, registry_inputs=registry_inputs,
                controls=pin((OUT / 'reader_controls.json').read_bytes()))
    (OUT / 'inputs.json').write_text(json.dumps(bank, indent=2) + '\n')
    (OUT / 'native/before_runs.json').write_text(json.dumps(sorted(
        p.name for p in (ROOT / 'target/pg-tests').glob('run-*')), indent=2) + '\n')
    print(json.dumps(dict(returncode=0, inputs=520, historical_archives=21,
                         expected_suites=len(expected), expected_names=220, controls=checked), indent=2))


if __name__ == '__main__':
    main()
