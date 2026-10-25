"""Verify sampled native documentation-build closure and writer-lock release."""
from pathlib import Path
import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/confirmation/reference'


def main():
    receipt = json.loads((OUT / 'docs_result.json').read_text())
    tool = json.loads((OUT / 'docs_tool_result.json').read_text())
    assert receipt['returncode'] == tool['exit_code'] == 0 and tool['consumed'] is True
    assert receipt['diagnostic_error'] is None
    cohort = json.loads((OUT / 'native_cohort.json').read_text())
    snapshot = subprocess.run(['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='],
                              capture_output=True, text=True, check=True)
    (OUT / 'closure_ps.txt').write_text(snapshot.stdout)
    rows = [line.split(None, 10) for line in snapshot.stdout.splitlines()]
    assert any(int(row[0]) == os.getpid() for row in rows)
    live = {f'{row[0]}:{" ".join(row[3:8])}' for row in rows}
    remaining = sorted(set(cohort) & live)
    assert not remaining, remaining
    path = Path(__file__).resolve()
    with path.open('rb') as known:
        result = subprocess.run(['lsof', '-a', '-p', str(os.getpid()), '-d', str(known.fileno()), '-Fn'],
                                capture_output=True, text=True, check=True)
        (OUT / 'closure_known_fd.txt').write_text(result.stdout)
        assert f'p{os.getpid()}\n' in result.stdout and f'n{path}\n' in result.stdout
    assert not (ROOT / 'target/api-reference-build/.xtask-api.lock').exists()
    report = dict(returncode=0, sampled_identities_absent=len(cohort), remaining=remaining,
                  own_ps_visible=True, known_repo_file_visible=True, writer_lock_absent=True,
                  scope='sampled identities and writer-lock closure; no exhaustive process-history claim')
    (OUT / 'native_closed.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
