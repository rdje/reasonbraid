"""Run sequential strict lint, full server library and formatting on frozen R0758."""
from datetime import datetime, timezone
from pathlib import Path
import hashlib
import json
import os
import subprocess
import time

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/repair'


def pin(path):
    data = path.read_bytes()
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def verify(bank):
    for field in ('inputs', 'historical_producers', 'producers'):
        for name, expected in bank[field].items():
            assert pin(ROOT / name) == expected, name
    source = bank['source_identity']
    assert pin(ROOT / source['path']) == {key: source[key] for key in ('bytes', 'sha256')}


def main():
    bank = json.loads((OUT / ('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())
    expected_environment = bank.get('verification_environment', {})
    assert all(os.environ.get(key) == value for key, value in expected_environment.items())
    assert json.loads((OUT / 'source_identity.json').read_text())['returncode'] == 0
    commands = [
        ('strict_clippy', ['cargo', 'clippy', '--locked', '-p', 'reasonbraid-server', '--all-targets', '--', '-D', 'warnings']),
        ('library', ['cargo', 'test', '--locked', '-p', 'reasonbraid-server', '--lib']),
        ('fmt', ['cargo', 'fmt', '--all', '--', '--check']),
    ]
    assert not (OUT / 'rust_gates.json').exists(), 'preserve existing gate attempt'
    assert all(not (OUT / (name + '.log')).exists() for name, _ in commands)
    results = []
    def save():
        (OUT / 'rust_gates.json').write_text(json.dumps(results, indent=2) + '\n')
    for name, command in commands:
        verify(bank)
        row = dict(gate=name, argv=command, driver_pid=os.getpid(), state='running',
                   started_at=datetime.now(timezone.utc).isoformat())
        row['environment'] = {key: os.environ.get(key) for key in expected_environment}
        results.append(row)
        save()
        started = time.monotonic()
        path = OUT / (name + '.log')
        with path.open('wb') as log:
            child = subprocess.Popen(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
            row['child_pid'] = child.pid
            save()
            code = child.wait()
        verify(bank)
        row.update(state='completed', returncode=code, elapsed_seconds=time.monotonic() - started,
                   finished_at=datetime.now(timezone.utc).isoformat(),
                   output=dict(path=path.relative_to(ROOT).as_posix(), **pin(path)))
        save()
        print(f'{name}: rc={code} elapsed={row["elapsed_seconds"]:.3f}s', flush=True)
        if code:
            return code
    print('all three fresh Rust gates consumed rc=0', flush=True)
    return 0


if __name__ == '__main__':
    import rust_gate_expected_sources as expectations
    raise SystemExit(expectations.window_entry(ROOT, OUT, main))
