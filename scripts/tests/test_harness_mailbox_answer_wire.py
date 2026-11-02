import copy
import hashlib
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_mailbox_answer_wire as wire
import harness_private_store as store


def full_answer(): return b'a'+'🙂'.encode()*16383+b'xxx'


def frame(row):
    payload=json.dumps(row,separators=(',',':')).encode('ascii')
    return len(payload).to_bytes(4,'big')+payload


def cross_answer_frames(scope,source,stream,expected):
    result=wire.decode_answer_frames(scope,source,stream)
    actual=hashlib.sha256(result['body']).hexdigest() if result['kind']=='answer' else result['reason']
    if actual!=expected: raise AssertionError('independent answer result changed')
    return b''.join(wire.answer_frames(scope,source,result))


class MailboxAnswerWireControls(unittest.TestCase):
    def test_full_answer_split_utf8_and_named_complete_output_data(self):
        scope='s'*256;source=2**63-1;body=full_answer()
        self.assertEqual(len(body),65536)
        outcome=wire.classify_output(body);frames=wire.answer_frames(scope,source,outcome)
        self.assertEqual(len(frames),44);self.assertEqual(wire.MAX_STREAM_BYTES,180400)
        first=json.loads(frames[0][4:]);chunk=bytes.fromhex(first['data_hex'])
        with self.assertRaises(UnicodeError): chunk.decode('utf-8')
        for value in frames:
            self.assertEqual(int.from_bytes(value[:4],'big'),len(value)-4)
            self.assertLessEqual(len(value)-4,4096)
        self.assertEqual(wire.decode_answer_frames(scope,source,b''.join(frames)),outcome)
        for data,reason in ((b'','empty'),(b'\xff','invalid_utf8'),(b'a\0b','contains_nul'),(b'x'*65537,'too_large')):
            result=wire.classify_output(data)
            self.assertEqual(result,{'kind':'nonpublishable','reason':reason})
            frames=wire.answer_frames(scope,source,result);self.assertEqual(len(frames),1)
            self.assertEqual(wire.decode_answer_frames(scope,source,b''.join(frames)),result)
            self.assertNotIn('data_hex',json.loads(frames[0][4:]))
        exact=wire.classify_output(' \r\n雪\r\n '.encode())
        self.assertEqual(wire.decode_answer_frames(scope,source,b''.join(wire.answer_frames(scope,source,exact))),exact)

    def test_missing_partial_malformed_and_invalid_answer_claims_never_become_known_output(self):
        frames=wire.answer_frames('scope',1,wire.classify_output(full_answer()));first=json.loads(frames[0][4:]);bad=[]
        for field,value in [('protocol',4),('protocol',True),('kind','guest_task_answer'),
                            ('scope_id','private-marker'),('source_sequence',2),('source_sequence',True),
                            ('chunk_sequence',2),('offset',1),('total_bytes',0),('total_bytes',65537),
                            ('data_hex',first['data_hex'][:-1]),('data_hex','AA'+first['data_hex'][2:]),
                            ('extra','private-marker')]:
            row=copy.deepcopy(first);row[field]=value;bad.append(frame(row)+b''.join(frames[1:]))
        for prefix in ('00','ff'):
            row=copy.deepcopy(first);row['data_hex']=prefix+row['data_hex'][2:]
            bad.append(frame(row)+b''.join(frames[1:]))
        payload=b'{"protocol":5,'+frames[0][5:]
        bad.append(len(payload).to_bytes(4,'big')+payload+b''.join(frames[1:]))
        named=wire.answer_frames('scope',1,{'kind':'nonpublishable','reason':'empty'})[0]
        bad += [b'',b'\0\0\0',b'\0\0\0\0',b''.join(frames)[:-1],b''.join(frames[1:]),
                b''.join(frames[::-1]),b''.join(frames)+named,frames[0]+named,named+named,
                b'\0'*(wire.MAX_STREAM_BYTES+1),b'\0\0\x10\x01'+b'x'*4097]
        row=json.loads(named[4:]);row['reason']='private-marker';bad.append(frame(row))
        row=json.loads(named[4:]);row['data_hex']='';bad.append(frame(row))
        for stream in bad:
            with self.subTest(length=len(stream)),self.assertRaises(store.Refused) as caught:
                wire.decode_answer_frames('scope',1,stream)
            self.assertNotIn('private-marker',str(caught.exception))

    def test_context_and_closed_data_encoder_refuse_without_normalization(self):
        value=wire.classify_output(b'answer');good=b''.join(wire.answer_frames('scope',1,value))
        for scope,source in (('',1),('s'*257,1),('bad.scope',1),('雪',1),('scope',0),('scope',True),('scope',2**63)):
            with self.assertRaises(store.Refused): wire.answer_frames(scope,source,value)
            with self.assertRaises(store.Refused): wire.decode_answer_frames(scope,source,good)
        for value in ({'kind':'answer','body':b''},{'kind':'answer','body':b'a\0b'},
                      {'kind':'answer','body':b'\xff'},{'kind':'answer','body':b'x'*65537},
                      {'kind':'nonpublishable','reason':'execution_failed'},{'kind':'answer','body':b'ok','usage':0}):
            with self.assertRaises(store.Refused): wire.answer_frames('scope',1,value)
        for value in (None,'text',bytearray(b'bytes')):
            with self.assertRaises(store.Refused): wire.classify_output(value)


if __name__=='__main__': unittest.main()
