"""Independent bounded prune snapshots and exact native outcomes.

Uses the existing pure foreign-caller foundation reader. Stored inbox fixtures
qualify no node dispatch, provider, journal or billing result.
"""
from copy import deepcopy
from datetime import datetime, timedelta
import hashlib
import json
from pathlib import Path
import re
import runpy
import uuid

ROOT = Path(__file__).resolve().parents[4]
_SHARED = runpy.run_path(str(ROOT / 'docs/tasks/artifacts/peer-collab/duplicate_replay_readbacks.py'))
foundation = _SHARED['foundation']


def instant(value):
    return datetime.fromisoformat(value)


def applied(row):
    before, during, after, source, parent, caller = foundation(row)
    status, receipt, body = row['reply']
    assert status == 200 and receipt
    assert len(after['admissions']) == len(after['effects']) == 1
    admission, effect = after['admissions'][0], after['effects'][0]
    assert admission['record_id'] == effect['record_id'] == receipt
    assert admission['tenant_id'] == effect['tenant_id'] == source['tenant_id']
    assert admission['grant_id'] == source['grant_id']
    assert admission['boundary_id'] == source['boundary_id']
    assert admission['decision'] == 'allowed' and admission['action'] == 'tenant_admin'
    assert admission['actor'] == 'agt_' + str(uuid.uuid5(uuid.NAMESPACE_OID, 'role:' + caller))
    assert effect['outcome'] == {'kind': 'applied'} and effect['submitted_reason'] is None
    assert len(before['target']['inbox']) == 2 and len(after['target']['inbox']) == 1
    removed, = [item for item in before['target']['inbox'] if item['quarantined_at'] is None]
    retained, = [item for item in before['target']['inbox'] if item['quarantined_at'] is not None]
    assert removed['command_id'] != retained['command_id']
    assert retained['quarantine_reason'] == 'retained quarantine evidence'
    assert removed['tenant_id'] == retained['tenant_id'] == source['tenant_id']
    assert removed['node_id'] == retained['node_id']
    assert effect['operation'] == {'kind': 'node_inbox_prune', 'node_id': removed['node_id']}
    decision_at = instant(admission['decided_at'])
    assert decision_at == instant(effect['effected_at'])
    assert set(body) == {'deleted', 'deleted_delivered', 'deleted_expired', 'deleted_revoked',
                         'before', 'after', 'cutoff_at'}
    assert {key: value for key, value in body.items() if key != 'cutoff_at'} == {
        'deleted': 1, 'deleted_delivered': 1, 'deleted_expired': 0,
        'deleted_revoked': 0, 'before': 2, 'after': 1}
    cutoff = instant(body['cutoff_at'])
    assert decision_at - cutoff == timedelta(seconds=60)
    assert instant(removed['acknowledged_at']) <= cutoff
    assert instant(retained['acknowledged_at']) <= cutoff
    expected = deepcopy(before['target'])
    expected['inbox'] = [retained]
    assert after['target'] == expected, 'quarantine/cursor/other stored target fields changed'
    assert instant(source['valid_from']) <= decision_at < instant(source['expires_at'])
    assert instant(parent['valid_from']) <= decision_at < instant(parent['expires_at'])
    return decision_at


def target_wait(row):
    wait = row['observed']
    assert wait['blockers'] and 'tenant_authority_guards' in wait['query']
    assert 'FOR SHARE' in wait['query']


def effect_wait(row):
    wait = row['observed']
    assert wait['blockers'] and 'INSERT INTO administrative_effects' in wait['query']


def desired(row):
    before, during, after, source, parent, caller = foundation(row)
    if row['order'] in ('FreshRetired', 'QueuedRetired'):
        assert row['reply'][0] == 403 and row['reply'][1] is None, 'retired caller applied a fresh prune'
        assert during['retired'] == [caller]
        assert after['target'] == before['target']
        assert not after['admissions'] and not after['effects']
        if row['order'] == 'QueuedRetired':
            target_wait(row)
    else:
        applied(row)
        if row['order'] == 'EarlierAction':
            effect_wait(row)
            assert row['writer_finished'] is False and not during['retired'], 'retirement overtook an admitted prune'
            writer = row['writer_wait']['ok']
            assert row['observed']['pid'] in writer['blockers']
            assert 'tenant_authority_guards' in writer['query']


def unsafe_original(row):
    """Require the exact unsafe state, then the desired rule's refusal."""
    before, during, after, source, parent, caller = foundation(row)
    assert row['order'] in ('QueuedRetired', 'EarlierAction')
    applied(row)
    assert during['retired'] == [caller] and during['caller_local_grant'] == 'revoked'
    if row['order'] == 'QueuedRetired':
        target_wait(row)
    else:
        effect_wait(row)
        assert row['writer_finished'] is True and row['writer_wait'] == {'ok': None}
    try:
        desired(row)
    except AssertionError:
        return
    raise AssertionError('unsafe original unexpectedly satisfies the desired rule')


def readbacks(text):
    rows = [json.loads(value) for value in re.findall(r'ADMIN_PRUNE_JSON (\{[^\n]*\})', text)]
    assert len(rows) == 4
    assert {row['order'] for row in rows} == {'Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'}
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
