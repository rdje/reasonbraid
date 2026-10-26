"""Actual small protected guest preparation and parent sockets; no VM/model."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_worker as worker
import harness_private_store as store
from test_harness_guest_session import inputs
from test_harness_guest_worker import offer
from test_harness_worker_control import read


def send(parent, value):
    data = json.dumps(value).encode()
    parent.sendall(len(data).to_bytes(4, 'big')+data)


def launch(channel):
    results = []
    def target():
        try:
            results.append(worker.run_preparation(channel))
        except BaseException as error:
            results.append(error)
    thread = threading.Thread(target=target, name='guest-bootstrap-control')
    thread.start()
    return thread, results


class GuestBootstrapControls(unittest.TestCase):
    def test_real_preparation_ready_then_EOF_or_extra_input_closes_original_without_execution(self):
        original = worker.GuestSession
        for ending in ('EOF', 'extra'):
            owners = []
            def prepare(*args, **kwargs):
                owner = original(*args, **kwargs)
                owners.append(owner)
                return owner
            with inputs() as (profile, artifacts, _), \
                    patch.object(worker, 'GuestSession', side_effect=prepare), \
                    patch.object(original, 'execute') as execute:
                channel, parent = socket.socketpair(); parent.settimeout(2)
                thread, results = launch(channel)
                try:
                    send(parent, offer(runtime_profile=profile, artifacts=artifacts))
                    ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                    self.assertEqual(ready, {'protocol': 1, 'kind': 'guest_ready',
                                             'scope_id': 'original-scope'})
                    self.assertEqual(len(owners), 1)
                    owner = owners[0]; owner.check()
                    fds = [owner._work.fd, *owner._fifos.values(), *owner._images.pass_fds]
                    if ending == 'EOF':
                        parent.close()
                    else:
                        parent.sendall(b'grant')
                    thread.join(timeout=2)
                    self.assertFalse(thread.is_alive())
                    self.assertEqual(results, ['parent_closed' if ending == 'EOF' else 'unexpected_input'])
                    self.assertTrue(owner._closed)
                    self.assertTrue(owner._qemu.closed)
                    self.assertEqual(channel.fileno(), -1)
                    for fd in fds:
                        with self.assertRaises(OSError):
                            os.fstat(fd)
                    execute.assert_not_called()
                finally:
                    parent.close(); thread.join()
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_original_worker_deadline_closes_preparation_without_execution(self):
        original = worker.GuestSession
        with inputs() as (profile, artifacts, _), patch.object(original, 'execute') as execute:
            channel, parent = socket.socketpair(); parent.settimeout(2)
            thread, results = launch(channel)
            try:
                send(parent, offer(runtime_profile=profile, artifacts=artifacts, lifetime_ms=1000))
                ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                self.assertEqual(ready['kind'], 'guest_ready')
                thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(results, ['deadline'])
                self.assertEqual(parent.recv(1), b'')
                execute.assert_not_called()
            finally:
                parent.close(); thread.join()

    def test_parent_loss_cancels_blocked_original_preparation_and_joins(self):
        entered = threading.Event(); observed = []
        def preparing(*args, **kwargs):
            entered.set()
            limit = time.monotonic()+2
            while not kwargs['cancel']() and time.monotonic() < limit:
                threading.Event().wait(0.01)
            observed.append(kwargs['cancel']())
            raise store.Refused('synthetic cooperative preparation cancelled')
        with patch.object(worker, 'GuestSession', side_effect=preparing):
            channel, parent = socket.socketpair()
            thread, results = launch(channel)
            try:
                send(parent, offer())
                self.assertTrue(entered.wait(2))
                parent.close(); thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(observed, [True])
                self.assertIsInstance(results[0], store.Refused)
                self.assertEqual(channel.fileno(), -1)
            finally:
                parent.close(); thread.join()
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_invalid_offer_closes_original_channel_without_preparing(self):
        with patch.object(worker, 'GuestSession') as prepare:
            channel, parent = socket.socketpair()
            thread, results = launch(channel)
            try:
                send(parent, {})
                thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertIsInstance(results[0], store.Refused)
                self.assertEqual(channel.fileno(), -1)
                prepare.assert_not_called()
            finally:
                parent.close(); thread.join()

    def test_frame_wait_cannot_renew_worker_preparation_lifetime(self):
        channel, parent = socket.socketpair()
        with channel, parent, patch.object(worker, 'read_offer', return_value=worker.GuestPrepareOffer(
                'original', 'target/profile.json', 'target/artifacts', 1, 1000)), \
                patch.object(worker.time, 'monotonic', side_effect=[100.0, 102.0]), \
                patch.object(worker, 'GuestSession') as prepare, \
                patch.object(worker, 'ParentWatch') as watcher:
            with self.assertRaises(store.Refused):
                worker.run_preparation(channel)
            prepare.assert_not_called(); watcher.assert_not_called()
            self.assertEqual(channel.fileno(), -1)

    def test_fixed_CLI_requires_isolated_flags_and_an_actual_anonymous_socket(self):
        script = Path('scripts/harness_guest_worker.py')
        for flags, status, message in ((['-B'], 2, b'fixed isolated private guest worker required\n'),
                (['-B', '-I', '-S'], 1, b'fixed private guest preparation refused\n')):
            result = subprocess.run([sys.executable, *flags, str(script)], stdin=subprocess.DEVNULL,
                                    stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=3)
            self.assertEqual(result.returncode, status)
            self.assertEqual(result.stdout, b'')
            self.assertEqual(result.stderr, message)


if __name__ == '__main__':
    unittest.main()
