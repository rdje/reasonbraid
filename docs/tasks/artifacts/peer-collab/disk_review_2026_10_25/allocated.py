"""One-pass allocated KiB census with durable native child status and raw output.

The earlier sequential attempt lost its outer tool status; its report appeared
later and is retained separately. This independent measurement counts hardlinks
once within the single project traversal. Volume
totals are observations, not exclusive attribution of reclaimed bytes.
"""
from datetime import datetime, timezone
from pathlib import Path
import argparse
import hashlib
import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/disk_review_2026-10-25'
PATHS = ('.', 'target', 'target/debug', 'target/debug/deps', 'target/debug/incremental',
         'target/release', 'target/mutants-wt', 'target/harness-gateway-probes',
         'target/pg-tests', '.project-data', 'target/api-reference-build')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('phase', choices=('before_confirm', 'after'))
    phase = parser.parse_args().phase
    destination = OUT / ('allocated_' + phase + '.json')
    assert not destination.exists(), 'preserve the earlier snapshot'
    command = ['du', '-xk', '-d', '3', '.']
    raw = OUT / ('allocated_' + phase + '_du.log')
    errors = OUT / ('allocated_' + phase + '_du_stderr.log')
    started = datetime.now(timezone.utc).isoformat()
    with raw.open('xb') as stdout, errors.open('xb') as stderr:
        process = subprocess.Popen(command, cwd=ROOT, stdout=stdout, stderr=stderr)
        launch = dict(started_at=started, pid=process.pid, driver_pid=os.getpid(), command=command)
        (OUT / ('allocated_' + phase + '_launch.json')).write_text(json.dumps(launch, indent=2) + '\n')
        status = process.wait()
        stdout.flush()
        stderr.flush()
        os.fsync(stdout.fileno())
        os.fsync(stderr.fileno())
    with (OUT / ('allocated_' + phase + '_child_result.json')).open('x') as stream:
        json.dump(dict(**launch, finished_at=datetime.now(timezone.utc).isoformat(),
                       native_child_exit=status), stream, indent=2)
        stream.flush()
        os.fsync(stream.fileno())
    assert status == 0, errors.read_text()
    sizes = {}
    for line in raw.read_text().splitlines():
        size, path = line.split('\t', 1)
        name = Path(path).as_posix()
        assert name not in sizes, name
        sizes[name] = int(size)
    results = [dict(path=name, allocated_kib=sizes[name]) if name in sizes
               else dict(path=name, exists=False) for name in PATHS]
    assert all(name in sizes for name in ('.', 'target', *PATHS[2:5]))
    volume = subprocess.check_output(['df', '-k', '.'], cwd=ROOT, text=True)
    report = dict(observed_at=datetime.now(timezone.utc).isoformat(), allocated_du=results,
                  volume_df=volume, native_child_exit=status, command=command,
                  raw_sha256=hashlib.sha256(raw.read_bytes()).hexdigest(),
                  scope='allocated KiB; hardlinks counted once across one project traversal; observed volume totals, no exclusive reclaimed-byte attribution')
    with destination.open('x') as stream:
        json.dump(report, stream, indent=2)
        stream.write('\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
