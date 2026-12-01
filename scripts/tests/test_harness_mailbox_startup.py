"""Isolated native pipe/input/cleanup controls for harness_mailbox_startup.py."""
import array
import copy
import json
import os
from pathlib import Path
import pickle
import selectors
import signal
import socket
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
import harness_mailbox_startup as module
import harness_mailbox_input_wire as wire
import harness_private_store as store
from harness_serial_startup import BOOTSTRAP
from test_harness_mailbox_input import sample, encode
from test_harness_mailbox_source_channel import prepare_native_image_baseline
from test_harness_mailbox_startup_wire import preparation, system_preparation, encoded
from test_harness_serial_startup import live


def frame(value):
    payload = encoded(value)
    return len(payload).to_bytes(4, 'big') + payload


def run_case(case, inspect_sources=None, inspect_cleanup=None, *, system=False):
    prepare_native_image_baseline()
    saved = os.dup(0)
    sender, bootstrap = socket.socketpair()
    bridge, peer = socket.socketpair()
    bridge.setblocking(False)
    incoming, node_write = os.pipe()
    node_read, outgoing = os.pipe()
    reply, reply_write = os.pipe()
    originals = [incoming, node_write, node_read, outgoing, reply, reply_write]
    for fd in originals:
        os.set_blocking(fd, False)
    owner = writer = reader = None
    stop, writer_errors, reader_errors = threading.Event(), [], []
    before = None
    def finish():
        if inspect_cleanup is None:
            owner.finish()
        else:
            inspect_cleanup(owner)
    try:
        os.dup2(bootstrap.fileno(), 0, inheritable=True)
        before = live()
        rights = [incoming, outgoing, bridge.fileno(), reply]
        sender.sendmsg([BOOTSTRAP + b'\x01'],
                       [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', rights))])
        sender.shutdown(socket.SHUT_WR)
        mask = signal.pthread_sigmask(signal.SIG_BLOCK, set())
        owner = module.MailboxStartup.from_stdio()
        assert signal.pthread_sigmask(signal.SIG_BLOCK, set()) == mask
        adopted = live()
        imports = {fd: pin for fd, pin in adopted.items() if fd not in before}
        assert len(imports) == 4 and all(not os.get_inheritable(fd) for fd in imports)
        for operation in (module.MailboxStartup, module.MailboxStartup.from_stdio,
                          lambda: copy.copy(owner), lambda: pickle.dumps(owner)):
            try:
                operation()
            except (TypeError, store.Refused):
                pass
            else:
                raise AssertionError('recreated native mailbox input owner')
        try:
            owner._input = b'changed'
        except AttributeError:
            pass
        else:
            raise AssertionError('mailbox custody was mutable')
        origin = owner.startup_started
        source_result = None
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-startup-control-') as work:
            settings = system_preparation() if system else preparation()
            relative = Path(work).relative_to(ROOT).as_posix()
            for key, name in (('runtime_profile', 'runtime.json'), ('provider_profile', 'provider.json'),
                              ('artifacts', 'artifacts'), ('certificate', 'certificate.pem')):
                if key in settings:
                    settings[key] = relative + '/' + name
            value = sample()
            if case != 'full':
                value['command']['input']['body'] = 'small exact\r\n雪'
            data = encode(value) + (b' ' * 10 if case == 'full' else b'')
            if case == 'full':
                assert len(data) == wire.MAX_MAILBOX_BYTES == 413136
            records = wire.input_frames('foreign' if case == 'scope' else settings['scope_id'], data)
            if case == 'family':
                settings['protocol'] = 4
            if case == 'expired':
                settings['startup_lifetime_ms'] = settings['call_lifetime_ms'] = 1
                time.sleep(.02)  # Delay is before receipt; it cannot renew origin.
            raw = frame(settings) + b''.join(records)
            if case == 'prefix':
                raw = (wire.MAX_FRAME_BYTES + 1).to_bytes(4, 'big')
            elif case == 'eof':
                raw = frame(settings) + (100).to_bytes(4, 'big') + b'{}'

            def close_parent_write():
                if node_write in originals:
                    originals.remove(node_write)  # Claim only this known parent FD.
                    os.close(node_write)
                    before.pop(node_write, None)

            def write():
                try:
                    remaining = memoryview(raw)
                    with selectors.DefaultSelector() as selector:
                        selector.register(node_write, selectors.EVENT_WRITE)
                        while remaining and not stop.is_set():
                            if not selector.select(.05):
                                continue
                            try:
                                count = os.write(node_write, remaining)
                            except (BlockingIOError, InterruptedError):
                                continue
                            if count <= 0:
                                raise AssertionError('controlled parent write stopped')
                            remaining = remaining[count:]
                except BaseException as error:
                    writer_errors.append(error)

            if case == 'cancel':
                entered = threading.Event()
                native_read = module._read
                def read(*args):
                    entered.set()
                    return native_read(*args)
                def receive():
                    try:
                        owner.receive_input()
                    except BaseException as error:
                        reader_errors.append(error)
                with patch.object(module, '_read', side_effect=read):
                    reader = threading.Thread(target=receive)
                    reader.start()
                    assert entered.wait(2), 'actual input read must start'
                    try:
                        owner.finish()
                    except module.MailboxStartupCleanupPending as pending:
                        held = pending
                    else:
                        raise AssertionError('active read descriptors were closed')
                    assert all(os.fstat(fd) for fd in imports)
                    close_parent_write()  # Actual parent EOF ends the borrowed read.
                    reader.join(2)
                    assert not reader.is_alive() and len(reader_errors) == 1
                held.finish_cleanup()
                assert owner._input is None
            else:
                writer = threading.Thread(target=write)
                writer.start()
                if case == 'eof':
                    writer.join(2)
                    assert not writer.is_alive()
                    close_parent_write()
                received = True
                try:
                    owner.receive_input()
                except store.Refused:
                    received = False
                finally:
                    stop.set()
                    writer.join(2)
                assert not writer.is_alive() and not writer_errors
                if case == 'full':
                    assert received and owner.input == data
                    assert owner.offer.scope_id == settings['scope_id']
                    assert owner.deadline == origin + settings['startup_lifetime_ms'] / 1000
                    owner.check_preparation()
                    assert not owner._root._task_input_attempted and owner._root._task_input is None
                    if inspect_sources is not None:
                        source_result = inspect_sources(owner, Path(work))
                else:
                    assert not received and owner._input is None, case
                if case == 'expired':
                    assert owner.deadline == origin + .001
                    assert time.monotonic() >= owner.deadline
                try:
                    owner.receive_input()
                except store.Refused:
                    pass
                else:
                    raise AssertionError('used input receive restarted')
                assert all(os.fstat(fd) for fd in imports)
                finish()
            finish()
            if inspect_sources is None:
                assert not list(Path(work).iterdir()), 'input receipt opened a profile/key/work'
        after = live()
        assert not {fd: pin for fd, pin in after.items() if fd not in before}
        assert all(after.get(fd) == pin for fd, pin in before.items())
        return {'case': case, 'imported': len(imports), 'leftovers': 0,
                'received_bytes': len(owner.input) if case == 'full' else 0,
                'sources': source_result,
                'reader_joined': reader is None or not reader.is_alive(),
                'writer_joined': writer is None or not writer.is_alive()}
    finally:
        stop.set()
        if writer is not None:
            writer.join(2)
        if reader is not None and reader.is_alive():
            if node_write in originals:
                originals.remove(node_write)
                os.close(node_write)
            reader.join(2)
        if owner is not None:
            finish()
        sender.close()
        bootstrap.close()
        bridge.close()
        peer.close()
        for fd in originals:
            os.close(fd)
        os.dup2(saved, 0)
        os.close(saved)


class MailboxStartupControls(unittest.TestCase):
    def child(self, case):
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--child', case],
                                cwd=ROOT, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        self.assertEqual(result.stderr, b'')
        record = json.loads(result.stdout)
        self.assertEqual(record['leftovers'], 0)
        self.assertTrue(record['reader_joined'] and record['writer_joined'])
        print(result.stdout.decode().strip())
        return record

    def test_original_native_full_input_and_once_only_custody(self):
        self.assertEqual(self.child('full')['received_bytes'], 413136)

    def test_closed_family_scope_frame_and_parent_eof_refusals(self):
        for case in ('family', 'scope', 'prefix', 'eof'):
            with self.subTest(case=case):
                self.child(case)

    def test_delayed_frame_does_not_renew_original_startup_clock(self):
        self.child('expired')

    def test_pending_reader_holds_imports_until_actual_eof_and_join(self):
        self.child('cancel')


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
