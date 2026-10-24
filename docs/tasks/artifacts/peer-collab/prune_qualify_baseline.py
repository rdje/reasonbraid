"""Qualify DOC0299's actual completed current-original native baseline."""
import hashlib
import json
from pathlib import Path
import re
import runpy

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757'
READER = ROOT / 'docs/tasks/artifacts/peer-collab/prune_readbacks.py'


def pin(data):
    return {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}


def qualify(completed, tool, raw, outer, expected, reader):
    assert completed['public_returncode'] == tool['exit_code'] == 101
    assert completed['diagnostic_error'] is None
    assert pin(outer) == completed['outer']
    assert pin(raw) == completed['raw_commands']['command-1.log']
    assert outer.count(raw) == 1, 'complete held command capture must occur once in outer output'
    assert not re.findall(rb'^warning(?:\[|:)', raw, re.M)
    path = OUT / 'command-1.log'
    assert path.read_bytes() == raw
    parsed = reader['native'](path, expected)
    assert path.read_bytes() == raw
    return parsed


def main():
    for name in ('result.json', 'driver_tool_result.json', 'command-1.log'):
        if not (OUT / name).is_file():
            print('prune qualification: pending actual consumed result ' + name)
            return 2
    completed = json.loads((OUT / 'result.json').read_text())
    tool = json.loads((OUT / 'driver_tool_result.json').read_text())
    bank = json.loads((OUT / 'baseline_inputs.json').read_text())
    reader = runpy.run_path(str(READER))
    expected = bank['expected_suites'][0]['named_results']
    raw = (OUT / 'command-1.log').read_bytes()
    outer = (OUT / 'pg.log').read_bytes()
    parsed = qualify(completed, tool, raw, outer, expected, reader)
    for row in parsed['readbacks']:
        if row['order'] in ('Live', 'FreshRetired'):
            reader['desired'](row)
        else:
            reader['unsafe_original'](row)
    previous = json.loads((ROOT / 'docs/tasks/artifacts/peer-collab/duplicate_replay_repaired_expected_results.json').read_text())
    assert len(previous) == 80
    assert {name: parsed['named_results'][name] for name in previous} == previous
    for name, expected_pin in bank['inputs'].items():
        assert pin((ROOT / name).read_bytes()) == expected_pin, name
    for name, expected_pin in bank['historical_producers'].items():
        assert pin((ROOT / name).read_bytes()) == expected_pin, name
    for name, expected_pin in bank['producers'].items():
        assert pin((ROOT / name).read_bytes()) == expected_pin, name
    assert pin((ROOT / bank['archive']['path']).read_bytes()) == {
        key: bank['archive'][key] for key in ('bytes', 'sha256')}
    started = json.loads((OUT / 'started.json').read_text())
    assert started['driver_source'] == pin((ROOT / 'docs/tasks/artifacts/peer-collab/prune_run_and_collect.py').read_bytes())
    faults = []
    for label in ('public_exit', 'tool_exit', 'observer_error', 'outer_pin', 'command_pin'):
        bad_result = json.loads(json.dumps(completed))
        bad_tool = dict(tool)
        if label == 'public_exit': bad_result['public_returncode'] = 0
        elif label == 'tool_exit': bad_tool['exit_code'] = 0
        elif label == 'observer_error': bad_result['diagnostic_error'] = 'incomplete'
        elif label == 'outer_pin': bad_result['outer']['sha256'] = '0' * 64
        else: bad_result['raw_commands']['command-1.log']['sha256'] = '0' * 64
        try:
            qualify(bad_result, bad_tool, raw, outer, expected, reader)
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('missed completed-result fault ' + label)
    result = {key: parsed[key] for key in ('bytes', 'sha256', 'summary', 'named_results')}
    result.update(actual_consumed_exit=101, returncode=0, outer=pin(outer),
                  bounded_prune_readbacks=len(parsed['readbacks']), exact_prior_results=len(previous),
                  desired_positives=['Live', 'FreshRetired'], exact_unsafe_states=['QueuedRetired', 'EarlierAction'],
                  recorded_candidate_inputs=len(bank['inputs']), historical_producers=len(bank['historical_producers']),
                  copied_completion_faults=faults, source_reader_archive_pins_exact=True,
                  qualifier=pin(Path(__file__).read_bytes()),
                  scope='actual unchanged original prune baseline; no repair, provider/journal/billing or other verb promotion')
    (OUT / 'baseline_verified.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps({key: value for key, value in result.items() if key != 'named_results'}, indent=2))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
