"""Actual serial flow/resources, injected VM producer and controlled Node peer.

Subjects: harness_serial_broker_worker.py, harness_guest_broker_execution.py,
harness_serial_parent.py, harness_guest_session.py, serial_call_source_probe.py.
No actual Node grant/budget, VM process, provider or outer-goal qualification.
"""
import copy
from contextlib import ExitStack
import io
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT/'scripts'), str(ROOT/'scripts/tests')]
import harness_guest_session as session
import harness_monitored_worker as monitor
import harness_runtime_dependencies as runtime
import harness_serial_broker_worker as worker
from harness_guest_broker_execution import GuestBrokerExecution
from harness_serial_parent import SerialGuestParent
from harness_inference_broker import response_frame
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import sources
from test_harness_guest_execution import report
from test_harness_provider_credentials import frame
from test_harness_serial_call_routes import original_slots, assert_refused
from test_harness_serial_parent import message
from test_harness_serial_turn import until, response


class _FixturePeerStopped(Exception):
    """Explicit fixture stop after the worker's original flow ended."""


def _peer_exact(stream, size, cut, stopped):
    """Keep the exact borrowed reader alive until its thread consumes stop.

    This in-process bootstrap retains creator writers, so peer EOF alone cannot
    end a failed preparation. Stop only an empty wait; buffered protocol bytes
    still undergo their original checks. Never close a descriptor under select.
    """
    result = bytearray()
    while len(result) < size:
        remaining = cut-time.monotonic()
        if remaining <= 0:
            raise AssertionError('fixture report deadline')
        if not select.select([stream], [], [], min(.05, remaining))[0]:
            if stopped.is_set():
                raise _FixturePeerStopped()
            continue
        piece = stream.read(size-len(result))
        if not piece:
            raise AssertionError('fixture report ended before complete frame')
        result.extend(piece)
    return bytes(result)


def run_case(case):
    count = 2 if case == 'two' else 0 if case in ('zero', 'no-grant', 'preparation-error') else 1
    with original_slots(control=True) as (startup, producers, node_write, node_read), \
            sources() as (value, _, _, _):
        configure(value)
        value.update(protocol=3, kind='prepare_guest_serial_broker')
        payload = json.dumps(value).encode()
        cut = startup.startup_started+value['lifetime_ms']/1000
        owners, errors, observations, statuses, reaped = [], [], [], [], []
        flow_finished = threading.Event()
        peer_stopped = threading.Event()
        parents = []
        preparation_error = RuntimeError('controlled original preparation failure')
        producer_error = RuntimeError('controlled original VM failure')

        class Child:
            returncode = None
            stdout, stderr = io.BytesIO(), io.BytesIO()
        child = Child()
        pending = monitor.CleanupPending(child, {'outcome': 'cleanup_unknown'})

        def create(inputs, parent):
            assert type(parent) is SerialGuestParent
            original = GuestBrokerExecution(inputs, parent)
            owners.append(original)
            assert parent._execution_inputs is inputs and not inputs._guest._used
            assert_refused(lambda: inputs._guest._execute_for_broker(original))
            try:
                copy.copy(original)
            except TypeError:
                pass
            else:
                raise AssertionError('execution custody copied')
            return original

        def parent(*args, **kwargs):
            original = SerialGuestParent(*args, **kwargs)
            parents.append(original)
            return original

        def exact(stream, size, cut):
            return _peer_exact(stream, size, cut, flow_finished)

        def node_peer():
            try:
                data = len(payload).to_bytes(4, 'big')+payload
                assert node_write.write(data) == len(data)
                size = int.from_bytes(exact(node_read, 4, cut), 'big')
                ready = json.loads(exact(node_read, size, cut))
                assert ready == {'protocol': 3, 'kind': 'guest_serial_broker_ready',
                                 'scope_id': value['scope_id']}
                if case == 'no-grant':
                    node_write.close()
                else:
                    assert node_write.write(message('execute_guest'))
                for sequence in range(1, count+1):
                    size = int.from_bytes(exact(node_read, 4, cut), 'big')
                    proposal = json.loads(exact(node_read, size, cut))
                    assert proposal['protocol'] == 3 and proposal['sequence'] == sequence
                    producer, writer = producers[sequence-1]
                    source = subprocess.Popen([sys.executable, '-I', '-B', '-S',
                        str(ROOT/'scripts/tests/serial_call_source_probe.py')], cwd=ROOT,
                        stdin=producer, stdout=subprocess.PIPE, stderr=writer)
                    producer.close(); writer.close()
                    try:
                        output = source.communicate(timeout=6)[0]
                        assert source.returncode == 0, output
                        statuses.append(source.returncode)
                    finally:
                        if source.poll() is None:
                            source.kill()
                        source.communicate()
                    assert node_write.write(message('source_consumed', sequence=sequence))
                if case in ('one', 'two'):
                    size = int.from_bytes(exact(node_read, 4, cut), 'big')
                    observations.append(json.loads(exact(node_read, size, cut)))
                assert flow_finished.wait(5), 'original flow did not finish'
                # This in-process bootstrap fixture retains creator pipe ends.
                # They prevent EOF; check actual owner closure below instead.
                if select.select([node_read], [], [], 0)[0]:
                    assert node_read.read(1) == b'', 'finished flow sent extra lifecycle data'
            except _FixturePeerStopped:
                peer_stopped.set()
            except BaseException as error:
                errors.append(error)
                node_write.close()

        def producer(qemu, images, work, port, **options):
            execution = owners[0]
            inputs, parent = execution._inputs, execution._parent
            guest = inputs._guest
            assert (qemu, images, work) == (guest._qemu, guest._images, guest._work)
            assert port == inputs.offer.guest.port and options['deadline'] == cut
            assert options['cancel']._callback is guest._cancel
            assert parent._execution_taken and not parent.cancel.is_set()
            assert_refused(execution.close)
            for sequence in range(1, count+1):
                send(inputs, frame(inputs.profile))
                expected = response_frame(200, b'controlled slot '+str(sequence).encode()+b'\n')
                response(inputs, expected, cut)
                until(lambda: len(parent._retired) == sequence, cut)
                assert all(not old._closed and not old.call._closed
                           for old in execution.turn.exchanges)
            if case == 'vm-error':
                raise producer_error
            if case == 'pending':
                raise pending
            return b'untrusted usage999 and goal success', b'', report(guest)

        def reap(actual):
            assert actual is child
            execution = owners[0]
            inputs = execution._inputs
            assert not execution.turn._thread.is_alive()
            # Session marks work closed before Images consumes pending cleanup;
            # the actual held descriptors and outer Inputs must remain alive.
            assert not inputs._closed and inputs._guest._closed
            assert not inputs._guest._qemu.closed
            for old in execution.turn.exchanges:
                assert not old.call._closed
                assert os.fstat(old.call._staged._body.fd)
            assert os.fstat(inputs._profile.fd) and os.fstat(inputs._certificate.fd)
            actual.returncode = -15
            reaped.append(actual)

        controller = threading.Thread(target=node_peer, name='controlled-serial-execution-node')
        controller.start()
        try:
            with ExitStack() as patches:
                patches.enter_context(patch.object(worker, 'GuestBrokerExecution', side_effect=create))
                patches.enter_context(patch.object(worker, 'SerialGuestParent', side_effect=parent))
                vm = patches.enter_context(patch.object(session.vm, 'run', side_effect=producer))
                patches.enter_context(patch.object(runtime, 'kill_and_reap', side_effect=reap))
                if case in ('preparation-error', 'unexpected-preparation-error'):
                    patches.enter_context(patch.object(worker.GuestBrokerInputs,
                        'from_serial_startup', side_effect=preparation_error))
                try:
                    result = worker.run_execution(startup)
                    raised = None
                except BaseException as error:
                    raised, result = error, None
            flow_finished.set()
            controller.join(timeout=7)
            assert not controller.is_alive(), 'fixture peer stop must join before closing its descriptors'
            if raised is not None and (not owners and case != 'preparation-error'
                                       or case not in ('preparation-error', 'vm-error', 'pending', 'zero')):
                if errors:
                    raise BaseExceptionGroup('original flow and fixture peer failures', [raised, *errors])
                raise raised
            assert not errors, errors
            assert len(parents) == 1 and parents[0].reader_closed
            assert startup.control._fds == []
            if case == 'preparation-error':
                assert raised is preparation_error
                assert result is None and not owners and not observations and not statuses
                assert peer_stopped.is_set() and not reaped
                assert startup._claimed == [False, False]
                assert all(os.fstat(slot._reply._fd) for slot in startup._slots)
                vm.assert_not_called()
                return {'case': case, 'original_cause_retained': raised is preparation_error,
                        'fixture_peer_joined': True, 'parent_reader_joined': True,
                        'source_children': 0, 'actual_node_or_vm': False}
            execution = owners[0]
            inputs, parent = execution._inputs, execution._parent
            assert not execution.turn._thread.is_alive() and parent.reader_closed
            assert startup.control._fds == []
            assert execution._closed and inputs._closed and inputs._guest._closed
            assert all(old._closed and old.call._closed for old in execution.turn.exchanges)
            assert statuses == [0]*count and len(parent._retired) == count
            assert all(os.fstat(slot._reply._fd) for slot in startup._slots)
            assert startup._claimed == ([True, True] if count == 2 else
                                       [True, False] if count else [False, False])
            if case in ('one', 'two'):
                assert raised is None and result == 'guest_execution_observed', raised
                observed = observations[0]
                assert observed['protocol'] == 3 and observed['sequence'] == count
                assert observed['scope_id'] == value['scope_id']
                assert observed['broker_response_delivered'] is True
                assert observed['provider_usage'] is None and observed['outer_outcome'] is None
                assert observed['launch_qualified'] is False and observed['stdout_bytes'] > 0
                assert 'stdout' not in observed and not execution.errors
            elif case == 'no-grant':
                assert raised is None and result == 'parent_closed'
                vm.assert_not_called()
                assert execution.turn._thread.ident is None
            else:
                assert raised is not None and not observations
                if case == 'vm-error':
                    assert execution.vm_error is producer_error
                if case == 'pending':
                    assert execution.vm_error is pending and reaped == [child]
                    assert child.stdout.closed and child.stderr.closed
            assert_refused(execution.run)
            assert_refused(execution.publish_observation)
            return {'case': case, 'retired': count, 'observations': len(observations),
                    'pending_cleanup_consumed': bool(reaped), 'actual_node_or_vm': False}
        finally:
            flow_finished.set()
            if controller.is_alive():
                # Keep the fixture's original read/write objects alive until
                # this exact peer consumes stop; never close beneath select.
                controller.join(timeout=7)
                assert not controller.is_alive()


class SerialExecutionControls(unittest.TestCase):
    def test_preparation_failure_retains_original_cause_and_joins_exact_fixture_threads(self):
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__,
                                 '--child', 'preparation-error'], cwd=ROOT,
                                capture_output=True, timeout=10)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        observed = json.loads(result.stdout)
        self.assertTrue(observed['original_cause_retained'])
        self.assertTrue(observed['fixture_peer_joined'] and observed['parent_reader_joined'])
        self.assertEqual(observed['source_children'], 0)
        self.assertEqual(result.stderr, b'')
        print(result.stdout.decode().strip())

    def test_unexpected_preparation_failure_survives_fixture_cleanup(self):
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__,
                                 '--child', 'unexpected-preparation-error'], cwd=ROOT,
                                capture_output=True, timeout=10)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b'RuntimeError: controlled original preparation failure', result.stderr)
        self.assertNotIn(b'AssertionError', result.stderr)
        self.assertNotIn(b'Bad file descriptor', result.stderr)
        self.assertEqual(result.stdout, b'')

    def test_original_flow_cleanup_observation_and_no_grant_or_failed_vm(self):
        for case in ('two', 'one', 'zero', 'no-grant', 'vm-error', 'pending'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--child', case],
                                        cwd=ROOT, capture_output=True, timeout=25)
                self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
                print(result.stdout.decode().strip())


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
