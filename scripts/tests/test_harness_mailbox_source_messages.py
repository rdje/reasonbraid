"""Strict source message DATA controls; no pipes/children/Node grant exercised."""
import copy
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_mailbox_source_messages as wire
import harness_private_store as store
from test_harness_mailbox_call_wire import sample

FAMILIES = ((wire.READY,wire.ready_frame,wire.parse_ready),
    (wire.DISPATCH,wire.dispatch_frame,wire.parse_dispatch),
    (wire.RESPONSE,wire.response_frame,wire.parse_response),
    (wire.COMPLETED,wire.completed_frame,wire.parse_completed))


def value(kind):
    result = {'protocol':5,'kind':kind,'call':sample(),'response_bytes':wire.MAX_RESPONSE_BYTES}
    if kind in (wire.RESPONSE,wire.COMPLETED):
        result['response_sha256'] = 'c'*64
    if kind == wire.COMPLETED:
        result.update(calls=1, input_tokens=None, output_tokens=wire.MAX_COUNT)
    return result


def encoded(value):
    return json.dumps(value, separators=(',', ':')).encode('ascii')


class MailboxSourceMessageControls(unittest.TestCase):
    def test_closed_families_round_trip_full_call_limits_and_immutable_data(self):
        for kind,encode,parse in FAMILIES:
            with self.subTest(kind=kind):
                original = value(kind)
                original['call'].update(sequence=8, request_bytes=2*1024*1024, output_tokens=2048,
                    scope_id='x'*256)
                frame = encode(original)
                self.assertEqual(int.from_bytes(frame[:4],'big'),len(frame)-4)
                result = parse(frame[4:])
                self.assertEqual(parse(frame[4:]+b' '*(wire.MAX_FRAME_BYTES-len(frame)+4)),result)
                self.assertEqual(result.call.sequence,8)
                self.assertEqual(result.call.request_bytes,2*1024*1024)
                self.assertEqual(result.response_bytes,2*1024*1024)
                self.assertEqual(copy.copy(result),result)
                self.assertNotIn('target/',repr(result))
                with self.assertRaises(AttributeError): result.response_bytes = 1
                for other,_,other_parse in FAMILIES:
                    if other != kind:
                        with self.assertRaises(store.Refused): other_parse(frame[4:])
        for input_count,output_count in ((None,None),(0,0),(wire.MAX_COUNT,wire.MAX_COUNT)):
            original = value(wire.COMPLETED)
            original.update(input_tokens=input_count,output_tokens=output_count)
            result = wire.parse_completed(wire.completed_frame(original)[4:])
            self.assertEqual((result.calls,result.input_tokens,result.output_tokens),(1,input_count,output_count))

    def test_missing_extra_duplicate_numeric_digest_and_nested_call_faults_refuse(self):
        for kind,encode,parse in FAMILIES:
            original = value(kind)
            changes = [('protocol',True),('protocol',5.0),('protocol',1),('kind','ready'),
                ('response_bytes',True),('response_bytes',0),('response_bytes',wire.MAX_RESPONSE_BYTES+1),
                ('call',None),('call',{}),('deadline',1),('credential','private-marker')]
            if kind in (wire.READY,wire.DISPATCH): changes.append(('response_bytes',1))
            if kind in (wire.RESPONSE,wire.COMPLETED):
                changes += [('response_sha256','A'*64),('response_sha256','a'*63),('response_sha256',True)]
            if kind == wire.COMPLETED:
                changes += [('calls',True),('calls',0),('calls',2)]
                changes += [(field,bad) for field in ('input_tokens','output_tokens')
                    for bad in (True,-1,1.0,'1',wire.MAX_COUNT+1)]
            for field,bad in changes:
                with self.subTest(kind=kind,field=field,bad=bad),self.assertRaises(store.Refused):
                    encode({**original,field:bad})
            for field in original:
                changed = original.copy(); changed.pop(field)
                with self.assertRaises(store.Refused): parse(encoded(changed))
            for field,bad in (('sequence',9),('request_bytes',True),('output_tokens',2049),
                    ('work','../outside'),('input_sha256','z'*64)):
                changed = copy.deepcopy(original);changed['call'][field] = bad
                with self.assertRaises(store.Refused):encode(changed)
            raw = encoded(original)
            for bad in (raw.replace(b'"protocol":5',b'"protocol":5,"\\u0070rotocol":5',1),
                    raw.replace(b'"sequence":1',b'"sequence":1,"sequence":1'),
                    b'[]',b'{}',b'\xff',b'['*1500+b']'*1500,bytearray(raw),
                    raw+b' '*(wire.MAX_FRAME_BYTES+1-len(raw))):
                with self.assertRaises(store.Refused):parse(bad)

    def test_unbounded_outer_and_call_fields_refuse_before_json_encoding(self):
        for kind,encode,_ in FAMILIES:
            changes = [('extra','x'*1000000)]
            if kind in (wire.RESPONSE,wire.COMPLETED): changes.append(('response_sha256','x'*1000000))
            if kind == wire.COMPLETED:changes.append(('input_tokens',10**10000))
            for field,bad in changes:
                with patch.object(wire.json,'dumps',side_effect=AssertionError('unbounded JSON reached')):
                    with self.assertRaises(store.Refused):encode({**value(kind),field:bad})
            changed = value(kind);changed['call']['work'] = 'x'*1000000
            with patch.object(wire.json,'dumps',side_effect=AssertionError('unbounded Call JSON reached')):
                with self.assertRaises(store.Refused):encode(changed)


if __name__ == '__main__':
    unittest.main()
