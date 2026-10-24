"""Independently check complete Shared-compatibility prune observations."""
from copy import deepcopy
from datetime import datetime, timedelta
import json
import re
import uuid


def readbacks(text):
    rows = [json.loads(line) for line in re.findall(r'ADMIN_PRUNE_SHARED_JSON (\{[^\n]*\})', text)]
    assert len(rows) == 3
    assert {row['case'] for row in rows} == {'HumanTarget', 'SameRoleTarget', 'ForeignCaller'}
    return rows


def desired(row):
    case, principal, tenant = row['case'], row['principal'], row['tenant']
    assert row['holder_present'] is True and row['holder_pid'] > 0
    if case == 'ForeignCaller':
        assert row['holder_tenant'] != tenant
    else:
        assert row['holder_tenant'] == tenant
    before, after = row['before'], row['after']
    assert len(before['inbox']) == 2 and len(after['inbox']) == 1
    removed, = [item for item in before['inbox'] if item['quarantined_at'] is None]
    retained, = [item for item in before['inbox'] if item['quarantined_at'] is not None]
    assert removed['node_id'] == retained['node_id']
    assert removed['tenant_id'] == retained['tenant_id'] == tenant
    assert retained['quarantine_reason'] == 'retained quarantine evidence'
    expected = deepcopy(before)
    expected['inbox'] = [retained]
    assert after == expected, 'quarantine/cursor/other target fields changed'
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
    assert effect['operation'] == {'kind': 'node_inbox_prune', 'node_id': removed['node_id']}
    assert effect['outcome'] == {'kind': 'applied'} and effect['submitted_reason'] is None
    at = datetime.fromisoformat(record['decided_at'])
    assert at == datetime.fromisoformat(effect['effected_at'])
    assert datetime.fromisoformat(source['valid_from']) <= at < datetime.fromisoformat(source['expires_at'])
    assert datetime.fromisoformat(parent['valid_from']) <= at < datetime.fromisoformat(parent['expires_at'])
    assert set(body) == {'deleted', 'deleted_delivered', 'deleted_expired', 'deleted_revoked', 'before', 'after', 'cutoff_at'}
    assert {key: value for key, value in body.items() if key != 'cutoff_at'} == {
        'deleted': 1, 'deleted_delivered': 1, 'deleted_expired': 0, 'deleted_revoked': 0, 'before': 2, 'after': 1}
    cutoff = datetime.fromisoformat(body['cutoff_at'])
    assert at - cutoff == timedelta(seconds=60)
    assert datetime.fromisoformat(removed['acknowledged_at']) <= cutoff
    assert datetime.fromisoformat(retained['acknowledged_at']) <= cutoff
    assert row['epochs_before'] == row['epochs_after']
    assert len(row['epochs_before']) == 2 and len({item[0] for item in row['epochs_before']}) == 2
    assert tenant in {item[0] for item in row['epochs_before']}


def falsify(rows):
    refused = []
    for label in ('holder', 'receipt', 'subject', 'actor', 'effect', 'retained', 'cursor', 'count', 'cutoff', 'epoch'):
        row = deepcopy(rows[0])
        if label == 'holder': row['holder_present'] = False
        elif label == 'receipt': row['reply'][1] = 'different'
        elif label == 'subject': row['source']['subject_id'] = 'different'
        elif label == 'actor': row['record']['actor'] = 'different'
        elif label == 'effect': row['effect']['outcome'] = {'kind': 'no_op'}
        elif label == 'retained': row['after']['inbox'][0]['quarantine_reason'] = 'different'
        elif label == 'cursor': row['after']['cursor'] = []
        elif label == 'count': row['reply'][2]['deleted_expired'] = 1
        elif label == 'cutoff': row['reply'][2]['cutoff_at'] = row['record']['decided_at']
        else: row['epochs_after'][0][1] += 1
        try:
            desired(row)
        except AssertionError:
            refused.append(label)
        else:
            raise AssertionError('copied Shared fault admitted: ' + label)
    return refused
