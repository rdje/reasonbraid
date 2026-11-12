"""Actual original VM job/thread custody; small controlled runtime and real children."""
import copy
import gc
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
import harness_mailbox_vm_job as module
from harness_mailbox_startup import MailboxStartupCleanupPending
import harness_private_store as store
from test_harness_mailbox_producer_execution import run_execution,VERSION
from test_harness_serial_startup import live
from probe_harness_prepared_guest import _ThreadCustody,_finish_threads


def run_job(case):
    def inspect(startup,source,query,children,entered,child_release):
        state=source._state;job=None;pending=[];launcher=None
        release=threading.Event();before_entry=threading.Event()
        native_thread=threading.Thread;native_start=native_thread.start;native_join=native_thread.join
        native_run=module._run
        first=RuntimeError('controlled uncertain original VM thread start') if case=='unknown-start' else \
              KeyboardInterrupt('controlled original VM thread/join fault')
        held=live();constructed=[]
        def held_files():
            assert not state.finished and not state.vm._closed
            for fd,pin in held.items():
                row=os.fstat(fd);assert (row.st_dev,row.st_ino)==pin[:2],(fd,row,pin)
        def close_pending():
            try:source.close()
            except module.MailboxVmJobPending as actual:
                assert actual.startup is startup
                assert actual.owner.is_same_job(source.retained_execution_job())
                pending.append(actual)
            else:raise AssertionError('unjoined actual VM job lost outer scopes')
            held_files()
            with unittest.TestCase().assertRaises(MailboxStartupCleanupPending):startup.finish()
            return pending[-1]
        def constructor(*args,**kwargs):
            retained=source.retained_execution_job()
            assert retained is not None and retained._job is state.execution_job
            assert retained._job.preparing and retained._job.thread is None
            assert kwargs['target'] is module._run and kwargs['args'][0].is_same_job(retained)
            assert kwargs['name']=='mailbox-original-vm'
            constructed.append(True)
            if case=='constructor':raise first
            if case=='close-constructor':
                actual=close_pending()
                with unittest.TestCase().assertRaises(module.MailboxVmJobPending):actual.finish_cleanup()
            return native_thread(*args,**kwargs)
        try:
            with unittest.TestCase().assertRaises(TypeError):source.prepare_execution_job(target=lambda:None)
            assert state.execution_job is None
            if case=='expired':time.sleep(max(0,startup.deadline-time.monotonic())+.01)
            with patch.object(module.threading,'Thread',new=constructor):
                try:job=source.prepare_execution_job()
                except BaseException as error:
                    assert case in ('missing','expired','constructor','close-constructor'),error
                    assert error is first if case=='constructor' else isinstance(error,store.Refused)
                    job=source.retained_execution_job()
                    assert job is not None and job.private_causes[0] is source.private_causes[0] is error
                    assert not job._job.native_attempted and not job._job.preparing
                else:assert case not in ('missing','expired','constructor','close-constructor')
            assert job._job is state.execution_job and not job.joined and not job.retired
            assert job.result is None and not state.execution_attempted and not query.called and not children
            if case in ('missing','expired','constructor','close-constructor'):
                source.close();assert job.retired and not job.joined
                assert job._job.thread is None and state.finished
                return {'case':case,'joined':False,'retired':True,'causes':len(job.private_causes)}
            assert constructed==[True] and job._job.thread.ident is None
            for bad in (module.MailboxVmJob,lambda:job.start(lambda:None),lambda:job.join(1),
                        lambda:job.finish_cleanup(timeout=1),lambda:copy.copy(job),lambda:pickle.dumps(job)):
                with unittest.TestCase().assertRaises(TypeError):bad()
            with unittest.TestCase().assertRaises(store.Refused):job.join()
            with unittest.TestCase().assertRaises(store.Refused):source.execute()
            assert not job._job.start_attempted and not state.execution_attempted and not state.stop.is_set()
            original=job._job;thread=original.thread
            del job;gc.collect();job=startup.retained_profile_sources().retained_execution_job()
            assert job._job is original and original.thread is thread
            if case=='unused':
                source.close();assert job.retired and not job.joined and state.finished
                assert not job._job.native_attempted and job._job.thread is None
                return {'case':case,'joined':False,'retired':True,'causes':0}
            if case=='cancel-before':startup.close()
            if case=='query-fault':query.side_effect=first
            if case=='same-thread-close':
                def version(*_args,**_kwargs):
                    assert threading.current_thread() is thread
                    actual=close_pending()
                    with unittest.TestCase().assertRaises(module.MailboxVmJobPending):actual.finish_cleanup()
                    return VERSION
                query.side_effect=version
            def starting(actual):
                nonlocal launcher
                assert actual is thread and original.native_attempted and original.starting
                assert state.execution_job is original and original.thread is actual
                if case=='unknown-start':
                    def later():
                        assert release.wait(3)
                        native_start(actual)
                    launcher=_ThreadCustody(target=later,args=())
                    # Bypass the injected job-start seam for our separately owned
                    # native launcher; it retains the exact delayed job thread.
                    launcher.attempted=True;native_start(launcher.thread)
                    raise first
                native_start(actual)
                if case=='after-native-start':
                    assert entered.wait(3) and children
                    raise first
            # The target is fixed when the actual Thread is constructed. For
            # this control only, hold Thread.run before that target enters.
            native_thread_run=native_thread.run
            def before_run(actual):
                if actual is thread and case=='before-entry':
                    before_entry.set();assert release.wait(3)
                return native_thread_run(actual)
            with patch.object(native_thread,'start',new=starting), \
                    patch.object(native_thread,'run',new=before_run):
                try:assert job.start() is None
                except BaseException as error:
                    assert case in ('unknown-start','after-native-start','cancel-before'),error
                    if case=='cancel-before':assert isinstance(error,store.Refused)
                    else:assert error is first
                    assert job.private_causes[0] is source.private_causes[0] is error
                else:assert case not in ('unknown-start','after-native-start','cancel-before')
                with unittest.TestCase().assertRaises(store.Refused):job.start()
                if case=='before-entry':
                    assert before_entry.wait(2) and not original.entered.is_set()
                    assert state.execution_active is None and not query.called and not children
                    close_pending();release.set()
                if case=='unknown-start':
                    assert thread.ident is None and not original.entered.is_set()
                    actual=close_pending()
                    with unittest.TestCase().assertRaises(module.MailboxVmJobPending):actual.finish_cleanup()
                    assert not job.joined and not job.retired and original.thread is thread
                    release.set();_finish_threads(launcher)
                if case in ('after-native-start','close-child'):
                    assert entered.wait(3) and children and children[0].returncode is None
                    assert state.execution_active is thread
                    close_pending();child_release.set()
                if case=='cancel-before':assert job.retired and not original.native_attempted
                if case in ('normal','join-interrupt'):
                    assert original.exited.wait(3) and job.result is source.execution_result
                    assert not job.joined and not job.retired
                    # Even a completed result/body and a nonliving thread do not
                    # substitute the original uninterrupted Thread.join call.
                    if case=='normal':close_pending()
            interruptions=[]
            def joining(actual,*args,**kwargs):
                assert actual is thread
                if not interruptions:
                    interruptions.append(first);raise first
                return native_join(actual,*args,**kwargs)
            if case=='join-interrupt':
                with patch.object(native_thread,'join',new=joining):
                    with unittest.TestCase().assertRaises(module.MailboxVmJobPending) as caught:job.join()
                assert caught.exception.causes[0] is first and not job.joined and not job.retired
                close_pending();held_files()
            try:result=job.join()
            except BaseException as error:
                assert case in ('query-fault','same-thread-close','before-entry','unknown-start',
                                'after-native-start','cancel-before','join-interrupt'),error
                causes=job.private_causes
                assert causes and source.private_causes[0] is causes[0]
                if case in ('query-fault','after-native-start','join-interrupt'):assert causes[0] is first
                if case=='unknown-start':assert causes[0] is first and isinstance(error,BaseExceptionGroup)
                result=job.result
            else:assert case in ('normal','close-child')
            assert job.retired and not original.starting
            if original.native_attempted:
                assert job.joined and thread.ident is not None and not thread.is_alive() and original.exited.is_set()
            else:assert not job.joined and not query.called and not children
            if case in ('normal','close-child','after-native-start','join-interrupt'):
                assert result is source.execution_result is job.result and result is not None
                assert result.data()['child']['direct_child_reaped']
                assert query.call_count==1 and len(children)==1
            else:
                assert result is None
                if case in ('before-entry','unknown-start','cancel-before'):assert not query.called and not children
                else:assert query.call_count==1 and not children
            saved=job.private_causes
            for actual in pending:actual.finish_cleanup()
            source.close();assert job.private_causes==saved and state.finished
            with unittest.TestCase().assertRaises(store.Refused):source.prepare_execution_job()
            assert source.retained_execution_job().is_same_job(job)
            return {'case':case,'joined':job.joined,'retired':job.retired,'causes':len(saved)}
        finally:
            release.set();child_release.set()
            if launcher is not None:_finish_threads(launcher)
            retained=source.retained_execution_job()
            if retained is not None:
                # Actual cleanup only; preserve the original thread/first errors.
                retained.finish_cleanup()
    return run_execution('missing' if case=='missing' else 'close-active' if case in (
        'close-child','after-native-start') else 'normal',inspect_job=inspect)


class MailboxVmJobControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-vm-job-lookup-') as lookup:
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=25)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr));self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout)
        self.assertEqual(record['leftovers'],0);self.assertTrue(record['all_threads_joined'])
        self.assertEqual(record['full_input_bytes'],413136)
        self.assertFalse(record['actual_vm_qualified']);self.assertFalse(record['default_worker_activated'])
        print(result.stdout.decode().strip())
    def test_actual_result_exit_and_alias_loss_still_require_original_join(self):self.child('normal')
    def test_prepared_unused_job_has_no_native_borrower(self):self.child('unused')
    def test_missing_original_execute_refuses_before_thread_construction(self):self.child('missing')
    def test_original_cut_is_not_renewed_for_job_preparation(self):self.child('expired')
    def test_constructor_failure_retains_actual_original_first_cause(self):self.child('constructor')
    def test_close_during_constructor_keeps_all_original_scopes(self):self.child('close-constructor')
    def test_cancel_before_native_start_is_known_unattempted(self):self.child('cancel-before')
    def test_actual_query_failure_and_thread_join_preserve_same_cause(self):self.child('query-fault')
    def test_close_before_target_entry_cannot_retire_native_thread(self):self.child('before-entry')
    def test_runtimeerror_without_identity_remains_unknown_until_actual_start_join(self):self.child('unknown-start')
    def test_exception_after_native_start_keeps_actual_child_until_join(self):self.child('after-native-start')
    def test_active_child_close_retains_thread_and_outer_files(self):self.child('close-child')
    def test_same_vm_thread_close_returns_pending_without_joining_itself(self):self.child('same-thread-close')
    def test_interrupted_join_keeps_actual_result_and_all_outer_files(self):self.child('join-interrupt')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_job(sys.argv[2]),sort_keys=True))
    else:unittest.main()
