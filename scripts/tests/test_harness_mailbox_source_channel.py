"""Actual source clock/preparation custody for harness_mailbox_source_channel.py."""
import array
import copy
from contextlib import closing, contextmanager
import json
import os
from pathlib import Path
import resource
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
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
import harness_data_control as control
import harness_mailbox_source_channel as channel
from harness_mailbox_source_startup import MailboxSourceStartup, MailboxSourceCleanupPending, BOOTSTRAP
import harness_mailbox_source_wire as wire
from harness_source_fixture_offer import parse_offer as legacy
import harness_private_store as store
from harness_native_file import open_readonly_at
from harness_startup_rights import _raise_cleanup
from test_harness_data_control import live


def offer():
    return {'protocol': 5, 'kind': 'prepare_mailbox_source',
            'provider_profile': 'target/private/provider.json', 'fixture_port': 12345,
            'lifetime_ms': 30000, 'call': {'protocol': 5, 'kind': 'guest_mailbox_call',
                'scope_id': 'physical_source', 'sequence': 8,
                'work': 'target/private/attempts/call-8', 'request_bytes': 2*1024*1024,
                'output_tokens': 2048, 'request_sha256': 'a'*64, 'input_sha256': 'b'*64}}


def system_offer():
    value = offer()
    del value['fixture_port']
    value['kind'] = 'prepare_mailbox_source_system'
    return value


def refused(action):
    try: action()
    except store.Refused: return
    raise AssertionError('source operation unexpectedly accepted')


def prepare_native_image_baseline():
    # The validated extension image stays held for the interpreter lifetime.
    # Load it and close the setup file before measuring mailbox ownership.
    with store.Directory.root(ROOT) as root, closing(open_readonly_at(root.fd, 'README.md')):
        pass


@contextmanager
def boot(*, header_bytes=None, keep_header_writer=False):
    prepare_native_image_baseline()
    saved = os.dup(0)
    sender, bootstrap = socket.socketpair()
    incoming, node_write = os.pipe()
    node_read, outgoing = os.pipe()
    header, header_write = os.pipe()
    originals = [incoming, node_write, node_read, outgoing, header]
    for fd in originals[:4]: os.set_blocking(fd, False)
    expected = (b'header = "Authorization: Bearer synthetic-source-only"\n'
                if header_bytes is None else header_bytes)
    if expected: os.write(header_write, expected)
    if keep_header_writer: originals.append(header_write)
    else: os.close(header_write)
    startup = None
    try:
        os.dup2(bootstrap.fileno(), 0, inheritable=True)
        before, mask = live(), signal.pthread_sigmask(signal.SIG_BLOCK, set())
        sender.sendmsg([BOOTSTRAP], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                     array.array('i', [incoming, outgoing, header]))])
        sender.shutdown(socket.SHUT_WR)
        startup = MailboxSourceStartup.from_stdio()
        yield startup, node_read, node_write, originals, expected
        assert startup._active is None
    finally:
        failures = []
        if startup is not None:
            try: startup.finish()
            except BaseException as error: failures.append(error)
            after = live()
            assert not {fd for fd in after if fd not in before}, 'import left after joined finish'
            assert all(after[fd][0] == before[fd][0] for fd in originals)
            assert signal.pthread_sigmask(signal.SIG_BLOCK, set()) == mask
        sender.close(); bootstrap.close()
        for fd in originals: os.close(fd)
        os.dup2(saved, 0); os.close(saved)
        _raise_cleanup(failures)


def clock(startup, node_read):
    startup.announce_clock()
    assert os.read(node_read, 4096) == channel.CLOCK_STARTED
    assert startup._clock_sent


def pending(startup, action, *, writing):
    native = channel.selectors.DefaultSelector
    entered, release, errors = threading.Event(), threading.Event(), []
    held = [*startup._control._fds, startup._header]
    class Paused(native):
        def select(self, timeout=None):
            entered.set()
            assert release.wait(3)
            return super().select(0)
    def invoke():
        try: action()
        except BaseException as error: errors.append(error)
    with patch.object(channel.selectors, 'DefaultSelector', Paused):
        worker = threading.Thread(target=invoke)
        worker.start()
        try:
            assert entered.wait(2)
            refused(action)  # A duplicate must leave the original I/O live.
            startup.check()
            assert startup._active is not None and not startup._stopped
            try: startup.finish()
            except MailboxSourceCleanupPending as deferred:
                assert deferred.owner is startup and not deferred.causes
            else: raise AssertionError('finish retired an active I/O borrow')
            assert os.fstat(held[0]) and os.fstat(held[2])
            if writing: assert os.fstat(held[1])  # Publisher selector still owns it.
            else: assert startup._control._fds[1] == -1
            assert not startup._finished
        finally:
            release.set(); worker.join(3)
    assert not worker.is_alive() and len(errors) == 1 and isinstance(errors[0], store.Refused), errors
    assert startup._failure is errors[0] and startup._active is None
    assert startup._control._fds[1] == -1
    assert os.fstat(held[0]) and os.fstat(held[2])
    startup.finish()


def run_system_case(case):
    with boot() as (startup, node_read, node_write, _originals, header):
        receive = startup.receive_system_preparation
        if case == 'system-before-clock':
            refused(receive)
            assert startup._preparation_attempted and startup.preparation_data is None
            refused(startup.receive_preparation)
        else:
            clock(startup, node_read)
            if case == 'system-refuses-fixture':
                frame = wire.preparation_frame(offer())
            else:
                value = system_offer()
                if case == 'system-delayed-cut':
                    value['lifetime_ms'] = 100
                    time.sleep(.12)
                frame = wire.system_preparation_frame(value)
            os.write(node_write, frame)
            if case in ('system-refuses-fixture', 'system-delayed-cut'):
                refused(receive)
                assert startup._failure is not None and startup.preparation_data is None
                refused(startup.receive_preparation)
                if case == 'system-delayed-cut':
                    assert startup.deadline == startup.startup_started+.1
            elif case == 'system-refused-by-fixture':
                refused(startup.receive_preparation)
                assert startup._failure is not None and startup.preparation_data is None
                refused(receive)
            else:
                data = receive()
                assert data == wire.parse_system_preparation(frame[4:])
                assert startup.preparation_data is data
                assert startup.deadline == startup.startup_started+value['lifetime_ms']/1000
                refused(receive)
                refused(startup.receive_preparation)
                startup.check_preparation()
                if case == 'system-refuses-fixture-credential':
                    with unittest.TestCase().assertRaisesRegex(
                            store.Refused, r'^fixture mailbox source preparation required$'):
                        startup.prepare_credential(None, profile=None, work=None, body=None,
                                                   certificate=None, request=None)
                    assert startup._credential_attempted and startup._credential_state is None
                    assert startup.preparation_data is data
        assert os.read(startup._header, 1024) == header
        assert os.read(startup._header, 1) == b''
    return {'case': case, 'io_returned': startup._active is None,
            'header_consumed_by_preparation': False, 'no_node_grant': True}


def run_case(case):
    resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    if case.startswith('system-'):
        return run_system_case(case)
    with boot() as (startup, node_read, node_write, originals, header):
        if case == 'pending-clock':
            while True:
                try: startup._control.send(b'x'*4096)
                except BlockingIOError: break
            pending(startup, startup.announce_clock, writing=True)
            assert not startup._clock_sent
        elif case == 'before-clock':
            refused(startup.receive_preparation)
            assert startup._preparation_attempted and startup.preparation_data is None
            refused(startup.receive_preparation)
        else:
            native_send, native_recv = control.FixedDataControl.send, control.FixedDataControl.recv
            def send(actual, data): return native_send(actual, data[:3])
            def recv(actual, count): return native_recv(actual, min(count, 3))
            with patch.object(control.FixedDataControl, 'send', send if case == 'fragmented' else native_send), \
                    patch.object(control.FixedDataControl, 'recv', recv if case == 'fragmented' else native_recv):
                clock(startup, node_read)
                refused(startup.announce_clock)
                startup.check()
                if case == 'pending-read':
                    pending(startup, startup.receive_preparation, writing=False)
                else:
                    value = offer()
                    if case == 'delayed-cut': value['lifetime_ms'] = 100; time.sleep(.12)
                    elif case == 'short-live': value['lifetime_ms'] = 300
                    frame = wire.preparation_frame(value)
                    if case == 'zero': frame = b'\0'*4
                    elif case == 'oversize': frame = (wire.MAX_FRAME_BYTES+1).to_bytes(4, 'big')
                    elif case == 'partial-prefix': frame = frame[:2]
                    elif case == 'partial-payload': frame = frame[:-3]
                    elif case == 'foreign-family':
                        frame = b'{}'; frame = len(frame).to_bytes(4, 'big')+frame
                    if case != 'timeout': os.write(node_write, frame)
                    if case in ('partial-prefix', 'partial-payload'):
                        os.close(node_write); originals.remove(node_write)
                    began = time.monotonic()
                    if case in ('zero', 'oversize', 'partial-prefix', 'partial-payload',
                                'foreign-family', 'delayed-cut', 'timeout'):
                        refused(startup.receive_preparation)
                        assert startup._preparation_attempted and startup.preparation_data is None
                        refused(startup.receive_preparation)
                        assert startup._failure is not None and startup._stopped
                        if case == 'timeout': assert time.monotonic()-began >= 4
                        if case == 'delayed-cut': assert startup.deadline == startup.startup_started+.1
                    else:
                        data = startup.receive_preparation()
                        assert data == wire.parse_preparation(frame[4:])
                        assert startup.preparation_data is data
                        assert startup.deadline == startup.startup_started+value['lifetime_ms']/1000
                        startup.check_preparation()
                        refused(startup.receive_preparation)
                        startup.check_preparation()  # Duplicate did not cancel first.
                        assert os.read(startup._header, 1024) == header  # No material read by preparation.
                        assert os.read(startup._header, 1) == b''
                        if case == 'short-live':
                            time.sleep(max(0, startup.deadline-time.monotonic())+.02)
                            refused(startup.check_preparation)
                            assert startup.preparation_data is data
                        startup.close()
                        refused(startup.check_preparation)
                        assert startup.preparation_data is data
        return {'case': case, 'io_returned': startup._active is None,
                'header_consumed_by_preparation': False, 'no_node_grant': True}


class MailboxSourceChannelControls(unittest.TestCase):
    def test_closed_source_data_full_mailbox_bounds_and_legacy_refusal(self):
        value = offer(); frame = wire.preparation_frame(value)
        data = wire.parse_preparation(frame[4:])
        self.assertEqual(wire.parse_selected_preparation(frame[4:]), data)
        self.assertEqual(data.call.request_bytes, 2*1024*1024)
        self.assertEqual((data.call.sequence, data.call.input_sha256), (8, 'b'*64))
        self.assertEqual(data.provider_profile, value['provider_profile'])
        self.assertEqual(copy.copy(data), data)
        self.assertNotIn('physical_source', repr(data))
        with self.assertRaises(AttributeError): data.lifetime_ms = 1
        with self.assertRaises(store.Refused): legacy(frame[4:])

    def test_closed_system_source_preparation_keeps_original_call_and_cuts(self):
        fixture = offer()
        system = system_offer()
        frame = wire.system_preparation_frame(system)
        payload = frame[4:]
        self.assertEqual(int.from_bytes(frame[:4], 'big'), len(payload))
        data = wire.parse_system_preparation(payload)
        self.assertEqual(wire.parse_selected_preparation(payload), data)
        fixture_data = wire.parse_preparation(wire.preparation_frame(fixture)[4:])
        self.assertEqual(data.call, fixture_data.call)
        self.assertEqual(data.provider_profile, fixture_data.provider_profile)
        self.assertEqual(data.lifetime_ms, 30000)
        self.assertFalse(hasattr(data, 'fixture_port'))
        self.assertNotIn('physical_source', repr(data))
        with self.assertRaises(AttributeError):
            data.lifetime_ms = 1
        padded = payload + b' ' * (4096 - len(payload))
        self.assertEqual(wire.parse_system_preparation(padded), data)

        with self.assertRaises(store.Refused):
            wire.parse_preparation(payload)
        with self.assertRaises(store.Refused):
            wire.parse_system_preparation(wire.preparation_frame(fixture)[4:])
        with self.assertRaises(store.Refused):
            legacy(payload)
        for field in system:
            missing = {name: value for name, value in system.items() if name != field}
            with self.subTest(missing=field), self.assertRaises(store.Refused):
                wire.system_preparation_frame(missing)
        for field, invalid in (
            ('protocol', True),
            ('kind', 'prepare_mailbox_source'),
            ('fixture_port', 12345),
            ('certificate', 'target/private/ca.pem'),
            ('lifetime_ms', 0),
            ('lifetime_ms', 30001),
            ('provider_profile', 'target/private/attempts/call-8/provider.json'),
            ('call', {**system['call'], 'request_bytes': 2*1024*1024+1}),
        ):
            with self.subTest(field=field), self.assertRaises(store.Refused):
                wire.system_preparation_frame({**system, field: invalid})
        duplicate = payload[:-1] + b',"lifetime_ms":1}'
        for invalid in (padded + b' ', duplicate):
            with self.assertRaises(store.Refused):
                wire.parse_system_preparation(invalid)
            with self.assertRaises(store.Refused):
                wire.parse_selected_preparation(invalid)
        for invalid in ({**system, 'fixture_port': 12345}, {**system, 'kind': 'unknown'},
                        {**fixture, 'kind': 'prepare_mailbox_source_system'}):
            with self.assertRaises(store.Refused):
                wire.parse_selected_preparation(json.dumps(invalid).encode())

    def test_closed_source_data_strict_schema_bounds_paths_and_nested_call(self):
        bad = [('protocol', True), ('protocol', 2), ('kind', 'prepare_source_fixture'),
               ('provider_profile', '/outside'), ('provider_profile', '../other'),
               ('provider_profile', 'target/private/attempts/call-8'),
               ('provider_profile', 'target/private/attempts/call-8/provider.json'),
               ('fixture_port', True), ('fixture_port', 0), ('fixture_port', 65536),
               ('lifetime_ms', True), ('lifetime_ms', 0), ('lifetime_ms', 30001),
               ('call', None), ('extra', 1)]
        for field, invalid in bad:
            value = offer(); value[field] = invalid
            with self.subTest(field=field), self.assertRaises(store.Refused):
                wire.preparation_frame(value)
        for field in wire.FIELDS:
            value = offer(); del value[field]
            with self.subTest(missing=field), self.assertRaises(store.Refused):
                wire.parse_preparation(json.dumps(value).encode())
        for field, invalid in (('sequence', 9), ('request_bytes', 2*1024*1024+1),
                               ('input_sha256', 'A'*64), ('protocol', 2), ('fd', 7)):
            value = offer(); value['call'][field] = invalid
            with self.subTest(nested=field), self.assertRaises(store.Refused):
                wire.preparation_frame(value)
        valid = wire.preparation_frame(offer())[4:]
        for payload in (b'', b' '*4097, b'\xff', b'{', valid[:-1]+b',"protocol":5}',
                        b'{"protocol":NaN}', b'['*1500+b']'*1500):
            with self.subTest(size=len(payload)), self.assertRaises(store.Refused):
                wire.parse_preparation(payload)

    def test_actual_clock_preparation_once_cut_and_pending_native_borrows(self):
        for case in ('valid', 'fragmented', 'before-clock', 'pending-clock', 'pending-read',
                     'zero', 'oversize', 'partial-prefix', 'partial-payload', 'foreign-family',
                     'delayed-cut', 'short-live', 'timeout', 'system-valid',
                     'system-before-clock', 'system-delayed-cut', 'system-refuses-fixture',
                     'system-refused-by-fixture', 'system-refuses-fixture-credential'):
            with self.subTest(case=case), \
                    tempfile.TemporaryDirectory(prefix='mailbox-source-io-cache-', dir=ROOT/'target') as cache:
                result = subprocess.run([sys.executable, '-X', 'pycache_prefix='+cache,
                    '-I', '-B', '-S', __file__, '--child', case], cwd=ROOT,
                    capture_output=True, timeout=12)
                self.assertEqual(result.returncode, 0, (case, result.stdout, result.stderr))
                value = json.loads(result.stdout)
                print(json.dumps(value, sort_keys=True))
                self.assertTrue(value['io_returned'])


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
