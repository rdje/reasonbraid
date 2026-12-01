"""Native original first-Call coordination; diagnostic guest and synthetic pipe peer."""
import copy
import gc
import hashlib
import json
import os
from pathlib import Path
import pickle
import select
import socket
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
import harness_mailbox_first_call as module
from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_reply_pipe import GuestReplyWriter
from harness_mailbox_execute_wire import execution_frame
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup,MailboxStartupCleanupPending
from harness_mailbox_startup_channel import CLOCK_STARTED
import harness_mailbox_input_wire as input_wire
import harness_mailbox_source_messages as messages
import harness_monitored_worker as monitor
import harness_owned_child as owned
import harness_private_store as store
from test_harness_mailbox_input import sample,encode
from test_harness_mailbox_provider import body,frame as request_frame
from test_harness_mailbox_producer_execution import VERSION
from test_harness_mailbox_source_channel import prepare_native_image_baseline
from test_harness_mailbox_startup import frame
from test_harness_mailbox_startup_wire import preparation
from test_harness_mailbox_work import controlled
from test_harness_guest_task_answer import console,events
from test_harness_monitored_worker import FixtureMetric
from test_harness_serial_broker_worker import roles
from test_harness_serial_startup import live
from probe_harness_prepared_guest import _ThreadCustody,_finish_threads

NATIVE_POPEN=subprocess.Popen
RESPONSE=b'data: {"type":"controlled.private.reply"}\n\n'
GUEST='''import os,select,sys,time
cut=float(sys.argv[1])
def write(fd,data):
 while data:
  assert time.monotonic()<cut
  if not select.select([],[fd],[],.02)[1]:continue
  try:n=os.write(fd,data[:65536])
  except (BlockingIOError,InterruptedError):continue
  assert n>0;data=data[n:]
def read(fd,size):
 data=bytearray()
 while len(data)<size:
  assert time.monotonic()<cut
  if not select.select([fd],[],[],.02)[0]:continue
  try:part=os.read(fd,size-len(data))
  except (BlockingIOError,InterruptedError):continue
  assert part;data.extend(part)
 return bytes(data)
out=os.open('inference.out',os.O_RDWR|os.O_NONBLOCK)
incoming=os.open('inference.in',os.O_RDWR|os.O_NONBLOCK)
try:
 request=open('controlled.request','rb').read()
 write(out,b'RBINF1 '+str(len(request)).encode()+b'\\n'+request)
 header=b''
 while not header.endswith(b'\\n'):
  header+=read(incoming,1);assert len(header)<40
 tag,status,size=header.strip().split(b' ')
 assert tag==b'RBOUT1' and status==b'200' and 0<int(size)<=2097152
 response=read(incoming,int(size))
 assert response==open('controlled.response','rb').read()
 sys.stdout.buffer.write(open('controlled.console','rb').read())
finally:os.close(incoming);os.close(out)
'''


def peer_main(bridge_fd,cut,body_path,case):
    # This original endpoint receiver is a separate quiescent process. No FD
    # import occurs in the threaded guest/controller process.
    writer=GuestReplyWriter.from_stdio();capsule=None
    os.set_inheritable(bridge_fd,False)
    with socket.socket(fileno=bridge_fd) as bridge:
        bridge.setblocking(False)
        try:
            size=int.from_bytes(sys.stdin.buffer.read(4),'big')
            assert 0<size<=4096
            call=json.loads(sys.stdin.buffer.read(size))
            receiver=GuestInputReceiver(bridge,deadline=cut)
            capsule=receiver.receive();capsule.check()
            raw=os.pread(capsule._fds[1],2*1024*1024+1,0)
            assert len(capsule._fds)==8 and len(raw)==call['request_bytes']
            assert hashlib.sha256(raw).hexdigest()==call['request_sha256']
            assert (capsule.scope_id,capsule.sequence)==(call['scope_id'],call['sequence'])
            print(json.dumps({'received':8,'request_bytes':len(raw)}),flush=True)
            if sys.stdin.buffer.read(1)!=b'G':return 0
            response=(ROOT/body_path).read_bytes()
            value={'protocol':5,'kind':messages.RESPONSE,'call':call,'response_bytes':len(response),
                   'response_sha256':'0'*64 if case=='bad-reply' else hashlib.sha256(response).hexdigest()}
            data=messages.response_frame(value)+response
            while data:
                assert time.monotonic()<cut
                if not select.select([],[writer._fd],[],.02)[1]:continue
                try:count=os.write(writer._fd,data)
                except (BlockingIOError,InterruptedError):continue
                assert count>0;data=data[count:]
            return 0
        finally:
            if capsule is not None:capsule.close()
            writer.close()  # Physical stdio2 remains until this process actually exits.


def join_peer(child,cut):
    natural=False
    while child.returncode is None:
        if owned.exited_unreaped(child):natural=True;break
        if time.monotonic()>=cut:break
        time.sleep(.01)
    if child.returncode is None:owned.kill_and_reap(child)
    assert natural and child.returncode==0,('peer did not finish cleanly',child.returncode)


def run_flow(case, *, before_flow=None, inspect_flow=None, inspect_pending=None,
             answer_text='first Call response consumed'):
    prepare_native_image_baseline()
    saved=os.dup(0);startup=source=initial_task=parent_task=runner=launcher=None
    peer_child=None;vm_children=[];errors=[];failures=[];results=[];peer_records=[]
    stop=threading.Event();ready=threading.Event();release=threading.Event();launch_release=threading.Event()
    first=KeyboardInterrupt('controlled first-Call join interruption') if case=='join-fault' else \
          OSError('controlled original VM query failure') if case in ('query-fault','query-race') else \
          RuntimeError('controlled uncertain first-Call native start')
    native_start=threading.Thread.start;native_join=threading.Thread.join
    native_prepared=module._prepared_vm
    try:
        with roles() as (bootstrap,node_write,node_read,peer,reply_writer,publish), \
                tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-first-call-') as temporary:
            parent=Path(temporary);os.dup2(bootstrap.fileno(),0,inheritable=True);publish()
            # Exactly these two external peer endpoints intentionally retire on
            # transfer/final cleanup. Every other baseline descriptor survives.
            baseline={fd:pin for fd,pin in live().items() if fd not in (peer.fileno(),reply_writer.fileno())}
            startup=MailboxStartup.from_stdio();settings=preparation()
            settings['startup_lifetime_ms']=2000 if case=='expired' else 20000
            relative=parent.relative_to(ROOT).as_posix()
            for key,name in (('runtime_profile','runtime.json'),('provider_profile','provider.json'),
                    ('artifacts','artifacts'),('certificate','certificate.pem')):settings[key]=relative+'/'+name
            original=encode(sample())+b' '*10
            prepared=frame(settings)+b''.join(input_wire.input_frames(settings['scope_id'],original))
            cut=startup.startup_started+settings['startup_lifetime_ms']/1000
            lookup=parent/'peer-lookup';lookup.mkdir(mode=0o700)
            vm_lookup=parent/'vm-lookup';vm_lookup.mkdir(mode=0o700)
            response_path=parent/'peer.response';response_path.write_bytes(RESPONSE);response_path.chmod(0o600)
            def transfer(data):
                while data and not stop.is_set():
                    assert time.monotonic()<cut
                    if not select.select([],[node_write],[],.02)[1]:continue
                    try:count=os.write(node_write.fileno(),data[:65536])
                    except (BlockingIOError,InterruptedError):continue
                    assert count>0;data=data[count:]
                assert not data
            def read_parent(size):
                data=bytearray()
                while len(data)<size and not stop.is_set():
                    assert time.monotonic()<cut
                    if not select.select([node_read],[],[],.02)[0]:continue
                    part=os.read(node_read.fileno(),size-len(data));assert part;data.extend(part)
                return bytes(data) if len(data)==size else None
            def prepare_parent():
                try:
                    assert read_parent(len(CLOCK_STARTED))==CLOCK_STARTED;transfer(prepared)
                    size=int.from_bytes(read_parent(4),'big')
                    assert json.loads(read_parent(size))=={'protocol':5,'kind':'guest_mailbox_ready',
                                                         'scope_id':settings['scope_id']}
                    transfer(execution_frame({'protocol':5,'kind':'guest_mailbox_execute',
                        'scope_id':settings['scope_id'],'input_sha256':hashlib.sha256(original).hexdigest()}))
                except BaseException as error:errors.append(error)
            def parent_io():
                nonlocal peer_child
                try:
                    prefix=read_parent(4)
                    if prefix is None:return
                    size=int.from_bytes(prefix,'big');assert 0<size<=4096
                    metadata=read_parent(size);assert metadata is not None
                    command=[sys.executable,'-I','-B','-S','-X','pycache_prefix='+str(lookup),__file__,
                        '--peer',str(peer.fileno()),str(cut),response_path.relative_to(ROOT).as_posix(),case,
                        (parent/'peer-error.log').relative_to(ROOT).as_posix()]
                    peer_child=NATIVE_POPEN(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                        stderr=reply_writer,pass_fds=(peer.fileno(),),cwd=ROOT,start_new_session=True)
                    peer.close();reply_writer.close()
                    peer_child.stdin.write(prefix+metadata);peer_child.stdin.flush()
                    line=bytearray()
                    while not line.endswith(b'\n'):
                        assert time.monotonic()<cut and len(line)<4096
                        if select.select([peer_child.stdout],[],[],.02)[0]:
                            part=os.read(peer_child.stdout.fileno(),1);assert part;line.extend(part)
                    record=json.loads(line);assert record['received']==8;peer_records.append(record);ready.set()
                    if case in ('duplicate','close-active'):
                        while not release.wait(.01) and not stop.is_set():assert time.monotonic()<cut
                    if not stop.is_set():peer_child.stdin.write(b'G');peer_child.stdin.flush()
                except BaseException as error:errors.append(error);ready.set()
                finally:
                    if peer_child is not None:
                        try:
                            peer_child.stdin.close();join_peer(peer_child,cut)
                            rest=peer_child.stdout.read();assert not rest,rest
                        except BaseException as error:
                            errors.append(error)
                            report=parent/'peer-error.log'
                            if report.exists():errors.append(AssertionError(report.read_text()))
                        finally:peer_child.stdout.close()
            with controlled(startup,parent,'original'):
                initial_task=_ThreadCustody(target=prepare_parent,args=());initial_task.start()
                startup.announce_clock();startup.receive_input()
                source=MailboxProfileSources.from_startup(startup).prepare_work();state=source._state
                startup.announce_readiness();startup.receive_execution()
                _finish_threads(initial_task);assert not errors,errors
                request=request_frame(body(original)) if case!='bad-request' else b'{}'
                for name,data in (('controlled.request',request),('controlled.response',RESPONSE),
                                  ('controlled.console',console(events(answer_text)))):
                    state.work.create_file(name,data,maximum=2*1024*1024)
                if before_flow is not None:before_flow(startup,source,node_write,node_read)
                if case=='preclaimed':source.prepare_producer_inputs()
                if case=='expired':time.sleep(max(0,cut-time.monotonic())+.01)
                held={fd:pin for fd,pin in live().items() if fd not in baseline
                      and fd not in (peer.fileno(),reply_writer.fileno())}
                def held_files():
                    assert not state.finished and not state.vm._closed
                    for fd,pin in held.items():
                        row=os.fstat(fd);assert (row.st_dev,row.st_ino)==pin[:2]
                if case!='expired':
                    parent_task=_ThreadCustody(target=parent_io,args=());parent_task.start()
                stop_records=[];native_stop=state.stop.set
                def stopping():
                    native_stop()
                    if (case=='query-race' and state.execution_job is not None
                            and threading.current_thread() is state.execution_job.thread and not stop_records):
                        stop_records.append(state.primary)
                        # Expose only the actual interval after stop but before
                        # the original failure is retained. A correct ordering
                        # has no such interval and needs no artificial delay.
                        until=time.monotonic()+1
                        while state.primary is None and time.monotonic()<until:time.sleep(.002)
                first_thread=[]
                def launch(argv,**kwargs):
                    assert argv==state.vm.arguments(state.offer.host_control_port)
                    child=NATIVE_POPEN([sys.executable,'-I','-B','-S','-X',
                        'pycache_prefix='+str(vm_lookup),'-c',GUEST,str(cut)],**kwargs)
                    vm_children.append(child);return child
                def starting(thread):
                    nonlocal launcher
                    if case=='unknown-start' and state.execution_job is not None and thread is state.execution_job.thread:
                        assert state.first_call is not None
                        def later():
                            assert launch_release.wait(3);native_start(thread)
                        launcher=_ThreadCustody(target=later,args=());launcher.attempted=True
                        native_start(launcher.thread);raise first
                    return native_start(thread)
                interruptions=[]
                def joining(thread,*args,**kwargs):
                    if case=='join-fault' and state.execution_job is not None \
                            and thread is state.execution_job.thread and not interruptions:
                        interruptions.append(True);raise first
                    return native_join(thread,*args,**kwargs)
                def preflight(actual):
                    result=native_prepared(actual)
                    if case=='race-claim':
                        ready.set();assert release.wait(3)
                    return result
                def run():
                    first_thread.append(threading.current_thread())
                    try:results.append(source.run_first_call())
                    except BaseException as error:failures.append(error)
                with patch.object(state.vm._qemu,'query',side_effect=first if case in ('query-fault','query-race') else None,
                                  return_value=VERSION) as query, \
                        patch.object(monitor,'supported_host',return_value=True), \
                        patch.object(monitor,'public_api',return_value=object()), \
                        patch.object(monitor,'OwnedMetrics',FixtureMetric), \
                        patch.object(monitor.subprocess,'Popen',side_effect=launch), \
                        patch.object(threading.Thread,'start',new=starting), \
                        patch.object(threading.Thread,'join',new=joining), \
                        patch.object(module,'_prepared_vm',side_effect=preflight), \
                        patch.object(state.stop,'set',side_effect=stopping):
                    for bad in (module.MailboxFirstCall,lambda:source.run_first_call(b'caller data')):
                        with unittest.TestCase().assertRaises(TypeError):bad()
                    assert source.retained_first_call() is None
                    runner=_ThreadCustody(target=run,args=());runner.start()
                    if case in ('duplicate','close-active','race-claim'):
                        assert ready.wait(8),errors
                        assert not errors,errors
                        owner=source.retained_first_call();assert owner._record.active is runner.thread
                        assert first_thread==[runner.thread]
                        with unittest.TestCase().assertRaises(store.Refused):source.run_first_call()
                        assert not state.stop.is_set()
                        if case=='race-claim':
                            for invalid in (source.prepare_producer_inputs,source.prepare_execution_job,source.execute):
                                with unittest.TestCase().assertRaises(store.Refused):invalid()
                            assert state.producer is None and state.execution_job is None and not state.execution_attempted
                            assert not state.stop.is_set()
                        if case=='close-active':
                            try:source.close()
                            except module.MailboxFirstCallPending as actual:pending=actual
                            else:raise AssertionError('active first-Call flow lost outer scopes')
                            held_files();assert pending.startup is startup and pending.owner.is_same_controller(owner)
                            with unittest.TestCase().assertRaises(module.MailboxFirstCallPending):pending.finish_cleanup()
                            with unittest.TestCase().assertRaises(MailboxStartupCleanupPending):startup.finish()
                        release.set()
                    _finish_threads(runner)
                    owner=source.retained_first_call()
                    assert owner is not None and owner._record.active is None
                    if case=='unknown-start':
                        assert len(failures)==1 and isinstance(failures[0],module.MailboxFirstCallPending)
                        assert not owner.retired and owner.private_causes[0] is first
                        held_files()
                        with unittest.TestCase().assertRaises(module.MailboxFirstCallPending):source.close()
                        with unittest.TestCase().assertRaises(module.MailboxFirstCallPending):owner.finish_cleanup()
                        if inspect_pending is not None:inspect_pending(startup,source,node_write,node_read)
                        launch_release.set();_finish_threads(launcher)
                        watch=startup.retained_parent_watch()
                        if watch is not None:watch.close()
                        owner.finish_cleanup()
                    assert owner.retired
                    failed=case in ('bad-request','bad-reply','query-fault','query-race','close-active','preclaimed',
                                    'expired','unknown-start','join-fault')
                    if failed:
                        assert len(failures)==1 and not results and not owner.completed,failures
                        assert owner.private_causes and source.private_causes[0] is owner.private_causes[0]
                        if case in ('query-fault','query-race','unknown-start','join-fault'):
                            assert owner.private_causes[0] is first,(owner.private_causes,stop_records)
                        if case=='join-fault':assert interruptions and owner.result is not None
                    else:
                        assert not failures and len(results)==1 and owner.completed,failures
                        assert results[0] is owner.result is source.execution_result
                        from harness_mailbox_answer_wire import classify_output
                        assert owner.result.answer_data()==classify_output(answer_text.encode())
                        call=owner.call;reply=call.retained_response()
                        assert call.retained_input_export().published and reply.body_for(call)==RESPONSE
                        call.response_delivery.require_original(call,reply)
                    if state.execution_job is not None:
                        job=source.retained_execution_job();assert job.retired
                        if job._job.native_attempted:assert job.joined
                    saved_causes=owner.private_causes
                    with unittest.TestCase().assertRaises(store.Refused):source.run_first_call()
                    assert owner.private_causes==saved_causes
                    for copier in (copy.copy,copy.deepcopy,pickle.dumps):
                        with unittest.TestCase().assertRaises(TypeError):copier(owner)
                    del owner;gc.collect();owner=source.retained_first_call()
                    assert owner.retired and owner.private_causes==saved_causes
                stop.set();release.set();_finish_threads(parent_task)
                assert not errors,errors
                if peer_child is not None:assert peer_child.returncode==0
                for child in vm_children:
                    assert child.returncode is not None and child.stdout.closed and child.stderr.closed
                if case in ('normal','duplicate','race-claim','join-fault','bad-reply','close-active'):
                    assert len(vm_children)==1 and query.call_count==1 and peer_records[0]['received']==8
                if case in ('preclaimed','expired','unknown-start'):assert not vm_children and not query.called
                if case in ('query-fault','query-race'):assert not vm_children and query.call_count==1
                inspected=inspect_flow(startup,source,node_write,node_read) if inspect_flow is not None else None
                watch=startup.retained_parent_watch()
                if watch is not None:watch.close()
                source.close();startup.finish();peer.close();reply_writer.close()
                assert state.finished and live()==baseline
                assert list(lookup.iterdir())==list(vm_lookup.iterdir())==[]
                assert not (parent/'credentials/unopened.key').exists()
                return {'case':case,'completed':owner.completed,'retired':owner.retired,
                    'vm_children_joined':len(vm_children),'source_peers_joined':int(peer_child is not None),
                    'received_leases':sum(row['received'] for row in peer_records),'full_input_bytes':len(original),
                    'all_threads_joined':True,'leftovers':0,'actual_vm_qualified':False,'node_qualified':False,
                    'default_worker_activated':False,'inspected':inspected}
    finally:
        stop.set();release.set();launch_release.set()
        if source is not None:source._state.stop.set()
        for task in (launcher,runner,parent_task,initial_task):
            if task is not None:_finish_threads(task)
        if startup is not None:
            watch=startup.retained_parent_watch()
            if watch is not None:watch.close()
        if source is not None:
            owner=source.retained_first_call()
            if owner is not None:owner.finish_cleanup()
            source.close()
        if startup is not None:startup.finish()
        if peer_child is not None:
            if peer_child.returncode is None:owned.kill_and_reap(peer_child)
            for stream in (peer_child.stdin,peer_child.stdout):
                if stream is not None:stream.close()
        for child in vm_children:
            if child.returncode is None:owned.kill_and_reap(child)
            for stream in (child.stdout,child.stderr):
                if stream is not None:stream.close()
        os.dup2(saved,0);os.close(saved)


class MailboxFirstCallControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-first-control-lookup-') as lookup:
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=35)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr));self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout)
        self.assertEqual(record['leftovers'],0);self.assertTrue(record['all_threads_joined'])
        self.assertEqual(record['full_input_bytes'],413136);self.assertTrue(record['retired'])
        self.assertFalse(record['actual_vm_qualified']);self.assertFalse(record['node_qualified'])
        self.assertFalse(record['default_worker_activated']);print(result.stdout.decode().strip())
    def test_native_guest_request_original_call_eight_leases_and_exact_reply(self):self.child('normal')
    def test_duplicate_during_original_reply_does_not_cancel_flow(self):self.child('duplicate')
    def test_controller_claim_reserves_component_factories_before_guards(self):self.child('race-claim')
    def test_actual_malformed_request_keeps_vm_and_outer_cleanup_owned(self):self.child('bad-request')
    def test_actual_wrong_reply_digest_cannot_complete_flow(self):self.child('bad-reply')
    def test_original_query_error_remains_first_through_canceled_read(self):self.child('query-fault')
    def test_source_close_during_reply_retains_all_outer_files(self):self.child('close-active')
    def test_original_failure_is_retained_before_shared_stop_becomes_visible(self):self.child('query-race')
    def test_preclaimed_component_does_not_reset_controller(self):self.child('preclaimed')
    def test_expired_original_cut_starts_no_job(self):self.child('expired')
    def test_unknown_native_start_retains_same_controller_until_actual_join(self):self.child('unknown-start')
    def test_join_failure_stays_failed_after_actual_cleanup_and_result(self):self.child('join-fault')


if __name__=='__main__':
    if len(sys.argv)>=2 and sys.argv[1]=='--peer':
        try:status=peer_main(int(sys.argv[2]),float(sys.argv[3]),sys.argv[4],sys.argv[5])
        except BaseException:
            (ROOT/sys.argv[6]).write_text(traceback.format_exc());status=3
        raise SystemExit(status)
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_flow(sys.argv[2]),sort_keys=True))
    else:unittest.main()
