"""Actual original FIFO→canonical request/CA binding with no provider or key."""
import copy
import hashlib
import json
import os
from pathlib import Path
import pickle
import sys
import threading
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_broker_call as broker
import harness_guest_call as codec
import harness_private_store as store
from test_harness_guest_broker_inputs import CERTIFICATE, prepare, sources
from test_harness_provider_credentials import frame


def send(owner, data):
    os.write(owner.guest._fifos['inference.out'], b'RBINF1 '+str(len(data)).encode()+b'\n'+data)


def configure(value):
    value['provider']['maximum']['request_bytes'] = 2*1024*1024


class GuestBrokerCallControls(unittest.TestCase):
    def test_actual_original_frame_canonical_body_CA_offer_and_borrowed_parent_survive_owned_close(self):
        with sources() as (value, _, _, _):
            configure(value); cancel = threading.Event()
            with prepare(value, cancel=cancel.is_set) as inputs:
                key_opens = []; original_open = os.open
                def opened(name, *args, **kwargs):
                    if name == 'api-key.json':
                        key_opens.append(name)
                    return original_open(name, *args, **kwargs)
                send(inputs, frame(inputs.profile))
                with patch.object(os, 'open', side_effect=opened):
                    call = broker.GuestBrokerCall(inputs, 1)
                    try:
                        staged, ca = call.staged, call.certificate
                        raw = staged.work.read_file('request.json')
                        self.assertIs(staged.request.profile, inputs.profile)
                        self.assertIs(staged._cancel, cancel)
                        self.assertEqual(staged._deadline, inputs._deadline)
                        self.assertEqual(ca.expected, CERTIFICATE)
                        self.assertEqual(staged.work.read_file('certificate.pem'), CERTIFICATE)
                        self.assertNotEqual(os.fstat(ca.fd).st_ino, os.fstat(inputs.certificate.fd).st_ino)
                        encoded = call.offer_frame()
                        self.assertEqual(int.from_bytes(encoded[:4], 'big'), len(encoded)-4)
                        offer = codec.parse_offer(encoded[4:])
                        self.assertEqual((offer.scope_id, offer.sequence, offer.work),
                                         (inputs.offer.guest.scope_id, 1, staged.work_relative))
                        self.assertEqual(offer.request_bytes, len(raw))
                        self.assertEqual(offer.output_tokens, json.loads(raw)['max_output_tokens'])
                        self.assertEqual(offer.request_sha256, hashlib.sha256(raw).hexdigest())
                        for action in (lambda:copy.copy(call), lambda:copy.deepcopy(call),
                                       lambda:pickle.dumps(call), lambda:setattr(call,'_sequence',2),
                                       lambda:call.__init__(inputs,2)):
                            with self.assertRaises((TypeError,AttributeError)):
                                action()
                        self.assertEqual(repr(call), '<GuestBrokerCall private original staged input>')
                        fds = [ca.fd, staged.body.fd, staged.work.fd]
                        call.close(); call.close()
                        for fd in fds:
                            with self.assertRaises(OSError):
                                os.fstat(fd)
                        inputs.check_preparation()
                        self.assertEqual(key_opens, [])
                    finally:
                        call.close()

    def test_nonoriginal_cancel_or_invalid_sequence_refuses_before_FIFO_consumption(self):
        with sources() as (value, _, _, _):
            configure(value)
            with prepare(value) as legacy:
                with self.assertRaises(store.Refused):
                    broker.GuestBrokerCall(legacy, 1)
                self.assertEqual(legacy.reader.frames_read, 0)
            cancel = threading.Event()
            with prepare(value, cancel=cancel.is_set) as inputs:
                for sequence in (0,-1,True,1.0,2**63,None):
                    with self.subTest(sequence=sequence), self.assertRaises(store.Refused):
                        broker.GuestBrokerCall(inputs, sequence)
                self.assertEqual(inputs.reader.frames_read, 0)
                self.assertEqual(os.listdir(inputs.profile.attempts.fd), [])

    def test_canonical_host_caps_and_bad_schema_refuse_before_call_work(self):
        for failure in ('bytes','output','schema'):
            with sources() as (value, _, _, _):
                configure(value)
                if failure == 'bytes':
                    value['provider']['maximum']['request_bytes'] = 1
                if failure == 'output':
                    value['provider']['maximum']['output_tokens'] = 1
                cancel = threading.Event()
                with prepare(value, cancel=cancel.is_set) as inputs:
                    send(inputs, b'{}' if failure == 'schema' else frame(inputs.profile))
                    with self.subTest(failure=failure), self.assertRaises(store.Refused):
                        broker.GuestBrokerCall(inputs, 1)
                    self.assertEqual(inputs.reader.frames_read, 1)
                    self.assertEqual(os.listdir(inputs.profile.attempts.fd), [])
                    inputs.check_preparation()

    def test_identical_copied_CA_replacement_refuses_and_keeps_both_files(self):
        with sources() as (value, _, _, _):
            configure(value); cancel = threading.Event()
            with prepare(value, cancel=cancel.is_set) as inputs:
                send(inputs, frame(inputs.profile))
                with broker.GuestBrokerCall(inputs, 1) as call:
                    work = call.staged.work
                    os.rename('certificate.pem','original.pem',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                    work.create_file('certificate.pem', CERTIFICATE)
                    with self.assertRaises(store.Refused):
                        call.offer_frame()
                    self.assertEqual(work.read_file('original.pem'), CERTIFICATE)
                    self.assertEqual(work.read_file('certificate.pem'), CERTIFICATE)
                inputs.check_preparation()

    def test_original_parent_cancel_during_copy_drains_call_FDs_before_return(self):
        with sources() as (value, _, _, _):
            configure(value); cancel = threading.Event()
            with prepare(value, cancel=cancel.is_set) as inputs:
                send(inputs, frame(inputs.profile))
                held = []; original = broker.HeldBytes
                def cancelling(*args, **kwargs):
                    value = original(*args, **kwargs); held.append(value)
                    cancel.set(); return value
                with patch.object(broker,'HeldBytes',side_effect=cancelling):
                    with self.assertRaises(store.Refused):
                        broker.GuestBrokerCall(inputs, 1)
                self.assertEqual(len(held), 1)
                self.assertEqual(held[0].fd, -1)
                inputs.check()  # no work renewal; caller's original inputs survive


if __name__ == '__main__':
    unittest.main()
