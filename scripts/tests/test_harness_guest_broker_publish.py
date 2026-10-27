"""Actual bound socket publication/partial writes/backpressure; no Node/provider."""
import os
from pathlib import Path
import socket
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_guest_broker_call import GuestBrokerCall
import harness_guest_call as codec
import harness_private_store as store
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import CERTIFICATE, prepare, sources
from test_harness_provider_credentials import frame
from test_harness_worker_control import read


class GuestBrokerPublishControls(unittest.TestCase):
    def test_exact_original_bound_channel_send_once_and_success_retains_borrowed_channel_inputs(self):
        with sources() as (value, _, _, _):
            configure(value); cancel = threading.Event()
            channel, parent = socket.socketpair(); parent.settimeout(2)
            with channel, parent:
                with prepare(value,cancel=cancel.is_set,control_channel=channel) as inputs:
                    self.assertIs(inputs._control_channel, channel)
                    send(inputs, frame(inputs.profile))
                    with GuestBrokerCall(inputs,1) as call:
                        self.assertIsNone(call.publish())
                        payload = read(parent,int.from_bytes(read(parent,4),'big'))
                        offer = codec.parse_offer(payload)
                        self.assertEqual((offer.scope_id,offer.sequence,offer.work),
                                         (inputs.offer.guest.scope_id,1,call.staged.work_relative))
                        call.check_preparation(); inputs.check_preparation()
                    self.assertGreaterEqual(channel.fileno(), 0)
                # The worker owns this borrowed control and its watcher lifetime.
                self.assertGreaterEqual(channel.fileno(), 0)

    def test_second_attempt_and_unbound_preparation_refuse_without_reset(self):
        for bound in (False,True):
            with sources() as (value, _, _, _):
                configure(value); cancel = threading.Event()
                channel, parent = socket.socketpair(); parent.settimeout(2)
                with channel, parent, prepare(value,cancel=cancel.is_set,
                        control_channel=channel if bound else None) as inputs:
                    send(inputs, frame(inputs.profile))
                    with GuestBrokerCall(inputs,1) as call:
                        if bound:
                            call.publish()
                            read(parent,int.from_bytes(read(parent,4),'big'))
                        with self.assertRaises(store.Refused):
                            call.publish()
                        self.assertTrue(call._publication_attempted)
                        call.check()  # no input release or accounting inference
                        if bound:
                            self.assertEqual(channel.fileno(), -1)
                            self.assertEqual(parent.recv(1), b'')

    def test_source_replacement_and_wrong_channel_flags_refuse_before_bytes(self):
        for failure in ('source','blocking'):
            with sources() as (value, _, _, _):
                configure(value); cancel = threading.Event()
                channel, parent = socket.socketpair(); parent.settimeout(2)
                with channel,parent,prepare(value,cancel=cancel.is_set,control_channel=channel) as inputs:
                    send(inputs,frame(inputs.profile))
                    with GuestBrokerCall(inputs,1) as call:
                        if failure == 'source':
                            work = call.staged.work
                            os.rename('certificate.pem','original.pem',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                            work.create_file('certificate.pem',CERTIFICATE)
                        else:
                            channel.setblocking(True)
                        with self.subTest(failure=failure), self.assertRaises(store.Refused):
                            call.publish()
                        self.assertEqual(channel.fileno(), -1)
                        self.assertEqual(parent.recv(1), b'')
                        inputs.check_preparation()

    def test_partial_actual_send_then_original_cancel_poison_retains_call_FDs(self):
        with sources() as (value, _, _, _):
            configure(value); cancel = threading.Event()
            channel,parent = socket.socketpair(); parent.settimeout(2)
            with channel,parent,prepare(value,cancel=cancel.is_set,control_channel=channel) as inputs:
                send(inputs,frame(inputs.profile))
                with GuestBrokerCall(inputs,1) as call:
                    fds = [call.staged.body.fd,call.staged.work.fd,call.certificate.fd]
                    original_send = socket.socket.send
                    def partial(sock,data,*args,**kwargs):
                        count = original_send(sock,data[:4],*args,**kwargs)
                        cancel.set(); return count
                    with patch.object(socket.socket,'send',new=partial):
                        with self.assertRaises(store.Refused):
                            call.publish()
                    prefix = parent.recv(1024)
                    self.assertEqual(len(prefix),4)
                    self.assertGreater(int.from_bytes(prefix,'big'),0)
                    self.assertEqual(parent.recv(1),b'')
                    self.assertEqual(channel.fileno(),-1)
                    for fd in fds:
                        self.assertGreater(os.fstat(fd).st_ino,0)
                    call.check()
                    with self.assertRaises(store.Refused):
                        call.publish()

    def test_real_backpressure_cannot_renew_original_root_cut(self):
        with sources() as (value, _, _, _):
            configure(value); cancel = threading.Event(); cut = time.monotonic()+1
            channel,parent = socket.socketpair()
            with channel,parent,prepare(value,cancel=cancel.is_set,control_channel=channel,deadline=cut) as inputs:
                send(inputs,frame(inputs.profile))
                with GuestBrokerCall(inputs,1) as call:
                    while True:
                        try:
                            channel.send(b'x'*4096)
                        except BlockingIOError:
                            break
                    with self.assertRaises(store.Refused):
                        call.publish()
                    self.assertEqual(inputs._deadline,cut)
                    self.assertEqual(channel.fileno(),-1)
                    self.assertTrue(call._publication_attempted)
                    call.check()  # metadata still available after expired work


if __name__ == '__main__':
    unittest.main()
