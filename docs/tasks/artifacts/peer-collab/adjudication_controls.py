"""DOC0305: qualify the reader on four retained R0747 states and corruptions."""
from copy import deepcopy
from pathlib import Path
import hashlib
import json
import runpy

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts/peer-collab'


def controls(out, expected):
    reader = runpy.run_path(str(ART / 'adjudication_readbacks.py'))
    legacy = runpy.run_path(str(ART / 'prune_historical_controls.py'))
    master = json.loads((ROOT / 'target/peer_node_admin_retirement_proof.json').read_text())
    saved = master['v2']['readbacks']
    raw = (ROOT / saved['path']).read_bytes()
    assert len(raw) == saved['bytes'] and hashlib.sha256(raw).hexdigest() == saved['sha256']
    cases = [row for row in json.loads(raw) if row['verb'] == 'Adjudicate']
    assert len(cases) == 4
    rows = []
    for case in cases:
        finished, writer = case['writer_finished_raw'], case['writer_wait_raw']
        assert finished in ('None', 'Some(true)', 'Some(false)') and writer in ('None', 'Some(Ok(None))')
        row = {key: case[key] for key in ('order', 'before', 'during', 'after')}
        row.update(reply=[case['status'], case['receipt'], case['body']],
                   retirement_reply=legacy['reply'](case['retirement_reply_raw']),
                   observed=legacy['wait'](case['observed_raw']),
                   writer_finished=None if finished == 'None' else finished == 'Some(true)',
                   writer_wait=None if writer == 'None' else {'ok': None})
        (reader['desired'] if row['order'] in ('Live', 'FreshRetired') else reader['unsafe_original'])(row)
        rows.append(row)
    (out / 'historical_rows.json').write_text(json.dumps(rows, indent=2) + '\n')
    live = next(row for row in rows if row['order'] == 'Live')
    state_faults = []
    for label in ('source', 'parent', 'actor', 'receipt', 'operation', 'verdict', 'reason',
                  'response_verdict', 'node_application', 'closure', 'report_count',
                  'unrelated_budget', 'clock', 'epoch', 'source_expiry'):
        row = deepcopy(live)
        after = row['after']
        attempt = after['target']['attempts'][0]
        if label == 'source': after['source']['status'] = 'revoked'
        elif label == 'parent': after['parent']['boundary_id'] = 'corrupt'
        elif label == 'actor': after['admissions'][0]['actor'] = 'corrupt'
        elif label == 'receipt': row['reply'][1] = 'corrupt'
        elif label == 'operation': after['effects'][0]['operation']['attempt_id'] = 'corrupt'
        elif label == 'verdict': attempt['operator_verdict'] = 'completed'
        elif label == 'reason': attempt['operator_reason'] = 'corrupt'
        elif label == 'response_verdict': row['reply'][2]['verdict'] = 'completed'
        elif label == 'node_application': row['reply'][2]['applied_by_node'] = True
        elif label == 'closure': attempt['closed_at'] = attempt['adjudicated_at']
        elif label == 'report_count': attempt['report_count'] += 1
        elif label == 'unrelated_budget': after['target']['reservations'].append({'unexpected': True})
        elif label == 'clock': row['reply'][2]['adjudicated_at'] = '2000-01-01T00:00:00+00:00'
        elif label == 'epoch':
            tenant = row['before']['source']['tenant_id']
            after['epochs'] = [[key, value + (key == tenant)] for key, value in after['epochs']]
        else:
            for phase in ('before', 'during', 'after'):
                row[phase]['source']['expires_at'] = '2000-01-01T00:00:00+00:00'
        try:
            reader['desired'](row)
        except AssertionError:
            state_faults.append(label)
        else:
            raise AssertionError('missed state fault ' + label)
    unsafe_faults = []
    for label in ('retirement_not_committed', 'missing_wait', 'retirement_failed'):
        row = deepcopy(next(row for row in rows if row['order'] == 'QueuedRetired'))
        if label == 'retirement_not_committed': row['during']['retired'] = []
        elif label == 'missing_wait': row['observed'] = None
        else: row['retirement_reply'][0] = 500
        try:
            reader['unsafe_original'](row)
        except AssertionError:
            unsafe_faults.append(label)
        else:
            raise AssertionError('missed unsafe-state fault ' + label)
    passed = sum(value == 'ok' for value in expected.values())
    failed = sum(value == 'FAILED' for value in expected.values())
    text = ''.join('ADMIN_ADJUDICATION_JSON ' + json.dumps(row) + '\n' for row in rows)
    text += ''.join('test ' + name + ' ... ' + result + '\n' for name, result in expected.items())
    text += f'test result: FAILED. {passed} passed; {failed} failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s\n'
    fixture = out / 'synthetic_native.log'
    fixture.write_text(text)
    reader['native'](fixture, expected)
    protocol_faults = []
    for label in ('missing_row', 'duplicate_row', 'bad_json', 'extra_name', 'summary', 'verdict'):
        lines = text.splitlines(True)
        if label == 'missing_row': damaged = ''.join(lines[1:])
        elif label == 'duplicate_row': damaged = text + lines[0]
        elif label == 'bad_json': damaged = text.replace('ADMIN_ADJUDICATION_JSON {', 'ADMIN_ADJUDICATION_JSON {broken', 1)
        elif label == 'extra_name': damaged = text.replace('test result:', 'test unexpected ... ok\ntest result:')
        elif label == 'summary': damaged = text.replace(f'{passed} passed;', f'{passed + 1} passed;')
        else: damaged = text.replace(' ... FAILED', ' ... ok', 1)
        fixture.write_text(damaged)
        try:
            reader['native'](fixture, expected)
        except (AssertionError, json.JSONDecodeError):
            protocol_faults.append(label)
        else:
            raise AssertionError('missed protocol fault ' + label)
    fixture.write_text(text)
    report = dict(returncode=0, historical_source=saved, historical_rows=4,
                  desired_positives=['Live', 'FreshRetired'], unsafe_cases=['QueuedRetired', 'EarlierAction'],
                  state_faults=state_faults, unsafe_faults=unsafe_faults, protocol_faults=protocol_faults,
                  scope='retained R0747 states and copied/synthetic controls; no new native execution')
    (out / 'controls.json').write_text(json.dumps(report, indent=2) + '\n')
    return report
