"""Actual pipes/DATA for harness_mailbox_source_publication.py and source transport.

Includes harness_mailbox_source_startup.py ownership. No native/HTTP is run.
"""
from contextlib import contextmanager
import copy
import hashlib
import json
import os
from pathlib import Path
import pickle
import resource
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
import harness_mailbox_source_publication as publication
import harness_mailbox_source_transport as source_transport
import harness_mailbox_source_startup as startup_module
import harness_mailbox_source_messages as wire
import harness_data_control as control
from harness_guest_reply_pipe import GuestReplyWriter
from harness_mailbox_fixture import full_response
import harness_private_store as store
from test_harness_mailbox_source_dispatch import prepared_source, dispatch_value, take_ready
from test_harness_mailbox_source_channel import refused
from test_harness_mailbox_transport import ANSWER, padded_response
from test_harness_provider_response import output, process

CASES = ('positive','maximum','fragmented','alias-loss','nullable-usage','no-dispatch',
    'unused-call','failed-call','wrong-reply','closed-reply','changed-before-prepare',
    'cleanup-during-prepare','completion-before-body','changed-before-body',
    'changed-during-body','cancel-before-body','cancel-during-body','expired',
    'delayed-completion','pending-body','pending-completion','write-error',
    'completion-error','changed-before-completion','changed-during-completion')


@contextmanager
def reply_pipe():
    saved, read, write = os.dup(2), *os.pipe()
    reply = None
    try:
        os.dup2(write, 2, inheritable=True)
        os.set_blocking(read, False)
        reply = GuestReplyWriter.from_stdio()
        yield reply, read
    finally:
        if reply is not None: reply.close()
        os.dup2(saved, 2)
        for fd in (saved, read, write): os.close(fd)


def completed(root, call, body):
    raw = output(body)
    row = process(raw)
    def engine(args, work, limits, **options):
        assert root._native_active is not None
        options['_capture'].append((raw,b'',row))
        return raw, b'', row
    with patch.object(source_transport.monitor, '_run', side_effect=engine):
        result = call.dispatch_completed()
    assert result is call._state._completed and root._native_active is None
    return result


@contextmanager
def draining(fd, expected):
    stop, done, errors, data = threading.Event(), threading.Event(), [], bytearray()
    def read():
        try:
            while len(data) < expected and not stop.is_set():
                try: part = os.read(fd, min(65536, expected-len(data)))
                except BlockingIOError:
                    stop.wait(.001); continue
                if not part: break
                data.extend(part)
        except BaseException as error: errors.append(error)
        finally: done.set()
    worker = threading.Thread(target=read)
    worker.start()
    try:
        yield data, done
    finally:
        stop.set(); worker.join(3)
        assert not worker.is_alive() and not errors, errors


def pending(root, action, reply):
    entered, release, failures = threading.Event(), threading.Event(), []
    native = publication.selectors.DefaultSelector
    class Paused(native):
        def select(self, timeout=None):
            entered.set(); assert release.wait(3)
            return super().select(0)
    def invoke():
        try: action()
        except BaseException as error: failures.append(error)
    held = (root._header, root._control.fileno(), root._control.write_fileno(), root._stdin_state._fd)
    reply_fd = reply._fd
    with patch.object(publication.selectors,'DefaultSelector',Paused):
        worker = threading.Thread(target=invoke); worker.start()
        try:
            assert entered.wait(2) and root._active[1] is True
            refused(action); root.check()  # Duplicate leaves original live.
            try: root.finish()
            except startup_module.MailboxSourceCleanupPending as error:
                assert error.owner is root
            else: raise AssertionError('active publication lost root custody')
            assert all(os.fstat(fd) for fd in held)
            if reply_fd >= 0: assert os.fstat(reply_fd) and reply._fd == reply_fd
            assert root._credential_state._value is not None and not root._finished
        finally:
            release.set(); worker.join(3)
    assert not worker.is_alive() and len(failures) == 1 and isinstance(failures[0],store.Refused)
    assert root._failure is failures[0] and root._active is None and reply._fd == -1
    root.finish()


def run_case(case):
    assert case in CASES
    resource.setrlimit(resource.RLIMIT_NOFILE,(256,256))
    with reply_pipe() as (reply, read), prepared_source() as (root, call, node_read, write, _, capsule):
        body = padded_response(wire.MAX_RESPONSE_BYTES) if case == 'maximum' else full_response(ANSWER)
        if case == 'nullable-usage':
            assert body.count(b'"input_tokens": 1') == body.count(b'"output_tokens": 1') == 2
            body = body.replace(b'"input_tokens": 1',b'"input_tokens": null').replace(b'"output_tokens": 1',b'"output_tokens": 0')
        assert root.retained_publication() is None
        if case != 'no-dispatch':
            root.announce_readiness(); take_ready(root,node_read)
            os.write(write,wire.dispatch_frame(dispatch_value(root)))
            root.receive_dispatch(); root.check_dispatch()
        if case == 'failed-call':
            with patch.object(source_transport.monitor,'_run',side_effect=store.Refused('controlled call refusal')):
                refused(call.dispatch_completed)
            assert call.used and call._state._completed is None
        elif case != 'unused-call':
            facts = completed(root,call,body)
            assert facts.response_body_for(call._state._request) == body
        if case == 'wrong-reply': target = object()
        else: target = reply
        if case == 'closed-reply': reply.close()
        elif case == 'changed-before-prepare': capsule.close()
        if case in ('no-dispatch','unused-call','failed-call','wrong-reply','closed-reply','changed-before-prepare'):
            refused(lambda: root.prepare_publication(target))
            assert root._publication_attempted and root.retained_publication() is None
            refused(lambda: root.prepare_publication(reply))
            return {'case':case,'native_children':0,'http_posts':0,'io_returned':root._active is None}
        if case == 'cleanup-during-prepare':
            native = publication._current
            held = reply._fd
            def closing(actual,state,**options):
                assert actual._publication_state is state and not state._complete
                actual.finish()
                return native(actual,state,**options)
            with patch.object(publication,'_current',closing):
                refused(lambda: root.prepare_publication(reply))
            assert root._finished and reply._fd == -1 and root.retained_publication() is None
            try: os.fstat(held)
            except OSError: pass
            else: raise AssertionError('incomplete retained reply stayed open')
            return {'case':case,'native_children':0,'http_posts':0,'io_returned':True}
        owner = root.prepare_publication(reply)
        state = owner._state
        assert state is root._publication_state and state._facts is call._state._completed
        for action in (publication.MailboxSourcePublication, lambda: copy.copy(owner),
                       lambda: copy.deepcopy(owner), lambda: pickle.dumps(owner),
                       lambda: setattr(owner,'_state',object()),
                       lambda: root.prepare_publication(reply,body=body),
                       lambda: owner.send_response(deadline=time.monotonic()+30),
                       lambda: owner.send_completion(channel=object())):
            try: action()
            except (TypeError,AttributeError): pass
            else: raise AssertionError('caller supplied publication authority')
        refused(lambda: root.prepare_publication(reply))
        if case == 'alias-loss':
            owner = None; owner = root.retained_publication(); assert owner._state is state
        original_cut = state._cut
        if case == 'completion-before-body': refused(owner.send_completion)
        elif case == 'pending-body': pending(root,owner.send_response,reply)
        elif case == 'cancel-before-body': root.close(); refused(owner.send_response)
        elif case == 'changed-before-body': capsule.close(); refused(owner.send_response)
        elif case == 'expired':
            time.sleep(max(0,state._cut-time.monotonic())+.02)
            refused(owner.send_response); assert root._response_attempted
        else:
            native_write, changed = os.write, []
            first = OSError('controlled original reply error')
            def writing(fd,data):
                if fd != reply._fd: return native_write(fd,data)
                if case == 'write-error': raise first
                count = native_write(fd,data[:3] if case == 'fragmented' and len(data)<4096 else data[:4096])
                if case in ('cancel-during-body','changed-during-body') and not changed:
                    changed.append(True)
                    if case == 'cancel-during-body': root.close()
                    else: capsule.close()
                return count
            expected = len(state._response)+len(body)
            with draining(read,expected) as (received,done), patch.object(publication.os,'write',writing):
                if case in ('write-error','cancel-during-body','changed-during-body'):
                    if case == 'write-error':
                        try: owner.send_response()
                        except OSError as error: assert error is first and root._failure is first
                        else: raise AssertionError('actual write error disappeared')
                    else:
                        refused(owner.send_response)
                        if case == 'changed-during-body':
                            assert done.wait(2) and bytes(received) == state._response+body
                    assert not owner.response_sent and not owner.completion_sent
                    refused(owner.send_completion)
                else:
                    owner.send_response(); assert done.wait(2)
                    assert owner.response_sent and not owner.completion_sent and reply._fd == -1
                    size = int.from_bytes(received[:4],'big')
                    labels = wire.parse_response(bytes(received[4:4+size]))
                    assert labels.call == root.preparation_data.call and bytes(received[4+size:]) == body
                    assert labels.response_bytes == len(body) and labels.response_sha256 == hashlib.sha256(body).hexdigest()
                    refused(owner.send_response); root.check()
                    if case == 'pending-completion': pending(root,owner.send_completion,reply)
                    elif case == 'delayed-completion':
                        time.sleep(max(0,state._cut-time.monotonic())+.02)
                        root._guard()  # Original overall lifetime remains live.
                        refused(owner.send_completion)
                    elif case == 'changed-before-completion': capsule.close(); refused(owner.send_completion)
                    else:
                        native_send, sent = control.FixedDataControl.send, []
                        def sending(actual,data):
                            if case == 'completion-error': raise first
                            count = native_send(actual,data[:3] if case == 'fragmented' else data)
                            if case == 'changed-during-completion' and not sent:
                                sent.append(True); capsule.close()
                            return count
                        with patch.object(control.FixedDataControl,'send',sending):
                            if case == 'completion-error':
                                try: owner.send_completion()
                                except OSError as error: assert error is first and root._failure is first
                                else: raise AssertionError('actual completion error disappeared')
                            elif case == 'changed-during-completion':
                                refused(owner.send_completion)
                                assert os.read(node_read,wire.MAX_FRAME_BYTES+4) == state._completion
                                assert not owner.completion_sent
                            else:
                                owner.send_completion(); assert owner.completion_sent
                                frame = os.read(node_read,wire.MAX_FRAME_BYTES+4)
                                count = int.from_bytes(frame[:4],'big'); assert len(frame) == count+4
                                data = wire.parse_completed(frame[4:])
                                assert data.call == labels.call and data.response_sha256 == labels.response_sha256
                                assert data.response_bytes == len(body) and data.calls == 1
                                assert (data.input_tokens,data.output_tokens) == ((None,0) if case == 'nullable-usage' else (1,1))
                                refused(owner.send_completion); root.check()
        assert state._cut == original_cut <= root.deadline
        assert root._active is None
        held_facts = call._state._completed
        root.finish()
        assert root.retained_publication()._state is state and held_facts.response_body_for(call._state._request) == body
        refused(owner.send_response); refused(owner.send_completion)
        return {'case':case,'response_sent':owner.response_sent,'completion_sent':owner.completion_sent,
                'native_children':0,'http_posts':0,'io_returned':root._active is None}


class MailboxSourcePublicationControls(unittest.TestCase):
    def test_original_private_body_completion_and_pending_custody(self):
        for case in CASES:
            with self.subTest(case=case), tempfile.TemporaryDirectory(prefix='mailbox-publish-cache-',dir=ROOT/'target') as cache:
                result = subprocess.run([sys.executable,'-X','pycache_prefix='+cache,'-I','-B','-S',
                    __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=18)
                self.assertEqual(result.returncode,0,(case,result.stdout,result.stderr))
                value = json.loads(result.stdout); print(json.dumps(value,sort_keys=True))
                self.assertTrue(value['io_returned'])
                self.assertEqual((value['native_children'],value['http_posts']),(0,0))


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else: unittest.main()
