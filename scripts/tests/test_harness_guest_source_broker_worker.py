"""Real fixed CLI slots plus injected main lifecycle; no Node/query/VM/provider."""
from contextlib import redirect_stderr,contextmanager
import io
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch, Mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_source_broker_worker as worker
from test_harness_guest_broker_inputs import sources
from test_harness_guest_input_capsule import pair
import harness_private_store as store

@contextmanager
def reply_pipe():
    reader,writer = os.pipe()
    with os.fdopen(reader,'rb',buffering=0) as read,os.fdopen(writer,'wb',buffering=0) as write:
        yield read,write


class GuestSourceBrokerWorkerControls(unittest.TestCase):
    def test_fixed_CLI_flags_pipe_extra_args_and_original_family_only(self):
        script = Path(worker.__file__).resolve()
        for flags, args, status in ((['-I', '-B', '-S'], [], 1), (['-B'], [], 2),
                                     (['-I', '-B', '-S'], ['foreign'], 2)):
            result = subprocess.run([sys.executable, *flags, str(script), *args],
                input=b'not sockets', stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=3)
            self.assertEqual(result.returncode, status)
            self.assertEqual(result.stdout, b'')
            self.assertNotIn(b'Traceback', result.stderr)
        with sources() as (value, work, _, _):
            value['provider']['profile'] = work.relative+'/missing-source-provider.json'
            self.assertFalse((store.ROOT/value['provider']['profile']).exists())
            legacy = {key: item for key, item in value.items() if key != 'provider'}
            legacy.update(protocol=1, kind='prepare_guest')
            for message in (value, legacy):
                with pair() as (control, parent), pair() as (bridge, peer),reply_pipe() as (read_reply,write_reply):
                    parent.settimeout(3); peer.settimeout(3)
                    child = subprocess.Popen([sys.executable, '-I', '-B', '-S', str(script)],
                        stdin=control, stdout=bridge, stderr=read_reply)
                    control.close(); bridge.close();read_reply.close()
                    try:
                        payload = json.dumps(message).encode()
                        parent.sendall(len(payload).to_bytes(4, 'big')+payload)
                        _, diagnostic = child.communicate(timeout=3)
                        self.assertEqual(child.returncode, 1)
                        self.assertIsNone(diagnostic)  # fixed read-only reply role carries no diagnostics
                        self.assertEqual(parent.recv(1), b'')
                        self.assertEqual(peer.recv(1), b'')  # no source bytes/rights
                    finally:
                        if child.poll() is None: child.kill(); child.communicate()

    def test_actual_control_alias_refuses_without_exit_time_stdout_error(self):
        script = Path(worker.__file__).resolve()
        with pair() as (shared, parent),reply_pipe() as (read_reply,write_reply):
            parent.settimeout(3)
            child = subprocess.Popen([sys.executable, '-I', '-B', '-S', str(script)],
                stdin=shared, stdout=shared, stderr=read_reply)
            shared.close();read_reply.close()
            try:
                _, diagnostic = child.communicate(timeout=3)
                self.assertEqual(child.returncode, 1)  # not stdout finalization exit120
                self.assertIsNone(diagnostic)
                self.assertEqual(parent.recv(1), b'')
            finally:
                if child.poll() is None: child.kill(); child.communicate()

    def test_main_detaches_same_fd_wrapper_on_success_or_error_keeps_physical_owner(self):
        # Entry inventory uses isolated/native controls; this flow owns extra test FDs.
        # Stdio constructor selection/flow is injected; descriptor ownership is
        # actual. The separate CLI controls exercise native fixed slots0/1.
        for failure in (False, True):
            with self.subTest(failure=failure), pair() as (control, _), pair() as (bridge, peer):
                borrowed = socket.socket(fileno=bridge.fileno())  # no descriptor duplicate
                identity = os.fstat(bridge.fileno())
                options = {'side_effect': store.Refused('controlled refusal')} if failure else \
                          {'return_value': 'parent_closed'}
                reply = Mock(spec=worker.GuestReplyReader)
                with patch.object(worker.socket, 'socket', side_effect=[borrowed, control]), \
                        patch.object(worker, 'require_fixed_stdio'), \
                        patch.object(worker.GuestReplyReader,'from_stdio',return_value=reply), \
                        patch.object(worker, 'run_execution', **options) as run, \
                        patch.object(worker.sys, 'argv', ['fixed']), \
                        patch.object(worker.sys, 'flags', SimpleNamespace(
                            isolated=1, no_site=1, ignore_environment=1)), \
                        patch.object(worker.sys, 'dont_write_bytecode', True), redirect_stderr(io.StringIO()):
                    self.assertEqual(worker.main(), 1 if failure else 0)
                    run.assert_called_once_with(control, source_bridge=borrowed,reply_reader=reply)
                reply.close.assert_called_once()
                self.assertEqual(borrowed.fileno(), -1)
                self.assertEqual(control.fileno(), -1)
                actual = os.fstat(bridge.fileno())
                self.assertEqual((identity.st_dev, identity.st_ino), (actual.st_dev, actual.st_ino))
                bridge.sendall(b'physical owner retained')
                self.assertEqual(peer.recv(64), b'physical owner retained')


if __name__ == '__main__':
    unittest.main()
