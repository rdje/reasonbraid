"""Subjects: harness_system_task_broker_worker.py, harness_system_broker_wire.py.

Clean child enters actual main with only fixed stdio. Runtime/images/VM and the
reply peer are controlled; no Node admission, key, provider or VM process.
"""
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import time
import traceback
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'scripts'), str(ROOT / 'scripts/tests')]
import harness_control_reader as readers
import harness_guest_session as session
import harness_guest_vm as vm
import harness_guest_task_wire as fixture_wire
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_system_broker_wire as wire
import harness_system_task_broker_worker as worker
from harness_guest_task_answer_wire import parse_chunk
from harness_inference_broker import response_frame
from harness_serial_startup import SerialStartup
from harness_system_broker_execution import SystemBrokerExecution
from harness_system_broker_inputs import SystemBrokerInputs
from probe_harness_task_input import samples
from task_context_fixture import context_task, encoded
from test_harness_guest_execution import report
from test_harness_guest_session import FixedRuntime
from test_harness_guest_task_answer import console, events
from test_harness_guest_task_session import SMALL_TASK_PIN
from test_harness_guest_task_wire import records, frame, SCOPE
from test_harness_provider_credentials import frame as request_frame
from test_harness_serial_broker_worker import roles, exact
from test_harness_system_broker import sources, system_offer
from test_harness_system_broker_execution import fifo_exact
from test_harness_system_exchange import packet
from test_harness_system_worker_session import group_contains

ANSWER = b'fixed system Task answer'


def send(writer, data, cut):
    remaining = memoryview(data)
    while remaining:
        assert time.monotonic() < cut, 'test parent write deadline'
        if not select.select([], [writer], [], .05)[1]:
            continue
        try:
            count = writer.write(remaining)
        except BlockingIOError:
            continue
        assert count and count > 0
        remaining = remaining[count:]


def child_main(case):
    """Install explicit fixture simulations, then run the unchanged fixed main.

    No fixture or report file opens before main's real descriptor census. The
    parent owns source files; all observation output follows joined root finish.
    """
    key_opens = []
    def audit(event, args):
        if event == 'open' and isinstance(args[0], (str, bytes)) \
                and os.fsdecode(args[0]).split('/')[-1] == 'api-key.json':
            key_opens.append(True)
            raise AssertionError('system Task opened a credential')
    sys.addaudithook(audit)
    signal.signal(signal.SIGINT, signal.default_int_handler)
    owners, inputs, executions, errors, pending, finished = [], [], [], [], [], []
    root_fds, task_fds, publication, root_failures = [], [], [], []
    producer_error = RuntimeError('controlled system Task VM failure')
    close_error = OSError('controlled original coordinator close failure')
    native_adopt = SerialStartup.from_stdio
    native_finish = SerialStartup.finish
    native_prepare = SystemBrokerInputs.from_task_startup
    native_construct = SystemBrokerExecution.__init__
    native_close = SystemBrokerExecution.close
    native_publish = SystemBrokerExecution.publish_observation
    native_flow = worker.run_execution
    native_reader_close = readers.ControlReader.close
    native_finish_before_exit = worker.finish_before_exit

    def finish_before_exit(error):
        root_failures.append(''.join(traceback.format_exception(error)))
        return native_finish_before_exit(error)

    def adopt():
        owner = native_adopt()
        owners.append(owner)
        root_fds.extend((*owner.control._fds, owner._slots[0].bridge.fileno(),
                         owner._slots[0].reply_reader._fd))
        return owner

    def prepare(payload, startup, **options):
        owner = native_prepare(payload, startup, **options)
        inputs.append(owner)
        task = owner._guest._task_input
        assert task.data is startup._task_input and task.deadline == owner._deadline
        task_fds.append(task._held.fd)
        return owner

    def construct(owner, *args):
        native_construct(owner, *args)
        executions.append(owner)

    def producer(qemu, images, work, port, **options):
        owner, execution = inputs[0], executions[0]
        guest = owner._guest
        assert (qemu, images, work) == (guest._qemu, guest._images, guest._work)
        assert port == owner.offer.guest.port and options['deadline'] == owner._deadline
        assert options['task_input'] is guest._task_input and options['cancel'] is guest._task_input
        assert execution._parent._execution_taken
        if case in ('vm-error', 'vm-close-error'):
            raise producer_error
        raw = request_frame(owner.profile)
        os.write(guest._fifos['inference.out'], b'RBINF1 ' + str(len(raw)).encode() + b'\n' + raw)
        expected = response_frame(200, b'system reply')
        assert fifo_exact(guest._fifos['inference.in'], len(expected), owner) == expected
        return console(events(ANSWER.decode())), b'', report(guest)

    def close(owner):
        native_close(owner)
        if case == 'vm-close-error':
            raise close_error

    def publish(owner):
        assert owner._closed and inputs[0]._closed and inputs[0]._guest._closed
        publication.append(True)
        return native_publish(owner)

    def flow(owner):
        try:
            return native_flow(owner)
        except BaseException as error:
            errors.append(error)
            raise

    def reader_close(reader):
        if case == 'reader-pending' and executions and reader is executions[0]._parent._reader \
                and not pending:
            pending.append(reader.pending)
            raise reader.pending
        return native_reader_close(reader)

    def finish(owner):
        if executions:
            execution = executions[0]
            assert execution._parent.reader_closed and not execution.turn._thread.is_alive()
            assert inputs[0]._closed and inputs[0]._guest._closed
        for fd in root_fds[2:]:
            assert os.fstat(fd).st_ino > 0, 'slot closed before joined root finish'
        finished.append(True)
        return native_finish(owner)

    def pin(value):
        return len(value), hashlib.sha256(value).hexdigest()

    with ExitStack() as patches:
        # These are the same explicit small public-test inputs made by sources().
        patches.enter_context(patch.object(session.policy, 'supported_host', return_value=True))
        patches.enter_context(patch.object(session.policy, 'ASSETS', {'small.dat': pin(b'fixed source')}))
        patches.enter_context(patch.object(vm.artifacts, 'qualifies', return_value=True))
        patches.enter_context(patch.object(vm.composite, 'DISK_BYTES', 4096))
        patches.enter_context(patch.object(vm, 'DISK_SHA256', hashlib.sha256(b'\0' * 4096).hexdigest()))
        patches.enter_context(patch.object(vm.composite, 'PINS',
            {'kernel': pin(b'kernel'), 'drivers': pin(b'driver')}))
        patches.enter_context(patch.object(vm, 'TASK_INITRAMFS_PIN',
            (10, 'f' * 64) if case == 'wrong-image' else SMALL_TASK_PIN))
        patches.enter_context(patch.object(session, 'Executable', FixedRuntime))
        patches.enter_context(patch.object(monitor, '_run',
            side_effect=AssertionError('fixture must not execute a runtime process')))
        patches.enter_context(patch.object(sys, 'argv', [str(Path(worker.__file__))]))
        patches.enter_context(patch.object(SerialStartup, 'from_stdio', side_effect=adopt))
        patches.enter_context(patch.object(SerialStartup, 'finish', new=finish))
        patches.enter_context(patch.object(SystemBrokerInputs, 'from_task_startup', side_effect=prepare))
        patches.enter_context(patch.object(SystemBrokerExecution, '__init__', new=construct))
        patches.enter_context(patch.object(SystemBrokerExecution, 'close', new=close))
        patches.enter_context(patch.object(SystemBrokerExecution, 'publish_observation', new=publish))
        patches.enter_context(patch.object(worker, 'run_execution', side_effect=flow))
        patches.enter_context(patch.object(worker, 'finish_before_exit', side_effect=finish_before_exit))
        patches.enter_context(patch.object(readers.ControlReader, 'close', new=reader_close))
        run = patches.enter_context(patch.object(session.vm, 'run', side_effect=producer))
        status = worker.main()
        vm_calls = run.call_count
    assert len(owners) == len(finished) == 1
    for fd in (*root_fds, *task_fds):
        try:
            os.fstat(fd)
        except OSError:
            pass
        else:
            raise AssertionError('actual startup/Task handle survived root finish')
    assert vm_calls == int(case in ('one', 'vm-error', 'vm-close-error'))
    assert len(publication) == int(case == 'one'), root_failures
    if case in ('vm-error', 'vm-close-error'):
        assert len(errors) == 1 and group_contains(errors[0], producer_error), errors
    if case == 'vm-close-error':
        assert group_contains(errors[0], close_error)
    if case == 'reader-pending':
        assert len(pending) == len(errors) == 1 and group_contains(errors[0], pending[0])
        assert pending[0].reader.closed
    assert not key_opens
    return dict(status=status, simulated_vm_invocations=vm_calls, joined_root_finish=len(finished),
                observation_publications=len(publication), pending_reader=len(pending),
                provider_calls=0, key_opens=0, vm_processes=0, errors=root_failures)


def actor(case):
    with roles() as (bootstrap, writer, reader, _producer, reply, publish), sources() as (value, work, attempts):
        value['lifetime_ms'] = 1500 if case == 'expired' else 8000
        if case == 'expired':
            value['provider']['lifetime_ms'] = 1500
        if case == 'legacy':
            value.update(protocol=4, kind='prepare_guest_task_broker')
        data = encoded(context_task()) if case == 'context' else samples()[
            'boundary' if case == 'boundary' else 'simple']
        if case == 'malformed':
            data = b'{}'
        payload = frame(value) + b''.join(frame(row) for row in records(data))
        result_path = work.relative + '/main-observation.json'
        command = [sys.executable, '-I', '-B', '-S', __file__, '--fixed-main', case, result_path]
        child = subprocess.Popen(command, cwd=ROOT, stdin=bootstrap,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, close_fds=True)
        failure = None
        ready = observed = 0
        try:
            publish()
            cut = time.monotonic() + 12
            try:
                assert exact(reader, len(worker.GUEST_CLOCK_STARTED), cut) == worker.GUEST_CLOCK_STARTED
                send(writer, payload, cut)
                if case in ('legacy', 'malformed', 'wrong-image'):
                    assert select.select([reader], [], [], max(0, cut-time.monotonic()))[0]
                    assert reader.read(4) == b'', 'unexpected Ready'
                else:
                    size = int.from_bytes(exact(reader, 4, cut), 'big')
                    assert json.loads(exact(reader, size, cut)) == dict(
                        protocol=5, kind='guest_system_task_broker_ready', scope_id=SCOPE)
                    ready = 1
                    if case == 'expired':
                        assert select.select([reader], [], [], max(0, cut-time.monotonic()))[0]
                        assert reader.read(4) == b'', 'expired work published an observation'
                    elif case in ('one', 'bad-grant', 'vm-error', 'vm-close-error'):
                        send(writer, packet('execute_guest', scope='foreign' if case == 'bad-grant' else SCOPE), cut)
                        if case == 'one':
                            size = int.from_bytes(exact(reader, 4, cut), 'big')
                            offer = json.loads(exact(reader, size, cut))
                            assert offer['protocol'] == 3 and offer['kind'] == 'guest_call' and offer['sequence'] == 1, offer
                            body = b'system reply'
                            metadata = frame(dict(protocol=1, kind='system_source_response',
                                scope_id=SCOPE, sequence=1, response_bytes=len(body)))
                            send(reply, metadata+body, cut)
                            reply.close()
                            send(writer, packet('source_consumed', sequence=1), cut)
                            size = int.from_bytes(exact(reader, 4, cut), 'big')
                            chunk, total = parse_chunk(exact(reader, size, cut), SCOPE, 1, 1, 0, None)
                            assert chunk == ANSWER and total == len(ANSWER)
                            size = int.from_bytes(exact(reader, 4, cut), 'big')
                            observation = json.loads(exact(reader, size, cut))
                            assert observation['protocol'] == 3 and observation['broker_response_delivered'] is True
                            assert observation['provider_usage'] is None and observation['outer_outcome'] is None
                            assert observation['launch_qualified'] is False
                            observed = 1
                        else:
                            assert select.select([reader], [], [], max(0, cut-time.monotonic()))[0]
                            assert reader.read(4) == b'', 'unexpected failed-flow observation'
            except BaseException as error:
                failure = error
            finally:
                writer.close()
            code = child.wait(timeout=15)
            result = json.loads((ROOT/result_path).read_text())
            assert code == 0 and 'error' not in result, (code, repr(failure), result)
            assert failure is None, (case, repr(failure), result)
            expected = 0 if case in ('one', 'parent-close', 'context', 'boundary') else 1
            assert result['status'] == expected, (case, result)
            if case in ('legacy', 'malformed'):
                assert os.listdir(attempts.fd) == []
            result.pop('errors')
            return dict(case=case, ready=ready, observations=observed, **result)
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()


class SystemTaskWorkerControls(unittest.TestCase):
    def test_separate_closed_ready5_and_fixture_family_refusal(self):
        value = json.loads(wire.ready_frame(SCOPE)[4:])
        self.assertEqual(value, dict(protocol=5, kind='guest_system_task_broker_ready', scope_id=SCOPE))
        self.assertEqual(int.from_bytes(wire.ready_frame(SCOPE)[:4], 'big'), len(wire.ready_frame(SCOPE))-4)
        for scope in (True, 1, '', 'foreign scope'):
            with self.subTest(scope=scope), self.assertRaises(store.Refused):
                wire.ready_frame(scope)
        with self.assertRaises(store.Refused):
            fixture_wire.parse_offer(json.dumps(system_offer()).encode())
        self.assertEqual(json.loads(fixture_wire.ready_frame(SCOPE)[4:])['protocol'], 4)

    def test_actual_clean_child_main_with_simulated_vm(self):
        for case in ('parent-close', 'context', 'boundary', 'one', 'expired', 'legacy', 'malformed',
                     'wrong-image', 'bad-grant', 'vm-error', 'vm-close-error', 'reader-pending'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--case', case],
                                        cwd=ROOT, capture_output=True, timeout=22)
                self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
                print(result.stdout.decode().strip())

    def test_actual_script_refuses_flags_arguments_or_wrong_stdio_silently(self):
        script = ROOT / 'scripts/harness_system_task_broker_worker.py'
        for flags, args, status in ((['-B'], [], 2), (['-I', '-B', '-S'], ['selector'], 2),
                                    (['-I', '-B', '-S'], [], 1)):
            result = subprocess.run([sys.executable, *flags, str(script), *args], cwd=ROOT,
                                    input=b'not startup', capture_output=True, timeout=5)
            self.assertEqual((result.returncode, result.stdout, result.stderr), (status, b'', b''))


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == '--fixed-main':
        destination = ROOT/sys.argv[3]
        try:
            result = child_main(sys.argv[2])
            code = 0
        except BaseException:
            result = dict(error=traceback.format_exc())
            code = 1
        with destination.open('x') as output:
            json.dump(result, output)
            output.flush()
            os.fsync(output.fileno())
        raise SystemExit(code)
    if len(sys.argv) == 3 and sys.argv[1] == '--case':
        print(json.dumps(actor(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
