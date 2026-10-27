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
from harness_guest_execution_grant import parse_execution_grant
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


def execution(scope, **changes):
    value = {'protocol':2,'kind':'execute_guest','scope_id':scope}
    value.update(changes)
    return json.dumps(value,separators=(',',':')).encode('ascii')


class GuestNoticeParentControls(unittest.TestCase):
    def test_original_execution_then_notice_uses_same_reader_cut_inputs_and_event(self):
        with original() as (watcher,inputs,call,parent):
            reader,cut,event = watcher._thread,watcher.deadline,watcher.cancel
            fds = [call.staged.body.fd,call.certificate.fd,inputs.profile.fd,inputs.reader._fd]
            watcher.arm_execution(inputs)
            payload = execution(inputs.offer.guest.scope_id)
            reply(parent,payload)
            self.assertTrue(watcher.execution_available.wait(2))
            self.assertFalse(watcher.cancel.is_set())
            self.assertIsNone(watcher.take_execution(inputs))
            self.assertIs(watcher._execution_inputs,inputs)
            self.assertIs(watcher._thread,reader)
            self.assertIs(watcher.cancel,event)
            self.assertEqual(watcher.deadline,cut)
            self.assertFalse(watcher.available.is_set())
            watcher.arm_notice(call)
            call.publish(); read(parent,int.from_bytes(read(parent,4),'big'))
            reply(parent,encoded(scope_id=inputs.offer.guest.scope_id,disposition='unknown'))
            self.assertTrue(watcher.available.wait(2))
            self.assertEqual(watcher.take_notice(call).disposition,'unknown')
            self.assertEqual(watcher.reason,'call_notice')
            for fd in fds:
                self.assertGreater(os.fstat(fd).st_ino,0)
            call.check(); inputs.check()
        self.assertFalse(reader.is_alive())

    def test_execution_cannot_repeat_or_skip_consumption_or_arm_twice(self):
        for failure in ('repeat_take','skip_take','early_take','repeat_arm'):
            with original() as (watcher,inputs,call,parent):
                watcher.arm_execution(inputs)
                if failure in ('repeat_take','skip_take'):
                    reply(parent,execution(inputs.offer.guest.scope_id))
                    self.assertTrue(watcher.execution_available.wait(2))
                if failure == 'repeat_take':
                    watcher.take_execution(inputs)
                action = (lambda:watcher.arm_notice(call)) if failure == 'skip_take' else (
                    (lambda:watcher.arm_execution(inputs)) if failure == 'repeat_arm' else
                    (lambda:watcher.take_execution(inputs)))
                with self.subTest(failure=failure),self.assertRaises(store.Refused):
                    action()
                self.assertTrue(watcher.cancel.is_set())
                self.assertIsNone(watcher._call)
                self.assertFalse(call._publication_attempted)
                call.check(); inputs.check()

    def test_execution_rejects_foreign_inputs_malformed_labels_and_duplicate_frame(self):
        invalid = [b'{}',execution('foreign'),execution('scope',protocol=True),
                   execution('scope',port=1234),execution('scope',kind='guest_call_notice'),
                   execution('scope')[:-1]+b',"scope_id":"scope"}']
        for payload in invalid:
            with original() as (watcher,inputs,call,parent):
                watcher.arm_execution(inputs)
                reply(parent,payload)
                self.assertTrue(watcher.cancel.wait(2))
                self.assertEqual(watcher.reason,'invalid_execution_grant')
                self.assertFalse(watcher.execution_available.is_set())
                self.assertFalse(call._publication_attempted)
                call.check(); inputs.check()
        with original() as (watcher,inputs,call,parent):
            watcher.arm_execution(inputs)
            payload = execution(inputs.offer.guest.scope_id)
            reply(parent,payload)
            self.assertTrue(watcher.execution_available.wait(2))
            watcher.take_execution(inputs)
            reply(parent,payload)
            self.assertTrue(watcher.cancel.wait(2))
            self.assertEqual(watcher.reason,'unexpected_input')
            self.assertIsNone(watcher._call)
            call.check(); inputs.check()
        with original() as (watcher,inputs,call,_):
            channel,peer = socket.socketpair()
            foreign = GuestNoticeParent(channel,deadline=watcher.deadline)
            try:
                with self.assertRaises(store.Refused):
                    foreign.arm_execution(inputs)
                self.assertTrue(foreign.cancel.is_set())
                self.assertIsNone(foreign._execution_inputs)
                self.assertFalse(watcher.cancel.is_set())
                call.check(); inputs.check()
            finally:
                foreign.close(); channel.close(); peer.close()

    def test_execution_partial_frame_EOF_and_original_expiry_never_yield_receipt(self):
        for eof in (True,False):
            with original(lifetime=1) as (watcher,inputs,call,parent):
                cut = watcher.deadline
                watcher.arm_execution(inputs)
                parent.sendall(b'\0\0')
                if eof:
                    parent.shutdown(socket.SHUT_WR)
                self.assertTrue(watcher.cancel.wait(2))
                self.assertEqual(watcher.reason,'parent_closed' if eof else 'deadline')
                self.assertFalse(watcher.execution_available.is_set())
                self.assertEqual(watcher.deadline,cut)
                self.assertIsNone(watcher._call)
                call.check(); inputs.check()

    def test_execution_parser_accepts_only_exact_bounded_data(self):
        payload = execution('scope')
        self.assertEqual(parse_execution_grant(payload),'scope')
        for bad in (b'',b'x'*4097,payload.decode(),bytearray(payload),
                    execution('scope',protocol=2.0),execution('scope',deadline=1),
                    execution('scope',command='run'),execution('bad scope')):
            with self.subTest(payload_type=type(bad)),self.assertRaises(store.Refused):
                parse_execution_grant(bad)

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
