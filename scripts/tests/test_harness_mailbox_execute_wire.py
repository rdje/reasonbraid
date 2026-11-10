import json
from pathlib import Path
import sys
import unittest
from unittest import mock
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_mailbox_execute_wire as wire
import harness_private_store as store

def sample():
    return {'protocol':5, 'kind':'guest_mailbox_execute', 'scope_id':'original_scope', 'input_sha256':'a'*64}
def encoded(value):
    return json.dumps(value,separators=(',',':')).encode('ascii')

class MailboxExecutionDataControls(unittest.TestCase):
    def test_closed_round_trip_and_bounded_labels_are_data_only(self):
        value=sample();frame=wire.execution_frame(value)
        self.assertEqual(int.from_bytes(frame[:4],'big'),len(frame)-4)
        result=wire.parse_execution(frame[4:]);self.assertEqual(result.scope_id,value['scope_id'])
        self.assertEqual(result.input_sha256,value['input_sha256']);self.assertNotIn(value['scope_id'],repr(result))
        maximum={**value,'scope_id':'x'*256};raw=encoded(maximum)
        self.assertEqual(wire.parse_execution(raw+b' '*(4096-len(raw))).scope_id,maximum['scope_id'])
    def test_types_fields_families_duplicates_and_private_selectors_refuse(self):
        value=sample()
        for field in value:
            changed=value.copy();del changed[field]
            with self.subTest(missing=field),self.assertRaises(store.Refused):wire.execution_frame(changed)
        for field,bad in [('protocol',True),('protocol',5.0),('protocol',3),('kind','guest_mailbox_ready'),
                ('scope_id',''),('scope_id','x'*257),('scope_id','scope.with.dot'),('scope_id','雪'),
                ('input_sha256','A'*64),('input_sha256','a'*63),('input_sha256',None)]:
            with self.subTest(field=field,bad=bad),self.assertRaises(store.Refused):wire.execution_frame({**value,field:bad})
        for field in ('command','script','credential','deadline','budget','source'):
            with self.subTest(extra=field),self.assertRaises(store.Refused):wire.execution_frame({**value,field:'private-marker'})
        raw=encoded(value)
        for bad in (raw.replace(b'"protocol":5',b'"protocol":5,"protocol":5'),raw.replace(b'"protocol":5',b'"protocol":5,"\\u0070rotocol":5')):
            with self.assertRaises(store.Refused):wire.parse_execution(bad)
    def test_raw_extent_type_and_depth_refuse(self):
        raw=encoded(sample())
        for bad in (b'',b'[]',b'null',b'{}',b'\xff',bytearray(raw),raw+b' '*(4097-len(raw)),b'['*1500+b']'*1500):
            with self.subTest(length=len(bad)),self.assertRaises(store.Refused):wire.parse_execution(bad)
    def test_unbounded_labels_refuse_before_json_encoder(self):
        for field in ('scope_id','input_sha256','extra'):
            with self.subTest(field=field),mock.patch.object(wire.json,'dumps',side_effect=AssertionError('unbounded encoder reached')):
                with self.assertRaises(store.Refused):wire.execution_frame({**sample(),field:'x'*1000000})

if __name__=='__main__':unittest.main()
