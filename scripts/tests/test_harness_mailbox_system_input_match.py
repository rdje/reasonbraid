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
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'scripts'), str(ROOT / 'scripts/tests')]

from harness_mailbox_request_inputs import MailboxValidatedRequest
from harness_mailbox_fixture import full_response
from harness_mailbox_source_credential import PREFIX, SUFFIX
from harness_mailbox_source_stdin import _native_use, _prepare as prepare_stdin
from harness_mailbox_source_transport import MailboxPreparedSourceCall
import harness_mailbox_source_wire as wire
from harness_mailbox_source_worker import _open_system_inputs, _prepare_system_call, _prepare_system_credential
from harness_mailbox_transport import OUTPUT_BYTES, _admit
from harness_monitored_worker import _checked_stdin_fd
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_provider_fixture import FixtureRuntime, HeldBytes
import harness_provider_system as system_transport
from harness_system_input_capsule import SystemInputReceiver
from harness_system_input_wire import encode_capsule, source_pin
from test_harness_guest_input_capsule import pair, send
from test_harness_mailbox_request_inputs import KEY, call_data, original_input, profile_fixture, request_bytes
from test_harness_mailbox_source_channel import boot, clock, offer, system_offer
from test_harness_mailbox_transport import ANSWER
from test_harness_provider_fixture import PublicTool
from test_harness_provider_response import output, process


FILE_CASES = ('valid', 'changed-input', 'different-scope', 'replaced-request',
              'closed-capsule', 'fixture-preparation', 'wrong-body-model')
HEADER_CASES = ('system-stdin', 'malformed-header', 'escaped-reflection', 'late-lease-close',
                'fixture-header')
TRANSPORT_CASES = ('system-call', 'system-call-canceled', 'system-call-fixture-endpoint')
SYSTEM_TEST_KEY = 'controlled-system-source-key'


def check_system_call(case, startup, capsule, inputs, header):
    assertions = unittest.TestCase()
    profile, work, body, request = inputs
    credential = _prepare_system_credential(startup, capsule, profile=profile,
                                            work=work, body=body, request=request)
    with (
        patch.object(system_transport, 'Executable', PublicTool),
        patch.object(system_transport, 'qualify_runtime', return_value={'controlled_query_data': True}),
        system_transport.SystemRuntime(work) as runtime,
    ):
        if case == 'system-call-fixture-endpoint':
            for _ in range(2):
                with assertions.assertRaises(store.Refused):
                    _prepare_system_call(credential, runtime)
            assert startup._source_call_attempted and startup._stdin_state is None
            assert startup.retained_source_call() is None
            startup.finish()
            return 0

        call = _prepare_system_call(credential, runtime)
        assert startup.retained_source_call()._state is call._state
        assert not call.used
        if case == 'system-call-canceled':
            startup.close()
            with patch.object(monitor, '_run') as engine:
                for _ in range(2):
                    with assertions.assertRaises(store.Refused):
                        call.dispatch_completed()
                engine.assert_not_called()
            assert call.used and call.process_data is None
            startup.finish()
            return 0

        response_body = full_response(ANSWER)
        raw = output(response_body)
        row = process(raw)
        assert len(raw) > system_transport.OUTPUT_BYTES

        def engine(arguments, opened_work, limits, **options):
            assert arguments[:2] == [str(runtime.path), '-q']
            assert arguments[-1] == profile.settings.endpoint
            values = {'--proto': '=https', '--noproxy': '*', '--retry': '0',
                      '--tls-max': '1.3', '--config': '-', '--data-binary': '@/dev/fd/' + str(body.fd)}
            for flag, value in values.items():
                assert arguments.count(flag) == 1
                assert arguments[arguments.index(flag) + 1] == value
            assert '--tlsv1.3' in arguments and SYSTEM_TEST_KEY not in str(arguments)
            assert not {'--connect-to', '--cacert', '--capath', '--resolve', '--location',
                        '--proxy', '--insecure'}.intersection(arguments)
            assert opened_work is work and options['_pass_fds'] == (body.fd,)
            assert options['_admission'] is _admit
            assert limits.output_bytes == OUTPUT_BYTES and limits.deadline <= startup.deadline
            assert options['cancel'] is startup._cancel
            assert options['_before_spawn']() is None
            source = options['_stdin_source']
            assert source is startup._stdin_state
            fd = _checked_stdin_fd(source, limits.deadline, startup._cancel, None)
            assert os.read(fd, 1024) == header and os.read(fd, 1) == b''
            return raw, b'', row

        with patch.object(monitor, '_run', side_effect=engine) as invocation:
            completed = call.dispatch_completed()
            with assertions.assertRaises(store.Refused):
                call.dispatch_completed()
            assert invocation.call_count == 1
        assert call.used and call.process_data == row
        assert completed.belongs_to(request) and completed.response_body_for(request) == response_body
        assert completed.usage == {'input_tokens': 1, 'output_tokens': 1}
        startup.finish()
        return invocation.call_count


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
    if case in TRANSPORT_CASES:
        header_bytes = PREFIX + SYSTEM_TEST_KEY.encode() + SUFFIX
    elif case in HEADER_CASES:
        header_bytes = PREFIX + KEY.encode() + SUFFIX
        if case == 'malformed-header':
            header_bytes += b'url = "https://other.invalid"\n'
    system_profile = not fixture_offer and case != 'system-call-fixture-endpoint'
    with (
        profile_fixture(with_key=False, system=system_profile) as (directory, profile, _key, relative),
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

                if case in TRANSPORT_CASES:
                    with _open_system_inputs(startup, capsule) as inputs:
                        invocations = check_system_call(case, startup, capsule, inputs, header)
                    return {'case': case, 'controlled_engine_invocations': invocations, 'native_children': 0}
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

    def test_system_transport_with_controlled_engine_result(self):
        for case in TRANSPORT_CASES:
            with self.subTest(case=case):
                outcome = self.child(case)
                self.assertEqual(outcome['controlled_engine_invocations'], int(case == 'system-call'))
                self.assertEqual(outcome['native_children'], 0)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
