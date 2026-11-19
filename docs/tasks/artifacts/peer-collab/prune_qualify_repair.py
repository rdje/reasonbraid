"""Qualify the actual completed repair, keeping its original failures separate."""
from pathlib import Path
from copy import deepcopy
import hashlib
import json
import re
import runpy

import prune_repair_expectation_custody as expectations

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/repair'
NATIVE = OUT / 'native'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'


def pin(path):
    data = path.read_bytes()
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def qualify(completed, tool, bank):
    values = expectations.verify_bank(ROOT, bank)
    assert completed['public_returncode'] == tool['exit_code'] == 0
    assert completed['diagnostic_error'] is None
    path = NATIVE / 'command-1.log'
    raw, outer = path.read_bytes(), (NATIVE / 'pg.log').read_bytes()
    assert completed['raw_commands'] == {'command-1.log': pin(path)}
    assert completed['outer'] == pin(NATIVE / 'pg.log') and outer.count(raw) == 1
    assert not re.search(rb'^warning(?:\[|:)', raw, re.M)
    reader = runpy.run_path(str(ART / 'prune_readbacks.py'))
    expected = bank['expected_suites'][0]['named_results']
    parsed = reader['native'](path, expected)
    assert list(parsed['summary']) == ['ok', '87', '0', '0', '0', '0']
    for row in parsed['readbacks']:
        reader['desired'](row)
    shared = runpy.run_path(str(ART / 'prune_shared_readbacks.py'))
    shared_rows = shared['readbacks'](raw.decode())
    for row in shared_rows:
        shared['desired'](row)
    shared_faults = shared['falsify'](shared_rows)
    baseline = OUT.parent
    assert pin(baseline / 'command-1.log') == bank['qualified_baseline']['raw']
    original_expected = values['original']
    original = reader['native'](baseline / 'command-1.log', original_expected)
    original_refusals = []
    for row in original['readbacks']:
        if row['order'] in ('Live', 'FreshRetired'):
            reader['desired'](row)
        else:
            reader['unsafe_original'](row)
            original_refusals.append(row['order'])
    assert set(original_refusals) == {'QueuedRetired', 'EarlierAction'}
    prior = {name: result for name, result in original_expected.items()
             if not name.startswith('admin_prune_retirement::')}
    assert len(prior) == 80 and all(expected[name] == result == 'ok' for name, result in prior.items())
    for field in ('inputs', 'historical_producers', 'producers'):
        for name, expected_pin in bank[field].items():
            assert pin(ROOT / name) == expected_pin, name
    assert pin(ROOT / bank['archive']['path']) == {k: bank['archive'][k] for k in ('bytes', 'sha256')}
    assert values['repaired'] == expected
    started = json.loads((NATIVE / 'started.json').read_text())
    assert started['driver_source'] == pin(ART / 'prune_repair_run_and_collect.py')
    prior_readbacks = {}
    for family in ('plain_replay', 'duplicate_replay'):
        sibling = runpy.run_path(str(ART / (family + '_readbacks.py')))
        rows = sibling['readbacks'](raw.decode())
        assert len(rows) == 4
        for row in rows:
            sibling['desired'](row)
        prior_readbacks[family] = len(rows)
    return dict(summary=parsed['summary'], named_results=parsed['named_results'],
                bounded_prune_snapshots=len(parsed['readbacks']), shared_snapshots=len(shared_rows),
                shared_copied_faults=shared_faults, original_actual_refusals=original_refusals,
                unchanged_prior_names=len(prior), prior_readbacks=prior_readbacks,
                raw=pin(path), outer=pin(NATIVE / 'pg.log'), raw_occurrences=1,
                source_inputs=len(bank['inputs']), historical_producers=len(bank['historical_producers']))


def main():
    for path in (OUT / 'pg_tool_result.json', NATIVE / 'result.json'):
        if not path.is_file():
            print('prune repair qualification pending actual consumed result: ' + path.name)
            return 2
    completed = json.loads((NATIVE / 'result.json').read_text())
    tool = json.loads((OUT / 'pg_tool_result.json').read_text())
    bank_path = OUT / 'inputs_qualified.json'
    bank = json.loads((bank_path if bank_path.exists() else OUT / 'inputs.json').read_text())
    result = qualify(completed, tool, bank)
    faults = []
    for label in ('public_exit', 'tool_exit', 'observer_error', 'outer_pin', 'command_pin'):
        bad_result, bad_tool = deepcopy(completed), dict(tool)
        if label == 'public_exit': bad_result['public_returncode'] = 101
        elif label == 'tool_exit': bad_tool['exit_code'] = 101
        elif label == 'observer_error': bad_result['diagnostic_error'] = 'incomplete'
        elif label == 'outer_pin': bad_result['outer']['sha256'] = '0' * 64
        else: bad_result['raw_commands']['command-1.log']['sha256'] = '0' * 64
        try:
            qualify(bad_result, bad_tool, bank)
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('copied completion fault admitted: ' + label)
    result.update(actual_consumed_exit=0, copied_completion_faults=faults,
                  qualifier=pin(Path(__file__)), scope='focused repair; no adjacent/provider/journal/billing or large-window qualification')
    (OUT / 'focused_verified.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps({key: value for key, value in result.items() if key != 'named_results'}))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
