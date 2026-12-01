"""Physical integration for harness_mailbox_source_worker.py; controlled runtime.

No runtime/HTTP is executed. A separate actual pipe-peer process is consumed.
"""
from dataclasses import asdict
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import resource
import selectors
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
import harness_mailbox_source_worker as worker
import harness_mailbox_source_messages as wire
import harness_mailbox_source_transport as source_transport
from harness_mailbox_source_channel import CLOCK_STARTED
from harness_mailbox_source_wire import system_preparation_frame
from harness_mailbox_fixture import full_response
from harness_mailbox_source_credential import PREFIX,SUFFIX
import harness_owned_child as owned
import harness_private_store as store
import harness_provider_fixture as transport
import harness_provider_system as system_transport
from harness_runtime_dependencies import PublicCommandCleanupPending
from harness_system_input_wire import encode_capsule, source_pin
from test_harness_guest_input_capsule import pair, send
from test_harness_mailbox_input_match import bound
from test_harness_mailbox_request_inputs import KEY, call_data, original_input, profile_fixture, request_bytes
from test_harness_mailbox_source_channel import boot, system_offer
from test_harness_mailbox_source_credential import begin
from test_harness_mailbox_source_publication import reply_pipe
from test_harness_mailbox_transport import ANSWER
from test_harness_provider_fixture import PublicTool
from test_harness_provider_response import output,process

CASES=('positive','eof','extra','system-positive','system-eof')


def transfer(fd,data_or_count,*,writing=False):
    data=memoryview(data_or_count) if writing else bytearray()
    cut=time.monotonic()+8
    with selectors.DefaultSelector() as selector:
        selector.register(fd,selectors.EVENT_WRITE if writing else selectors.EVENT_READ)
        while len(data)>0 if writing else len(data)<data_or_count:
            assert time.monotonic()<cut,'test peer deadline'
            if not selector.select(.02):continue
            try:
                if writing:
                    count=os.write(fd,data);assert count>0;data=data[count:]
                else:
                    part=os.read(fd,data_or_count-len(data));assert part,'test peer premature EOF';data.extend(part)
            except (BlockingIOError,InterruptedError):continue
    return None if writing else bytes(data)


def message(fd,parser):
    size=int.from_bytes(transfer(fd,4),'big');assert 1<=size<=wire.MAX_FRAME_BYTES
    return parser(transfer(fd,size))


def peer(case,read,write,reply,scope_end,preparation=None):
    assert case in ('positive','eof','extra')
    if preparation is not None:
        assert transfer(read, len(CLOCK_STARTED)) == CLOCK_STARTED
        transfer(write, bytes.fromhex(preparation), writing=True)
    ready=message(read,wire.parse_ready)
    assert ready.response_bytes==wire.MAX_RESPONSE_BYTES
    if case=='eof':
        os.close(write)
        return {'case':case,'ready':True,'completed':False}
    value={'protocol':5,'kind':wire.DISPATCH,
           'call':{'protocol':5,'kind':'guest_mailbox_call',**asdict(ready.call)},
           'response_bytes':wire.MAX_RESPONSE_BYTES}
    transfer(write,wire.dispatch_frame(value)+(b'x' if case=='extra' else b''),writing=True)
    if case=='extra':
        return {'case':case,'ready':True,'completed':False}
    response=message(reply,wire.parse_response)
    body=transfer(reply,response.response_bytes)
    assert body==full_response(ANSWER) and hashlib.sha256(body).hexdigest()==response.response_sha256
    complete=message(read,wire.parse_completed)
    assert complete.call==response.call==ready.call
    assert complete.response_bytes==len(body) and complete.response_sha256==response.response_sha256
    assert (complete.calls,complete.input_tokens,complete.output_tokens)==(1,1,1)
    # Receiving labels is earlier than the source's final current check. Keep
    # the real control writer through the caller's actual joined cleanup.
    with selectors.DefaultSelector() as selector:
        selector.register(scope_end,selectors.EVENT_READ)
        cut=time.monotonic()+5
        while True:
            assert time.monotonic()<cut
            if selector.select(.02):
                assert os.read(scope_end,1)==b''
                break
    return {'case':case,'ready':True,'completed':True,'body_bytes':len(body)}


@contextmanager
def source_inputs(system):
    if not system:
        with bound() as (capsule, files, relative):
            yield capsule, files, relative, None
        return
    with (
        profile_fixture(with_key=False, system=True) as (directory, profile, _, relative),
        profile.attempts.walk('not-opened', create=True, private=True) as work,
    ):
        original = original_input(full=True)
        raw = request_bytes(original, model=profile.settings.model)
        call = call_data(directory, raw, original)
        work.create_file('request.json', raw, maximum=store.MAX_BYTES)
        with (
            transport.HeldBytes(work, 'request.json', raw, maximum=store.MAX_BYTES) as body,
            pair() as (sender, bridge),
        ):
            fds = (work.fd, body.fd, profile.fd, profile.directory.fd,
                   profile.credential_directory.fd, profile.attempts.fd, profile.root.fd)
            pins = tuple(source_pin(fd, role, profile.root.device) for role, fd in enumerate(fds))
            send(sender, encode_capsule(call.scope_id, call.sequence, pins), fds)
            value = system_offer()
            value.update(provider_profile=relative, call={'protocol': 5, 'kind': 'guest_mailbox_call',
                                                         **asdict(call)})
            yield bridge, {'work': work, 'call': call}, relative, system_preparation_frame(value)


def run_case(case):
    assert case in CASES
    system = case.startswith('system-')
    peer_case = case.removeprefix('system-')
    resource.setrlimit(resource.RLIMIT_NOFILE,(256,256))
    child=None
    scope_read=scope_write=-1
    with reply_pipe() as (reply,reply_read),boot(header_bytes=PREFIX+KEY.encode()+SUFFIX) as (root,read,write,originals,_), \
            source_inputs(system) as (source, files, relative, preparation):
        if not system:
            begin(root,read,write,files,relative)
        runtime = system_transport if system else transport
        body=full_response(ANSWER);raw=output(body);row=process(raw)
        calls=[]
        def engine(args,work,limits,**options):
            assert root._parent_state is not None and root._parent_state._complete
            assert root._native_active is not None and threading.active_count()==2
            if system:
                assert root.preparation_data.call == files['call']
                assert args[-1] == 'https://system.example.invalid/v1/responses'
                assert len(options['_pass_fds']) == 1
                assert '--cacert' not in args and '--connect-to' not in args
            root._guard();calls.append(True)
            options['_capture'].append((raw,b'',row))
            return raw,b'',row
        try:
            scope_read,scope_write=os.pipe()
            payload = [] if preparation is None else [preparation.hex()]
            child=subprocess.Popen([sys.executable,'-X','pycache_prefix='+sys.pycache_prefix,'-I','-B','-S',
                __file__,'--peer',peer_case,str(read),str(write),str(reply_read),str(scope_read),*payload],
                cwd=ROOT,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,
                start_new_session=True,pass_fds=(read,write,reply_read,scope_read),close_fds=True)
            closing,scope_read=scope_read,-1;os.close(closing)
            # Parent test copies must retire after spawn: its actual peer owns
            # the write direction, so its EOF reaches the actual source reader.
            os.close(write);originals.remove(write)
            with patch.object(runtime,'Executable',PublicTool), \
                    patch.object(runtime,'qualify_runtime',return_value={'controlled_query_data':True}), \
                    patch.object(source_transport.monitor,'_run',side_effect=engine):
                failure=None
                try:
                    if system:
                        result=worker.run_source(root,source,reply)
                    else:
                        result=worker._run_received(root,source,reply)
                except BaseException as error:failure=error;result=None
            assert root._finished and root._native_active is None and root._active is None
            closing,scope_write=scope_write,-1;os.close(closing)
            assert root._parent_state is None or root._parent_state._reader.closed
            assert len(calls)==(1 if peer_case=='positive' else 0)
            if peer_case=='extra':
                assert failure is not None and root.retained_publication() is None
                assert files['work'].read_file('source-error.log',maximum=2*1024*1024)
            else:
                if failure is not None:
                    trace=files['work'].read_file('source-error.log',maximum=2*1024*1024)
                    evidence=ROOT/'target/mailbox-source-main_2026-11-11'
                    fd,name=tempfile.mkstemp(prefix='positive-failure-',suffix='.log',dir=evidence)
                    with os.fdopen(fd,'wb') as stream:stream.write(trace)
                    state=root._publication_state
                    print(json.dumps({'diagnostic':'positive-after-publication','parent_reason':root._parent_state._reason,
                        'response_sent':state is not None and state._response_sent,
                        'completion_sent':state is not None and state._completion_sent,
                        'source_cancelled':root._cancel.is_set(),'source_failure_type':type(root._failure).__name__}),flush=True)
                assert failure is None,failure
                assert result==('provider_completed' if peer_case=='positive' else 'parent_closed')
            cut=time.monotonic()+3
            while not owned.exited_unreaped(child):
                assert time.monotonic()<cut
                time.sleep(.01)
            owned.kill_and_reap(child)
            stdout=child.stdout.read(8193);stderr=child.stderr.read(8193)
            assert child.returncode==0,(stdout,stderr)
            data=json.loads(stdout);assert data['completed'] is (peer_case=='positive')
        finally:
            cleanup=[]
            try:
                closing,scope_read=scope_read,-1
                if closing>=0:
                    try:os.close(closing)
                    except BaseException as error:cleanup.append(error)
                closing,scope_write=scope_write,-1
                if closing>=0:
                    try:os.close(closing)
                    except BaseException as error:cleanup.append(error)
                if child is not None and child.returncode is None:
                    PublicCommandCleanupPending(child,files['work']).finish_before_unwind()
            finally:
                if child is not None:child.stdout.close();child.stderr.close()
                root.finish_parent_watch()
            if cleanup:raise BaseExceptionGroup('test peer scope cleanup failures',cleanup)
        return {'case':case,'runtime_children':0,'peer_children':1,'peer_joined':child.returncode is not None,
                'http_posts':0,'source_finished':root._finished,'original_node_qualified':False}


class MailboxSourceWorkerControls(unittest.TestCase):
    def test_received_source_to_private_publication_and_refusal(self):
        for case in CASES:
            with self.subTest(case=case),tempfile.TemporaryDirectory(prefix='source-main-cache-',dir=ROOT/'target') as cache:
                r=subprocess.run([sys.executable,'-X','pycache_prefix='+cache,'-I','-B','-S',__file__,'--child',case],
                    cwd=ROOT,capture_output=True,timeout=15)
                self.assertEqual(r.returncode,0,(case,r.stdout,r.stderr))
                value=json.loads(r.stdout);print(json.dumps(value,sort_keys=True));self.assertTrue(value['peer_joined'])

    def test_actual_entrypoint_rejects_flags_arguments_and_wrong_fixed_stdio(self):
        entry=ROOT/'scripts/harness_mailbox_source_worker.py'
        for flags,args,expected in (([],[],2),(['-I','-B','-S'],['--task'],2),(['-I','-B','-S'],[],1)):
            with self.subTest(flags=flags,args=args):
                r=subprocess.run([sys.executable,'-X','pycache_prefix='+sys.pycache_prefix,*flags,str(entry),*args],cwd=ROOT,stdin=subprocess.DEVNULL,
                    capture_output=True,timeout=5)
                self.assertEqual(r.returncode,expected,(r.stdout,r.stderr));self.assertEqual(r.stdout+r.stderr,b'')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    elif len(sys.argv) in (7, 8) and sys.argv[1]=='--peer':
        print(json.dumps(peer(sys.argv[2],*(int(value) for value in sys.argv[3:7]),*sys.argv[7:]),sort_keys=True))
    else:unittest.main()
