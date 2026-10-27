"""Original broker preparation through real sockets/files/joined parent threads."""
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
import harness_guest_broker as codec
import harness_guest_broker_worker as worker
import harness_guest_session as session
import harness_private_store as store
from test_harness_guest_broker import offer
from test_harness_guest_broker_inputs import sources
from test_harness_worker_control import read


def send(parent, value):
    payload = json.dumps(value).encode()
    parent.sendall(len(payload).to_bytes(4, 'big')+payload)


def launch(channel):
    results = []
    def target():
        try:
            results.append(worker.run_preparation(channel))
        except BaseException as error:
            results.append(error)
    thread = threading.Thread(target=target, name='guest-broker-bootstrap-control')
    thread.start()
    return thread, results


class GuestBrokerWorkerControls(unittest.TestCase):
    def test_actual_fixed_broker_CLI_refuses_flags_pipe_and_legacy_family(self):
        script = Path(worker.__file__).resolve()
        for flags, extra, code in ((['-I','-B','-S'], [], 1),
                                  (['-B'], [], 2),
                                  (['-I','-B','-S'], ['untrusted'], 2)):
            result = subprocess.run([sys.executable,*flags,str(script),*extra],
                                    input=b'not a private socket',stdout=subprocess.PIPE,
                                    stderr=subprocess.PIPE,timeout=3)
            self.assertEqual(result.returncode,code)
            self.assertEqual(result.stdout,b'')
            self.assertNotIn(b'Traceback',result.stderr)
        with sources() as (value,work,_,_):
            value['provider']['profile'] = work.relative+'/missing-provider.json'
            self.assertFalse((store.ROOT/value['provider']['profile']).exists())
            legacy = {key:item for key,item in value.items() if key != 'provider'}
            legacy.update(protocol=1,kind='prepare_guest')
            for payload in (value,legacy):
                channel,parent = socket.socketpair(); parent.settimeout(3)
                child = subprocess.Popen([sys.executable,'-I','-B','-S',str(script)],
                                         stdin=channel,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
                channel.close()
                try:
                    send(parent,payload)
                    output,diagnostic = child.communicate(timeout=3)
                    self.assertEqual(child.returncode,1)
                    self.assertEqual(output,b'')
                    self.assertEqual(diagnostic,b'fixed private guest broker refused\n')
                    self.assertEqual(parent.recv(1),b'')
                finally:
                    parent.close()
                    if child.poll() is None:
                        child.kill(); child.communicate()

    def test_original_protected_ready_then_parent_EOF_or_extra_input_consumes_every_scope(self):
        original = worker.GuestBrokerInputs
        for ending in ('EOF', 'extra'):
            owners = []
            def prepare(*args, **kwargs):
                owner = original(*args, **kwargs); owners.append(owner); return owner
            with sources() as (value, work, _, _), \
                    patch.object(worker, 'GuestBrokerInputs', side_effect=prepare), \
                    patch.object(session.GuestSession, 'execute', side_effect=AssertionError('no VM')) as execute:
                channel, parent = socket.socketpair(); parent.settimeout(2)
                thread, results = launch(channel)
                try:
                    send(parent, value)
                    ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                    self.assertEqual(ready, {'protocol':2, 'kind':'guest_broker_ready',
                                             'scope_id':'original-scope'})
                    self.assertEqual(len(owners), 1)
                    owner = owners[0]; owner.check_preparation()
                    guest = owner.guest
                    fds = [owner.profile.fd, owner.certificate.fd, owner.reader._fd,
                           guest._work.fd, *guest._fifos.values(), *guest._images.pass_fds]
                    if ending == 'EOF':
                        parent.close()
                    else:
                        parent.sendall(b'not-an-execution-grant')
                    thread.join(timeout=2)
                    self.assertFalse(thread.is_alive())
                    self.assertEqual(results, ['parent_closed' if ending == 'EOF' else 'unexpected_input'])
                    self.assertTrue(owner._closed); self.assertTrue(guest._closed)
                    self.assertTrue(guest._qemu.closed)
                    self.assertEqual(channel.fileno(), -1)
                    for fd in fds:
                        with self.assertRaises(OSError):
                            os.fstat(fd)
                    self.assertTrue(work.read_file('certificate.pem').startswith(b'-----BEGIN CERTIFICATE-----'))
                    execute.assert_not_called()
                finally:
                    parent.close(); thread.join()
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_original_deadline_closes_preparation_without_execution(self):
        with sources() as (value, _, _, _), patch.object(session.GuestSession, 'execute') as execute:
            value['lifetime_ms'] = 1000
            value['provider']['lifetime_ms'] = 500
            channel, parent = socket.socketpair(); parent.settimeout(2)
            thread, results = launch(channel)
            try:
                send(parent, value)
                ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                self.assertEqual(ready['kind'], 'guest_broker_ready')
                thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(results, ['deadline'])
                self.assertEqual(parent.recv(1), b'')
                execute.assert_not_called()
            finally:
                parent.close(); thread.join()
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_parent_loss_cancels_blocked_input_preparation_and_joins_sole_watcher(self):
        entered = threading.Event(); observed = []
        def preparing(*args, **kwargs):
            entered.set()
            limit = time.monotonic()+2
            while not kwargs['cancel']() and time.monotonic() < limit:
                threading.Event().wait(0.01)
            observed.append(kwargs['cancel']())
            raise store.Refused('synthetic cooperative input cancellation')
        with patch.object(worker, 'GuestBrokerInputs', side_effect=preparing):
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

    def test_malformed_partial_and_oversized_frames_close_without_preparing(self):
        valid = json.dumps(offer()).encode()
        for data in (b'\0\0', (0).to_bytes(4,'big'), (4097).to_bytes(4,'big'),
                     len(valid).to_bytes(4,'big')+valid[:-1], b'\0\0\0\2{}'):
            with patch.object(worker, 'GuestBrokerInputs') as prepare, self.subTest(size=len(data)):
                channel, parent = socket.socketpair()
                thread, results = launch(channel)
                try:
                    parent.sendall(data); parent.shutdown(socket.SHUT_WR)
                    thread.join(timeout=2)
                    self.assertFalse(thread.is_alive())
                    self.assertIsInstance(results[0], store.Refused)
                    self.assertEqual(channel.fileno(), -1)
                    prepare.assert_not_called()
                finally:
                    parent.close(); thread.join()

    def test_first_read_wait_does_not_renew_original_lifetime(self):
        value = offer(); value['lifetime_ms'] = 1000; value['provider']['lifetime_ms'] = 500
        payload = json.dumps(value).encode()
        channel, parent = socket.socketpair()
        with channel, parent, patch.object(worker, 'read_offer', return_value=(payload,codec.parse_offer(payload))), \
                patch.object(worker.time, 'monotonic', side_effect=[100.0,102.0]), \
                patch.object(worker, 'GuestBrokerInputs') as prepare, patch.object(worker,'ParentWatch') as watcher:
            with self.assertRaises(store.Refused):
                worker.run_preparation(channel)
            prepare.assert_not_called(); watcher.assert_not_called()
            self.assertEqual(channel.fileno(), -1)


if __name__ == '__main__':
    unittest.main()
