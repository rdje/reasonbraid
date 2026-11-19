"""Independent HTTP/receipt/storage reader and damaged-copy controls for DOC0302."""
from copy import deepcopy
from datetime import datetime, timedelta
from decimal import Decimal
from pathlib import Path
import hashlib
import json
import re
import uuid

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/original'
CASES = ['negative', 'zero', 'normal', 'supported_large', 'duration_overflow',
         'date_overflow', 'store_unsupported']
AGES = [-1, 0, 60, 86400, 2**63 - 1, (2**63 - 1) // 1000, 315360000000]


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def instant(value):
    return datetime.fromisoformat(value)


def new_rows(before, after):
    old = {row['record_id']: row for row in before}
    current = {row['record_id']: row for row in after}
    assert len(old) == len(before) and len(current) == len(after)
    assert all(current.get(key) == value for key, value in old.items())
    return [value for key, value in current.items() if key not in old]


def admission(row, before, after, reply, age, deleted, status=200):
    added = new_rows(before['admissions'], after['admissions'])
    assert len(added) == 1
    record, = added
    receipt = reply['receipt']
    assert reply['kind'] == 'http' and reply['status'] == status and receipt
    assert record['record_id'] == receipt
    assert record['tenant_id'] == record['target_tenant'] == row['request']['tenant_id']
    assert record['decision'] == 'allowed' and record['action'] == 'tenant_admin'
    assert record['actor'] == 'agt_' + str(uuid.uuid5(uuid.NAMESPACE_OID, 'human:' + row['principal']))
    grant, = [g for g in before['grants'] if g['grant_id'] == record['grant_id']]
    parent, = [b for b in before['boundaries'] if b['boundary_id'] == record['boundary_id']]
    assert grant['subject_kind'] == 'human' and grant['subject_id'] == row['principal']
    assert grant['boundary_id'] == parent['boundary_id']
    assert grant['status'] == parent['status'] == 'active'
    at = instant(record['decided_at'])
    for source in (grant, parent):
        assert instant(source['valid_from']) <= at < instant(source['expires_at'])
    effects = new_rows(before['effects'], after['effects'])
    if status == 400:
        assert not effects and reply['body']['code'] == 'invalid_command'
        assert reply['body']['message'] == 'min_age_seconds must be >= 0'
        return
    effect, = effects
    assert effect['record_id'] == receipt and effect['tenant_id'] == record['tenant_id']
    assert effect['operation'] == {'kind': 'node_inbox_prune', 'node_id': row['request']['node_id']}
    assert effect['submitted_reason'] is None and instant(effect['effected_at']) == at
    assert effect['outcome']['kind'] == ('applied' if deleted else 'no_op')
    body = reply['body']
    assert set(body) == {'deleted', 'deleted_delivered', 'deleted_expired', 'deleted_revoked',
                         'before', 'after', 'cutoff_at'}
    assert {key: value for key, value in body.items() if key != 'cutoff_at'} == {
        'deleted': deleted, 'deleted_delivered': deleted, 'deleted_expired': 0,
        'deleted_revoked': 0, 'before': len(before['inbox']), 'after': len(after['inbox'])}
    assert at - instant(body['cutoff_at']) == timedelta(seconds=age)


def state(row):
    case = row['case']
    assert case in CASES and row['request']['min_age_seconds'] == AGES[CASES.index(case)]
    assert row['duration_max_seconds'] == (2**63 - 1) // 1000
    assert row['duration_supported'] == (case != 'duration_overflow')
    assert row['date_supported'] == (case not in ('duration_overflow', 'date_overflow'))
    assert (row['probe_cutoff'] is not None) == row['date_supported']
    backend = row['backend']
    assert 160000 <= int(backend['version_num']) < 170000
    assert 'BC' in backend['finite_floor'] and backend['timezone'] in ('UTC', 'Etc/UTC')
    if case == 'store_unsupported':
        assert row['probe_cutoff'].startswith('-'), 'Chrono supports a negative Gregorian year'
        # Epoch comparison avoids Python datetime's unsupported BC dates.
        proposed = Decimal(str(instant(row['probe_at']).timestamp())) - Decimal(AGES[-1])
        assert proposed < Decimal(backend['finite_floor_epoch'])
    before, after, recovered = (row[key] for key in ('before', 'after', 'recovered'))
    assert not before['admissions'] and not before['effects']
    assert len(before['tenant']) == len(before['nodes']) == len(before['enrollments']) == 1
    assert before['tenant'][0]['tenant_id'] == row['request']['tenant_id']
    assert before['nodes'][0]['node_id'] == row['request']['node_id']
    assert before['enrollments'][0]['principal_id'] == row['principal']
    assert len(before['inbox']) == 2
    removable, = [item for item in before['inbox'] if item['quarantined_at'] is None]
    retained, = [item for item in before['inbox'] if item['quarantined_at'] is not None]
    assert removable['command_id'] == 'cmd_window_removable'
    assert retained['command_id'] == 'cmd_window_quarantine'
    assert retained['quarantine_reason'] == 'retained quarantine evidence'
    for item in before['inbox']:
        assert item['node_id'] == row['request']['node_id'] and item['tenant_id'] == row['request']['tenant_id']
        assert item['authz_ref'] is None and item['offered_at'] is None
        assert item['acknowledged_at'] is not None
    removed = case in ('zero', 'normal')
    assert after['inbox'] == ([retained] if removed else before['inbox'])
    assert recovered['inbox'] == [retained]
    for key in before:
        if key not in ('inbox', 'admissions', 'effects'):
            assert before[key] == after[key] == recovered[key], key
    reply = row['reply']
    for response in (reply, row['recovery']):
        if response['kind'] == 'http':
            assert json.loads(response['text']) == response['body']
    if case in ('zero', 'normal', 'supported_large'):
        admission(row, before, after, reply, AGES[CASES.index(case)], int(removed))
    elif case == 'negative':
        admission(row, before, after, reply, -1, 0, 400)
    else:
        assert after['admissions'] == before['admissions'] and after['effects'] == before['effects']
        if case == 'store_unsupported':
            assert reply['kind'] == 'http' and reply['status'] == 500
            assert reply['receipt'] is None and reply['body']['code'] == 'dependency_unavailable'
        else:
            assert reply['kind'] == 'transport_error'
            assert reply['timeout'] is False and reply['connect'] is False
            assert 'IncompleteMessage' in reply['debug']
    admission(row, after, recovered, row['recovery'], 60, int(not removed))


def native(raw, expected):
    text = raw.decode()
    summaries = list(re.finditer(
        r'^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out;',
        text, re.M))
    assert len(summaries) == 1
    summary, = summaries
    starts = list(re.finditer(r'^test (\S+) \.\.\. ', text, re.M))
    results = {}
    for index, match in enumerate(starts):
        end = starts[index + 1].start() if index + 1 < len(starts) else summary.start()
        verdict = re.findall(r'^(ok|FAILED|ignored)\s*$', text[match.end():end], re.M)
        assert len(verdict) == 1 and match[1] not in results
        results[match[1]] = verdict[0]
    assert results == expected
    assert summary.groups() == ('FAILED', '16', '3', '0', '0', '0')
    assert not re.search(r'^warning(?:\[|:)', text, re.M)
    rows = [json.loads(value) for value in re.findall(r'PRUNE_WINDOW_JSON (\{[^\n]*\})', text)]
    assert [row['case'] for row in rows] == CASES
    for row in rows:
        state(row)
    # The BEGIN/record boundaries tie each handler panic or SQL error to its request.
    for case, marker in [('duration_overflow', 'TimeDelta::seconds out of bounds'),
                         ('date_overflow', 'DateTime - TimeDelta overflowed'),
                         ('store_unsupported', 'timestamp out of range')]:
        begin = text.index('PRUNE_WINDOW_BEGIN ' + case)
        end = text.index('PRUNE_WINDOW_JSON ', begin)
        segment = text[begin:end]
        assert marker in segment.replace('`', ''), (case, segment)
        if case == 'duration_overflow':
            assert 'panicked at' in segment and 'chrono-0.4.45' in segment
        elif case == 'date_overflow':
            assert 'panicked at crates/reasonbraid-server/src/authority/node_admin.rs:1731:26:' in segment
        else:
            assert 'control api: database error:' in segment and 'panicked at' not in segment
    return dict(summary=list(summary.groups()), named_results=results, rows=rows)


def completed(result, tool, raw, outer, expected):
    assert result['public_returncode'] == tool['exit_code'] == 101
    assert result['diagnostic_error'] is None
    assert pin(raw) == result['raw_commands']['command-1.log']
    assert pin(outer) == result['outer'] and outer.count(raw) == 1
    return native(raw, expected)


def run_controls(result, tool, raw, outer, expected):
    parsed = completed(result, tool, raw, outer, expected)
    faults = []
    for label in ('quarantine', 'source_epoch', 'receipt', 'effect', 'recovery', 'duration_premise', 'transport_timeout'):
        rows = deepcopy(parsed['rows'])
        if label == 'quarantine': rows[1]['after']['inbox'][0]['quarantine_reason'] = 'changed'
        elif label == 'source_epoch': rows[1]['after']['tenant'][0]['revocation_epoch'] += 1
        elif label == 'receipt': rows[1]['reply']['receipt'] = 'wrong'
        elif label == 'effect': rows[1]['after']['effects'][0]['outcome'] = {'kind': 'no_op'}
        elif label == 'recovery': rows[4]['recovery']['status'] = 500
        elif label == 'duration_premise': rows[4]['duration_supported'] = True
        else: rows[4]['reply']['timeout'] = True
        try:
            for row in rows: state(row)
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('missed state fault ' + label)
    for label in ('public_exit', 'tool_exit', 'observer_error', 'raw_pin', 'outer_pin'):
        changed, consumed = deepcopy(result), deepcopy(tool)
        if label == 'public_exit': changed['public_returncode'] = 0
        elif label == 'tool_exit': consumed['exit_code'] = 0
        elif label == 'observer_error': changed['diagnostic_error'] = 'missing'
        elif label == 'raw_pin': changed['raw_commands']['command-1.log']['sha256'] = '0' * 64
        else: changed['outer']['sha256'] = '0' * 64
        try: completed(changed, consumed, raw, outer, expected)
        except AssertionError: faults.append(label)
        else: raise AssertionError('missed completion fault ' + label)
    # An error without the corresponding native panic/database diagnostic cannot qualify.
    for label, old in [('panic_attribution', b'TimeDelta::seconds out of bounds'),
                       ('date_caller_attribution', b'node_admin.rs:1731:26'),
                       ('store_attribution', b'control api: database error:')]:
        try: native(raw.replace(old, b'UNQUALIFIED_DIAGNOSTIC'), expected)
        except AssertionError: faults.append(label)
        else: raise AssertionError('missed native diagnostic fault ' + label)
    report = dict(returncode=0, consumed_exit=tool['exit_code'], raw=pin(raw), outer=pin(outer),
                  summary=parsed['summary'], named_results=parsed['named_results'],
                  cases=CASES, backends=[row['backend'] for row in parsed['rows']],
                  copied_faults=faults, reader=pin(Path(__file__).read_bytes()),
                  scope='seven stored-acknowledgement HTTP windows and recovery; no node/provider/billing execution')
    return report


def legacy_main():
    import prune_window_original_expectations as expectations
    bank = json.loads((OUT / ('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())
    expected = expectations.verify_bank(ROOT, bank)
    result = json.loads((OUT / 'result.json').read_text())
    tool = json.loads((OUT / 'driver_tool_result.json').read_text())
    started = json.loads((OUT / 'started.json').read_text())
    assert started['driver_source'] == bank['producers']['docs/tasks/artifacts/peer-collab/prune_window_run.py']
    raw, outer = ((OUT / name).read_bytes() for name in ('command-1.log', 'pg.log'))
    for field in ('inputs', 'producers', 'historical_producers'):
        for name, value in bank[field].items():
            assert pin((ROOT / name).read_bytes()) == value, name
    report = run_controls(result, tool, raw, outer, expected)
    (OUT / 'verified.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps({key: value for key, value in report.items() if key not in ('backends', 'named_results')}, indent=2))


def main(arguments=None):
    import argparse
    import subprocess
    import sys
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--retained-controls', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    if args.retained_controls:
        import prune_window_retained_custody as custody
        try:
            print(json.dumps(custody.prepare(args.retained_controls), sort_keys=True))
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'retained window controls refused: {error}', file=sys.stderr)
            return 1
        return 0
    legacy_main()
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
