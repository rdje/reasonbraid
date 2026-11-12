"""Original native mailbox parent pipes/start/join; no VM or Node qualification."""
import copy
import gc
import hashlib
import json
import os
from pathlib import Path
import pickle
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
import harness_mailbox_parent as module
from harness_data_control import FixedDataControl
from harness_mailbox_execute_wire import execution_frame
from harness_mailbox_startup import MailboxStartup,MailboxStartupCleanupPending
import harness_private_store as store
from test_harness_mailbox_producer_execution import run_execution
from test_harness_serial_startup import live
from probe_harness_prepared_guest import _ThreadCustody,_finish_threads


def run_parent(case):
    def inspect(startup,source,query,children,_entered,_child_release,pipes):
        node_write,_node_read=pipes;record=None;watch=None;launcher=receiver=None
        release=threading.Event();entered=threading.Event();receiver_errors=[]
        native_thread=threading.Thread;native_start=native_thread.start;native_run=native_thread.run
        native_join=native_thread.join;native_recv=FixedDataControl.recv
        native_physical=module._physical;physical_waits=[];physical_reads=[]
        first=RuntimeError('controlled uncertain mailbox parent start') if case=='unknown-start' else \
              OSError('controlled original parent read failure') if case=='read-fault' else \
              KeyboardInterrupt('controlled original parent construction/join fault')
        held=live();held.pop(node_write.fileno()) # The actual external writer can close for EOF.
        constructed=[];pending=[];reads=[]
        def held_files():
            assert not source._state.finished and not source._state.vm._closed
            for fd,pin in held.items():
                row=os.fstat(fd);assert (row.st_dev,row.st_ino)==pin[:2]
        def source_pending():
            try:source.close()
            except module.MailboxParentPending as actual:pending.append(actual)
            else:raise AssertionError('unjoined parent retired original source files')
            held_files()
            assert pending[-1].startup is startup
            with unittest.TestCase().assertRaises(MailboxStartupCleanupPending):startup.finish()
            return pending[-1]
        def constructor(*args,**kwargs):
            if kwargs.get('name')=='mailbox-original-parent':
                actual=startup.retained_parent_watch()
                assert actual is not None and actual._record is startup._receiving
                assert actual._record.preparing and actual._record.thread is None
                assert kwargs['target'] is module._watch and kwargs['args'][0].is_same_watch(actual)
                constructed.append(True)
                if case=='constructor':raise first
                if case=='close-constructor':
                    got=source_pending()
                    with unittest.TestCase().assertRaises(module.MailboxParentPending):got.finish_cleanup()
            return native_thread(*args,**kwargs)
        def starting(thread):
            nonlocal launcher
            actual=startup._parent
            if actual is not None and thread is actual.thread:
                assert actual.native_attempted and actual.preparing
                if case=='unknown-start':
                    def later():
                        assert release.wait(3);native_start(thread)
                    launcher=_ThreadCustody(target=later,args=());launcher.attempted=True
                    native_start(launcher.thread);raise first
                native_start(thread)
                if case=='after-start':
                    assert actual.entered.wait(2);raise first
                return
            return native_start(thread)
        def running(thread):
            if startup._parent is not None and thread is startup._parent.thread and case=='before-entry':
                entered.set();assert release.wait(3)
            return native_run(thread)
        def receiving(channel,size):
            assert channel is startup._control and size==1
            reads.append(size)
            if case=='read-fault':raise first
            if case=='same-thread-close':
                actual=startup.retained_parent_watch()
                try:actual.close()
                except module.MailboxParentPending as got:
                    assert got.owner.is_same_watch(actual);pending.append(got)
                else:raise AssertionError('parent joined itself')
                held_files()
            return native_recv(channel,size)
        def physical(owner):
            native_physical(owner)
            if threading.current_thread() is owner._record.thread:
                physical_reads.append(True)
                if case=='guard-cut' and len(physical_reads)>1 and not physical_waits:
                    physical_waits.append(True)
                    time.sleep(max(0,startup.deadline-time.monotonic())+.01)
        try:
            for bad in (module.MailboxParentWatch,lambda:startup.start_parent_watch(5)):
                with unittest.TestCase().assertRaises(TypeError):bad()
            assert startup.retained_parent_watch() is None
            if case=='active-reader':
                def receive():
                    try:startup.receive_execution()
                    except BaseException as error:receiver_errors.append(error)
                receiver=_ThreadCustody(target=receive,args=());receiver.start()
                limit=time.monotonic()+2
                while not startup._receiving and time.monotonic()<limit:time.sleep(.002)
                assert startup._receiving
                with unittest.TestCase().assertRaises(store.Refused):startup.start_parent_watch()
                assert startup.retained_parent_watch() is None and not startup.is_set()
                data=execution_frame({'protocol':5,'kind':'guest_mailbox_execute','scope_id':startup.offer.scope_id,
                                      'input_sha256':hashlib.sha256(startup.input).hexdigest()})
                assert node_write.write(data)==len(data)
                _finish_threads(receiver);assert not receiver_errors,receiver_errors
            if case=='expired':time.sleep(max(0,startup.deadline-time.monotonic())+.01)
            with patch.object(module.threading,'Thread',new=constructor), \
                    patch.object(native_thread,'start',new=starting), \
                    patch.object(native_thread,'run',new=running), \
                    patch.object(FixedDataControl,'recv',new=receiving), \
                    patch.object(module,'_physical',side_effect=physical):
                try:watch=startup.start_parent_watch()
                except BaseException as error:
                    assert case in ('missing','expired','constructor','close-constructor','unknown-start','after-start'),error
                    if case in ('constructor','unknown-start','after-start'):assert error is first
                    else:assert isinstance(error,store.Refused),error
                    watch=startup.retained_parent_watch()
                    assert watch.private_causes[0] is source.private_causes[0] is error
                else:assert case not in ('missing','expired','constructor','close-constructor','unknown-start','after-start')
                record=watch._record
                assert record is startup._receiving and not watch.joined and not watch.retired
                for copier in (copy.copy,copy.deepcopy,pickle.dumps):
                    with unittest.TestCase().assertRaises(TypeError):copier(watch)
                with unittest.TestCase().assertRaises(store.Refused):startup.start_parent_watch()
                if case in ('missing','expired','constructor','close-constructor'):
                    assert not record.native_attempted and not query.called and not children
                    watch.close();assert not watch.joined and watch.retired and startup._receiving is False
                    return {'case':case,'reason':watch.reason,'joined':False,'causes':len(watch.private_causes)}
                if case=='unknown-start':
                    assert record.thread.ident is None and not record.entered.is_set()
                    got=source_pending()
                    with unittest.TestCase().assertRaises(module.MailboxParentPending):got.finish_cleanup()
                    assert node_write.write(b'q')==1
                    release.set();_finish_threads(launcher);watch.close()
                    assert not reads and startup._control.recv(1)==b'q'
                elif case=='before-entry':
                    assert entered.wait(2) and not record.entered.is_set()
                    source_pending();release.set();watch.close()
                    assert not reads
                else:
                    assert record.entered.wait(2)
                    if case=='eof':node_write.close()
                    if case in ('extra','read-fault','same-thread-close','guard-cut'):assert node_write.write(b'xy')==2
                    if case=='external-stop':startup.close()
                    if case in ('eof','extra','read-fault','same-thread-close','deadline','after-start','external-stop','guard-cut'):
                        assert record.exited.wait(max(.1,startup.deadline-time.monotonic())+1)
                        assert not watch.retired and not watch.joined
                        source_pending()
                    elif case not in ('join-interrupt','token-interrupt'):
                        assert not startup.is_set() and not source._state.stop.is_set()
                        with unittest.TestCase().assertRaises(store.Refused):startup.receive_execution()
                        assert not startup.is_set()
                        source_pending()
            # All injected start/read seams have unwound before final cleanup.
            thread=record.thread;del watch;gc.collect();watch=startup.retained_parent_watch()
            assert watch._record is record and record.thread is thread
            if case=='join-interrupt':
                calls=[]
                def joining(actual,*args,**kwargs):
                    assert actual is thread
                    calls.append(True)
                    if len(calls)==1:raise first
                    return native_join(actual,*args,**kwargs)
                with patch.object(native_thread,'join',new=joining):
                    with unittest.TestCase().assertRaises(module.MailboxParentPending) as got:watch.close()
                assert got.exception.causes[0] is first and not watch.retired and not watch.joined
                source_pending();watch.close();assert watch.private_causes[0] is first
            elif case=='token-interrupt':
                target=next(n for n,line in enumerate(Path(module.__file__).read_text().splitlines(),1)
                            if line=='            with root._lock:')
                caught=[]
                def trace(frame,event,_arg):
                    if (frame.f_code is module.MailboxParentWatch.close.__code__ and event=='line'
                            and frame.f_lineno==target and not caught):
                        caught.append(first);raise first
                    return trace
                previous=sys.gettrace()
                try:
                    sys.settrace(trace)
                    with unittest.TestCase().assertRaises(module.MailboxParentPending):watch.close()
                finally:sys.settrace(previous)
                assert caught and watch.joined and watch.retired and startup._receiving is record
                assert watch.private_causes[0] is first
                with unittest.TestCase().assertRaises(MailboxStartupCleanupPending):startup.finish()
                # The repeat must only clear the retained token, with no second
                # native join or descriptor close after the completed first join.
                with patch.object(native_thread,'join',side_effect=AssertionError('native join repeated')):watch.close()
                assert startup._receiving is False
            else:watch.close()
            for got in pending:got.finish_cleanup()
            assert watch.joined and watch.retired and not thread.is_alive() and record.exited.is_set()
            assert startup._receiving is False and not query.called and not children
            expected={'eof':'parent_closed','extra':'unexpected_input','read-fault':'reader_error',
                      'same-thread-close':'unexpected_input','deadline':'deadline','guard-cut':'deadline'}
            if case in expected:assert watch.reason==expected[case],watch.reason
            if case in ('read-fault','unknown-start','after-start','join-interrupt','token-interrupt'):
                assert watch.private_causes[0] is source.private_causes[0] is first
            if case in ('eof','deadline','normal','active-reader','before-entry','external-stop','guard-cut'):
                assert not watch.private_causes
            if case=='guard-cut':
                assert physical_waits and not reads and startup._control.recv(2)==b'xy'
            if case=='extra':
                assert len(reads)==1 and startup._control.recv(1)==b'y'
            saved=watch.private_causes;watch.close()
            assert watch.private_causes==saved
            source.close();assert source._state.finished
            return {'case':case,'reason':watch.reason,'joined':watch.joined,'causes':len(saved)}
        finally:
            release.set()
            if receiver is not None:
                if not receiver.joined:startup.close()
                _finish_threads(receiver)
            if launcher is not None:_finish_threads(launcher)
            retained=startup.retained_parent_watch()
            if retained is not None:retained.close()
    return run_execution('missing' if case in ('missing','active-reader') else 'normal',
                         inspect_job=inspect,parent_pipes=True)


class MailboxParentControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-parent-lookup-') as lookup:
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=25)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr));self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout);self.assertEqual(record['leftovers'],0)
        self.assertTrue(record['all_threads_joined']);self.assertEqual(record['full_input_bytes'],413136)
        self.assertEqual(record['children_joined'],0);self.assertEqual(record['query_calls'],0)
        self.assertFalse(record['actual_vm_qualified']);self.assertFalse(record['default_worker_activated'])
        print(result.stdout.decode().strip())
    def test_original_read_claim_alias_loss_and_idle_close(self):self.child('normal')
    def test_missing_received_execute_constructs_no_thread(self):self.child('missing')
    def test_actual_execution_reader_keeps_its_claim_without_cancellation(self):self.child('active-reader')
    def test_expired_original_cut_is_not_renewed_by_factory(self):self.child('expired')
    def test_constructor_failure_retains_first_error_and_known_unattempted_state(self):self.child('constructor')
    def test_close_during_construction_preserves_original_files(self):self.child('close-constructor')
    def test_actual_parent_eof_stops_work_but_still_needs_native_join(self):self.child('eof')
    def test_extra_input_reads_only_one_byte_and_refuses(self):self.child('extra')
    def test_actual_native_pipe_read_failure_remains_first(self):self.child('read-fault')
    def test_original_deadline_stops_watch_without_a_new_timer(self):self.child('deadline')
    def test_cut_crossing_physical_check_sends_no_read_after_wait(self):self.child('guard-cut')
    def test_external_stop_retires_only_after_join(self):self.child('external-stop')
    def test_close_before_target_entry_retains_sole_read_token(self):self.child('before-entry')
    def test_runtimeerror_without_identity_is_unknown_until_actual_start_join(self):self.child('unknown-start')
    def test_fault_after_native_start_preserves_same_thread(self):self.child('after-start')
    def test_same_reader_thread_close_never_joins_itself(self):self.child('same-thread-close')
    def test_interrupted_join_preserves_actual_first_cause_and_files(self):self.child('join-interrupt')
    def test_interrupted_token_release_retries_no_native_join(self):self.child('token-interrupt')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_parent(sys.argv[2]),sort_keys=True))
    else:unittest.main()
