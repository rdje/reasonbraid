"""Selected native mapping only: observe original fixed control data readers.

Collection never proves safe rights receipt, peer origin, grants or cleanup.
Both receive implementations return only their own unchanged native result.
"""
import array
import errno
import json
import os
from pathlib import Path
import runpy
import socket
import stat
import subprocess
import sys
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
from harness_data_control import FixedDataControl
import harness_private_store as store
from harness_runtime_profile import relative_path


def main():
    allowed = {str(ROOT/'scripts'/name) for name in (
        'harness_fixture_worker.py', 'harness_guest_worker.py',
        'harness_guest_broker_worker.py', 'harness_managed_fixture_worker.py',
        'harness_managed_guest_worker.py', 'harness_managed_guest_broker_worker.py')}
    if (len(sys.argv) != 6 or sys.argv[2:5] != ['-I', '-B', '-S']
            or sys.argv[5] not in allowed or not sys.flags.isolated
            or not sys.flags.no_site or not sys.flags.ignore_environment
            or not sys.dont_write_bytecode):
        raise store.Refused('fixed original legacy observation invocation required')
    destination, script = sys.argv[1], sys.argv[5]
    relative_path(destination)
    parent, _, name = destination.rpartition('/')
    if not parent or name != 'legacy-control-facts.json':
        raise store.Refused('fixed private legacy control observations required')
    state = {'stdin_socket': stat.S_ISSOCK(os.fstat(0).st_mode),
             'socket_data_bytes': 0, 'socket_eofs': 0,
             'pipe_data_bytes': 0, 'pipe_eofs': 0, 'main_exit': None,
             'factory_entries': 0, 'fifo_ends': 0, 'noninheritable_ends': 0,
             'exec_survivors': None, 'retired_rights_refused': False, 'observer_errors': []}
    native_socket, native_pipe = socket.socket.recv, FixedDataControl.recv
    native_factory = FixedDataControl.from_stdio

    def adopted(cls):
        control = native_factory()  # Exact original factory, unchanged result.
        state['factory_entries'] += 1
        try:
            fds = (control.fileno(), control.write_fileno())
            state['fifo_ends'] = sum(stat.S_ISFIFO(os.fstat(fd).st_mode) for fd in fds)
            state['noninheritable_ends'] = sum(not os.get_inheritable(fd) for fd in fds)
            # Observe only these exact held FDs, never a live/global FD census.
            # Ordinary exec explicitly omits a closing sweep and pass_fds. No
            # production FD/role/command constructor or cleanup receipt is added.
            code = """import os,sys
survivors=0
for raw in sys.argv[1:]:
    try: os.fstat(int(raw))
    except OSError as error:
        if error.errno!=9: raise
    else: survivors+=1
print(survivors)
"""
            result = subprocess.run([sys.executable, '-I', '-B', '-S', '-c', code,
                                     *map(str, fds)], cwd=ROOT, close_fds=False,
                                    capture_output=True, timeout=3)
            if result.returncode != 0:
                raise AssertionError('controlled exec observation failed')
            state['exec_survivors'] = int(result.stdout)
            # The original bootstrap socket is physically held, but both its
            # directions are retired. Try actual rights publication on it only
            # after original adoption, before any input/watcher/runtime actor.
            bootstrap = socket.socket(fileno=0)
            try:
                bootstrap.sendmsg([b'x'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                           array.array('i', [fds[0]]))])
            except OSError as error:
                state['retired_rights_refused'] = error.errno in (errno.EPIPE, errno.ENOTCONN)
            finally:
                bootstrap.detach()  # Borrowed stdin remains physically owned.
            control.check()
        except BaseException as error:
            state['observer_errors'].append(type(error).__name__)
        return control

    def received_socket(channel, *args, **kwargs):
        original = channel.fileno() == 0
        result = native_socket(channel, *args, **kwargs)
        if original:
            state['socket_data_bytes'] += len(result)
            if not result:
                state['socket_eofs'] += 1
        return result

    def received_pipe(channel, *args, **kwargs):
        result = native_pipe(channel, *args, **kwargs)
        state['pipe_data_bytes'] += len(result)
        if not result:
            state['pipe_eofs'] += 1
        return result

    sys.argv = [script]
    try:
        with patch.object(socket.socket, 'recv', received_socket), \
                patch.object(FixedDataControl, 'recv', received_pipe), \
                patch.object(FixedDataControl, 'from_stdio', classmethod(adopted)):
            runpy.run_path(script, run_name='__main__')
    except SystemExit as error:
        state['main_exit'] = error.code
        raise
    finally:
        # Original main and its joined parent/input scopes have unwound.
        with store.Directory.root() as root, root.walk(parent, private=True) as directory:
            directory.create_file(name, json.dumps(state).encode(), maximum=1024)


if __name__ == '__main__':
    main()
