"""Actual mailbox SCM_RIGHTS/file matching, with no original Node or key use."""
from contextlib import contextmanager
from dataclasses import replace
import os
import json
from pathlib import Path
import sys
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_input_capsule as capsule_wire
import harness_guest_input_match as legacy
import harness_mailbox_input_match as mailbox
from harness_mailbox_request_inputs import MailboxValidatedRequest
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from harness_provider_credentials import CredentialLease
from harness_provider_profile import QualifiedProviderProfile
from test_harness_guest_input_capsule import pair, send
from test_harness_mailbox_request_inputs import (
    profile_fixture, original_input, request_bytes, call_data, KEY,
)

CERTIFICATE = b'-----BEGIN CERTIFICATE-----\nphysical-mailbox-ca\n'


@contextmanager
def bound(*, reflection=False):
    with profile_fixture(with_key=reflection) as (directory, profile, _key, relative), \
            profile.attempts.walk('not-opened', create=True, private=True) as work:
        original = original_input(full=True)
        if reflection:
            value = json.loads(original)
            value['command']['input']['body'] = KEY
            original = json.dumps(value, separators=(',', ':'), ensure_ascii=True).encode()
        raw = request_bytes(original)
        if reflection:
            raw = raw.replace(KEY.encode(), b'\\u0073' + KEY[1:].encode())
        call = call_data(directory, raw, original)
        request = MailboxValidatedRequest(profile, raw, call)
        work.create_file('request.json', raw, maximum=2*1024*1024)
        work.create_file('certificate.pem', CERTIFICATE)
        with HeldBytes(work, 'request.json', raw, maximum=2*1024*1024) as body, \
                HeldBytes(work, 'certificate.pem', CERTIFICATE, maximum=4096) as certificate, \
                pair() as (sender, peer):
            descriptors = (work.fd, body.fd, certificate.fd, profile.fd,
                           profile.directory.fd, profile.credential_directory.fd,
                           profile.attempts.fd, profile.root.fd)
            pins = tuple(capsule_wire.source_pin(fd, role, profile.root.device)
                         for role, fd in enumerate(descriptors))
            encoded = capsule_wire.encode_capsule(call.scope_id, call.sequence, pins)
            send(sender, encoded, descriptors)
            receiver = capsule_wire.GuestInputReceiver(peer, deadline=time.monotonic()+5)
            with receiver.receive() as capsule:
                yield capsule, dict(profile=profile, work=work, body=body,
                    certificate=certificate, request=request, call=call), relative


class MailboxInputMatchControls(unittest.TestCase):
    def test_fixture_match_refuses_system_request_with_same_labels_and_bytes(self):
        with bound() as (capsule, inputs, _relative):
            original = inputs['request']
            system = MailboxValidatedRequest.for_system_profile(
                inputs['profile'], original.encoded, inputs['call'])
            with self.assertRaises(store.Refused):
                mailbox.match_inputs(capsule, **{**inputs, 'request': system})
            mailbox.match_inputs(capsule, **inputs)

    def test_full_raw_mailbox_matches_actual_received_fds_without_opening_key(self):
        with bound() as (capsule, inputs, _relative):
            self.assertGreater(len(inputs['request'].encoded), 32*1024)
            self.assertNotEqual(inputs['request'].encoded, inputs['request']._reflection_shadow)
            actual = (inputs['work'].fd, inputs['body'].fd, inputs['certificate'].fd,
                      inputs['profile'].fd, inputs['profile'].directory.fd,
                      inputs['profile'].credential_directory.fd,
                      inputs['profile'].attempts.fd, inputs['profile'].root.fd)
            for received, opened in zip(capsule._fds, actual):
                self.assertTrue(os.path.samestat(os.fstat(received), os.fstat(opened)))
            native_open = os.open
            opened_names = []
            def observed(name, *args, **kwargs):
                opened_names.append(os.fspath(name))
                return native_open(name, *args, **kwargs)
            with mock.patch.object(os, 'open', side_effect=observed):
                self.assertIsNone(mailbox.match_inputs(capsule, **inputs))
            self.assertFalse(any('api-key.json' in name for name in opened_names))
            self.assertFalse((store.ROOT / inputs['profile'].settings.credential_path).exists())
            capsule.check()

    def test_matching_sources_grant_no_key_reflection_permission(self):
        with bound(reflection=True) as (capsule, inputs, _relative):
            self.assertNotIn(KEY.encode(), inputs['request'].encoded)
            self.assertIn(KEY.encode(), inputs['request']._reflection_shadow)
            self.assertIsNone(mailbox.match_inputs(capsule, **inputs))
            opened = []
            native_open = os.open
            def observed(name, *args, **kwargs):
                fd = native_open(name, *args, **kwargs)
                if os.fspath(name).endswith('api-key.json'):
                    opened.append(fd)
                return fd
            with mock.patch.object(os, 'open', side_effect=observed):
                with self.assertRaises(store.Refused):
                    CredentialLease(inputs['profile'], inputs['request'], deadline=time.monotonic()+5)
            self.assertEqual(len(opened), 1)
            with self.assertRaises(OSError): os.fstat(opened[0])
            capsule.check()  # FD comparison creates no credential-use permission.

    def test_every_mailbox_label_and_foreign_family_refuses(self):
        with bound() as (capsule, inputs, _relative):
            call = inputs['call']
            for changes in ({'scope_id': call.scope_id+'_foreign'}, {'sequence': 2},
                            {'sequence': True}, {'work': call.work+'-copy'},
                            {'request_bytes': call.request_bytes+1}, {'output_tokens': 2047},
                            {'request_sha256': '0'*64}, {'input_sha256': '0'*64}):
                with self.subTest(changes=changes), self.assertRaises(store.Refused):
                    mailbox.match_inputs(capsule, **{**inputs, 'call': replace(call, **changes)})
            for field in ('profile', 'work', 'body', 'certificate', 'request', 'call'):
                with self.subTest(field=field), self.assertRaises(store.Refused):
                    mailbox.match_inputs(capsule, **{**inputs, field: object()})
            with self.assertRaises(store.Refused):
                mailbox.match_inputs(object(), **inputs)
            with self.assertRaises(store.Refused):
                legacy.match_inputs(capsule, profile=inputs['profile'], work=inputs['work'],
                    body=inputs['body'], certificate=inputs['certificate'],
                    request=inputs['request'], offer=inputs['call'])
            capsule.check()

    def test_equal_byte_foreign_work_and_profile_refuse_actual_identity(self):
        for case in ('work', 'profile'):
            with self.subTest(case=case), bound() as (capsule, inputs, _relative):
                profile = inputs['profile']
                if case == 'work':
                    with profile.attempts.walk('equal-copy', create=True, private=True) as copy:
                        copy.create_file('request.json', inputs['body'].expected, maximum=2*1024*1024)
                        copy.create_file('certificate.pem', CERTIFICATE)
                        call = replace(inputs['call'], work=copy.relative)
                        request = MailboxValidatedRequest(profile, inputs['request'].encoded, call)
                        with HeldBytes(copy, 'request.json', request.encoded, maximum=2*1024*1024) as body, \
                                HeldBytes(copy, 'certificate.pem', CERTIFICATE, maximum=4096) as certificate:
                            with self.assertRaises(store.Refused):
                                mailbox.match_inputs(capsule, **{**inputs, 'work':copy,
                                    'body':body, 'certificate':certificate, 'request':request, 'call':call})
                else:
                    profile.directory.create_file('equal-provider.json', profile.directory.read_file(profile.name))
                    with QualifiedProviderProfile(profile.directory.relative+'/equal-provider.json') as copy:
                        request = MailboxValidatedRequest(copy, inputs['request'].encoded, inputs['call'])
                        with self.assertRaises(store.Refused):
                            mailbox.match_inputs(capsule, **{**inputs, 'profile':copy, 'request':request})
                capsule.check()

    def test_closed_capsule_refuses_and_closes_exact_received_descriptors(self):
        with bound() as (capsule, inputs, _relative):
            received = tuple(capsule._fds)
            self.assertIsNone(mailbox.match_inputs(capsule, **inputs))
            capsule.close()
            with self.assertRaises(store.Refused):
                mailbox.match_inputs(capsule, **inputs)
            for fd in received:
                with self.assertRaises(OSError): os.fstat(fd)
            inputs['body'].check()
            inputs['certificate'].check()

    def test_same_byte_replaced_named_body_and_certificate_refuse(self):
        for field in ('body', 'certificate'):
            with self.subTest(field=field), bound() as (capsule, inputs, _relative):
                held = inputs[field]
                os.rename(held.name, held.name+'.original',
                          src_dir_fd=inputs['work'].fd, dst_dir_fd=inputs['work'].fd)
                inputs['work'].create_file(held.name, held.expected, maximum=2*1024*1024)
                # Same contents and labels cannot replace the held named file.
                with self.assertRaises(store.Refused):
                    mailbox.match_inputs(capsule, **inputs)

    def test_change_after_first_comparison_is_rechecked_before_return(self):
        with bound() as (capsule, inputs, _relative):
            native_check = inputs['body'].check
            checks = 0
            def changed():
                nonlocal checks
                checks += 1
                if checks == 2:
                    capsule.close()
                native_check()
            with mock.patch.object(inputs['body'], 'check', side_effect=changed):
                with self.assertRaises(store.Refused):
                    mailbox.match_inputs(capsule, **inputs)
            self.assertEqual(checks, 2)


if __name__ == '__main__':
    unittest.main()
