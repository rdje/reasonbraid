"""Original startup/VM bridge; real children, controlled boot/runtime/metrics."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import select
import stat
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
import harness_mailbox_execution as execution
import harness_mailbox_input_wire as wire
import harness_mailbox_producer_execution as module
from harness_mailbox_execute_wire import execution_frame
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup,MailboxStartupCleanupPending
from harness_mailbox_startup_channel import CLOCK_STARTED
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_guest_task_answer import console,events
from test_harness_mailbox_input import sample,encode
from test_harness_mailbox_source_channel import prepare_native_image_baseline
from test_harness_mailbox_startup import frame
from test_harness_mailbox_startup_wire import preparation
from test_harness_mailbox_work import controlled
from test_harness_monitored_worker import FixtureMetric
from test_harness_serial_broker_worker import roles,exact
from test_harness_serial_startup import live
from probe_harness_prepared_guest import _ThreadCustody,_finish_threads

NATIVE_POPEN=subprocess.Popen
VERSION=b'QEMU emulator version '+execution.QEMU_VERSION.encode()+b'\n'


@contextmanager
def native_body(state,case,parent):
    stdout=console(events('original mailbox execution DATA'))
    state.work.create_file('controlled.stdout',stdout,maximum=execution.MAX_CAPTURE_BYTES)
    children=[];arguments=[]
    entered=threading.Event();release=threading.Event()
    class Metric(FixtureMetric):
        def sample(self):
            if case=='close-active' and not entered.is_set():
                entered.set()
                assert release.wait(5)
            return super().sample()
    code=('import time;time.sleep(30)' if case=='close-active' else
          'import sys;sys.stdout.buffer.write(open("controlled.stdout","rb").read())')
    with tempfile.TemporaryDirectory(dir=parent,prefix='native-python-lookup-') as lookup:
        def launch(argv,**kwargs):
            assert argv==state.vm.arguments(state.offer.host_control_port)
            arguments.append(argv)
            child=NATIVE_POPEN([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,'-c',code],**kwargs)
            children.append(child);return child
        try:
            with patch.object(state.vm._qemu,'query',return_value=VERSION) as query, \
                    patch.object(monitor,'supported_host',return_value=True), \
                    patch.object(monitor,'public_api',return_value=object()), \
                    patch.object(monitor,'OwnedMetrics',Metric), \
                    patch.object(monitor.subprocess,'Popen',side_effect=launch):
                yield query,children,arguments,entered,release
        finally:
            release.set()
            for child in children:
                if child.returncode is None:monitor.owned.kill_and_reap(child)
                if child.stdout is not None:child.stdout.close()
                if child.stderr is not None:child.stderr.close()
            assert list(Path(lookup).iterdir())==[]


def run_execution(case, inspect_job=None, *, parent_pipes=False):
    prepare_native_image_baseline()
    saved=os.dup(0);startup=source=controller=None
    stop=threading.Event();errors=[]
    try:
        with roles() as (bootstrap,node_write,node_read,_producer,_reply,publish), \
                tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-execution-original-') as temporary:
            parent=Path(temporary);os.dup2(bootstrap.fileno(),0,inheritable=True);publish()
            baseline=live();parent_write_fd=node_write.fileno()
            startup=MailboxStartup.from_stdio();settings=preparation()
            relative=parent.relative_to(ROOT).as_posix()
            for key,name in (('runtime_profile','runtime.json'),('provider_profile','provider.json'),
                    ('artifacts','artifacts'),('certificate','certificate.pem')):settings[key]=relative+'/'+name
            original=encode(sample())+b' '*10
            prepared=frame(settings)+b''.join(wire.input_frames(settings['scope_id'],original))
            cut=startup.startup_started+5
            def write(data):
                while data and not stop.is_set():
                    assert time.monotonic()<cut
                    if not select.select([],[node_write],[],.02)[1]:continue
                    try:count=os.write(node_write.fileno(),data)
                    except (BlockingIOError,InterruptedError):continue
                    assert count>0;data=data[count:]
                assert not data
            def parent_io():
                try:
                    assert exact(node_read,len(CLOCK_STARTED),cut)==CLOCK_STARTED
                    write(prepared)
                    size=int.from_bytes(exact(node_read,4,cut),'big')
                    assert json.loads(exact(node_read,size,cut))=={
                        'protocol':5,'kind':'guest_mailbox_ready','scope_id':settings['scope_id']}
                    if case!='missing':write(execution_frame({'protocol':5,'kind':'guest_mailbox_execute',
                        'scope_id':settings['scope_id'],'input_sha256':hashlib.sha256(original).hexdigest()}))
                except BaseException as error:errors.append(error)
            controller=threading.Thread(target=parent_io);controller.start()
            startup.announce_clock();startup.receive_input()
            with controlled(startup,parent,'original'):
                source=MailboxProfileSources.from_startup(startup).prepare_work();state=source._state
                startup.announce_readiness()
                if case!='missing':startup.receive_execution()
                controller.join(2);assert not controller.is_alive() and not errors,errors
                assert startup.input==original and len(original)==413136
                held={fd:pin for fd,pin in live().items() if fd not in baseline}
                with native_body(state,case,parent) as (query,children,args,entered,release):
                    if inspect_job is not None:
                        arguments=(startup,source,query,children,entered,release)
                        if parent_pipes:arguments+=((node_write,node_read),)
                        observed=inspect_job(*arguments)
                        assert all(child.returncode is not None and child.stdout.closed
                                   and child.stderr.closed for child in children)
                        source.close();startup.finish()
                        if parent_pipes and node_write.closed:baseline.pop(parent_write_fd)
                        assert state.finished and live()==baseline
                        assert not (parent/'credentials/unopened.key').exists()
                        return {'job':observed,'children_joined':len(children),'query_calls':query.call_count,
                            'full_input_bytes':len(original),'all_threads_joined':True,'leftovers':0,
                            'default_worker_activated':False,'actual_vm_qualified':False}
                    for bad in (lambda:source.execute(4312),lambda:source.execute(start_paused=True)):
                        try:bad()
                        except TypeError:pass
                        else:raise AssertionError('source accepted an execution selector')
                    assert not state.execution_attempted
                    failure=OSError('controlled original query/cleanup failure')
                    results=[];execution_errors=[];pending=[];worker=None
                    def check_held():
                        assert not state.finished
                        for fd,pin in held.items():
                            current=os.fstat(fd)
                            assert (current.st_dev,current.st_ino,stat.S_IFMT(current.st_mode),current.st_uid)==pin,(fd,current,pin)
                    def execute():
                        try:results.append(source.execute())
                        except BaseException as error:execution_errors.append(error)
                    try:
                        if case=='cancel':startup.close()
                        if case=='expired':time.sleep(max(0,startup.deadline-time.monotonic())+.01)
                        if case=='replaced':
                            data=state.vm.input.data
                            os.rename('mailbox-input.json','old-mailbox-input.json',src_dir_fd=state.work.fd,dst_dir_fd=state.work.fd)
                            state.work.create_file('mailbox-input.json',data,maximum=413136)
                        if case=='query-fault':query.side_effect=failure
                        if case=='same-thread-close':
                            def version(*_args,**_kwargs):
                                try:source.close()
                                except module.MailboxProducerExecutionPending as actual:
                                    assert actual.startup is startup and actual.owner.is_same_sources(source)
                                    pending.append(actual)
                                else:raise AssertionError('same-thread close retired an active execution scope')
                                check_held()
                                try:startup.finish()
                                except MailboxStartupCleanupPending as actual:assert actual.owner is startup
                                else:raise AssertionError('active execution released original imports')
                                return VERSION
                            query.side_effect=version
                        if case=='close-active':
                            worker=_ThreadCustody(target=execute,args=());worker.start()
                            assert entered.wait(3)
                            assert state.execution_active is worker.thread and not state.stop.is_set()
                            try:source.execute()
                            except store.Refused:pass
                            else:raise AssertionError('concurrent duplicate execution accepted')
                            assert not state.stop.is_set(),'duplicate canceled the actual original invocation'
                            try:source.close()
                            except module.MailboxProducerExecutionPending as actual:pending.append(actual)
                            else:raise AssertionError('active native child released original sources')
                            check_held();assert children and children[0].returncode is None
                            assert state.execution_active is worker.thread
                            release.set();_finish_threads(worker)
                            assert worker.joined
                        elif case=='pending-child':
                            native=monitor.owned.kill_and_reap;calls=[]
                            def cleanup(child):
                                calls.append(child)
                                try:
                                    check_held();assert state.execution_active is threading.current_thread()
                                except BaseException:
                                    native(child) # A control assertion must not prevent actual reaping.
                                    raise
                                if len(calls)==1:raise failure
                                native(child)
                            with patch.object(monitor.owned,'kill_and_reap',side_effect=cleanup), \
                                    patch.object(runtime,'kill_and_reap',side_effect=cleanup):execute()
                            assert len(calls)==2 and calls[0] is calls[1]
                        else:execute()
                    finally:
                        release.set()
                        if worker is not None:
                            if not worker.joined:state.stop.set()
                            _finish_threads(worker)
                    assert state.execution_attempted and state.execution_active is None
                    for child in children:
                        assert child.returncode is not None and child.stdout.closed and child.stderr.closed
                    if case in ('normal','close-active'):
                        assert not execution_errors and len(results)==1,execution_errors
                        result=results[0];assert source.execution_result is result
                        assert result.data()['input_sha256']==hashlib.sha256(original).hexdigest()
                        assert result.data()['child']['direct_child_reaped'] and result.data()['provider_usage'] is None
                        assert len(children)==len(args)==query.call_count==1
                        if case=='normal':assert result.answer_data()=={'kind':'answer','body':b'original mailbox execution DATA'}
                    else:
                        assert not results and len(execution_errors)==1,execution_errors
                        assert source.private_causes[0] is execution_errors[0]
                        assert source.execution_result is None
                        if case in ('query-fault','pending-child'):assert execution_errors[0] is failure
                        else:assert isinstance(execution_errors[0],store.Refused),execution_errors
                        if case in ('missing','cancel','expired','replaced'):assert query.call_count==0 and not children
                        if case in ('query-fault','same-thread-close'):assert query.call_count==1 and not children
                        if case=='pending-child':assert query.call_count==1 and len(children)==1
                    first=source.private_causes
                    try:source.execute()
                    except store.Refused:pass
                    else:raise AssertionError('original source execution restarted')
                    assert source.private_causes==first
                    for actual in pending:actual.finish_cleanup()
                source.close();startup.finish()
                assert state.finished and live()==baseline
                assert not (parent/'credentials/unopened.key').exists()
                return {'case':case,'children_joined':len(children),'query_calls':query.call_count,
                    'full_input_bytes':len(original),'all_threads_joined':True,'leftovers':0,
                    'execution_retained':state.execution_attempted,'result_retained':source.execution_result is not None,
                    'default_worker_activated':False,'actual_vm_qualified':False}
    finally:
        stop.set()
        if controller is not None:controller.join(2)
        if source is not None:source.close()
        if startup is not None:startup.finish()
        os.dup2(saved,0);os.close(saved)


class MailboxOriginalExecutionControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-original-parent-lookup-') as lookup:
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=25)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr));self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout)
        self.assertEqual(record['leftovers'],0);self.assertTrue(record['all_threads_joined'])
        self.assertEqual(record['full_input_bytes'],413136);self.assertTrue(record['execution_retained'])
        self.assertFalse(record['default_worker_activated']);self.assertFalse(record['actual_vm_qualified'])
        print(result.stdout.decode().strip())
    def test_original_once_vm_bridge_derives_port_and_retains_actual_result(self):self.child('normal')
    def test_missing_received_execution_starts_no_query(self):self.child('missing')
    def test_canceled_original_starts_no_query(self):self.child('cancel')
    def test_original_cut_is_not_renewed_for_execution(self):self.child('expired')
    def test_equal_byte_replaced_original_input_refuses_before_query(self):self.child('replaced')
    def test_actual_query_error_remains_first_and_does_not_retry(self):self.child('query-fault')
    def test_same_thread_close_keeps_original_files_and_imports_until_return(self):self.child('same-thread-close')
    def test_close_during_actual_child_keeps_outer_files_until_invocation_and_join(self):self.child('close-active')
    def test_actual_pending_child_cleanup_keeps_original_files_through_recovery(self):self.child('pending-child')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_execution(sys.argv[2]),sort_keys=True))
    else:unittest.main()
