"""Obtain two actual Cargo test-name populations, without running their tests."""
from datetime import datetime, timezone
from pathlib import Path
import hashlib
import json
import os
import subprocess
import time

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'
BANK = json.loads((OUT / 'source_inputs.json').read_text())


def pin(path):
    raw = path.read_bytes()
    return dict(bytes=len(raw), sha256=hashlib.sha256(raw).hexdigest())


def verify():
    for group in ('inputs', 'historical_producers'):
        for name, expected in BANK[group].items():
            assert pin(ROOT / name) == expected, name


def save(name, value):
    (OUT / name).write_text(json.dumps(value, indent=2) + '\n')


verify()
assert not (OUT / 'metadata_listing.log').exists(), 'preserve earlier listing evidence'
command = ['cargo', 'test', '--locked', '-p', 'reasonbraid-server', '--test',
           'node_inbox', '--test', 'node_work', '--', '--list']
cohort, error = {}, None
with (OUT / 'metadata_listing.log').open('wb') as output:
    child = subprocess.Popen(command, cwd=ROOT, env=dict(os.environ, RB_DEMO='0'),
                             stdout=output, stderr=subprocess.STDOUT, start_new_session=True)
    save('metadata_started.json', dict(driver_pid=os.getpid(), child_pid=child.pid, command=command,
         started_at=datetime.now(timezone.utc).isoformat(), driver_source=pin(Path(__file__))))
    try:
        while True:
            snapshot = subprocess.run(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='],
                                      capture_output=True, text=True, check=True)
            rows = [line.split(None, 10) for line in snapshot.stdout.splitlines()]
            assert any(int(row[0]) == os.getpid() for row in rows), 'native ps must see its observer'
            ids = {os.getpid(), child.pid}
            while True:
                new = ids | {int(row[0]) for row in rows if int(row[1]) in ids}
                if new == ids:
                    break
                ids = new
            for row in rows:
                if int(row[0]) in ids:
                    cohort[f'{row[0]}:{" ".join(row[3:8])}'] = row
            save('metadata_cohort.json', cohort)
            if child.poll() is not None:
                break
            time.sleep(5)
    except BaseException as caught:
        error = repr(caught)
    finally:
        code = child.wait()
verify()
save('metadata_result.json', dict(returncode=code, diagnostic_error=error,
     raw=pin(OUT / 'metadata_listing.log'), sampled_identities=len(cohort),
     finished_at=datetime.now(timezone.utc).isoformat(), scope='test-name metadata only; no tests executed'))
print(json.dumps(dict(returncode=code, diagnostic_error=error, listing='metadata_listing.log')))
raise SystemExit(code if code else (1 if error else 0))
