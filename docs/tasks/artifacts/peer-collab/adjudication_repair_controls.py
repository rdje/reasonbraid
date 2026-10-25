"""R0759: retained lifetime checks and synthetic Shared/framing controls."""
from copy import deepcopy
from pathlib import Path
import hashlib
import json
import re
import runpy
import uuid


ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/repair'
PROOF = OUT / 'controls'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
BASELINE = ROOT / 'target/peer_adjud_r0759/original'


def pin(raw):
    return {'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}


def main():
    assert not PROOF.exists()
    PROOF.mkdir(mode=0o700)
    for name in ('adjudication_repair_controls.py', 'adjudication_shared_readbacks.py'):
        (PROOF / name).write_bytes((ART / name).read_bytes())
    lifetime = runpy.run_path(str(ART / 'adjudication_readbacks.py'))
    shared = runpy.run_path(str(ART / 'adjudication_shared_readbacks.py'))
    original = json.loads((BASELINE / 'verified.json').read_text())['readbacks']
    for row in original:
        predicate = lifetime['desired'] if row['order'] in ('Live', 'FreshRetired') else lifetime['unsafe_original']
        predicate(row)
    live = next(row for row in original if row['order'] == 'Live')
    before, during, after, source, parent, caller = lifetime['foundation'](live)
    tenant = source['tenant_id']
    foreign, = [key for key, _ in before['epochs'] if key != tenant]
    seed = {
        'case': 'ForeignCaller', 'principal': caller, 'tenant': tenant,
        'caller_role_tenant': foreign, 'holder_tenant': foreign,
        'holder_pid': 12345, 'holder_present': True,
        'reply': live['reply'], 'record': after['admissions'][0],
        'source': source, 'parent': parent, 'effect': after['effects'][0],
        'before': before['target'], 'after': after['target'],
        'epochs_before': before['epochs'], 'epochs_after': after['epochs'],
    }
    rows = [deepcopy(seed)]
    same = deepcopy(seed)
    same.update(case='SameRoleTarget', caller_role_tenant=tenant, holder_tenant=tenant)
    rows.append(same)
    human = deepcopy(seed)
    principal = source['issuer']
    human.update(case='HumanTarget', principal=principal, caller_role_tenant=None, holder_tenant=tenant)
    human['source'].update(subject_kind='human', subject_id=principal)
    human['record']['actor'] = 'agt_' + str(uuid.uuid5(uuid.NAMESPACE_OID, 'human:' + principal))
    rows.append(human)
    for row in rows:
        shared['desired'](row)
    faults = shared['falsify'](rows)
    expected = json.loads((ART / 'adjudication_repaired_expected_results.json').read_text())
    assert len(expected) == 94 and set(expected.values()) == {'ok'}
    fixture = (ROOT / 'crates/reasonbraid-server/tests/support/admin_adjudication_retirement.rs').read_text()
    lifetime_names = dict(re.findall(r'async fn (case_7_\w+)\(\) \{\s*run\(Order::(\w+)\)\.await;', fixture))
    shared_names = dict(re.findall(r'async fn (\w+)\(\) \{\s*compatible_shared\(SharedCase::(\w+)\)\.await;', fixture))
    assert len(lifetime_names) == 4 and set(lifetime_names.values()) == lifetime['ORDERS']
    assert len(shared_names) == 3 and set(shared_names.values()) == shared['CASES']
    assert {'admin_adjudication_retirement::' + name for name in (*lifetime_names, *shared_names)}.issubset(expected)
    observed_lifetime = {row['order']: row for row in original}
    observed_shared = {row['case']: row for row in rows}
    segments = []
    used_lifetime, used_shared = [], []
    for name in sorted(expected):
        segment = 'test ' + name + ' ... '
        local = name.removeprefix('admin_adjudication_retirement::')
        if local in lifetime_names:
            order = lifetime_names[local]
            segment += 'ADMIN_ADJUDICATION_JSON ' + json.dumps(observed_lifetime[order]) + '\n'
            used_lifetime.append(order)
        elif local in shared_names:
            case = shared_names[local]
            segment += 'ADMIN_ADJUDICATION_SHARED_JSON ' + json.dumps(observed_shared[case]) + '\n'
            used_shared.append(case)
        segments.append(segment + 'ok\n')
    assert set(used_lifetime) == lifetime['ORDERS'] and set(used_shared) == shared['CASES']
    summary = 'test result: ok. 94 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n'
    text = ''.join(segments) + summary

    def protocol(value):
        path = PROOF / 'protocol_input.log'
        path.write_text(value)
        parsed = lifetime['native'](path, expected)
        parsed_shared = shared['readbacks'](value)
        for row in parsed_shared:
            shared['desired'](row)
        return parsed

    parsed = protocol(text)
    unprefixed = ''.join('ADMIN_ADJUDICATION_SHARED_JSON ' + json.dumps(row) + '\n' for row in rows)
    assert shared['readbacks'](unprefixed) == rows
    # A framing pass is deliberately not a lifetime pass: the retained original
    # queued/earlier rows must still fail the desired lifetime predicate.
    semantic_refusals = []
    for row in parsed['readbacks']:
        try:
            lifetime['desired'](row)
        except AssertionError:
            semantic_refusals.append(row['order'])
    assert set(semantic_refusals) == {'QueuedRetired', 'EarlierAction'}
    (PROOF / 'synthetic_native.log').write_text(text)
    protocol_faults = []
    for label in ('missing_name', 'duplicate_name', 'extra_name', 'changed_status',
                  'wrong_summary', 'missing_lifetime', 'duplicate_lifetime',
                  'missing_shared', 'duplicate_shared', 'malformed_shared'):
        value = text
        if label == 'missing_name': value = ''.join(segments[1:]) + summary
        elif label == 'duplicate_name': value = segments[0] + text
        elif label == 'extra_name': value = ''.join(segments) + 'test synthetic_extra ... ok\n' + summary
        elif label == 'changed_status': value = text.replace('ok\n', 'FAILED\n', 1)
        elif label == 'wrong_summary': value = text.replace('94 passed;', '93 passed;', 1)
        elif label == 'missing_lifetime':
            line = next(line for line in text.splitlines(True) if 'ADMIN_ADJUDICATION_JSON ' in line)
            value = value.replace(line, line.split('ADMIN_ADJUDICATION_JSON ')[0] + '\n', 1)
        elif label == 'duplicate_lifetime':
            value = text + 'ADMIN_ADJUDICATION_JSON ' + json.dumps(original[0]) + '\n'
        elif label == 'missing_shared':
            line = next(line for line in text.splitlines(True) if 'ADMIN_ADJUDICATION_SHARED_JSON ' in line)
            value = value.replace(line, line.split('ADMIN_ADJUDICATION_SHARED_JSON ')[0] + '\n', 1)
        elif label == 'duplicate_shared': value = text + unprefixed.splitlines(True)[0]
        else:
            line = next(line for line in text.splitlines(True) if 'ADMIN_ADJUDICATION_SHARED_JSON ' in line)
            value = value.replace(line, line.split('ADMIN_ADJUDICATION_SHARED_JSON ')[0] + 'ADMIN_ADJUDICATION_SHARED_JSON {broken}\n', 1)
        try:
            protocol(value)
        except (AssertionError, json.JSONDecodeError):
            protocol_faults.append(label)
        else:
            raise AssertionError('copied framing fault accepted: ' + label)
    report = {
        'returncode': 0, 'retained_original_rows': len(original), 'synthetic_shared_positives': len(rows),
        'shared_state_faults': faults, 'protocol_faults': protocol_faults,
        'framing_positive_names': len(parsed['named_results']),
        'framing_alone_refuses_desired_lifetime': semantic_refusals,
        'baseline_qualified_report': pin((BASELINE / 'verified.json').read_bytes()),
        'scope': 'retained original states and synthetic/copy controls only; no repaired native outcome',
    }
    (PROOF / 'synthetic_shared.json').write_text(json.dumps(rows, indent=2) + '\n')
    (PROOF / 'verified.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
