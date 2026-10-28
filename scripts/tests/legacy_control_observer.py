"""Selected native mapping only: observe original fixed control data readers.

Collection never proves safe rights receipt, peer origin, grants or cleanup.
Both receive implementations return only their own unchanged native result.
"""
import json
import os
from pathlib import Path
import runpy
import socket
import stat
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
             'pipe_data_bytes': 0, 'pipe_eofs': 0, 'main_exit': None}
    native_socket, native_pipe = socket.socket.recv, FixedDataControl.recv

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
                patch.object(FixedDataControl, 'recv', received_pipe):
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
