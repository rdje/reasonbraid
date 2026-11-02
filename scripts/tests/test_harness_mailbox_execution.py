"""Real owned diagnostic children; simulated installed VM role and metrics."""
from contextlib import contextmanager
import json
import os
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch
from pathlib import Path

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_mailbox_execution as execution
import harness_mailbox_vm as mailbox
import harness_mailbox_firmware_wire as wire
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_mailbox_vm import inputs, descriptors
from test_harness_monitored_worker import FixtureMetric
from test_harness_guest_task_answer import console, events
from probe_harness_prepared_guest import _ThreadCustody, _finish_threads

VERSION=b'QEMU emulator version '+execution.QEMU_VERSION.encode()+b'\n'


@contextmanager
def original(stdout=None,stderr=b'',*,child_code=None):
    stdout=console(events('exact final data')) if stdout is None else stdout
    with inputs() as (boot,work,data,cancelled,_),mailbox.MailboxVmPreparation(boot,work,data) as owner:
        work.create_file('controlled.stdout',stdout,maximum=execution.MAX_CAPTURE_BYTES+1)
        work.create_file('controlled.stderr',stderr,maximum=execution.MAX_CAPTURE_BYTES+1)
        code = child_code or (
            'import os,sys;os.pwrite('+str(owner._disk_fd)+',b"guest disk write",0);'
            'sys.stdout.buffer.write(open("controlled.stdout","rb").read());'
            'sys.stderr.buffer.write(open("controlled.stderr","rb").read())')
        native=subprocess.Popen;children=[];arguments=[]
        def launch(argv,**kwargs):
            arguments.append(argv)
            child=native([sys.executable,'-B','-c',code],**kwargs)
            children.append(child);return child
        try:
            with patch.object(owner._qemu,'query',return_value=VERSION,create=True) as query, \
                    patch.object(monitor,'supported_host',return_value=True), \
                    patch.object(monitor,'public_api',return_value=object()), \
                    patch.object(monitor,'OwnedMetrics',FixtureMetric), \
                    patch.object(monitor.subprocess,'Popen',side_effect=launch):
                yield owner,query,children,arguments,cancelled
        finally:
            for child in children:
                if child.returncode is None:
                    # Only a failing test can reach this guard. Never strand its
                    # actual child when assertions unwind the original work scope.
                    monitor.owned.kill_and_reap(child)
                if child.stdout is not None:child.stdout.close()
                if child.stderr is not None:child.stderr.close()



class MailboxExecutionControls(unittest.TestCase):
    def test_once_actual_child_full_capture_live_disk_and_exact_answer_data(self):
        text='\x01'*65536;raw=console(events(text))
        stderr=b'x'*(execution.MAX_CAPTURE_BYTES-len(raw))
        with original(raw,stderr) as (owner,query,children,args,_):
            result=owner.execute(1234)
            self.assertEqual((result.stdout,result.stderr),(raw,stderr))
            self.assertEqual(len(result.stdout)+len(result.stderr),524288)
            self.assertEqual(result.answer_data(),{'kind':'answer','body':text.encode()})
            self.assertTrue(result.data()['input_and_boot_reverified'])
            self.assertTrue(result.data()['child']['direct_child_reaped'])
            self.assertIsNone(result.data()['provider_usage']);self.assertIsNone(result.data()['outer_outcome'])
            self.assertEqual(owner.private_causes,());self.assertIs(owner.result,result)
            self.assertEqual(os.pread(owner._disk_read_fd,16,0)[:16],b'guest disk write')
            self.assertEqual(query.call_count,1);self.assertEqual(len(children),1)
            self.assertEqual(len(args[0]),52+2*(1+wire.MAX_PARTS))
            self.assertTrue(children[0].stdout.closed and children[0].stderr.closed)
            self.assertIsNotNone(children[0].returncode)
            owner.check() # Live mutable disk identity, never repaired initial stamp.
            with self.assertRaises(store.Refused):owner.execute(1234)
            with self.assertRaises(store.Refused):owner.arguments(1234)
            self.assertEqual(query.call_count,1);self.assertEqual(len(children),1)
            with self.assertRaises(AttributeError):result._stdout=b'replaced'
            changed=result.data();changed['child']['outcome']='forged'
            self.assertEqual(result.data()['child']['outcome'],'completed')

    def test_named_successful_nonpublishable_and_output_limit_remain_distinct(self):
        for text,reason in [('', 'empty'),('a\0b','contains_nul'),('x'*65537,'too_large')]:
            with self.subTest(reason=reason),original(console(events(text))) as (owner,_,_,_,_):
                self.assertEqual(owner.execute(1234).answer_data(),{'kind':'nonpublishable','reason':reason})
        with original(b'x'*(execution.MAX_CAPTURE_BYTES+1)) as (owner,_,children,_,_):
            result=owner.execute(1234)
            self.assertEqual(result.data()['child']['outcome'],'output_limit')
            self.assertLessEqual(len(result.stdout)+len(result.stderr),524288)
            self.assertFalse(result.data()['child']['output_complete'])
            with self.assertRaises(store.Refused):result.answer_data()
            self.assertIsNotNone(children[0].returncode)

    def test_query_failure_and_changed_input_before_final_spawn_never_retry(self):
        for stage in ('query','after-query','after-metric-preflight','part-after-metric-preflight'):
            with self.subTest(stage=stage),original() as (owner,query,children,_,_):
                failure=OSError('original controlled query failure')
                def replace_input():
                    os.rename('mailbox-input.json','original-input',src_dir_fd=owner.work.fd,dst_dir_fd=owner.work.fd)
                    owner.work.create_file('mailbox-input.json',owner.input.data,maximum=413136)
                if stage=='query':query.side_effect=failure
                elif stage=='after-query':
                    def version(*_,**__):replace_input();return VERSION
                    query.side_effect=version
                def api():
                    if stage=='after-metric-preflight':replace_input()
                    if stage=='part-after-metric-preflight':
                        name=wire.part_file(0)
                        os.rename(name,'original-part',src_dir_fd=owner.work.fd,dst_dir_fd=owner.work.fd)
                        owner.work.create_file(name,owner.input.data[:wire.PART_BYTES],maximum=wire.PART_BYTES)
                    return object()
                with patch.object(monitor,'public_api',side_effect=api):
                    with self.assertRaises((store.Refused,OSError)) as caught:owner.execute(1234)
                self.assertEqual(children,[]);self.assertEqual(query.call_count,1)
                self.assertIs(owner.private_causes[0],caught.exception)
                if stage=='query':self.assertIs(caught.exception,failure)
                with self.assertRaises(store.Refused):owner.execute(1234)
                self.assertEqual(query.call_count,1)

    def test_handled_observation_and_late_readback_causes_stay_private(self):
        with original() as (owner,_,children,_,_):
            failure=store.Refused('private actual observation cause')
            with patch.object(FixtureMetric,'sample',side_effect=failure):result=owner.execute(1234)
            self.assertIs(result.private_causes[0],failure)
            self.assertIs(owner.private_causes[0],failure)
            self.assertEqual(result.data()['child']['outcome'],'observation_unknown')
            self.assertNotIn('private actual observation cause',json.dumps(result.data()))
            self.assertIsNotNone(children[0].returncode)
            with self.assertRaises(store.Refused):result.answer_data()
        with original() as (owner,_,children,_,_):
            failure=OSError('private original readback failure')
            with patch.object(execution.vm,'verify_fd',side_effect=failure):result=owner.execute(1234)
            self.assertIs(result.private_causes[0],failure)
            self.assertFalse(result.data()['input_and_boot_reverified'])
            self.assertEqual(result.data()['child']['outcome'],'completed')
            self.assertEqual(result.stdout,console(events('exact final data')))
            self.assertIsNotNone(children[0].returncode)
            with self.assertRaises(store.Refused):result.answer_data()

    def test_pending_cleanup_keeps_actual_files_child_and_capture_until_consumed(self):
        with original() as (owner,query,children,_,_):
            held=descriptors(owner);failure=store.Refused('original pending cleanup cause')
            native=monitor.owned.kill_and_reap;calls=0
            def first_failure(child):
                nonlocal calls
                calls+=1
                for fd in held:os.fstat(fd)
                if calls==1:raise failure
                native(child)
            with patch.object(monitor.owned,'kill_and_reap',side_effect=first_failure), \
                    patch.object(runtime,'kill_and_reap',side_effect=first_failure):
                with self.assertRaises(store.Refused) as caught:owner.execute(1234)
            self.assertIs(caught.exception,failure);self.assertIs(owner.private_causes[0],failure)
            self.assertIsNone(owner.result)
            stdout,_,receipt=owner.captured_data()
            self.assertEqual(stdout,console(events('exact final data')))
            self.assertEqual(receipt['outcome'],'cleanup_unknown')
            self.assertFalse(receipt['direct_child_reaped']) # First uncertainty frozen.
            self.assertEqual(calls,2);self.assertEqual(len(children),1);self.assertEqual(query.call_count,1)
            self.assertIsNotNone(children[0].returncode)
            for fd in held:os.fstat(fd)
            with self.assertRaises(store.Refused):owner.execute(1234)

    def test_duplicate_and_concurrent_close_retain_original_query_invocation_scope(self):
        with original() as (owner,query,children,_,_):
            entered=threading.Event();release=threading.Event();errors=[];closed=[]
            held=descriptors(owner)
            def version(*_,**__):
                entered.set();release.wait()
                for fd in held:os.fstat(fd)
                return VERSION
            query.side_effect=version
            def run():
                try:owner.execute(1234)
                except BaseException as error:errors.append(error)
            def close():
                owner.close();closed.append(True)
            worker=_ThreadCustody(target=run,args=());closer=_ThreadCustody(target=close,args=())
            try:
                worker.start();self.assertTrue(entered.wait(2))
                with self.assertRaises(store.Refused):owner.execute(1234)
                closer.start();time.sleep(.03)
                self.assertFalse(closed);self.assertFalse(owner._closed)
                for fd in held:os.fstat(fd)
                self.assertEqual(children,[])
            finally:
                release.set();_finish_threads(worker,closer)
            self.assertEqual(closed,[True]);self.assertEqual(query.call_count,1)
            self.assertEqual(len(errors),1);self.assertIsInstance(errors[0],store.Refused)
            self.assertEqual(children,[])
            for fd in held:
                with self.assertRaises(OSError):os.fstat(fd)

    def test_reaped_cleanup_error_keeps_capture_and_never_retries_a_signal(self):
        with original() as (owner,_,children,_,_):
            failure=store.Refused('original reaped cleanup uncertainty')
            native=monitor.owned.kill_and_reap;calls=0
            def consumed(child):
                nonlocal calls
                calls+=1;native(child);raise failure
            with patch.object(monitor.owned,'kill_and_reap',side_effect=consumed):
                with self.assertRaises(store.Refused) as caught:owner.execute(1234)
            self.assertIs(caught.exception,failure);self.assertEqual(calls,1)
            self.assertIs(owner.private_causes[0],failure)
            self.assertIsNotNone(children[0].returncode)
            stdout,_,receipt=owner.captured_data()
            self.assertEqual(stdout,console(events('exact final data')))
            self.assertEqual(receipt['outcome'],'cleanup_unknown')
            self.assertTrue(receipt['direct_child_reaped'])
            self.assertIsNone(owner.result)

    def test_internal_body_cannot_reenter_the_same_actual_invocation(self):
        with original() as (owner,query,children,_,_):
            def version(*_,**__):
                with self.assertRaises(store.Refused):execution._execute_actual(owner,1234,start_paused=False)
                return VERSION
            query.side_effect=version
            self.assertEqual(owner.execute(1234).answer_data(),{'kind':'answer','body':b'exact final data'})
            self.assertEqual(query.call_count,1);self.assertEqual(len(children),1)

    def test_close_interruption_stays_owned_until_invocation_and_fd_cleanup_finish(self):
        with original() as (owner,query,children,_,_):
            entered=threading.Event();release=threading.Event();interrupted=threading.Event()
            execution_errors=[];close_errors=[];held=descriptors(owner)
            failure=KeyboardInterrupt('controlled original close interruption')
            native_wait=owner._execution_done.wait;waits=0
            def wait(*args,**kwargs):
                nonlocal waits
                waits+=1
                if waits==1:interrupted.set();raise failure
                return native_wait(*args,**kwargs)
            def version(*_,**__):entered.set();release.wait();return VERSION
            query.side_effect=version
            def run():
                try:owner.execute(1234)
                except BaseException as error:execution_errors.append(error)
            def close():
                try:owner.close()
                except BaseException as error:close_errors.append(error)
            worker=_ThreadCustody(target=run,args=());closer=_ThreadCustody(target=close,args=())
            with patch.object(owner._execution_done,'wait',side_effect=wait):
                try:
                    worker.start();self.assertTrue(entered.wait(2));closer.start()
                    self.assertTrue(interrupted.wait(2));self.assertEqual(close_errors,[])
                    for fd in held:os.fstat(fd)
                finally:
                    release.set();_finish_threads(worker,closer)
            self.assertEqual(close_errors,[failure]);self.assertEqual(len(execution_errors),1)
            self.assertEqual(children,[])
            for fd in held:
                with self.assertRaises(OSError):os.fstat(fd)

    def test_concurrent_second_close_waits_for_actual_descriptor_cleanup(self):
        with original() as (owner,_,children,_,_):
            entered=threading.Event();release=threading.Event();second_entered=threading.Event()
            second_returned=threading.Event();errors=[];held=descriptors(owner)
            native_close=owner._stack.close
            def stack_close():
                entered.set();release.wait();native_close()
            def close(second=False):
                if second:second_entered.set()
                try:
                    owner.close()
                    if second:second_returned.set()
                except BaseException as error:errors.append(error)
            first=_ThreadCustody(target=close,args=())
            second=_ThreadCustody(target=close,args=(True,))
            with patch.object(owner._stack,'close',side_effect=stack_close):
                try:
                    first.start();self.assertTrue(entered.wait(2));second.start()
                    self.assertTrue(second_entered.wait(2))
                    self.assertFalse(second_returned.wait(.03))
                    for fd in held:os.fstat(fd)
                finally:
                    release.set();_finish_threads(first,second)
            self.assertEqual(errors,[]);self.assertTrue(second_returned.is_set())
            self.assertEqual(children,[])
            for fd in held:
                with self.assertRaises(OSError):os.fstat(fd)


if __name__=='__main__':unittest.main()
