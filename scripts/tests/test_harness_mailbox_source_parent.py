"""Physical reader custody for harness_mailbox_source_parent.py and startup.

Includes harness_mailbox_source_startup.py. Controlled runtime, no native/HTTP.
"""
import copy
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

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
import harness_mailbox_source_parent as parent
import harness_mailbox_source_messages as wire
from harness_mailbox_source_startup import MailboxSourceCleanupPending
import harness_private_store as store
from test_harness_mailbox_source_dispatch import prepared_source, dispatch_value, take_ready
from test_harness_mailbox_source_channel import refused

CASES=('positive','lost-alias','pending-finish','eof','extra','deadline',
       'before-dispatch','start-failure','started-interrupted','join-interrupted','read-error')


def leaves(error):
    return [leaf for child in error.exceptions for leaf in leaves(child)] if isinstance(error,BaseExceptionGroup) else [error]


def run_case(case):
    resource.setrlimit(resource.RLIMIT_NOFILE,(256,256))
    with prepared_source(lifetime=1200 if case=='deadline' else 30000) as (root,call,read,write,originals,_):
        cleanup=[]
        failure=OSError('controlled original parent reader failure')
        expected=None
        try:
            assert root.retained_parent_watch() is None
            for action in (lambda:root.start_parent_watch(channel=object()),
                           lambda:root.start_parent_watch(deadline=time.monotonic()+30)):
                try:action()
                except TypeError:pass
                else:raise AssertionError('caller selected parent reader inputs')
            if case!='before-dispatch':
                root.announce_readiness();take_ready(root,read)
                os.write(write,wire.dispatch_frame(dispatch_value(root)));root.receive_dispatch()
            if case=='before-dispatch':
                refused(root.start_parent_watch)
                assert root._parent_state is not None and not root._parent_state._complete
                assert root._parent_state._reader.thread is None
                expected=root._failure
            elif case in ('start-failure','started-interrupted'):
                native=threading.Thread.start
                failure=RuntimeError('controlled start failure') if case=='start-failure' else InterruptedError('controlled started interruption')
                def start(thread):
                    assert root._parent_state is not None and root._parent_state._reader.thread is thread
                    if case=='started-interrupted':native(thread)
                    raise failure
                with patch.object(threading.Thread,'start',start):
                    try:root.start_parent_watch()
                    except BaseException as error:assert failure in leaves(error)
                    else:raise AssertionError('failed start accepted')
                assert root._parent_state._reader.closed and root.retained_parent_watch() is None
                assert root._failure is failure
                expected=failure
            else:
                owner=root.start_parent_watch();state=owner._state
                assert root._parent_state is state and state._reader.thread is not None
                assert root.retained_parent_watch()._state is state
                for action in (parent.MailboxSourceParentWatch,lambda:copy.copy(owner),
                               lambda:copy.deepcopy(owner),lambda:pickle.dumps(owner)):
                    try:action()
                    except TypeError:pass
                    else:raise AssertionError('parent owner reconstructed')
                refused(root.start_parent_watch);root.check_dispatch()
                if case=='lost-alias':
                    owner=None;owner=root.retained_parent_watch();assert owner._state is state
                if case=='pending-finish':
                    held=(root._header,root._control.fileno(),root._stdin_state._fd)
                    try:root.finish()
                    except MailboxSourceCleanupPending as pending:
                        assert pending.owner is root and any(cause is state._reader.pending for cause in pending.causes)
                    else:raise AssertionError('unjoined parent reader lost custody')
                    assert not root._finished and all(os.fstat(fd) for fd in held)
                    assert not state._reader.closed
                elif case in ('eof','extra','deadline','read-error'):
                    if case=='eof':os.close(write);originals.remove(write)
                    elif case=='extra':os.write(write,b'x')
                    elif case=='read-error':
                        native=state._reader.receive
                        def broken(*args,**kwargs):raise failure
                        with patch.object(state._reader,'receive',broken):
                            os.write(write,b'x')
                            assert root._cancel.wait(2)
                        expected=failure
                    assert root._cancel.wait(2)
                    assert not call.used and not root._native_used
                    if case!='read-error':
                        assert owner.reason=={'eof':'parent_closed','extra':'unexpected_input','deadline':'deadline'}[case]
                    refused(root.check_dispatch)
                    if case=='extra':expected=root._failure
                elif case=='join-interrupted':
                    failure=InterruptedError('controlled first reader join interruption')
                    native=state._reader.thread.join;attempts=[]
                    def join(*args,**kwargs):
                        attempts.append(True)
                        if len(attempts)==1:raise failure
                        return native(*args,**kwargs)
                    with patch.object(state._reader.thread,'join',join):
                        try:owner.close()
                        except BaseException as error:assert failure in leaves(error)
                        else:raise AssertionError('join interruption erased')
                    assert len(attempts)==2 and state._reader.closed and not state._reader.thread.is_alive()
                    expected=failure
        finally:
            try:root.finish_parent_watch()
            except BaseException as error:cleanup.extend(leaves(error))
            state=root._parent_state
            assert state is None or state._reader.closed and (state._reader.thread is None or not state._reader.thread.is_alive())
        if expected is not None:assert any(value is expected for value in cleanup)
        else:assert not cleanup,cleanup
        root.finish()
        assert root._finished and root._active is None and root._native_active is None
        return {'case':case,'reader_joined':state is None or state._reader.closed,
                'runtime_children':0,'http_posts':0,'no_node_grant':True}


class MailboxSourceParentControls(unittest.TestCase):
    def test_actual_parent_stop_join_and_failed_start_custody(self):
        for case in CASES:
            with self.subTest(case=case),tempfile.TemporaryDirectory(prefix='source-parent-cache-',dir=ROOT/'target') as cache:
                r=subprocess.run([sys.executable,'-X','pycache_prefix='+cache,'-I','-B','-S',__file__,'--child',case],
                    cwd=ROOT,capture_output=True,timeout=12)
                self.assertEqual(r.returncode,0,(case,r.stdout,r.stderr))
                value=json.loads(r.stdout);print(json.dumps(value,sort_keys=True));self.assertTrue(value['reader_joined'])


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else:unittest.main()
