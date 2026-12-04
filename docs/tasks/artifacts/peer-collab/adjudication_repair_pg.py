"""R0759: sealed focused PostgreSQL gate and independent evidence join."""
from datetime import datetime, timezone
from pathlib import Path
import argparse
import ast
import errno
import json
import os
import re
import runpy
import socket
import subprocess
import sys
import time
import hashlib
import tempfile

import adjudication_archive_source as archive_source
import adjudication_repair_fixture as fixture_source


ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/repair'
BASELINE = ROOT / 'target/peer_adjud_r0759/original'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
BASE = 'aa553522c2413e92e2b1c84ea571fd132e52d2c9'
MODULE = 'crates/reasonbraid-server/tests/support/admin_adjudication_retirement.rs'
COLLECTOR = 'docs/tasks/artifacts/peer-collab/adjudication_baseline.py'
WORKER = 'docs/tasks/artifacts/peer-collab/adjudication_repair_pg.py'
COLLECTOR_UNIT = 'REASONBRAID-DOC-0305'
COLLECTOR_NAMES = {'pin', 'save', 'verify', 'run'}
BASELINE_REVIEW_UNIT = 'REASONBRAID-POLICY-0093'
BASELINE_REVIEW_REVISION = '39de57233f8a5f7599f6787633a52003b52cc6e0'
BASELINE_COLLECTOR_NAMES = COLLECTOR_NAMES | {'archive_path', 'verify_inputs'}
LEGACY_ARCHIVE_GUARD = "    assert pin((ROOT / ARCHIVE).read_bytes()) == {k: bank['archive'][k] for k in ('bytes', 'sha256')}"
REGISTRY = fixture_source.registry


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())

def save(name, value):
    (OUT / name).write_text(json.dumps(value, indent=2) + '\n')

def verify(bank):
    for field in ('inputs', 'historical_producers', 'producers'):
        for name, expected in bank[field].items():
            assert pin((ROOT / name).read_bytes()) == expected, name

def archive_path(bank):
    return archive_source.archive_path(ROOT, bank['archive'])


def registry_custody(bank):
    expected = REGISTRY.verified(ROOT, bank.get('expected_source'), fixture_source.PROFILE)
    if bank.get('expected_suites') != [{'suite': 'administrative_effects', 'named_results': expected}]:
        raise ValueError('exact source-derived adjudication suite required')
    return expected


def check_custody(bank):
    archive = archive_path(bank)
    registry_custody(bank)
    return archive


def run():
    bank = json.loads((OUT / 'baseline_inputs.json').read_text())
    verify(bank)
    check_custody(bank)
    before = set(json.loads((OUT / 'before_runs.json').read_text()))
    assert before == {path.name for path in (ROOT / 'target/pg-tests').glob('run-*')}
    assert not (OUT / 'result.json').exists() and not (OUT / 'pg.log').exists()
    environment = dict(os.environ, **bank['environment'])
    environment.pop('CARGO_BUILD_TARGET', None)
    command = ['bash', 'scripts/run_pg_tests.sh', 'administrative_effects']
    streams, cohort, receipts = {}, {}, []
    cluster, error = None, None
    with (OUT / 'pg.log').open('wb') as output:
        child = subprocess.Popen(command, cwd=ROOT, env=environment, stdout=output, stderr=subprocess.STDOUT, start_new_session=True)
        save('started.json', dict(driver_pid=os.getpid(), runner_pid=child.pid, command=command,
                                 environment=bank['environment'], bank=pin((OUT / 'baseline_inputs.json').read_bytes()),
                                 started_at=datetime.now(timezone.utc).isoformat()))
        sample_at = 0
        try:
            while True:
                candidates = [path for path in (ROOT / 'target/pg-tests').glob('run-*') if path.name not in before]
                assert len(candidates) <= 1
                if candidates:
                    if cluster is None: cluster = candidates[0]
                    assert cluster == candidates[0]
                if cluster:
                    try: receipt = json.loads((cluster / 'runner.json').read_text())
                    except FileNotFoundError: receipt = None
                    if receipt is not None and (not receipts or receipts[-1]['receipt'] != receipt):
                        receipts.append(dict(observed_at=datetime.now(timezone.utc).isoformat(), receipt=receipt))
                        save('receipt_history.json', receipts)
                    for path in cluster.glob('command-*.log'):
                        if path.name not in streams:
                            try: streams[path.name] = path.open('rb')
                            except FileNotFoundError: pass
                if time.monotonic() >= sample_at:
                    rows = [line.split(None, 10) for line in subprocess.check_output(
                        ['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='], text=True).splitlines()]
                    assert any(int(row[0]) == os.getpid() for row in rows)
                    ids = {os.getpid(), child.pid}
                    if receipts: ids.update(receipts[-1]['receipt'].get(k) for k in ('postgres_pid', 'command_pid'))
                    ids.discard(None)
                    while True:
                        expanded = ids | {int(row[0]) for row in rows if int(row[1]) in ids}
                        if expanded == ids: break
                        ids = expanded
                    for row in rows:
                        if int(row[0]) in ids: cohort[f'{row[0]}:{" ".join(row[3:8])}'] = row
                    save('native_cohort.json', cohort)
                    sample_at = time.monotonic() + 5
                if child.poll() is not None: break
                time.sleep(0.05)
        except BaseException as caught:
            error = repr(caught)
        finally:
            code = child.wait()
            captures = {}
            for name, stream in streams.items():
                try:
                    raw = stream.read(); (OUT / name).write_bytes(raw); captures[name] = pin(raw)
                finally: stream.close()
            save('result.json', dict(public_returncode=code, diagnostic_error=error,
                 cluster=cluster.relative_to(ROOT).as_posix() if cluster else None,
                 raw_commands=captures, outer=pin((OUT / 'pg.log').read_bytes()),
                 finished_at=datetime.now(timezone.utc).isoformat()))
    verify(bank)
    print(json.dumps(dict(public_returncode=code, diagnostic_error=error, captured=len(streams))))
    raise SystemExit(code if code else (1 if error else 0))


def read(name):
    return json.loads((OUT / name).read_text())


def collector_contract(original, reviewed_baseline, current, worker):
    def functions(source, names):
        return {node.name: ast.get_source_segment(source, node) for node in ast.parse(source).body
                if isinstance(node, ast.FunctionDef) and node.name in names}
    expected = functions(original, COLLECTOR_NAMES)
    if set(expected) != COLLECTOR_NAMES or expected['run'].count(LEGACY_ARCHIVE_GUARD) != 1:
        raise ValueError('exact original four-function collector and one archive guard required')
    baseline = functions(reviewed_baseline, BASELINE_COLLECTOR_NAMES)
    baseline_run = expected['run'].replace(LEGACY_ARCHIVE_GUARD, '    archive_path(bank)')
    if (set(baseline) != BASELINE_COLLECTOR_NAMES or baseline['run'] != baseline_run
            or any(baseline[name] != expected[name] for name in ('pin', 'save'))):
        raise ValueError('reviewed baseline collector does not preserve the original operations')
    repair = dict(expected, run=expected['run'].replace(LEGACY_ARCHIVE_GUARD, '    check_custody(bank)'))
    if functions(current, BASELINE_COLLECTOR_NAMES) != baseline:
        raise ValueError('baseline collector changed beyond the reviewed archive and predecessor guards')
    if functions(worker, COLLECTOR_NAMES) != repair:
        raise ValueError('repair collector changed beyond the declared input-custody guard')
    return {'functions': sorted(COLLECTOR_NAMES), 'archive_guard_replacements': 1,
            'repair_guard': 'archive and source-derived expected-registry custody',
            'scope': 'Exact copied repair collector and reviewed baseline guards. Source check only.'}


def verify_collectors(root):
    driver = archive_source.recipe.driver
    revision = driver.resolve(root, COLLECTOR_UNIT)
    original = driver.GitSources(root, revision).read(COLLECTOR)
    baseline_revision = driver.resolve(root, BASELINE_REVIEW_UNIT, history=BASELINE_REVIEW_REVISION)
    baseline = driver.GitSources(root, baseline_revision).read(COLLECTOR)
    result = collector_contract(original.decode(), baseline.decode(), (root / COLLECTOR).read_text(),
                                (root / WORKER).read_text())
    result['original'] = {'unit': COLLECTOR_UNIT, 'revision': revision, 'path': COLLECTOR, **pin(original)}
    result['reviewed_baseline'] = {'unit': BASELINE_REVIEW_UNIT, 'revision': baseline_revision,
                                   'path': COLLECTOR, **pin(baseline)}
    return result


def worker_source_inputs(root):
    names = (*archive_source.SOURCE_FILES, *REGISTRY.SOURCE_FILES,
             'docs/tasks/artifacts/peer-collab/adjudication_repair_fixture.py', COLLECTOR, WORKER)
    return {name: pin((root / name).read_bytes()) for name in dict.fromkeys(names)}


def verify_archive_capture(original, regeneration):
    assert original['archive_source_inputs'] == regeneration['producer_inputs'] == archive_source.producer_inputs(ROOT)
    archive_path(original)
    assert archive_source.materialize(ROOT, Path(original['archive']['path']), regeneration) == original['archive']


def source_only(destination):
    output = archive_source.output_path(ROOT, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh repair worker source receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='adjudication-worker-'))
    receipt = {'qualified': False, 'native_qualification': False, 'work': work.relative_to(ROOT).as_posix(),
        'scope': 'Archive/registry source custody and copied collector bridge only; no PostgreSQL launch, full seal or runtime qualification.'}
    try:
        sources = worker_source_inputs(ROOT)
        receipt['source_inputs'] = sources
        receipt['archive_source'] = archive_source.prepare(ROOT, (work / 'archive.json').relative_to(ROOT))
        assert receipt['archive_source']['qualified']
        verify_archive_capture({'archive': receipt['archive_source']['archive'],
            'archive_source_inputs': receipt['archive_source']['producer_inputs']}, receipt['archive_source'])
        receipt['expected_source'] = fixture_source.expected_only((work / 'expected.json').relative_to(ROOT))
        expected = REGISTRY.verified(ROOT, receipt['expected_source'], fixture_source.PROFILE)
        custody = {'archive': receipt['archive_source']['archive'], 'expected_source': receipt['expected_source'],
            'expected_suites': [{'suite': 'administrative_effects', 'named_results': expected}]}
        check_custody(custody)
        receipt['expected_names'] = len(expected)
        receipt['collector_contract'] = verify_collectors(ROOT)
        if worker_source_inputs(ROOT) != sources:
            raise ValueError('repair worker source inputs changed during preparation')
        receipt['qualified'] = True
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError, SyntaxError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def verify_registry_preparation(generation, controls):
    expected_source = generation['expected_source']
    expected = REGISTRY.verified(ROOT, expected_source, fixture_source.PROFILE)
    assert type(generation['returncode']) is int and generation['returncode'] == 0
    assert type(controls['returncode']) is int and controls['returncode'] == 0
    assert controls['qualified'] is True and controls['native_qualification'] is False
    assert controls['expected_source'] == expected_source
    control_sources = runpy.run_path(str(ART / 'adjudication_repair_controls.py'))['source_inputs']()
    assert controls['source_inputs'] == control_sources
    assert controls['fixture_source'] == {'path': MODULE, **pin((ROOT / MODULE).read_bytes())}
    assert controls['baseline_qualified_report'] == pin((BASELINE / 'verified.json').read_bytes())
    return expected_source, expected, control_sources


def seal():
    assert subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip() == BASE
    assert not (OUT / 'baseline_inputs.json').exists()
    collector = verify_collectors(ROOT)
    original = read('original_inputs.json')
    regeneration = read('archive_source_regeneration.json')
    verify_archive_capture(original, regeneration)
    source = read('source_checks/verified.json')
    controls = read('controls/verified.json')
    assert source['returncode'] == controls['returncode'] == 0
    expected_source, expected, control_sources = verify_registry_preparation(read('fixture_generation.json'), controls)
    check = runpy.run_path(str(ART / 'adjudication_repair_source.py'))['check']
    paths = source['changed_original_inputs']
    before = {name: (OUT / 'original_tree' / name).read_bytes() for name in paths}
    after = {name: (ROOT / name).read_bytes() for name in (*paths, MODULE)}
    check(before, after, (OUT / 'original_four_cases.rs').read_bytes(),
          (OUT / 'source_checks/expected_fixture.rs').read_bytes())
    inputs = {name: pin((ROOT / name).read_bytes()) for name in original['inputs']}
    assert {name for name in inputs if inputs[name] != original['inputs'][name]} == set(paths)
    inputs[MODULE] = pin((ROOT / MODULE).read_bytes())
    inherited = json.loads((BASELINE / 'baseline_inputs.json').read_text())['producers']
    producers = dict(inherited)
    names = ['adjudication_repair_prepare.py', 'adjudication_repair_fixture.py',
             'adjudication_repair_source.py', 'adjudication_shared_readbacks.py',
             'adjudication_repair_controls.py', 'adjudication_repair_pg.py']
    extra = [ART / name for name in names]
    extra += [OUT / name for name in (
        'original_inputs.json', 'prepared_original.json', 'prepare_producer.py', 'archive_source_regeneration.json',
        'baseline_replay_operations.json', 'original_four_cases.rs',
        'fixture_producer.py', 'fixture_unformatted.rs', 'fixture_generation.json',
        'source_checks/producer.py', 'source_checks/expected_fixture.rs', 'source_checks/verified.json',
        'controls/adjudication_repair_controls.py', 'controls/adjudication_shared_readbacks.py',
        'controls/synthetic_shared.json', 'controls/synthetic_native.log', 'controls/verified.json',
    )]
    extra += [BASELINE / name for name in (
        'baseline_inputs.json', 'verified.json', 'final_verified.json', 'native_closed.json',
        'tool_result.json', 'result.json', 'command-1.log', 'pg.log',
    )]
    extra += [ROOT / name for name in archive_source.SOURCE_FILES]
    extra += [ROOT / name for name in (*REGISTRY.SOURCE_FILES, *control_sources)]
    extra += [REGISTRY.checked_output(ROOT, expected_source['result']), ROOT / expected_source['receipt']]
    for name, recorded in inherited.items():
        assert pin((ROOT / name).read_bytes()) == recorded, name
    for path in extra:
        producers[path.relative_to(ROOT).as_posix()] = pin(path.read_bytes())
    bank = {'base': BASE, 'inputs': inputs, 'historical_producers': original['historical_producers'],
            'producers': producers, 'archive': original['archive'],
            'expected_source': expected_source,
            'environment': {'RB_DEMO': '0', 'CARGO_BUILD_JOBS': '1'},
            'expected_suites': [{'suite': 'administrative_effects', 'named_results': expected}],
            'collector_functions': collector['functions'], 'collector_contract': collector,
            'scope': 'repaired focused PG candidate; native result required, Rust gates separately pending'}
    verify(bank)
    check_custody(bank)
    save('baseline_inputs.json', bank)
    save('before_runs.json', sorted(path.name for path in (ROOT / 'target/pg-tests').glob('run-*')))
    print(json.dumps({'returncode': 0, 'inputs': len(inputs), 'historical': len(bank['historical_producers']),
                      'producers': len(producers), 'expected_names': len(expected),
                      'bank': pin((OUT / 'baseline_inputs.json').read_bytes())}))


def qualify():
    required = ('result.json', 'pg_tool_result.json', 'command-1.log')
    if any(not (OUT / name).is_file() for name in required):
        print('adjudication repair: pending actual consumed PG result')
        return 2
    bank = read('baseline_inputs.json')
    verify(bank)
    check_custody(bank)
    started, result, tool = read('started.json'), read('result.json'), read('pg_tool_result.json')
    assert started['bank'] == pin((OUT / 'baseline_inputs.json').read_bytes())
    assert started['environment'] == bank['environment']
    assert started['command'] == ['bash', 'scripts/run_pg_tests.sh', 'administrative_effects']
    raw, outer = ((OUT / name).read_bytes() for name in ('command-1.log', 'pg.log'))

    def complete(actual, consumed):
        assert actual['public_returncode'] == consumed['exit_code'] == 0
        assert consumed['consumed'] is True and actual['diagnostic_error'] is None
        assert actual['raw_commands']['command-1.log'] == pin(raw)
        assert actual['outer'] == pin(outer) and outer.count(raw) == 1
        assert not re.search(rb'^warning(?:\[|:)', raw, re.M)

    complete(result, tool)
    lifetime = runpy.run_path(str(ART / 'adjudication_readbacks.py'))
    shared = runpy.run_path(str(ART / 'adjudication_shared_readbacks.py'))
    parsed = lifetime['native'](OUT / 'command-1.log', bank['expected_suites'][0]['named_results'])
    for row in parsed['readbacks']:
        lifetime['desired'](row)
    original = json.loads((BASELINE / 'verified.json').read_text())['readbacks']
    for row in original:
        (lifetime['desired'] if row['order'] in ('Live', 'FreshRetired') else lifetime['unsafe_original'])(row)
    observations = shared['readbacks'](raw.decode())
    for row in observations:
        shared['desired'](row)
    state_faults = shared['falsify'](observations)
    completion_faults = []
    for label in ('public_exit', 'tool_exit', 'unconsumed', 'observer_error', 'raw_pin', 'outer_pin'):
        actual, consumed = json.loads(json.dumps(result)), dict(tool)
        if label == 'public_exit': actual['public_returncode'] = 101
        elif label == 'tool_exit': consumed['exit_code'] = 101
        elif label == 'unconsumed': consumed['consumed'] = False
        elif label == 'observer_error': actual['diagnostic_error'] = 'incomplete'
        elif label == 'raw_pin': actual['raw_commands']['command-1.log']['sha256'] = '0' * 64
        else: actual['outer']['sha256'] = '0' * 64
        try:
            complete(actual, consumed)
        except AssertionError:
            completion_faults.append(label)
        else:
            raise AssertionError('copied completion fault accepted: ' + label)
    save('pg_verified.json', {'returncode': 0, 'raw': pin(raw), 'outer': pin(outer),
         'named_results': parsed['named_results'], 'summary': parsed['summary'],
         'lifetime_readbacks': parsed['readbacks'], 'shared_readbacks': observations,
         'shared_state_faults': state_faults, 'completion_faults': completion_faults,
         'scope': 'actual focused repaired PG only; strict/library/fmt/adjacent/reference separately required'})
    print(json.dumps({'returncode': 0, 'names': len(parsed['named_results']),
                      'lifetime_rows': len(parsed['readbacks']), 'shared_rows': len(observations),
                      'shared_faults': len(state_faults), 'completion_faults': completion_faults}))
    return 0


def close():
    assert read('pg_verified.json')['returncode'] == 0
    tool = read('qualification_tool_result.json')
    assert tool['exit_code'] == 0 and tool['consumed'] is True
    bank = read('baseline_inputs.json')
    verify(bank)
    check_custody(bank)
    result = read('result.json')
    running = [item['receipt'] for item in read('receipt_history.json')
               if item['receipt'].get('state') == 'running']
    assert running
    receipt = running[-1]
    assert receipt['workspace'] == result['cluster']
    cohort = read('native_cohort.json')
    raw = subprocess.check_output(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='], text=True)
    (OUT / 'closure_ps.txt').write_text(raw)
    rows = [line.split(None, 10) for line in raw.splitlines()]
    assert any(int(row[0]) == os.getpid() for row in rows)
    remaining = sorted(set(cohort) & {f'{row[0]}:{" ".join(row[3:8])}' for row in rows})
    assert not remaining
    path = Path(__file__).resolve()
    with path.open('rb') as known:
        projection = subprocess.check_output(['lsof', '-a', '-p', str(os.getpid()),
                                              '-d', str(known.fileno()), '-Fn'], text=True)
        (OUT / 'closure_known_fd.txt').write_text(projection)
        assert f'p{os.getpid()}\n' in projection and f'n{path}\n' in projection
    with socket.socket() as connection:
        connection.settimeout(1)
        refusal = connection.connect_ex(('127.0.0.1', receipt['port']))
    assert refusal == errno.ECONNREFUSED
    cluster = ROOT / result['cluster']
    assert cluster.parent == ROOT / 'target/pg-tests' and not cluster.is_symlink()
    assert not cluster.exists()
    assert 'pg-tests: stopped and removed ' + result['cluster'] in (OUT / 'pg.log').read_text()
    save('pg_native_closed.json', {'returncode': 0, 'remaining': remaining,
         'sampled_identities_absent': len(cohort), 'port': receipt['port'], 'port_refusal': refusal,
         'cluster_removed': result['cluster'], 'own_ps_visible': True, 'known_repo_file_visible': True,
         'scope': 'sampled native identities/port and successful owned fixture closure; no exhaustive history'})
    print(json.dumps({'returncode': 0, 'identities_absent': len(cohort), 'port_refusal': refusal}))


def main(arguments=None):
    commands = {'seal': seal, 'pg': run, 'qualify': qualify, 'close': close}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', nargs='?', choices=commands)
    parser.add_argument('--source-only', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    if args.source_only is not None:
        if args.command is not None:
            parser.error('choose a native command or --source-only')
        try:
            print(json.dumps(source_only(args.source_only), sort_keys=True))
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError, SyntaxError) as error:
            print(f'repair worker source preparation refused: {error}', file=sys.stderr)
            return 1
        return 0
    if args.command is None:
        parser.error('a native command or --source-only is required')
    return commands[args.command]() or 0


if __name__ == '__main__':
    raise SystemExit(main())
