"""R0759: retained lifetime checks and synthetic Shared/framing controls."""
from copy import deepcopy
from pathlib import Path
import argparse
import hashlib
import json
import re
import runpy
import uuid
import subprocess
import sys

import adjudication_repair_fixture as fixture_source


ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/repair'
PROOF = OUT / 'controls'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
BASELINE = ROOT / 'target/peer_adjud_r0759/original'
REGISTRY = fixture_source.registry
FIXTURE = fixture_source.MODULE
SOURCE_FILES = tuple(dict.fromkeys((*REGISTRY.SOURCE_FILES,
    'docs/tasks/artifacts/peer-collab/adjudication_repair_fixture.py',
    'docs/tasks/artifacts/peer-collab/adjudication_repair_controls.py',
    'docs/tasks/artifacts/peer-collab/adjudication_readbacks.py',
    'docs/tasks/artifacts/peer-collab/adjudication_shared_readbacks.py',
    'docs/tasks/artifacts/peer-collab/duplicate_replay_readbacks.py')))


def pin(raw):
    return {'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}


def exercise(proof, expected, fixture, baseline):
    for name in ('adjudication_repair_controls.py', 'adjudication_shared_readbacks.py'):
        (proof / name).write_bytes((ART / name).read_bytes())
    lifetime = runpy.run_path(str(ART / 'adjudication_readbacks.py'))
    shared = runpy.run_path(str(ART / 'adjudication_shared_readbacks.py'))
    original = json.loads(baseline)['readbacks']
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
    assert len(expected) == 94 and set(expected.values()) == {'ok'}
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
        path = proof / 'protocol_input.log'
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
    (proof / 'synthetic_native.log').write_text(text)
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
        'baseline_qualified_report': pin(baseline),
        'scope': 'retained original states and synthetic/copy controls only; no repaired native outcome',
    }
    (proof / 'synthetic_shared.json').write_text(json.dumps(rows, indent=2) + '\n')
    return report


def source_inputs():
    return {name: pin((ROOT / name).read_bytes()) for name in SOURCE_FILES}


def prepare(destination=None):
    selected = Path(destination) if destination is not None else PROOF.relative_to(ROOT)
    proof = REGISTRY.output_path(ROOT, selected)
    if proof.exists() or proof.is_symlink():
        raise ValueError('fresh retained-state control directory required')
    proof.mkdir(mode=0o700)
    report = {'returncode': 1, 'qualified': False, 'native_qualification': False,
        'scope': 'Registry/source and retained-state synthetic controls only; no repaired native outcome.'}
    try:
        sources = source_inputs()
        report['source_inputs'] = sources
        baseline_path = REGISTRY.output_path(ROOT, (BASELINE / 'verified.json').relative_to(ROOT))
        if baseline_path.is_symlink() or not baseline_path.is_file() or baseline_path.stat().st_dev != ROOT.stat().st_dev:
            raise ValueError('regular same-volume retained baseline report required')
        baseline = baseline_path.read_bytes()
        report['baseline_qualified_report'] = pin(baseline)
        if destination is None:
            expected_source = json.loads((ROOT / fixture_source.EXPECTED).with_suffix('.receipt.json').read_text())
            fixture = (ROOT / FIXTURE).read_bytes()
            report['fixture_source'] = {'path': FIXTURE, **pin(fixture)}
        else:
            expected_source = fixture_source.expected_only((proof / 'expected.json').relative_to(ROOT))
            revision = REGISTRY.resolve(ROOT, REGISTRY.PROFILES[fixture_source.PROFILE]['unit'])
            fixture = REGISTRY.GitSources(ROOT, revision).read(FIXTURE)
            report['fixture_source'] = {'path': FIXTURE, 'revision': revision, **pin(fixture)}
        report['expected_source'] = expected_source
        expected = REGISTRY.verified(ROOT, expected_source, fixture_source.PROFILE)
        report.update(exercise(proof, expected, fixture.decode(), baseline))
        if source_inputs() != sources or baseline_path.read_bytes() != baseline:
            raise ValueError('control sources or retained-state input changed during controls')
        if destination is None and (ROOT / FIXTURE).read_bytes() != fixture:
            raise ValueError('current fixture changed during controls')
        REGISTRY.verified(ROOT, expected_source, fixture_source.PROFILE)
        report.update(returncode=0, qualified=True)
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        report.update(returncode=1, qualified=False, error=str(error))
        raise
    finally:
        with (proof / 'verified.json').open('x') as stream:
            json.dump(report, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return report


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--retained-controls', metavar='target/FRESH/controls')
    args = parser.parse_args(arguments)
    try:
        print(json.dumps(prepare(args.retained_controls), sort_keys=True))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'adjudication controls refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
