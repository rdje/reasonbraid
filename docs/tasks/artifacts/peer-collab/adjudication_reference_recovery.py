"""DOC0308: preserve a live attempt whose transient outer tool receipt was lost.

The original outer exit remains unknown. Only a distinct replay can qualify
under the unchanged reader's actual-tool-result contract.
"""
from copy import deepcopy
from datetime import datetime, timezone
from pathlib import Path
import json
import os
import runpy
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
ORIGINAL = ROOT / 'target/peer_adjud_reference_doc0308'
RECOVERY = ORIGINAL / 'recovery'
OUT = ROOT / 'target/peer_adjud_reference_doc0308_replay'
CHECK = runpy.run_path(str(ART / 'adjudication_reference_verify.py'))
PREPARE = runpy.run_path(str(ART / 'adjudication_reference_prepare.py'))
PIN, MANIFEST = CHECK['pin'], CHECK['manifest']


def read(path):
    return json.loads(path.read_text())


def save(path, value):
    with path.open('x') as stream:
        stream.write(json.dumps(value, indent=2) + '\n')


def processes():
    result = subprocess.run(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='],
                            capture_output=True, text=True, check=True)
    rows = [line.split(None, 10) for line in result.stdout.splitlines()]
    assert any(int(row[0]) == os.getpid() for row in rows)
    return result.stdout, rows


def identity(row):
    return f'{row[0]}:{" ".join(row[3:8])}'


def observe():
    assert not RECOVERY.exists()
    bank = read(ORIGINAL / 'inputs.json')
    CHECK['verify_inputs'](bank)
    started = read(ORIGINAL / 'started.json')
    assert started['bank'] == PIN((ORIGINAL / 'inputs.json').read_bytes())
    assert read(ORIGINAL / 'tool_session_unavailable.json')['original_tool_exit_code'] is None
    _, rows = processes()
    expected = read(ORIGINAL / 'daemon_recovery_processes.json')['processes']
    original_roots = {identity(row) for row in expected if int(row[0]) in
                      (started['driver_pid'], started['child_pid'])}
    assert len(original_roots) == 2
    # Include the still-live original outer shell without guessing its exit.
    driver = next(row for row in expected if int(row[0]) == started['driver_pid'])
    shell = [row for row in rows if int(row[0]) == int(driver[1])]
    assert len(shell) == 1
    original_roots.add(identity(shell[0]))
    assert original_roots <= {identity(row) for row in rows}, 'original identities changed before attachment'
    RECOVERY.mkdir()
    save(RECOVERY / 'started.json', dict(observer_pid=os.getpid(), roots=sorted(original_roots),
         original_bank=PIN((ORIGINAL / 'inputs.json').read_bytes()),
         producer=PIN(Path(__file__).read_bytes()), started_at=datetime.now(timezone.utc).isoformat()))
    while True:
        raw, rows = processes()
        remaining = sorted(original_roots & {identity(row) for row in rows})
        (RECOVERY / 'progress.json').write_text(json.dumps(dict(remaining=remaining,
            observed_at=datetime.now(timezone.utc).isoformat()), indent=2) + '\n')
        if not remaining:
            break
        time.sleep(5)
    (RECOVERY / 'closure_ps.txt').write_text(raw)
    cohort = read(ORIGINAL / 'native_cohort.json')
    assert not set(cohort) & {identity(row) for row in rows}
    with Path(__file__).open('rb') as known:
        projection = subprocess.run(['lsof', '-a', '-p', str(os.getpid()), '-d', str(known.fileno()), '-Fn'],
                                    capture_output=True, text=True, check=True)
        (RECOVERY / 'known_fd.txt').write_text(projection.stdout)
        assert f'p{os.getpid()}\n' in projection.stdout
        assert f'n{Path(__file__).resolve()}\n' in projection.stdout
    result = read(ORIGINAL / 'docs_result.json')
    assert result['raw'] == PIN((ORIGINAL / 'docs.log').read_bytes())
    assert not (ROOT / 'target/api-reference-build/.xtask-api.lock').exists()
    CHECK['verify_inputs'](bank)
    complete = False
    if result['returncode'] == 0 and result['diagnostic_error'] is None:
        saved = read(ORIGINAL / 'artifact_manifests.json')
        assert {name: PIN(raw) for name, raw in MANIFEST(ORIGINAL / 'artifact').items()} == saved['book']
        complete = True
    save(RECOVERY / 'closed.json', dict(returncode=0, original_tool_exit_code=None,
         observed_public_child_returncode=result['returncode'], artifact_complete=complete,
         sampled_identities_absent=len(cohort), original_root_identities_absent=sorted(original_roots),
         own_ps_visible=True, known_file_visible=True, writer_lock_absent=True,
         original_result=PIN((ORIGINAL / 'docs_result.json').read_bytes()),
         producer=PIN(Path(__file__).read_bytes()),
         scope='original attempt closed and retained; outer tool exit unknown, not a qualified native pass'))
    print('Original attempt retained/closed; original outer exit UNKNOWN; distinct confirmation required', flush=True)


def inherited(old, bank):
    for field in ('code_inputs', 'publication_inputs', 'historical_producers'):
        assert bank[field] == old[field], field
    for field in ('producers', 'protected_custody', 'prior_artifacts'):
        assert all(bank[field][name] == expected for name, expected in old[field].items()), field
    assert bank['recovery']['original_tool_exit_code'] is None
    assert bank['recovery']['observed_public_child_returncode'] == 0
    assert bank['producers'][Path(__file__).relative_to(ROOT).as_posix()] == PIN(Path(__file__).read_bytes())


def prepare():
    assert not OUT.exists()
    old = read(ORIGINAL / 'inputs.json')
    CHECK['verify_inputs'](old)
    closed = read(RECOVERY / 'closed.json')
    assert closed['returncode'] == 0 and closed['original_tool_exit_code'] is None
    assert closed['observed_public_child_returncode'] == 0 and closed['artifact_complete'] is True
    raw, rows = processes()
    assert not set(read(ORIGINAL / 'native_cohort.json')) & {identity(row) for row in rows}
    bank = deepcopy(old)
    bank['recovery'] = dict(original_tool_exit_code=None, observed_public_child_returncode=0,
        original_bank=PIN((ORIGINAL / 'inputs.json').read_bytes()),
        original_closure=PIN((RECOVERY / 'closed.json').read_bytes()),
        scope='new native confirmation only; no original outer exit is reconstructed')
    bank['producers'][Path(__file__).relative_to(ROOT).as_posix()] = PIN(Path(__file__).read_bytes())
    for name, expected in PREPARE['custody'](ORIGINAL, PIN).items():
        bank['protected_custody'][(ORIGINAL / name).relative_to(ROOT).as_posix()] = expected
    bank['prior_artifacts'][(ORIGINAL / 'artifact').relative_to(ROOT).as_posix()] = read(ORIGINAL / 'artifact_manifests.json')['book']
    prior_sentinel = old['sentinel']
    bank['prior_qualified'][prior_sentinel['path']] = prior_sentinel['pin']
    source = MANIFEST(ROOT / 'target/api-reference-build/doc')
    book = MANIFEST(ROOT / 'docs/book/book')
    assert {name: PIN(raw) for name, raw in book.items()} == read(ORIGINAL / 'artifact_manifests.json')['book']
    assert all(not (ROOT / name).exists() for name in old['stale_probes'])
    OUT.mkdir()
    shutil.copytree(ROOT / 'target/api-reference-build/doc', OUT / 'before/source')
    shutil.copytree(ROOT / 'docs/book/book', OUT / 'before/book')
    assert MANIFEST(OUT / 'before/source') == source and MANIFEST(OUT / 'before/book') == book
    bank['before'] = {label: {name: PIN(raw) for name, raw in files.items()}
                      for label, files in [('source', source), ('book', book)]}
    sentinel = ROOT / 'target/api-reference-build/doc0308-replay-compiler-preservation.txt'
    with sentinel.open('xb') as output:
        output.write(b'preserve compiler cache during recovered reference confirmation\n')
    probes = [ROOT / 'target/api-reference-build/doc/__stale_doc0308_replay',
              ROOT / 'docs/book/book/api/__stale_doc0308_replay']
    for path in probes:
        path.mkdir()
        (path / 'index.html').write_text('owned recovered reference probe\n')
    bank['sentinel'] = dict(path=sentinel.relative_to(ROOT).as_posix(), pin=PIN(sentinel.read_bytes()))
    bank['stale_probes'] = [path.relative_to(ROOT).as_posix() for path in probes]
    inherited(old, bank)
    faults = []
    for label in ('code_inputs', 'publication_inputs', 'historical_producers', 'producers', 'outer_exit'):
        damaged = deepcopy(bank)
        if label == 'outer_exit': damaged['recovery']['original_tool_exit_code'] = 0
        else:
            name = next(iter(old[label]))
            damaged[label][name]['sha256'] = '0' * 64
        try:
            inherited(old, damaged)
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('missed inherited-bank fault ' + label)
    CHECK['verify_inputs'](bank)
    save(OUT / 'inventory.json', bank['libraries'])
    save(OUT / 'inputs.json', bank)
    save(OUT / 'recovery_controls.json', dict(returncode=0, copied_faults=faults,
         unchanged_original_inputs=True, original_outer_exit_stays_unknown=True,
         producer=PIN(Path(__file__).read_bytes())))
    print(json.dumps(dict(returncode=0, protected_files=len(bank['protected_custody']),
                          prior_artifacts=len(bank['prior_artifacts']), copied_faults=faults)), flush=True)


def adapt(kind, final=False):
    module = runpy.run_path(str(ART / ('adjudication_reference_' + kind + '.py')))
    function = module['main']
    function.__globals__['OUT'] = OUT
    original_argv = sys.argv
    sys.argv = [str(ART / ('adjudication_reference_' + kind + '.py'))] + (['--final'] if final else [])
    try:
        result = function()
        assert result in (None, 0), result
    finally:
        sys.argv = original_argv


if __name__ == '__main__':
    {'observe': observe, 'prepare': prepare, 'run': lambda: adapt('run'),
     'verify': lambda: adapt('verify'), 'close': lambda: adapt('close'),
     'final': lambda: adapt('verify', True)}[sys.argv[1]]()
