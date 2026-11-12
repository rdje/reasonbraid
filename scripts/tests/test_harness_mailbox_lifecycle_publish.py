"""Original lifecycle native pipes/owners; no VM/SDK/Node/accounting proof."""
import copy
import gc
import io
import json
import os
from pathlib import Path
import pickle
import select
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
import harness_mailbox_lifecycle_publish as module
import harness_mailbox_parent as parent_module
import harness_mailbox_vm_job as job_module
from harness_data_control import FixedDataControl
from harness_mailbox_answer_wire import decode_answer_frames
from harness_mailbox_lifecycle_wire import lifecycle_frame,parse_lifecycle_frame
from harness_mailbox_startup import MailboxStartupCleanupPending
from harness_mailbox_startup import MailboxStartup
from harness_mailbox_sources import MailboxProfileSources
import harness_private_store as store
from test_harness_mailbox_first_call import run_flow
from test_harness_mailbox_producer_execution import run_execution
from test_harness_serial_startup import live
from probe_harness_prepared_guest import _ThreadCustody,_finish_threads


METADATA=frozenset(('not-created','not-attempted','constructor','no-execute','parent-unknown'))


def run_lifecycle(case):
    initial={};early=[]
    close_fault=OSError('controlled consumed original source close failure')
    native_source_close=MailboxProfileSources.close;native_finish=MailboxStartup.finish
    def prepare(startup,_source,_node_write,_node_read):
        initial.update(live());startup.start_parent_watch()
    def pending(startup,source,_node_write,_node_read):
        with unittest.TestCase().assertRaises(module.MailboxFirstCallPending) as got:source.publish_lifecycle()
        assert got.exception.startup is startup
        owner=source.retained_lifecycle_publication()
        assert owner.retired and not owner.published and owner.snapshot is None and owner.bytes_sent==0
        assert source._state.execution_job.thread.ident is None
        assert owner.private_causes[0] is source.private_causes[0]
        with unittest.TestCase().assertRaises(module.MailboxFirstCallPending):source.close()
        assert not source._state.finished and not source._state.vm._closed
        early.append(owner._record)
    def inspect(startup,source,_node_write,node_read):
        state=source._state;native_send=FixedDataControl.send;native_check=module._check
        received=bytearray();sent=[];checks=[];errors=[];results=[];reader_errors=[]
        done=threading.Event();entered=threading.Event();release=threading.Event()
        worker=reader=launcher=None;flag_changed=[];answer_size=0
        first=OSError('controlled original lifecycle write failure')
        token_fault=KeyboardInterrupt('controlled lifecycle token release interruption')
        caught=[];write_fd=startup._control.write_fileno();cut=startup.deadline
        baseline=live();held={fd:pin for fd,pin in initial.items() if baseline.get(fd)==pin}
        def held_files():
            assert not state.finished and not state.vm._closed
            for fd,pin in held.items():
                row=os.fstat(fd);assert (row.st_dev,row.st_ino)==pin[:2]
        def read():
            try:
                while True:
                    if not select.select([node_read],[],[],.01)[0]:
                        if done.is_set():return
                        continue
                    piece=os.read(node_read.fileno(),3 if case=='short' else 65536)
                    assert piece;received.extend(piece)
            except BaseException as error:reader_errors.append(error)
        def send(channel,data):
            assert channel is startup._control
            owner=source.retained_lifecycle_publication()
            assert owner is not None and owner._record is startup._publishing
            assert owner._record.active is threading.current_thread()
            sent.append(True)
            if case in ('duplicate','close-active') and len(sent)==1:
                entered.set();assert release.wait(3)
            if case=='zero':return 0
            if case in ('partial-error','close-fault') and len(sent)==2:raise first
            if case=='short' and len(sent)<=2:
                raise BlockingIOError() if len(sent)==1 else InterruptedError()
            return native_send(channel,data[:7] if case in ('short','partial-error','close-fault') else data)
        def check(owner):
            checks.append(True)
            if case=='physical' and len(checks)==3:
                os.set_inheritable(write_fd,True);flag_changed.append(True)
            value=native_check(owner)
            if case=='guard-cut' and len(checks)==3:
                time.sleep(max(0,startup.deadline-time.monotonic())+.01)
            return value
        target=next(n for n,line in enumerate(Path(module.__file__).read_text().splitlines(),1)
                    if line=='        with root._lock:')
        def trace(frame,event,_arg):
            if (case=='token-interrupt' and frame.f_code is module._release.__code__
                    and event=='line' and frame.f_lineno==target and not caught):
                caught.append(token_fault);raise token_fault
            return trace
        def publish():
            previous=sys.gettrace()
            try:
                if case=='token-interrupt':sys.settrace(trace)
                results.append(source.publish_lifecycle())
            except BaseException as error:errors.append(error)
            finally:sys.settrace(previous)
        try:
            if case=='unknown-early':
                owner=source.retained_lifecycle_publication();assert early==[owner._record]
                with unittest.TestCase().assertRaises(store.Refused):source.publish_lifecycle()
                assert not select.select([node_read],[],[],0)[0]
                return {'case':case,'published':False,'bytes_sent':0,'snapshot':None}
            assert source.retained_lifecycle_publication() is None
            for invalid in (module.MailboxLifecyclePublication,lambda:source.publish_lifecycle({'copied':'body'})):
                with unittest.TestCase().assertRaises(TypeError):invalid()
            if case in ('not-attempted','constructor'):
                native_thread=threading.Thread
                def construct(*args,**kwargs):
                    if kwargs.get('name')=='mailbox-original-vm':raise first
                    return native_thread(*args,**kwargs)
                if case=='constructor':
                    with patch.object(job_module.threading,'Thread',new=construct):
                        with unittest.TestCase().assertRaises(OSError):source.prepare_execution_job()
                else:source.prepare_execution_job()
            if case=='parent-unknown':
                native_start=threading.Thread.start
                def starting(thread):
                    nonlocal launcher
                    if startup._parent is not None and thread is startup._parent.thread:
                        def later():assert release.wait(3);native_start(thread)
                        launcher=_ThreadCustody(target=later,args=());launcher.attempted=True
                        native_start(launcher.thread);raise first
                    return native_start(thread)
                with patch.object(threading.Thread,'start',new=starting):
                    with unittest.TestCase().assertRaises(OSError):startup.start_parent_watch()
                assert startup._parent.thread.ident is None
            if case=='stopped':startup.close();state.stop.set()
            if case in ('closed','close-fault'):
                startup.retained_parent_watch().close()
                if case=='close-fault':
                    consumed=state.stack.close
                    def closing():consumed();raise close_fault
                    with patch.object(state.stack,'close',side_effect=closing):
                        with unittest.TestCase().assertRaises(OSError) as got:native_source_close(source)
                    assert got.exception is close_fault and state.primary is None
                else:source.close()
                assert state.finished and state.vm._closed
            reader=_ThreadCustody(target=read,args=());reader.start()
            if case=='answer':
                answer=source.publish_answer();assert answer.published
                answer_size=answer.bytes_sent
            with patch.object(FixedDataControl,'send',new=send),patch.object(module,'_check',side_effect=check):
                if case=='closed':
                    with patch.object(io,'FileIO',side_effect=AssertionError('closed input reopened')), \
                            patch.object(os,'open',side_effect=AssertionError('closed path reopened')):publish()
                else:
                    worker=_ThreadCustody(target=publish,args=());worker.start()
                    if case in ('duplicate','close-active'):
                        assert entered.wait(3)
                        owner=source.retained_lifecycle_publication();before=source.private_causes
                        with unittest.TestCase().assertRaises(store.Refused):source.publish_lifecycle()
                        assert source.private_causes==before
                        if case=='close-active':
                            try:source.close()
                            except module.MailboxLifecyclePending as pending_close:
                                assert isinstance(pending_close,module._MailboxProducerPending)
                                assert pending_close.startup is startup and pending_close.owner.is_same_publication(owner)
                                with unittest.TestCase().assertRaises(module.MailboxLifecyclePending):pending_close.finish_cleanup()
                            else:raise AssertionError('active lifecycle retired source files')
                            held_files()
                            with unittest.TestCase().assertRaises(MailboxStartupCleanupPending):startup.finish()
                        release.set()
                    _finish_threads(worker)
            if flag_changed:os.set_inheritable(write_fd,False);flag_changed.clear()
            if launcher is not None:release.set();_finish_threads(launcher)
            done.set();_finish_threads(reader);assert not reader_errors,reader_errors
            owner=source.retained_lifecycle_publication();assert owner is not None
            assert startup.deadline==cut and state.stop.is_set()
            if case=='token-interrupt':
                assert caught and len(errors)==1 and isinstance(errors[0],module.MailboxLifecyclePending)
                assert owner.published and not owner.retired and startup._publishing is owner._record
                assert owner.private_causes[0] is source.private_causes[0] is token_fault
                with unittest.TestCase().assertRaises(module.MailboxLifecyclePending):source.close()
                held_files()
                with patch.object(FixedDataControl,'send',side_effect=AssertionError('lifecycle send repeated')):
                    errors[0].finish_cleanup()
            assert owner.retired and startup._publishing is False
            failed=case in ('zero','partial-error','close-fault','physical','guard-cut','no-execute','parent-unknown')
            if failed:
                assert len(errors)==1 and not results and not owner.published,errors
            elif case!='token-interrupt':
                assert not errors and len(results)==1 and results[0].is_same_publication(owner),errors
                assert owner.published
            if case=='answer':
                assert decode_answer_frames(startup.offer.scope_id,1,bytes(received[:answer_size]))=={
                    'kind':'answer','body':b'first Call response consumed'}
            actual=bytes(received[answer_size:]);assert owner.bytes_sent==len(actual)
            if owner.published:
                parsed=parse_lifecycle_frame(startup.offer.scope_id,actual)
                assert parsed==owner.snapshot and actual==lifecycle_frame(parsed.as_value())
                assert parsed.work_stopped and parsed.answer_published==(case=='answer')
                assert parsed.call_flow_completed==(case not in METADATA and case not in ('query-fault','join-fault','unknown'))
                assert parsed.failure_observed==(case in ('query-fault','join-fault','unknown','constructor'))
                if case in METADATA:
                    assert parsed.vm_thread==('not_created' if case=='not-created' else 'not_attempted')
                    assert parsed.capture is None and parsed.source_sequence is None
                else:
                    assert parsed.vm_thread=='joined'
                    assert (parsed.capture is None)==(case in ('query-fault','unknown'))
            if case in ('physical','guard-cut','no-execute','parent-unknown'):assert not actual and not sent
            if case in ('partial-error','close-fault'):
                assert owner.bytes_sent==7 and actual==lifecycle_frame(owner.snapshot.as_value())[:7]
                if case=='close-fault':
                    causes=source.private_causes
                    assert causes[0] is owner.private_causes[0] is close_fault
                    assert sum(error is close_fault for error in causes)==1,causes
                    assert sum(error is first for error in causes)==1,causes
                    assert owner.snapshot.failure_observed and not owner.published
                else:assert owner.private_causes[0] is first
            if case in ('query-fault','join-fault','unknown','constructor','parent-unknown'):
                assert owner.private_causes and owner.private_causes[0] is source.private_causes[0]
            if case in ('not-attempted','constructor'):
                job=source.retained_execution_job();assert job.retired and not job.joined and job._job.thread is None
                with unittest.TestCase().assertRaises(store.Refused):job.start()
            saved=owner.private_causes;record=owner._record;del owner;gc.collect();owner=source.retained_lifecycle_publication()
            assert owner._record is record and owner.private_causes==saved
            for copier in (copy.copy,copy.deepcopy,pickle.dumps):
                with unittest.TestCase().assertRaises(TypeError):copier(owner)
            with unittest.TestCase().assertRaises(store.Refused):source.publish_lifecycle()
            assert owner.private_causes==saved
            return {'case':case,'published':owner.published,'bytes_sent':owner.bytes_sent,
                    'snapshot':owner.snapshot.as_value() if owner.snapshot is not None else None}
        finally:
            release.set()
            if worker is not None:_finish_threads(worker)
            if launcher is not None:_finish_threads(launcher)
            if flag_changed:os.set_inheritable(write_fd,False)
            done.set()
            if reader is not None:_finish_threads(reader)
            owner=source.retained_lifecycle_publication()
            if owner is not None and not owner.retired:owner.finish_cleanup()
            watch=startup.retained_parent_watch()
            if watch is not None:watch.close()
    if case in METADATA:
        def metadata(startup,source,query,children,_entered,_release,pipes):
            value=inspect(startup,source,*pipes)
            assert not query.called and not children
            return value
        return run_execution('missing' if case=='no-execute' else 'normal',inspect_job=metadata,parent_pipes=True)
    original=case if case in ('query-fault','join-fault','unknown') else 'unknown-start' if case=='unknown-early' else 'normal'
    if case=='unknown':original='unknown-start'
    def flowing():
        return run_flow(original,before_flow=prepare,inspect_flow=inspect,
                        inspect_pending=pending if case=='unknown-early' else None)
    if case=='close-fault':
        # The fixture must finish all physical cleanup after the deliberately
        # consumed close reports its retained error. Keep the cause lists intact;
        # match only this exact expected object after actual confirmed closure.
        def closed(source):
            try:native_source_close(source)
            except OSError as error:
                assert error is close_fault and source._state.finished
        def finished(startup):
            try:native_finish(startup)
            except MailboxStartupCleanupPending as error:
                assert error.owner is startup and startup._finished and startup._root._finished
                assert error.causes and all(cause is close_fault for cause in error.causes)
        with patch.object(MailboxProfileSources,'close',new=closed),patch.object(MailboxStartup,'finish',new=finished):
            return flowing()
    return flowing()


class MailboxLifecyclePublicationControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-lifecycle-lookup-') as lookup:
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=45)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr));self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout);self.assertEqual(record['leftovers'],0)
        self.assertTrue(record['all_threads_joined']);self.assertEqual(record['full_input_bytes'],413136)
        self.assertFalse(record['actual_vm_qualified']);self.assertFalse(record['default_worker_activated'])
        print(result.stdout.decode().strip())
    def test_original_actual_result_snapshot_and_alias_loss(self):self.child('normal')
    def test_original_answer_send_precedes_lifecycle_snapshot(self):self.child('answer')
    def test_logical_stop_still_allows_original_cleanup_data(self):self.child('stopped')
    def test_closed_original_files_are_never_reopened(self):self.child('closed')
    def test_actual_query_failure_retains_first_error_and_no_capture(self):self.child('query-fault')
    def test_actual_join_failure_retains_late_result_and_failed_flow(self):self.child('join-fault')
    def test_unknown_start_emits_only_after_original_native_ack_and_join(self):self.child('unknown')
    def test_unknown_start_early_attempt_emits_nothing_and_preserves_custody(self):self.child('unknown-early')
    def test_actual_short_writes_eagain_and_eintr_preserve_frame(self):self.child('short')
    def test_actual_partial_error_keeps_first_cause_and_count(self):self.child('partial-error')
    def test_consumed_source_close_error_stays_first_once_before_send_error(self):self.child('close-fault')
    def test_zero_write_is_not_published(self):self.child('zero')
    def test_duplicate_does_not_take_or_fail_original_publisher(self):self.child('duplicate')
    def test_active_close_keeps_all_scopes_while_cleanup_data_finishes(self):self.child('close-active')
    def test_interrupted_token_release_retries_no_send(self):self.child('token-interrupt')
    def test_changed_original_pipe_privacy_refuses_before_byte(self):self.child('physical')
    def test_original_cut_crossing_after_wait_sends_no_byte(self):self.child('guard-cut')
    def test_missing_actual_execute_sends_no_byte(self):self.child('no-execute')
    def test_actual_absent_job_is_only_not_created_data(self):self.child('not-created')
    def test_proved_unused_job_retires_without_native_join(self):self.child('not-attempted')
    def test_actual_constructor_failure_retains_known_unattempted_data(self):self.child('constructor')
    def test_unknown_parent_start_sends_no_byte_until_actual_join(self):self.child('parent-unknown')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_lifecycle(sys.argv[2]),sort_keys=True))
    else:unittest.main()
