"""Preserve an interrupted owned gate and qualify a single-worker retry.

Never signal from a stale PID alone: source pins, recorded starts, current
ancestry, the complete process group, argv and repository cwd must agree.
No compiler cache or host/security setting is changed.
"""
from datetime import datetime, timezone
from pathlib import Path
import hashlib
import json
import os
import signal
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/repair'
ART = 'docs/tasks/artifacts/peer-collab/'
CAPTURE = OUT / 'rust_restart'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def save(path, value):
    path.write_text(json.dumps(value, indent=2) + '\n')


def verify(bank):
    for field in ('inputs', 'historical_producers', 'producers'):
        for name, expected in bank[field].items():
            assert pin((ROOT / name).read_bytes()) == expected, name


def processes():
    result = subprocess.run(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='],
                            capture_output=True, text=True, check=True)
    rows = [line.split(None, 10) for line in result.stdout.splitlines()]
    assert any(int(row[0]) == os.getpid() for row in rows), 'positive process visibility'
    return rows


def identity(row):
    return row[0], tuple(row[3:8])


def retire():
    bank = json.loads((OUT / 'inputs.json').read_text())
    verify(bank)
    gates = json.loads((OUT / 'rust_gates.json').read_text())
    assert len(gates) == 1 and gates[0]['gate'] == 'strict_clippy' and gates[0]['state'] == 'running'
    driver = gates[0]['driver_pid']
    prior = json.loads((OUT / 'rust_retry_preflight/verified_refusal.json').read_text())
    elapsed = (datetime.now(timezone.utc) - datetime.fromisoformat(gates[0]['started_at'])).total_seconds()
    assert elapsed >= 7200, 'retain the current attempt until the two-hour recovery threshold'
    rows = processes()
    selected = {driver}
    while True:
        expanded = selected | {int(row[0]) for row in rows if int(row[1]) in selected}
        if expanded == selected:
            break
        selected = expanded
    group = [row for row in rows if int(row[2]) == driver]
    assert {int(row[0]) for row in group} == selected
    owners = {driver, gates[0]['child_pid']}
    assert {identity(row) for row in group if int(row[0]) in owners} == {identity(row) for row in prior['current_rows'] if int(row[0]) in owners}
    assert any(row[-1].endswith('/clippy-driver') for row in group)
    assert os.getpgid(driver) == driver and driver != os.getpgrp()
    argv = subprocess.check_output(['ps', '-ww', '-p', str(driver), '-o', 'command='], text=True)
    assert 'prune_window_repair_rust_gates.py' in argv
    cwd = subprocess.run(['lsof', '-a', '-p', str(driver), '-d', 'cwd', '-Fn'], capture_output=True, text=True, check=True)
    assert f'n{ROOT}\n' in cwd.stdout
    assert not CAPTURE.exists(), 'preserve existing retirement evidence'
    CAPTURE.mkdir()
    before = dict(at=datetime.now(timezone.utc).isoformat(), pgid=driver, rows=group,
                  source_bank=pin((OUT / 'inputs.json').read_bytes()), argv=argv,
                  cwd_projection=cwd.stdout, own_ps_visible=True, producer=pin(Path(__file__).read_bytes()))
    save(CAPTURE / 'retirement_before.json', before)
    os.killpg(driver, signal.SIGINT)
    deadline = time.monotonic() + 25
    while True:
        remaining = [row for row in processes() if int(row[2]) == driver]
        if not remaining or time.monotonic() >= deadline:
            break
        time.sleep(0.25)
    result = dict(returncode=0 if not remaining else 2, signal='SIGINT', pgid=driver,
                  remaining=remaining, at=datetime.now(timezone.utc).isoformat())
    save(CAPTURE / 'retirement_after.json', result)
    print(json.dumps(result))
    return result['returncode']


def edits():
    old_bank = "    bank = json.loads((OUT / 'inputs.json').read_text())"
    new_bank = "    bank = json.loads((OUT / ('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())"
    return {
        ART + 'prune_window_repair_rust_gates.py': [
            (old_bank, new_bank + "\n    expected_environment = bank.get('verification_environment', {})\n    assert all(os.environ.get(key) == value for key, value in expected_environment.items())"),
            ('        results.append(row)', "        row['environment'] = {key: os.environ.get(key) for key in expected_environment}\n        results.append(row)"),
        ],
        ART + 'prune_window_repair_run.py': [
            ("BANK = json.loads((OUT.parent / 'inputs.json').read_text())", "BANK = json.loads((OUT.parent / ('inputs_qualified.json' if (OUT.parent / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())\nEXPECTED_ENVIRONMENT = BANK.get('verification_environment', {})\nassert all(os.environ.get(key) == value for key, value in EXPECTED_ENVIRONMENT.items())"),
            ("         command=command, RB_DEMO='0',", "         command=command, RB_DEMO='0', verification_environment={key: os.environ.get(key) for key in EXPECTED_ENVIRONMENT},"),
        ],
        ART + 'prune_window_repair_verify.py': [
            (old_bank, new_bank),
            ("        assert row['state'] == 'completed' and row['returncode'] == 0", "        assert row['state'] == 'completed' and row['returncode'] == 0\n        assert row.get('environment', {}) == bank.get('verification_environment', {})"),
            ("    result = json.loads((native / 'result.json').read_text())", "    result = json.loads((native / 'result.json').read_text())\n    started = json.loads((native / 'started.json').read_text())\n    assert started.get('verification_environment', {}) == bank.get('verification_environment', {})\n    assert started['driver_source'] == bank['producers']['docs/tasks/artifacts/peer-collab/prune_window_repair_run.py']"),
        ],
    }


def prepare():
    old = json.loads((OUT / 'inputs.json').read_text())
    verify(old)
    stopped = json.loads((CAPTURE / 'retirement_after.json').read_text())
    assert stopped['returncode'] == 0 and not stopped['remaining']
    tool = json.loads((OUT / 'rust_attempt1_tool_result.json').read_text())
    assert tool['consumed'] is True and tool['exit_code'] == 130
    assert not [row for row in processes() if int(row[2]) == stopped['pgid']]
    attempt = CAPTURE / 'attempt1'
    assert not attempt.exists()
    attempt.mkdir()
    files = {}
    for name in ('inputs.json', 'rust_gates.json', 'strict_clippy.log', 'library.log', 'fmt.log'):
        path = OUT / name
        if path.exists():
            data = path.read_bytes()
            (attempt / name).write_bytes(data)
            assert (attempt / name).read_bytes() == data
            files[name] = pin(data)
            if name != 'inputs.json':
                path.unlink()
    # Preserve the four changed Rust paths alongside the complete original bank.
    for name in ('crates/reasonbraid-server/src/api.rs',
                 'crates/reasonbraid-server/src/authority/node_admin.rs',
                 'crates/reasonbraid-server/tests/node_inbox.rs',
                 'crates/reasonbraid-server/tests/support/prune_window.rs'):
        target = attempt / 'sources' / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes((ROOT / name).read_bytes())
        assert pin(target.read_bytes()) == old['inputs'][name]
    qualified = json.loads(json.dumps(old))
    producers = {}
    for name, changes in edits().items():
        text = (ROOT / name).read_text()
        preserved = attempt / 'producers' / name
        preserved.parent.mkdir(parents=True, exist_ok=True)
        preserved.write_text(text)
        for before, after in changes:
            assert text.count(before) == 1, name
            text = text.replace(before, after)
        (ROOT / name).write_text(text)
        inverse = text
        for before, after in reversed(changes):
            assert inverse.count(after) == 1
            inverse = inverse.replace(after, before)
        assert pin(inverse.encode()) == old['producers'][name]
        qualified['producers'][name] = pin(text.encode())
        producers[name] = dict(before=old['producers'][name], after=qualified['producers'][name])
    qualified['producers'][ART + Path(__file__).name] = pin(Path(__file__).read_bytes())
    qualified['verification_environment'] = {'CARGO_BUILD_JOBS': '1'}
    record = dict(returncode=0, interrupted_tool=tool, retained_files=files, changed_producers=producers,
                  source_inputs_unchanged=520, historical_archives_unchanged=21,
                  inverse_exact=True, no_lint_verdict_from_attempt1=True,
                  scope='single-worker retry; no whole-delay or causal performance attribution')
    save(CAPTURE / 'retry_prepared.json', record)
    qualified['prior_rust_attempt'] = dict(path=(CAPTURE / 'retry_prepared.json').relative_to(ROOT).as_posix(),
                                          **pin((CAPTURE / 'retry_prepared.json').read_bytes()))
    assert qualified['inputs'] == old['inputs'] and qualified['historical_producers'] == old['historical_producers']
    verify(qualified)
    save(OUT / 'inputs_qualified.json', qualified)
    print('Interrupted attempt130 preserved; three observer inverses exact; source520/history21 unchanged; retry profile CARGO_BUILD_JOBS=1')
    return 0


if __name__ == '__main__':
    raise SystemExit({'retire': retire, 'prepare': prepare}[sys.argv[1]]())
