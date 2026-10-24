"""Independent R0758 native names, exact HTTP states and signed-year clocks."""
import calendar
from datetime import datetime, timezone
import json
import re
import uuid

CASES = ['negative', 'zero', 'normal', 'supported_large', 'duration_overflow',
         'date_overflow', 'store_unsupported', 'supported_bc']
AGES = [-1, 0, 60, 86400, 2**63 - 1, (2**63 - 1) // 1000, 315360000000, 100000000000]
FLOOR_SECONDS = -210866803200
RANGE_MESSAGE = 'min_age_seconds exceeds the supported retention window'


def epoch_microseconds(value):
    """Proleptic Gregorian arithmetic; no Python datetime range limit for BC."""
    match = re.fullmatch(r'([+-]?\d{4,})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.(\d{1,6}))?(Z|[+-]\d{2}:\d{2})', value)
    assert match, value
    year, month, day, hour, minute, second = map(int, match.groups()[:6])
    lengths = [31, 29 if calendar.isleap(year) else 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    assert 1 <= month <= 12 and 1 <= day <= lengths[month - 1]
    assert 0 <= hour < 24 and 0 <= minute < 60 and 0 <= second < 60
    def before_year(number):
        prior = number - 1
        return 365 * prior + prior // 4 - prior // 100 + prior // 400
    days = before_year(year) - before_year(1970) + sum(lengths[:month - 1]) + day - 1
    seconds = days * 86400 + hour * 3600 + minute * 60 + second
    offset = match[8]
    if offset != 'Z':
        hours, minutes = map(int, offset[1:].split(':'))
        assert hours < 24 and minutes < 60
        seconds -= (hours * 3600 + minutes * 60) * (1 if offset[0] == '+' else -1)
    return seconds * 1000000 + int((match[7] or '').ljust(6, '0'))


def calendar_controls():
    checked = 0
    for year in (1, 4, 100, 400, 1000, 1600, 1700, 1900, 1970, 2000, 2026, 9999):
        for month, day in ((1, 1), (2, 28), (3, 1), (12, 31)):
            value = datetime(year, month, day, 3, 4, 5, 123456, timezone.utc)
            delta = value - datetime(1970, 1, 1, tzinfo=timezone.utc)
            expected = (delta.days * 86400 + delta.seconds) * 1000000 + delta.microseconds
            assert epoch_microseconds(value.isoformat()) == expected
            checked += 1
    assert epoch_microseconds('-4713-11-24T00:00:00+00:00') == FLOOR_SECONDS * 1000000
    assert epoch_microseconds('2000-03-01T03:04:05.123456+02:30') == epoch_microseconds('2000-03-01T00:34:05.123456Z')
    return checked


def additions(before, after):
    old = {row['record_id']: row for row in before}
    current = {row['record_id']: row for row in after}
    assert len(old) == len(before) and len(current) == len(after)
    assert all(current.get(key) == value for key, value in old.items())
    return [value for key, value in current.items() if key not in old]


def admitted(row, before, after, reply):
    assert reply['kind'] == 'http' and reply['receipt']
    assert json.loads(reply['text']) == reply['body']
    record, = additions(before['admissions'], after['admissions'])
    assert record['record_id'] == reply['receipt']
    assert record['tenant_id'] == record['target_tenant'] == row['request']['tenant_id']
    assert record['decision'] == 'allowed' and record['action'] == 'tenant_admin'
    assert record['actor'] == 'agt_' + str(uuid.uuid5(uuid.NAMESPACE_OID, 'human:' + row['principal']))
    grant, = [g for g in before['grants'] if g['grant_id'] == record['grant_id']]
    parent, = [b for b in before['boundaries'] if b['boundary_id'] == record['boundary_id']]
    assert grant['subject_kind'] == 'human' and grant['subject_id'] == row['principal']
    assert grant['boundary_id'] == parent['boundary_id']
    at = epoch_microseconds(record['decided_at'])
    for source in (grant, parent):
        assert source['status'] == 'active'
        assert epoch_microseconds(source['valid_from']) <= at < epoch_microseconds(source['expires_at'])
    return record, at


def applied(row, before, after, reply, age, deleted):
    record, at = admitted(row, before, after, reply)
    assert reply['status'] == 200
    effect, = additions(before['effects'], after['effects'])
    assert effect['record_id'] == record['record_id'] and effect['tenant_id'] == record['tenant_id']
    assert effect['submitted_reason'] is None
    assert effect['operation'] == {'kind': 'node_inbox_prune', 'node_id': row['request']['node_id']}
    assert epoch_microseconds(effect['effected_at']) == at
    assert effect['outcome']['kind'] == ('applied' if deleted else 'no_op')
    body = reply['body']
    assert set(body) == {'deleted', 'deleted_delivered', 'deleted_expired', 'deleted_revoked', 'before', 'after', 'cutoff_at'}
    assert {key: value for key, value in body.items() if key != 'cutoff_at'} == dict(
        deleted=deleted, deleted_delivered=deleted, deleted_expired=0, deleted_revoked=0,
        before=len(before['inbox']), after=len(after['inbox']))
    cutoff = epoch_microseconds(body['cutoff_at'])
    assert cutoff >= FLOOR_SECONDS * 1000000 and at - cutoff == age * 1000000
    for item in before['inbox']:
        if item['quarantined_at'] is None:
            assert (epoch_microseconds(item['acknowledged_at']) <= cutoff) == bool(deleted)


def state(row):
    case = row['case']
    assert case in CASES
    age = AGES[CASES.index(case)]
    assert row['request']['min_age_seconds'] == age
    assert row['duration_max_seconds'] == (2**63 - 1) // 1000
    assert row['duration_supported'] == (case != 'duration_overflow')
    assert row['date_supported'] == (case not in ('duration_overflow', 'date_overflow'))
    assert (row['probe_cutoff'] is not None) == row['date_supported']
    backend = row['backend']
    assert 160000 <= int(backend['version_num']) < 170000
    assert backend['finite_floor'] == '4714-11-24 BC'
    assert int(backend['finite_floor_epoch'].split('.')[0]) == FLOOR_SECONDS
    if case == 'store_unsupported':
        assert epoch_microseconds(row['probe_cutoff']) < FLOOR_SECONDS * 1000000
    if case == 'supported_bc':
        assert row['probe_cutoff'].startswith('-') and row['reply']['body']['cutoff_at'].startswith('-')
    before, after, recovered = (row[key] for key in ('before', 'after', 'recovered'))
    assert not before['admissions'] and not before['effects']
    assert len(before['tenant']) == len(before['nodes']) == len(before['enrollments']) == 1
    assert before['tenant'][0]['tenant_id'] == row['request']['tenant_id']
    assert before['nodes'][0]['node_id'] == row['request']['node_id']
    assert before['enrollments'][0]['principal_id'] == row['principal']
    assert len(before['inbox']) == 2
    retained, = [item for item in before['inbox'] if item['quarantined_at'] is not None]
    removable, = [item for item in before['inbox'] if item['quarantined_at'] is None]
    assert retained['command_id'] == 'cmd_window_quarantine' and removable['command_id'] == 'cmd_window_removable'
    assert retained['quarantine_reason'] == 'retained quarantine evidence'
    for item in before['inbox']:
        assert item['tenant_id'] == row['request']['tenant_id'] and item['node_id'] == row['request']['node_id']
        assert item['authz_ref'] is None and item['offered_at'] is None and item['acknowledged_at'] is not None
    removed = case in ('zero', 'normal')
    assert after['inbox'] == ([retained] if removed else before['inbox'])
    assert recovered['inbox'] == [retained]
    for key in before:
        if key not in ('inbox', 'admissions', 'effects'):
            assert before[key] == after[key] == recovered[key], key
    if case in ('negative', 'duration_overflow', 'date_overflow', 'store_unsupported'):
        admitted(row, before, after, row['reply'])
        assert row['reply']['status'] == 400
        assert row['reply']['body'] == {'code': 'invalid_command', 'message':
            'min_age_seconds must be >= 0' if case == 'negative' else RANGE_MESSAGE}
        assert not additions(before['effects'], after['effects'])
    else:
        applied(row, before, after, row['reply'], age, int(removed))
    applied(row, after, recovered, row['recovery'], 60, int(not removed))


def codec(row):
    assert row['floor_epoch'] == FLOOR_SECONDS
    assert epoch_microseconds(row['floor']) == FLOOR_SECONDS * 1000000
    assert row['floor'] == row['bound']
    assert row['below_error_code'] == '22008' and 'timestamp out of range' in row['below_error_message']
    assert row['healthy_query'] == 1


def native(raw, expected):
    text = raw.decode()
    summaries = list(re.finditer(r'^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out;', text, re.M))
    assert len(summaries) == 1
    summary, = summaries
    starts = list(re.finditer(r'^test (\S+) \.\.\. ', text, re.M))
    actual = {}
    for index, match in enumerate(starts):
        end = starts[index + 1].start() if index + 1 < len(starts) else summary.start()
        verdicts = re.findall(r'^(ok|FAILED|ignored)(?:,.*)?\s*$', text[match.end():end], re.M)
        assert len(verdicts) == 1 and match[1] not in actual, (match[1], verdicts)
        actual[match[1]] = verdicts[0]
    assert actual == expected, 'exact native membership/verdicts required'
    counts = [sum(value == result for value in expected.values()) for result in ('ok', 'FAILED', 'ignored')]
    assert summary.groups() == ('FAILED' if counts[1] else 'ok', *map(str, counts), '0', '0')
    assert not re.search(r'^warning(?:\[|:)', text, re.M)
    return dict(summary=list(summary.groups()), named_results=actual)


def windows(raw):
    text = raw.decode()
    rows = [json.loads(value) for value in re.findall(r'PRUNE_WINDOW_JSON (\{[^\n]*\})', text)]
    assert [row['case'] for row in rows] == CASES
    for row in rows:
        state(row)
        segment = text.split('PRUNE_WINDOW_BEGIN ' + row['case'], 1)[1].split('PRUNE_WINDOW_JSON ', 1)[0]
        assert 'panicked at' not in segment and 'control api: database error:' not in segment
    codecs = [json.loads(value) for value in re.findall(r'PRUNE_WINDOW_CODEC_JSON (\{[^\n]*\})', text)]
    assert len(codecs) == 1
    codec(codecs[0])
    return rows, codecs[0]
