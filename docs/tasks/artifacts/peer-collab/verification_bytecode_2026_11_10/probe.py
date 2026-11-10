"""Controlled actual unittest-runner cache diagnostic; no product qualification."""
import hashlib
import json
import os
from pathlib import Path
import py_compile
import subprocess
import sys
import tempfile


def main():
    if sys.argv[1:] not in ([], ['--expect-repaired']):
        raise SystemExit('use --expect-repaired only after canonical lookup repair')
    repaired = bool(sys.argv[1:])
    root = Path(__file__).resolve().parents[5]
    assert (root / 'Cargo.toml').is_file() and (root / 'migrations').is_dir()
    base = root / 'target/verification-bytecode_2026-11-10'
    base.mkdir(mode=0o700, exist_ok=True)
    assert not base.is_symlink() and base.stat().st_dev == root.stat().st_dev
    assert not (base / '.git').exists()
    capture = Path(tempfile.mkdtemp(prefix='capture-', dir=base))
    source = capture / 'test_cache_case.py'
    old = b'import unittest\nclass Case(unittest.TestCase):\n    def test_current_source(self): self.assertEqual(1, 1)\n'
    new = old.replace(b'assertEqual(1, 1)', b'assertEqual(1, 2)')
    assert len(old) == len(new) and old != new
    source.write_bytes(old)
    (capture / 'original-test.py').write_bytes(old)
    before = source.stat()
    adjacent = capture / '__pycache__'
    adjacent.mkdir(mode=0o700)
    bytecode = adjacent / ('test_cache_case.' + sys.implementation.cache_tag + '.pyc')
    py_compile.compile(str(source), cfile=str(bytecode), dfile='test_cache_case.py', doraise=True,
                       invalidation_mode=py_compile.PycInvalidationMode.TIMESTAMP)
    source.write_bytes(new)
    os.utime(source, ns=(before.st_atime_ns, before.st_mtime_ns))
    cache = capture / 'private-cache'
    cache.mkdir(mode=0o700)
    rows = []
    for name, flags in [('B_only', []), ('private_prefix', ['-X', 'pycache_prefix=' + str(cache)])]:
        command = [sys.executable, '-B', str(root / 'scripts/project_env.py'),
                   sys.executable, '-B', *flags, str(root / 'scripts/run_python_tests.py'),
                   'discover', '-s', str(capture), '-p', source.name, '-v']
        result = subprocess.run(command, cwd=root, capture_output=True, text=True, timeout=20)
        (capture / (name + '.stdout')).write_text(result.stdout)
        (capture / (name + '.stderr')).write_text(result.stderr)
        rows.append({'case': name, 'returncode': result.returncode,
                     'stdout': result.stdout, 'stderr': result.stderr})
    record = {'scope': 'actual runner on controlled synthetic test only; no historical attribution',
              'expected_repaired': repaired,
              'capture': capture.relative_to(root).as_posix(),
              'source_sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
              'old_source_sha256': hashlib.sha256(old).hexdigest(),
              'bytecode_sha256': hashlib.sha256(bytecode.read_bytes()).hexdigest(),
              'bytecode_path': bytecode.relative_to(root).as_posix(),
              'runner_sha256': hashlib.sha256((root / 'scripts/run_python_tests.py').read_bytes()).hexdigest(),
              'project_env_sha256': hashlib.sha256((root / 'scripts/project_env.py').read_bytes()).hexdigest(),
              'python_version': sys.version,
              'same_extent_mtime': source.stat().st_size == before.st_size and source.stat().st_mtime_ns == before.st_mtime_ns,
              'private_prefix_empty': not list(cache.iterdir()), 'results': rows}
    (capture / 'result.json').write_text(json.dumps(record, indent=2) + '\n')
    print(json.dumps(record, sort_keys=True))
    assert record['same_extent_mtime'] and record['private_prefix_empty']
    if repaired:
        assert rows[0]['returncode'] == 1 and 'FAILED (failures=1)' in rows[0]['stderr']
        assert 'IMMEDIATE failure:' in rows[0]['stderr'] and '1 != 2' in rows[0]['stderr']
    else:
        assert rows[0]['returncode'] == 0 and 'Ran 1 test' in rows[0]['stderr'] and '\nOK\n' in rows[0]['stderr']
    assert rows[1]['returncode'] == 1 and 'FAILED (failures=1)' in rows[1]['stderr']
    assert 'IMMEDIATE failure:' in rows[1]['stderr'] and '1 != 2' in rows[1]['stderr']


if __name__ == '__main__':
    main()
