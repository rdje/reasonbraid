"""Close observed metadata/build and PostgreSQL cohorts without deleting evidence."""
from pathlib import Path
import argparse
import errno
import json
import os
import socket
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'


def read(name):
    return json.loads((OUT / name).read_text())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--metadata-only', action='store_true')
    args = parser.parse_args()
    assert read('metadata_tool_result.json')['exit_code'] == read('metadata_result.json')['returncode'] == 0
    assert read('metadata_result.json')['diagnostic_error'] is None
    observed = read('metadata_cohort.json')
    if not args.metadata_only:
        completed = read('result.json')
        assert read('pg_tool_result.json')['exit_code'] == completed['public_returncode'] == 0
        assert completed['diagnostic_error'] is None
        observed.update(read('native_cohort.json'))
    sample = subprocess.run(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='],
                            capture_output=True, text=True, check=True)
    label = 'metadata' if args.metadata_only else 'native'
    (OUT / (label + '_closure_ps.txt')).write_text(sample.stdout)
    rows = [line.split(None, 10) for line in sample.stdout.splitlines()]
    assert any(int(row[0]) == os.getpid() for row in rows), 'ps must see its observer'
    live = {f'{row[0]}:{" ".join(row[3:8])}' for row in rows}
    assert not set(observed) & live, sorted(set(observed) & live)
    source = Path(__file__).resolve()
    with source.open('rb') as known:
        handles = subprocess.run(['lsof', '-a', '-p', str(os.getpid()), '-d', str(known.fileno()), '-Fn'],
                                 capture_output=True, text=True, check=True)
        (OUT / (label + '_closure_known_fd.txt')).write_text(handles.stdout)
        assert f'p{os.getpid()}\n' in handles.stdout and f'n{source}\n' in handles.stdout
    record = dict(returncode=0, sampled_identities_absent=len(observed), remaining=[],
                  own_ps_visible=True, known_repo_file_visible=True,
                  ps_returncode=sample.returncode, lsof_returncode=handles.returncode)
    if not args.metadata_only:
        cluster = ROOT / completed['cluster']
        assert not Path(completed['cluster']).is_absolute()
        assert cluster.parent == ROOT / 'target/pg-tests' and not cluster.is_symlink()
        history = read('receipt_history.json')
        running = [row['receipt'] for row in history if row['receipt'].get('state') == 'running']
        assert running and all(row['workspace'] == completed['cluster'] for row in running)
        receipt = running[-1]
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as connection:
            connection.settimeout(1)
            status = connection.connect_ex(('127.0.0.1', receipt['port']))
        assert status == errno.ECONNREFUSED
        assert not cluster.exists(), 'successful public runner must remove its own fixture'
        assert 'pg-tests: stopped and removed ' + completed['cluster'] in (OUT / 'pg.log').read_text()
        record.update(cluster=completed['cluster'], cluster_removed=True, port=receipt['port'],
                      port_connect_ex=status, observed_running_receipt=receipt)
    record['scope'] = 'sampled native cohorts absent with known-present visibility; no exhaustive process-history claim'
    (OUT / (label + '_closed.json')).write_text(json.dumps(record, indent=2) + '\n')
    print(json.dumps({key: value for key, value in record.items() if key != 'observed_running_receipt'}))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
