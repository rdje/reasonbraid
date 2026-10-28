"""Strict family/bounds controls for harness_serial_broker.py; no runtime work."""
import copy
from dataclasses import FrozenInstanceError
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_broker as legacy
import harness_guest_worker as guest
import harness_private_store as store
import harness_serial_broker as serial
from test_harness_guest_broker import offer, encoded


def serial_offer():
    value = offer()
    value.update(protocol=3, kind='prepare_guest_serial_broker')
    return value


class SerialBrokerDataControls(unittest.TestCase):
    def test_explicit_family_preserves_immutable_one_call_policy_and_ready_scope(self):
        data = encoded(serial_offer())
        parsed = serial.parse_offer(data)
        self.assertEqual(parsed.guest.scope_id, 'original-scope')
        self.assertEqual(parsed.provider.maximum.calls, 1)
        self.assertEqual(parsed.provider.maximum.request_bytes, 2*1024*1024)
        self.assertEqual(parsed.provider.lifetime_ms, 10000)
        with self.assertRaises(FrozenInstanceError): parsed.provider.maximum.calls = 2
        for parser in (legacy.parse_offer, guest.parse_offer):
            with self.assertRaises(store.Refused): parser(data)
        with self.assertRaises(store.Refused): serial.parse_offer(encoded(offer()))
        frame = serial.ready_frame(parsed.guest.scope_id)
        self.assertEqual(int.from_bytes(frame[:4], 'big'), len(frame)-4)
        self.assertEqual(json.loads(frame[4:]), {'protocol':3,
            'kind':'guest_serial_broker_ready','scope_id':'original-scope'})
        self.assertNotIn('original-scope', repr(parsed))

    def test_strict_fields_numeric_bounds_extents_and_no_selectors(self):
        original = serial_offer()
        for path, changes in [
            ((), [('protocol',2),('protocol',True),('protocol',3.0),
                  ('kind','prepare_guest_broker'),('scope_id','bad.dot'),
                  ('runtime_profile','../foreign'),('lifetime_ms',30001),
                  ('fd',3),('capacity',8),('command','foreign'),('authorized',True)]),
            (('provider',), [('profile','/absolute'),('port',True),('lifetime_ms',15001)]),
            (('provider','maximum'), [('calls',2),('calls',True),('input_tokens',0),
                                      ('output_tokens',2**63),('response_bytes',1.0)]),
        ]:
            for field, bad in changes:
                value = copy.deepcopy(original)
                target = value
                for name in path: target = target[name]
                target[field] = bad
                with self.subTest(path=path,field=field), self.assertRaises(store.Refused):
                    serial.parse_offer(encoded(value))
        for field in original:
            value = copy.deepcopy(original)
            del value[field]
            with self.subTest(missing=field), self.assertRaises(store.Refused):
                serial.parse_offer(encoded(value))
        valid = encoded(original)
        for payload in (b'', b'{}', b'null', b'\xff', b' '*4097, valid+b'{}',
                        bytearray(valid), valid.decode(), valid[:-1]+b',"protocol":3}',
                        valid.replace(b'"calls":1',b'"calls":1,"calls":1'),
                        valid.replace(b'4096',b'NaN')):
            with self.subTest(payload=type(payload)), self.assertRaises(store.Refused):
                serial.parse_offer(payload)
        for scope in ('', 'bad.dot', 'x'*257, 1, True, None):
            with self.subTest(scope=scope), self.assertRaises(store.Refused):
                serial.ready_frame(scope)


if __name__ == '__main__':
    unittest.main()
