"""Run the public complete documentation build on frozen DOC0304 inputs."""
from datetime import datetime, timezone
from pathlib import Path
import json
import os
import runpy
import shutil
import subprocess
import time

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/confirmation/reference'
VERIFY = ROOT / 'docs/tasks/artifacts/peer-collab/prune_window_reference_verify.py'


def main():
    check = runpy.run_path(str(VERIFY))
    bank = json.loads((OUT / 'inputs.json').read_text())
    check['verify_inputs'](bank)
    assert not (OUT / 'docs_result.json').exists() and not (OUT / 'docs.log').exists()
    environment = dict(os.environ, **bank['environment'])
    environment.pop('CARGO_BUILD_TARGET', None)
    cohort = {}
    error = None
    started = time.monotonic()
    with (OUT / 'docs.log').open('wb') as log:
        child = subprocess.Popen(['make', 'docs'], cwd=ROOT, env=environment,
                                 stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        record = dict(driver_pid=os.getpid(), child_pid=child.pid, command=['make', 'docs'],
                      started_at=datetime.now(timezone.utc).isoformat(), environment=bank['environment'],
                      bank=check['pin']((OUT / 'inputs.json').read_bytes()))
        (OUT / 'started.json').write_text(json.dumps(record, indent=2) + '\n')
        try:
            while True:
                snapshot = subprocess.run(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='],
                                          capture_output=True, text=True, check=True)
                rows = [line.split(None, 10) for line in snapshot.stdout.splitlines()]
                assert any(int(row[0]) == os.getpid() for row in rows)
                ids = {os.getpid(), child.pid}
                while True:
                    expanded = ids | {int(row[0]) for row in rows if int(row[1]) in ids}
                    if expanded == ids:
                        break
                    ids = expanded
                for row in rows:
                    if int(row[0]) in ids:
                        cohort[f'{row[0]}:{" ".join(row[3:8])}'] = row
                (OUT / 'native_cohort.json').write_text(json.dumps(cohort, indent=2) + '\n')
                if child.poll() is not None:
                    break
                time.sleep(5)
        except BaseException as caught:
            error = repr(caught)
        finally:
            code = child.wait()
    check['verify_inputs'](bank)
    receipt = dict(returncode=code, command=['make', 'docs'], diagnostic_error=error,
                   elapsed_seconds=time.monotonic() - started,
                   raw=check['pin']((OUT / 'docs.log').read_bytes()),
                   finished_at=datetime.now(timezone.utc).isoformat())
    (OUT / 'docs_result.json').write_text(json.dumps(receipt, indent=2) + '\n')
    if code == 0 and error is None:
        source = check['manifest'](ROOT / 'target/api-reference-build/doc')
        publication = check['manifest'](ROOT / 'docs/book/book/api')
        book = check['manifest'](ROOT / 'docs/book/book')
        manifests = {label: {name: check['pin'](raw) for name, raw in files.items()}
                     for label, files in [('source', source), ('publication', publication), ('book', book)]}
        (OUT / 'artifact_manifests.json').write_text(json.dumps(manifests, indent=2) + '\n')
        shutil.copytree(ROOT / 'docs/book/book', OUT / 'artifact')
        assert check['manifest'](OUT / 'artifact') == book
    print(json.dumps(receipt), flush=True)
    return code if code else (1 if error else 0)


if __name__ == '__main__':
    raise SystemExit(main())
