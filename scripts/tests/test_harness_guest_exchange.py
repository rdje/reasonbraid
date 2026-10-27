"""Original exchange over actual sockets/FIFOs/files; synthetic peer, no Node/VM."""
from contextlib import contextmanager
import copy
import json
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
from harness_guest_exchange import GuestCallExchange
from harness_guest_notice_parent import GuestNoticeParent
import harness_private_store as store
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import CERTIFICATE, prepare, sources
from test_harness_provider_credentials import frame
from test_harness_worker_control import read


@contextmanager
def original():
    with sources() as (value,_,_,_):
        configure(value)
        channel,peer = socket.socketpair(); peer.settimeout(2)
        parent = GuestNoticeParent(channel,deadline=time.monotonic()+3)
        try:
            with prepare(value,cancel=parent.cancel.is_set,control_channel=channel,
                         deadline=parent.deadline) as inputs:
                yield inputs,parent,peer
        finally:
            parent.close(); channel.close(); peer.close()


def response(peer,disposition,errors,*,release=None,close=False):
    def target():
        try:
            value = json.loads(read(peer,int.from_bytes(read(peer,4),'big')))
            if close:
                peer.close(); return
            if release is not None and not release.wait(2):
                raise AssertionError('coordinator did not release notice')
            payload = json.dumps({'protocol':2,'kind':'guest_call_notice','scope_id':value['scope_id'],
                                  'sequence':value['sequence'],'disposition':disposition}).encode()
            peer.sendall(len(payload).to_bytes(4,'big')+payload)
        except BaseException as error:
            errors.append(error); peer.close()
    thread = threading.Thread(target=target,name='guest-exchange-peer-control')
    thread.start()
    return thread


class GuestExchangeControls(unittest.TestCase):
    def test_original_notice_leaves_call_inputs_held_and_attempt_cannot_repeat(self):
        for disposition in ('refused','unknown'):
            with original() as (inputs,parent,peer):
                send(inputs,frame(inputs.profile))
                owner = GuestCallExchange(inputs,parent)
                self.assertFalse(owner.call._publication_attempted)
                fds = [owner.call.staged.body.fd,owner.call.certificate.fd,inputs.profile.fd]
                errors = []; thread = response(peer,disposition,errors)
                try:
                    for action in (lambda:copy.copy(owner),lambda:copy.deepcopy(owner),
                                   lambda:pickle.dumps(owner),lambda:setattr(owner,'_attempted',False),
                                   lambda:owner.__init__(inputs,parent)):
                        with self.assertRaises((TypeError,AttributeError)):
                            action()
                    notice = owner.run()
                    self.assertEqual(notice.disposition,disposition)
                    self.assertIs(owner.notice,notice)
                    self.assertTrue(parent.cancel.is_set())
                    self.assertFalse(owner.call._closed)
                    for fd in fds:
                        self.assertGreater(os.fstat(fd).st_ino,0)
                    owner.call.check(); inputs.check()
                    with self.assertRaises(store.Refused):
                        owner.run()
                    thread.join(timeout=2); self.assertFalse(thread.is_alive())
                    self.assertEqual(errors,[])
                    self.assertEqual(repr(owner),'<GuestCallExchange private original call custody>')
                finally:
                    peer.close(); thread.join(); owner.close()

    def test_peer_loss_after_metadata_keeps_original_error_and_call_until_explicit_close(self):
        with original() as (inputs,parent,peer):
            send(inputs,frame(inputs.profile)); owner = GuestCallExchange(inputs,parent)
            fds = [owner.call.staged.body.fd,owner.call.certificate.fd]
            errors = []; thread = response(peer,'unknown',errors,close=True)
            try:
                with self.assertRaises(store.Refused):
                    owner.run()
                self.assertIsInstance(owner.error,store.Refused)
                self.assertIsNone(owner.notice)
                self.assertTrue(owner.call._publication_attempted)
                for fd in fds:
                    self.assertGreater(os.fstat(fd).st_ino,0)
                with self.assertRaises(store.Refused):
                    owner.run()
                thread.join(timeout=2); self.assertFalse(thread.is_alive())
                self.assertEqual(errors,[])
                owner.close(); owner.close()
                for fd in fds:
                    with self.assertRaises(OSError):
                        os.fstat(fd)
                inputs.check()
            finally:
                peer.close(); thread.join(); owner.close()

    def test_source_refusal_before_bytes_retains_call_and_closes_original_channel(self):
        with original() as (inputs,parent,peer):
            send(inputs,frame(inputs.profile)); owner = GuestCallExchange(inputs,parent)
            work = owner.call.staged.work
            fd = owner.call.certificate.fd
            try:
                os.rename('certificate.pem','original.pem',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                work.create_file('certificate.pem',CERTIFICATE)
                with self.assertRaises(store.Refused):
                    owner.run()
                self.assertEqual(peer.recv(1),b'')
                self.assertGreater(os.fstat(fd).st_ino,0)
                self.assertFalse(owner.call._publication_attempted)
                self.assertEqual(work.read_file('original.pem'),CERTIFICATE)
                inputs.check()
            finally:
                owner.close()

    def test_foreign_parent_refuses_before_consuming_FIFO_or_creating_call_work(self):
        with original() as (inputs,_,_):
            channel,peer = socket.socketpair()
            foreign = GuestNoticeParent(channel,deadline=time.monotonic()+3)
            try:
                with self.assertRaises(store.Refused):
                    GuestCallExchange(inputs,foreign)
                self.assertEqual(inputs.reader.frames_read,0)
                self.assertEqual(os.listdir(inputs.profile.attempts.fd),[])
            finally:
                foreign.close(); channel.close(); peer.close()

    def test_original_notice_is_taken_when_post_send_guard_observes_its_cancellation(self):
        with original() as (inputs,parent,peer):
            send(inputs,frame(inputs.profile)); owner = GuestCallExchange(inputs,parent)
            release = threading.Event(); errors = []
            thread = response(peer,'refused',errors,release=release)
            original_publish = GuestBrokerCall.publish
            def raced(call):
                original_publish(call)
                release.set()
                if not parent.available.wait(2):
                    raise AssertionError('original notice did not arrive')
                raise store.Refused('controlled post-send cancellation')
            try:
                with patch.object(GuestBrokerCall,'publish',new=raced):
                    notice = owner.run()
                self.assertEqual(notice.disposition,'refused')
                self.assertIsInstance(owner.error,store.Refused)
                self.assertFalse(owner.call._closed)
                owner.call.check(); inputs.check()
                thread.join(timeout=2); self.assertFalse(thread.is_alive())
                self.assertEqual(errors,[])
            finally:
                release.set(); peer.close(); thread.join(); owner.close()


if __name__ == '__main__':
    unittest.main()
