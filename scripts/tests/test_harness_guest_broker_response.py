"""Actual fixed-slot pipes and original Calls; controlled peers, no Node/VM grant."""

import copy
import hashlib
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
sys.path.insert(0, str(ROOT / "scripts"))
from harness_guest_broker_call import GuestBrokerCall
from harness_guest_broker_response import GuestCallReply
from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_input_sender import GuestInputSender
from harness_guest_reply_pipe import GuestReplyReader
import harness_private_store as store
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import prepare, sources
from test_harness_provider_credentials import frame

BODY = b'data: {"text":"bounded"}\n\n'


def publish_sources(call, inputs):
    bridge, peer = socket.socketpair()
    try:
        sender = GuestInputSender(call, bridge)
        sender.publish()
        receiver = GuestInputReceiver(peer, deadline=inputs._deadline)
        with receiver.receive() as capsule:
            capsule.check()
        assert call._input_export_published
    finally:
        bridge.close()
        peer.close()


def child(mode):
    reader = GuestReplyReader.from_stdio()  # before any watcher or worker thread
    try:
        with sources() as (value, _, _, _):
            configure(value)
            cancel = threading.Event()
            options = {'deadline': time.monotonic()+8} if mode == 'success' else {}
            with prepare(value, cancel=cancel.is_set, reply_reader=reader, **options) as inputs:
                send(inputs, frame(inputs.profile))
                with GuestBrokerCall(inputs, 1) as call:
                    if mode != 'unpublished':
                        publish_sources(call, inputs)
                    fds = [call._staged._work.fd, call._staged._body.fd,
                           call._certificate.fd, inputs._profile.fd]
                    native_read = os.read
                    pipe_reads = []

                    def read(fd, size):
                        if fd == reader._fd:
                            pipe_reads.append(size)
                            if mode == 'cancel' and len(pipe_reads) == 2:
                                cancel.set()
                                raise InterruptedError('controlled original cancellation')
                        return native_read(fd, size)

                    try:
                        with patch.object(os, 'read', side_effect=read):
                            reply = call.receive_response()
                        accepted = True
                    except store.Refused:
                        accepted = False
                    assert call._response_attempted
                    assert reader._receipt_attempted
                    assert all(os.fstat(fd).st_ino > 0 for fd in fds)
                    inputs.check()  # cancellation/receipt never releases outer custody
                    result = {'accepted': accepted, 'cancelled': cancel.is_set(),
                              'pipe_reads': len(pipe_reads),
                              'partial_cut': call._response_cut is not None,
                              'within_root': call._response_cut is None or
                                  call._response_cut <= inputs._deadline,
                              'partial_before_root': call._response_cut is not None and
                                  call._response_cut < inputs._deadline}
                    if accepted:
                        assert reply.body_for(call) == BODY
                        for action in (lambda: copy.copy(reply), lambda: copy.deepcopy(reply),
                                       lambda: pickle.dumps(reply), lambda: GuestCallReply(),
                                       lambda: setattr(reply, '_body', b'foreign')):
                            try:
                                action()
                            except (TypeError, AttributeError):
                                pass
                            else:
                                raise AssertionError('receipt ownership escaped')
                        # Identical labels and a second actual export cannot reset the
                        # original pipe's receipt slot or access another Call's data.
                        send(inputs, frame(inputs.profile))
                        with GuestBrokerCall(inputs, 1) as foreign:
                            publish_sources(foreign, inputs)
                            try:
                                reply.body_for(foreign)
                            except store.Refused:
                                pass
                            else:
                                raise AssertionError('copied labels accessed original body')
                            reads = []
                            def forbidden(fd, size):
                                reads.append(fd)
                                raise AssertionError('repeated pipe read attempted')
                            with patch.object(os, 'read', side_effect=forbidden):
                                try:
                                    foreign.receive_response()
                                except store.Refused:
                                    pass
                                else:
                                    raise AssertionError('fresh Call reset original reply pipe')
                            assert not reads
                        call.close()
                        assert reply.body_for(call) == BODY  # data only after closure
                        result['body_sha256'] = hashlib.sha256(BODY).hexdigest()
                    else:
                        assert cancel.is_set()
                        assert reader._fd == -1
                        before = len(pipe_reads)
                        try:
                            call.receive_response()
                        except store.Refused:
                            pass
                        else:
                            raise AssertionError('failed reply was retried')
                        assert len(pipe_reads) == before
                    assert os.fstat(2).st_ino > 0  # fixed stdio owner survives duplicate close
                    print(json.dumps(result), flush=True)
    finally:
        reader.close()


def wire(*, body=BODY, **changes):
    metadata = {'protocol': 2, 'kind': 'guest_source_response', 'scope_id': 'original-scope',
                'sequence': 1, 'response_bytes': len(body)}
    metadata.update(changes)
    encoded = json.dumps(metadata, separators=(',', ':')).encode()
    return len(encoded).to_bytes(4, 'big') + encoded + body


class GuestBrokerResponseControls(unittest.TestCase):
    def run_child(self, payload, *, mode='normal', keep_writer=False):
        read_fd, write_fd = os.pipe()
        process = None
        try:
            process = subprocess.Popen([sys.executable, '-B', __file__, '--child', mode],
                                       cwd=ROOT, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                       stderr=read_fd)
            os.close(read_fd)
            read_fd = -1
            self.assertEqual(os.write(write_fd, payload), len(payload))
            if not keep_writer:
                os.close(write_fd)
                write_fd = -1
            output, _ = process.communicate(timeout=10)
            self.assertEqual(process.returncode, 0, output.decode(errors='replace'))
            return json.loads(output)
        finally:
            if read_fd >= 0:
                os.close(read_fd)
            if write_fd >= 0:
                os.close(write_fd)
            if process is not None:
                if process.poll() is None:
                    process.kill()
                process.communicate()

    def test_actual_pipe_exact_call_data_once_and_outer_custody(self):
        result = self.run_child(wire(), mode='success')
        self.assertTrue(result['accepted'])
        self.assertTrue(result['partial_cut'])
        self.assertTrue(result['within_root'])
        self.assertTrue(result['partial_before_root'])
        self.assertEqual(result['body_sha256'], hashlib.sha256(BODY).hexdigest())

    def test_wrong_labels_types_unknown_fields_and_host_extent_refuse(self):
        for changes in ({'scope_id': 'foreign'}, {'sequence': True}, {'sequence': 2},
                        {'protocol': True}, {'response_bytes': True},
                        {'response_bytes': 16385}, {'usage': 1}):
            with self.subTest(changes=changes):
                result = self.run_child(wire(**changes))
                self.assertFalse(result['accepted'])
                self.assertTrue(result['cancelled'])

    def test_bad_metadata_extent_duplicate_fields_partial_and_trailing_bytes_refuse(self):
        duplicate = b'{"protocol":2,"protocol":2}'
        cases = (b'\0', b'\0'*4, (4097).to_bytes(4, 'big'),
                 len(duplicate).to_bytes(4, 'big') + duplicate,
                 wire()[:-1], wire() + b'x')
        for payload in cases:
            with self.subTest(payload=payload):
                self.assertFalse(self.run_child(payload)['accepted'])

    def test_no_original_source_publication_refuses_before_pipe_io(self):
        result = self.run_child(wire(), mode='unpublished')
        self.assertFalse(result['accepted'])
        self.assertEqual(result['pipe_reads'], 0)

    def test_original_cancel_after_first_actual_byte_preserves_one_partial_cut(self):
        result = self.run_child(b'\0', mode='cancel')
        self.assertFalse(result['accepted'])
        self.assertTrue(result['partial_cut'])
        self.assertTrue(result['within_root'])
        self.assertEqual(result['pipe_reads'], 2)

    def test_partial_reply_wait_is_contained_by_original_root(self):
        result = self.run_child(b'\0', keep_writer=True)
        self.assertFalse(result['accepted'])
        self.assertTrue(result['partial_cut'])
        self.assertTrue(result['within_root'])


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        child(sys.argv[2])
    else:
        unittest.main()
