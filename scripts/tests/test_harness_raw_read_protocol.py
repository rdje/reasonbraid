"""Private raw byte/error data grammar, never original child or cleanup proof."""
import errno
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_raw_read_protocol as wire
import harness_private_store as store


class RawReadProtocolControls(unittest.TestCase):
    def test_exact_bounded_request_and_data_EOF_round_trip(self):
        for minimum, maximum in ((1, 1), (1, wire.MAX_READ), (4, 8), (wire.MAX_READ, wire.MAX_READ)):
            self.assertEqual(wire.parse_request(wire.request_frame(minimum, maximum)), (minimum, maximum))
            result = wire.parse_result(wire.result_frame(wire.DATA, b'x'*minimum), minimum, maximum)
            self.assertEqual((result.status, result.data, result.errors), (wire.DATA, b'x'*minimum, ()))
            self.assertEqual(repr(result), '<RawReadResult private untrusted data>')
            result = wire.parse_result(wire.result_frame(wire.EOF, b'x'*(minimum-1)), minimum, maximum)
            self.assertEqual(result.status, wire.EOF)

    def test_wrong_extents_trailing_bytes_types_and_statuses_refuse(self):
        for minimum, maximum in ((True, 2), (1.0, 2), (0, 2), (2, 1), (1, wire.MAX_READ+1)):
            with self.subTest(bounds=(minimum, maximum)), self.assertRaises(store.Refused):
                wire.request_frame(minimum, maximum)
        request = wire.request_frame(4, 8)
        for data in (request[:-1], request+b'x', b'!'+request[1:], bytearray(request)):
            with self.subTest(request=type(data)), self.assertRaises(store.Refused):
                wire.parse_request(data)
        for status, data in ((wire.DATA, b'x'*3), (wire.DATA, b'x'*9), (wire.EOF, b'x'*4)):
            with self.subTest(status=status, length=len(data)), self.assertRaises(store.Refused):
                wire.parse_result(wire.result_frame(status, data), 4, 8)
        frame = wire.result_frame(wire.DATA, b'abcd')
        for data in (frame[:-1], frame+b'x', b'!'+frame[1:], frame[:len(wire.RESULT)]+b'\x05'+frame[len(wire.RESULT)+1:]):
            with self.assertRaises(store.Refused):
                wire.parse_result(data, 4, 8)

    def test_native_causes_groups_context_and_cycles_keep_order_without_truncation(self):
        original = OSError(errno.EIO, 'controlled original receive failure')
        followup = store.Refused('controlled native refusal')
        followup.__cause__ = original
        group = ExceptionGroup('controlled ordered failures', [followup, original])
        payload = wire.error_payload(group)
        records = wire.parse_errors(payload)
        self.assertEqual([row[0] for row in records], ['builtins.OSError', 'harness_private_store.Refused', 'builtins.ExceptionGroup'])
        self.assertEqual(records[0][1], errno.EIO)
        result = wire.parse_result(wire.result_frame(wire.ERROR, payload), 1, 4)
        self.assertEqual(result.errors, records)
        self.assertEqual(result.data, b'')
        original.__context__ = followup  # Same objects, a controlled cycle.
        self.assertEqual(len(wire.parse_errors(wire.error_payload(group))), 3)
        bounded = ExceptionGroup('bounded native failures',
            [OSError(errno.EIO, 'controlled native failure') for _ in range(2*wire.FD_CAP+16)])
        large = wire.error_payload(bounded)
        self.assertLessEqual(len(large), wire.MAX_DIAGNOSTIC)
        self.assertEqual(len(wire.parse_errors(large)), 2*wire.FD_CAP+17)
        with self.assertRaises(store.Refused):
            wire.error_payload(ValueError('x'*129))
        with self.assertRaises(store.Refused):
            wire.error_payload(ExceptionGroup('too many', [ValueError(str(i)) for i in range(wire.MAX_ERRORS)]))
        result = wire.parse_result(wire.result_frame(wire.INCOMPLETE, b''), 1, 4)
        self.assertEqual(result.status, wire.INCOMPLETE)  # Explicitly not complete/data.

    def test_failure_schema_rejects_unknown_duplicate_nested_and_unbounded_data(self):
        valid = {'type': 'builtins.OSError', 'errno': errno.EIO, 'message': 'controlled failure'}
        for changed in ({**valid, 'errno': True}, {**valid, 'type': 'not a type'},
                        {**valid, 'message': 'x'*129}, {**valid, 'fd': 3}):
            with self.assertRaises(store.Refused):
                wire.parse_errors(json.dumps([changed]).encode())
        for data in (b'[]', b'{}', b'null', b'\xff',
                     b'[{"type":"builtins.OSError","errno":5,"errno":6,"message":"x"}]',
                     b'['*1500+b']'*1500, b'x'*(wire.MAX_DIAGNOSTIC+1)):
            with self.assertRaises(store.Refused):
                wire.parse_errors(data)


if __name__ == '__main__':
    unittest.main()
