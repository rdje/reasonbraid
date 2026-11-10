"""Actual I/O for harness_mailbox_source_channel.py/harness_mailbox_source_startup.py.

Runtime qualification is controlled DATA; no native runtime or HTTP is executed.
"""
from contextlib import contextmanager
from dataclasses import asdict
import json
import os
from pathlib import Path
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
import harness_data_control as control
import harness_mailbox_source_channel as channel
import harness_mailbox_source_startup as startup_module
import harness_mailbox_source_messages as wire
from harness_mailbox_source_transport import MailboxPreparedSourceCall
from harness_mailbox_source_credential import PREFIX, SUFFIX
import harness_private_store as store
import harness_provider_fixture as transport
from test_harness_mailbox_input_match import bound
from test_harness_mailbox_request_inputs import KEY
from test_harness_mailbox_source_channel import boot, refused
from test_harness_mailbox_source_credential import begin, arguments
from test_harness_provider_fixture import PublicTool

CASES = ('positive','fragmented','before-ready','no-call','changed-source','used-call',
    'changed-during-ready','changed-during-dispatch',
    'zero','oversize','wrong-family','wrong-sequence','wrong-work','wrong-request','wrong-input',
    'wrong-cap','extra','eof','partial-prefix','partial-payload','expired',
    'delayed-receive','pending-ready','pending-dispatch','send-error')


@contextmanager
def prepared_source(*, complete=True, lifetime=30000):
    with boot(header_bytes=PREFIX+KEY.encode()+SUFFIX) as (root, read, write, originals, _), \
            bound() as (capsule, files, relative):
        begin(root, read, write, files, relative, lifetime=lifetime)
        credential = root.prepare_credential(capsule, **arguments(files))
        with patch.object(transport, 'Executable', PublicTool), \
                patch.object(transport, 'qualify_runtime', return_value={'controlled_query_data':True}), \
                transport.FixtureRuntime(files['work']) as runtime:
            call = MailboxPreparedSourceCall.from_credential(credential, runtime) if complete else None
            try:
                yield root, call, read, write, originals, capsule
            finally:
                root.finish()  # I/O/thread borrows have returned before this boundary.


def dispatch_value(root):
    return {'protocol':5, 'kind':wire.DISPATCH,
        'call':{'protocol':5,'kind':'guest_mailbox_call', **asdict(root.preparation_data.call)},
        'response_bytes':wire.MAX_RESPONSE_BYTES}


def take_ready(root, read):
    size = int.from_bytes(os.read(read,4),'big')
    payload = os.read(read,size)
    assert len(payload) == size and size <= wire.MAX_FRAME_BYTES
    labels = wire.parse_ready(payload)
    assert labels.call == root.preparation_data.call
    assert labels.response_bytes == wire.MAX_RESPONSE_BYTES
    assert root._ready_sent and root._dispatch_cut <= root.deadline


def pending(root, action, *, writing):
    entered, release, failures = threading.Event(), threading.Event(), []
    native = channel.selectors.DefaultSelector
    class Paused(native):
        def select(self, timeout=None):
            entered.set(); assert release.wait(3)
            return super().select(0)
    def invoke():
        try: action()
        except BaseException as error: failures.append(error)
    held = (root._header, root._control.fileno(), root._stdin_state._fd)
    with patch.object(channel.selectors, 'DefaultSelector', Paused):
        worker = threading.Thread(target=invoke)
        worker.start()
        try:
            assert entered.wait(2)
            assert root._active is not None and root._active[1] is writing
            refused(action)  # A duplicate cannot stop or replace the first scope.
            root.check()
            try: root.finish()
            except startup_module.MailboxSourceCleanupPending as owner:
                assert owner.owner is root
            else: raise AssertionError('active original I/O lost custody')
            assert not root._finished and all(os.fstat(fd) for fd in held)
            if writing: assert root._control._fds[1] >= 0
            else: assert root._control._fds[1] == -1
        finally:
            release.set(); worker.join(4)
    assert not worker.is_alive() and len(failures) == 1 and isinstance(failures[0],store.Refused)
    assert root._failure is failures[0] and root._active is None
    assert all(os.fstat(fd) for fd in held)
    root.finish()


def run_case(case):
    assert case in CASES
    resource.setrlimit(resource.RLIMIT_NOFILE,(256,256))
    with prepared_source(complete=case != 'no-call', lifetime=1000 if case == 'expired' else 30000) as \
            (root, call, read, write, originals, capsule):
        assert type(root) is startup_module.MailboxSourceStartup
        original_cut = root.deadline
        assert root.dispatch_data is None
        for action in (lambda: root.announce_readiness(channel=object()),
                       lambda: root.receive_dispatch(payload=b'{}'),
                       lambda: root.receive_dispatch(deadline=time.monotonic()+30)):
            try: action()
            except TypeError: pass
            else: raise AssertionError('caller selected source publication inputs')
        if case == 'before-ready':
            refused(root.receive_dispatch)
            assert root._dispatch_attempted and root.dispatch_data is None
        elif case in ('no-call','changed-source','used-call'):
            if case == 'changed-source': capsule.close()
            elif case == 'used-call':
                # Actual failed dispatch consumes its once claim before I/O;
                # readiness cannot resurrect that same failed source call.
                failure = store.Refused('controlled native launch refusal')
                with patch.object(transport.monitor,'_run',side_effect=failure):
                    refused(call.dispatch_completed)
                assert call.used and call.private_causes[0] is failure
            refused(root.announce_readiness)
            assert root._ready_attempted and not root._ready_sent
        elif case == 'pending-ready':
            while True:
                try: root._control.send(b'x'*4096)
                except BlockingIOError: break
            pending(root, root.announce_readiness, writing=True)
        elif case == 'changed-during-ready':
            native_send, changed = control.FixedDataControl.send, []
            def changing_send(actual,data):
                count = native_send(actual,data[:3])
                if not changed:
                    capsule.close(); changed.append(True)
                return count
            with patch.object(control.FixedDataControl,'send',changing_send):
                refused(root.announce_readiness)
            assert changed and not root._ready_sent and root._failure is not None
            # Label bytes can have arrived before the final current check fails;
            # that never makes this actual source ready or permits dispatch.
            size = int.from_bytes(os.read(read,4),'big')
            assert wire.parse_ready(os.read(read,size)).call == root.preparation_data.call
            assert root.dispatch_data is None and not call.used
        elif case == 'send-error':
            failure = OSError('controlled readiness write failure')
            with patch.object(control.FixedDataControl,'send',side_effect=failure):
                try: root.announce_readiness()
                except OSError as error: assert error is failure
                else: raise AssertionError('write failure disappeared')
            assert root._failure is failure and not root._ready_sent
        else:
            native_send, native_recv = control.FixedDataControl.send, control.FixedDataControl.recv
            def send(actual,data): return native_send(actual,data[:3])
            changed = []
            def recv(actual,count):
                piece = native_recv(actual,min(count,3))
                if case == 'changed-during-dispatch' and piece and not changed:
                    capsule.close(); changed.append(True)
                return piece
            with patch.object(control.FixedDataControl,'send',send if case == 'fragmented' else native_send), \
                    patch.object(control.FixedDataControl,'recv',recv if case in
                        ('fragmented','changed-during-dispatch') else native_recv):
                root.announce_readiness(); take_ready(root,read)
                saved_wait_cut = root._dispatch_cut
                refused(root.announce_readiness)
                root.check(); call.check()
                if case == 'pending-dispatch':
                    pending(root, root.receive_dispatch, writing=False)
                else:
                    value = dispatch_value(root)
                    if case == 'wrong-family': value['kind'] = wire.READY
                    elif case == 'wrong-sequence':
                        value['call']['sequence'] = 2 if value['call']['sequence'] != 2 else 3
                    elif case == 'wrong-work': value['call']['work'] += '-foreign'
                    elif case == 'wrong-request': value['call']['request_sha256'] = 'c'*64
                    elif case == 'wrong-input': value['call']['input_sha256'] = 'd'*64
                    elif case == 'wrong-cap': value['response_bytes'] -= 1
                    payload = json.dumps(value,separators=(',',':')).encode('ascii')
                    frame = len(payload).to_bytes(4,'big')+payload
                    if case == 'zero': frame = b'\0'*4
                    elif case == 'oversize': frame = (wire.MAX_FRAME_BYTES+1).to_bytes(4,'big')
                    elif case == 'extra': frame += b'x'
                    elif case == 'partial-prefix': frame = frame[:2]
                    elif case == 'partial-payload': frame = frame[:-1]
                    elif case == 'eof': frame = b''
                    if case == 'expired': time.sleep(max(0,root.deadline-time.monotonic())+.02)
                    elif case == 'delayed-receive':
                        time.sleep(max(0,saved_wait_cut-time.monotonic())+.02)
                        call.check()  # Overall cut still live; wait must not restart.
                    if frame: os.write(write,frame)
                    if case in ('eof','partial-prefix','partial-payload'):
                        os.close(write); originals.remove(write)
                    if case in ('positive','fragmented'):
                        data = root.receive_dispatch()
                        assert data.call == root.preparation_data.call and root.dispatch_data is data
                        assert root._dispatch_cut == saved_wait_cut and root.deadline == original_cut
                        root.check_dispatch()
                        refused(root.receive_dispatch)
                        root.check_dispatch()  # Duplicate did not cancel first receive.
                        assert not call.used and not root._native_used
                        root.close(); refused(root.check_dispatch)
                        assert root.dispatch_data is data
                    elif case == 'eof':
                        assert root.receive_dispatch() is None and root.dispatch_data is None
                        assert root._stopped and root._cancel.is_set() and not call.used
                    else:
                        refused(root.receive_dispatch)
                        assert root.dispatch_data is None
                        if case == 'expired':
                            assert root._dispatch_attempted and root._active is None
                            # Admission cut refused before any I/O scope/read.
                            assert os.read(root._control.fileno(),len(frame)) == frame
                        else:
                            assert root._failure is not None
                        assert not call.used
        assert root.deadline == original_cut
        return {'case':case,'runtime_children':0,'http_posts':0,'dispatch_retained':root.dispatch_data is not None,
                'io_returned':root._active is None,'no_node_grant':True}


class MailboxSourceDispatchControls(unittest.TestCase):
    def test_actual_original_readiness_dispatch_and_pending_custody(self):
        for case in CASES:
            with self.subTest(case=case), \
                    tempfile.TemporaryDirectory(prefix='mailbox-source-dispatch-cache-', dir=ROOT/'target') as cache:
                result = subprocess.run([sys.executable,'-X','pycache_prefix='+cache,'-I','-B','-S',
                    __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=18)
                self.assertEqual(result.returncode,0,(case,result.stdout,result.stderr))
                value = json.loads(result.stdout); print(json.dumps(value,sort_keys=True))
                self.assertTrue(value['io_returned'])
                self.assertEqual((value['runtime_children'],value['http_posts']),(0,0))


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else:
        unittest.main()
