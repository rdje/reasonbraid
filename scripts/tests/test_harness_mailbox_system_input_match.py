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

import harness_mailbox_source_wire as wire
from harness_mailbox_source_worker import _open_system_inputs
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from harness_system_input_capsule import SystemInputReceiver
from harness_system_input_wire import encode_capsule, source_pin
from test_harness_guest_input_capsule import pair, send
from test_harness_mailbox_request_inputs import call_data, original_input, profile_fixture, request_bytes
from test_harness_mailbox_source_channel import boot, clock, offer, system_offer


def run_case(case):
    with (
        profile_fixture(with_key=False) as (directory, profile, _key, relative),
        profile.attempts.walk('not-opened', create=True, private=True) as work,
    ):
        original = original_input(full=True)
        raw = request_bytes(original)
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
                boot() as (startup, node_read, node_write, _originals, header),
            ):
                clock(startup, node_read)
                labels = {'protocol': 5, 'kind': 'guest_mailbox_call', **asdict(call)}
                if case == 'changed-input':
                    labels['input_sha256'] = 'c' * 64
                if case == 'fixture-preparation':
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

                if case == 'valid':
                    with _open_system_inputs(startup, capsule) as (opened, actual_work, actual_body, request):
                        assert opened.relative == relative and actual_work.relative == work.relative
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
    def test_actual_system_request_and_leases(self):
        for case in ('valid', 'changed-input', 'different-scope', 'replaced-request',
                     'closed-capsule', 'fixture-preparation'):
            with (
                self.subTest(case=case),
                tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-system-cache-') as cache,
            ):
                result = subprocess.run(
                    [sys.executable, '-X', 'pycache_prefix=' + cache, '-I', '-B', '-S',
                     __file__, '--child', case], cwd=ROOT, capture_output=True, timeout=16)
                self.assertEqual(result.returncode, 0, (case, result.stdout, result.stderr))
                outcome = json.loads(result.stdout)
                self.assertTrue(outcome['header_untouched'])
                self.assertGreater(outcome['request_bytes'], 32 * 1024)
                print(json.dumps(outcome, sort_keys=True))


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
