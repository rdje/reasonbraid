"""Adverse protocol2 broker data; no file, child, VM or credential access."""
from dataclasses import FrozenInstanceError
import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_broker as broker
import harness_guest_worker as worker
import harness_private_store as store


def offer():
    return {'protocol': 2, 'kind': 'prepare_guest_broker', 'scope_id': 'original-scope',
            'runtime_profile': 'target/private/runtime.json', 'artifacts': 'target/private/assets',
            'port': 12345, 'lifetime_ms': 15000, 'provider': {
                'profile': 'target/private/provider.json', 'certificate': 'target/private/certificate.pem',
                'port': 23456, 'lifetime_ms': 10000, 'maximum': {
                    'calls': 1, 'input_tokens': 4096, 'output_tokens': 2048,
                    'wall_clock_seconds': 10, 'request_bytes': 2*1024*1024, 'response_bytes': 16384}}}


def encoded(value):
    return json.dumps(value, separators=(',', ':')).encode()


class GuestBrokerDataControls(unittest.TestCase):
    def test_explicit_version_nested_immutable_bounds_and_legacy_refusal(self):
        data = encoded(offer()); value = broker.parse_offer(data)
        self.assertEqual(value.guest.scope_id, 'original-scope')
        self.assertEqual(value.provider.profile, 'target/private/provider.json')
        self.assertEqual(value.provider.certificate, 'target/private/certificate.pem')
        self.assertEqual(value.provider.maximum.request_bytes, 2*1024*1024)
        self.assertEqual(value.provider.maximum.calls, 1)
        for owner, field in ((value, 'guest'), (value.guest, 'port'),
                             (value.provider, 'port'), (value.provider.maximum, 'calls')):
            with self.assertRaises(FrozenInstanceError):
                setattr(owner, field, None)
            self.assertNotIn('private/', repr(owner))
        with self.assertRaises(store.Refused):
            worker.parse_offer(data)
        maximum = offer(); maximum['provider']['maximum']['input_tokens'] = 2**63-1
        self.assertEqual(broker.parse_offer(encoded(maximum)).provider.maximum.input_tokens, 2**63-1)

    def test_unknown_missing_selectors_and_nested_numeric_path_lifetime_data_refuse(self):
        original = offer()
        for path, changes in [
            ((), [('protocol',1),('protocol',True),('kind','prepare_guest'),('scope_id','bad.dot'),
                  ('runtime_profile','../foreign'),('artifacts',original['runtime_profile']),
                  ('port',True),('lifetime_ms',30001),('endpoint','https://foreign.invalid')]),
            (('provider',), [('profile','/absolute'),('profile',None),('certificate','a/.git/b'),
                            ('certificate',original['provider']['profile']),('port',0),('port',65536),
                            ('port',True),('lifetime_ms',0),('lifetime_ms',15001),
                            ('lifetime_ms',True),('lifetime_ms',10001),('fd',3),('model','guest')]),
            (('provider','maximum'), [('calls',2),('input_tokens',0),('output_tokens',True),
                                      ('wall_clock_seconds',0),('request_bytes',2**63),
                                      ('response_bytes',1.0),('authorized',True)]),
        ]:
            for field, bad in changes:
                value = copy.deepcopy(original); target = value
                for part in path:
                    target = target[part]
                target[field] = bad
                with self.subTest(path=path, field=field), self.assertRaises(store.Refused):
                    broker.parse_offer(encoded(value))
            target = original
            for part in path:
                target = target[part]
            for field in target:
                value = copy.deepcopy(original); changed = value
                for part in path:
                    changed = changed[part]
                del changed[field]
                with self.subTest(missing=path+(field,)), self.assertRaises(store.Refused):
                    broker.parse_offer(encoded(value))

    def test_strict_json_extent_duplicate_and_untyped_nested_values_refuse(self):
        valid = encoded(offer())
        for data in (b'', b'{}', b'[]', b'null', b'\xff', b'{', valid+b'{}', b' '*4097,
                     bytearray(valid), valid.decode(), valid[:-1]+b',"protocol":2}',
                     valid.replace(b'"calls":1', b'"calls":1,"calls":1'),
                     valid.replace(b'4096', b'NaN'), b'['*2000+b']'*2000):
            with self.subTest(kind=type(data)), self.assertRaises(store.Refused):
                broker.parse_offer(data)
        for path in ('provider', 'maximum'):
            for bad in (None, [], True, 'labels'):
                value = offer()
                if path == 'provider':
                    value[path] = bad
                else:
                    value['provider'][path] = bad
                with self.subTest(path=path, kind=type(bad)), self.assertRaises(store.Refused):
                    broker.parse_offer(encoded(value))


if __name__ == '__main__':
    unittest.main()
