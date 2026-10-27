"""Actual source rights/lifetimes and CLI slots; runtime/issuer evidence synthetic."""
from contextlib import redirect_stderr
import io
import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import unittest
from unittest.mock import patch, Mock
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_source_fixture_worker as worker
import harness_fixture_worker as base
from harness_guest_input_sender import GuestInputSender
from harness_guest_source_response import GuestSourceResponse
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as transport
import harness_runtime_dependencies as dependencies
from test_harness_command_cleanup import child
from test_harness_fixture_worker import completed_result, send
from test_harness_guest_input_capsule import pair, observe_rights
from test_harness_guest_input_sender import original
from test_harness_guest_input_match import key, synthetic_runtimes
from test_harness_source_fixture_offer import offer as data_offer
from test_harness_worker_control import read
from test_harness_worker_session import PublicPython


def source_ready(parent):
    # The fixed source starts its local clock before this exact bounded preface.
    assert read(parent, len(worker.SOURCE_CLOCK_STARTED)) == worker.SOURCE_CLOCK_STARTED
    return json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))


def message(call, inputs):
    call_data = json.loads(call.offer_frame()[4:])
    return {'protocol': 2, 'kind': 'prepare_source_fixture', 'call': call_data,
            'fixture': {'protocol': 1, 'kind': 'prepare', 'scope_id': call_data['scope_id'],
                        'call_id': 'original-node-call', 'profile': inputs._profile.relative,
                        'work': call_data['work'], 'port': 12345, 'lifetime_ms': 2000}}


class SourceFixtureWorkerControls(unittest.TestCase):
    def test_fixed_pipe_source_publishes_original_body_after_cleanup_with_counts_separate(self):
        # An actual fixed stdio2 writer in an isolated child, with the same
        # original protected source/session pipeline. Issuer/runtime/engine
        # evidence is simulated; this is not positive original Node/VM proof.
        code = r'''
import hashlib,json,sys
from pathlib import Path
sys.path[:0]=[str(Path.cwd()/'scripts'),str(Path.cwd()/'scripts/tests')]
from harness_guest_reply_pipe import GuestReplyWriter
reply=GuestReplyWriter.from_stdio()
from unittest.mock import patch
import harness_source_fixture_worker as worker
import harness_fixture_worker as base
import harness_provider_fixture as transport
import harness_monitored_worker as monitor
from harness_guest_input_sender import GuestInputSender
from test_harness_guest_input_sender import original
from test_harness_guest_input_capsule import pair,observe_rights
from test_harness_guest_input_match import key,synthetic_runtimes
from test_harness_source_fixture_worker import message,source_ready
from test_harness_fixture_worker import completed_result,send
from test_harness_worker_control import read
with original() as (call,inputs,_),pair() as (channel,parent),pair() as (sender,bridge),synthetic_runtimes():
    key(inputs._profile);GuestInputSender(call,sender).publish();send(parent,message(call,inputs))
    parent.settimeout(2)
    announce=base.FixtureWorkerControl.announce
    observed=[]
    def ready(control):
        announce(control)
        value=source_ready(parent)
        send(parent,{**value,'kind':'dispatch'})
    def completed(*args):
        result=completed_result(args[0]);body=result[0].response_body_for(args[0].request)
        observed.append({'length':len(body),'sha256':hashlib.sha256(body).hexdigest()})
        return result
    from harness_guest_source_response import GuestSourceResponse
    native_send=GuestSourceResponse.send
    with observe_rights() as (received,_):
        def publish(response):
            assert response._pipe is reply
            for fd in received:
                try: __import__('os').fstat(fd)
                except OSError: pass
                else: raise AssertionError('response before adopted-source cleanup')
            return native_send(response)
        with patch.object(base.FixtureWorkerControl,'announce',ready),patch.object(transport,'dispatch_completed',side_effect=completed),patch.object(GuestSourceResponse,'send',publish),patch.object(monitor,'_run') as run:
            assert worker.run_worker(channel,bridge,reply_writer=reply)=='provider_completed'
        assert len(received)==8
        run.assert_not_called()
    counts=json.loads(read(parent,int.from_bytes(read(parent,4),'big')))
    assert set(counts)=={'protocol','kind','scope_id','call_id','calls','input_tokens','output_tokens'}
    assert counts['kind']=='completed' and counts['input_tokens']==1
    assert reply._fd==-1
    call.check_preparation()
    print(json.dumps({'expected':observed[0],'scope':inputs.offer.guest.scope_id,'counts':counts,'rights_closed':True}))
'''
        result = subprocess.run([sys.executable,'-I','-B','-S','-c',code],
            cwd=store.ROOT,capture_output=True,timeout=5)
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
        value = json.loads(result.stdout)
        length = int.from_bytes(result.stderr[:4],'big')
        self.assertTrue(0 < length <= 4096)
        metadata = json.loads(result.stderr[4:4+length])
        body = result.stderr[4+length:]
        self.assertEqual(metadata,{'protocol':2,'kind':'guest_source_response',
            'scope_id':value['scope'],'sequence':1,'response_bytes':len(body)})
        self.assertEqual(len(body),value['expected']['length'])
        self.assertEqual(hashlib.sha256(body).hexdigest(),value['expected']['sha256'])
        self.assertTrue(value['rights_closed'])

    def assert_closed(self, descriptors):
        for fd in descriptors:
            with self.assertRaises(OSError): os.fstat(fd)

    def test_non_socket_startup_refusal_does_not_get_masked_by_cleanup(self):
        for invalid_channel in (False, True):
            with self.subTest(invalid_channel=invalid_channel), pair() as (channel, _), \
                    pair() as (bridge, peer):
                with self.assertRaises(store.Refused):
                    worker.run_worker(None if invalid_channel else channel,
                                      bridge if invalid_channel else None)
                if invalid_channel:
                    self.assertGreaterEqual(bridge.fileno(), 0)
                    self.assertEqual(peer.recv(1), b'')
                else:
                    self.assertEqual(channel.fileno(), -1)

    def test_received_before_watcher_and_completion_after_session_and_capsule_cleanup(self):
        with original() as (call, inputs, _), pair() as (channel, parent), \
                pair() as (sender, bridge), synthetic_runtimes(), \
                patch.object(monitor, '_run') as run:
            key(inputs._profile)
            GuestInputSender(call, sender).publish()
            send(parent, message(call, inputs)); parent.settimeout(2)
            native_watch, native_announce = base.ParentWatch, base.FixtureWorkerControl.announce
            native_close, native_send = base.FixtureWorkerSession.close, base.WorkerCompletion.send
            native_response = GuestSourceResponse.send
            order = []; sessions = []; dispatched = []; bodies = []
            with observe_rights() as (received, _):
                def watch(*args, **kwargs):
                    self.assertEqual(len(received), 8)
                    self.assertEqual(threading.active_count(), 1)
                    self.assertTrue(all(not os.get_inheritable(fd) for fd in received))
                    order.append('adopted-before-watcher')
                    return native_watch(*args, **kwargs)
                def announce(control):
                    native_announce(control)
                    ready = source_ready(parent)
                    send(parent, {**ready, 'kind': 'dispatch'})  # simulated private issuer
                def completed(lease, source, runtime, body, ca, port, work):
                    lease.check(); body.check(); ca.check()
                    self.assertEqual(lease.reads, 1)  # actual local synthetic key
                    self.assertEqual(port, 12345)
                    dispatched.append(lease)
                    result = completed_result(lease)
                    bodies.append(result[0].response_body_for(lease.request))
                    return result
                def close(session):
                    for fd in received: os.fstat(fd)
                    native_close(session); sessions.append(session)
                    for fd in received: os.fstat(fd)
                    order.append('session-cleaned-leases-held')
                def publish(completion, control, *, deadline):
                    self.assert_closed(received)
                    self.assertTrue(sessions[-1]._closed)
                    order.append('leases-cleaned-before-completion')
                    return native_send(completion, control, deadline=deadline)
                def publish_response(response):
                    self.assert_closed(received)
                    self.assertTrue(sessions[-1]._closed)
                    order.append('leases-cleaned-before-response')
                    return native_response(response)
                with patch.object(base, 'ParentWatch', side_effect=watch), \
                        patch.object(base.FixtureWorkerControl, 'announce', announce), \
                        patch.object(transport, 'dispatch_completed', side_effect=completed) as dispatch, \
                        patch.object(base.FixtureWorkerSession, 'close', close), \
                        patch.object(GuestSourceResponse, 'send', publish_response), \
                        patch.object(base.WorkerCompletion, 'send', publish):
                    self.assertEqual(worker.run_worker(channel, bridge), 'provider_completed')
                self.assertEqual(order, ['adopted-before-watcher', 'session-cleaned-leases-held',
                                         'leases-cleaned-before-response',
                                         'leases-cleaned-before-completion'])
                self.assert_closed(received)
            sender.settimeout(2)
            metadata = json.loads(read(sender,int.from_bytes(read(sender,4),'big')))
            self.assertEqual(metadata,{'protocol':2,'kind':'guest_source_response',
                'scope_id':inputs.offer.guest.scope_id,'sequence':1,'response_bytes':len(bodies[0])})
            self.assertEqual(read(sender,metadata['response_bytes']),bodies[0])
            self.assertEqual(sender.recv(1),b'')
            completion = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
            self.assertEqual(completion, {'protocol': 1, 'kind': 'completed',
                'scope_id': inputs.offer.guest.scope_id, 'call_id': 'original-node-call',
                'calls': 1, 'input_tokens': 1, 'output_tokens': 1})
            self.assertEqual(parent.recv(1), b'')
            self.assertGreaterEqual(bridge.fileno(), 0)
            dispatch.assert_called_once(); run.assert_not_called(); call.check_preparation()
            self.assertEqual(len(dispatched), 1)
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_response_failure_still_attempts_original_node_completion_and_preserves_both_errors(self):
        for second_failure in (False,True):
            with self.subTest(second_failure=second_failure),original() as (call,inputs,_), \
                    pair() as (channel,parent),pair() as (sender,bridge),synthetic_runtimes():
                key(inputs._profile)
                GuestInputSender(call,sender).publish();send(parent,message(call,inputs))
                parent.settimeout(2)
                announce = base.FixtureWorkerControl.announce
                native_completion = base.WorkerCompletion.send
                first,second = OSError('original response failure'),OSError('original completion failure')
                def ready(control):
                    announce(control)
                    value = source_ready(parent)
                    send(parent,{**value,'kind':'dispatch'})
                def publish(completion,control,*,deadline):
                    if second_failure: raise second
                    return native_completion(completion,control,deadline=deadline)
                with patch.object(base.FixtureWorkerControl,'announce',ready), \
                        patch.object(transport,'dispatch_completed',side_effect=lambda *args:completed_result(args[0])), \
                        patch.object(GuestSourceResponse,'send',side_effect=first) as response, \
                        patch.object(base.WorkerCompletion,'send',autospec=True,side_effect=publish) as completion:
                    with self.assertRaises(BaseExceptionGroup if second_failure else OSError) as caught:
                        worker.run_worker(channel,bridge)
                response.assert_called_once();completion.assert_called_once()
                if second_failure:
                    self.assertEqual(list(caught.exception.exceptions),[first,second])
                else:
                    self.assertIs(caught.exception,first)
                    value = json.loads(read(parent,int.from_bytes(read(parent,4),'big')))
                    self.assertEqual(value['kind'],'completed')
                    self.assertEqual(value['input_tokens'],1)
                self.assertEqual(parent.recv(1),b'')
                call.check_preparation()
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_missing_or_foreign_sources_refuse_before_key_runtime_or_parent_where_possible(self):
        for case in ('missing', 'scope', 'copied-work'):
            with self.subTest(case=case), original() as (call, inputs, _), \
                    pair() as (channel, parent), pair() as (sender, bridge), \
                    patch.object(base, 'WorkerCompletion') as completion, \
                    patch.object(sys.modules['harness_worker_session'], 'WorkerPythonRuntime') as runtime, \
                    patch.object(sys.modules['harness_worker_session'], 'CredentialLease') as lease:
                value = message(call, inputs)
                if case == 'missing': sender.close()
                else: GuestInputSender(call, sender).publish()
                if case == 'scope':
                    value['fixture']['scope_id'] = value['call']['scope_id'] = 'foreign'
                elif case == 'copied-work':
                    with inputs._profile.attempts.walk('source-copy', create=True, private=True) as copy:
                        copy.create_file('request.json', call._staged._body.expected)
                        copy.create_file('certificate.pem', call._certificate.expected)
                        value['fixture']['work'] = value['call']['work'] = copy.relative
                send(parent, value)
                with observe_rights() as (received, _):
                    if case == 'copied-work':
                        with self.assertRaises(store.Refused): worker.run_worker(channel, bridge)
                    else:
                        with patch.object(base, 'ParentWatch') as watch:
                            with self.assertRaises(store.Refused): worker.run_worker(channel, bridge)
                            watch.assert_not_called()
                    self.assert_closed(received)
                runtime.assert_not_called(); lease.assert_not_called(); completion.assert_not_called()
                call.check_preparation()
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_original_pending_query_cleanup_keeps_received_source_leases_until_consumed(self):
        process = child()
        try:
            with original() as (call, inputs, _), pair() as (channel, parent), \
                    pair() as (sender, bridge), synthetic_runtimes():
                GuestInputSender(call, sender).publish(); send(parent, message(call, inputs))
                pending = monitor.CleanupPending(process, {'outcome': 'cleanup_unknown'})
                with observe_rights() as (received, _):
                    def consumed(actual):
                        self.assertIs(actual, process)
                        for fd in received: os.fstat(fd)
                        self.assertEqual(len(received), 8)
                        runtime = PublicPython.instances[-1]
                        self.assertFalse(runtime.closed); runtime.work.check()
                        call.check_preparation(); actual.returncode = -9
                    with patch.object(transport, 'qualify_runtime', side_effect=pending), \
                            patch.object(dependencies, 'kill_and_reap', side_effect=consumed) as cleanup, \
                            patch.object(sys.modules['harness_worker_session'], 'CredentialLease') as lease:
                        with self.assertRaisesRegex(store.Refused, 'preparation had uncertain cleanup'):
                            worker.run_worker(channel, bridge)
                        cleanup.assert_called_once_with(process); lease.assert_not_called()
                    self.assert_closed(received)
                self.assertTrue(PublicPython.instances[-1].closed)
                self.assertTrue(process.stdout.closed and process.stderr.closed)
                call.check_preparation()
        finally:
            process.stdout.close(); process.stderr.close()

    def test_original_clock_expires_before_receipt_or_watcher_without_renewal(self):
        value = data_offer(); value['fixture']['lifetime_ms'] = 1000
        with pair() as (channel, parent), pair() as (sender, bridge):
            send(parent, value)
            ticks = [100.0]
            def clock(): return ticks.pop() if ticks else 102.0
            with patch.object(worker.time, 'monotonic', side_effect=clock), \
                    patch.object(worker, 'GuestInputReceiver', side_effect=AssertionError('no late adoption')) as receive, \
                    patch.object(base, 'ParentWatch') as watcher:
                with self.assertRaises(store.Refused): worker.run_worker(channel, bridge)
                receive.assert_not_called(); watcher.assert_not_called()

    def test_fixed_CLI_flags_bridge_alias_and_frame_families_no_stdout_error(self):
        script = Path(worker.__file__).resolve()
        for flags, extra, status in ((['-I', '-B', '-S'], [], 1), (['-B'], [], 2),
                                     (['-I', '-B', '-S'], ['foreign'], 2)):
            result = subprocess.run([sys.executable, *flags, str(script), *extra],
                input=b'not sockets', stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=3)
            self.assertEqual(result.returncode, status); self.assertEqual(result.stdout, b'')
            self.assertNotIn(b'Traceback', result.stderr)
        for legacy in (False, True):
            with pair() as (channel, parent), pair() as (bridge, sender):
                parent.settimeout(3)
                process = subprocess.Popen([sys.executable, '-I', '-B', '-S', str(script)],
                    stdin=channel, stdout=bridge, stderr=subprocess.PIPE)
                channel.close(); bridge.close()
                try:
                    value = data_offer(); send(parent, value['fixture'] if legacy else value)
                    sender.close()  # no actual source rights; reject before protected opens
                    _, diagnostic = process.communicate(timeout=3)
                    self.assertEqual(process.returncode, 1)
                    self.assertEqual(diagnostic, b'fixed private source producer refused\n')
                    # Invalid source/reply roles may refuse before clock start;
                    # if it started, only the fixed preface may precede refusal.
                    with parent.makefile('rb') as output:
                        self.assertIn(output.read(len(worker.SOURCE_CLOCK_STARTED)+1),
                                      (b'', worker.SOURCE_CLOCK_STARTED))
                finally:
                    if process.poll() is None: process.kill(); process.communicate()
        with pair() as (shared, parent):
            parent.settimeout(3)
            process = subprocess.Popen([sys.executable, '-I', '-B', '-S', str(script)],
                stdin=shared, stdout=shared, stderr=subprocess.PIPE)
            shared.close()
            try:
                _, diagnostic = process.communicate(timeout=3)
                self.assertEqual(process.returncode, 1)
                self.assertEqual(diagnostic, b'fixed private source producer refused\n')
                self.assertEqual(parent.recv(1), b'')
            finally:
                if process.poll() is None: process.kill(); process.communicate()

    def test_main_detaches_borrowed_stdio_wrapper_on_success_and_error(self):
        # Entry inventory uses isolated/native controls; this in-process flow owns extra test FDs.
        for failure in (False, True):
            with self.subTest(failure=failure), pair() as (channel, _), pair() as (bridge, peer):
                borrowed = socket.socket(fileno=bridge.fileno())
                options = {'side_effect': store.Refused('controlled refusal')} if failure else \
                          {'return_value': 'parent_closed'}
                reply = Mock(spec=worker.GuestReplyWriter)
                with patch.object(worker.socket, 'socket', side_effect=[borrowed, channel]), \
                        patch.object(worker, 'require_fixed_stdio'), \
                        patch.object(worker.GuestReplyWriter,'from_stdio',return_value=reply), \
                        patch.object(worker, 'run_worker', **options), \
                        patch.object(worker.sys, 'argv', ['fixed']), \
                        patch.object(worker.sys, 'flags', SimpleNamespace(isolated=1, no_site=1, ignore_environment=1)), \
                        patch.object(worker.sys, 'dont_write_bytecode', True), redirect_stderr(io.StringIO()):
                    self.assertEqual(worker.main(), 1 if failure else 0)
                reply.close.assert_called_once()
                self.assertEqual(borrowed.fileno(), -1); self.assertEqual(channel.fileno(), -1)
                bridge.sendall(b'physical owner'); self.assertEqual(peer.recv(64), b'physical owner')


if __name__ == '__main__':
    unittest.main()
