"""Strict guest data and actual borrowed isolated framing; no workload process."""
from dataclasses import FrozenInstanceError
import json
import os
from pathlib import Path
import socket
import sys
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_worker as worker
import harness_private_store as store


def offer(**changes):
    return {'protocol': 1, 'kind': 'prepare_guest', 'scope_id': 'original-scope',
            'runtime_profile': 'target/private/runtime.json',
            'artifacts': 'target/private/artifacts', 'port': 12345, 'lifetime_ms': 15000,
            **changes}


def encoded(**changes):
    return json.dumps(offer(**changes), separators=(',', ':')).encode()


class GuestPrepareControls(unittest.TestCase):
    def test_valid_fixed_data_is_immutable_with_private_repr_and_numeric_boundaries(self):
        for port, lifetime in ((1, 1), (65535, 30000)):
            value = worker.parse_offer(encoded(port=port, lifetime_ms=lifetime))
            self.assertEqual((value.scope_id, value.runtime_profile, value.artifacts,
                              value.port, value.lifetime_ms),
                             ('original-scope', 'target/private/runtime.json',
                              'target/private/artifacts', port, lifetime))
            self.assertEqual(repr(value), '<GuestPrepareOffer private configuration labels>')
            with self.assertRaises(FrozenInstanceError):
                value.port = 2
        self.assertEqual(worker.parse_offer(encoded(scope_id='a'*256)).scope_id, 'a'*256)

    def test_unknown_missing_types_selectors_and_noncanonical_paths_refuse(self):
        cases = [('protocol', True), ('protocol', 1.0), ('protocol', 2),
                 ('kind', 'prepare'), ('kind', None), ('scope_id', ''),
                 ('scope_id', 'a'*257), ('scope_id', 'scope.with.dot'),
                 ('scope_id', True), ('runtime_profile', '../profile'),
                 ('runtime_profile', '/absolute'), ('runtime_profile', 'a//b'),
                 ('runtime_profile', 'a/.git/b'), ('runtime_profile', 'a/./b'),
                 ('runtime_profile', 'a/'*16+'b'), ('runtime_profile', 'a'*256),
                 ('runtime_profile', 'é'), ('runtime_profile', None),
                 ('artifacts', offer()['runtime_profile']), ('artifacts', 'a/../b'),
                 ('port', 0), ('port', 65536), ('port', True), ('port', 1.0),
                 ('lifetime_ms', 0), ('lifetime_ms', 30001), ('lifetime_ms', True),
                 ('lifetime_ms', 10**80), ('endpoint', 'https://untrusted.invalid'),
                 ('command', 'untrusted'), ('fd', 3), ('receipt', {'authorized': True})]
        for key, value in cases:
            with self.subTest(field=key, value=value), self.assertRaises(store.Refused):
                worker.parse_offer(encoded(**{key: value}))
        for key in offer():
            value = offer(); del value[key]
            with self.subTest(missing=key), self.assertRaises(store.Refused):
                worker.parse_offer(json.dumps(value).encode())

    def test_malformed_duplicate_nonfinite_and_unbounded_json_refuse(self):
        valid = encoded()
        cases = [b'', b'{}', b'[]', b'null', b'\xff', b'{', valid+b'{}',
                 b' '*4097, bytearray(valid), valid.decode(),
                 valid[:-1]+b',"protocol":1}',
                 valid.replace(b'12345', b'NaN'),
                 b'['*2000+b']'*2000]
        for data in cases:
            with self.subTest(data_type=type(data)), self.assertRaises(store.Refused):
                worker.parse_offer(data)

    def test_actual_anonymous_channel_stays_owned_and_next_bytes_are_not_consumed(self):
        channel, parent = socket.socketpair()
        with channel, parent:
            os.set_inheritable(channel.fileno(), True)
            data = encoded()
            parent.sendall(len(data).to_bytes(4, 'big')+data+b'next')
            value = worker.read_offer(channel, deadline=time.monotonic()+1)
            self.assertEqual(value.scope_id, 'original-scope')
            self.assertFalse(os.get_inheritable(channel.fileno()))
            self.assertFalse(channel.getblocking())
            self.assertGreaterEqual(channel.fileno(), 0)
            self.assertEqual(channel.recv(4), b'next')

    def test_partial_eof_and_invalid_extents_refuse_without_taking_channel(self):
        data = encoded()
        cases = [b'', b'\0\0', len(data).to_bytes(4, 'big')+data[:-1],
                 (0).to_bytes(4, 'big'), (4097).to_bytes(4, 'big'),
                 (2**32-1).to_bytes(4, 'big')]
        for data in cases:
            channel, parent = socket.socketpair()
            with channel, parent, self.subTest(extent=len(data)):
                parent.sendall(data); parent.shutdown(socket.SHUT_WR)
                with self.assertRaises(store.Refused):
                    worker.read_offer(channel, deadline=time.monotonic()+1)
                self.assertGreaterEqual(channel.fileno(), 0)

    def test_absolute_cut_and_wrong_channel_refuse(self):
        channel, parent = socket.socketpair()
        with channel, parent:
            for cut in (True, None, float('nan'), float('inf'), 10**400,
                        time.monotonic()-1, time.monotonic()+10):
                with self.subTest(cut=cut), self.assertRaises(store.Refused):
                    worker.read_offer(channel, deadline=cut)
            cut = time.monotonic()+0.02
            with self.assertRaises(store.Refused):
                worker.read_offer(channel, deadline=cut)
            self.assertGreaterEqual(time.monotonic(), cut)
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as tcp:
            for other in (tcp, channel, None, 0):
                with self.subTest(channel=type(other)), self.assertRaises(store.Refused):
                    worker.read_offer(other, deadline=time.monotonic()+1)


if __name__ == '__main__':
    unittest.main()
