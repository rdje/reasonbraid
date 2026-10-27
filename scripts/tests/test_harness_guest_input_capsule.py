"""Real rights via harness_startup_rights.py; no Node, key, runtime query or VM."""
import array
import copy
from contextlib import contextmanager, ExitStack
import errno
import json
import os
from pathlib import Path
import pickle
import signal
import socket
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_input_capsule as module
import harness_private_store as store
from test_harness_private_store import fixture


@contextmanager
def sources():
    with fixture() as (path, anchor), ExitStack() as stack:
        work = stack.enter_context(anchor.walk('work', create=True, private=True))
        profile = stack.enter_context(anchor.walk('profile', create=True, private=True))
        credentials = stack.enter_context(anchor.walk('credentials', create=True, private=True))
        attempts = stack.enter_context(anchor.walk('attempts', create=True, private=True))
        root = stack.enter_context(store.Directory.root())
        files = []
        for directory, name, body in ((work, 'request', b'canonical synthetic input'),
                                      (work, 'certificate', b'synthetic certificate'),
                                      (profile, 'provider', b'synthetic profile')):
            directory.create_file(name, body)
            fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC,
                         dir_fd=directory.fd)
            stack.callback(os.close, fd)
            files.append(fd)
        fds = (work.fd, *files, profile.fd, credentials.fd, attempts.fd, root.fd)
        pins = tuple(module.source_pin(fd, role, root.device)
                     for role, fd in enumerate(fds))
        yield path, fds, pins


def frame(value):
    payload = json.dumps(value, separators=(',', ':')).encode('ascii')
    return len(payload).to_bytes(4, 'big')+payload


def value(pins):
    return {'protocol': 2, 'kind': 'guest_input_capsule', 'scope_id': 'original_scope',
            'sequence': 1, 'pins': [list(pin) for pin in pins]}


def send(channel, body, fds):
    ancillary = [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', fds))] if fds else []
    sent = channel.sendmsg([body], ancillary)
    if sent != len(body):
        channel.sendall(body[sent:])


@contextmanager
def pair():
    sender, receiver = socket.socketpair()
    try:
        yield sender, receiver
    finally:
        sender.close()
        receiver.close()


@contextmanager
def observe_rights(transform=None):
    original = socket.socket.recvmsg
    observed = []
    initial_inheritance = []
    def receive(sock, *args, **kwargs):
        result = original(sock, *args, **kwargs)
        for level, kind, data in result[1]:
            if (level, kind) == (socket.SOL_SOCKET, socket.SCM_RIGHTS):
                rights = array.array('i')
                rights.frombytes(data[:len(data)-len(data) % module.INT_BYTES])
                observed.extend(rights)
                initial_inheritance.extend(os.get_inheritable(fd) for fd in rights)
        return transform(result) if transform else result
    with patch.object(socket.socket, 'recvmsg', receive):
        yield observed, initial_inheritance


class GuestInputCapsuleControls(unittest.TestCase):
    def assert_closed(self, descriptors):
        for fd in descriptors:
            with self.assertRaises(OSError) as failure:
                os.fstat(fd)
            self.assertEqual(failure.exception.errno, errno.EBADF)

    def test_explicit_response_adoption_retains_write_direction_and_exact_capsule_once(self):
        with sources() as (_,fds,pins),pair() as (sender,channel):
            receiver = module.GuestInputReceiver(channel,deadline=time.monotonic()+2)
            send(sender,module.encode_capsule('scope',1,pins),fds)
            with observe_rights() as (received,_):
                capsule = receiver.receive_for_response()
            try:
                self.assertIs(receiver._response_capsule,capsule)
                self.assertEqual(len(received),8)
                capsule.check()
                channel.sendall(b'protected reply direction')
                self.assertEqual(sender.recv(64),b'protected reply direction')
                self.assertEqual(channel.recv(1),b'')
                for operation in (receiver.receive,receiver.receive_for_response):
                    with self.assertRaises(store.Refused): operation()
                self.assertIs(receiver._response_capsule,capsule)
                capsule.check()
            finally:
                capsule.close()
            self.assert_closed(received)
            for fd in fds:
                self.assertGreater(os.fstat(fd).st_ino,0)
            self.assertGreater(os.fstat(channel.fileno()).st_ino,0)

    def test_failed_final_shutdown_drains_rights_in_both_adoption_modes(self):
        for response,failure in ((False,KeyboardInterrupt),(True,KeyboardInterrupt),(True,OSError)):
            with self.subTest(response=response,failure=failure),sources() as (_,fds,pins),pair() as (sender,channel):
                receiver = module.GuestInputReceiver(channel,deadline=time.monotonic()+2)
                send(sender,module.encode_capsule('scope',1,pins),fds)
                native = socket.socket.shutdown
                original = failure('controlled final adoption shutdown')
                calls = []
                def shutdown(sock,how):
                    if sock is channel:
                        calls.append(how)
                        if len(calls) == 1: raise original
                    return native(sock,how)
                with observe_rights() as (received,_),patch.object(socket.socket,'shutdown',shutdown):
                    with self.assertRaises(failure) as caught:
                        (receiver.receive_for_response if response else receiver.receive)()
                self.assertIs(caught.exception,original)
                self.assertEqual(calls,([socket.SHUT_RD] if response else [socket.SHUT_WR,socket.SHUT_RD])
                                 +[socket.SHUT_WR,socket.SHUT_RD])
                self.assertEqual(len(received),8)
                self.assert_closed(received)
                self.assertIsNone(receiver._response_capsule)
                for fd in fds:
                    self.assertGreater(os.fstat(fd).st_ino,0)

    def test_native_identity_cloexec_single_attempt_and_original_sources_remain_open(self):
        with sources() as (path, fds, pins), pair() as (sender, channel):
            receiver = module.GuestInputReceiver(channel, deadline=time.monotonic()+2)
            wire = module.encode_capsule('original_scope', 1, pins)
            self.assertNotIn(b'canonical synthetic input', wire)
            send(sender, wire, fds)
            before = signal.pthread_sigmask(signal.SIG_BLOCK, set())
            with observe_rights() as (received, inheritance):
                capsule = receiver.receive()
            try:
                self.assertIsNone(receiver._response_capsule)
                print('native rights: platform=', sys.platform,
                      'MSG_CMSG_CLOEXEC=', hasattr(socket, 'MSG_CMSG_CLOEXEC'),
                      'received inheritable before adoption=', inheritance)
                self.assertEqual(len(received), 8)
                if not hasattr(socket, 'MSG_CMSG_CLOEXEC'):
                    self.assertEqual(inheritance, [True]*8)
                for original, adopted in zip(fds, received):
                    self.assertFalse(os.get_inheritable(adopted))
                    a, b = os.fstat(original), os.fstat(adopted)
                    self.assertEqual((a.st_dev, a.st_ino), (b.st_dev, b.st_ino))
                self.assertEqual(signal.pthread_sigmask(signal.SIG_BLOCK, set()), before)
                self.assertEqual((capsule.scope_id, capsule.sequence), ('original_scope', 1))
                self.assertNotIn('original_scope', repr(capsule))
                capsule.check()
                for owner in (receiver, capsule):
                    for action in (copy.copy, copy.deepcopy, pickle.dumps):
                        with self.assertRaises(TypeError): action(owner)
                    with self.assertRaises(AttributeError): owner._fds = ()
                with self.assertRaises(TypeError): capsule.__init__()
                with self.assertRaises(store.Refused): receiver.receive()
                # Directory activity is expected during producer preparation;
                # changing a regular source version, even to equal bytes, is not.
                (path/'work/later').write_bytes(b'unrelated preparation artifact')
                capsule.check()
                original = os.fstat(fds[1])
                (path/'work/request').write_bytes(b'canonical synthetic input')
                os.utime(path/'work/request', ns=(original.st_atime_ns,
                                                original.st_mtime_ns+1000000))
                with self.assertRaises(store.Refused): capsule.check()
            finally:
                capsule.close()
            capsule.close()
            self.assert_closed(received)
            self.assertEqual(os.pread(fds[1], 64, 0), b'canonical synthetic input')
            self.assertGreaterEqual(channel.fileno(), 0)  # borrowed endpoint not closed
            self.assertEqual(capsule.sequence, 1)  # labels only after close
            with self.assertRaises(store.Refused): capsule.check()

    def test_refusals_drain_actual_received_rights(self):
        cases = ('missing', 'few', 'extra', 'truncated', 'zero', 'oversized', 'eof',
                 'bad_json', 'duplicate', 'extra_field', 'bool_sequence', 'bad_pin',
                 'foreign_pin', 'foreign_root', 'wrong_role', 'later_rights')
        for case,response in ((case,response) for case in cases for response in (False,True)):
            with self.subTest(case=case,response=response), sources() as (_, fds, pins), \
                    pair() as (sender, channel):
                receiver = module.GuestInputReceiver(channel, deadline=time.monotonic()+2)
                message = value(pins)
                rights = fds
                if case == 'missing': rights = ()
                elif case == 'few': rights = fds[:7]
                elif case == 'extra': rights = (*fds, fds[0])
                elif case == 'truncated': rights = fds*8
                elif case == 'extra_field': message['grant'] = True
                elif case == 'bool_sequence': message['sequence'] = True
                elif case == 'bad_pin': message['pins'][1][1] = True
                elif case == 'foreign_pin': message['pins'][1][1] += 1
                elif case == 'foreign_root':
                    rights = (*fds[:7], fds[0]); message['pins'][7] = list(pins[0])
                elif case == 'wrong_role': rights = (fds[1], *fds[1:])
                wire = frame(message)
                if case == 'zero': wire = bytes(4)
                elif case == 'oversized': wire = (4097).to_bytes(4, 'big')
                elif case == 'eof': wire = wire[:7]
                elif case == 'bad_json': wire = b'\x00\x00\x00\x01{'
                elif case == 'duplicate':
                    data = json.dumps(message).replace('"protocol": 2',
                                                       '"protocol": 2, "protocol": 2').encode()
                    wire = len(data).to_bytes(4, 'big')+data
                if case == 'later_rights':
                    send(sender, wire[:1], rights)
                    send(sender, wire[1:], (fds[0],))
                else:
                    send(sender, wire, rights)
                sender.shutdown(socket.SHUT_WR)
                with observe_rights() as (received, _):
                    with self.assertRaises(store.Refused):
                        (receiver.receive_for_response if response else receiver.receive)()
                if rights:
                    self.assertTrue(received)
                self.assert_closed(received)
                self.assertIsNone(receiver._response_capsule)
                with self.assertRaises(store.Refused): receiver.receive()
                self.assertEqual(os.pread(fds[1], 64, 0), b'canonical synthetic input')

    def test_partial_frame_keeps_original_short_cut_and_drains_leases(self):
        with sources() as (_, fds, pins), pair() as (sender, channel):
            cut = time.monotonic()+0.03
            receiver = module.GuestInputReceiver(channel, deadline=cut)
            send(sender, module.encode_capsule('scope', 1, pins)[:3], fds)
            with observe_rights() as (received, _):
                with self.assertRaises(store.Refused): receiver.receive()
            self.assertGreaterEqual(time.monotonic(), cut)
            self.assertEqual(receiver._cut, cut)
            self.assert_closed(received)

    def test_ancillary_classifier_and_interrupted_marking_restore_mask_and_drain(self):
        for case in ('truncation_flag', 'foreign_control', 'partial_native_int', 'interrupted_mark'):
            with self.subTest(case=case), sources() as (_, fds, pins), \
                    pair() as (sender, channel):
                receiver = module.GuestInputReceiver(channel, deadline=time.monotonic()+2)
                send(sender, module.encode_capsule('scope', 1, pins), fds)
                before = signal.pthread_sigmask(signal.SIG_BLOCK, set())
                def transform(result):
                    data, ancillary, flags, address = result
                    if case == 'truncation_flag': flags |= socket.MSG_CTRUNC
                    elif case == 'foreign_control': ancillary = [*ancillary, (999, 999, b'foreign')]
                    elif case == 'partial_native_int':
                        level, kind, content = ancillary[0]
                        ancillary = [(level, kind, content+b'x'), *ancillary[1:]]
                    return data, ancillary, flags, address
                real_mark = os.set_inheritable
                marks = []
                def mark(fd, flag):
                    # Real rights/FD flags; only interruption/classifier metadata
                    # is synthetic. The adoption interval must block signals.
                    current = signal.pthread_sigmask(signal.SIG_BLOCK, set())
                    self.assertTrue(signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP} <= current)
                    real_mark(fd, flag); marks.append(fd)
                    if case == 'interrupted_mark' and len(marks) == 2:
                        raise KeyboardInterrupt('controlled adoption interruption')
                with observe_rights(transform) as (received, _), \
                        patch.object(os, 'set_inheritable', side_effect=mark):
                    expected = KeyboardInterrupt if case == 'interrupted_mark' else store.Refused
                    with self.assertRaises(expected): receiver.receive()
                self.assertEqual(signal.pthread_sigmask(signal.SIG_BLOCK, set()), before)
                self.assert_closed(received)

    def test_owner_claims_all_fds_before_ambiguous_close_and_drains_every_error(self):
        for case in ('reuse', 'multiple'):
            with self.subTest(case=case), sources() as (path, fds, pins), \
                    pair() as (sender, channel):
                receiver = module.GuestInputReceiver(channel, deadline=time.monotonic()+2)
                send(sender, module.encode_capsule('scope', 1, pins), fds)
                with observe_rights() as (received, _): capsule = receiver.receive()
                native_close = os.close
                errors = []; foreign = []
                def close(fd):
                    native_close(fd)
                    if fd in received[:(1 if case == 'reuse' else 2)]:
                        if case == 'reuse':
                            replacement = os.open(path/'work/request', os.O_RDONLY | os.O_CLOEXEC)
                            if replacement != fd:
                                os.dup2(replacement, fd, inheritable=False); native_close(replacement)
                            foreign.append(fd)
                        error = OSError(errno.EIO, 'controlled released close failure')
                        errors.append(error); raise error
                try:
                    with patch.object(os, 'close', side_effect=close):
                        expected = OSError if case == 'reuse' else BaseExceptionGroup
                        with self.assertRaises(expected) as failure: capsule.close()
                    if case == 'reuse':
                        self.assertIs(failure.exception, errors[0])
                        self.assertEqual(os.pread(foreign[0], 64, 0), b'canonical synthetic input')
                        self.assert_closed(received[1:])
                    else:
                        self.assertEqual(list(failure.exception.exceptions), errors)
                        self.assertEqual(len(errors), 2)
                        self.assert_closed(received)
                    capsule.close()
                    if foreign: self.assertEqual(os.pread(foreign[0], 64, 0), b'canonical synthetic input')
                finally:
                    for fd in foreign: native_close(fd)

    def test_startup_refuses_other_threads_before_receiving_rights(self):
        stop = threading.Event()
        thread = threading.Thread(target=lambda: stop.wait(2))
        thread.start()
        try:
            with pair() as (_, channel):
                with self.assertRaises(store.Refused):
                    module.GuestInputReceiver(channel, deadline=time.monotonic()+1)
        finally:
            stop.set(); thread.join(2)
        self.assertFalse(thread.is_alive())


if __name__ == '__main__':
    unittest.main()
