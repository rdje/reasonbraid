"""R0758: run the public checked-window suites and retain raw descriptors before removal.

This observer never changes the runner or its cleanup policy. Native process
samples are a declared observed cohort, not an exhaustive process-history proof.
"""
from datetime import datetime, timezone
from pathlib import Path
import argparse
import hashlib
import json
import os
import subprocess
import time
import sys

import prune_window_expectation_custody as expectations

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/repair/native'

def save(name, value):
    (OUT / name).write_text(json.dumps(value, indent=2) + '\n')

def pin(path):
    data = path.read_bytes()
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def run():
    BANK = json.loads((OUT.parent / ('inputs_qualified.json' if (OUT.parent / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())
    expectations.verify_bank(ROOT, BANK)
    EXPECTED_ENVIRONMENT = BANK.get('verification_environment', {})
    assert all(os.environ.get(key) == value for key, value in EXPECTED_ENVIRONMENT.items())
    BEFORE = set(json.loads((OUT / 'before_runs.json').read_text()))
    for name, expected in BANK['inputs'].items():
        assert pin(ROOT / name) == expected, name
    for name, expected in BANK['historical_producers'].items():
        assert pin(ROOT / name) == expected, name

    for name, expected in BANK['producers'].items():
        assert pin(ROOT / name) == expected, name
    command = ['bash', 'scripts/run_pg_tests.sh', *[row['suite'] for row in BANK['expected_suites']]]
    environment = dict(os.environ, RB_DEMO='0')
    for name in ('pg.log', 'started.json', 'result.json'):
        assert not (OUT / name).exists(), 'retain the existing run before a separately owned replay'
    streams = {}
    receipts = []
    cohort = {}
    cluster = None
    error = None
    with (OUT / 'pg.log').open('wb') as output:
        process = subprocess.Popen(command, cwd=ROOT, env=environment, stdout=output,
                                   stderr=subprocess.STDOUT, start_new_session=True)
        save('started.json', dict(driver_pid=os.getpid(), runner_pid=process.pid,
             command=command, RB_DEMO='0', verification_environment={key: os.environ.get(key) for key in EXPECTED_ENVIRONMENT}, started_at=datetime.now(timezone.utc).isoformat(),
             driver_source=pin(Path(__file__))))
        sample_at = 0
        try:
            while True:
                candidates = [p for p in (ROOT / 'target/pg-tests').glob('run-*') if p.name not in BEFORE]
                assert len(candidates) <= 1, 'ambiguous new cluster; do not invent ownership'
                if candidates:
                    if cluster is None:
                        cluster = candidates[0]
                    assert cluster == candidates[0], 'cluster identity changed'
                if cluster is not None:
                    try:
                        receipt = json.loads((cluster / 'runner.json').read_text())
                    except FileNotFoundError:
                        receipt = None
                    if receipt is not None and (not receipts or receipt != receipts[-1]['receipt']):
                        receipts.append(dict(observed_at=datetime.now(timezone.utc).isoformat(), receipt=receipt))
                        save('receipt_history.json', receipts)
                    for path in cluster.glob('command-*.log'):
                        if path.name not in streams:
                            try:
                                streams[path.name] = path.open('rb')
                            except FileNotFoundError:
                                pass
                if time.monotonic() >= sample_at:
                    sampled = subprocess.run(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='],
                                             capture_output=True, text=True, check=True)
                    rows = [line.split(None, 10) for line in sampled.stdout.splitlines()]
                    ids = {os.getpid(), process.pid}
                    if receipts:
                        ids.update(receipts[-1]['receipt'].get(k) for k in ('postgres_pid', 'command_pid'))
                    ids.discard(None)
                    while True:
                        expanded = ids | {int(row[0]) for row in rows if int(row[1]) in ids}
                        if expanded == ids:
                            break
                        ids = expanded
                    for row in rows:
                        if int(row[0]) in ids:
                            cohort[f'{row[0]}:{" ".join(row[3:8])}'] = row
                    save('native_cohort.json', cohort)
                    sample_at = time.monotonic() + 5
                if process.poll() is not None:
                    break
                time.sleep(0.05)
        except BaseException as caught:
            # Preserve the diagnostic failure; consume the authorized gate normally.
            error = repr(caught)
        finally:
            code = process.wait()
            raw = {}
            for name, stream in streams.items():
                try:
                    data = stream.read()
                    path = OUT / name
                    path.write_bytes(data)
                    raw[name] = pin(path)
                finally:
                    stream.close()
            save('result.json', dict(public_returncode=code, diagnostic_error=error,
                 cluster=cluster.relative_to(ROOT).as_posix() if cluster else None,
                 raw_commands=raw, native_sampled_identities=len(cohort), outer=pin(OUT / 'pg.log'),
                 finished_at=datetime.now(timezone.utc).isoformat()))
    print(json.dumps(dict(public_returncode=code, diagnostic_error=error, captured=len(streams))))
    return code if code else (1 if error else 0)


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--expectations-only', metavar='target/FRESH/custody.json')
    args = parser.parse_args(arguments)
    try:
        if args.expectations_only is not None:
            print(json.dumps(expectations.prepare(ROOT, args.expectations_only), sort_keys=True))
            return 0
        return run()
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'checked-window collector refused: {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
