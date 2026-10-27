"""Original parent/call slot through real sockets/FIFOs/files and joined reader."""
from contextlib import contextmanager
import copy
import json
import os
from pathlib import Path
import pickle
import socket
import sys
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_guest_broker_call import GuestBrokerCall
from harness_guest_notice_parent import GuestNoticeParent
import harness_private_store as store
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import prepare, sources
from test_harness_guest_notice import encoded
from test_harness_worker_control import read


@contextmanager
def original(*, lifetime=3, sequence=1):
    with sources() as (value,_,_,_):
        configure(value)
        channel,parent = socket.socketpair(); parent.settimeout(2)
        watcher = GuestNoticeParent(channel,deadline=time.monotonic()+lifetime)
        try:
            with prepare(value,cancel=watcher.cancel.is_set,control_channel=channel,
                         deadline=watcher.deadline) as inputs:
                send(inputs,frame_for(inputs))
                with GuestBrokerCall(inputs,sequence) as call:
                    yield watcher,inputs,call,parent
        finally:
            watcher.close(); channel.close(); parent.close()


def frame_for(inputs):
    from test_harness_provider_credentials import frame
    return frame(inputs.profile)


def reply(parent,data):
    parent.sendall(len(data).to_bytes(4,'big')+data)


class GuestNoticeParentControls(unittest.TestCase):
    def test_original_slot_notice_taken_once_cancels_without_releasing_call_or_inputs(self):
        for disposition in ('refused','unknown'):
            with original() as (watcher,inputs,call,parent):
                fds = [call.staged.body.fd,call.certificate.fd,inputs.profile.fd,inputs.reader._fd]
                watcher.arm_notice(call)
                call.publish()
                json.loads(read(parent,int.from_bytes(read(parent,4),'big')))
                reply(parent,encoded(scope_id=inputs.offer.guest.scope_id,disposition=disposition))
                self.assertTrue(watcher.available.wait(2))
                self.assertTrue(watcher.cancel.is_set())
                self.assertEqual(watcher.reason,'call_notice')
                value = watcher.take_notice(call)
                self.assertEqual(value.disposition,disposition)
                self.assertTrue(call._publication_attempted)
                for fd in fds:
                    self.assertGreater(os.fstat(fd).st_ino,0)
                call.check(); inputs.check()
                with self.assertRaises(store.Refused):
                    watcher.take_notice(call)
                with self.assertRaises(store.Refused):
                    watcher.arm_notice(call)
                watcher.close(); self.assertFalse(watcher._thread.is_alive())
                self.assertGreaterEqual(parent.fileno(),0)  # caller owns channel closure

    def test_unarmed_input_cancels_and_cannot_be_reset_or_reinitialized(self):
        channel,parent = socket.socketpair()
        watcher = GuestNoticeParent(channel,deadline=time.monotonic()+3)
        try:
            reply(parent,encoded())
            self.assertTrue(watcher.cancel.wait(2))
            self.assertEqual(watcher.reason,'unexpected_input')
            self.assertFalse(watcher.available.is_set())
            for action in (lambda:copy.copy(watcher),lambda:copy.deepcopy(watcher),
                           lambda:pickle.dumps(watcher),lambda:setattr(watcher,'cancel',None),
                           lambda:watcher.__init__(channel,deadline=time.monotonic()+3)):
                with self.assertRaises((TypeError,AttributeError)):
                    action()
        finally:
            watcher.close(); channel.close(); parent.close()

    def test_wrong_sequence_or_arm_after_publication_refuses_and_retains_resources(self):
        for failure in ('sequence','late','duplicate'):
            with original(sequence=2 if failure=='sequence' else 1) as (watcher,inputs,call,parent):
                if failure == 'late':
                    call.publish(); read(parent,int.from_bytes(read(parent,4),'big'))
                if failure == 'duplicate':
                    watcher.arm_notice(call)
                with self.subTest(failure=failure),self.assertRaises(store.Refused):
                    watcher.arm_notice(call)
                self.assertTrue(watcher.cancel.is_set())
                self.assertEqual(watcher.reason,'invalid_notice_state')
                call.check(); inputs.check()

    def test_malformed_or_foreign_notice_never_produces_available_data(self):
        for data in (b'{}',encoded(scope_id='foreign'),encoded(sequence=2),
                     encoded(disposition='completed'),encoded()[:-1]+b',"sequence":1}'):
            with original() as (watcher,inputs,call,parent):
                watcher.arm_notice(call)
                reply(parent,data)
                self.assertTrue(watcher.cancel.wait(2))
                self.assertEqual(watcher.reason,'invalid_notice')
                self.assertFalse(watcher.available.is_set())
                with self.assertRaises(store.Refused):
                    watcher.take_notice(call)
                call.check(); inputs.check()

    def test_partial_EOF_and_bad_extents_cancel_before_notice(self):
        for data in (b'\0\0',(0).to_bytes(4,'big'),(4097).to_bytes(4,'big')):
            with original() as (watcher,inputs,call,parent):
                watcher.arm_notice(call)
                parent.sendall(data); parent.shutdown(socket.SHUT_WR)
                self.assertTrue(watcher.cancel.wait(2))
                self.assertIn(watcher.reason,('parent_closed','unexpected_input'))
                self.assertFalse(watcher.available.is_set())
                call.check(); inputs.check()

    def test_original_root_expiry_cancels_partial_frame_without_deadline_renewal(self):
        with original(lifetime=1) as (watcher,inputs,call,parent):
            cut = watcher.deadline
            watcher.arm_notice(call)
            parent.sendall(b'\0\0')
            self.assertTrue(watcher.cancel.wait(2))
            self.assertEqual(watcher.reason,'deadline')
            self.assertEqual(watcher.deadline,cut)
            self.assertEqual(inputs._deadline,cut)
            self.assertFalse(watcher.available.is_set())
            call.check(); inputs.check()
        self.assertFalse(watcher._thread.is_alive())

    def test_terminal_invalid_arm_stops_reader_without_waiting_for_root_expiry(self):
        with original() as (watcher,inputs,call,_):
            watcher.arm_notice(call)
            with self.assertRaises(store.Refused):
                watcher.arm_notice(call)
            self.assertTrue(watcher.cancel.is_set())
            watcher._thread.join(timeout=1)
            self.assertFalse(watcher._thread.is_alive(), 'cancelled parent reader lingered until root expiry')
            self.assertEqual(watcher.reason,'invalid_notice_state')
            call.check(); inputs.check()


if __name__ == '__main__':
    unittest.main()
