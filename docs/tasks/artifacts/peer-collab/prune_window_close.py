"""Close the DOC0302 intentionally failed native window baseline without deleting custody."""
import errno
import json
import os
from pathlib import Path
import socket
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/original'


def main():
    result = json.loads((OUT / 'result.json').read_text())
    tool = json.loads((OUT / 'driver_tool_result.json').read_text())
    assert result['public_returncode'] == tool['exit_code'] == 101
    assert result['diagnostic_error'] is None
    cluster = ROOT / result['cluster']
    assert cluster.parent == ROOT / 'target/pg-tests' and not cluster.is_symlink()
    assert cluster.stat().st_dev == ROOT.stat().st_dev
    receipt = json.loads((cluster / 'runner.json').read_text())
    assert receipt['state'] == 'stopped' and receipt['command_exit'] == 101
    assert receipt['workspace'] == result['cluster']
    history = json.loads((OUT / 'receipt_history.json').read_text())
    assert any(item['receipt'].get('postgres_pid') == receipt['postgres_pid']
               and item['receipt'].get('port') == receipt['port']
               and item['receipt'].get('state') == 'running' for item in history)
    observed = json.loads((OUT / 'native_cohort.json').read_text())
    snapshot = subprocess.run(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='],
                              capture_output=True, text=True, check=True)
    (OUT / 'closure_ps.txt').write_text(snapshot.stdout)
    rows = [line.split(None, 10) for line in snapshot.stdout.splitlines()]
    assert any(int(row[0]) == os.getpid() for row in rows), 'ps must see its observer'
    live = {f'{row[0]}:{" ".join(row[3:8])}' for row in rows}
    assert not set(observed) & live, sorted(set(observed) & live)
    path = Path(__file__).resolve()
    with path.open('rb') as known:
        projection = subprocess.run(['lsof', '-a', '-p', str(os.getpid()),
                                     '-d', str(known.fileno()), '-Fn'],
                                    capture_output=True, text=True, check=True)
        (OUT / 'closure_known_fd.txt').write_text(projection.stdout)
        assert f'p{os.getpid()}\n' in projection.stdout
        assert f'n{path}\n' in projection.stdout
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as connection:
        connection.settimeout(1)
        status = connection.connect_ex(('127.0.0.1', receipt['port']))
    assert status == errno.ECONNREFUSED, status
    assert cluster.is_dir() and not (cluster / 'data/postmaster.pid').exists()
    assert 'pg-tests: stopped; failure evidence retained in ' + result['cluster'] in (OUT / 'pg.log').read_text()
    record = {'returncode': 0, 'sampled_identities_absent': len(observed), 'remaining': [],
              'port': receipt['port'], 'port_connect_ex': status, 'cluster': result['cluster'],
              'retained_stopped_receipt': receipt, 'own_ps_visible': True,
              'known_repo_file_visible': True, 'ps_returncode': snapshot.returncode,
              'lsof_returncode': projection.returncode,
              'scope': 'sampled native identities absent and actual failed fixture stopped; no exhaustive process-history claim'}
    (OUT / 'native_closed.json').write_text(json.dumps(record, indent=2) + '\n')
    print(json.dumps({key: value for key, value in record.items() if key != 'retained_stopped_receipt'}))


if __name__ == '__main__':
    main()
