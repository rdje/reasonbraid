"""Original system control/received sources and real response I/O; engine simulated.

Subjects: harness_system_source_response.py, harness_system_response_wire.py,
harness_system_input_capsule.py. Local synthetic key only; no provider or VM.
"""
import copy
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager, nullcontext
from dataclasses import FrozenInstanceError
import json
import os
from pathlib import Path
import pickle
import socket
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'scripts'), str(ROOT / 'scripts/tests')]
from harness_control_reader import finish_flow
from harness_guest_reply_pipe import GuestReplyWriter
from harness_guest_source_response import _prepare_response as fixture_response
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_provider_response import MAX_RESPONSE_BYTES
from harness_system_input_capsule import SystemInputReceiver
from harness_system_input_wire import encode_capsule, source_pin
import harness_system_source_response as module
import harness_system_response_wire as wire
from harness_system_worker_control import SystemWorkerControl
from harness_worker_parent import ParentWatch
from test_harness_guest_input_capsule import pair, send
from test_harness_provider_response import output, process
from test_harness_system_input import protected_inputs
from test_harness_system_worker_control import offer
from test_harness_system_worker_session import key, runtimes, session
from test_harness_worker_control import read


@contextmanager
def bound(*, response=True, foreign_capsule=False):
    with protected_inputs() as original, pair() as (bridge, channel), runtimes():
        _, profile, work, body, _, _ = original
        fds = (work.fd, body.fd, profile.fd, profile.directory.fd,
               profile.credential_directory.fd, profile.attempts.fd, profile.root.fd)
        pins = tuple(source_pin(fd, role, profile.root.device) for role, fd in enumerate(fds))
        receiver = SystemInputReceiver(channel, deadline=time.monotonic()+3)
        send(bridge, encode_capsule(original[-1].scope_id, 1, pins), fds)
        with (receiver.receive_for_response() if response else receiver.receive()) as capsule:
            values = original if foreign_capsule else (capsule, *original[1:])
            key(profile)
            control_channel, peer = socket.socketpair()
            peer.settimeout(2)
            watcher = None
            try:
                deadline = time.monotonic()+3
                watcher = ParentWatch(control_channel, deadline=deadline)
                with session(values, deadline=deadline, cancel=watcher.cancel) as owned:
                    control = SystemWorkerControl(control_channel, owned, watcher, 'original-call',
                        ready_deadline=min(deadline, time.monotonic()+1))
                    yield receiver, capsule, owned, control, watcher, peer, bridge
            finally:
                try:
                    finish_flow(watcher, control_channel, sys.exception())
                finally:
                    peer.close()


def completed(control, watcher, peer):
    offer(control, watcher, peer)
    raw = output()
    with patch.object(monitor, '_run', return_value=(raw, b'', process(raw))):
        return control.dispatch()


def receive(bridge):
    bridge.settimeout(2)
    metadata = json.loads(read(bridge, int.from_bytes(read(bridge, 4), 'big')))
    body = read(bridge, metadata['response_bytes'])
    assert bridge.recv(1) == b''
    return metadata, body


def pipe_case():
    saved = os.dup(2)
    reader, writer = os.pipe()
    typed = None
    try:
        os.dup2(writer, 2, inheritable=False)
        os.close(writer)
        writer = -1
        # Actual fixed slot adoption, before bound() starts any watcher.
        typed = GuestReplyWriter.from_stdio()
        actual_fd = typed._fd
        with bound(response=False) as (receiver, capsule, owned, control, watcher, peer, bridge):
            expected = completed(control, watcher, peer)[0].response_body_for(owned.request)
            owner = module.prepare_response(receiver, control, pipe=typed)
            owned.close()
            capsule.close()
            owner.send()
            assert owner._sent and typed._fd == -1
            try:
                os.fstat(actual_fd)
            except OSError:
                pass
            else:
                raise AssertionError('typed response duplicate stayed open')
            size = int.from_bytes(os.read(reader, 4), 'big')
            metadata = json.loads(os.read(reader, size))
            body = os.read(reader, metadata['response_bytes'])
            assert body == expected
            assert metadata == {'protocol': 1, 'kind': 'system_source_response',
                'scope_id': capsule.scope_id, 'sequence': 1, 'response_bytes': len(expected)}
            os.fstat(2)  # original stdio owner stays physically held
            assert bridge.recv(1) == b''
            return {'typed_duplicate_closed': True, 'original_stdio_retained': True,
                    'response_bytes': len(expected), 'provider_calls': 0, 'vm_starts': 0}
    finally:
        if typed is not None:
            typed.close()
        os.dup2(saved, 2)
        os.close(saved)
        os.close(reader)
        if writer >= 0:
            os.close(writer)


class SystemSourceResponseControls(unittest.TestCase):
    def test_closed_system_metadata_has_finite_data_only_and_matches_shared_body_bound(self):
        self.assertEqual(wire.MAX_RESPONSE_BYTES, MAX_RESPONSE_BYTES)
        packet = wire.encode_metadata('scope', 1, MAX_RESPONSE_BYTES)
        parsed = wire.parse_metadata(packet[4:], scope_id='scope', sequence=1)
        self.assertEqual(parsed.response_bytes, MAX_RESPONSE_BYTES)
        with self.assertRaises(FrozenInstanceError):
            parsed.sequence = 2
        row = json.loads(packet[4:])
        for field, bad in (('protocol', 2), ('protocol', True), ('kind', 'guest_source_response'),
                           ('scope_id', 'foreign'), ('sequence', True), ('sequence', 2),
                           ('response_bytes', True), ('response_bytes', 0),
                           ('response_bytes', MAX_RESPONSE_BYTES+1), ('grant', True)):
            changed = dict(row)
            changed[field] = bad
            with self.subTest(field=field), self.assertRaises(store.Refused):
                wire.parse_metadata(json.dumps(changed).encode(), scope_id='scope', sequence=1)
        for scope, sequence in (('bad scope', 1), ('scope', True), ('scope', 0)):
            with self.assertRaises(store.Refused):
                wire.encode_metadata(scope, sequence, 1)
        duplicate = b'{"protocol":1,' + packet[4:][1:]
        with self.assertRaises(store.Refused):
            wire.parse_metadata(duplicate, scope_id='scope', sequence=1)

    def test_original_control_response_sends_once_after_real_source_cleanup(self):
        with bound() as (receiver, capsule, owned, control, watcher, peer, bridge):
            result = completed(control, watcher, peer)
            expected = result[0].response_body_for(owned.request)
            owner = module.prepare_response(receiver, control)
            fds = (owned.lease.fd, owned.body.fd, owned.work.fd, *capsule._fds)
            owned.close()
            capsule.close()
            for fd in fds:
                with self.assertRaises(OSError):
                    os.fstat(fd)
            owner.send()
            metadata, body = receive(bridge)
            self.assertEqual(body, expected)
            self.assertEqual(metadata, {'protocol': 1, 'kind': 'system_source_response',
                'scope_id': capsule.scope_id, 'sequence': 1, 'response_bytes': len(expected)})
            self.assertTrue(owner._sent)
            self.assertFalse(any(getattr(owner, name) is owned or getattr(owner, name) is control
                                 or getattr(owner, name) is owned.lease for name in owner.__slots__))
            for action in (copy.copy, copy.deepcopy, pickle.dumps):
                with self.assertRaises(TypeError):
                    action(owner)
            with self.assertRaises(TypeError):
                module.SystemSourceResponse()
            with self.assertRaises(store.Refused):
                owner.send()
            self.assertGreaterEqual(receiver._channel.fileno(), 0)

    def test_missing_consumption_wrong_control_capsule_closed_session_and_fixture_refuse(self):
        for case in ('unused', 'foreign-control', 'foreign-capsule', 'closed', 'no-write', 'foreign-pipe'):
            with self.subTest(case=case), bound(response=case != 'no-write',
                    foreign_capsule=case == 'foreign-capsule') as values:
                receiver, capsule, owned, control, watcher, peer, bridge = values
                if case != 'unused':
                    completed(control, watcher, peer)
                if case == 'closed':
                    owned.close()
                options = {'pipe': object()} if case == 'foreign-pipe' else {}
                with self.assertRaises(store.Refused):
                    module.prepare_response(receiver, object() if case == 'foreign-control' else control, **options)
                self.assertTrue(receiver._response_attempted)
                bridge.settimeout(2)
                self.assertEqual(bridge.recv(1), b'')
                with self.assertRaises(store.Refused):
                    module.prepare_response(receiver, control)
        with bound() as (receiver, _, owned, control, watcher, peer, _):
            completed(control, watcher, peer)
            with self.assertRaises(store.Refused):
                fixture_response(receiver, owned, control._result)
            with self.assertRaises(TypeError):
                module.prepare_response(receiver, control, result=control._result)

    def test_repeat_preparation_cannot_replace_original_response_owner(self):
        with bound() as (receiver, _, _, control, watcher, peer, bridge):
            completed(control, watcher, peer)
            owner = module.prepare_response(receiver, control)
            with self.assertRaises(store.Refused):
                module.prepare_response(receiver, control)
            self.assertIs(owner._receiver, receiver)
            bridge.settimeout(2)
            self.assertEqual(bridge.recv(1), b'')

    def test_concurrent_factories_claim_one_actual_receiver_response(self):
        with bound() as (receiver, _, _, control, watcher, peer, _):
            completed(control, watcher, peer)
            barrier = threading.Barrier(2)
            def prepare():
                barrier.wait(timeout=2)
                try:
                    return module.prepare_response(receiver, control)
                except store.Refused:
                    return None
            with ThreadPoolExecutor(max_workers=2) as pool:
                futures = [pool.submit(prepare) for _ in range(2)]
                owners = [future.result(timeout=2) for future in futures]
            self.assertEqual(sum(owner is not None for owner in owners), 1)
            self.assertTrue(receiver._response_attempted)
            for owner in owners:
                if owner is not None:
                    owner.close()

    def test_original_cancel_and_expiry_refuse_without_response_or_retry(self):
        for case in ('cancel', 'expired'):
            with self.subTest(case=case), bound() as (receiver, capsule, owned, control, watcher, peer, bridge):
                completed(control, watcher, peer)
                owner = module.prepare_response(receiver, control)
                owned.close()
                capsule.close()
                if case == 'cancel':
                    watcher.cancel.set()
                clock = patch.object(module.time, 'monotonic', return_value=owner._deadline+1) if case == 'expired' else nullcontext()
                with clock, self.assertRaises(store.Refused):
                    owner.send()
                self.assertTrue(owner._attempted)
                self.assertFalse(owner._sent)
                bridge.settimeout(2)
                self.assertEqual(bridge.recv(1), b'')
                with self.assertRaises(store.Refused):
                    owner.send()

    def test_partial_send_preserves_primary_and_shutdown_causes_without_physical_close(self):
        for close_error in (False, True):
            with self.subTest(close_error=close_error), bound() as (receiver, capsule, owned, control, watcher, peer, bridge):
                completed(control, watcher, peer)
                owner = module.prepare_response(receiver, control)
                owned.close()
                capsule.close()
                primary = OSError('controlled original system response send failure')
                cleanup = KeyboardInterrupt('controlled bridge shutdown interruption')
                native_send, native_shutdown = socket.socket.send, socket.socket.shutdown
                written = []
                def send(sock, data, *args):
                    if sock is receiver._channel:
                        if written:
                            raise primary
                        count = native_send(sock, data[:1], *args)
                        written.append(count)
                        return count
                    return native_send(sock, data, *args)
                def shutdown(sock, direction):
                    if sock is receiver._channel and close_error:
                        raise cleanup
                    return native_shutdown(sock, direction)
                with patch.object(socket.socket, 'send', new=send), \
                        patch.object(socket.socket, 'shutdown', new=shutdown):
                    with self.assertRaises(BaseExceptionGroup if close_error else OSError) as caught:
                        owner.send()
                if close_error:
                    self.assertIs(caught.exception.exceptions[0], primary)
                    self.assertTrue(any(item is cleanup or isinstance(item, BaseExceptionGroup)
                                        and cleanup in item.exceptions for item in caught.exception.exceptions[1:]))
                else:
                    self.assertIs(caught.exception, primary)
                    bridge.settimeout(2)
                    self.assertEqual(bridge.recv(8), owner._frame[:1])
                    self.assertEqual(bridge.recv(1), b'')
                self.assertEqual(written, [1])
                self.assertFalse(owner._sent)
                self.assertGreaterEqual(receiver._channel.fileno(), 0)

    def test_replaced_bridge_refuses_without_shutting_down_unrelated_socket(self):
        with bound() as (receiver, capsule, owned, control, watcher, peer, _), pair() as (foreign, other):
            completed(control, watcher, peer)
            owner = module.prepare_response(receiver, control)
            owned.close()
            capsule.close()
            os.dup2(foreign.fileno(), receiver._channel.fileno(), inheritable=False)
            with self.assertRaises(store.Refused):
                owner.send()
            foreign.sendall(b'original unrelated socket')
            self.assertEqual(other.recv(64), b'original unrelated socket')

    def test_actual_fixed_stdio_writer_duplicate_closes_after_send_and_retains_original(self):
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--pipe'],
                                cwd=ROOT, capture_output=True, timeout=15)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        row = json.loads(result.stdout)
        self.assertTrue(row['typed_duplicate_closed'] and row['original_stdio_retained'])
        self.assertGreater(row['response_bytes'], 0)


if __name__ == '__main__':
    if sys.argv[1:] == ['--pipe']:
        print(json.dumps(pipe_case(), sort_keys=True))
    else:
        unittest.main()
