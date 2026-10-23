"""Independent bounded possible-duplicate replay snapshots and native outcomes.

Stored-target fixtures qualify no provider retry, node journal or billing result."""
from copy import deepcopy
from datetime import datetime
import hashlib
import json
from pathlib import Path
import re
import uuid


def instant(value):
    return datetime.fromisoformat(value)


def foundation(row):
    before, during, after = (row[key] for key in ('before', 'during', 'after'))
    source, parent = before['source'], before['parent']
    tenant, caller = source['tenant_id'], source['subject_id']
    epochs = dict(before['epochs'])
    assert len(epochs) == 2 and tenant in epochs
    foreign = next(key for key in epochs if key != tenant)
    assert source['status'] == parent['status'] == 'active'
    assert source['subject_kind'] == 'role' and source['actions'] == ['tenant_admin']
    assert source['selector'] == {'kind': 'tenant_wide'}
    assert source['boundary_id'] == parent['boundary_id'] and parent['tenant_id'] == tenant
    assert not before['admissions'] and not before['effects'] and not before['retired']
    for snap in (during, after):
        assert snap['source'] == source and snap['parent'] == parent
    assert during['target'] == before['target']
    assert not during['admissions'] and not during['effects']
    assert dict(after['epochs'])[tenant] == epochs[tenant]
    retirement = row['retirement_reply']
    if retirement is None:
        assert row['order'] == 'Live'
        assert not during['retired'] and not after['retired']
        assert after['caller_local_grant'] == 'active'
        assert dict(after['epochs'])[foreign] == epochs[foreign]
    else:
        assert retirement[0] == 200 and retirement[1]
        assert retirement[2]['role_id'] == caller
        assert after['retired'] == [caller] and after['caller_local_grant'] == 'revoked'
        assert dict(after['epochs'])[foreign] == epochs[foreign] + 1
    return before, during, after, source, parent, caller


def applied(row):
    before, during, after, source, parent, caller = foundation(row)
    reply = row['reply']
    assert reply[0] == 200 and reply[1]
    assert len(after['admissions']) == len(after['effects']) == 1
    admission, effect = after['admissions'][0], after['effects'][0]
    assert admission['record_id'] == effect['record_id'] == reply[1]
    assert admission['tenant_id'] == effect['tenant_id'] == source['tenant_id']
    assert admission['grant_id'] == source['grant_id']
    assert admission['boundary_id'] == source['boundary_id']
    assert admission['decision'] == 'allowed' and admission['action'] == 'tenant_admin'
    assert admission['actor'] == 'agt_' + str(uuid.uuid5(uuid.NAMESPACE_OID, 'role:' + caller))
    assert effect['outcome'] == {'kind': 'applied'}
    assert effect['submitted_reason'] == 'controlled possible-duplicate fixture authorization'
    assert len(before['target']['inbox']) == len(after['target']['inbox']) == 1
    old, new = before['target']['inbox'][0], after['target']['inbox'][0]
    assert old['quarantined_at'] is not None
    assert old['quarantine_reason'] == 'dead-lettered: retry_requires_authorization'
    assert effect['operation'] == {
        'kind': 'node_command_replay_possible_duplicate', 'node_id': old['node_id'],
        'command_id': old['command_id']}
    assert reply[2]['node_id'] == old['node_id'] and reply[2]['command_id'] == old['command_id']
    assert len(before['target']['cursor']) == len(after['target']['cursor']) == 1
    assert new['quarantined_at'] is None and new['quarantine_reason'] is None
    assert new['cursor'] > max(old['cursor'], before['target']['cursor'][0]['high_water'])
    assert new['revocation_epoch'] == dict(after['epochs'])[source['tenant_id']]
    decision_at = instant(new['decided_at'])
    assert all(instant(value) == decision_at for value in (
        reply[2]['replayed_at'], admission['decided_at'], effect['effected_at']))

    dimensions = {'calls': 1, 'input_tokens': 2000, 'output_tokens': 2000, 'wall_clock_seconds': 120}
    ceiling_dims = {'calls': 3, 'input_tokens': 6000, 'output_tokens': 6000, 'wall_clock_seconds': 360}
    assert len(before['target']['ceilings']) == len(before['target']['reservations']) == 1
    ceiling, original = before['target']['ceilings'][0], before['target']['reservations'][0]
    assert ceiling['dimensions'] == ceiling_dims and original['dimensions'] == dimensions
    assert original['status'] == 'active' and original['outcome_unknown_at']
    assert original['outcome_unknown_node_id'] == old['node_id']
    assert original['outcome_unknown_attempt_id'].startswith('patt_')
    assert original['ceiling_id'] == ceiling['ceiling_id']
    assert original['tenant_id'] == ceiling['tenant_id'] == source['tenant_id']
    assert original['thread_id'] == ceiling['thread_id'] == old['thread_id']
    assert old['payload']['reservation']['reservation_id'] == original['reservation_id']
    assert len(after['target']['reservations']) == 2
    retained, = [r for r in after['target']['reservations'] if r['reservation_id'] == original['reservation_id']]
    assert retained == original, 'original unknown-outcome hold changed'
    fresh, = [r for r in after['target']['reservations'] if r['reservation_id'] != original['reservation_id']]
    assert fresh['reservation_id'] == reply[2]['reservation_id']
    expected_fresh = deepcopy(original)
    for key in ('reservation_id', 'created_at', 'expires_at'):
        expected_fresh[key] = fresh[key]
    for key in ('outcome_unknown_at', 'outcome_unknown_node_id', 'outcome_unknown_attempt_id', 'potentially_consumed_at'):
        if key in expected_fresh:
            expected_fresh[key] = None
    assert fresh == expected_fresh, 'fresh bounded hold differs from the reviewed constructor'
    assert instant(fresh['created_at']) == decision_at
    assert (instant(fresh['expires_at']) - decision_at).total_seconds() == 600
    reference = new['payload']['reservation']
    assert set(reference) == {'reservation_id', 'dimensions', 'issued_at', 'expires_at'}
    assert reference['reservation_id'] == fresh['reservation_id'] and reference['dimensions'] == dimensions
    assert instant(reference['issued_at']) == instant(fresh['created_at'])
    assert instant(reference['expires_at']) == instant(fresh['expires_at'])
    for key, amount in dimensions.items():
        assert original['dimensions'][key] + fresh['dimensions'][key] <= ceiling_dims[key]

    expected = deepcopy(before['target'])
    for key in ('quarantined_at', 'quarantine_reason', 'decided_at', 'revocation_epoch', 'cursor'):
        expected['inbox'][0][key] = new[key]
    expected['inbox'][0]['payload']['allow_possible_duplicate'] = True
    expected['inbox'][0]['payload']['reservation'] = reference
    expected['cursor'][0]['high_water'] = new['cursor']
    expected['reservations'] = sorted([original, fresh], key=lambda row: row['reservation_id'])
    assert after['target'] == expected
    assert instant(source['valid_from']) <= decision_at < instant(source['expires_at'])
    assert instant(parent['valid_from']) <= decision_at < instant(parent['expires_at'])
    return decision_at


def desired(row):
    before, during, after, source, parent, caller = foundation(row)
    if row['order'] in ('FreshRetired', 'QueuedRetired'):
        assert row['reply'][0] == 403 and row['reply'][1] is None, 'retired caller applied a fresh replay'
        assert during['retired'] == [caller]
        assert after['target'] == before['target']
        assert not after['admissions'] and not after['effects']
        if row['order'] == 'QueuedRetired':
            wait = row['observed']
            assert wait['blockers'] and 'tenant_authority_guards' in wait['query']
            assert 'FOR SHARE' in wait['query']
    else:
        applied(row)
        if row['order'] == 'EarlierAction':
            assert row['writer_finished'] is False and not during['retired'], 'retirement overtook an admitted replay'
            first, writer = row['observed'], row['writer_wait']['ok']
            assert 'INSERT INTO administrative_effects' in first['query']
            assert first['blockers'] and first['pid'] in writer['blockers']
            assert 'tenant_authority_guards' in writer['query']


def readbacks(text):
    rows = [json.loads(value) for value in re.findall(
        r'ADMIN_DUPLICATE_REPLAY_JSON (\{[^\n]*\})', text)]
    assert len(rows) == 4
    assert {row['order'] for row in rows} == {
        'Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'}
    return rows


def native(path, expected):
    data = path.read_bytes()
    text = data.decode()
    summaries = list(re.finditer(
        r'^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out;',
        text, re.M))
    assert len(summaries) == 1, 'one complete native summary required'
    summary = summaries[0]
    starts = list(re.finditer(r'^test (\S+) \.\.\. ', text, re.M))
    observed = {}
    for index, match in enumerate(starts):
        end = starts[index + 1].start() if index + 1 < len(starts) else summary.start()
        # A native result can be on the same line as its start or after captured output.
        statuses = re.findall(r'^(ok|FAILED|ignored)\s*$', text[match.end():end], re.M)
        assert len(statuses) == 1 and match[1] not in observed, (match[1], statuses)
        observed[match[1]] = statuses[0]
    assert observed == expected, 'exact named population and verdicts required'
    failed = sum(value == 'FAILED' for value in expected.values())
    passed = sum(value == 'ok' for value in expected.values())
    assert len(expected) == passed + failed
    assert summary.groups() == ('FAILED' if failed else 'ok', str(passed), str(failed), '0', '0', '0')
    return {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest(),
            'summary': summary.groups(), 'named_results': observed, 'readbacks': readbacks(text)}
