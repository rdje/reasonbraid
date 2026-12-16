"""Actual original mailbox preparation I/O, files and retained pipe borrows."""
import json
import hashlib
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import harness_mailbox_startup_channel as channel
import harness_mailbox_input_wire as wire
from harness_mailbox_execute_wire import execution_frame
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup, MailboxStartupCleanupPending
import harness_private_store as store
from test_harness_mailbox_input import sample, encode
from test_harness_mailbox_source_channel import prepare_native_image_baseline
from test_harness_mailbox_startup import frame, run_case
from test_harness_mailbox_startup_wire import preparation
from test_harness_mailbox_work import controlled
from test_harness_serial_broker_worker import roles, exact
from test_harness_serial_startup import live


def refused(action):
    try:
        action()
    except store.Refused:
        return
    raise AssertionError('original mailbox preparation I/O unexpectedly accepted')


def imported(startup):
    return [*startup._control._fds, startup._root._slots[0].bridge.fileno(),
            startup._root._slots[0].reply_reader._fd]


def pending_io(startup, action, *, before_finish=lambda: None):
    native = channel.selectors.DefaultSelector
    entered, release = threading.Event(), threading.Event()
    errors = []
    held = {fd: os.fstat(fd).st_ino for fd in imported(startup)}
    class ObservedSelector(native):
        def select(self, _timeout=None):
            entered.set()
            assert release.wait(3), 'controlled selector boundary release missing'
            return super().select(0)
    def invoke():
        try:
            action()
        except BaseException as error:
            errors.append(error)
    with patch.object(channel.selectors, 'DefaultSelector', ObservedSelector):
        consumer = threading.Thread(target=invoke)
        consumer.start()
        try:
            assert entered.wait(2)
            before_finish()
            try:
                startup.finish()
            except MailboxStartupCleanupPending as pending:
                assert pending.owner is startup
            else:
                raise AssertionError('active preparation I/O released original imports')
            assert all(os.fstat(fd).st_ino == stamp for fd, stamp in held.items())
        finally:
            release.set()
            consumer.join(3)
    assert not consumer.is_alive() and len(errors) == 1 and isinstance(errors[0], store.Refused), errors
    assert not startup._publishing and not startup._receiving


def clock_pending():
    saved = os.dup(0)
    try:
        with roles() as (bootstrap, _incoming, _outgoing, _producer, _reply, publish):
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            publish()
            baseline = live()
            startup = MailboxStartup.from_stdio()
            try:
                while True:
                    try:
                        startup._control.send(b'x' * 4096)
                    except BlockingIOError:
                        break
                pending_io(startup, startup.announce_clock)
                assert startup._clock_attempted and not startup._clock_sent
                assert startup._sources is None and not startup._attempted
                startup.finish()
                assert live() == baseline
            finally:
                startup.finish()
        return {'case': 'clock-pending', 'joined': True, 'leftovers': 0}
    finally:
        os.dup2(saved, 0)
        os.close(saved)


def after_input_without_clock():
    def inspect(startup, _work):
        refused(startup.announce_clock)
        refused(startup.announce_readiness)
        refused(startup.receive_execution)
        refused(startup.wait_preparation_end)
        assert startup.execution_data is None
        assert not startup._clock_sent and not startup._ready_sent
        assert not startup._publishing and not startup._receiving
        assert startup._sources is None
        return {'phases_refused': True}
    result = run_case('full', inspect)
    return {'case': 'phase', 'joined': True, 'leftovers': result['leftovers']}


def concurrent_execution(startup, publication_release):
    native = channel.selectors.DefaultSelector
    entered = threading.Event()
    values, errors = [], []
    class ObservedSelector(native):
        def select(self, timeout=None):
            entered.set()
            return super().select(timeout)
    def receive():
        try:
            values.append(startup.receive_execution())
        except BaseException as error:
            errors.append(error)
    with patch.object(channel.selectors, 'DefaultSelector', ObservedSelector):
        consumer = threading.Thread(target=receive)
        consumer.start()
        try:
            assert entered.wait(2)
            refused(startup.receive_execution)
            refused(startup.wait_preparation_end)
            assert not startup.is_set() and consumer.is_alive()
        finally:
            publication_release.set()
            consumer.join(4)
    assert not consumer.is_alive() and not errors and len(values) == 1, errors
    return values[0]


def flow(case):
    prepare_native_image_baseline()
    saved = os.dup(0)
    startup = source = controller = None
    stop, errors, notices = threading.Event(), [], []
    publication_release = threading.Event()
    try:
        with roles() as (bootstrap, node_write, node_read, _producer, _reply, publish), \
                tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-channel-control-') as temporary:
            parent = Path(temporary)
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            publish()
            baseline = live()
            startup = MailboxStartup.from_stdio()
            original_cut = startup.deadline
            parent_write_fd = node_write.fileno()
            settings = preparation()
            relative = parent.relative_to(ROOT).as_posix()
            for key, name in (('runtime_profile', 'runtime.json'), ('provider_profile', 'provider.json'),
                              ('artifacts', 'artifacts'), ('certificate', 'certificate.pem')):
                settings[key] = relative + '/' + name
            data = encode(sample()) + b' ' * 10
            assert len(data) == 413136
            raw = frame(settings) + b''.join(wire.input_frames(settings['scope_id'], data))
            def parent_io():
                try:
                    cut = time.monotonic() + 5
                    notices.append(exact(node_read, len(channel.CLOCK_STARTED), cut))
                    remaining = memoryview(raw)
                    while remaining and not stop.is_set():
                        if not select.select([], [node_write], [], .05)[1]:
                            continue
                        try:
                            count = os.write(node_write.fileno(), remaining)
                        except BlockingIOError:
                            continue
                        remaining = remaining[count:]
                    if case == 'incomplete':
                        while not stop.wait(.01): pass
                        assert node_read.read(1) == b'', 'unprepared Ready escaped'
                        return
                    size = int.from_bytes(exact(node_read, 4, cut), 'big')
                    assert 1 <= size <= 4096
                    notices.append(json.loads(exact(node_read, size, cut)))
                    if case == 'extra':
                        assert node_write.write(b'x') == 1
                    elif case in ('cut', 'pending-read', 'execute-cut', 'execute-pending'):
                        assert stop.wait(4), 'original preparation wait did not finish'
                    elif case.startswith('execute-') and case != 'execute-eof':
                        if case == 'execute-concurrent':
                            assert publication_release.wait(3)
                        value = {'protocol': 5, 'kind': 'guest_mailbox_execute',
                                 'scope_id': settings['scope_id'],
                                 'input_sha256': hashlib.sha256(data).hexdigest()}
                        if case == 'execute-foreign-scope':
                            value['scope_id'] += '_foreign'
                        elif case == 'execute-foreign-digest':
                            value['input_sha256'] = hashlib.sha256(data[:-10]).hexdigest()
                        payload = execution_frame(value)
                        if case == 'execute-zero':
                            payload = b'\0' * 4
                        elif case == 'execute-oversized':
                            payload = (wire.MAX_FRAME_BYTES + 1).to_bytes(4, 'big')
                        elif case == 'execute-truncated':
                            payload = payload[:-1]
                        offset = 0
                        while offset < len(payload):
                            assert select.select([], [node_write], [], 1)[1]
                            try:
                                offset += os.write(node_write.fileno(), payload[offset:offset+3])
                            except BlockingIOError:
                                continue

                except BaseException as error:
                    errors.append(error)
                finally:
                    node_write.close()
            with controlled(startup, parent, 'original'):
                controller = threading.Thread(target=parent_io)
                controller.start()
                startup.announce_clock()
                refused(startup.announce_clock)  # Cannot cancel/reset the first claim.
                assert startup.deadline == original_cut
                startup.receive_input()
                assert startup.input == data
                assert startup.deadline == startup.startup_started + settings['startup_lifetime_ms'] / 1000
                if case == 'incomplete':
                    refused(startup.announce_readiness)
                    assert not startup._ready_sent and startup._sources is None
                else:
                    source = MailboxProfileSources.from_startup(startup).prepare_work()
                    startup.announce_readiness()
                    refused(startup.announce_readiness)
                    assert startup._ready_sent
                    if case in ('pending-read', 'execute-pending'):
                        action = startup.receive_execution if case == 'execute-pending' else startup.wait_preparation_end
                        pending_io(startup, action, before_finish=source.close)
                        assert source._state.finished
                    elif case.startswith('execute-'):
                        original_cut = startup.deadline
                        self_argument_refused = False
                        try:
                            startup.receive_execution(b'caller bytes')
                        except TypeError:
                            self_argument_refused = True
                        assert self_argument_refused and not startup._wait_attempted
                        if case == 'execute-concurrent':
                            result = concurrent_execution(startup, publication_release)
                        elif case == 'execute-cut':
                            with patch.object(channel.time, 'monotonic', return_value=original_cut + 1):
                                refused(startup.receive_execution)
                            result = None
                        elif case == 'execute-source-changed':
                            # Publish the fixture frame before testing file revalidation.
                            controller.join(3)
                            assert not controller.is_alive() and not errors, errors
                            path = parent / 'provider.json'
                            path.write_bytes(path.read_bytes() + b'\n')
                            refused(startup.receive_execution)
                            result = None
                        elif case == 'execute-valid':
                            native_recv = type(startup._control).recv
                            received = []
                            def fragmented(control, count):
                                chunk = native_recv(control, min(count, 3))
                                if chunk:
                                    received.append(len(chunk))
                                return chunk
                            with patch.object(type(startup._control), 'recv', fragmented):
                                result = startup.receive_execution()
                            assert len(received) > 2 and all(0 < size <= 3 for size in received)
                        elif case == 'execute-eof':
                            result = startup.receive_execution()
                        else:
                            refused(startup.receive_execution)
                            result = None
                        assert startup.deadline == original_cut
                        if case in ('execute-valid', 'execute-concurrent'):
                            assert result is startup.execution_data
                            assert result.scope_id == settings['scope_id']
                            assert result.input_sha256 == hashlib.sha256(data).hexdigest()
                            assert not startup.is_set()
                        else:
                            assert startup.execution_data is None and result is None
                        refused(startup.receive_execution)
                        refused(startup.wait_preparation_end)
                        if case in ('execute-valid', 'execute-concurrent', 'execute-eof'):
                            assert not startup.is_set(), 'duplicate read canceled original startup'
                    elif case == 'cut':
                        with patch.object(channel.time, 'monotonic', return_value=startup.deadline + 1):
                            refused(startup.wait_preparation_end)
                    elif case == 'extra':
                        refused(startup.wait_preparation_end)
                    else:
                        assert startup.wait_preparation_end() == 'parent_closed'
                    refused(startup.wait_preparation_end)
                    assert startup._root._claimed == [False]  # No Call/source slot.
                    assert not source._state.vm._used
                    source.close()
                startup.finish()
                if case in ('execute-valid', 'execute-concurrent'):
                    assert startup.execution_data is result  # Retained DATA after cleanup.
                stop.set()
                controller.join(3)
                assert not controller.is_alive() and not errors, errors
                assert notices[0] == b'RB-MAILBOX-CLOCK-1\n'
                expected = [] if case == 'incomplete' else [
                    {'protocol': 5, 'kind': 'guest_mailbox_ready', 'scope_id': settings['scope_id']}]
                assert notices[1:] == expected
                assert node_write.closed  # Exactly the parent's intentional EOF owner.
                baseline.pop(parent_write_fd)
                after = live()
                assert after == baseline, {
                    'expected_parent_write_fd': parent_write_fd,
                    'gained': {fd: pin for fd, pin in after.items() if fd not in baseline},
                    'lost': {fd: pin for fd, pin in baseline.items() if fd not in after},
                    'changed': {fd: (pin, after[fd]) for fd, pin in baseline.items()
                                if fd in after and after[fd] != pin}}
            return {'case': case, 'joined': True, 'leftovers': 0,
                    'bytes': len(data), 'ready': case != 'incomplete', 'calls_claimed': 0}
    finally:
        stop.set()
        if controller is not None: controller.join(5)
        if source is not None: source.close()
        if startup is not None: startup.finish()
        os.dup2(saved, 0)
        os.close(saved)


class MailboxStartupChannelControls(unittest.TestCase):
    def child(self, case):
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--child', case],
                                cwd=ROOT, capture_output=True, timeout=15)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        self.assertEqual(result.stderr, b'')
        record = json.loads(result.stdout)
        self.assertTrue(record['joined'])
        self.assertEqual(record['leftovers'], 0)
        print(result.stdout.decode().strip())

    def test_original_clock_complete_ready_parent_eof_and_duplicates(self):
        self.child('valid')

    def test_unprepared_phase_extra_data_and_first_cut_refuse(self):
        for case in ('phase', 'incomplete', 'extra', 'cut'):
            with self.subTest(case=case): self.child(case)

    def test_original_execution_receive_matches_complete_raw_input_and_shared_once_claim(self):
        for case in ('execute-valid', 'execute-eof', 'execute-concurrent'):
            with self.subTest(case=case): self.child(case)

    def test_execution_foreign_raw_digest_scope_bounds_and_partial_eof_refuse(self):
        for case in ('execute-foreign-scope', 'execute-foreign-digest', 'execute-zero',
                     'execute-oversized', 'execute-truncated', 'execute-cut', 'execute-source-changed'):
            with self.subTest(case=case): self.child(case)

    def test_active_publish_and_read_keep_imports_until_actual_return(self):
        for case in ('clock-pending', 'pending-read', 'execute-pending'):
            with self.subTest(case=case): self.child(case)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        case = sys.argv[2]
        result = clock_pending() if case == 'clock-pending' else after_input_without_clock() if case == 'phase' else flow(case)
        print(json.dumps(result, sort_keys=True))
    else:
        unittest.main()
