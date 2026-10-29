"""Pure task answer frames: exact bounds/context/encoding and refusal controls."""
import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_guest_task_answer_wire as wire
import harness_private_store as store

SCOPE = 'original_scope'


class TaskAnswerWireControls(unittest.TestCase):
    def test_empty_opaque_utf8_split_and_maximum_roundtrip(self):
        for data in (b'', ' \n雪\0$(literal) '.encode(), ('a'*1499+'雪').encode(), b'x'*32768):
            frames = wire.frames(SCOPE,7,data)
            self.assertEqual(len(frames),max(1,(len(data)+1499)//1500))
            self.assertLessEqual(len(frames),22)
            actual,total = bytearray(),None
            for index,frame in enumerate(frames):
                self.assertEqual(int.from_bytes(frame[:4],'big'),len(frame)-4)
                self.assertLessEqual(len(frame)-4,4096)
                part,total=wire.parse_chunk(frame[4:],SCOPE,7,index+1,len(actual),total)
                actual.extend(part)
            wire.validate_answer(bytes(actual))
            self.assertEqual(bytes(actual),data)
            self.assertEqual(len(actual),total)

    def test_wrong_family_context_types_fields_extent_and_encoding_refuse(self):
        payload = wire.frames(SCOPE,7,b'answer')[0][4:]
        original = json.loads(payload)
        for key,bad in [('protocol',True),('protocol',3),('kind','guest_task_input'),
            ('scope_id','foreign'),('source_sequence',True),('source_sequence',8),
            ('chunk_sequence',True),('chunk_sequence',2),('offset',True),('offset',1),
            ('total_bytes',True),('total_bytes',32769),('data_hex','A0'),('data_hex','0'),
            ('data_hex',''),('extra',None)]:
            row=copy.deepcopy(original);row[key]=bad
            with self.subTest(key=key),self.assertRaises(store.Refused):
                wire.parse_chunk(json.dumps(row).encode(),SCOPE,7,1,0,None)
        for key in original:
            row=copy.deepcopy(original);del row[key]
            with self.subTest(missing=key),self.assertRaises(store.Refused):
                wire.parse_chunk(json.dumps(row).encode(),SCOPE,7,1,0,None)
        for bad in (b'{"protocol":4,'+payload[1:],b'',b'x'*4097,b'[]',b'null',b'\xff'):
            with self.assertRaises(store.Refused):wire.parse_chunk(bad,SCOPE,7,1,0,None)
        for scope,source,sequence,offset,total in [('foreign',7,1,0,None),
            (SCOPE,True,1,0,None),(SCOPE,7,True,0,None),(SCOPE,7,1,True,None),
            (SCOPE,7,1,0,True),(SCOPE,7,2,0,None),(SCOPE,7,1,0,9)]:
            with self.assertRaises(store.Refused):
                wire.parse_chunk(payload,scope,source,sequence,offset,total)

    def test_changed_total_partial_utf8_extra_empty_and_invalid_context_refuse(self):
        frames=wire.frames(SCOPE,7,('a'*1499+'雪').encode())
        first,total=wire.parse_chunk(frames[0][4:],SCOPE,7,1,0,None)
        with self.assertRaises(store.Refused):wire.validate_answer(first)
        for expected in (None,total+1):
            with self.assertRaises(store.Refused):
                wire.parse_chunk(frames[1][4:],SCOPE,7,2,1500,expected)
        row=json.loads(wire.frames(SCOPE,7,b'')[0][4:]);row.update(chunk_sequence=2,offset=1500)
        with self.assertRaises(store.Refused):
            wire.parse_chunk(json.dumps(row).encode(),SCOPE,7,2,1500,0)
        for scope,source,data in [('',7,b''),('bad scope',7,b''),(SCOPE,0,b''),
            (SCOPE,True,b''),(SCOPE,2**63,b''),(SCOPE,7,b'\xff'),(SCOPE,7,b'x'*32769)]:
            with self.assertRaises(store.Refused):wire.frames(scope,source,data)


if __name__ == '__main__':
    unittest.main()
