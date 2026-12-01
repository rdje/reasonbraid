"""Physical raw request/key controls; no original Node/Call or source grant."""
import copy
from contextlib import contextmanager
from dataclasses import replace
import hashlib
import json
import os
from pathlib import Path
import pickle
import sys
import threading
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_mailbox_request_inputs as mailbox
from harness_mailbox_call_wire import call_frame, parse_call
import harness_private_store as store
import harness_provider_credentials as credentials
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_stdin import CredentialStdin
from test_harness_mailbox_input import private_work, sample, encode
from test_harness_mailbox_provider import body
from test_harness_provider_profile import settings

KEY = 'synthetic-mailbox-source-key'


@contextmanager
def profile_fixture(*, with_key=True, system=False):
    with private_work() as work:
        for name in ('secrets', 'attempts'):
            os.mkdir(name, 0o700, dir_fd=work.fd)
        value = settings(work)
        if system:
            value['endpoint'] = 'https://system.example.invalid/v1/responses'
        else:
            value['model'] = mailbox.MODEL
        work.create_file('provider.json', json.dumps(value).encode())
        relative = work.relative + '/provider.json'
        with QualifiedProviderProfile(relative) as profile:
            envelope = json.dumps({'version': value['credential']['version'],
                                   'kind': 'api-key', 'value': KEY}).encode()
            if with_key:
                profile.credential_directory.create_file('api-key.json', envelope)
            yield work, profile, envelope, relative


def original_input(*, full=False):
    value = sample()
    if not full:
        value['command']['input']['body'] = 'mailbox source original text'
    raw = encode(value)
    return raw + b' ' * (mailbox.MAX_MAILBOX_BYTES - len(raw)) if full else raw


def request_bytes(original, *, model=mailbox.MODEL):
    # Deliberately preserve an accepted noncanonical JSON spelling.
    return json.dumps({**body(original), 'model': model, 'max_output_tokens': 2048},
                      indent=1).encode()


def call_data(work, raw, original):
    return parse_call(call_frame({'protocol': 5, 'kind': 'guest_mailbox_call',
        'scope_id': 'physical_mailbox_scope', 'sequence': 1,
        'work': work.relative + '/attempts/not-opened', 'request_bytes': len(raw),
        'output_tokens': 2048, 'request_sha256': hashlib.sha256(raw).hexdigest(),
        'input_sha256': hashlib.sha256(original).hexdigest()})[4:])


class MailboxRequestInputControls(unittest.TestCase):
    def test_explicit_system_request_uses_the_protected_operator_model(self):
        with profile_fixture(with_key=False, system=True) as (work, profile, _, _):
            original = original_input(full=True)
            raw = request_bytes(original, model=profile.settings.model)
            call = call_data(work, raw, original)
            self.assertNotEqual(profile.settings.model, mailbox.MODEL)
            request = mailbox.MailboxValidatedRequest.for_system_profile(profile, raw, call)
            self.assertIs(request.encoded, raw)
            self.assertTrue(request._system)
            request.check(profile)
            with self.assertRaises(store.Refused):
                mailbox.MailboxValidatedRequest(profile, raw, call)

            other = request_bytes(original)
            with self.assertRaises(store.Refused):
                mailbox.MailboxValidatedRequest.for_system_profile(
                    profile, other, call_data(work, other, original))

    def test_full_raw_original_unchanged_actual_key_stdin_and_default_subset_unchanged(self):
        with profile_fixture() as (work, profile, envelope, _):
            original = original_input(full=True)
            self.assertEqual(len(original), mailbox.MAX_MAILBOX_BYTES)
            raw = request_bytes(original)
            labels = call_data(work, raw, original)
            request = mailbox.MailboxValidatedRequest(profile, raw, labels)
            request.check(profile)
            self.assertIs(request.encoded, raw)
            self.assertNotEqual(request.encoded, request._reflection_shadow)
            self.assertEqual(json.loads(request.encoded)['input'][1]['content'][0]['text'].encode(), original)
            legacy = json.dumps({'version': 1, 'method': 'POST', 'path': '/v1/responses',
                                 'body': json.loads(raw)}).encode()
            with self.assertRaises(store.Refused):
                credentials.ValidatedRequest(profile, legacy)
            self.assertFalse((store.ROOT / labels.work).exists())
            with credentials.CredentialLease(profile, request, deadline=time.monotonic()+5) as lease:
                fd = lease.fd
                with CredentialStdin(lease) as source:
                    source.check()
                    self.assertEqual(os.read(source.fd, 1024),
                                     b'header = "Authorization: Bearer ' + KEY.encode() + b'"\n')
                self.assertIs(lease.request, request)
                self.assertNotIn(KEY, repr(request) + repr(lease) + json.dumps(lease.receipt()))
                self.assertFalse(lease.receipt()['authorization_qualified'])
            with self.assertRaises(OSError):
                os.fstat(fd)
            self.assertEqual(profile.credential_directory.read_file('api-key.json'), envelope)

    def test_call_fields_extent_digest_model_output_and_duplicate_schema_refuse(self):
        with profile_fixture(with_key=False) as (work, profile, _, _):
            original = original_input()
            raw = request_bytes(original)
            call = call_data(work, raw, original)
            for changed in (replace(call, request_bytes=len(raw)+1),
                            replace(call, request_sha256='0'*64),
                            replace(call, input_sha256='0'*64),
                            replace(call, output_tokens=2047), replace(call, output_tokens=True),
                            replace(call, scope_id='x'*257), replace(call, work='../escape'), object()):
                with self.subTest(call=type(changed)), self.assertRaises(store.Refused):
                    mailbox.MailboxValidatedRequest(profile, raw, changed)
            values = []
            for field, bad in (('model', 'other'), ('max_output_tokens', 2049),
                               ('max_output_tokens', True), ('stream', False),
                               ('store', True), ('remote_selector', 'private-marker')):
                value = json.loads(raw); value[field] = bad
                values.append(json.dumps(value).encode())
            value = json.loads(raw); del value['max_output_tokens']
            values.append(json.dumps(value).encode())
            values += [b'{"model":"reasonbraid-probe-model",'+raw[1:],
                       raw.replace(b'"stream": true', b'"stream": true,"\\u0073tream":true'),
                       b'['*1500+b']'*1500, b'\xff', b'[]']
            for changed in values:
                with self.subTest(size=len(changed)), self.assertRaises(store.Refused) as caught:
                    mailbox.MailboxValidatedRequest(profile, changed, call_data(work, changed, original))
                self.assertNotIn('private-marker', str(caught.exception))
            for changed in (raw+b' '*(mailbox.MAX_REQUEST_BYTES+1-len(raw)), bytearray(raw), None):
                with self.assertRaises(store.Refused):
                    mailbox.MailboxValidatedRequest(profile, changed, call)

    def test_only_matching_final_user_gets_wider_bound_and_remote_input_refuses(self):
        with profile_fixture() as (work, profile, _, _):
            original = original_input(full=True)
            baseline = json.loads(request_bytes(original))
            mailbox.MailboxValidatedRequest(profile, request_bytes(original),
                                            call_data(work, request_bytes(original), original))
            values = []
            value = copy.deepcopy(baseline); value['input'][1]['content'][0]['text'] += ' '; values.append(value)
            value = copy.deepcopy(baseline); value['input'].append({'role':'user', 'content':[{'type':'input_text', 'text':'later'}]}); values.append(value)
            value = copy.deepcopy(baseline); value['input'].insert(0, copy.deepcopy(value['input'][1])); values.append(value)
            value = copy.deepcopy(baseline); value['instructions'] = 'x'*65537; values.append(value)
            value = copy.deepcopy(baseline); value['input'][0]['content'] = [{'type':'input_image', 'image_url':'https://example.invalid/'}]; values.append(value)
            value = copy.deepcopy(baseline); value['tools'] = [{'type':'web_search'}]; values.append(value)
            for value in values:
                raw = json.dumps(value).encode()
                with self.assertRaises(store.Refused):
                    mailbox.MailboxValidatedRequest(profile, raw, call_data(work, raw, original))

    def test_decoded_key_reflection_refuses_while_raw_original_stays_unchanged(self):
        with profile_fixture() as (work, profile, _, _):
            original = original_input()
            value = json.loads(request_bytes(original)); value['instructions'] = KEY
            raw = json.dumps(value).encode().replace(KEY.encode(),
                ''.join(f'\\u{ord(char):04x}' for char in KEY).encode())
            self.assertNotIn(KEY.encode(), raw)
            request = mailbox.MailboxValidatedRequest(profile, raw, call_data(work, raw, original))
            request.check(profile)
            self.assertIn(KEY.encode(), request._reflection_shadow)
            with self.assertRaises(store.Refused):
                credentials.CredentialLease(profile, request, deadline=time.monotonic()+5)
            self.assertIs(request.encoded, raw)

    def test_request_is_readonly_and_same_visible_profile_or_changed_labels_do_not_rebind(self):
        with profile_fixture() as (work, profile, _, relative):
            original = original_input(); raw = request_bytes(original)
            call = call_data(work, raw, original)
            request = mailbox.MailboxValidatedRequest(profile, raw, call)
            for action in (lambda: setattr(request, '_encoded', b'{}'), lambda: copy.copy(request),
                           lambda: copy.deepcopy(request), lambda: pickle.dumps(request),
                           lambda: request.__init__(profile, raw, call)):
                with self.assertRaises((AttributeError, TypeError, store.Refused)):
                    action()
            with QualifiedProviderProfile(relative) as foreign:
                self.assertEqual(foreign.sha256, profile.sha256)
                with self.assertRaises(store.Refused):
                    request.check(foreign)
            object.__setattr__(call, 'scope_id', 'changed_data_scope')
            with self.assertRaises(store.Refused):
                request.check(profile)

    def test_tampered_request_invalid_type_and_precancel_refuse_before_key_open(self):
        with profile_fixture(with_key=False) as (work, profile, _, _):
            original = original_input(); raw = request_bytes(original)
            request = mailbox.MailboxValidatedRequest(profile, raw, call_data(work, raw, original))
            cancelled = threading.Event(); cancelled.set()
            opened = credentials.os.open; key_opens = []
            def opening(name, *args, **kwargs):
                if name == 'api-key.json': key_opens.append(name)
                return opened(name, *args, **kwargs)
            with mock.patch.object(credentials.os, 'open', side_effect=opening):
                with self.assertRaises(store.Refused):
                    credentials.CredentialLease(profile, request, deadline=time.monotonic()+5, cancel=cancelled)
                object.__setattr__(request, '_encoded', raw+b' ')
                for bad in (request, raw, object()):
                    with self.assertRaises(store.Refused):
                        credentials.CredentialLease(profile, bad, deadline=time.monotonic()+5)
            self.assertEqual(key_opens, [])

    def test_actual_key_current_name_and_first_cut_are_rechecked(self):
        with profile_fixture() as (work, profile, envelope, _):
            original = original_input(); raw = request_bytes(original)
            request = mailbox.MailboxValidatedRequest(profile, raw, call_data(work, raw, original))
            cut = time.monotonic()+.25
            with credentials.CredentialLease(profile, request, deadline=cut) as lease:
                lease.check(); self.assertEqual(lease.deadline, cut)
                time.sleep(max(0, cut-time.monotonic())+.001)
                with self.assertRaises(store.Refused): lease.check()
                self.assertEqual(lease.deadline, cut)
            with credentials.CredentialLease(profile, request, deadline=time.monotonic()+5) as lease:
                directory = profile.credential_directory
                os.rename('api-key.json', 'original-key.json', src_dir_fd=directory.fd, dst_dir_fd=directory.fd)
                directory.create_file('api-key.json', envelope)
                with self.assertRaises(store.Refused): lease.check()


if __name__ == '__main__':
    unittest.main()
