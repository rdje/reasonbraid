#!/usr/bin/env python3
"""Build the fixed native FD owner under ignored ABI/source-derived storage."""
import fcntl
import argparse
import hashlib
import json
import os
from pathlib import Path
import shlex
import stat
import subprocess
import sys
import sysconfig
import tempfile
import time

from harness_native_file import artifact, identity

ROOT = Path(__file__).resolve().parents[1]
from harness_owned_child import available, exited_unreaped, kill_and_reap
import harness_private_store as store


def directory(root, path):
    current = root
    for part in path.relative_to(root).parts:
        current /= part
        if not os.path.lexists(current):
            current.mkdir(mode=0o700)
        info = current.lstat()
        if (not stat.S_ISDIR(info.st_mode) or info.st_dev != root.stat().st_dev
                or info.st_uid != os.geteuid() or info.st_mode & 0o022
                or os.path.lexists(current / '.git')):
            raise ValueError('owned local native build directory required')
        with store.Directory.root(root) as original, original.walk(current.relative_to(root).as_posix()) as held:
            held.check()
    return current


def run_compiler(command, root, env, log):
    available()
    child = subprocess.Popen(command, cwd=root, env=env, stdout=log,
                             stderr=subprocess.STDOUT, start_new_session=True)
    primary = cleanup_error = None
    try:
        end = time.monotonic() + 60
        while not exited_unreaped(child):
            if time.monotonic() >= end:
                raise TimeoutError('native compiler exceeded its build window')
            time.sleep(0.02)
    except BaseException as error:
        primary = error
    finally:
        while child.returncode is None:
            try:
                kill_and_reap(child, grace=0)
            except BaseException as error:
                if cleanup_error is None:
                    cleanup_error = error
    if primary is not None and cleanup_error is not None:
        raise BaseExceptionGroup('native compiler and cleanup failed', [primary, cleanup_error])
    if primary is not None:
        raise primary
    if cleanup_error is not None:
        raise cleanup_error
    return child.returncode


def lock_file(path, root):
    # Native stdio ownership also covers interruption before context registration.
    try:
        handle = path.open('x+b')
        os.fchmod(handle.fileno(), 0o600)
        return handle
    except FileExistsError:
        info = path.lstat()
        if (not stat.S_ISREG(info.st_mode) or info.st_dev != root.stat().st_dev
                or info.st_uid != os.geteuid() or info.st_nlink != 1 or info.st_mode & 0o077):
            raise ValueError('private native build lock required')
        return path.open('rb')


def prepare(root=ROOT, env=None):
    # The portable launcher also serves repositories without this product helper.
    if not (root / 'scripts/harness_native_owned_fd.c').exists():
        return None
    key, abi, destination = identity(root)
    directory(root, destination.parent)
    lock_path = destination.parent / 'build.lock'
    with lock_file(lock_path, root) as lock:
        held, named = os.fstat(lock.fileno()), lock_path.lstat()
        if ((held.st_dev, held.st_ino) != (named.st_dev, named.st_ino)
                or not stat.S_ISREG(held.st_mode) or held.st_dev != root.stat().st_dev
                or held.st_uid != os.geteuid() or held.st_nlink != 1 or held.st_mode & 0o077):
            raise ValueError('same private native build lock required')
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            return artifact(root)
        except (OSError, ValueError, json.JSONDecodeError):
            pass
        with tempfile.TemporaryDirectory(prefix='compile-', dir=destination.parent) as scratch:
            output = Path(scratch) / destination.name
            compiler = shlex.split(sysconfig.get_config_var('CC') or 'cc')
            command = [*compiler, '-std=c11', '-Wall', '-Wextra', '-Werror', '-fPIC', '-shared',
                       '-I' + sysconfig.get_path('include'), 'scripts/harness_native_owned_fd.c',
                       '-o', str(output.relative_to(root))]
            if sys.platform == 'darwin':
                command[1:1] = ['-undefined', 'dynamic_lookup']
            compiler_env = dict(os.environ if env is None else env)
            for store_name in ('TMPDIR', 'TMP', 'TEMP'):
                compiler_env[store_name] = str(directory(root, destination.parent / 'tool-tmp'))
            compiler_env['CLANG_MODULE_CACHE_PATH'] = str(directory(root, destination.parent / 'tool-cache'))
            started = time.monotonic()
            with (destination.parent / 'compile.log').open('wb') as log:
                code = run_compiler(command, root, compiler_env, log)
            (destination.parent / 'compile.receipt.json').write_text(json.dumps({
                'command': command, 'exit_code': code,
                'elapsed_seconds': time.monotonic() - started,
                'external_inputs': 'installed C compiler and matching Python headers, read-only',
            }, sort_keys=True) + '\n')
            if code:
                raise ValueError('native file owner compilation failed; see ' +
                                 str((destination.parent / 'compile.log').relative_to(root)))
            if identity(root)[0] != key:
                raise ValueError('native inputs changed during compilation')
            raw = output.read_bytes()
            record = {'version': 1, 'source_id': key, 'abi': abi,
                      'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}
            manifest = Path(scratch) / 'build.json'
            manifest.write_text(json.dumps(record, sort_keys=True) + '\n')
            os.chmod(output, 0o700)
            os.chmod(manifest, 0o600)
            os.replace(output, destination)
            os.replace(manifest, destination.parent / 'build.json')
            return artifact(root)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quiet', action='store_true')
    args = parser.parse_args()
    result = prepare()
    if result is not None and not args.quiet:
        print(result.relative_to(ROOT))
