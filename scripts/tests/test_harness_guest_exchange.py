"""Original exchange over actual sockets/FIFOs/files; synthetic peer, no Node/VM."""
from contextlib import contextmanager
import copy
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

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_guest_broker_call import GuestBrokerCall
from harness_guest_exchange import GuestCallExchange
from harness_guest_notice_parent import GuestNoticeParent
from harness_guest_input_sender import GuestInputSender, _sources
import harness_private_store as store
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import CERTIFICATE, prepare, sources
from test_harness_provider_credentials import frame
from test_harness_worker_control import read


@contextmanager
def original(*, lifetime_seconds=3, **options):
    with sources() as (value,_,_,_):
        configure(value)
        channel,peer = socket.socketpair(); peer.settimeout(2)
        parent = GuestNoticeParent(channel, deadline=time.monotonic() + lifetime_seconds)
        try:
            with prepare(value,cancel=parent.cancel.is_set,control_channel=channel,
                         deadline=parent.deadline,**options) as inputs:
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


def source_response(peer,bridge,disposition,errors,observed,*,release=None):
    # This probe is deliberately a separate isolated process: source adoption
    # must precede all Python threads, including the original parent's watcher.
    probe = subprocess.Popen([sys.executable,'-I','-B','-S','-c',r'''
import json,os,socket,sys,time
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_guest_input_capsule import GuestInputReceiver
channel=socket.socket(fileno=0)
try:
    with GuestInputReceiver(channel,deadline=time.monotonic()+2).receive() as capsule:
        descriptors=capsule._fds
        value={'scope':capsule.scope_id,'sequence':capsule.sequence,
               'identities':[[os.fstat(fd).st_dev,os.fstat(fd).st_ino] for fd in descriptors],
               'noninheritable':all(not os.get_inheritable(fd) for fd in descriptors)}
    closed=[]
    for fd in descriptors:
        try: os.fstat(fd)
        except OSError: closed.append(True)
        else: closed.append(False)
    value['closed']=all(closed)
    print(json.dumps(value))
finally:
    channel.detach()  # stdin FileIO remains physical owner of this test slot
'''],stdin=bridge,stdout=subprocess.PIPE,stderr=subprocess.PIPE,
                             cwd=store.ROOT)
    bridge.close()
    def target():
        try:
            value = json.loads(read(peer,int.from_bytes(read(peer,4),'big')))
            output,diagnostic = probe.communicate(timeout=3)
            if probe.returncode != 0:
                raise AssertionError(diagnostic.decode())
            observed.append(json.loads(output))
            if release is not None and not release.wait(2):
                raise AssertionError('source publisher did not release notice')
            payload = json.dumps({'protocol':2,'kind':'guest_call_notice','scope_id':value['scope_id'],
                                  'sequence':value['sequence'],'disposition':disposition}).encode()
            peer.sendall(len(payload).to_bytes(4,'big')+payload)
        except BaseException as error:
            errors.append(error); peer.close()
    thread = threading.Thread(target=target,name='guest-source-exchange-peer')
    thread.start()
    return probe,thread


def drain_source_probe(probe,thread,peer):
    peer.close()
    thread.join(timeout=4)
    if thread.is_alive():
        if probe.poll() is None:
            probe.kill()
        thread.join(timeout=4)
        if thread.is_alive():
            raise AssertionError('source exchange peer did not finish')
    # communicate has one owner at a time: the coordinator returned before
    # this fallback drains any child left by its timeout/error path.
    if probe.poll() is None:
        probe.kill()
        probe.communicate()


class GuestExchangeControls(unittest.TestCase):
    def test_reply_route_requires_original_reader_before_any_publication(self):
        for source in (False, True):
            with self.subTest(source=source), original() as (inputs, parent, peer):
                bridge, receiver = socket.socketpair()
                owner = None
                try:
                    send(inputs, frame(inputs.profile))
                    owner = GuestCallExchange(inputs, parent, source_bridge=bridge if source else None)
                    with self.assertRaises(store.Refused) as caught:
                        owner.receive_response()
                    self.assertIs(owner.error, caught.exception)
                    self.assertFalse(owner.call._publication_attempted)
                    self.assertFalse(owner.call._input_export_attempted)
                    self.assertFalse(owner.call._closed)
                    self.assertIsNone(parent._call)
                    self.assertEqual(peer.recv(1), b'')
                    self.assertTrue(parent.reader_closed)
                    self.assertFalse(parent._thread.is_alive())
                    if source:
                        self.assertFalse(owner._source._attempted)
                        self.assertEqual(receiver.recvmsg(1, socket.CMSG_SPACE(64))[:2], (b'', []))
                    inputs.check()
                finally:
                    if owner is not None:
                        owner.close()
                    bridge.close()
                    receiver.close()

    def test_original_source_export_precedes_notice_and_retains_inputs_after_real_adoption(self):
        for disposition in ('refused','unknown'):
            with original() as (inputs,parent,peer):
                bridge,receiver = socket.socketpair()
                owner = None; probe = thread = None
                try:
                    send(inputs,frame(inputs.profile))
                    owner = GuestCallExchange(inputs,parent,source_bridge=bridge)
                    self.assertIs(owner._source._call,owner.call)
                    self.assertFalse(owner.call._publication_attempted)
                    self.assertFalse(owner.call._input_export_attempted)
                    descriptors = _sources(owner.call)
                    identities = [[os.fstat(fd).st_dev,os.fstat(fd).st_ino] for fd in descriptors]
                    errors = []; observed = []
                    probe,thread = source_response(peer,receiver,disposition,errors,observed)
                    notice = owner.run()
                    self.assertEqual(notice.disposition,disposition)
                    self.assertTrue(owner.call._publication_attempted)
                    self.assertTrue(owner.call._input_export_attempted)
                    thread.join(timeout=3); self.assertFalse(thread.is_alive())
                    self.assertEqual(errors,[])
                    self.assertEqual(observed,[{'scope':inputs.offer.guest.scope_id,'sequence':1,
                                                'identities':identities,'noninheritable':True,'closed':True}])
                    self.assertEqual(probe.returncode,0)
                    for fd in descriptors:
                        self.assertGreater(os.fstat(fd).st_ino,0)
                    self.assertGreater(os.fstat(bridge.fileno()).st_ino,0)
                    with self.assertRaises(store.Refused):
                        owner.run()
                    owner.close(); owner.close()
                    self.assertGreater(os.fstat(bridge.fileno()).st_ino,0)
                    inputs.check()
                finally:
                    bridge.close(); receiver.close()
                    if probe is not None:
                        drain_source_probe(probe,thread,peer)
                    if owner is not None:
                        owner.close()

    def test_source_peer_loss_keeps_original_call_error_and_outer_inputs_until_cleanup(self):
        with original() as (inputs,parent,peer):
            bridge,receiver = socket.socketpair()
            owner = None
            try:
                send(inputs,frame(inputs.profile))
                owner = GuestCallExchange(inputs,parent,source_bridge=bridge)
                receiver.close()  # fail publication after successful binding
                descriptors = _sources(owner.call)
                with self.assertRaises((store.Refused,OSError)) as caught:
                    owner.run()
                self.assertIs(owner.error,caught.exception)
                self.assertTrue(owner.call._publication_attempted)
                self.assertTrue(owner.call._input_export_attempted)
                self.assertIsNone(owner.notice)
                metadata = json.loads(read(peer,int.from_bytes(read(peer,4),'big')))
                self.assertEqual(metadata['scope_id'],inputs.offer.guest.scope_id)
                self.assertEqual(peer.recv(1),b'')
                self.assertTrue(parent.reader_closed)
                self.assertFalse(parent._thread.is_alive())
                for fd in descriptors:
                    self.assertGreater(os.fstat(fd).st_ino,0)
                self.assertGreater(os.fstat(bridge.fileno()).st_ino,0)
                inputs.check()
            finally:
                if owner is not None:
                    owner.close()
                bridge.close(); receiver.close()

    def test_source_binding_constructor_failure_closes_only_unpublished_local_call(self):
        with original() as (inputs,parent,peer):
            send(inputs,frame(inputs.profile)); captured = []; descriptors = []
            original_init = GuestBrokerCall.__init__
            def capture(call,*args):
                original_init(call,*args)
                captured.append(call)
                descriptors.extend([call.staged.body.fd,call.certificate.fd,call.staged.work.fd])
            with patch.object(GuestBrokerCall,'__init__',new=capture):
                with self.assertRaises(store.Refused):
                    GuestCallExchange(inputs,parent,source_bridge=parent.channel)
            self.assertEqual(len(captured),1)
            self.assertTrue(captured[0]._closed)
            self.assertFalse(captured[0]._publication_attempted)
            self.assertFalse(captured[0]._input_export_attempted)
            for fd in descriptors:
                with self.assertRaises(OSError):
                    os.fstat(fd)
            self.assertIsNone(parent._call)
            self.assertGreater(os.fstat(parent.channel.fileno()).st_ino,0)
            inputs.check()

    def test_source_terminal_notice_survives_post_export_cancel_guard(self):
        with original() as (inputs,parent,peer):
            bridge,receiver = socket.socketpair(); owner = None; probe = thread = None
            release = threading.Event()
            try:
                send(inputs,frame(inputs.profile))
                owner = GuestCallExchange(inputs,parent,source_bridge=bridge)
                errors = []; observed = []
                probe,thread = source_response(peer,receiver,'unknown',errors,observed,release=release)
                publish = GuestInputSender.publish
                def raced(sender):
                    publish(sender)
                    release.set()
                    if not parent.available.wait(2):
                        raise AssertionError('original source notice did not arrive')
                    raise store.Refused('controlled source post-export guard')
                with patch.object(GuestInputSender,'publish',new=raced):
                    notice = owner.run()
                self.assertEqual(notice.disposition,'unknown')
                self.assertIs(owner.notice,notice)
                self.assertIsInstance(owner.error,store.Refused)
                self.assertFalse(owner.call._closed)
                owner.call.check(); inputs.check()
                thread.join(timeout=3); self.assertFalse(thread.is_alive())
                self.assertEqual(errors,[])
                self.assertEqual(len(observed),1)
            finally:
                release.set(); bridge.close(); receiver.close()
                if probe is not None:
                    drain_source_probe(probe,thread,peer)
                if owner is not None:
                    owner.close()

    def test_source_close_drains_call_and_preserves_both_cleanup_errors(self):
        with original() as (inputs,parent,_):
            bridge,receiver = socket.socketpair(); owner = None
            try:
                send(inputs,frame(inputs.profile))
                owner = GuestCallExchange(inputs,parent,source_bridge=bridge)
                descriptors = [owner.call.staged.body.fd,owner.call.certificate.fd]
                first = OSError('source stop failure'); second = KeyboardInterrupt('call close failure')
                source_close = GuestInputSender.close; call_close = GuestBrokerCall.close
                def fail_source(sender):
                    source_close(sender); raise first
                def fail_call(call):
                    call_close(call); raise second
                with patch.object(GuestInputSender,'close',new=fail_source), \
                        patch.object(GuestBrokerCall,'close',new=fail_call):
                    with self.assertRaises(BaseExceptionGroup) as caught:
                        owner.close()
                self.assertEqual(caught.exception.exceptions,(first,second))
                for fd in descriptors:
                    with self.assertRaises(OSError):
                        os.fstat(fd)
                owner.close()
                self.assertGreater(os.fstat(bridge.fileno()).st_ino,0)
                inputs.check()
            finally:
                if owner is not None:
                    owner.close()
                bridge.close(); receiver.close()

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
                self.assertTrue(parent.reader_closed)
                self.assertFalse(parent._thread.is_alive())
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
