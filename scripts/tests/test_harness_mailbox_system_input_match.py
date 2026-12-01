"""Actual system mailbox leases and original request custody."""
from dataclasses import asdict
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'scripts'), str(ROOT / 'scripts/tests')]

from harness_mailbox_request_inputs import MailboxValidatedRequest
from harness_mailbox_source_credential import PREFIX, SUFFIX
from harness_mailbox_source_stdin import _native_use, _prepare as prepare_stdin
from harness_mailbox_source_transport import MailboxPreparedSourceCall
import harness_mailbox_source_wire as wire
from harness_mailbox_source_worker import _open_system_inputs, _prepare_system_credential
from harness_monitored_worker import _checked_stdin_fd
import harness_private_store as store
from harness_provider_fixture import FixtureRuntime, HeldBytes
from harness_system_input_capsule import SystemInputReceiver
from harness_system_input_wire import encode_capsule, source_pin
from test_harness_guest_input_capsule import pair, send
from test_harness_mailbox_request_inputs import KEY, call_data, original_input, profile_fixture, request_bytes
from test_harness_mailbox_source_channel import boot, clock, offer, system_offer


FILE_CASES = ('valid', 'changed-input', 'different-scope', 'replaced-request',
              'closed-capsule', 'fixture-preparation', 'wrong-body-model')
HEADER_CASES = ('system-stdin', 'malformed-header', 'escaped-reflection', 'late-lease-close',
                'fixture-header')


def check_system_material(case, startup, capsule, inputs, header):
    assertions = unittest.TestCase()
    profile, work, body, request = inputs

    def prepare():
        return _prepare_system_credential(startup, capsule, profile=profile,
                                          work=work, body=body, request=request)

    header_fd = startup._header
    if case == 'late-lease-close':
        capsule.close()
    if case != 'system-stdin':
        with assertions.assertRaises(store.Refused):
            prepare()
        assert startup.retained_credential() is None and startup._stdin_state is None
        if case == 'fixture-header':
            assert startup._credential_state is None
        else:
            assert startup._credential_state._value is None
        if case == 'escaped-reflection':
            assert KEY.encode() not in request.encoded
            assert KEY.encode() in request._reflection_shadow
        remaining = os.read(header_fd, 1024)
        assert remaining == (header if case in ('late-lease-close', 'fixture-header') else b'')
        with assertions.assertRaises(store.Refused):
            prepare()
        return False

    credential = prepare()
    credential.check()
    assert startup.retained_credential()._state is credential._state
    assert os.read(header_fd, 1) == b''
    with assertions.assertRaises(store.Refused):
        prepare()
    # The fixture gate must refuse before accessing or qualifying the runtime.
    fixture = object.__new__(FixtureRuntime)
    with assertions.assertRaises(store.Refused):
        MailboxPreparedSourceCall.from_credential(credential, fixture)
    assert not startup._source_call_attempted

    source = prepare_stdin(credential)
    with assertions.assertRaises(store.Refused):
        prepare_stdin(credential)
    with assertions.assertRaises(store.Refused):
        _checked_stdin_fd(source, startup.deadline, startup._cancel, None)
    with _native_use(source):
        with assertions.assertRaises(store.Refused):
            _checked_stdin_fd(source, startup.deadline + 1, startup._cancel, None)
        fd = _checked_stdin_fd(source, startup.deadline, startup._cancel, None)
        assert os.read(fd, 1024) == header and os.read(fd, 1) == b''
    with assertions.assertRaises(store.Refused):
        with _native_use(source):
            raise AssertionError('original native stdin was admitted twice')

    startup.finish()
    assert credential._state._closed and credential._state._value is None
    for descriptor in (fd, header_fd):
        with assertions.assertRaises(OSError):
            os.fstat(descriptor)
    with assertions.assertRaises(store.Refused):
        credential.check()
    return True


def run_case(case):
    fixture_offer = case in ('fixture-preparation', 'fixture-header')
    header_bytes = None
    if case in HEADER_CASES:
        header_bytes = PREFIX + KEY.encode() + SUFFIX
        if case == 'malformed-header':
            header_bytes += b'url = "https://other.invalid"\n'
    with (
        profile_fixture(with_key=False, system=not fixture_offer) as (directory, profile, _key, relative),
        profile.attempts.walk('not-opened', create=True, private=True) as work,
    ):
        original = original_input(full=True)
        if case == 'escaped-reflection':
            value = json.loads(original)
            value['command']['input']['body'] = KEY
            original = json.dumps(value, separators=(',', ':'), ensure_ascii=True).encode()
        model = 'other-operator-model' if case == 'wrong-body-model' else profile.settings.model
        raw = request_bytes(original, model=model)
        if case == 'escaped-reflection':
            raw = raw.replace(KEY.encode(), b'\\u0073' + KEY[1:].encode())
        call = call_data(directory, raw, original)
        work.create_file('request.json', raw, maximum=store.MAX_BYTES)
        with (
            HeldBytes(work, 'request.json', raw, maximum=store.MAX_BYTES) as body,
            pair() as (sender, peer),
        ):
            descriptors = (work.fd, body.fd, profile.fd, profile.directory.fd,
                           profile.credential_directory.fd, profile.attempts.fd, profile.root.fd)
            pins = tuple(source_pin(fd, role, profile.root.device)
                         for role, fd in enumerate(descriptors))
            scope = 'alternate_scope' if case == 'different-scope' else call.scope_id
            send(sender, encode_capsule(scope, call.sequence, pins), descriptors)
            receiver = SystemInputReceiver(peer, deadline=time.monotonic() + 5)
            with (
                receiver.receive() as capsule,
                boot(header_bytes=header_bytes) as (startup, node_read, node_write, _originals, header),
            ):
                clock(startup, node_read)
                labels = {'protocol': 5, 'kind': 'guest_mailbox_call', **asdict(call)}
                if case == 'changed-input':
                    labels['input_sha256'] = 'c' * 64
                if fixture_offer:
                    value = offer()
                    value.update(provider_profile=relative, call=labels)
                    os.write(node_write, wire.preparation_frame(value))
                    startup.receive_preparation()
                else:
                    value = system_offer()
                    value.update(provider_profile=relative, call=labels)
                    os.write(node_write, wire.system_preparation_frame(value))
                    startup.receive_system_preparation()
                if case == 'replaced-request':
                    os.rename('request.json', 'previous-request.json',
                              src_dir_fd=work.fd, dst_dir_fd=work.fd)
                    work.create_file('request.json', raw, maximum=store.MAX_BYTES)
                elif case == 'closed-capsule':
                    capsule.close()

                if case in HEADER_CASES:
                    if case == 'fixture-header':
                        inputs = (profile, work, body, MailboxValidatedRequest(profile, raw, call))
                        stdin_consumed = check_system_material(case, startup, capsule, inputs, header)
                    else:
                        with _open_system_inputs(startup, capsule) as inputs:
                            stdin_consumed = check_system_material(case, startup, capsule, inputs, header)
                    return {'case': case, 'stdin_consumed': stdin_consumed,
                            'native_children': 0}
                if case == 'valid':
                    with _open_system_inputs(startup, capsule) as (opened, actual_work, actual_body, request):
                        assert opened.relative == relative and actual_work.relative == work.relative
                        assert opened.settings.model == 'operator-model'
                        assert actual_body.expected == request.encoded == raw
                        assert request._call == call and len(capsule._fds) == 7
                        actual_body.check()
                        startup.check_preparation()
                    capsule.check()
                else:
                    with unittest.TestCase().assertRaises(store.Refused):
                        with _open_system_inputs(startup, capsule):
                            raise AssertionError('unexpected matching system inputs')

                assert os.read(startup._header, 1024) == header
                assert os.read(startup._header, 1) == b''
                key_name = profile.settings.credential_path.rsplit('/', 1)[-1]
                with unittest.TestCase().assertRaises(FileNotFoundError):
                    os.stat(key_name, dir_fd=profile.credential_directory.fd)
                with unittest.TestCase().assertRaises(FileNotFoundError):
                    os.stat('certificate.pem', dir_fd=work.fd)
    return {'case': case, 'request_bytes': len(raw), 'header_untouched': True}


class MailboxSystemInputMatchControls(unittest.TestCase):
    def child(self, case):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-system-cache-') as cache:
            result = subprocess.run(
                [sys.executable, '-X', 'pycache_prefix=' + cache, '-I', '-B', '-S',
                 __file__, '--child', case], cwd=ROOT, capture_output=True, timeout=16)
        self.assertEqual(result.returncode, 0, (case, result.stdout, result.stderr))
        outcome = json.loads(result.stdout)
        print(json.dumps(outcome, sort_keys=True))
        return outcome

    def test_actual_system_request_and_leases(self):
        for case in FILE_CASES:
            with self.subTest(case=case):
                outcome = self.child(case)
                self.assertTrue(outcome['header_untouched'])
                self.assertGreater(outcome['request_bytes'], 32 * 1024)

    def test_actual_system_header_and_native_stdin_scope(self):
        for case in HEADER_CASES:
            with self.subTest(case=case):
                outcome = self.child(case)
                self.assertEqual(outcome['stdin_consumed'], case == 'system-stdin')
                self.assertEqual(outcome['native_children'], 0)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
