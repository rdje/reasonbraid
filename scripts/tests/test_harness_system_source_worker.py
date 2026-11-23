"""Actual fixed system source flow/stdios; runtime and consuming engine simulated.

Subjects: harness_system_source_offer.py, harness_system_source_worker.py.
The explicit --case runtime-ready probe uses pinned local public queries only;
it is separate from this portable bank and sends no provider Dispatch.
"""
import copy
from dataclasses import FrozenInstanceError
import json
import os
from pathlib import Path
import select
import socket
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'scripts'), str(ROOT / 'scripts/tests')]
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_system as transport
import harness_runtime_dependencies as dependencies
import harness_system_source_offer as codec
import harness_system_source_worker as worker
from harness_data_control import BOOTSTRAP
from harness_source_fixture_offer import parse_offer as fixture_offer
from harness_system_input_sender import SystemInputSender
from harness_system_source_response import SystemSourceResponse
from harness_system_worker_control import SystemWorkerControl
from harness_system_worker_session import SystemWorkerSession
from harness_worker_completion import WorkerCompletion
from test_harness_command_cleanup import child
from test_harness_guest_input_capsule import pair, observe_rights
from test_harness_guest_source_broker_worker import fixed_control_main
from test_harness_provider_response import output, process
from test_harness_system_input_sender import original
from test_harness_system_worker_session import key, runtimes, group_contains
from test_harness_worker_control import read


def message(call, inputs, *, lifetime=2000):
    call.check_preparation()
    data = json.loads(call._staged.offer_frame(inputs.offer.guest.scope_id, call._sequence)[4:])
    return {'protocol': 1, 'kind': 'prepare_system_source', 'call': data,
            'system': {'protocol': 1, 'kind': 'prepare_system', 'scope_id': data['scope_id'],
                       'call_id': 'original-node-call', 'profile': inputs._profile.relative,
                       'work': data['work'], 'lifetime_ms': lifetime}}


def send(channel, value):
    body = json.dumps(value, separators=(',', ':')).encode()
    channel.sendall(len(body).to_bytes(4, 'big') + body)


def ready(parent):
    assert read(parent, len(worker.SOURCE_CLOCK_STARTED)) == worker.SOURCE_CLOCK_STARTED
    size = int.from_bytes(read(parent, 4), 'big')
    return json.loads(read(parent, size))


def closed(fds):
    for fd in fds:
        try:
            os.fstat(fd)
        except OSError:
            pass
        else:
            raise AssertionError('original received source remained open')


def run_case(case):
    if case == 'runtime-ready':
        return runtime_ready()
    with original() as (call, inputs, _, bridge, _), pair() as (channel, parent), runtimes():
        key(inputs._profile)
        SystemInputSender(call).publish()
        value = message(call, inputs, lifetime=1 if case == 'expired' else 2000)
        if case == 'legacy':
            value['protocol'] = 2
            value['kind'] = 'prepare_source_fixture'
        elif case == 'scope':
            value['system']['scope_id'] = value['call']['scope_id'] = 'foreign'
        send(parent, value)
        if case == 'expired':
            time.sleep(.01)
        parent.settimeout(2)
        native_watch = worker.ParentWatch
        native_announce = SystemWorkerControl.announce
        native_close = SystemWorkerSession.close
        native_response = SystemSourceResponse.send
        native_completion = WorkerCompletion.send
        primary = OSError('controlled original source response failure')
        actual = child() if case == 'pending' else None
        pending = monitor.CleanupPending(actual, {'outcome': 'cleanup_unknown'}) if actual is not None else None
        observations = []
        source_fds, session_fds = [], []
        def watch(*args, **kwargs):
            assert len(source_fds) == 7 and threading.active_count() == 1
            assert all(os.fstat(fd).st_ino > 0 and not os.get_inheritable(fd) for fd in source_fds)
            observations.append('source-before-watcher')
            return native_watch(*args, **kwargs)
        def announce(control):
            native_announce(control)
            value = ready(parent)
            assert value['kind'] == 'system_ready' and value['protocol'] == 2
            if case == 'parent':
                parent.close()
            else:
                send(parent, {**value, 'kind': 'system_dispatch'})
        def close(session):
            if not session._closed:
                for name in ('profile', 'body', 'work', 'lease', 'source'):
                    owner = getattr(session, name, None)
                    if owner is not None:
                        session_fds.append(owner.fd)
                assert all(os.fstat(fd).st_ino > 0 for fd in source_fds)
                observations.append('session-cleanup')
            return native_close(session)
        def response(owner):
            closed(source_fds)
            closed(session_fds)
            observations.append('response-after-cleanup')
            if case == 'response-fail':
                raise primary
            return native_response(owner)
        def completion(owner, *args, **kwargs):
            closed(source_fds)
            closed(session_fds)
            observations.append('counts-after-cleanup')
            return native_completion(owner, *args, **kwargs)
        def reaped(process):
            assert process is actual
            assert all(os.fstat(fd).st_ino > 0 for fd in source_fds)
            inputs._profile.check()
            observations.append('pending-before-source-close')
            process.returncode = -15
        raw = output()
        from contextlib import ExitStack
        try:
            with ExitStack() as patches, observe_rights() as (received, _):
                patches.enter_context(patch.object(worker, 'ParentWatch', side_effect=watch))
                patches.enter_context(patch.object(SystemWorkerControl, 'announce', new=announce))
                patches.enter_context(patch.object(SystemWorkerSession, 'close', new=close))
                patches.enter_context(patch.object(SystemSourceResponse, 'send', new=response))
                patches.enter_context(patch.object(WorkerCompletion, 'send', new=completion))
                run = patches.enter_context(patch.object(monitor, '_run', return_value=(raw, b'', process(raw))))
                if pending is not None:
                    patches.enter_context(patch.object(transport, 'qualify_runtime', side_effect=pending))
                    patches.enter_context(patch.object(dependencies, 'kill_and_reap', side_effect=reaped))
                # Observe the actual native import ledger before the constructor
                # watcher callback, without replacing any product source factory.
                native_receive = worker.SystemInputReceiver._receive
                def receive(receiver, response_mode):
                    capsule = native_receive(receiver, response_mode)
                    source_fds.extend(received)
                    return capsule
                patches.enter_context(patch.object(worker.SystemInputReceiver, '_receive', new=receive))
                failure = None
                try:
                    outcome = worker.run_worker(channel, bridge)
                except BaseException as error:
                    failure = error
                    outcome = None
                if case in ('valid', 'parent'):
                    assert failure is None, repr(failure)
                    assert outcome == ('provider_completed' if case == 'valid' else 'parent_closed')
                elif case == 'response-fail':
                    assert failure is primary, repr(failure)
                elif case == 'pending':
                    assert group_contains(failure, pending), repr(failure)
                    def expected(error):
                        if isinstance(error, BaseExceptionGroup):
                            return all(expected(item) for item in error.exceptions)
                        return error is pending or type(error) is store.Refused
                    assert expected(failure), repr(failure)
                else:
                    assert type(failure) is store.Refused, repr(failure)
                if case in ('legacy', 'expired'):
                    assert received == [] and observations == []
                else:
                    assert len(received) == 7
                    closed(received)
                closed(session_fds)
                expected_runs = 1 if case in ('valid', 'response-fail') else 0
                assert run.call_count == expected_runs
            if case in ('valid', 'response-fail'):
                counts = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                assert counts == {'protocol': 1, 'kind': 'completed', 'scope_id': inputs.offer.guest.scope_id,
                    'call_id': 'original-node-call', 'calls': 1, 'input_tokens': 1, 'output_tokens': 1}
                assert observations == ['source-before-watcher', 'session-cleanup',
                                        'response-after-cleanup', 'counts-after-cleanup']
                if case == 'valid':
                    metadata = json.loads(read(call._source_slot._bridge,
                        int.from_bytes(read(call._source_slot._bridge, 4), 'big')))
                    body = read(call._source_slot._bridge, metadata['response_bytes'])
                    assert metadata['kind'] == 'system_source_response' and metadata['protocol'] == 1
                    assert body and call._source_slot._bridge.recv(1) == b''
                else:
                    assert call._source_slot._bridge.recv(1) == b''
            elif case == 'pending':
                assert observations == ['source-before-watcher', 'pending-before-source-close', 'session-cleanup']
                assert actual.stdout.closed and actual.stderr.closed
            assert channel.fileno() == -1
            assert threading.active_count() == 1
            call.check()
            return {'case': case, 'outcome': outcome, 'observations': observations,
                    'actual_received_sources': len(source_fds), 'provider_calls': 0, 'vm_starts': 0}
        finally:
            if actual is not None:
                actual.stdout.close()
                actual.stderr.close()


def runtime_ready():
    """Explicit host-only probe: actual fixed script/local queries, no Dispatch."""
    import array
    from contextlib import ExitStack
    cut = time.monotonic()+8
    def pipe_read(stream, count):
        data = bytearray()
        while len(data) < count:
            remaining = cut-time.monotonic()
            assert remaining > 0 and select.select([stream], [], [], remaining)[0]
            part = os.read(stream.fileno(), count-len(data))
            assert part, 'fixed system control closed before readiness'
            data.extend(part)
        return bytes(data)
    with original() as (call, inputs, _, source_peer, _), ExitStack() as held:
        key(inputs._profile)
        SystemInputSender(call).publish()
        bootstrap, child_bootstrap = held.enter_context(pair())
        incoming, write = os.pipe()
        read_fd, outgoing = os.pipe()
        response_fd, response_writer = os.pipe()
        original_fds = [incoming, outgoing]
        write = held.enter_context(os.fdopen(write, 'wb', buffering=0))
        read_parent = held.enter_context(os.fdopen(read_fd, 'rb', buffering=0))
        response = held.enter_context(os.fdopen(response_fd, 'rb', buffering=0))
        os.set_blocking(incoming, False)
        os.set_blocking(outgoing, False)
        child = subprocess.Popen([sys.executable, '-I', '-B', '-S', str(Path(worker.__file__).resolve())],
            cwd=ROOT, stdin=child_bootstrap, stdout=source_peer, stderr=response_writer)
        child_bootstrap.close()
        os.close(response_writer)
        source_peer.close()
        try:
            bootstrap.sendmsg([BOOTSTRAP], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', original_fds))])
            bootstrap.shutdown(socket.SHUT_WR)
            for fd in original_fds:
                os.close(fd)
            original_fds.clear()
            assert pipe_read(read_parent, len(worker.SOURCE_CLOCK_STARTED)) == worker.SOURCE_CLOCK_STARTED
            value = message(call, inputs, lifetime=4000)
            body = json.dumps(value, separators=(',', ':')).encode()
            assert write.write(len(body).to_bytes(4, 'big')+body) == len(body)+4
            size = int.from_bytes(pipe_read(read_parent, 4), 'big')
            data = json.loads(pipe_read(read_parent, size))
            assert data == {'protocol': 2, 'kind': 'system_ready', 'scope_id': inputs.offer.guest.scope_id,
                'call_id': 'original-node-call', 'request_bytes': call.staged.request_bytes,
                'output_tokens': call.staged.output_limit, 'response_bytes': 16384}
            write.close()  # No system Dispatch has been sent.
            assert child.wait(timeout=8) == 0
            assert read_parent.read() == b'' and response.read() == b''
            call.check()
            return {'case': 'runtime-ready', 'actual_fixed_script': True, 'exit': child.returncode,
                    'actual_public_queries': 2, 'dispatch_frames_sent': 0,
                    'response_bytes': 0, 'provider_calls': 0, 'vm_starts': 0}
        finally:
            if child.poll() is None:
                child.kill()
            child.wait(timeout=3)
            for fd in original_fds:
                os.close(fd)


class SystemSourceWorkerControls(unittest.TestCase):
    def test_closed_CA_less_system_source_offer_and_fixture_family_refusal(self):
        call = {'protocol': 2, 'kind': 'guest_call', 'scope_id': 'scope', 'sequence': 1,
                'work': 'target/private/call', 'request_bytes': 1, 'output_tokens': 1,
                'request_sha256': 'a'*64}
        value = {'protocol': 1, 'kind': 'prepare_system_source', 'call': call,
                 'system': {'protocol': 1, 'kind': 'prepare_system', 'scope_id': 'scope', 'call_id': 'call',
                            'profile': 'target/private/provider.json', 'work': call['work'], 'lifetime_ms': 2000}}
        parsed = codec.parse_offer(json.dumps(value).encode())
        self.assertEqual(parsed.system.work, call['work'])
        with self.assertRaises(FrozenInstanceError):
            parsed.system.profile = 'foreign'
        with self.assertRaises(store.Refused):
            fixture_offer(json.dumps(value).encode())
        for path, field, bad in (((), 'protocol', True), ((), 'kind', 'prepare_source_fixture'),
                                 (('system',), 'port', 443), (('system',), 'certificate', 'target/private/ca.pem'),
                                 (('system',), 'endpoint', 'https://api.example.com/v1/responses'),
                                 (('system',), 'lifetime_ms', True), (('system',), 'lifetime_ms', 30001),
                                 (('system',), 'scope_id', 'foreign'), (('system',), 'work', 'target/private/other'),
                                 (('system',), 'profile', '../foreign'), (('call',), 'sequence', True)):
            row = copy.deepcopy(value)
            cursor = row
            for item in path:
                cursor = cursor[item]
            cursor[field] = bad
            with self.subTest(path=path, field=field), self.assertRaises(store.Refused):
                codec.parse_offer(json.dumps(row).encode())
        with self.assertRaises(store.Refused):
            codec.parse_offer(b'{"protocol":1,'+json.dumps(value).encode()[1:])

    def test_actual_original_source_flow_cleanup_and_refusal_composition(self):
        for case in ('valid', 'parent', 'legacy', 'scope', 'expired', 'pending', 'response-fail'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--case', case],
                                        cwd=ROOT, capture_output=True, timeout=15)
                self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
                print(result.stdout.decode().strip())

    def test_actual_fixed_main_flags_and_non_protocol_stdio_refuse_without_output(self):
        script = str(Path(worker.__file__).resolve())
        for flags, args, expected in ((['-I', '-B', '-S'], [], 1), (['-B'], [], 2),
                                      (['-I', '-B', '-S'], ['foreign'], 2)):
            result = subprocess.run([sys.executable, *flags, script, *args], input=b'not fixed sockets',
                                    capture_output=True, timeout=5)
            self.assertEqual(result.returncode, expected)
            self.assertEqual((result.stdout, result.stderr), (b'', b''))

    def test_actual_fixed_main_adopts_original_pipe_bridge_reply_roles_before_stub_flow(self):
        for failure in (False, True):
            code = f'''
import os,sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
import harness_system_source_worker as worker
from harness_data_control import FixedDataControl
from harness_guest_reply_pipe import GuestReplyWriter
from harness_worker_control import write_channel_fd

def observed(control, bridge, *, reply_writer):
    assert type(control) is FixedDataControl and type(reply_writer) is GuestReplyWriter
    control.check();reply_writer.check()
    assert bridge.fileno()==1
    assert os.write(write_channel_fd(control),b'role-bound')==10
    if {failure!r}: raise OSError('controlled post-entry refusal')
    return 'parent_closed'
worker.run_worker=observed
raise SystemExit(worker.main())
'''
            with self.subTest(failure=failure), fixed_control_main(
                    [sys.executable, '-I', '-B', '-S', '-c', code]) as roles:
                child, _, read_parent, source, response = roles
                self.assertEqual(child.wait(timeout=5), 1 if failure else 0)
                self.assertEqual(read_parent.read(), b'role-bound')
                self.assertEqual(response.read(), b'')
                self.assertEqual(source.recv(1), b'')


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--case':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
