"""Original native preparation/slot/Call publication; no actual Node admission."""
import copy
import errno
import gc
import hashlib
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

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
import harness_mailbox_producer_call as module
import harness_serial_startup as serial
import harness_mailbox_input_wire as wire
from harness_mailbox_call_wire import parse_call
from harness_mailbox_execute_wire import execution_frame
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup, MailboxStartupCleanupPending
from harness_mailbox_startup_channel import CLOCK_STARTED
import harness_private_store as store
from test_harness_mailbox_input import sample, encode
from test_harness_mailbox_provider import body, frame as request_frame
from test_harness_mailbox_source_channel import prepare_native_image_baseline
from test_harness_mailbox_startup import frame
from test_harness_mailbox_startup_wire import preparation, system_preparation
from test_harness_mailbox_work import controlled
from test_harness_serial_broker_worker import roles, exact
from test_harness_serial_startup import live


def run_call(case, inspect_export=None, expected_close=None, inspect_source=None, startup_lifetime_ms=None,
             closes_reply_writer=False, *, system=False):
    prepare_native_image_baseline()
    saved = os.dup(0)
    startup = source = controller = guest = publisher = None
    stop, release, entered, delivered, partial = (threading.Event() for _ in range(5))
    errors, publication_errors, call_chunks, notices, counts = [], [], [], [], []
    def close_sources():
        if source is not None:
            try: source.close()
            except BaseException as error:
                assert expected_close and error is expected_close[0], error
    def finish_startup():
        if startup is not None:
            try: startup.finish()
            except MailboxStartupCleanupPending as pending:
                assert expected_close and pending.causes==tuple(expected_close),pending.causes
    try:
        with roles() as (bootstrap,node_write,node_read,_producer,_reply,publish), \
                tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-call-control-') as temporary:
            parent=Path(temporary)
            os.dup2(bootstrap.fileno(),0,inheritable=True)
            publish()
            baseline=live()
            if closes_reply_writer: baseline.pop(_reply.fileno())  # This control owns its required EOF.
            startup=MailboxStartup.from_stdio()
            settings=system_preparation() if system else preparation()
            if startup_lifetime_ms is not None: settings['startup_lifetime_ms']=startup_lifetime_ms
            relative=parent.relative_to(ROOT).as_posix()
            for key,name in (('runtime_profile','runtime.json'),('provider_profile','provider.json'),
                             ('artifacts','artifacts'),('certificate','certificate.pem')):
                if key in settings:settings[key]=relative+'/'+name
            original=encode(sample())+b' '*10
            prepared=frame(settings)+b''.join(wire.input_frames(settings['scope_id'],original))
            cut=startup.startup_started+5
            def write_all(fd,data):
                remaining=memoryview(data)
                while remaining and not stop.is_set():
                    assert time.monotonic()<cut
                    if not select.select([],[fd],[],.02)[1]: continue
                    try: count=os.write(fd,remaining)
                    except (BlockingIOError,InterruptedError): continue
                    assert count>0
                    remaining=remaining[count:]
                assert not remaining
            def parent_io():
                try:
                    assert exact(node_read,len(CLOCK_STARTED),cut)==CLOCK_STARTED
                    write_all(node_write.fileno(),prepared)
                    size=int.from_bytes(exact(node_read,4,cut),'big')
                    notices.append(json.loads(exact(node_read,size,cut)))
                    write_all(node_write.fileno(),execution_frame({'protocol':5,'kind':'guest_mailbox_execute',
                        'scope_id':settings['scope_id'],'input_sha256':hashlib.sha256(original).hexdigest()}))
                    while not stop.is_set():
                        if not select.select([node_read],[],[],.02)[0]: continue
                        chunk=os.read(node_read.fileno(),4096)
                        if not chunk: break
                        call_chunks.append(chunk)
                        data=b''.join(call_chunks)
                        if len(data)>=7: partial.set()
                        if len(data)>=4 and len(data)>=4+int.from_bytes(data[:4],'big'): delivered.set()
                except BaseException as error: errors.append(error)
            with controlled(startup,parent,'system' if system else 'original'):
                controller=threading.Thread(target=parent_io)
                controller.start()
                startup.announce_clock()
                startup.receive_input()
                assert startup.input==original
                source=MailboxProfileSources.from_startup(startup).prepare_work()
                state=source._state
                startup.announce_readiness()
                if case!='phase': startup.receive_execution()
                producer=source.prepare_producer_inputs()
                raw=request_frame(body(original))
                def guest_request():
                    try: write_all(state.vm._fifos[1][1],b'RBINF1 '+str(len(raw)).encode()+b'\n'+raw)
                    except BaseException as error: errors.append(error)
                guest=threading.Thread(target=guest_request)
                guest.start()
                assert producer.read_request()==raw
                guest.join(2);assert not guest.is_alive()
                staged=producer.prepare_request()
                assert staged.retained_call() is None
                if case=='foreign-slot': startup._root.claim_slot(startup._root._slots[0].sequence)
                if case=='cancel-before': startup.close()
                if case=='replace-file':
                    path=ROOT/staged.work_relative
                    (path/'request.json').rename(path/'original-request.json')
                    (path/'request.json').write_bytes(staged.canonical_data)
                    (path/'request.json').chmod(0o600)
                def prepare_call():
                    if case!='slot-probe-interrupt': return staged.prepare_call()
                    slot=startup._root._slots[0]
                    fd=slot._bridge.fileno()
                    pin=os.fstat(fd)
                    line=next(n for n,text in enumerate(Path(serial.__file__).read_text().splitlines(),1)
                              if text=='    try:')
                    error=KeyboardInterrupt('controlled slot probe interruption before detach')
                    caught=[]
                    def interrupted(frame,event,_arg):
                        if frame.f_code is serial._bridge_pin.__code__ and event=='line' and frame.f_lineno==line:
                            raise error
                        return interrupted
                    previous=sys.gettrace()
                    try:
                        sys.settrace(interrupted)
                        try: result=staged.prepare_call()
                        except KeyboardInterrupt as actual:
                            caught.append(actual);result=None
                            # The exception retains the failed probe's wrapper.
                            # Release only that unwound frame to observe its real
                            # native destructor, while retaining the same error.
                            trace=actual.__traceback__
                            while trace is not None:
                                if trace.tb_frame.f_code is serial._bridge_pin.__code__:
                                    trace.tb_frame.clear()
                                trace=trace.tb_next
                    finally: sys.settrace(previous)
                    try: current=os.fstat(fd)
                    except OSError as closed:
                        assert closed.errno==errno.EBADF
                        # Retire only this control's already-dead original ledger.
                        # Never let later root finish close a reused FD number.
                        assert slot._bridge.detach()==fd
                        object.__setattr__(slot,'_bridge',None)
                        raise AssertionError('slot metadata probe closed the actual original bridge') from None
                    assert (current.st_dev,current.st_ino)==(pin.st_dev,pin.st_ino)
                    assert not caught, 'current slot check still creates an interruptible borrowed socket'
                    return result
                try:
                    call=prepare_call()
                except BaseException as error:
                    assert case in ('phase','foreign-slot','cancel-before','replace-file'),error
                    assert staged.retained_call() is None
                    assert state.finished and state.vm._closed
                    assert staged._call.private_causes==source.private_causes==(error,)
                    call=None
                else:
                    assert case not in ('phase','foreign-slot','cancel-before','replace-file')
                    assert type(call) is module.MailboxProducerCall and staged.retained_call() is call
                    assert call._source_slot is startup._root._slots[0]
                    assert call._reply_reader is call._source_slot._reply
                    assert startup._root._claimed==[True]
                    assert call._deadline==startup.deadline==producer.deadline
                    call.check_preparation()
                    labels=call.data
                    assert labels.scope_id==startup.offer.scope_id and labels.sequence==1
                    assert labels.work==staged.work_relative and labels.request_bytes==len(staged.canonical_data)
                    assert labels.request_sha256==hashlib.sha256(staged.canonical_data).hexdigest()
                    assert labels.input_sha256==hashlib.sha256(original).hexdigest()
                    offered=call.offer_frame()
                    assert parse_call(offered[4:])==labels
                    assert call._request._reflection_shadow and not call.published
                    for operation in (module.MailboxProducerCall,lambda:copy.copy(call),lambda:pickle.dumps(call),
                                      lambda:staged.prepare_call(1),lambda:call.publish(offered)):
                        with unittest.TestCase().assertRaises(TypeError): operation()
                    assert not call._publication_attempted and not call_chunks
                    del call
                    gc.collect()
                    call=startup.retained_profile_sources().retained_producer_inputs().retained_request().retained_call()
                    held=live()
                    original_send=type(startup._control).send
                    exact_error=OSError(errno.EIO,'controlled original Call partial-send failure')
                    def sending(channel,data):
                        assert channel is startup._control
                        if case=='zero': return 0
                        if case=='partial-fault' and counts: raise exact_error
                        maximum=7 if case=='partial-fault' else 64 if case=='fragmented' else len(data)
                        count=original_send(channel,data[:maximum])
                        counts.append(count)
                        if case=='cancel-after-write': startup.close()
                        return count
                    pending=[]
                    def close_active():
                        try: source.close()
                        except module.MailboxProducerCallPending as actual:
                            assert actual.owner is call and actual.startup is startup
                            pending.append(actual)
                        else: raise AssertionError('active original publisher lost root scopes')
                        assert not state.finished and not state.vm._closed and not staged._finished
                        assert all(os.fstat(fd).st_ino==stamp[1] for fd,stamp in held.items())
                        with unittest.TestCase().assertRaises(MailboxStartupCleanupPending): startup.finish()
                        with unittest.TestCase().assertRaises(module.MailboxProducerCallPending): pending[-1].finish_cleanup()
                    native_selector=module.selectors.DefaultSelector
                    class PausedSelector(native_selector):
                        def select(self,timeout=None):
                            entered.set()
                            if case=='same-thread-close': close_active()
                            else: assert release.wait(2)
                            return super().select(0)
                    def publishing():
                        try: call.publish()
                        except BaseException as error: publication_errors.append(error)
                    manager=patch.object(module.selectors,'DefaultSelector',PausedSelector) if case in (
                        'close-active','same-thread-close') else patch.object(type(startup._control),'send',sending)
                    with manager:
                        if case=='close-active':
                            publisher=threading.Thread(target=publishing)
                            publisher.start();assert entered.wait(2)
                            with unittest.TestCase().assertRaises(store.Refused): call.publish()
                            close_active();release.set();publisher.join(2)
                            assert not publisher.is_alive()
                        else:
                            if case=='expired': time.sleep(max(0,cut-time.monotonic())+.02)
                            publishing()
                    negative=case in ('zero','partial-fault','cancel-after-write','close-active','same-thread-close','expired')
                    if negative:
                        assert len(publication_errors)==1 and not call.published
                        assert call.private_causes==source.private_causes==(publication_errors[0],)
                        assert state.finished and staged._finished and call._finished
                        if case=='partial-fault':
                            assert publication_errors[0] is exact_error and counts==[7]
                            assert partial.wait(2) and b''.join(call_chunks)==offered[:7]
                        if case=='cancel-after-write': assert delivered.wait(2)
                        for actual in pending: actual.finish_cleanup()
                    else:
                        assert not publication_errors and call.published and delivered.wait(2)
                        assert b''.join(call_chunks)==offered
                        assert parse_call(b''.join(call_chunks)[4:])==labels
                        if case=='fragmented': assert len(counts)>1 and max(counts)<=64
                        with unittest.TestCase().assertRaises(store.Refused): call.publish()
                        assert not startup.is_set() and not state.stop.is_set()
                        call.check_preparation()
                    with unittest.TestCase().assertRaises(store.Refused): staged.prepare_call()
                    assert call.data is labels
                assert not (parent/'credentials/unopened.key').exists()
                stop.set();release.set()
                if publisher is not None: publisher.join(2)
                controller.join(2)
                assert not controller.is_alive() and (publisher is None or not publisher.is_alive())
                assert not errors,errors
                assert inspect_export is None or inspect_source is None
                exported=(inspect_source(startup,call,_producer,_reply) if inspect_source is not None
                          else inspect_export(startup,call,_producer) if inspect_export is not None else None)
                close_sources()
                finish_startup()
                assert not closes_reply_writer or _reply.closed
                assert state.finished and live()==baseline
                assert notices==[{'protocol':5,'kind':'guest_mailbox_ready','scope_id':settings['scope_id']}]
                return {'case':case,'leftovers':0,'input_bytes':len(original),'published':call.published if call else False,
                        'wire_bytes':len(b''.join(call_chunks)),'all_threads_joined':True,'node_admission':False,
                        'export':exported}
    finally:
        stop.set();release.set()
        for thread in (guest,publisher,controller):
            if thread is not None: thread.join(2)
        close_sources()
        finish_startup()
        os.dup2(saved,0);os.close(saved)


class MailboxProducerCallControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-call-python-lookup-') as lookup:
            self.assertEqual(list(Path(lookup).iterdir()),[])
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                                   __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=20)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
        self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout)
        self.assertEqual(record['leftovers'],0)
        self.assertTrue(record['all_threads_joined'])
        print(result.stdout.decode().strip())
    def test_actual_original_slot_request_and_wire_after_alias_loss(self): self.child('normal')
    def test_interrupted_slot_probe_keeps_actual_original_bridge(self): self.child('slot-probe-interrupt')
    def test_fragmented_native_sends_preserve_exact_original_wire(self): self.child('fragmented')
    def test_original_execution_receive_required(self): self.child('phase')
    def test_previously_claimed_actual_slot_is_not_reconstructed(self): self.child('foreign-slot')
    def test_cancel_before_factory_keeps_claim_spent(self): self.child('cancel-before')
    def test_equal_byte_replaced_staged_request_refuses(self): self.child('replace-file')
    def test_partial_native_send_failure_is_not_retried(self): self.child('partial-fault')
    def test_zero_write_preserves_first_refusal(self): self.child('zero')
    def test_complete_native_bytes_before_cancel_do_not_imply_local_success(self): self.child('cancel-after-write')
    def test_concurrent_close_retains_actual_publisher_and_outer_scopes(self): self.child('close-active')
    def test_same_publisher_thread_close_remains_pending(self): self.child('same-thread-close')
    def test_actual_original_cut_is_not_renewed_for_publication(self): self.child('expired')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child': print(json.dumps(run_call(sys.argv[2]),sort_keys=True))
    else: unittest.main()
