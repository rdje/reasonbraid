"""R0759: qualify sequential Rust gates against the sealed, repaired PG candidate.

The three gate functions are copied exactly from the qualified R0758 controller.
This checkpoint owns its observer, controls, evidence bank and output namespace.
"""
from copy import deepcopy
from datetime import datetime, timezone
from pathlib import Path
import argparse
import hashlib
import json
import os
import re
import runpy
import subprocess
import sys
import threading
import time

import rust_gate_expected_sources as expectations

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
REPAIR = ROOT / 'target/peer_adjud_r0759/repair'
OUT = REPAIR / 'rust'
CONTROL = REPAIR / 'rust_controls'
PRIOR = ROOT / 'target/peer_prune_window_r0758/repair'
OLD = ART / 'prune_window_repair_rust_gates.py'
READER = ART / 'prune_window_repair_readbacks.py'
ENVIRONMENT = {'RB_DEMO': '0', 'CARGO_BUILD_JOBS': '1', 'CARGO_BUILD_TARGET': None}
COMMANDS = [
    ('strict_clippy', ['cargo', 'clippy', '--locked', '-p', 'reasonbraid-server', '--all-targets', '--', '-D', 'warnings']),
    ('library', ['cargo', 'test', '--locked', '-p', 'reasonbraid-server', '--lib']),
    ('fmt', ['cargo', 'fmt', '--all', '--', '--check']),
]

def pin(path):
    data = path.read_bytes()
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())

def verify(bank):
    for field in ('inputs', 'historical_producers', 'producers'):
        for name, expected in bank[field].items():
            assert pin(ROOT / name) == expected, name
    source = bank['source_identity']
    assert pin(ROOT / source['path']) == {key: source[key] for key in ('bytes', 'sha256')}

def main():
    bank = json.loads((OUT / ('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())
    expected_environment = bank.get('verification_environment', {})
    assert all(os.environ.get(key) == value for key, value in expected_environment.items())
    assert json.loads((OUT / 'source_identity.json').read_text())['returncode'] == 0
    commands = [
        ('strict_clippy', ['cargo', 'clippy', '--locked', '-p', 'reasonbraid-server', '--all-targets', '--', '-D', 'warnings']),
        ('library', ['cargo', 'test', '--locked', '-p', 'reasonbraid-server', '--lib']),
        ('fmt', ['cargo', 'fmt', '--all', '--', '--check']),
    ]
    assert not (OUT / 'rust_gates.json').exists(), 'preserve existing gate attempt'
    assert all(not (OUT / (name + '.log')).exists() for name, _ in commands)
    results = []
    def save():
        (OUT / 'rust_gates.json').write_text(json.dumps(results, indent=2) + '\n')
    for name, command in commands:
        verify(bank)
        row = dict(gate=name, argv=command, driver_pid=os.getpid(), state='running',
                   started_at=datetime.now(timezone.utc).isoformat())
        row['environment'] = {key: os.environ.get(key) for key in expected_environment}
        results.append(row)
        save()
        started = time.monotonic()
        path = OUT / (name + '.log')
        with path.open('wb') as log:
            child = subprocess.Popen(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
            row['child_pid'] = child.pid
            save()
            code = child.wait()
        verify(bank)
        row.update(state='completed', returncode=code, elapsed_seconds=time.monotonic() - started,
                   finished_at=datetime.now(timezone.utc).isoformat(),
                   output=dict(path=path.relative_to(ROOT).as_posix(), **pin(path)))
        save()
        print(f'{name}: rc={code} elapsed={row["elapsed_seconds"]:.3f}s', flush=True)
        if code:
            return code
    print('all three fresh Rust gates consumed rc=0', flush=True)
    return 0


def digest(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def read(path):
    return json.loads(path.read_text())


def save(path, value, exclusive=False):
    with path.open('x' if exclusive else 'w') as output:
        output.write(json.dumps(value, indent=2) + '\n')


def copied_functions():
    return expectations.controller_source(ROOT)['functions']


def custody(bank):
    copied_functions()
    expected = expectations.verify_bank(ROOT, bank)
    pg = runpy.run_path(str(ART / 'adjudication_repair_pg.py'))
    pg['check_custody'](bank)
    return expected


def library(raw, expected):
    return runpy.run_path(str(READER))['native'](raw, expected)


def check(gates, tool, logs, expected):
    """Pure completion/command/environment/raw/semantic predicate for controls."""
    assert tool['exit_code'] == 0 and tool['consumed'] is True
    assert [row['gate'] for row in gates] == [name for name, _ in COMMANDS]
    previous = None
    for row, (name, command) in zip(gates, COMMANDS):
        assert row['argv'] == command and row['environment'] == ENVIRONMENT
        assert row['state'] == 'completed' and row['returncode'] == 0
        start, end = (datetime.fromisoformat(row[key]) for key in ('started_at', 'finished_at'))
        assert start.utcoffset() is not None and end.utcoffset() is not None
        assert start <= end and (previous is None or previous <= start)
        assert row['elapsed_seconds'] >= 0
        previous = end
        assert row['output'] == dict(path=(OUT / (name + '.log')).relative_to(ROOT).as_posix(),
                                     **digest(logs[name]))
    strict = logs['strict_clippy'].decode()
    assert 'Finished `dev` profile' in strict and not re.search(r'^warning(?:\[|:)', strict, re.M)
    parsed = library(logs['library'], expected)
    assert parsed['summary'] == ['ok', '294', '0', '4', '0', '0']
    assert logs['fmt'] == b''
    return parsed


def falsify(gates, tool, logs, expected):
    refused = []
    labels = ('tool_exit', 'unconsumed', 'missing_gate', 'duplicate_gate', 'command',
              'environment', 'public_exit', 'incomplete', 'raw_pin', 'clock',
              'library_name', 'library_ignore', 'library_summary', 'fmt_output', 'lint_warning')
    for label in labels:
        rows, consumed, raw = deepcopy(gates), dict(tool), dict(logs)
        if label == 'tool_exit': consumed['exit_code'] = 1
        elif label == 'unconsumed': consumed['consumed'] = False
        elif label == 'missing_gate': rows.pop()
        elif label == 'duplicate_gate': rows.append(deepcopy(rows[-1]))
        elif label == 'command': rows[0]['argv'] = ['cargo', 'check']
        elif label == 'environment': rows[0]['environment']['CARGO_BUILD_JOBS'] = '2'
        elif label == 'public_exit': rows[0]['returncode'] = 1
        elif label == 'incomplete': rows[0]['state'] = 'running'
        elif label == 'raw_pin': rows[0]['output']['sha256'] = '0' * 64
        elif label == 'clock': rows[0]['finished_at'] = '2000-01-01T00:00:00+00:00'
        else:
            if label == 'library_name':
                name = next(iter(expected)).encode()
                raw['library'] = raw['library'].replace(b'test ' + name + b' ... ', b'test altered_name ... ', 1)
            elif label == 'library_ignore': raw['library'] = raw['library'].replace(b'... ignored', b'... ok', 1)
            elif label == 'library_summary': raw['library'] = raw['library'].replace(b'294 passed', b'295 passed', 1)
            elif label == 'fmt_output': raw['fmt'] = b'unformatted\n'
            else: raw['strict_clippy'] += b'warning: copied warning\n'
            assert raw != logs, label
            # Refresh pins so semantic controls cannot pass by a stale-hash refusal.
            for row in rows:
                row['output'].update(digest(raw[row['gate']]))
        try:
            check(rows, consumed, raw, expected)
        except AssertionError:
            refused.append(label)
        else:
            raise AssertionError('copied Rust fault accepted: ' + label)
    return refused


RETAINED = {
    'rust_verified.json': {'bytes': 27534, 'sha256': 'e1ef8a172bb7134cbce328d9c347dd3d766375f08f1aea3d2030c48a4422cfc9'},
    'rust_gates.json': {'bytes': 1983, 'sha256': '9e563592f03f6efc729fcf456ec8dc87fc0a132d5d3336e152126e27140d23ec'},
    'strict_clippy.log': {'bytes': 183, 'sha256': '1283d5badedefecaa34e692d6315ea0d00e5368a0b9da511c3548ff93f52dc8f'},
    'library.log': {'bytes': 24729, 'sha256': '3bdae34791907ef881cb703de7ad48af3a21a1cce64aec93b12fe460fd71aee9'},
    'fmt.log': {'bytes': 0, 'sha256': 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'},
}
CONTROL_SCOPE = 'retained prior logs with synthetic path/environment/completion framing; no current Rust outcome'


def retained_inputs():
    result = {}
    for name, expected in RETAINED.items():
        path = (PRIOR / name).relative_to(ROOT).as_posix()
        expectations.library.registry.checked_output(ROOT, dict(path=path, **expected))
        result[path] = expected
    return result


def control_contents(report):
    required = {'format_version', 'returncode', 'qualified', 'native_qualification', 'scope',
                'receipt', 'expected_source', 'copied_functions', 'retained_inputs', 'producer_inputs',
                'producer', 'prior_raw', 'exact_prior_names', 'copied_faults', 'gate_rows', 'producer_copy'}
    if (type(report) is not dict or set(report) != required or type(report.get('format_version')) is not int
            or report['format_version'] != 1 or type(report.get('returncode')) is not int
            or report['returncode'] != 0 or report.get('qualified') is not True
            or report.get('native_qualification') is not False or report.get('scope') != CONTROL_SCOPE
            or report.get('producer_inputs') != expectations.producer_inputs(ROOT)):
        raise ValueError('qualified retained Rust control receipt required')
    expected = expectations.verified(ROOT, report['expected_source'])['named_results']
    assert report['copied_functions'] == copied_functions()
    assert report['retained_inputs'] == retained_inputs()
    assert report['producer'] == pin(Path(__file__))
    assert report['prior_raw'] == pin(PRIOR / 'library.log')
    registry = expectations.library.registry
    directory = Path(report['receipt']).parent.as_posix()
    assert report['gate_rows']['path'] == directory + '/synthetic_gate_rows.json'
    assert report['producer_copy']['path'] == directory + '/producer.py'
    assert registry.checked_output(ROOT, report['producer_copy']).read_bytes() == Path(__file__).read_bytes()
    gates = read(registry.checked_output(ROOT, report['gate_rows']))
    logs = {name: (PRIOR / (name + '.log')).read_bytes() for name, _ in COMMANDS}
    tool = {'exit_code': 0, 'consumed': True}
    parsed = check(gates, tool, logs, expected)
    assert report['exact_prior_names'] == len(parsed['named_results']) == 298
    assert report['copied_faults'] == falsify(gates, tool, logs, expected)
    return expected


def verify_controls(report):
    expected = control_contents(report)
    encoded = (json.dumps(report, indent=2, sort_keys=True) + '\n').encode()
    expectations.library.registry.checked_output(ROOT, dict(path=report['receipt'], **digest(encoded)))
    return expected


def controls(destination=None):
    directory = expectations.library.registry.output_path(ROOT,
        Path(destination) if destination is not None else CONTROL.relative_to(ROOT))
    if directory.exists() or directory.is_symlink():
        raise ValueError('fresh retained Rust control directory required')
    directory.mkdir()
    report = dict(format_version=1, returncode=1, qualified=False, native_qualification=False,
                  scope=CONTROL_SCOPE, receipt=(directory / 'verified.json').relative_to(ROOT).as_posix())
    try:
        inputs = expectations.producer_inputs(ROOT)
        retained = retained_inputs()
        source = expectations.prepare(ROOT, (directory / 'source.json').relative_to(ROOT))
        expected = expectations.verified(ROOT, source)['named_results']
        copied = copied_functions()
        assert len(expected) == 298 and list(expected.values()).count('ignored') == 4
        qualified = read(PRIOR / 'rust_verified.json')
        assert qualified['returncode'] == 0 and qualified['library']['named_results'] == expected
        gates = deepcopy(read(PRIOR / 'rust_gates.json'))
        assert qualified['gates'] == gates
        logs = {name: (PRIOR / (name + '.log')).read_bytes() for name, _ in COMMANDS}
        for row in gates:
            assert row['output'] == dict(path=(PRIOR / (row['gate'] + '.log')).relative_to(ROOT).as_posix(),
                                         **digest(logs[row['gate']]))
            row['environment'] = dict(ENVIRONMENT)
            row['output'] = dict(path=(OUT / (row['gate'] + '.log')).relative_to(ROOT).as_posix(),
                                 **digest(logs[row['gate']]))
        tool = {'exit_code': 0, 'consumed': True}
        parsed = check(gates, tool, logs, expected)
        faults = falsify(gates, tool, logs, expected)
        copy = directory / 'producer.py'
        copy.write_bytes(Path(__file__).read_bytes())
        rows = directory / 'synthetic_gate_rows.json'
        save(rows, gates, True)
        report.update(returncode=0, qualified=True, expected_source=source, copied_functions=copied,
            retained_inputs=retained, producer_inputs=inputs, prior_raw=pin(PRIOR / 'library.log'),
            exact_prior_names=len(parsed['named_results']), copied_faults=faults, producer=pin(Path(__file__)),
            gate_rows=dict(path=rows.relative_to(ROOT).as_posix(), **pin(rows)),
            producer_copy=dict(path=copy.relative_to(ROOT).as_posix(), **pin(copy)))
        control_contents(report)
        assert expectations.producer_inputs(ROOT) == inputs
        assert retained_inputs() == retained
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        report.update(returncode=1, qualified=False, error=str(error))
        raise
    finally:
        with (directory / 'verified.json').open('x') as stream:
            json.dump(report, stream, indent=2, sort_keys=True)
            stream.write('\n')
    verify_controls(report)
    print(json.dumps(report, sort_keys=True))
    return 0


def seal():
    assert not OUT.exists() and not OUT.is_symlink(), 'preserve existing Rust attempt'
    copied = copied_functions()
    pg = runpy.run_path(str(ART / 'adjudication_repair_pg.py'))
    bank = deepcopy(read(REPAIR / 'baseline_inputs.json'))
    pg['verify'](bank)
    pg['check_custody'](bank)
    assert read(REPAIR / 'pg_verified.json')['summary'] == ['ok', '94', '0', '0', '0', '0']
    assert read(REPAIR / 'pg_native_closed.json')['returncode'] == 0
    for name in ('pg_tool_result.json', 'qualification_tool_result.json', 'pg_close_tool_result.json'):
        tool = read(REPAIR / name)
        assert tool['exit_code'] == 0 and tool['consumed'] is True
    controls_report = read(CONTROL / 'verified.json')
    expected = verify_controls(controls_report)
    assert (CONTROL / 'producer.py').read_bytes() == Path(__file__).read_bytes()
    extra = [Path(__file__), OLD, READER, PRIOR / 'library.log', PRIOR / 'strict_clippy.log',
             PRIOR / 'fmt.log', PRIOR / 'rust_gates.json', PRIOR / 'rust_verified.json',
             CONTROL / 'producer.py', CONTROL / 'synthetic_gate_rows.json', CONTROL / 'verified.json']
    extra += [REPAIR / name for name in (
        'baseline_inputs.json', 'pg_verified.json', 'pg_native_closed.json', 'pg_tool_result.json',
        'qualification_tool_result.json', 'pg_close_tool_result.json', 'started.json',
        'result.json', 'command-1.log', 'pg.log')]
    for path in extra:
        bank['producers'][path.relative_to(ROOT).as_posix()] = pin(path)
    bank['producers'].update(expectations.producer_files(ROOT, controls_report['expected_source']))
    for key in ('producer_copy', 'gate_rows'):
        entry = controls_report[key]
        bank['producers'][entry['path']] = {name: entry[name] for name in ('bytes', 'sha256')}
    source = REPAIR / 'source_checks/verified.json'
    bank['verification_environment'] = ENVIRONMENT
    bank['rust_expected'] = expected
    bank['rust_expected_source'] = controls_report['expected_source']
    bank['copied_gate_functions'] = copied
    bank['scope'] = 'R0759 same-candidate sequential Rust gates; repaired PG prerequisite separately consumed'
    OUT.mkdir()
    local_source = OUT / 'source_identity.json'
    local_source.write_bytes(source.read_bytes())
    assert local_source.read_bytes() == source.read_bytes()
    bank['source_identity'] = dict(path=local_source.relative_to(ROOT).as_posix(), **pin(local_source))
    bank['producers'][local_source.relative_to(ROOT).as_posix()] = pin(local_source)
    verify(bank)
    custody(bank)
    save(OUT / 'inputs.json', bank, True)
    print(json.dumps(dict(returncode=0, inputs=len(bank['inputs']),
          archives=len(bank['historical_producers']), provenance=len(bank['producers']), bank=pin(OUT / 'inputs.json'))))


def processes():
    raw = subprocess.check_output(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='], text=True)
    rows = [line.split(None, 10) for line in raw.splitlines()]
    assert any(int(row[0]) == os.getpid() for row in rows), 'positive native process visibility'
    return raw, rows


def identity(row):
    return f'{row[0]}:{" ".join(row[3:8])}'


def observe(stop, errors):
    cohort = {}
    try:
        while True:
            _, rows = processes()
            ids = {os.getpid()}
            while True:
                expanded = ids | {int(row[0]) for row in rows if int(row[1]) in ids}
                if expanded == ids: break
                ids = expanded
            for row in rows:
                if int(row[0]) in ids: cohort[identity(row)] = row
            save(OUT / 'native_cohort.json', cohort)
            if stop.wait(5): break
    except BaseException as error:
        errors.append(repr(error))


def run():
    bank = read(OUT / 'inputs.json')
    custody(bank)
    verify(bank)
    assert all(os.environ.get(key) == value for key, value in ENVIRONMENT.items())
    assert not any((OUT / name).exists() for name in ('driver_started.json', 'native_cohort.json', 'driver_result.json'))
    processes()
    started = dict(driver_pid=os.getpid(), bank=pin(OUT / 'inputs.json'), environment=ENVIRONMENT,
                   started_at=datetime.now(timezone.utc).isoformat())
    save(OUT / 'driver_started.json', started, True)
    stop, errors = threading.Event(), []
    observer = threading.Thread(target=observe, args=(stop, errors))
    observer.start()
    code = None
    try:
        code = main()
    finally:
        stop.set()
        observer.join()
        save(OUT / 'driver_result.json', dict(returncode=code, observer_errors=errors,
             bank=started['bank'], finished_at=datetime.now(timezone.utc).isoformat(),
             cohort=pin(OUT / 'native_cohort.json') if (OUT / 'native_cohort.json').exists() else None), True)
    return code if code else (1 if errors else 0)


def qualify():
    required = ('driver_result.json', 'tool_result.json', 'rust_gates.json', 'strict_clippy.log', 'library.log', 'fmt.log')
    if any(not (OUT / name).is_file() for name in required):
        print('R0759 Rust qualification pending actual consumed result')
        return 2
    bank = read(OUT / 'inputs.json')
    custody(bank)
    verify(bank)
    result, started = read(OUT / 'driver_result.json'), read(OUT / 'driver_started.json')
    assert result['returncode'] == 0 and result['observer_errors'] == []
    assert result['bank'] == started['bank'] == pin(OUT / 'inputs.json')
    assert started['environment'] == ENVIRONMENT and result['cohort'] == pin(OUT / 'native_cohort.json')
    gates, tool = read(OUT / 'rust_gates.json'), read(OUT / 'tool_result.json')
    assert all(row['driver_pid'] == started['driver_pid'] for row in gates)
    logs = {name: (OUT / (name + '.log')).read_bytes() for name, _ in COMMANDS}
    parsed = check(gates, tool, logs, bank['rust_expected'])
    faults = falsify(gates, tool, logs, bank['rust_expected'])
    save(OUT / 'verified.json', dict(returncode=0, gates=gates, library=parsed, copied_faults=faults,
         driver=pin(OUT / 'driver_result.json'), driver_log=pin(OUT / 'driver.log'),
         tool=pin(OUT / 'tool_result.json'), bank=pin(OUT / 'inputs.json'),
         scope='actual strict all-target lint/library298/fmt on the repaired PG candidate; native Rust closure pending'), True)
    print(json.dumps(dict(returncode=0, library_names=len(parsed['named_results']), copied_faults=faults)))
    return 0


def close():
    bank = read(OUT / 'inputs.json')
    custody(bank)
    verify(bank)
    assert read(OUT / 'verified.json')['returncode'] == 0
    tool = read(OUT / 'qualification_tool_result.json')
    assert tool['exit_code'] == 0 and tool['consumed'] is True
    raw, rows = processes()
    (OUT / 'closure_ps.txt').write_text(raw)
    cohort = read(OUT / 'native_cohort.json')
    remaining = sorted(set(cohort) & {identity(row) for row in rows})
    assert not remaining
    with Path(__file__).open('rb') as known:
        projection = subprocess.check_output(['lsof', '-a', '-p', str(os.getpid()), '-d', str(known.fileno()), '-Fn'], text=True)
        (OUT / 'closure_known_fd.txt').write_text(projection)
        assert f'p{os.getpid()}\n' in projection and f'n{Path(__file__).resolve()}\n' in projection
    save(OUT / 'native_closed.json', dict(returncode=0, remaining=remaining,
         sampled_identities_absent=len(cohort), own_ps_visible=True, known_repo_file_visible=True,
         scope='sampled sequential Rust native identities; no exhaustive historical process claim'), True)
    print(json.dumps(dict(returncode=0, identities_absent=len(cohort))))


def final():
    bank = read(OUT / 'inputs.json')
    custody(bank)
    verify(bank)
    for name in ('tool_result.json', 'qualification_tool_result.json', 'close_tool_result.json'):
        tool = read(OUT / name)
        assert tool['exit_code'] == 0 and tool['consumed'] is True
    rust, closed, pg = read(OUT / 'verified.json'), read(OUT / 'native_closed.json'), read(REPAIR / 'pg_verified.json')
    assert rust['returncode'] == closed['returncode'] == 0 and not closed['remaining']
    lifetime = runpy.run_path(str(ART / 'adjudication_readbacks.py'))
    shared = runpy.run_path(str(ART / 'adjudication_shared_readbacks.py'))
    assert len(pg['named_results']) == 94 and set(pg['named_results'].values()) == {'ok'}
    assert len(pg['lifetime_readbacks']) == 4 and len(pg['shared_readbacks']) == 3
    for row in pg['lifetime_readbacks']: lifetime['desired'](row)
    for row in pg['shared_readbacks']: shared['desired'](row)
    source, controls_report = read(REPAIR / 'source_checks/verified.json'), read(REPAIR / 'controls/verified.json')
    assert source['returncode'] == controls_report['returncode'] == 0 and len(source['source_faults']) == 9
    assert read(REPAIR / 'pg_native_closed.json')['returncode'] == 0
    logs = {name: (OUT / (name + '.log')).read_bytes() for name, _ in COMMANDS}
    check(read(OUT / 'rust_gates.json'), read(OUT / 'tool_result.json'), logs, bank['rust_expected'])
    save(REPAIR / 'final_verified.json', dict(returncode=0, inputs=len(bank['inputs']),
         archives=len(bank['historical_producers']), pg_names=94, lifetime_rows=4, shared_rows=3,
         library_names=298, pg=pin(REPAIR / 'pg_verified.json'), pg_closed=pin(REPAIR / 'pg_native_closed.json'),
         rust=pin(OUT / 'verified.json'), rust_closed=pin(OUT / 'native_closed.json'),
         source=pin(REPAIR / 'source_checks/verified.json'), controls=pin(REPAIR / 'controls/verified.json'),
         bank=pin(OUT / 'inputs.json'),
         scope='bounded R0759 caller repair; adjacent and complete current reference separately pending'), True)
    print('R0759 focused PG94/seven states, exact source, strict lint/library294+4/fmt and native closures qualified')


def dispatch(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    choices = parser.add_mutually_exclusive_group(required=True)
    choices.add_argument('--expectations-only', metavar='target/FRESH/source.json')
    choices.add_argument('--retained-controls', metavar='target/FRESH/controls')
    choices.add_argument('command', nargs='?', choices=('controls', 'seal', 'run', 'qualify', 'close', 'final'))
    args = parser.parse_args(arguments)
    try:
        if args.expectations_only:
            print(json.dumps(expectations.prepare(ROOT, args.expectations_only), sort_keys=True))
            return 0
        if args.retained_controls:
            return controls(args.retained_controls)
        return {'controls': controls, 'seal': seal, 'run': run, 'qualify': qualify, 'close': close, 'final': final}[args.command]() or 0
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'R0759 Rust custody refused: {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(dispatch())
