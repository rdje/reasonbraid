"""R0759: independently check adjudication Shared compatibility observations."""
from copy import deepcopy
from datetime import datetime, timedelta
import json
import re
import uuid


CASES = {'HumanTarget', 'SameRoleTarget', 'ForeignCaller'}
REASON = 'controlled stored-attempt verdict'


def instant(value):
    result = datetime.fromisoformat(value)
    assert result.utcoffset() is not None
    return result


def readbacks(text):
    rows = [json.loads(value) for value in re.findall(r'ADMIN_ADJUDICATION_SHARED_JSON (\{[^\n]*\})', text)]
    assert len(rows) == 3 and {row['case'] for row in rows} == CASES
    return rows


def desired(row):
    case, principal, tenant = row['case'], row['principal'], row['tenant']
    assert case in CASES and principal
    assert row['holder_present'] is True and isinstance(row['holder_pid'], int)
    assert not isinstance(row['holder_pid'], bool) and row['holder_pid'] > 0
    if case == 'HumanTarget':
        assert row['caller_role_tenant'] is None and row['holder_tenant'] == tenant
    elif case == 'SameRoleTarget':
        assert row['caller_role_tenant'] == row['holder_tenant'] == tenant
    else:
        assert row['caller_role_tenant'] == row['holder_tenant'] != tenant
    before, after = row['before'], row['after']
    node, = before['nodes']
    old, = before['attempts']
    new, = after['attempts']
    assert node['tenant_id'] == tenant and node['node_id'] == old['node_id']
    for key in ('operator_verdict', 'operator_reason', 'operator_record', 'adjudicated_at',
                'closed_at', 'closure', 'closure_evidence'):
        assert old[key] is None
    assert before['ceilings'] == after['ceilings'] == []
    assert before['reservations'] == after['reservations'] == []
    status, receipt, body = row['reply']
    assert status == 200 and receipt
    record, source, parent, effect = [row[key] for key in ('record', 'source', 'parent', 'effect')]
    assert record['record_id'] == effect['record_id'] == receipt
    assert record['tenant_id'] == source['tenant_id'] == parent['tenant_id'] == effect['tenant_id'] == tenant
    assert record['grant_id'] == source['grant_id']
    assert record['boundary_id'] == source['boundary_id'] == parent['boundary_id']
    kind = 'human' if case == 'HumanTarget' else 'role'
    assert source['subject_kind'] == kind and source['subject_id'] == principal
    assert record['actor'] == 'agt_' + str(uuid.uuid5(uuid.NAMESPACE_OID, kind + ':' + principal))
    assert record['decision'] == 'allowed' and record['action'] == 'tenant_admin'
    assert source['status'] == parent['status'] == 'active'
    assert effect['operation'] == {'kind': 'node_attempt_adjudicate', 'node_id': old['node_id'],
                                   'attempt_id': old['attempt_id']}
    assert effect['outcome'] == {'kind': 'applied'} and effect['submitted_reason'] == REASON
    assert new['operator_verdict'] == 'failed_known' and new['operator_reason'] == REASON
    assert new['operator_record'] == receipt
    assert set(body) == {'node_id', 'attempt_id', 'verdict', 'adjudicated_at', 'applied_by_node'}
    assert body['node_id'] == old['node_id'] and body['attempt_id'] == old['attempt_id']
    assert body['verdict'] == 'failed_known' and body['applied_by_node'] is False
    at = instant(record['decided_at'])
    assert all(instant(value) == at for value in
               (effect['effected_at'], new['adjudicated_at'], body['adjudicated_at']))
    assert instant(source['valid_from']) <= at < instant(source['expires_at'])
    assert instant(parent['valid_from']) <= at < instant(parent['expires_at'])
    expected = deepcopy(before)
    for key in ('operator_verdict', 'operator_reason', 'operator_record', 'adjudicated_at'):
        expected['attempts'][0][key] = new[key]
    assert after == expected, 'unrelated target/report/closure/budget changed'
    assert row['epochs_before'] == row['epochs_after']
    epochs = row['epochs_before']
    assert len(epochs) == 2 and len({item[0] for item in epochs}) == 2
    assert {tenant, row['holder_tenant']}.issubset({item[0] for item in epochs})


def falsify(rows):
    seed = next(row for row in rows if row['case'] == 'ForeignCaller')
    refused = []
    for label in ('holder', 'holder_scope', 'caller_scope', 'receipt', 'subject', 'actor',
                  'source', 'parent', 'operation', 'outcome', 'reason', 'verdict',
                  'node_application', 'clock', 'closure', 'unrelated_target', 'empty_budget',
                  'epoch', 'source_expiry'):
        row = deepcopy(seed)
        if label == 'holder': row['holder_present'] = False
        elif label == 'holder_scope': row['holder_tenant'] = row['tenant']
        elif label == 'caller_scope': row['caller_role_tenant'] = row['tenant']
        elif label == 'receipt': row['reply'][1] = 'different'
        elif label == 'subject': row['source']['subject_id'] = 'different'
        elif label == 'actor': row['record']['actor'] = 'different'
        elif label == 'source': row['source']['status'] = 'revoked'
        elif label == 'parent': row['parent']['status'] = 'revoked'
        elif label == 'operation': row['effect']['operation']['attempt_id'] = 'different'
        elif label == 'outcome': row['effect']['outcome'] = {'kind': 'no_op'}
        elif label == 'reason': row['after']['attempts'][0]['operator_reason'] = 'different'
        elif label == 'verdict': row['reply'][2]['verdict'] = 'completed'
        elif label == 'node_application': row['reply'][2]['applied_by_node'] = True
        elif label == 'clock': row['reply'][2]['adjudicated_at'] = (instant(row['record']['decided_at']) + timedelta(seconds=1)).isoformat()
        elif label == 'closure': row['after']['attempts'][0]['closed_at'] = row['record']['decided_at']
        elif label == 'unrelated_target': row['after']['nodes'][0]['host_id'] = 'different'
        elif label == 'empty_budget':
            row['before']['reservations'] = row['after']['reservations'] = [{'reservation_id': 'out-of-scope'}]
        elif label == 'epoch': row['epochs_after'][0][1] += 1
        else: row['source']['expires_at'] = row['record']['decided_at']
        try:
            desired(row)
        except AssertionError:
            refused.append(label)
        else:
            raise AssertionError('copied Shared fault accepted: ' + label)
    return refused
