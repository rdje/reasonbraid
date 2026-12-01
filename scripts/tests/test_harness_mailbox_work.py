"""Original mailbox startup and real preparation files; small controlled pins."""
from contextlib import contextmanager
import errno
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
from types import MappingProxyType, SimpleNamespace
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import harness_mailbox_images as images
import harness_mailbox_sources as sources
import harness_mailbox_vm as vm
import harness_mailbox_work as work_module
import harness_private_store as store
import harness_provider_fixture as fixture
import harness_runtime_profile as runtime
from harness_mailbox_startup import MailboxStartupCleanupPending
from test_harness_mailbox_sources import settings, private
from test_harness_mailbox_startup import run_case
from test_harness_serial_startup import live


@contextmanager
def controlled(startup, parent, case):
    pins = settings(startup, parent, 'system' if case == 'system' else 'original')
    artifact = parent / 'artifacts'
    artifact.mkdir(mode=0o700)
    bodies = {'kernel': b'controlled kernel', 'initramfs.gz': b'controlled mailbox archive',
              'drivers.squashfs': b'controlled drivers'}
    boot_pins = MappingProxyType({name: (len(data), hashlib.sha256(data).hexdigest())
                                 for name, data in bodies.items()})
    receipt = {'work': artifact.relative_to(ROOT).as_posix(),
               'program_variant': images.program.MAILBOX_INPUT_DIAGNOSTIC,
               'encoding': {'gzip': {'encoded_bytes_known_written': boot_pins['initramfs.gz'][0],
                                    'encoded_sha256_complete_chunks': boot_pins['initramfs.gz'][1]}}}
    for name, data in bodies.items():
        private(artifact / name, data)
    private(artifact / images.QUALIFICATION_NAME, json.dumps(receipt).encode())
    if case == 'overlap':
        (artifact / 'attempts').mkdir(mode=0o700)
        profile = json.loads((parent / 'runtime.json').read_bytes())
        profile['attempts'] = artifact.relative_to(ROOT).as_posix() + '/attempts'
        private(parent / 'runtime.json', json.dumps(profile).encode())
    executable = parent / 'controlled-qemu'
    private(executable, b'controlled readonly installed executable')

    class Runtime:
        def __init__(self, name):
            assert name == 'qemu-system-aarch64'
            self.path = executable
            self.fd = os.open(executable, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC)
            self.stamp = runtime.metadata_stamp(os.fstat(self.fd))
        def check(self):
            if (runtime.metadata_stamp(os.fstat(self.fd)) != self.stamp
                    or runtime.metadata_stamp(executable.stat()) != self.stamp):
                raise store.Refused('controlled runtime changed')
        def query(self, *_args, **_kwargs):
            raise AssertionError('file preparation started a runtime query')
        def close(self):
            fd, self.fd = self.fd, -1
            if fd >= 0:
                os.close(fd)
        def __enter__(self): return self
        def __exit__(self, *_): self.close()

    with patch.object(runtime, 'supported_host', return_value=True), \
            patch.object(runtime, 'ASSETS', pins), \
            patch.object(images, 'BOOT_PINS', boot_pins), \
            patch.object(images.artifacts, 'qualifies', return_value=True), \
            patch.object(vm, 'Executable', Runtime), \
            patch.object(vm.vm.composite, 'DISK_BYTES', 8192), \
            patch.object(vm.vm, 'DISK_SHA256', hashlib.sha256(b'\0' * 8192).hexdigest()), \
            patch.object(subprocess, 'Popen', side_effect=AssertionError('preparation started a child')):
        yield


def run_work(case):
    expected_causes = []
    def cleanup(startup):
        try:
            startup.finish()
        except MailboxStartupCleanupPending as pending:
            assert expected_causes and pending.causes == tuple(expected_causes)
            assert startup._finished and startup._sources.finished
        else:
            assert not expected_causes, 'startup forgot original file cleanup failure'

    def inspect(startup, parent):
        baseline = live()
        with controlled(startup, parent, case):
            source = sources.MailboxProfileSources.from_startup(startup)
            state = source._state
            def close_sources():
                try:
                    source.close()
                except BaseException as error:
                    assert expected_causes and error is expected_causes[0]
                else:
                    assert not expected_causes, 'source forgot original cleanup failure'
            try:
                if case in ('overlap', 'collisions', 'partial'):
                    error = OSError('controlled original executable-open failure')
                    if case == 'collisions':
                        fixed = SimpleNamespace(hex='a' * 32)
                        collision = parent / 'runtime-attempts' / ('mailbox-' + fixed.hex)
                        collision.mkdir(mode=0o700)
                        private(collision / 'canary', b'original collision')
                        original = collision.stat()
                        manager = patch.object(work_module.uuid, 'uuid4', return_value=fixed)
                    elif case == 'partial':
                        manager = patch.object(vm, 'Executable', side_effect=error)
                    else:
                        manager = patch.object(work_module.uuid, 'uuid4', side_effect=AssertionError('overlap created work'))
                    with manager:
                        try:
                            source.prepare_work()
                        except (store.Refused, OSError) as actual:
                            if case == 'partial':
                                assert actual is error
                        else:
                            raise AssertionError('invalid original preparation accepted')
                    assert state.finished and state.closed and source.private_causes
                    assert startup.retained_profile_sources().is_same_sources(source)
                    if case == 'collisions':
                        assert collision.stat().st_ino == original.st_ino
                        assert collision.stat().st_mode == original.st_mode
                        assert (collision / 'canary').read_bytes() == b'original collision'
                        assert list((parent / 'runtime-attempts').iterdir()) == [collision]
                    if case == 'partial':
                        assert state.work is not None and state.vm is None
                        assert (ROOT / source.work_relative / 'vm-disk.raw').stat().st_size == 8192
                    assert live() == baseline
                    return {'refused': True, 'files_closed': True}

                if case == 'collision':
                    collision = parent / 'runtime-attempts' / ('mailbox-' + 'a' * 32)
                    collision.mkdir(mode=0o700)
                    private(collision / 'canary', b'keep collision')
                    with patch.object(work_module.uuid, 'uuid4', side_effect=[
                            SimpleNamespace(hex='a' * 32), SimpleNamespace(hex='b' * 32)]):
                        assert source.prepare_work() is source
                    assert (collision / 'canary').read_bytes() == b'keep collision'
                    assert source.work_relative.endswith('mailbox-' + 'b' * 32)
                else:
                    assert source.prepare_work() is source
                source.check_preparation()
                held = {fd: stamp for fd, stamp in live().items() if fd not in baseline}
                assert len(held) == 40
                assert state.vm.input.data == startup.input and len(startup.input) == 413136
                assert state.vm.deadline == state.boot.deadline == startup.deadline == source.deadline
                assert state.vm.work is state.work and state.vm.boot_sources is state.boot
                assert state.work.read_file('mailbox-input.json', maximum=413136) == startup.input
                marker = json.loads(state.work.read_file('owner.json'))
                assert marker['scope_id'] == startup.offer.scope_id
                assert marker['input_sha256'] == hashlib.sha256(startup.input).hexdigest()
                assert os.pread(state.vm._disk_read_fd, 8193, 0) == b'\0' * 8192
                arguments = source.prepared_arguments()
                assert str(startup.offer.host_control_port) in ' '.join(arguments)
                assert not state.vm._used and state.vm.result is None
                assert not (parent / 'credentials/unopened.key').exists()
                assert not list((parent / 'provider-attempts').iterdir())
                alias = startup.retained_profile_sources()
                assert alias.is_same_sources(source) and alias.work_relative == source.work_relative
                try:
                    alias.prepare_work()
                except store.Refused:
                    pass
                else:
                    raise AssertionError('original file preparation repeated')
                if case == 'name':
                    directory = ROOT / source.work_relative
                    (directory / 'mailbox-input.json').rename(directory / 'original-input')
                    private(directory / 'mailbox-input.json', startup.input)
                    try:
                        source.check_preparation()
                    except store.Refused:
                        pass
                    else:
                        raise AssertionError('equal-byte work input replacement accepted')
                elif case in ('cancel', 'cut'):
                    if case == 'cancel':
                        startup.close()
                        manager = patch.object(runtime.time, 'monotonic', wraps=runtime.time.monotonic)
                    else:
                        manager = patch.object(runtime.time, 'monotonic', return_value=startup.deadline + 1)
                    with manager:
                        source.check()  # Held metadata remains inspectable.
                        try:
                            source.prepared_arguments()
                        except store.Refused:
                            pass
                        else:
                            raise AssertionError('expired/canceled preparation renewed use')
                elif case == 'consumer':
                    pending_consumer(startup, source, held)
                elif case == 'same-thread':
                    import harness_mailbox_execution as execution
                    def body(owner, _port, **_kwargs):
                        assert owner is state.vm
                        try:
                            source.close()
                        except store.Refused as error:
                            expected_causes.append(error)
                        else:
                            raise AssertionError('same-thread active consumer released scopes')
                        assert not state.finished and not owner._closed
                        assert all(os.fstat(fd) for fd in held)
                        try:
                            startup.finish()
                        except MailboxStartupCleanupPending:
                            pass
                        else:
                            raise AssertionError('pending consumer released original pipes')
                    with patch.object(execution, '_execute_actual', side_effect=body):
                        state.vm.execute(startup.offer.host_control_port)
                    assert expected_causes and state.closed and not state.finished
                elif case == 'close-reuse':
                    error = OSError(errno.EIO, 'controlled original VM input close failure')
                    expected_causes.append(error)
                    target = state.vm.input._held.fd
                    native_close = os.close
                    close_file_owner = fixture._close_file_owner
                    calls = []
                    with tempfile.TemporaryFile(dir=parent) as canary:
                        identity = os.fstat(canary.fileno()).st_ino
                        def close(owner):
                            fd = owner.fileno()
                            calls.append(fd)
                            close_file_owner(owner)
                            if fd == target:
                                os.dup2(canary.fileno(), fd, inheritable=False)
                                raise error
                        with patch.object(fixture, '_close_file_owner', side_effect=close):
                            close_sources()
                            close_sources()
                        assert calls.count(target) == 1
                        assert os.fstat(target).st_ino == identity
                        assert source.private_causes == (error,)
                        native_close(target)  # Exactly the test-created replacement.
                close_sources()
                assert state.vm._closed and state.finished
                with patch.object(os, 'close', side_effect=AssertionError('native close retried')):
                    close_sources()
                assert live() == baseline
                return {'prepared_fds': len(held), 'files_closed': True,
                        'full_bytes': len(startup.input), 'consumer_joined': case == 'consumer'}
            finally:
                close_sources()
    return {'case': case, 'native': run_case('full', inspect, cleanup)}


def pending_consumer(startup, source, held):
    # Actual execute/close synchronization with a controlled body, no native VM.
    import harness_mailbox_execution as execution
    entered, release, closing = threading.Event(), threading.Event(), threading.Event()
    errors = []
    state = source._state
    def body(owner, _port, **_kwargs):
        assert owner is state.vm
        entered.set()
        assert release.wait(3), 'controlled consumer release missing'
    native_close = state.vm.close
    def close(owner):
        assert owner is state.vm
        closing.set()
        native_close()
    def execute():
        try:
            state.vm.execute(startup.offer.host_control_port)
        except BaseException as error:
            errors.append(error)
    def finish():
        try:
            source.close()
        except BaseException as error:
            errors.append(error)
    with patch.object(execution, '_execute_actual', side_effect=body), \
            patch.object(vm.MailboxVmPreparation, 'close', close):
        consumer = threading.Thread(target=execute)
        closer = threading.Thread(target=finish)
        consumer.start()
        try:
            assert entered.wait(2)
            closer.start()
            assert closing.wait(2)
            assert not state.finished and not state.vm._closed
            assert all(os.fstat(fd) for fd in held)
            try:
                startup.finish()
            except MailboxStartupCleanupPending:
                pass
            else:
                raise AssertionError('pending consumer released startup pipes')
        finally:
            release.set()
            consumer.join(3)
            if closer.ident is not None:
                closer.join(3)
        assert not consumer.is_alive() and not closer.is_alive() and not errors
    assert state.finished and state.vm._closed


class MailboxWorkControls(unittest.TestCase):
    def child(self, case):
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--child', case],
                                cwd=ROOT, capture_output=True, timeout=15)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        self.assertEqual(result.stderr, b'')
        record = json.loads(result.stdout)
        self.assertEqual(record['native']['leftovers'], 0)
        self.assertTrue(record['native']['sources']['files_closed'])
        print(result.stdout.decode().strip())

    def test_actual_full_files_and_exclusive_fresh_work(self):
        for case in ('original', 'collision'):
            with self.subTest(case=case): self.child(case)

    def test_overlap_collisions_and_partial_failure_close_original_scopes(self):
        for case in ('overlap', 'collisions', 'partial'):
            with self.subTest(case=case): self.child(case)

    def test_changed_name_cancel_and_first_cut_refuse_new_use(self):
        for case in ('name', 'cancel', 'cut'):
            with self.subTest(case=case): self.child(case)

    def test_actual_consumer_method_and_close_keep_outer_borrows_until_join(self):
        self.child('consumer')

    def test_same_thread_pending_and_original_close_failure_keep_scopes_and_causes(self):
        for case in ('same-thread', 'close-reuse'):
            with self.subTest(case=case): self.child(case)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_work(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
