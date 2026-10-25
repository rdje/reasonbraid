"""DOC0305: exact stored adjudication states and native named outcomes."""
from copy import deepcopy
from datetime import datetime
from pathlib import Path
import hashlib
import json
import re
import runpy
import uuid

ROOT = Path(__file__).resolve().parents[4]
FOUNDATION = ROOT / 'docs/tasks/artifacts/peer-collab/duplicate_replay_readbacks.py'
foundation = runpy.run_path(str(FOUNDATION))['foundation']
REASON = 'controlled stored-attempt verdict'
ORDERS = {'Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'}


def applied(row):
    before, during, after, source, parent, caller = foundation(row)
    assert before['caller_local_grant'] == 'active'
    status, receipt, body = row['reply']
    assert status == 200 and receipt
    assert len(after['admissions']) == len(after['effects']) == 1
    admission, effect = after['admissions'][0], after['effects'][0]
    assert admission['record_id'] == effect['record_id'] == receipt
    assert admission['tenant_id'] == effect['tenant_id'] == source['tenant_id']
    assert admission['grant_id'] == source['grant_id'] and admission['boundary_id'] == source['boundary_id']
    assert admission['decision'] == 'allowed' and admission['action'] == 'tenant_admin'
    assert admission['actor'] == 'agt_' + str(uuid.uuid5(uuid.NAMESPACE_OID, 'role:' + caller))
    assert effect['outcome'] == {'kind': 'applied'} and effect['submitted_reason'] == REASON
    assert len(before['target']['attempts']) == len(after['target']['attempts']) == 1
    old, new = before['target']['attempts'][0], after['target']['attempts'][0]
    assert old['operator_verdict'] is old['operator_reason'] is old['operator_record'] is old['adjudicated_at'] is None
    assert old['closed_at'] is old['closure'] is old['closure_evidence'] is None
    assert new['operator_verdict'] == 'failed_known' and new['operator_reason'] == REASON
    assert new['operator_record'] == receipt
    assert effect['operation'] == dict(kind='node_attempt_adjudicate', node_id=old['node_id'], attempt_id=old['attempt_id'])
    assert set(body) == {'node_id', 'attempt_id', 'verdict', 'adjudicated_at', 'applied_by_node'}
    assert body['node_id'] == old['node_id'] and body['attempt_id'] == old['attempt_id']
    assert body['verdict'] == 'failed_known' and body['applied_by_node'] is False
    at = datetime.fromisoformat(admission['decided_at'])
    assert all(datetime.fromisoformat(value) == at for value in (new['adjudicated_at'], body['adjudicated_at'], effect['effected_at']))
    expected = deepcopy(before['target'])
    for key in ('operator_verdict', 'operator_reason', 'operator_record', 'adjudicated_at'):
        expected['attempts'][0][key] = new[key]
    assert after['target'] == expected, 'unrelated state/report/closure/budget changed'
    assert datetime.fromisoformat(source['valid_from']) <= at < datetime.fromisoformat(source['expires_at'])
    assert datetime.fromisoformat(parent['valid_from']) <= at < datetime.fromisoformat(parent['expires_at'])
    return at


def target_wait(row):
    wait = row['observed']
    assert isinstance(wait, dict) and wait['blockers']
    assert 'tenant_authority_guards' in wait['query'] and 'FOR SHARE' in wait['query']


def effect_wait(row):
    wait = row['observed']
    assert isinstance(wait, dict) and wait['blockers']
    assert 'INSERT INTO administrative_effects' in wait['query']


def desired(row):
    before, during, after, source, parent, caller = foundation(row)
    assert before['caller_local_grant'] == 'active'
    if row['order'] in ('FreshRetired', 'QueuedRetired'):
        assert row['reply'][0] == 403 and row['reply'][1] is None
        assert row['reply'][2]['code'] == 'unauthorized'
        assert caller in row['reply'][2]['message'] and 'retired' in row['reply'][2]['message']
        assert during['retired'] == [caller] and during['caller_local_grant'] == 'revoked'
        assert after['target'] == before['target'] and not after['admissions'] and not after['effects']
        if row['order'] == 'QueuedRetired':
            target_wait(row)
    else:
        assert row['order'] in ('Live', 'EarlierAction')
        applied(row)
        if row['order'] == 'EarlierAction':
            effect_wait(row)
            assert row['writer_finished'] is False and not during['retired']
            assert isinstance(row['writer_wait'], dict) and isinstance(row['writer_wait']['ok'], dict)
            writer = row['writer_wait']['ok']
            assert row['observed']['pid'] in writer['blockers'] and 'tenant_authority_guards' in writer['query']


def unsafe_original(row):
    before, during, after, source, parent, caller = foundation(row)
    assert row['order'] in ('QueuedRetired', 'EarlierAction')
    applied(row)
    assert during['retired'] == [caller] and during['caller_local_grant'] == 'revoked'
    foreign = next(tenant for tenant, _ in before['epochs'] if tenant != source['tenant_id'])
    assert dict(during['epochs'])[foreign] == dict(before['epochs'])[foreign] + 1
    if row['order'] == 'QueuedRetired':
        target_wait(row)
    else:
        effect_wait(row)
        assert row['writer_finished'] is True and row['writer_wait'] == {'ok': None}
    try:
        desired(row)
    except AssertionError:
        return
    raise AssertionError('unsafe adjudication unexpectedly satisfies desired lifetime rule')


def readbacks(text):
    rows = [json.loads(value) for value in re.findall(r'ADMIN_ADJUDICATION_JSON (\{[^\n]*\})', text)]
    assert len(rows) == 4 and {row['order'] for row in rows} == ORDERS
    return rows


def native(path, expected):
    # Same public harness framing as the prior prune reader, with this verb's
    # independently specified payload predicate and structured record prefix.
    data = path.read_bytes()
    text = data.decode()
    summaries = list(re.finditer(r'^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out;', text, re.M))
    assert len(summaries) == 1
    summary = summaries[0]
    starts = list(re.finditer(r'^test (\S+) \.\.\. ', text, re.M))
    observed = {}
    for index, match in enumerate(starts):
        end = starts[index + 1].start() if index + 1 < len(starts) else summary.start()
        statuses = re.findall(r'^(ok|FAILED|ignored)\s*$', text[match.end():end], re.M)
        assert len(statuses) == 1 and match[1] not in observed
        observed[match[1]] = statuses[0]
    assert observed == expected
    failed = sum(value == 'FAILED' for value in expected.values())
    passed = sum(value == 'ok' for value in expected.values())
    assert len(expected) == passed + failed
    assert summary.groups() == ('FAILED' if failed else 'ok', str(passed), str(failed), '0', '0', '0')
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest(), summary=summary.groups(),
                named_results=observed, readbacks=readbacks(text))
