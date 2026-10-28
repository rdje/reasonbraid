"""Data-only source preparation controls; no file/channel/key/query or process."""
import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_source_fixture_offer as source
from harness_fixture_worker import parse_offer as legacy
import harness_private_store as store


def offer():
    return {'protocol': 2, 'kind': 'prepare_source_fixture',
            'fixture': {'protocol': 1, 'kind': 'prepare', 'scope_id': 'original_scope',
                        'call_id': 'original_call', 'profile': 'target/private/provider.json',
                        'work': 'target/private/attempts/call-1', 'port': 12345, 'lifetime_ms': 500},
            'call': {'protocol': 2, 'kind': 'guest_call', 'scope_id': 'original_scope',
                     'sequence': 1, 'work': 'target/private/attempts/call-1',
                     'request_bytes': 123, 'output_tokens': 64, 'request_sha256': 'a'*64}}


def encoded(value):
    return json.dumps(value, separators=(',', ':')).encode('ascii')


class SourceFixtureOfferControls(unittest.TestCase):
    def test_valid_nested_data_exact_scope_work_and_no_legacy_selection(self):
        value = offer(); parsed = source.parse_offer(encoded(value))
        self.assertEqual(parsed.fixture.scope_id, parsed.call.scope_id)
        self.assertEqual(parsed.fixture.work, parsed.call.work)
        self.assertEqual(parsed.fixture.call_id, 'original_call')
        self.assertEqual((parsed.call.sequence, parsed.call.request_bytes), (1, 123))
        self.assertEqual(parsed.call.output_tokens, 64)
        self.assertEqual(parsed.call.request_sha256, 'a'*64)
        self.assertNotIn('original_scope', repr(parsed))
        with self.assertRaises(AttributeError): parsed.call = None
        with self.assertRaises(store.Refused): legacy(encoded(value))
        with self.assertRaises(store.Refused): source.parse_offer(encoded(value['fixture']))
        # A data copy confers no new resource or permission.
        self.assertEqual(copy.copy(parsed), parsed)

    def test_later_ordinals_are_data_for_fresh_one_shot_producers(self):
        for sequence in (2, 8, 2**63-1):
            with self.subTest(sequence=sequence):
                value = offer(); value['call']['sequence'] = sequence
                parsed = source.parse_offer(encoded(value))
                self.assertEqual(parsed.call.sequence, sequence)
                self.assertEqual(parsed.fixture.scope_id, parsed.call.scope_id)
                self.assertEqual(parsed.fixture.work, parsed.call.work)
                self.assertEqual(parsed.fixture.call_id, 'original_call')
                with self.assertRaises(store.Refused): legacy(encoded(value))
                self.assertEqual(copy.copy(parsed), parsed)

    def test_bounded_strict_fields_and_nested_scalar_refusals(self):
        cases = [('protocol', True), ('protocol', 2.0), ('kind', 'prepare'),
                 ('fixture', []), ('call', None), ('descriptor', 1)]
        for name, bad in cases:
            value = offer(); value[name] = bad
            with self.subTest(field=name), self.assertRaises(store.Refused):
                source.parse_offer(encoded(value))
        for section in ('fixture', 'call'):
            value = offer(); value[section]['extra'] = 'foreign'
            with self.assertRaises(store.Refused): source.parse_offer(encoded(value))
            for name in tuple(offer()[section]):
                value = offer(); del value[section][name]
                with self.subTest(section=section, missing=name), self.assertRaises(store.Refused):
                    source.parse_offer(encoded(value))
        for section, name, bad in (
                ('fixture', 'lifetime_ms', True), ('fixture', 'lifetime_ms', 30001),
                ('fixture', 'port', 0), ('fixture', 'profile', '../foreign'),
                ('fixture', 'work', '/outside'), ('fixture', 'scope_id', 'foreign'),
                ('call', 'scope_id', 'foreign'), ('call', 'work', 'target/foreign'),
                ('call', 'sequence', True), ('call', 'sequence', 0),
                ('call', 'sequence', -1), ('call', 'sequence', 2.0),
                ('call', 'sequence', '2'), ('call', 'sequence', 2**63),
                ('call', 'request_bytes', 0), ('call', 'output_tokens', 2049),
                ('call', 'request_sha256', 'A'*64)):
            value = offer(); value[section][name] = bad
            with self.subTest(section=section, field=name, value=bad), self.assertRaises(store.Refused):
                source.parse_offer(encoded(value))
        value = offer(); value['fixture']['profile'] = value['fixture']['work']
        with self.assertRaises(store.Refused): source.parse_offer(encoded(value))
        duplicate = encoded(offer())[:-1]+b',"protocol":2}'
        for payload in (b'', b' '*4097, b'{', b'{"protocol":NaN}', duplicate):
            with self.subTest(payload=payload[:32]), self.assertRaises(store.Refused):
                source.parse_offer(payload)


if __name__ == '__main__':
    unittest.main()
