"""Actual protected request files with missing credentials; no runtime or call."""
import copy
import json
import os
from pathlib import Path
import pickle
import stat
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_request as guest
import harness_private_store as store
import harness_monitored_worker as monitor
from test_harness_provider_credentials import frame, key_fixture


def prepare(profile, data=None, **options):
    return guest.GuestRequestInput(profile, frame(profile) if data is None else data,
                                   deadline=options.pop('deadline', time.monotonic()+3), **options)


class GuestRequestControls(unittest.TestCase):
    def test_canonical_original_profile_private_files_and_owned_close_without_key_or_query(self):
        with key_fixture(with_key=False) as (_, profile, _), \
                patch.object(monitor, '_run', side_effect=AssertionError('no process')) as run:
            original_open = os.open; key_opens = []
            def opened(name, *args, **kwargs):
                if name == 'api-key.json':
                    key_opens.append(name)
                return original_open(name, *args, **kwargs)
            with patch.object(os, 'open', side_effect=opened):
                first = prepare(profile)
                second = prepare(profile)
                try:
                    self.assertNotEqual(first.work_relative, second.work_relative)
                    self.assertIs(first.request.profile, profile)
                    self.assertIs(first.body.work, first.work)
                    raw = first.work.read_file('request.json', maximum=2*1024*1024)
                    self.assertEqual(raw, first.request.encoded)
                    self.assertEqual(first.request_bytes, len(raw))
                    self.assertEqual(first.output_limit, json.loads(raw)['max_output_tokens'])
                    self.assertEqual(stat.S_IMODE(os.fstat(first.work.fd).st_mode), 0o700)
                    self.assertFalse(os.get_inheritable(first.body.fd))
                    relative, fd = first.work_relative, first.body.fd
                    for action in (lambda: copy.copy(first), lambda: copy.deepcopy(first),
                                   lambda: pickle.dumps(first), lambda: setattr(first, '_request_bytes', 0),
                                   lambda: first.__init__(profile, frame(profile), deadline=time.monotonic()+3)):
                        with self.assertRaises((TypeError, AttributeError)):
                            action()
                    self.assertEqual(repr(first), '<GuestRequestInput private original canonical input>')
                    first.close(); first.close()
                    with self.assertRaises(OSError):
                        os.fstat(fd)
                    with self.assertRaises(store.Refused):
                        first.check()
                    with profile.root.walk(relative, private=True) as retained:
                        self.assertEqual(retained.read_file('request.json'), raw)
                    profile.check()
                    self.assertEqual(key_opens, [])
                    run.assert_not_called()
                finally:
                    first.close(); second.close()

    def test_invalid_guest_selectors_types_and_expired_cancelled_inputs_create_no_attempt(self):
        with key_fixture(with_key=False) as (_, profile, _):
            changed_model = json.loads(frame(profile)); changed_model['body']['model'] = 'foreign'
            selector = json.loads(frame(profile)); selector['endpoint'] = 'https://untrusted.invalid'
            remote = json.loads(frame(profile)); remote['body']['tools'] = [{'type': 'web_search'}]
            for data in (b'{}', b'not-json', json.dumps(changed_model).encode(),
                         json.dumps(selector).encode(), json.dumps(remote).encode(), bytearray(frame(profile))):
                with self.subTest(data_type=type(data)), self.assertRaises(store.Refused):
                    prepare(profile, data)
            cancelled = threading.Event(); cancelled.set()
            for options in ({'deadline': None}, {'deadline': time.monotonic()-1},
                            {'deadline': True}, {'deadline': 10**400}, {'cancel': cancelled}):
                with self.subTest(options=options), self.assertRaises(store.Refused):
                    prepare(profile, **options)
            self.assertEqual(os.listdir(profile.attempts.fd), [])
            profile.check()

    def test_identical_named_body_replacement_refuses_without_deleting_other_bytes(self):
        with key_fixture(with_key=False) as (_, profile, _):
            owner = prepare(profile)
            try:
                work, raw = owner.work, owner.request.encoded
                os.rename('request.json', 'original.json', src_dir_fd=work.fd, dst_dir_fd=work.fd)
                work.create_file('request.json', raw)
                with self.assertRaises(store.Refused):
                    owner.check()
                relative = owner.work_relative
                owner.close()
                with profile.root.walk(relative, private=True) as retained:
                    self.assertEqual(retained.read_file('request.json'), raw)
                    self.assertEqual(retained.read_file('original.json'), raw)
                profile.check()
            finally:
                owner.close()

    def test_collided_call_work_is_not_adopted_repaired_or_deleted(self):
        with key_fixture(with_key=False) as (_, profile, _):
            name = 'call-'+'0'*32
            os.mkdir(name, 0o700, dir_fd=profile.attempts.fd)
            with profile.attempts.walk(name, private=True) as original:
                original.create_file('keep', b'original bytes')
                class FixedId:
                    hex = '0'*32
                with patch.object(guest.uuid, 'uuid4', return_value=FixedId()):
                    with self.assertRaises(store.Refused):
                        prepare(profile)
                self.assertEqual(original.read_file('keep'), b'original bytes')
                self.assertEqual(os.listdir(profile.attempts.fd), [name])
                profile.check()


if __name__ == '__main__':
    unittest.main()
