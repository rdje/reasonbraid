"""Owned native Python cache lookup diagnostic; no product/runtime permission."""
import hashlib
import json
import os
from pathlib import Path
import py_compile
import subprocess
import sys
import tempfile


def main():
    current = Path.cwd().resolve()
    root = next((path for path in (current, *current.parents)
                 if (path / 'rust-toolchain.toml').is_file()
                 and (path / 'Cargo.toml').is_file() and (path / 'migrations').is_dir()), None)
    if root is None:
        raise SystemExit('run from within the repository')
    base = root / 'target/mailbox-bytecode_2026-11-10'
    base.mkdir(parents=True, exist_ok=True)
    capture = Path(tempfile.mkdtemp(prefix='capture-', dir=base))
    source = capture / 'helper.py'
    old, new = b"VALUE = 'old'\n", b"VALUE = 'new'\n"
    assert len(old) == len(new)
    source.write_bytes(old)
    (capture / 'original-helper.py').write_bytes(old)
    before = source.stat()
    cache = capture / '__pycache__'
    cache.mkdir(mode=0o700)
    bytecode = cache / ('helper.' + sys.implementation.cache_tag + '.pyc')
    py_compile.compile(str(source), cfile=str(bytecode), dfile='helper.py', doraise=True,
                       invalidation_mode=py_compile.PycInvalidationMode.TIMESTAMP)
    source.write_bytes(new)
    os.utime(source, ns=(before.st_atime_ns, before.st_mtime_ns))
    private = capture / 'private-work'
    private.mkdir(mode=0o700)
    code = 'import sys; sys.path.insert(0,sys.argv[1]); import helper; print(helper.VALUE)'
    rows = []
    for name, flags in (('B_only', ['-I', '-B', '-S']),
                        ('private_prefix', ['-I', '-B', '-S', '-X', 'pycache_prefix=' + str(private / 'cache')])):
        result = subprocess.run([sys.executable, *flags, '-c', code, str(capture)],
                                cwd=private, capture_output=True, text=True, timeout=5)
        rows.append({'case': name, 'returncode': result.returncode,
                     'stdout': result.stdout, 'stderr': result.stderr})
    record = {'scope': 'controlled native bytecode lookup only; no product qualification',
              'capture': capture.relative_to(root).as_posix(), 'source_bytes': len(new),
              'current_source_sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
              'bytecode_sha256': hashlib.sha256(bytecode.read_bytes()).hexdigest(),
              'same_source_mtime_and_extent': source.stat().st_mtime_ns == before.st_mtime_ns and source.stat().st_size == before.st_size,
              'private_prefix_written': (private / 'cache').exists(), 'results': rows}
    (capture / 'result.json').write_text(json.dumps(record, indent=2) + '\n')
    print(json.dumps(record, sort_keys=True))
    assert all(row['returncode'] == 0 and not row['stderr'] for row in rows)
    assert rows[0]['stdout'] == 'old\n' and rows[1]['stdout'] == 'new\n'
    assert not record['private_prefix_written']


if __name__ == '__main__':
    main()
