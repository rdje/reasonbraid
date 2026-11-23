"""Real system source rights/files; no Node grant, key, runtime, provider or VM."""
import array
import copy
from contextlib import contextmanager, ExitStack
from dataclasses import replace
import errno
import hashlib
import json
import os
from pathlib import Path
import pickle
import socket
import stat
import sys
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_input_capsule as legacy
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_guest_call import GuestCallOffer
from harness_provider_credentials import ValidatedRequest
from harness_provider_fixture import HeldBytes
from harness_provider_profile import QualifiedProviderProfile
from harness_system_input_capsule import OpenedSystemInputCapsule, SystemInputReceiver
import harness_system_input_wire as wire
from test_harness_guest_input_capsule import pair, send, observe_rights, sources as legacy_sources
from test_harness_private_store import fixture
from test_harness_provider_credentials import frame as request_frame
from test_harness_provider_profile import profile_file


def live():
    result = {}
    for name in os.listdir('/dev/fd'):
        if not name.isdecimal():
            raise AssertionError('native descriptor inventory required')
        fd = int(name)
        try:
            value = os.fstat(fd)
            # Darwin socket access bits change with shutdown, including at the
            # peer. Keep full protection modes for actual file/directory leases.
            mode = stat.S_IFMT(value.st_mode) if stat.S_ISSOCK(value.st_mode) else value.st_mode
            result[fd] = (value.st_dev, value.st_ino, mode, os.get_inheritable(fd))
        except OSError as error:
            if error.errno != errno.EBADF:
                raise
    return result


@contextmanager
def sources():
    with fixture() as (path, anchor), ExitStack() as stack:
        work = stack.enter_context(anchor.walk('work', create=True, private=True))
        profile = stack.enter_context(anchor.walk('profile', create=True, private=True))
        credentials = stack.enter_context(anchor.walk('credentials', create=True, private=True))
        attempts = stack.enter_context(anchor.walk('attempts', create=True, private=True))
        root = stack.enter_context(store.Directory.root())
        files = []
        for directory, name, body in ((work, 'request', b'canonical system input'),
                                      (profile, 'provider', b'protected operator intent')):
            directory.create_file(name, body)
            fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=directory.fd)
            stack.callback(os.close, fd)
            files.append(fd)
        fds = (work.fd, *files, profile.fd, credentials.fd, attempts.fd, root.fd)
        pins = tuple(wire.source_pin(fd, role, root.device) for role, fd in enumerate(fds))
        yield path, fds, pins


def value(pins):
    return {'protocol': 1, 'kind': 'system_input_capsule', 'scope_id': 'system_scope',
            'sequence': 1, 'pins': [list(pin) for pin in pins]}


def encoded(row):
    data = json.dumps(row, separators=(',', ':')).encode('ascii')
    return len(data).to_bytes(4, 'big') + data


@contextmanager
def protected_inputs():
    with fixture() as (_, outer), ExitStack() as stack:
        anchor = stack.enter_context(outer.walk('producer', create=True, private=True))
        relative, settings = profile_file(anchor)
        settings['endpoint'] = 'https://api.example.com/v1/responses'
        os.unlink('provider.json', dir_fd=anchor.fd)
        anchor.create_file('provider.json', json.dumps(settings).encode())
        profile = stack.enter_context(QualifiedProviderProfile(relative))
        work = stack.enter_context(profile.attempts.walk('system-call', create=True, private=True))
        request = ValidatedRequest(profile, request_frame(profile))
        work.create_file('request.json', request.encoded)
        body = stack.enter_context(HeldBytes(work, 'request.json', request.encoded, maximum=store.MAX_BYTES))
        fds = (work.fd, body.fd, profile.fd, profile.directory.fd,
               profile.credential_directory.fd, profile.attempts.fd, profile.root.fd)
        pins = tuple(wire.source_pin(fd, role, profile.root.device) for role, fd in enumerate(fds))
        bridge, channel = stack.enter_context(pair())
        receiver = SystemInputReceiver(channel, deadline=time.monotonic() + 3)
        send(bridge, wire.encode_capsule('system_scope', 1, pins), fds)
        capsule = stack.enter_context(receiver.receive())
        offer = GuestCallOffer('system_scope', 1, work.relative, len(request.encoded),
                              json.loads(request.encoded)['max_output_tokens'],
                              hashlib.sha256(request.encoded).hexdigest())
        yield capsule, profile, work, body, request, offer


def match(values):
    capsule, profile, work, body, request, offer = values
    return capsule.match_inputs(profile=profile, work=work, body=body, request=request, offer=offer)


class SystemInputControls(unittest.TestCase):
    def assert_closed(self, descriptors):
        for fd in descriptors:
            with self.assertRaises(OSError) as error:
                os.fstat(fd)
            self.assertEqual(error.exception.errno, errno.EBADF)

    def test_wire_is_closed_separate_data_without_CA_key_or_authority_fields(self):
        with sources() as (_, fds, pins):
            packet = wire.encode_capsule('system_scope', 1, pins)
            self.assertEqual(wire.parse_capsule(packet[4:]), ('system_scope', 1, pins))
            self.assertEqual(len(fds), 7)
            self.assertNotIn('certificate', wire.ROLES)
            self.assertNotIn('key', wire.ROLES)
            with self.assertRaises(store.Refused):
                legacy._parse(packet[4:])
            for field, replacement in (('protocol', 2), ('kind', 'guest_input_capsule'),
                                       ('sequence', True), ('scope_id', 'bad scope'),
                                       ('grant', {'dispatch': True})):
                row = value(pins)
                row[field] = replacement
                with self.assertRaises(store.Refused):
                    wire.parse_capsule(encoded(row)[4:])
            row = value(pins)
            row['pins'][1][0] = True
            with self.assertRaises(store.Refused):
                wire.parse_capsule(encoded(row)[4:])
            row = value(pins)
            row['pins'].append(row['pins'][-1])
            with self.assertRaises(store.Refused):
                wire.parse_capsule(encoded(row)[4:])
            duplicate = packet[4:].replace(b'"protocol":1', b'"protocol":1,"protocol":1', 1)
            with self.assertRaises(store.Refused):
                wire.parse_capsule(duplicate)
        with legacy_sources() as (_, _, pins):
            with self.assertRaises(store.Refused):
                wire.parse_capsule(legacy.encode_capsule('scope', 1, pins)[4:])

    def test_actual_seven_rights_are_readonly_cloexec_once_and_originals_survive(self):
        for response in (False, True):
            with self.subTest(response=response), sources() as (_, fds, pins), pair() as (bridge, channel):
                receiver = SystemInputReceiver(channel, deadline=time.monotonic() + 3)
                before = live()
                send(bridge, wire.encode_capsule('system_scope', 1, pins), fds)
                with observe_rights() as (received, _):
                    capsule = (receiver.receive_for_response if response else receiver.receive)()
                try:
                    self.assertEqual(len(received), 7)
                    self.assertIs(receiver._adopted_capsule, capsule)
                    self.assertIs(receiver._response_capsule, capsule if response else None)
                    for original, adopted in zip(fds, received):
                        a, b = os.fstat(original), os.fstat(adopted)
                        self.assertEqual((a.st_dev, a.st_ino), (b.st_dev, b.st_ino))
                        self.assertFalse(os.get_inheritable(adopted))
                    capsule.check()
                    self.assertNotIn('system_scope', repr(capsule))
                    for owner in (receiver, capsule):
                        for operation in (copy.copy, copy.deepcopy, pickle.dumps):
                            with self.assertRaises(TypeError):
                                operation(owner)
                    with self.assertRaises(AttributeError):
                        capsule._fds = ()
                    with self.assertRaises(TypeError):
                        capsule.__init__()
                    with self.assertRaises(store.Refused):
                        receiver.receive()
                    if response:
                        channel.sendall(b'original write direction')
                        self.assertEqual(bridge.recv(64), b'original write direction')
                        self.assertEqual(channel.recv(1), b'')
                finally:
                    capsule.close()
                capsule.close()
                self.assert_closed(received)
                self.assertEqual(live(), before)
                self.assertEqual(capsule.sequence, 1)
                with self.assertRaises(store.Refused):
                    capsule.check()

    def test_native_refusals_drain_reported_and_hidden_imports_before_return(self):
        for case in ('missing', 'extra', 'truncated', 'later', 'foreign_pin', 'after_error'):
            with self.subTest(case=case), sources() as (_, fds, pins), pair() as (bridge, channel):
                receiver = SystemInputReceiver(channel, deadline=time.monotonic() + 3)
                before = live()
                row = value(pins)
                rights = () if case == 'missing' else (*fds, fds[0]) if case == 'extra' else fds * 8 if case == 'truncated' else fds
                if case == 'foreign_pin':
                    row['pins'][1][1] += 1
                packet = encoded(row)
                if case == 'later':
                    send(bridge, packet[:1], rights)
                    send(bridge, packet[1:], (fds[0],))
                else:
                    send(bridge, packet, rights)
                bridge.shutdown(socket.SHUT_WR)
                original = OSError(errno.EIO, 'controlled error after actual receive')
                def transformed(result):
                    if case == 'after_error':
                        raise original
                    return result
                with observe_rights(transformed) as (received, _):
                    with self.assertRaises((store.Refused, OSError)):
                        receiver.receive()
                self.assert_closed(received)
                self.assertEqual(live(), before)
                self.assertIsNone(receiver._adopted_capsule)
                with self.assertRaises(store.Refused):
                    receiver.receive()

    def test_regular_source_mutation_refuses_and_cleanup_is_independent(self):
        with sources() as (path, fds, pins), pair() as (bridge, channel):
            receiver = SystemInputReceiver(channel, deadline=time.monotonic() + 3)
            send(bridge, wire.encode_capsule('system_scope', 1, pins), fds)
            with observe_rights() as (received, _):
                capsule = receiver.receive()
            try:
                (path / 'work/later').write_bytes(b'permitted directory activity')
                capsule.check()
                (path / 'work/request').write_bytes(b'canonical system input')
                os.utime(path / 'work/request', ns=(os.fstat(fds[1]).st_atime_ns, pins[1][5] + 1000000))
                with self.assertRaises(store.Refused):
                    capsule.check()
            finally:
                capsule.close()
            self.assert_closed(received)
            self.assertEqual(os.pread(fds[1], 64, 0), b'canonical system input')

    def test_original_use_error_and_ambiguous_close_both_survive_without_retry(self):
        with sources() as (_, fds, pins), pair() as (bridge, channel):
            receiver = SystemInputReceiver(channel, deadline=time.monotonic() + 3)
            send(bridge, wire.encode_capsule('system_scope', 1, pins), fds)
            with observe_rights() as (received, _):
                capsule = receiver.receive()
            primary = store.Refused('original consumer refusal')
            cleanup = OSError(errno.EIO, 'controlled released close failure')
            native_close = os.close
            def close(fd):
                native_close(fd)
                if fd == received[0]:
                    raise cleanup
            with patch.object(os, 'close', side_effect=close):
                with self.assertRaises(BaseExceptionGroup) as error:
                    with capsule:
                        raise primary
            self.assertEqual(error.exception.exceptions, (primary, cleanup))
            self.assert_closed(received)
            capsule.close()
            for fd in fds:
                self.assertGreater(os.fstat(fd).st_ino, 0)

    def test_protected_opened_inputs_match_without_CA_key_queries_or_provider(self):
        with protected_inputs() as values, patch.object(monitor, '_run') as run:
            capsule, profile, work, _, _, _ = values
            self.assertEqual(os.listdir(profile.credential_directory.fd), [])
            self.assertEqual(os.listdir(work.fd), ['request.json'])
            self.assertIsNone(match(values))
            capsule.check()
            self.assertEqual(os.listdir(profile.credential_directory.fd), [])
            run.assert_not_called()

    def test_original_check_and_close_errors_both_survive(self):
        with sources() as (_, fds, pins), pair() as (bridge, channel):
            receiver = SystemInputReceiver(channel, deadline=time.monotonic() + 3)
            send(bridge, wire.encode_capsule('system_scope', 1, pins), fds)
            with observe_rights() as (received, _):
                capsule = receiver.receive()
            primary = store.Refused('controlled original source check refusal')
            cleanup = OSError(errno.EIO, 'controlled released close failure')
            native_close = os.close
            def close(fd):
                native_close(fd)
                if fd == received[0]:
                    raise cleanup
            with patch.object(OpenedSystemInputCapsule, 'check', side_effect=primary), \
                    patch.object(os, 'close', side_effect=close):
                with self.assertRaises(BaseExceptionGroup) as error:
                    capsule.__enter__()
            self.assertEqual(error.exception.exceptions, (primary, cleanup))
            self.assert_closed(received)
            capsule.close()
            for fd in fds:
                self.assertGreater(os.fstat(fd).st_ino, 0)

    def test_matching_bytes_labels_and_protected_copies_cannot_replace_sources(self):
        for case in ('scope', 'sequence', 'bool_sequence', 'bytes', 'output', 'hash', 'closed', 'work', 'profile'):
            with self.subTest(case=case), protected_inputs() as values, patch.object(monitor, '_run') as run:
                capsule, profile, work, body, request, offer = values
                if case == 'closed':
                    capsule.close()
                elif case == 'work':
                    with profile.attempts.walk('equal-copy', create=True, private=True) as other:
                        other.create_file('request.json', request.encoded)
                        with HeldBytes(other, 'request.json', request.encoded, maximum=store.MAX_BYTES) as copied:
                            with self.assertRaises(store.Refused):
                                match((capsule, profile, other, copied, request, replace(offer, work=other.relative)))
                    capsule.check()
                    self.assertEqual(os.listdir(profile.credential_directory.fd), [])
                    run.assert_not_called()
                    continue
                elif case == 'profile':
                    profile.directory.create_file('equal-provider.json', profile.directory.read_file(profile.name))
                    with QualifiedProviderProfile(profile.directory.relative + '/equal-provider.json') as other:
                        copied = ValidatedRequest(other, request_frame(other))
                        self.assertEqual(copied.encoded, request.encoded)
                        with self.assertRaises(store.Refused):
                            match((capsule, other, work, body, copied, offer))
                    capsule.check()
                    self.assertEqual(os.listdir(profile.credential_directory.fd), [])
                    run.assert_not_called()
                    continue
                else:
                    changed = {'scope': {'scope_id': 'foreign'}, 'sequence': {'sequence': 2},
                               'bool_sequence': {'sequence': True}, 'bytes': {'request_bytes': offer.request_bytes + 1},
                               'output': {'output_tokens': offer.output_tokens - 1}, 'hash': {'request_sha256': '0' * 64}}
                    offer = replace(offer, **changed[case])
                with self.assertRaises(store.Refused):
                    match((capsule, profile, work, body, request, offer))
                self.assertEqual(os.listdir(profile.credential_directory.fd), [])
                run.assert_not_called()


if __name__ == '__main__':
    unittest.main()
