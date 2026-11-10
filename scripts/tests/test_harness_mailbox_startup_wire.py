import hashlib
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_mailbox_startup_wire as wire
from harness_mailbox_input_wire import MAX_STREAM_BYTES, decode_input_frames
import harness_private_store as store


def preparation():
    return {'protocol': 5, 'kind': 'prepare_mailbox', 'profile': wire.PROFILE,
            'scope_id': 'original_scope', 'runtime_profile': 'target/operator/runtime.json',
            'artifacts': 'target/operator/artifacts', 'provider_profile': 'target/operator/provider.json',
            'certificate': 'target/operator/certificate.pem', 'host_control_port': 4312,
            'fixture_port': 4313, 'startup_lifetime_ms': 5000, 'call_lifetime_ms': 1000}


def encoded(value):
    return json.dumps(value, separators=(',', ':')).encode('ascii')


def cross_startup(scope, stream, expected_hash):
    """Actual Rust original-bound frame/input -> Python decoder -> Ready DATA."""
    if type(stream) is not bytes or not 4 < len(stream) <= 4 + wire.MAX_FRAME_BYTES + MAX_STREAM_BYTES:
        raise AssertionError('finite complete startup data required')
    length = int.from_bytes(stream[:4], 'big')
    if not 1 <= length <= wire.MAX_FRAME_BYTES or len(stream) < 4 + length:
        raise AssertionError('finite complete startup frame required')
    data = wire.parse_preparation(stream[4:4 + length])
    if data.scope_id != scope or data.startup_lifetime_ms > 5000 or data.call_lifetime_ms > 1000:
        raise AssertionError('original frame scope/lifetime mismatch')
    original = decode_input_frames(scope, stream[4 + length:])
    if hashlib.sha256(original).hexdigest() != expected_hash:
        raise AssertionError('complete original mailbox input changed')
    return wire.readiness_frame(scope)


class MailboxStartupWireControls(unittest.TestCase):
    def test_closed_preparation_bounds_fixed_family_and_data_only_values(self):
        value = preparation()
        raw = encoded(value)
        result = wire.parse_preparation(raw)
        self.assertEqual(result.scope_id, value['scope_id'])
        self.assertEqual(result.runtime_profile, value['runtime_profile'])
        self.assertEqual(result.call_lifetime_ms, 1000)
        self.assertNotIn('target/', repr(result))
        self.assertEqual(wire.parse_preparation(raw + b' ' * (4096 - len(raw))), result)
        for bad in (b'', b'[]', b'null', b'{}', b'\xff', raw + b' ' * (4097 - len(raw)), bytearray(raw)):
            with self.subTest(length=len(bad)), self.assertRaises(store.Refused):
                wire.parse_preparation(bad)
        for key in value:
            bad = value.copy()
            del bad[key]
            with self.subTest(missing=key), self.assertRaises(store.Refused):
                wire.parse_preparation(encoded(bad))
        for key in ('command', 'script', 'budget', 'capture_bytes', 'input_bytes', 'task'):
            bad = {**value, key: 'private-marker'}
            with self.subTest(extra=key), self.assertRaises(store.Refused) as caught:
                wire.parse_preparation(encoded(bad))
            self.assertNotIn('private-marker', str(caught.exception))

    def test_duplicate_type_selector_port_and_lifetime_refusals(self):
        value = preparation()
        raw = encoded(value)
        for bad in (raw.replace(b'"protocol":5', b'"protocol":5,"protocol":5'),
                    raw.replace(b'"protocol":5', b'"protocol":5,"\\u0070rotocol":5'),
                    raw.replace(b'"protocol":5', b'"protocol":NaN'),
                    b'[' * 1500 + b']' * 1500):
            with self.assertRaises(store.Refused):
                wire.parse_preparation(bad)
        for field, replacement in (
            ('protocol', True), ('protocol', 4), ('protocol', 5.0),
            ('kind', 'prepare_guest'), ('profile', 'darwin_arm64_serial_task'),
            ('scope_id', ''), ('scope_id', 'x' * 257), ('scope_id', 'private.marker'),
            ('scope_id', '雪'), ('scope_id', 1),
            ('host_control_port', 0), ('fixture_port', 4312), ('fixture_port', 65536),
            ('fixture_port', True), ('fixture_port', '4313'), ('fixture_port', 4313.0),
            ('startup_lifetime_ms', 0), ('startup_lifetime_ms', 30001),
            ('startup_lifetime_ms', True), ('startup_lifetime_ms', 5000.0),
            ('call_lifetime_ms', 0), ('call_lifetime_ms', 5001), ('call_lifetime_ms', True),
        ):
            with self.subTest(field=field, value=replacement), self.assertRaises(store.Refused):
                wire.parse_preparation(encoded({**value, field: replacement}))
        maximum = {**value, 'scope_id': 'x' * 256, 'startup_lifetime_ms': 30000,
                   'call_lifetime_ms': 30000, 'fixture_port': 65535}
        self.assertEqual(wire.parse_preparation(encoded(maximum)).call_lifetime_ms, 30000)

    def test_paths_and_overlapping_selected_sources_refuse(self):
        value = preparation()
        for field in wire.PATHS:
            for bad in ('', '/outside.json', '../outside.json', 'target//x', 'target/./x',
                        'target/.git/x', 'target/a b', 'x' * 256, '/'.join(['x'] * 17), 1):
                with self.subTest(field=field, value=bad), self.assertRaises(store.Refused):
                    wire.parse_preparation(encoded({**value, field: bad}))
        for left, right in (('artifacts', 'certificate'), ('runtime_profile', 'provider_profile')):
            for bad in (value[right], value[right] + '/child', 'target/operator'):
                with self.subTest(field=left, value=bad), self.assertRaises(store.Refused):
                    wire.parse_preparation(encoded({**value, left: bad}))

    def test_readiness_is_finite_labels_and_no_channel_receipt(self):
        for scope in ('original_scope', 'x' * 256):
            frame = wire.readiness_frame(scope)
            self.assertEqual(int.from_bytes(frame[:4], 'big'), len(frame) - 4)
            self.assertLessEqual(len(frame) - 4, 4096)
            self.assertEqual(json.loads(frame[4:]), {'protocol': 5, 'kind': 'guest_mailbox_ready', 'scope_id': scope})
        for scope in ('', 'x' * 257, 'bad.scope', '雪', None, True):
            with self.assertRaises(store.Refused):
                wire.readiness_frame(scope)


if __name__ == '__main__':
    unittest.main()
