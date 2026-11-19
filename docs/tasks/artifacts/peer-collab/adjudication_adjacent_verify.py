"""DOC0307: qualify exact adjacent outcomes, full output and native closure."""
from copy import deepcopy
from pathlib import Path
import argparse
import hashlib
import json
import re
import runpy
import subprocess

import adjacent_selection_source as selection

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
OUT = ROOT / 'target/peer_adjud_r0759_confirmation/adjacent'
READER = runpy.run_path(str(ART / 'prune_window_repair_readbacks.py'))


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def completed(result, tool, raws, outer, expected):
    assert tool['consumed'] is True
    assert result['public_returncode'] == tool['exit_code'] == 0
    assert result['diagnostic_error'] is None and result['outer'] == pin(outer)
    assert len(raws) == len(expected)
    assert set(result['raw_commands']) == {f'command-{i}.log' for i in range(1, len(expected) + 1)}
    parsed = []
    for index, (raw, row) in enumerate(zip(raws, expected), 1):
        assert result['raw_commands'][f'command-{index}.log'] == pin(raw)
        assert outer.count(raw) == 1
        parsed.append(dict(suite=row['suite'], **READER['native'](raw, row['named_results'])))
    return parsed


def controls(expected, raws):
    """Real native logs are parser inputs; the completion wrapper is synthetic."""
    outer = b'prior-result control wrapper\n' + b''.join(raws)
    result = dict(public_returncode=0, diagnostic_error=None, outer=pin(outer),
                  raw_commands={f'command-{i}.log': pin(raw) for i, raw in enumerate(raws, 1)})
    tool = dict(exit_code=0, consumed=True)
    parsed = completed(result, tool, raws, outer, expected)
    raw = raws[0]
    headers = list(re.finditer(rb'^test (\S+) \.\.\. ', raw, re.M))
    assert len(headers) >= 2
    first, second = headers[:2]
    summary = re.search(rb'^test result: .*$', raw, re.M)
    assert summary is not None
    segment = raw[first.end():second.start()]
    verdict = re.search(rb'^(ok|FAILED|ignored)(?:,.*)?\s*$', segment, re.M)
    assert verdict is not None and verdict[1] == b'ok'
    at = first.end() + verdict.start(1)
    damaged = {
        'missing_summary': raw[:summary.start()],
        'duplicate_summary': raw + summary[0] + b'\n',
        'wrong_summary': re.sub(rb'(\d+) passed;', lambda m: str(int(m[1]) + 1).encode() + b' passed;', raw, count=1),
        'wrong_name': raw[:first.start(1)] + first[1] + b'_unexpected' + raw[first.end(1):],
        'duplicate_name': raw[:first.start(1)] + second[1] + raw[first.end(1):],
        'failed_verdict': raw[:at] + b'FAILED' + raw[at + 2:],
        'ignored_verdict': raw[:at] + b'ignored' + raw[at + 2:],
        'filtered_summary': raw.replace(b'0 filtered out;', b'1 filtered out;', 1),
    }
    faults = []
    for label, value in damaged.items():
        assert value != raw, label
        try:
            READER['native'](value, expected[0]['named_results'])
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('missed native protocol fault ' + label)
    for label in ('public_exit', 'tool_exit', 'unconsumed_tool', 'observer_error',
                  'missing_command', 'raw_pin', 'outer_pin', 'duplicate_raw'):
        new_result, new_tool = deepcopy(result), deepcopy(tool)
        new_outer = outer
        if label == 'public_exit':
            new_result['public_returncode'] = 1
        elif label == 'tool_exit':
            new_tool['exit_code'] = 1
        elif label == 'unconsumed_tool':
            new_tool['consumed'] = False
        elif label == 'observer_error':
            new_result['diagnostic_error'] = 'observer failure'
        elif label == 'missing_command':
            del new_result['raw_commands']['command-1.log']
        elif label == 'raw_pin':
            new_result['raw_commands']['command-1.log']['sha256'] = '0' * 64
        elif label == 'outer_pin':
            new_result['outer']['sha256'] = '0' * 64
        else:
            new_outer += raws[0]
            new_result['outer'] = pin(new_outer)
        try:
            completed(new_result, new_tool, raws, new_outer, expected)
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('missed completion fault ' + label)
    return dict(returncode=0, native_named_outcomes=sum(len(row['named_results']) for row in parsed),
                protocol_faults=faults[:len(damaged)], completion_faults=faults[len(damaged):],
                scope='real native log inputs and synthetic completion controls; no new test execution')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--final', action='store_true')
    args = parser.parse_args()
    required = ['inputs.json', 'pg_tool_result.json', 'native/result.json', 'native/pg.log']
    if args.final:
        required += ['native/native_closed.json', 'qualification_tool_result.json', 'close_tool_result.json']
    missing = [name for name in required if not (OUT / name).is_file()]
    if missing:
        print('Adjacent qualification pending actual consumed result: ' + ', '.join(missing))
        return 2
    prepare = runpy.run_path(str(ART / 'adjudication_adjacent_prepare.py'))
    bank = json.loads((OUT / 'inputs.json').read_text())
    selection.verify_bank(ROOT, bank)
    prepare['verify_bank'](bank)
    carried = prepare['repair_evidence']()
    assert carried == bank['repair_reconsumed']
    native = OUT / 'native'
    result = json.loads((native / 'result.json').read_text())
    tool = json.loads((OUT / 'pg_tool_result.json').read_text())
    started = json.loads((native / 'started.json').read_text())
    assert started['verification_environment'] == bank['verification_environment']
    assert started['RB_DEMO'] == '0'
    assert started['command'] == ['bash', 'scripts/run_pg_tests.sh', *[row['suite'] for row in bank['expected_suites']]]
    assert started['driver_source'] == bank['producers'][
        'docs/tasks/artifacts/peer-collab/adjudication_adjacent_run.py']
    expected = bank['expected_suites']
    raws = [(native / f'command-{i}.log').read_bytes() for i in range(1, len(expected) + 1)]
    outer = (native / 'pg.log').read_bytes()
    parsed = completed(result, tool, raws, outer, expected)
    faults = controls(expected, raws)
    report = dict(returncode=0, total_passed=sum(len(row['named_results']) for row in parsed),
                  suites=parsed, controls=faults, repair_reconsumed=carried,
                  outer=pin(outer), bank=pin((OUT / 'inputs.json').read_bytes()),
                  producer=pin(Path(__file__).read_bytes()))
    if args.final:
        for name in ('qualification_tool_result.json', 'close_tool_result.json'):
            consumed = json.loads((OUT / name).read_text())
            assert consumed['exit_code'] == 0 and consumed['consumed'] is True
        closed = json.loads((native / 'native_closed.json').read_text())
        assert closed['returncode'] == 0 and closed['cluster_removed'] is True
        report['native_closed'] = pin((native / 'native_closed.json').read_bytes())
    path = OUT / ('final_verified.json' if args.final else 'verified.json')
    with path.open('x') as output:
        output.write(json.dumps(report, indent=2) + '\n')
    print(json.dumps({key: value for key, value in report.items() if key not in ('suites', 'repair_reconsumed')}, indent=2))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
