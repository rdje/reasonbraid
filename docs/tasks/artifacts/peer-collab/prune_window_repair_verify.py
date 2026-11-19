"""Join actual R0758 exits, raw logs, original counterexamples and independent states."""
from copy import deepcopy
from datetime import datetime, timedelta
from pathlib import Path
import argparse
import hashlib
import json
import re
import runpy
import subprocess
import sys

import prune_window_expectation_custody as expectations

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/repair'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def completed(result, tool, raws, outer, bank, reader):
    assert result['public_returncode'] == tool['exit_code'] == 0
    assert tool['consumed'] is True and result['diagnostic_error'] is None
    assert result['outer'] == pin(outer)
    assert set(result['raw_commands']) == {'command-1.log', 'command-2.log', 'command-3.log'}
    parsed = []
    for index, expected in enumerate(bank['expected_suites'], 1):
        raw = raws[index - 1]
        assert result['raw_commands'][f'command-{index}.log'] == pin(raw)
        assert outer.count(raw) == 1
        parsed.append(dict(suite=expected['suite'], raw=pin(raw), **reader['native'](raw, expected['named_results'])))
    rows, codec = reader['windows'](raws[0])
    return parsed, rows, codec


def rust(bank, reader, expected):
    tool = json.loads((OUT / 'rust_tool_result.json').read_text())
    assert tool['consumed'] is True and tool['exit_code'] == 0
    gates = json.loads((OUT / 'rust_gates.json').read_text())
    assert [row['gate'] for row in gates] == ['strict_clippy', 'library', 'fmt']
    for row in gates:
        assert row['state'] == 'completed' and row['returncode'] == 0
        assert row.get('environment', {}) == bank.get('verification_environment', {})
        assert pin((ROOT / row['output']['path']).read_bytes()) == {key: row['output'][key] for key in ('bytes', 'sha256')}
    assert gates[0]['argv'] == ['cargo', 'clippy', '--locked', '-p', 'reasonbraid-server', '--all-targets', '--', '-D', 'warnings']
    strict = (OUT / 'strict_clippy.log').read_text()
    assert 'Finished `dev` profile' in strict and not re.search(r'^warning(?:\[|:)', strict, re.M)
    library = reader['native']((OUT / 'library.log').read_bytes(), expected['named_results'])
    assert library['summary'] == ['ok', '294', '0', '4', '0', '0']
    assert not (OUT / 'fmt.log').read_bytes()
    return dict(gates=gates, library=library)


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--final', action='store_true')
    modes.add_argument('--rust-only', action='store_true')
    modes.add_argument('--expectations-only', metavar='target/FRESH/custody.json')
    args = parser.parse_args(arguments)
    if args.expectations_only is not None:
        try:
            print(json.dumps(expectations.prepare(ROOT, args.expectations_only), sort_keys=True))
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'checked-window expectation preflight refused: {error}', file=sys.stderr)
            return 1
        return 0
    required = ['inputs.json']
    if args.rust_only or args.final:
        required += ['rust_tool_result.json', 'rust_gates.json', 'strict_clippy.log', 'library.log', 'fmt.log']
    if not args.rust_only:
        required += ['native/result.json', 'pg_tool_result.json', 'native/pg.log',
                     'native/command-1.log', 'native/command-2.log', 'native/command-3.log']
    if args.final:
        required += ['native/native_closed.json']
    missing = [name for name in required if not (OUT / name).is_file()]
    if missing:
        print('checked-window qualification pending actual consumed result: ' + ', '.join(missing))
        return 2
    bank = json.loads((OUT / ('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())
    for field in ('inputs', 'historical_producers', 'producers'):
        for name, value in bank[field].items():
            assert pin((ROOT / name).read_bytes()) == value, name
    checked = expectations.verify_bank(ROOT, bank)
    source = bank['source_identity']
    assert pin((ROOT / source['path']).read_bytes()) == {key: source[key] for key in ('bytes', 'sha256')}
    reader = runpy.run_path(str(ART / 'prune_window_repair_readbacks.py'))
    assert reader['calendar_controls']() == 48
    if args.rust_only:
        expected = checked['library']
        result = rust(bank, reader, expected)
        prior = expected['prior_native']
        previous = (ROOT / prior['path']).read_bytes()
        assert pin(previous) == {key: prior[key] for key in ('bytes', 'sha256')}
        previous_names = {name: value for name, value in expected['named_results'].items() if name != expected['new_unit']}
        assert len(previous_names) == 297
        reader['native'](previous, previous_names)
        raw = (OUT / 'library.log').read_bytes()
        assert b'294 passed' in raw and b'... ignored' in raw
        controls = {
            'wrong_summary': raw.replace(b'294 passed', b'295 passed', 1),
            'changed_ignore': raw.replace(b'... ignored', b'... ok', 1),
            'missing_summary': raw[:raw.index(b'test result:')],
        }
        refused = []
        for label, changed in controls.items():
            try: reader['native'](changed, expected['named_results'])
            except AssertionError: refused.append(label)
            else: raise AssertionError('missed library protocol fault ' + label)
        try: reader['native'](raw, previous_names)
        except AssertionError: refused.append('missing_new_unit')
        else: raise AssertionError('new unit was not independently present')
        report = dict(returncode=0, **result, exact_prior_names=297, copied_faults=refused,
                      calendar_controls=48, producer=pin(Path(__file__).read_bytes()))
        (OUT / 'rust_verified.json').write_text(json.dumps(report, indent=2) + '\n')
        print('Strict all-target lint/library294+4 exact298/fmt0; prior297 exact/four protocol faults refuse')
        return 0
    # The old exact failures remain counterexamples under the new desired reader.
    old_reader = runpy.run_path(str(ART / 'prune_window_readbacks.py'))
    baseline = bank['original_native']
    old_raw = (ROOT / baseline['path']).read_bytes()
    assert pin(old_raw) == {key: baseline[key] for key in ('bytes', 'sha256')}
    old_expected = checked['original']
    old = old_reader['native'](old_raw, old_expected)
    refused = []
    for row in old['rows']:
        try: reader['state'](row)
        except AssertionError:
            assert row['case'] in ('duration_overflow', 'date_overflow', 'store_unsupported')
            refused.append(row['case'])
        else:
            assert row['case'] in ('negative', 'zero', 'normal', 'supported_large')
    assert refused == ['duration_overflow', 'date_overflow', 'store_unsupported']
    native = OUT / 'native'
    result = json.loads((native / 'result.json').read_text())
    started = json.loads((native / 'started.json').read_text())
    assert started.get('verification_environment', {}) == bank.get('verification_environment', {})
    assert started['driver_source'] == bank['producers']['docs/tasks/artifacts/peer-collab/prune_window_repair_run.py']
    tool = json.loads((OUT / 'pg_tool_result.json').read_text())
    raws = [(native / f'command-{index}.log').read_bytes() for index in range(1, 4)]
    outer = (native / 'pg.log').read_bytes()
    parsed, rows, codec = completed(result, tool, raws, outer, bank, reader)
    faults = []
    for label in ('receipt', 'quarantine', 'epoch', 'refusal_code', 'refusal_message', 'effect', 'recovery', 'cutoff_clock', 'grant'):
        changed = deepcopy(rows)
        if label == 'receipt': changed[4]['reply']['receipt'] = 'wrong'
        elif label == 'quarantine':
            retained = next(item for item in changed[4]['after']['inbox'] if item['quarantined_at'] is not None)
            retained['quarantine_reason'] = 'changed'
        elif label == 'epoch': changed[4]['after']['tenant'][0]['revocation_epoch'] += 1
        elif label in ('refusal_code', 'refusal_message'):
            key = 'code' if label == 'refusal_code' else 'message'
            changed[4]['reply']['body'][key] = 'wrong'
            changed[4]['reply']['text'] = json.dumps(changed[4]['reply']['body'])
        elif label == 'effect': changed[4]['after']['effects'] = [deepcopy(changed[1]['after']['effects'][0])]
        elif label == 'recovery': changed[4]['recovery']['status'] = 500
        elif label == 'cutoff_clock':
            cutoff = datetime.fromisoformat(changed[1]['reply']['body']['cutoff_at'])
            changed[1]['reply']['body']['cutoff_at'] = (cutoff + timedelta(seconds=1)).isoformat()
            changed[1]['reply']['text'] = json.dumps(changed[1]['reply']['body'])
        else: changed[4]['after']['admissions'][0]['grant_id'] = 'wrong'
        try:
            for row in changed: reader['state'](row)
        except (AssertionError, ValueError): faults.append(label)
        else: raise AssertionError('missed state fault ' + label)
    for label in ('floor', 'lower_refusal', 'codec_recovery'):
        changed = deepcopy(codec)
        if label == 'floor': changed['floor_epoch'] += 1
        elif label == 'lower_refusal': changed['below_error_code'] = 'connection_failed'
        else: changed['healthy_query'] = 0
        try: reader['codec'](changed)
        except AssertionError: faults.append(label)
        else: raise AssertionError('missed codec fault ' + label)
    for label in ('public_exit', 'tool_exit', 'observer_error', 'raw_pin', 'outer_pin'):
        changed_result, changed_tool = deepcopy(result), deepcopy(tool)
        if label == 'public_exit': changed_result['public_returncode'] = 1
        elif label == 'tool_exit': changed_tool['exit_code'] = 1
        elif label == 'observer_error': changed_result['diagnostic_error'] = 'missing'
        elif label == 'raw_pin': changed_result['raw_commands']['command-1.log']['sha256'] = '0' * 64
        else: changed_result['outer']['sha256'] = '0' * 64
        try: completed(changed_result, changed_tool, raws, outer, bank, reader)
        except AssertionError: faults.append(label)
        else: raise AssertionError('missed completion fault ' + label)
    report = dict(returncode=0, suites=parsed, total_passed=sum(len(row['named_results']) for row in parsed),
                  window_states=len(rows), codec=codec, original_failures_still_refused=refused,
                  calendar_controls=48, copied_faults=faults, producer=pin(Path(__file__).read_bytes()))
    if args.final:
        closed = json.loads((native / 'native_closed.json').read_text())
        assert closed['returncode'] == 0 and closed['cluster_removed'] is True
        report['rust'] = rust(bank, reader, checked['library'])
        report['native_closed'] = pin((native / 'native_closed.json').read_bytes())
    (OUT / ('final_verified.json' if args.final else 'focused_verified.json')).write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps({key: value for key, value in report.items() if key not in ('suites', 'rust')}, indent=2))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
