"""Build only the fixed Darwin test wait shim/probe into a fresh local directory."""
import json
import os
from pathlib import Path
import platform
import subprocess
import uuid

ROOT = Path(__file__).resolve().parents[2]


def build(*, negative=False):
    if type(negative) is not bool:
        raise TypeError('fixed instrument variant required')
    if platform.system() != 'Darwin' or platform.machine() != 'arm64':
        raise RuntimeError('native wait fault instrument qualified only for Darwin arm64')
    work = Path('target/native-wait-fault')/uuid.uuid4().hex
    (ROOT/work).mkdir(parents=True, mode=0o700)
    fd = os.open(ROOT/work/'fault-count', os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
    os.close(fd)
    commands = [
        ['clang', '-std=c11', '-Wall', '-Wextra', '-Werror', '-dynamiclib',
         'scripts/tests/native_wait_fault.c', '-o', str(work/'wait-fault.dylib')],
        ['clang', '-std=c11', '-Wall', '-Wextra', '-Werror',
         'scripts/tests/native_wait_fault_probe.c', '-o', str(work/'wait-probe')],
    ]
    if negative:
        commands[0].insert(1, '-DREASONBRAID_FAULT_PROBE_NEGATIVE')
    for index, command in enumerate(commands, 1):
        with (ROOT/work/f'compile-{index}.log').open('xb') as log:
            result = subprocess.run(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
        (ROOT/work/f'compile-{index}.json').write_text(
            json.dumps({'command': command, 'returncode': result.returncode})+'\n')
        if result.returncode:
            raise RuntimeError((ROOT/work/f'compile-{index}.log').read_text())
    return work


def environment(work):
    # Absolute dynamic-loader input is derived only at runtime; no persisted path.
    env = os.environ.copy()
    env['DYLD_INSERT_LIBRARIES'] = str(ROOT/work/'wait-fault.dylib')
    env['REASONBRAID_WAIT_FAULT_ARM'] = str(work/'fault-arm')
    env['REASONBRAID_WAIT_FAULT_COUNT'] = str(work/'fault-count')
    return env
