"""Persist the actual cleanup child's wait status before the outer tool returns.

Owner: PEER-COLLAB.4.3.2.2.2.3.37.2. Preflight precedes any child launch.
This bounded wrapper does not fix the generic dispatcher-completion issue .36.
"""
from pathlib import Path
import argparse
import json
import subprocess
import sys
import tempfile
import os

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache

ROOT, OUT = cache.ROOT, cache.OUT
SOURCE = Path(cache.__file__).resolve()
COMMAND = ['python3', '-B', 'scripts/project_env.py', 'python3', '-B',
           SOURCE.relative_to(ROOT).as_posix(), 'retire', '--confirm']


def run(output, command, source, expected_hash):
    # In particular, no positional extraction from command and no Popen until
    # source identity and all exclusive destinations have qualified.
    assert cache.digest(source) == expected_hash, 'source differs from frozen manifest'
    assert all(not (output / name).exists() for name in (
        'retire.log', 'retire_launch.json', 'retire_child_result.json', 'retire_intent.json'))
    with (output / 'retire.log').open('xb') as log:
        child = subprocess.Popen(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
        launch = dict(command=command, driver_pid=os.getpid(), child_pid=child.pid,
                      started_at=cache.now(), cache_sha256=expected_hash)
        cache.save(output / 'retire_launch.json', launch)
        status = child.wait()
        log.flush()
        os.fsync(log.fileno())
    result = dict(**launch, finished_at=cache.now(), native_child_exit=status)
    cache.save(output / 'retire_child_result.json', result)
    return result


def controls():
    home = Path(tempfile.mkdtemp(prefix='driver-controls-', dir=OUT))
    results = []
    for status in (0, 7):
        output = home / ('exit-' + str(status))
        output.mkdir()
        command = [sys.executable, '-B', '-c', 'import sys; print("native wait control"); sys.exit(' + str(status) + ')']
        result = run(output, command, SOURCE, cache.digest(SOURCE))
        assert result['native_child_exit'] == status
        assert json.loads((output / 'retire_child_result.json').read_text()) == result
        assert (output / 'retire.log').read_text() == 'native wait control\n'
        results.append(dict(control='native exit ' + str(status), actual_child_exit=status))
    for kind in ('missing_source', 'wrong_hash', 'existing_output'):
        output = home / kind
        output.mkdir()
        marker = output / 'forbidden-child'
        command = [sys.executable, '-B', '-c', 'from pathlib import Path; Path(' + repr(str(marker)) + ').write_text("unexpected")']
        if kind == 'existing_output':
            (output / 'retire_launch.json').write_text('preserved earlier launch')
        try:
            run(output, command, home / 'missing.py' if kind == 'missing_source' else SOURCE,
                'wrong' if kind == 'wrong_hash' else cache.digest(SOURCE))
        except (AssertionError, FileNotFoundError):
            assert not marker.exists() and not (output / 'retire.log').exists()
            results.append(dict(control=kind, refused_before_spawn=True))
        else:
            raise AssertionError('pre-spawn control missed: ' + kind)
    report = dict(returncode=0, fixture_root=home.relative_to(ROOT).as_posix(),
                  scope='two real native wait statuses and three pre-spawn refusals; no real cleanup',
                  results=results, producer_sha256=cache.digest(Path(__file__)))
    cache.save(OUT / 'driver_controls.json', report)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    if args.self_test:
        result = controls()
    else:
        meta = json.loads((OUT / 'manifest.json').read_text())
        assert meta['candidates'] == ['target/debug/deps']
        result = run(OUT, COMMAND, SOURCE, meta['producer_sha256'])
    print(json.dumps(result, indent=2))
    if not args.self_test:
        sys.exit(result['native_child_exit'])


if __name__ == '__main__':
    main()
