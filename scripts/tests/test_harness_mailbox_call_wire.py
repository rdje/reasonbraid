import json
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_mailbox_call_wire as wire
import harness_private_store as store


def sample():
    return {'protocol': 5, 'kind': 'guest_mailbox_call', 'scope_id': 'original_scope',
            'sequence': 1, 'work': 'target/private/call-1', 'request_bytes': 123,
            'output_tokens': 10, 'request_sha256': 'a' * 64, 'input_sha256': 'b' * 64}


def encoded(value):
    return json.dumps(value, separators=(',', ':')).encode('ascii')


class MailboxCallWireControls(unittest.TestCase):
    def test_encoder_rejects_unbounded_fields_before_json_allocation(self):
        for field in ('scope_id', 'work', 'request_sha256', 'input_sha256', 'extra'):
            with self.subTest(field=field), mock.patch.object(wire.json, 'dumps',
                    side_effect=AssertionError('unbounded JSON encoder reached')):
                with self.assertRaises(store.Refused):
                    wire.call_frame({**sample(), field: 'x' * 1000000})

    def test_bounded_round_trip_and_maximum_labels_are_data_only(self):
        value = sample()
        frame = wire.call_frame(value)
        self.assertEqual(int.from_bytes(frame[:4], 'big'), len(frame) - 4)
        result = wire.parse_call(frame[4:])
        self.assertEqual(result.work, value['work'])
        self.assertEqual(result.input_sha256, value['input_sha256'])
        self.assertNotIn('target/', repr(result))
        maximum = {**value, 'scope_id': 'x' * 256, 'sequence': 8,
                   'request_bytes': 2 * 1024 * 1024, 'output_tokens': 2048}
        raw = encoded(maximum)
        self.assertEqual(wire.parse_call(raw + b' ' * (4096 - len(raw))).sequence, 8)

    def test_closed_fields_duplicates_family_and_numeric_types_refuse(self):
        value = sample()
        raw = encoded(value)
        for field in value:
            changed = value.copy()
            del changed[field]
            with self.subTest(missing=field), self.assertRaises(store.Refused):
                wire.parse_call(encoded(changed))
        for field, replacement in (
            ('protocol', 3), ('protocol', True), ('protocol', 5.0),
            ('kind', 'guest_call'), ('kind', 'guest_mailbox_ready'),
            ('scope_id', ''), ('scope_id', 'x' * 257), ('scope_id', 'private.marker'),
            ('scope_id', '雪'), ('scope_id', 1), ('sequence', 0), ('sequence', 9),
            ('request_bytes', 0), ('request_bytes', 2 * 1024 * 1024 + 1),
            ('output_tokens', 0), ('output_tokens', 2049),
            ('request_sha256', 'A' * 64), ('request_sha256', 'a' * 63),
            ('input_sha256', 'z' * 64), ('input_sha256', None),
        ):
            with self.subTest(field=field, replacement=replacement), self.assertRaises(store.Refused):
                wire.call_frame({**value, field: replacement})
        for field in ('sequence', 'request_bytes', 'output_tokens'):
            for bad in (True, 1.0, '1', None, [], {}):
                with self.subTest(field=field, bad=bad), self.assertRaises(store.Refused):
                    wire.call_frame({**value, field: bad})
        for field in ('budget', 'command', 'script', 'credential', 'token'):
            with self.subTest(extra=field), self.assertRaises(store.Refused) as caught:
                wire.call_frame({**value, field: 'private-marker'})
            self.assertNotIn('private-marker', str(caught.exception))
        for bad in (raw.replace(b'"protocol":5', b'"protocol":5,"protocol":5'),
                    raw.replace(b'"protocol":5', b'"protocol":5,"\\u0070rotocol":5'),
                    raw.replace(b'"sequence":1', b'"sequence":NaN')):
            with self.assertRaises(store.Refused):
                wire.parse_call(bad)

    def test_path_and_raw_extent_refusals(self):
        value = sample()
        for path in ('', '/outside', '../outside', 'target//x', 'target/./x',
                     'target/.git/x', 'target/a b', 'x' * 256, '/'.join(['x'] * 17), 1):
            with self.subTest(path=path), self.assertRaises(store.Refused):
                wire.call_frame({**value, 'work': path})
        raw = encoded(value)
        for bad in (b'', b'[]', b'null', b'{}', b'\xff', bytearray(raw),
                    raw + b' ' * (4097 - len(raw)), b'[' * 1500 + b']' * 1500):
            with self.subTest(length=len(bad)), self.assertRaises(store.Refused):
                wire.parse_call(bad)


if __name__ == '__main__':
    unittest.main()
