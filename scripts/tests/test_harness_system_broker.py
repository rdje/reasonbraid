"""Original system Task startup/slot/FIFO custody; runtime/image results simulated.

Subjects: harness_system_broker_wire.py, harness_system_broker_inputs.py,
harness_system_broker_call.py. Actual native startup imports run in fresh actors.
"""
import copy
from contextlib import contextmanager, ExitStack
from dataclasses import FrozenInstanceError
import hashlib
import json
import os
from pathlib import Path
import pickle
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'scripts'), str(ROOT / 'scripts/tests')]
import harness_guest_broker as legacy
from harness_guest_broker_call import GuestBrokerCall
import harness_guest_vm as vm
from harness_guest_request import GuestRequestInput
from harness_guest_task_wire import receive_task_input
import harness_private_store as store
from harness_serial_startup import SerialStartup
import harness_system_broker_call as calls
import harness_system_broker_inputs as inputs
import harness_system_broker_wire as wire
from probe_harness_task_input import samples
from task_context_fixture import context_task, encoded
from test_harness_guest_broker import offer
from test_harness_guest_session import inputs as guest_sources
from test_harness_guest_task_session import SMALL_TASK_PIN
from test_harness_guest_task_wire import records, frame as task_frame, SCOPE
from test_harness_provider_credentials import key_fixture, frame as request_frame
from test_harness_serial_broker_worker import roles


def system_offer():
    value = offer()
    value.update(protocol=5, kind='prepare_guest_system_task_broker', scope_id=SCOPE)
    value['provider'].pop('certificate')
    value['provider'].pop('port')
    return value


@contextmanager
def sources(fixture=False):
    with guest_sources() as (runtime, artifacts, attempts), key_fixture(with_key=False) as (work, original, _):
        settings = json.loads(original.directory.read_file(original.name))
        if not fixture:
            settings['endpoint'] = 'https://api.example.com/v1/responses'
        work.create_file('system-provider.json', json.dumps(settings).encode())
        value = system_offer()
        value.update(runtime_profile=runtime, artifacts=artifacts, lifetime_ms=5000)
        value['provider'].update(profile=work.relative + '/system-provider.json', lifetime_ms=5000)
        value['provider']['maximum']['output_tokens'] = 2000
        with patch.object(vm, 'TASK_INITRAMFS_PIN', SMALL_TASK_PIN):
            yield value, work, attempts


@contextmanager
def startup_input(data, *, complete=True):
    saved = os.dup(0)
    owner = None
    try:
        with roles() as (bootstrap, writer, _, _, _, publish):
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            publish()
            owner = SerialStartup.from_stdio()
            if complete:
                packet = b''.join(task_frame(row) for row in records(data))
                assert writer.write(packet) == len(packet)
                actual = receive_task_input(owner, SCOPE, deadline=owner.startup_started+5,
                                            cancel=threading.Event().is_set)
                assert actual == data and owner._task_input is actual
            yield owner
    finally:
        if owner is not None:
            owner.finish()
        os.dup2(saved, 0)
        os.close(saved)


def refuse(operation):
    try:
        operation()
    except store.Refused:
        return
    raise AssertionError('expected original system refusal')


def assert_closed(fds):
    for fd in fds:
        try:
            os.fstat(fd)
        except OSError:
            pass
        else:
            raise AssertionError('actual source remained open')


def run_case(case):
    key_opens = []
    def audit(event, args):
        if event == 'open' and isinstance(args[0], (str, bytes)) and os.fsdecode(args[0]).split('/')[-1] == 'api-key.json':
            key_opens.append(True)
            raise AssertionError('preparation attempted credential access')
    sys.addaudithook(audit)
    data = encoded(context_task()) if case == 'context' else samples()['simple']
    with startup_input(data, complete=case != 'missing-task') as startup, sources(case == 'fixture') as (value, work, attempts):
        cut = startup.startup_started + 5
        cancel = threading.Event()
        if case == 'scope':
            value['scope_id'] = 'foreign'
        elif case == 'malformed':
            value['provider']['certificate'] = work.relative + '/not-created.pem'
        elif case == 'expired':
            cut = time.monotonic() - 1
        elif case == 'renewed':
            cut += .1
        elif case == 'cancelled':
            cancel.set()
        callback = (lambda: False) if case == 'foreign-cancel' else cancel.is_set
        payload = json.dumps(value).encode()
        root_fds = [*startup.control._fds, startup._slots[0].bridge.fileno(), startup._slots[0].reply_reader._fd]
        root_pins = {fd: (os.fstat(fd).st_dev, os.fstat(fd).st_ino) for fd in root_fds}
        bad = case in ('scope', 'malformed', 'expired', 'renewed', 'cancelled',
                       'foreign-cancel', 'fixture', 'missing-task', 'constructor-cleanup')
        primary = store.Refused('controlled original construction failure')
        cleanup = OSError('controlled released profile close failure')
        native_close = inputs.QualifiedProviderProfile.close
        def close(profile):
            native_close(profile)
            if profile.relative == value['provider']['profile']:
                raise cleanup
        with ExitStack() as patches:
            if case == 'constructor-cleanup':
                patches.enter_context(patch.object(inputs.GuestSession, 'prepare_inference_channel', side_effect=primary))
                patches.enter_context(patch.object(inputs.QualifiedProviderProfile, 'close', new=close))
            if bad:
                if case == 'constructor-cleanup':
                    try:
                        inputs.SystemBrokerInputs.from_task_startup(payload, startup, deadline=cut, cancel=callback)
                    except BaseExceptionGroup as error:
                        assert error.exceptions == (primary, cleanup), error
                    else:
                        raise AssertionError('original construction/cleanup causes lost')
                else:
                    refuse(lambda: inputs.SystemBrokerInputs.from_task_startup(
                        payload, startup, deadline=cut, cancel=callback))
                assert startup._stopped and startup._preparation_attempted
                assert not any(startup._claimed)
                if case != 'constructor-cleanup':
                    assert os.listdir(attempts.fd) == []
                refuse(lambda: inputs.SystemBrokerInputs.from_task_startup(
                    payload, startup, deadline=startup.startup_started+5, cancel=cancel.is_set))
            else:
                owner = inputs.SystemBrokerInputs.from_task_startup(payload, startup, deadline=cut, cancel=callback)
                try:
                    assert owner._serial_startup is startup and owner._control_channel is startup.control
                    assert owner.guest._task_input.data is startup._task_input
                    assert owner._deadline == cut and owner._cancel.__self__ is cancel
                    assert not any(startup._claimed)
                    assert owner.guest.receipt()['vm_starts'] == owner.guest.receipt()['provider_requests'] == 0
                    assert os.listdir(owner.profile.credential_directory.fd) == []
                    assert not hasattr(owner, 'certificate')
                    refuse(lambda: GuestBrokerCall(owner, 1))
                    assert owner.reader.frames_read == 0 and not any(startup._claimed)
                    for operation in (copy.copy, copy.deepcopy, pickle.dumps):
                        try:
                            operation(owner)
                        except TypeError:
                            pass
                        else:
                            raise AssertionError('original inputs copied')
                    if case == 'duplicate-preparation':
                        refuse(lambda: inputs.SystemBrokerInputs.from_task_startup(payload, startup, deadline=cut, cancel=callback))
                        refuse(owner.check_preparation)
                    elif case == 'stopped':
                        startup.close()
                        refuse(owner.check_preparation)
                        owner.check()
                    elif case == 'pending':
                        import harness_monitored_worker as monitor
                        import harness_runtime_dependencies as runtime
                        import io
                        class Child:
                            returncode = None
                            stdout, stderr = io.BytesIO(), io.BytesIO()
                        child = Child()
                        original_profile = owner.profile
                        fds = [owner.profile.fd, owner.profile.credential_directory.fd, owner.reader._fd, owner.guest._work.fd,
                               owner.guest._task_input._held.fd, *owner.guest._fifos.values(),
                               *owner.guest._images.pass_fds]
                        observed = []
                        def reap(original):
                            assert original is child
                            original_profile.check()
                            assert os.listdir(original_profile.credential_directory.fd) == []
                            assert all(os.fstat(fd).st_ino > 0 for fd in fds)
                            observed.append(True)
                            original.returncode = -15
                        pending = monitor.CleanupPending(child, {'outcome': 'cleanup_unknown'})
                        with patch.object(runtime, 'kill_and_reap', side_effect=reap):
                            try:
                                owner.__exit__(type(pending), pending, None)
                            except BaseExceptionGroup as error:
                                assert error.exceptions[0] is pending
                                assert type(error.exceptions[1]) is store.Refused
                            else:
                                raise AssertionError('pending cleanup refusal was lost')
                        assert observed == [True] and child.returncode == -15
                        assert_closed(fds)
                    else:
                        row = json.loads(request_frame(owner.profile))
                        row['body'].pop('max_output_tokens', None)
                        if case == 'explicit':
                            row['body']['max_output_tokens'] = 2001
                        raw = json.dumps(row).encode()
                        assert os.write(owner.guest._fifos['inference.out'], b'RBINF1 '+str(len(raw)).encode()+b'\n'+raw) > 0
                        original_read = type(owner.reader).read_request
                        def read(reader):
                            result = original_read(reader)
                            if case == 'cancel-after-read':
                                cancel.set()
                            elif case == 'stop-after-read':
                                startup.close()
                            return result
                        with patch.object(type(owner.reader), 'read_request', new=read):
                            if case in ('explicit', 'cancel-after-read', 'stop-after-read'):
                                refuse(lambda: calls.SystemBrokerCall(owner, 1))
                                assert owner.reader.frames_read == 1 and startup._claimed == [True]
                                assert cancel.is_set() and startup._stopped
                                assert os.listdir(owner.profile.attempts.fd) == []
                            elif case == 'call-cleanup':
                                original_stage_close = GuestRequestInput.close
                                staged_fds = []
                                def stage_close(stage):
                                    staged_fds.extend((stage._work.fd, stage._body.fd))
                                    original_stage_close(stage)
                                    raise cleanup
                                with patch.object(calls.SystemBrokerCall, 'check_preparation', side_effect=primary), \
                                        patch.object(GuestRequestInput, 'close', new=stage_close):
                                    try:
                                        calls.SystemBrokerCall(owner, 1)
                                    except BaseExceptionGroup as error:
                                        assert error.exceptions == (primary, cleanup), error
                                    else:
                                        raise AssertionError('original call/close causes lost')
                                assert_closed(staged_fds)
                            else:
                                with calls.SystemBrokerCall(owner, 1) as call:
                                    stage = call.staged
                                    assert startup._claimed == [True] and owner.reader.frames_read == 1
                                    assert call._source_slot is startup._slots[0]
                                    assert call._reply_reader is startup._slots[0]._reply
                                    assert stage.request.profile is owner.profile
                                    assert stage._cancel is cancel and stage._deadline == cut
                                    assert os.listdir(stage.work.fd) == ['request.json']
                                    assert json.loads(stage.request.encoded)['max_output_tokens'] == 2000
                                    assert json.loads(stage.request.encoded)['input'] == row['body']['input']
                                    labels = json.loads(call.offer_frame()[4:])
                                    assert labels['protocol'] == 3 and labels['request_sha256'] == hashlib.sha256(stage.request.encoded).hexdigest()
                                    for operation in (copy.copy, copy.deepcopy, pickle.dumps):
                                        try:
                                            operation(call)
                                        except TypeError:
                                            pass
                                        else:
                                            raise AssertionError('original call copied')
                                    staged_fds = [stage.work.fd, stage.body.fd]
                                    call.check_preparation()
                                assert_closed(staged_fds)
                                owner.check_preparation()
                                if case == 'duplicate-call':
                                    refuse(lambda: calls.SystemBrokerCall(owner, 1))
                                    assert owner.reader.frames_read == 1
                    if not owner._closed:
                        assert os.listdir(owner._profile.credential_directory.fd) == []
                finally:
                    owner.close()
        # close() stops root writes but does not drain borrowed read/slot owners.
        for fd, pin in root_pins.items():
            if startup._stopped and fd == root_fds[1]:
                continue
            assert (os.fstat(fd).st_dev, os.fstat(fd).st_ino) == pin
        startup.finish()
        assert_closed(root_fds)
        assert not key_opens
        return {'case': case, 'key_opens': len(key_opens), 'runtime_queries': 0, 'provider_calls': 0,
                'vm_starts': 0, 'original_imports_consumed': len(root_fds)}


class SystemBrokerControls(unittest.TestCase):
    def test_closed_system_family_and_finite_limits_without_fixture_conversion(self):
        value = system_offer()
        parsed = wire.parse_offer(json.dumps(value).encode())
        self.assertEqual(parsed.provider.maximum.calls, 1)
        self.assertFalse(hasattr(parsed.provider, 'certificate'))
        self.assertFalse(hasattr(parsed.provider, 'port'))
        with self.assertRaises(FrozenInstanceError):
            parsed.provider.profile = 'foreign'
        for old in (legacy.parse_offer,):
            with self.assertRaises(store.Refused):
                old(json.dumps(value).encode())
        with self.assertRaises(store.Refused):
            wire.parse_offer(json.dumps(offer()).encode())
        for path, field, item in (((), 'protocol', True), ((), 'protocol', 4), ((), 'kind', 'prepare_guest_task_broker'),
                                  ((), 'scope_id', 'bad scope'), ((), 'command', 'foreign'),
                                  (('provider',), 'certificate', 'target/private/ca.pem'),
                                  (('provider',), 'port', 443), (('provider',), 'endpoint', 'https://api.example.com/v1/responses'),
                                  (('provider',), 'profile', '../foreign'), (('provider',), 'lifetime_ms', 15001),
                                  (('provider', 'maximum'), 'calls', 2), (('provider', 'maximum'), 'output_tokens', True),
                                  (('provider', 'maximum'), 'request_bytes', 0), (('provider', 'maximum'), 'wall_clock_seconds', 1)):
            row = copy.deepcopy(value)
            cursor = row
            for part in path:
                cursor = cursor[part]
            cursor[field] = item
            with self.subTest(path=path, field=field), self.assertRaises(store.Refused):
                wire.parse_offer(json.dumps(row).encode())
        duplicate = b'{"protocol":5,' + json.dumps(value).encode()[1:]
        with self.assertRaises(store.Refused):
            wire.parse_offer(duplicate)

    def test_foreign_owners_and_cross_family_calls_refuse(self):
        class Foreign:
            def close(self):
                raise AssertionError('foreign owner closed')
        with self.assertRaises(store.Refused):
            inputs.SystemBrokerInputs.from_task_startup(b'{}', Foreign(), deadline=time.monotonic()+1, cancel=threading.Event().is_set)
        with self.assertRaises(store.Refused):
            calls.SystemBrokerCall(Foreign(), 1)
        with self.assertRaises(TypeError):
            inputs.SystemBrokerInputs()
        with self.assertRaises(store.Refused):
            GuestBrokerCall(object(), 1)

    def test_actual_startup_task_input_slot_FIFO_staging_refusal_and_cleanup(self):
        for case in ('valid', 'context', 'duplicate-preparation', 'stopped', 'pending',
                     'scope', 'malformed', 'expired', 'renewed', 'cancelled', 'foreign-cancel',
                     'fixture', 'missing-task', 'constructor-cleanup', 'call-cleanup',
                     'explicit', 'cancel-after-read', 'stop-after-read', 'duplicate-call'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--case', case],
                                        cwd=ROOT, capture_output=True, timeout=15)
                self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
                observed = json.loads(result.stdout)
                self.assertEqual(observed['original_imports_consumed'], 4)
                print(result.stdout.decode().strip())


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--case':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
