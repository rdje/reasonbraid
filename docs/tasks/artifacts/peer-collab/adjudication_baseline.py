"""DOC0305: prepare/run/qualify/close/restore a current-original public baseline."""
from datetime import datetime, timezone
from pathlib import Path
import errno
import hashlib
import json
import os
import re
import runpy
import socket
import subprocess
import sys
import time

import admin_node_projection as source_preparation
import adjudication_projection as projection_recipe

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/original'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
BASE = 'c77b0cd28e028791a6f1bf3bc00a092f09ca43c8'
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
MODULE = 'crates/reasonbraid-server/tests/support/admin_adjudication_retirement_baseline.rs'
ARCHIVE = 'docs/tasks/artifacts/peer-collab/admin_adjudication_retirement_baseline.patch'
APPEND = b'\n#[path = "support/admin_adjudication_retirement_baseline.rs"]\nmod admin_adjudication_retirement_baseline;\n'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def save(name, value):
    (OUT / name).write_text(json.dumps(value, indent=2) + '\n')


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def verify(bank):
    for field in ('inputs', 'historical_producers', 'producers'):
        for name, expected in bank[field].items():
            assert pin((ROOT / name).read_bytes()) == expected, name


def apply(directory, archive, flags, log):
    command = ['git', 'apply', '--directory=' + directory.relative_to(ROOT).as_posix(), *flags, archive]
    result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    log.append(dict(command=command, returncode=result.returncode, stdout=result.stdout, stderr=result.stderr))
    save('replay_operations.json', log)
    assert result.returncode == 0, log[-1]


def verify_original_source(receipt, source):
    assert len(source.splitlines()) == 1056
    assert receipt['qualified'] and receipt['scope'].startswith('Source reconstruction')
    assert receipt['after'][source_preparation.ORIGINAL_MODULE] == pin(source)
    assert len(receipt['mechanics']) == 6
    assert all(step['returncode'] == 0 for step in receipt['mechanics'])


def prepare():
    assert git('rev-parse', 'HEAD').decode().strip() == BASE
    assert not OUT.exists() and not (ROOT / MODULE).exists() and not (ROOT / ARCHIVE).exists()
    prior = json.loads((ROOT / 'target/peer_prune_window_r0758/confirmation/reference/candidate/inputs.json').read_text())
    inputs = {}
    for name in prior['code_inputs']:
        raw = (ROOT / name).read_bytes()
        assert raw == git('show', BASE + ':' + name), name
        inputs[name] = pin(raw)
    archives = [n.decode() for n in git('ls-files', '-z', 'docs/tasks/artifacts/peer-collab/*.patch').split(b'\0') if n]
    history = {}
    for name in archives:
        raw = (ROOT / name).read_bytes()
        assert raw == git('show', BASE + ':' + name)
        history[name] = pin(raw)
    sources = ['adjudication_baseline.py', 'adjudication_projection.py', 'adjudication_readbacks.py',
               'adjudication_controls.py', 'prune_baseline_projection.py', 'prune_historical_controls.py',
               'prune_readbacks.py', 'duplicate_replay_readbacks.py', 'prune_repaired_expected_results.json']
    producers = {(ART / name).relative_to(ROOT).as_posix(): pin((ART / name).read_bytes()) for name in sources}
    producers.update(source_preparation.producer_inputs(ROOT))
    OUT.mkdir(parents=True)
    original = dict(base=BASE, inputs=inputs, historical_producers=history, producers=producers)
    save('original_inputs.json', original)
    operations = []
    source, regenerated = source_preparation.reconstruct_original(
        ROOT, (OUT / 'r0747_original.patch').relative_to(ROOT))
    verify_original_source(regenerated, source)
    (OUT / 'r0747_original_controls.rs').write_bytes(source)
    save('original_source_regeneration.json', regenerated)
    projection = runpy.run_path(str(ART / 'adjudication_projection.py'))
    text, report = projection['project'](source.decode())
    (OUT / 'candidate_unformatted.rs').write_text(text)
    save('projection.json', report)
    formatted = OUT / 'candidate.rs'
    formatted.write_text(text)
    command = ['rustfmt', '--edition', '2021', formatted.relative_to(ROOT).as_posix()]
    result = subprocess.run(command, cwd=ROOT, capture_output=True)
    (OUT / 'rustfmt.log').write_bytes(result.stdout + result.stderr)
    save('rustfmt_result.json', dict(command=command, returncode=result.returncode, raw=pin(result.stdout + result.stderr)))
    assert result.returncode == 0
    candidate = formatted.read_bytes()
    old = (ROOT / MAIN).read_bytes()
    for directory, contents in [('before_tree', {MAIN: old}), ('after_tree', {MAIN: old + APPEND, MODULE: candidate})]:
        for name, data in contents.items():
            path = OUT / directory / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    command = ['git', 'diff', '--no-index', '--binary', '--src-prefix=a/', '--dst-prefix=b/', 'before_tree', 'after_tree']
    result = subprocess.run(command, cwd=OUT, capture_output=True)
    assert result.returncode == 1 and not result.stderr
    (OUT / 'generated_raw.patch').write_bytes(result.stdout)
    patch = result.stdout
    for prefix in (b'a/before_tree/', b'a/after_tree/', b'b/before_tree/', b'b/after_tree/'):
        patch = patch.replace(prefix, prefix[:2])
    (OUT / 'executed_raw.patch').write_bytes(patch)
    lines = patch.splitlines(keepends=True)
    blanks = [i for i, line in enumerate(lines) if line == b' \n']
    patch = b''.join(b'\n' if line == b' \n' else line for line in lines)
    (ROOT / ARCHIVE).write_bytes(patch)
    replay = OUT / 'current_replay'
    path = replay / MAIN
    path.parent.mkdir(parents=True)
    path.write_bytes(old)
    for flags in (['--check'], []):
        apply(replay, ARCHIVE, flags, operations)
    assert path.read_bytes() == old + APPEND and (replay / MODULE).read_bytes() == candidate
    for flags in (['--reverse', '--check'], ['--reverse']):
        apply(replay, ARCHIVE, flags, operations)
    assert path.read_bytes() == old and not (replay / MODULE).exists()
    expected = json.loads((ART / 'prune_repaired_expected_results.json').read_text())
    assert len(expected) == 87 and set(expected.values()) == {'ok'}
    wrappers = re.findall(r'async fn (case_7_\w+)\(\) \{\s*run\(Order::(\w+)\)\.await;', candidate.decode())
    assert len(wrappers) == 4 and {order for _, order in wrappers} == {'Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'}
    for name, order in wrappers:
        expected['admin_adjudication_retirement_baseline::' + name] = 'FAILED' if order in ('QueuedRetired', 'EarlierAction') else 'ok'
    assert len(expected) == 91
    controls = runpy.run_path(str(ART / 'adjudication_controls.py'))['controls'](OUT, expected)
    verify(original)
    (ROOT / MAIN).write_bytes(old + APPEND)
    (ROOT / MODULE).write_bytes(candidate)
    current = dict(inputs)
    current[MAIN] = pin(old + APPEND)
    current[MODULE] = pin(candidate)
    bank = dict(original, inputs=current, archive=dict(path=ARCHIVE, **pin(patch)),
                environment={'RB_DEMO': '0', 'CARGO_BUILD_JOBS': '1'},
                expected_suites=[dict(suite='administrative_effects', named_results=expected)],
                original_controls=pin(source), projection=pin((OUT / 'projection.json').read_bytes()),
                blank_context_markers_removed=blanks)
    verify(bank)
    save('baseline_inputs.json', bank)
    save('before_runs.json', sorted(path.name for path in (ROOT / 'target/pg-tests').glob('run-*')))
    print(json.dumps(dict(returncode=0, original_inputs=len(inputs), candidate_inputs=len(current),
                          historical_producers=len(history), producers=len(producers), named_tests=len(expected),
                          expected_passes=89, expected_failures=2, archive=bank['archive'], controls=controls)))


def run():
    bank = json.loads((OUT / 'baseline_inputs.json').read_text())
    verify(bank)
    assert pin((ROOT / ARCHIVE).read_bytes()) == {k: bank['archive'][k] for k in ('bytes', 'sha256')}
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


def qualify():
    required = ['result.json', 'tool_result.json', 'command-1.log']
    if any(not (OUT / name).is_file() for name in required):
        print('adjudication qualification: pending actual consumed native result')
        return 2
    bank = json.loads((OUT / 'baseline_inputs.json').read_text())
    verify(bank)
    receipt = json.loads((OUT / 'result.json').read_text())
    tool = json.loads((OUT / 'tool_result.json').read_text())
    started = json.loads((OUT / 'started.json').read_text())
    assert started['bank'] == pin((OUT / 'baseline_inputs.json').read_bytes())
    assert started['command'] == ['bash', 'scripts/run_pg_tests.sh', 'administrative_effects']
    assert started['environment'] == bank['environment']
    assert pin((ROOT / ARCHIVE).read_bytes()) == {k: bank['archive'][k] for k in ('bytes', 'sha256')}
    raw, outer = ((OUT / name).read_bytes() for name in ('command-1.log', 'pg.log'))
    def complete(result, actual):
        assert result['public_returncode'] == actual['exit_code'] == 101 and actual['consumed'] is True
        assert result['diagnostic_error'] is None
        assert result['raw_commands']['command-1.log'] == pin(raw) and result['outer'] == pin(outer)
        assert outer.count(raw) == 1 and not re.search(rb'^warning(?:\[|:)', raw, re.M)
    complete(receipt, tool)
    reader = runpy.run_path(str(ART / 'adjudication_readbacks.py'))
    parsed = reader['native'](OUT / 'command-1.log', bank['expected_suites'][0]['named_results'])
    for row in parsed['readbacks']:
        (reader['desired'] if row['order'] in ('Live', 'FreshRetired') else reader['unsafe_original'])(row)
    refused = []
    for label in ('public_exit', 'tool_exit', 'unconsumed', 'observer_error', 'raw_pin', 'outer_pin'):
        result, actual = json.loads(json.dumps(receipt)), dict(tool)
        if label == 'public_exit': result['public_returncode'] = 0
        elif label == 'tool_exit': actual['exit_code'] = 0
        elif label == 'unconsumed': actual['consumed'] = False
        elif label == 'observer_error': result['diagnostic_error'] = 'incomplete'
        elif label == 'raw_pin': result['raw_commands']['command-1.log']['sha256'] = '0' * 64
        else: result['outer']['sha256'] = '0' * 64
        try: complete(result, actual)
        except AssertionError: refused.append(label)
        else: raise AssertionError('missed completion fault ' + label)
    save('verified.json', dict(returncode=0, raw=pin(raw), outer=pin(outer), summary=parsed['summary'],
         named_results=parsed['named_results'], readbacks=parsed['readbacks'], completion_faults=refused,
         scope='actual unchanged adjudication current-original baseline; no production repair/provider/node application claim'))
    print(json.dumps(dict(returncode=0, named_tests=len(parsed['named_results']), summary=parsed['summary'], readbacks=4, completion_faults=refused)))
    return 0


def close():
    assert json.loads((OUT / 'verified.json').read_text())['returncode'] == 0
    tool = json.loads((OUT / 'qualification_tool_result.json').read_text())
    assert tool['exit_code'] == 0 and tool['consumed'] is True
    result = json.loads((OUT / 'result.json').read_text())
    history = json.loads((OUT / 'receipt_history.json').read_text())
    cohort = json.loads((OUT / 'native_cohort.json').read_text())
    rows_raw = subprocess.check_output(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='], text=True)
    (OUT / 'closure_ps.txt').write_text(rows_raw)
    rows = [line.split(None, 10) for line in rows_raw.splitlines()]
    assert any(int(row[0]) == os.getpid() for row in rows)
    remaining = sorted(set(cohort) & {f'{r[0]}:{" ".join(r[3:8])}' for r in rows})
    assert not remaining
    with Path(__file__).open('rb') as known:
        raw = subprocess.check_output(['lsof', '-a', '-p', str(os.getpid()), '-d', str(known.fileno()), '-Fn'], text=True)
        (OUT / 'closure_known_fd.txt').write_text(raw)
        assert f'p{os.getpid()}\n' in raw and f'n{Path(__file__).resolve()}\n' in raw
    cluster = ROOT / result['cluster']
    assert cluster.parent == ROOT / 'target/pg-tests' and not cluster.is_symlink()
    assert cluster.stat().st_dev == ROOT.stat().st_dev
    receipt = json.loads((cluster / 'runner.json').read_text())
    save('final_runner.json', receipt)
    assert receipt['state'] == 'stopped' and receipt['command_exit'] == 101
    assert receipt['workspace'] == result['cluster']
    assert any(r['receipt'].get('state') == 'running'
               and r['receipt'].get('port') == receipt['port']
               and r['receipt'].get('postgres_pid') == receipt['postgres_pid'] for r in history)
    assert 'pg-tests: stopped; failure evidence retained in ' + result['cluster'] in (OUT / 'pg.log').read_text()
    assert not (cluster / 'data/postmaster.pid').exists()
    with socket.socket() as sock:
        sock.settimeout(1)
        refusal = sock.connect_ex(('127.0.0.1', receipt['port']))
    assert refusal == errno.ECONNREFUSED
    save('native_closed.json', dict(returncode=0, remaining=remaining, sampled_identities_absent=len(cohort),
         port=receipt['port'], port_refusal=refusal, failed_cluster_retained=result['cluster'],
         own_ps_visible=True, known_repo_file_visible=True))
    print(json.dumps(dict(returncode=0, sampled_identities_absent=len(cohort), port_refusal=refusal)))


def restore():
    assert json.loads((OUT / 'verified.json').read_text())['returncode'] == 0
    assert json.loads((OUT / 'native_closed.json').read_text())['returncode'] == 0
    original = json.loads((OUT / 'original_inputs.json').read_text())
    candidate = json.loads((OUT / 'baseline_inputs.json').read_text())
    verify(candidate)
    assert pin((ROOT / ARCHIVE).read_bytes()) == {k: candidate['archive'][k] for k in ('bytes', 'sha256')}
    operations = []
    for flags in (['--reverse', '--check'], ['--reverse'], ['--check'], [], ['--reverse', '--check'], ['--reverse']):
        result = subprocess.run(['git', 'apply', *flags, ARCHIVE], cwd=ROOT, capture_output=True, text=True)
        operations.append(dict(flags=flags, returncode=result.returncode, stdout=result.stdout, stderr=result.stderr))
        save('restoration_operations.json', operations)
        assert result.returncode == 0
        if flags == ['--reverse']:
            verify(original); assert not (ROOT / MODULE).exists()
        elif not flags:
            verify(candidate)
    save('restored.json', dict(returncode=0, original_inputs=len(original['inputs']), temporary_module_absent=True,
                              public_git_operations=operations, archive=candidate['archive'],
                              qualified=pin((OUT / 'verified.json').read_bytes()),
                              native_closed=pin((OUT / 'native_closed.json').read_bytes()),
                              candidate_bank=pin((OUT / 'baseline_inputs.json').read_bytes())))
    print('adjudication baseline: public restore/replay/restore0; original source exact')


def final():
    original = json.loads((OUT / 'original_inputs.json').read_text())
    candidate = json.loads((OUT / 'baseline_inputs.json').read_text())
    verify(original)
    assert not (ROOT / MODULE).exists()
    restored = json.loads((OUT / 'restored.json').read_text())
    assert restored['returncode'] == 0 and restored['temporary_module_absent'] is True
    assert restored['qualified'] == pin((OUT / 'verified.json').read_bytes())
    assert restored['native_closed'] == pin((OUT / 'native_closed.json').read_bytes())
    assert restored['candidate_bank'] == pin((OUT / 'baseline_inputs.json').read_bytes())
    assert len(restored['public_git_operations']) == 6
    assert all(row['returncode'] == 0 for row in restored['public_git_operations'])
    assert pin((ROOT / ARCHIVE).read_bytes()) == {k: candidate['archive'][k] for k in ('bytes', 'sha256')}
    qualified = json.loads((OUT / 'verified.json').read_text())
    closed = json.loads((OUT / 'native_closed.json').read_text())
    assert qualified['returncode'] == closed['returncode'] == 0 and not closed['remaining']
    raw, outer = ((OUT / name).read_bytes() for name in ('command-1.log', 'pg.log'))
    assert qualified['raw'] == pin(raw) and qualified['outer'] == pin(outer) and outer.count(raw) == 1
    reader = runpy.run_path(str(ART / 'adjudication_readbacks.py'))
    parsed = reader['native'](OUT / 'command-1.log', candidate['expected_suites'][0]['named_results'])
    for row in parsed['readbacks']:
        (reader['desired'] if row['order'] in ('Live', 'FreshRetired') else reader['unsafe_original'])(row)
    report = dict(returncode=0, original_source_restored=len(original['inputs']),
                  prior_named_tests=87, named_tests=len(parsed['named_results']), summary=parsed['summary'],
                  bounded_readbacks=4, native_closed=pin((OUT / 'native_closed.json').read_bytes()),
                  archive=candidate['archive'], qualified=restored['qualified'],
                  scope='qualified current-original adjudication baseline with original source restored; no production repair')
    save('final_verified.json', report)
    print(json.dumps(report))


def source_only(destination):
    return source_preparation.prepare(ROOT, Path(destination), projection_recipe.project,
                                      'docs/tasks/artifacts/peer-collab/adjudication_projection.py')


def main(arguments):
    if len(arguments) == 2 and arguments[0] == '--source-only':
        return source_preparation.run_cli(source_only, arguments[1])
    commands = {'prepare': prepare, 'run': run, 'qualify': qualify,
                'close': close, 'restore': restore, 'final': final}
    if len(arguments) == 1 and arguments[0] in commands:
        return commands[arguments[0]]() or 0
    print('usage: adjudication_baseline.py --source-only target/FRESH/source.json '
          '| prepare | run | qualify | close | restore | final', file=sys.stderr)
    return 2


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:]))
