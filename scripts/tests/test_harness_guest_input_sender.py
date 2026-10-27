"""Original staged FIFO inputs and actual rights; no Node/provider/VM execution."""
import copy
from contextlib import contextmanager
import os
from pathlib import Path
import pickle
import socket
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_guest_broker_call import GuestBrokerCall
from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_input_sender import GuestInputSender
import harness_private_store as store
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import CERTIFICATE, prepare, sources
from test_harness_guest_input_capsule import observe_rights, pair
from test_harness_provider_credentials import frame


@contextmanager
def original(**options):
    with sources() as (value, _, _, _):
        configure(value)
        cancel = threading.Event()
        with prepare(value, cancel=cancel.is_set, **options) as inputs:
            send(inputs, frame(inputs.profile))
            with GuestBrokerCall(inputs, 1) as call:
                yield call, inputs, cancel


def source_fds(call):
    staged, profile = call._staged, call._inputs._profile
    return (staged._work.fd, staged._body.fd, call._certificate.fd, profile.fd,
            profile.directory.fd, profile.credential_directory.fd,
            profile.attempts.fd, profile.root.fd)


class GuestInputSenderControls(unittest.TestCase):
    def test_interrupted_receiver_bridge_shutdown_does_not_strand_adopted_rights(self):
        with original() as (call, inputs, _), pair() as (bridge, peer):
            sender = GuestInputSender(call, bridge)
            receiver = GuestInputReceiver(peer, deadline=inputs._deadline)
            sender.publish()
            native = socket.socket.shutdown
            interrupted = []
            def shutdown(sock, how):
                if sock is peer and not interrupted:
                    interrupted.append(True)
                    raise KeyboardInterrupt('controlled final bridge shutdown interruption')
                return native(sock, how)
            with observe_rights() as (received, _), patch.object(socket.socket, 'shutdown', shutdown):
                with self.assertRaises(KeyboardInterrupt): receiver.receive()
            try:
                self.assertEqual(len(received), 8)
                for fd in received:
                    with self.assertRaises(OSError): os.fstat(fd)
                call.check_preparation()
            finally:
                # Drain any leaked native handles on the failing baseline too.
                for fd in received:
                    try: os.close(fd)
                    except OSError: pass

    def test_exact_original_sources_partial_send_rights_once_and_no_key_read(self):
        with pair() as (control, _), original(control_channel=control) as (call, inputs, _), \
                pair() as (bridge, peer):
            owner = GuestInputSender(call, bridge)
            receiver = GuestInputReceiver(peer, deadline=inputs._deadline)
            original_fds = source_fds(call)
            real_sendmsg, real_send, real_open = socket.socket.sendmsg, socket.socket.send, os.open
            attempts = []; writes = []; key_opens = []
            def sendmsg(sock, buffers, ancillary, *args):
                attempts.append(tuple(ancillary))
                if len(attempts) == 1: raise InterruptedError('controlled before native write')
                if len(attempts) == 2: raise BlockingIOError('controlled before native write')
                count = real_sendmsg(sock, [buffers[0][:1]], ancillary, *args)
                writes.append(count); return count
            def write(sock, data, *args):
                count = real_send(sock, data, *args)
                writes.append(count); return count
            def opened(name, *args, **kwargs):
                if name == 'api-key.json': key_opens.append(name)
                return real_open(name, *args, **kwargs)
            with patch.object(socket.socket, 'sendmsg', sendmsg), \
                    patch.object(socket.socket, 'send', write), \
                    patch.object(os, 'open', side_effect=opened):
                self.assertIsNone(owner.publish())
            with observe_rights() as (received, _), receiver.receive() as capsule:
                self.assertEqual(len(received), 8)
                for expected, actual in zip(original_fds, received):
                    a, b = os.fstat(expected), os.fstat(actual)
                    self.assertEqual((a.st_dev, a.st_ino), (b.st_dev, b.st_ino))
                self.assertEqual((capsule.scope_id, capsule.sequence),
                                 (inputs.offer.guest.scope_id, 1))
                capsule.check()
                call.check_preparation()
                self.assertEqual(key_opens, [])
                self.assertEqual(len(attempts), 3)
                self.assertEqual(writes[0], 1)
                self.assertGreater(sum(writes[1:]), 4)
                self.assertLessEqual(owner._cut, inputs._deadline)
                for action in (copy.copy, copy.deepcopy, pickle.dumps):
                    with self.assertRaises(TypeError): action(owner)
                with self.assertRaises(TypeError): owner.__init__(call, bridge)
                with self.assertRaises(AttributeError): owner._attempted = False
            with self.assertRaises(store.Refused): owner.publish()
            # A fresh wrapper and bridge cannot repeat this Call's export.
            with pair() as (other, other_peer):
                repeat = GuestInputSender(call, other)
                with self.assertRaises(store.Refused): repeat.publish()
                self.assertEqual(other_peer.recv(1), b'')
                self.assertTrue(repeat._attempted)
            call.check_preparation()
            owner.close(); owner.close()
            self.assertGreaterEqual(bridge.fileno(), 0)
            for fd in original_fds: self.assertGreater(os.fstat(fd).st_ino, 0)

    def test_parent_control_and_duplicate_alias_refuse_without_poisoning_parent(self):
        with pair() as (control, parent), original(control_channel=control) as (call, _, _):
            for alias in (False, True):
                duplicate = socket.socket(fileno=os.dup(control.fileno())) if alias else control
                try:
                    with self.subTest(alias=alias), self.assertRaises(store.Refused):
                        GuestInputSender(call, duplicate)
                    self.assertFalse(call._input_export_attempted)
                    parent.sendall(b'original control stays open')
                    self.assertEqual(control.recv(64), b'original control stays open')
                finally:
                    if alias: duplicate.close()

    def test_source_change_cancel_and_flags_refuse_before_any_rights_or_bytes(self):
        for failure in ('source', 'cancel', 'blocking', 'inheritable', 'closed_call'):
            with self.subTest(failure=failure), original() as (call, inputs, cancel), \
                    pair() as (bridge, peer):
                owner = GuestInputSender(call, bridge)
                fds = source_fds(call)
                if failure == 'source':
                    work = call.staged.work
                    os.rename('certificate.pem', 'original.pem', src_dir_fd=work.fd, dst_dir_fd=work.fd)
                    work.create_file('certificate.pem', CERTIFICATE)
                elif failure == 'cancel': cancel.set()
                elif failure == 'blocking': bridge.setblocking(True)
                elif failure == 'inheritable': os.set_inheritable(bridge.fileno(), True)
                elif failure == 'closed_call': call.close()
                with self.assertRaises(store.Refused): owner.publish()
                self.assertTrue(call._input_export_attempted)
                self.assertTrue(owner._attempted)
                self.assertEqual(peer.recvmsg(4096, socket.CMSG_SPACE(64))[:2], (b'', []))
                if failure != 'closed_call':
                    for fd in fds: self.assertGreater(os.fstat(fd).st_ino, 0)
                inputs.check()

    def test_partial_rights_then_original_cancel_retains_sources_and_receiver_drains(self):
        with original() as (call, inputs, cancel), pair() as (bridge, peer):
            owner = GuestInputSender(call, bridge)
            receiver = GuestInputReceiver(peer, deadline=inputs._deadline)
            fds = source_fds(call)
            native = socket.socket.sendmsg
            def interrupted(sock, buffers, ancillary, *args):
                result = native(sock, [buffers[0][:1]], ancillary, *args)
                cancel.set(); return result
            with patch.object(socket.socket, 'sendmsg', interrupted):
                with self.assertRaises(store.Refused): owner.publish()
            with observe_rights() as (received, _):
                with self.assertRaises(store.Refused): receiver.receive()
            self.assertEqual(len(received), 8)
            for fd in received:
                with self.assertRaises(OSError): os.fstat(fd)
            for fd in fds: self.assertGreater(os.fstat(fd).st_ino, 0)
            call.check()
            self.assertTrue(call._input_export_attempted)
            with self.assertRaises(store.Refused): owner.publish()

    def test_real_backpressure_cannot_renew_original_root_cut(self):
        cut = time.monotonic()+1
        with original(deadline=cut) as (call, inputs, _), pair() as (bridge, peer):
            owner = GuestInputSender(call, bridge)
            while True:
                try: bridge.send(b'x'*4096)
                except BlockingIOError: break
            with self.assertRaises(store.Refused): owner.publish()
            self.assertEqual(owner._cut, cut)
            self.assertEqual(inputs._deadline, cut)
            call.check()
            # Only the test's filler, no capsule rights, reached this blocked peer.
            peer.setblocking(False)
            while True:
                data, ancillary, _, _ = peer.recvmsg(4096, socket.CMSG_SPACE(64))
                self.assertEqual(ancillary, [])
                if not data: break
                self.assertEqual(set(data), {ord('x')})

    def test_original_call_close_waits_for_send_ownership_and_received_leases_survive(self):
        with original() as (call, inputs, _), pair() as (bridge, peer):
            owner = GuestInputSender(call, bridge)
            fds = source_fds(call)
            entered, done = threading.Event(), threading.Event()
            errors = []
            def close_call():
                entered.set()
                try: call.close()
                except BaseException as error: errors.append(error)
                finally: done.set()
            closer = threading.Thread(target=close_call)
            native = socket.socket.sendmsg
            def sendmsg(sock, *args, **kwargs):
                closer.start()
                self.assertTrue(entered.wait(1))
                self.assertFalse(done.is_set())
                for fd in fds: self.assertGreater(os.fstat(fd).st_ino, 0)
                return native(sock, *args, **kwargs)
            try:
                with patch.object(socket.socket, 'sendmsg', sendmsg): owner.publish()
            finally:
                if closer.ident is not None: closer.join(2)
            self.assertFalse(closer.is_alive())
            self.assertEqual(errors, [])
            self.assertTrue(done.is_set())
            self.assertTrue(call._closed)
            # The helper thread has joined before startup adoption. This tests
            # leases after local close, not permission to release a live producer.
            receiver = GuestInputReceiver(peer, deadline=inputs._deadline)
            with receiver.receive() as capsule: capsule.check()
            inputs.check_preparation()


if __name__ == '__main__':
    unittest.main()
