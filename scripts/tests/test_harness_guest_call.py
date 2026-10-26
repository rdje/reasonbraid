"""Strict untrusted call metadata and actual held-file binding; no provider/VM."""
from dataclasses import FrozenInstanceError
import hashlib
import json
import os
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_call as call
import harness_monitored_worker as monitor
import harness_private_store as store
from test_harness_guest_request import prepare
from test_harness_provider_credentials import key_fixture


def labels(**changes):
    return {'protocol': 2, 'kind': 'guest_call', 'scope_id': 'original-scope',
            'sequence': 1, 'work': 'target/private/call-0123', 'request_bytes': 128,
            'output_tokens': 2048, 'request_sha256': '0'*64, **changes}


def payload(**changes):
    return json.dumps(labels(**changes), separators=(',', ':')).encode()


class GuestCallControls(unittest.TestCase):
    def test_original_private_request_encodes_exact_metadata_without_key_or_runtime(self):
        with key_fixture(with_key=False) as (_, profile, _), \
                patch.object(monitor, '_run', side_effect=AssertionError('no process')) as run:
            key_opens = []; original_open = os.open
            def opened(name, *args, **kwargs):
                if name == 'api-key.json':
                    key_opens.append(name)
                return original_open(name, *args, **kwargs)
            with patch.object(os, 'open', side_effect=opened), prepare(profile) as staged:
                raw = staged.work.read_file('request.json')
                encoded = staged.offer_frame('original-scope', 1)
                self.assertEqual(int.from_bytes(encoded[:4], 'big'), len(encoded)-4)
                value = call.parse_offer(encoded[4:])
                self.assertEqual((value.scope_id, value.sequence, value.work,
                                  value.request_bytes, value.output_tokens, value.request_sha256),
                                 ('original-scope', 1, staged.work_relative, len(raw),
                                  json.loads(raw)['max_output_tokens'], hashlib.sha256(raw).hexdigest()))
                self.assertEqual(staged.body.expected, raw)
                self.assertEqual(repr(value), '<GuestCallOffer private staged-call labels>')
                self.assertNotIn('synthetic request', encoded.decode())
                with self.assertRaises(FrozenInstanceError):
                    value.sequence = 2
                # Re-encoding metadata is allowed; no send/once/hold claim.
                self.assertEqual(staged.offer_frame('original-scope', 1), encoded)
                self.assertEqual(key_opens, [])
                run.assert_not_called()
                staged.check(); profile.check()

    def test_strict_untrusted_fields_types_extents_and_json_refuse(self):
        cases = [('protocol', 1), ('protocol', True), ('protocol', 2.0),
                 ('kind', 'ready'), ('scope_id', ''), ('scope_id', 'a'*257),
                 ('scope_id', 'foreign.dot'), ('scope_id', None),
                 ('sequence', 0), ('sequence', -1), ('sequence', True),
                 ('sequence', 1.0), ('sequence', 2**63), ('work', '../foreign'),
                 ('work', '/absolute'), ('work', 'a//b'), ('work', 'a/.git/b'),
                 ('work', 'a/./b'), ('work', 'é'), ('work', None),
                 ('request_bytes', 0), ('request_bytes', True),
                 ('request_bytes', 2*1024*1024+1), ('output_tokens', 0),
                 ('output_tokens', 2049), ('output_tokens', True),
                 ('request_sha256', 'A'*64), ('request_sha256', 'a'*63),
                 ('request_sha256', 'z'*64), ('request_sha256', None),
                 ('endpoint', 'https://foreign.invalid'), ('fd', 3),
                 ('usage', {'calls': 1}), ('authorized', True)]
        for field, value in cases:
            with self.subTest(field=field, value=value), self.assertRaises(store.Refused):
                call.parse_offer(payload(**{field: value}))
        for field in labels():
            value = labels(); del value[field]
            with self.subTest(missing=field), self.assertRaises(store.Refused):
                call.parse_offer(json.dumps(value).encode())
        valid = payload()
        for data in (b'', b'{}', b'[]', b'null', b'\xff', b'{', valid+b'{}',
                     bytearray(valid), valid.decode(), b' '*4097,
                     valid[:-1]+b',"sequence":1}',
                     valid.replace(b'128', b'NaN'), b'['*2000+b']'*2000):
            with self.subTest(kind=type(data)), self.assertRaises(store.Refused):
                call.parse_offer(data)
        for sequence in (1, 2**63-1):
            self.assertEqual(call.parse_offer(payload(sequence=sequence,
                                                     request_bytes=2*1024*1024)).sequence, sequence)

    def test_original_replacement_closed_cancelled_and_expired_sources_refuse(self):
        with key_fixture(with_key=False) as (_, profile, _):
            with prepare(profile) as staged:
                work, raw = staged.work, staged.body.expected
                os.rename('request.json', 'original.json', src_dir_fd=work.fd, dst_dir_fd=work.fd)
                work.create_file('request.json', raw)
                with self.assertRaises(store.Refused):
                    staged.offer_frame('original-scope', 1)
                self.assertEqual(work.read_file('original.json'), raw)
                self.assertEqual(work.read_file('request.json'), raw)
            with prepare(profile) as staged:
                staged.close()
                with self.assertRaises(store.Refused):
                    staged.offer_frame('original-scope', 1)
            cancel = threading.Event()
            with prepare(profile, cancel=cancel) as staged:
                cancel.set()
                with self.assertRaises(store.Refused):
                    staged.offer_frame('original-scope', 1)
                staged.check()  # metadata inspection does not renew preparation
            cut = time.monotonic()+0.05
            with prepare(profile, deadline=cut) as staged:
                time.sleep(max(0, cut-time.monotonic())+0.005)
                with self.assertRaises(store.Refused):
                    staged.offer_frame('original-scope', 1)
                staged.check()

    def test_final_original_guard_and_source_check_run_after_encoding(self):
        with key_fixture(with_key=False) as (_, profile, _):
            cancel = threading.Event()
            with prepare(profile, cancel=cancel) as staged:
                encode = call.encode_offer
                def cancelled(*args):
                    value = encode(*args); cancel.set(); return value
                with patch.object(call, 'encode_offer', side_effect=cancelled):
                    with self.assertRaises(store.Refused):
                        staged.offer_frame('original-scope', 1)
            with prepare(profile) as staged:
                work, raw = staged.work, staged.body.expected
                def replaced(*args):
                    value = encode(*args)
                    os.rename('request.json', 'original.json', src_dir_fd=work.fd, dst_dir_fd=work.fd)
                    work.create_file('request.json', raw)
                    return value
                with patch.object(call, 'encode_offer', side_effect=replaced):
                    with self.assertRaises(store.Refused):
                        staged.offer_frame('original-scope', 1)
                self.assertEqual(work.read_file('original.json'), raw)


if __name__ == '__main__':
    unittest.main()
