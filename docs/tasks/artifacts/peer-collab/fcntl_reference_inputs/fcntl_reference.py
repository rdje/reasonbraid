"""Bounded owned reference; releases its lock and reaps both private children."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time

root = Path('target/peer_plain_replay_r0753/fcntl_reference')
root.mkdir(mode=0o700, exist_ok=False)
assert root.stat().st_dev == Path('.').stat().st_dev
descriptor = os.open(root / 'lock', os.O_RDWR | os.O_CREAT | os.O_EXCL, 0o600)
worker = debugger = None
result = {'qualified': False}
code = 1


def reap(child):
    if child is None:
        return None
    try:
        return child.wait(timeout=8)
    except subprocess.TimeoutExpired:
        assert os.getpgid(child.pid) == child.pid
        os.killpg(child.pid, signal.SIGTERM)
        try:
            return child.wait(timeout=4)
        except subprocess.TimeoutExpired:
            os.killpg(child.pid, signal.SIGKILL)
            return child.wait(timeout=4)


try:
    fcntl.lockf(descriptor, fcntl.LOCK_EX)
    with (root / 'worker.log').open('wb') as log:
        worker = subprocess.Popen(
            [sys.executable, '-B', 'target/peer_plain_replay_r0753/fcntl_reference_child.py'],
            stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
            start_new_session=True)
        result['worker_pid'] = worker.pid
        deadline = time.monotonic() + 12
        while not (root / 'ready.json').exists():
            assert worker.poll() is None, 'reference child exited before its known call'
            assert time.monotonic() < deadline, 'reference readiness deadline'
            time.sleep(0.02)
        ready = json.loads((root / 'ready.json').read_text())
        owned = os.fstat(descriptor)
        assert ready['pid'] == worker.pid and ready['fd'] == ready['command'] == 9
        assert (ready['device'], ready['inode']) == (owned.st_dev, owned.st_ino)
        time.sleep(0.2)
        assert worker.poll() is None and not (root / 'done.json').exists()
        row = subprocess.check_output(
            ['ps', '-p', str(worker.pid), '-o', 'pid=,ppid=,lstart=,command='],
            text=True, env=dict(os.environ, LC_ALL='C'), timeout=5).strip().split(None, 7)
        assert int(row[1]) == os.getpid()
        (root / 'preflight.json').write_text(json.dumps({
            'start': ' '.join(row[2:7]), 'argv_sha256': hashlib.sha256(row[7].encode()).hexdigest()}))
        command = ['/usr/bin/lldb', '--no-lldbinit', '--batch',
                   '-o', 'settings set symbols.enable-external-lookup false',
                   '-o', f'process attach --pid {worker.pid}',
                   '-o', "script exec(open('target/peer_plain_replay_r0753/fcntl_reference_lldb.py').read())"]
        with (root / 'debugger.log').open('wb') as log:
            debugger = subprocess.Popen(command, stdin=subprocess.DEVNULL,
                                        stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            result['debugger_pid'] = debugger.pid
            result['debugger_exit'] = debugger.wait(timeout=25)
        assert result['debugger_exit'] == 0
        observed = json.loads((root / 'observed.json').read_text())
        assert observed['qualified'] and observed['detached']
        assert worker.poll() is None and not (root / 'done.json').exists(), 'call must remain blocked until release'
        result.update({'known': ready, 'observed': observed, 'blocked_through_detach': True})
        fcntl.lockf(descriptor, fcntl.LOCK_UN)
        result['worker_exit'] = worker.wait(timeout=8)
        assert result['worker_exit'] == 0 and json.loads((root / 'done.json').read_text())['completed']
        result['qualified'] = True
        code = 0
except Exception as error:
    result['error'] = str(error)
finally:
    fcntl.lockf(descriptor, fcntl.LOCK_UN)
    os.close(descriptor)
    result['debugger_reaped'] = reap(debugger)
    result['worker_reaped'] = reap(worker)
    (root / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result), flush=True)
raise SystemExit(code)
