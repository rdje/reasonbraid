import copy
import hashlib
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_mailbox_input_wire as wire
from harness_mailbox_input import validate_mailbox
import harness_private_store as store
from test_harness_mailbox_input import sample,encode,check_original_input


def frame(value):
    payload=json.dumps(value,separators=(',',':')).encode('ascii')
    return len(payload).to_bytes(4,'big')+payload


def cross_input_frames(scope,stream,expected_hash):
    """Called by actual Rust producer test; return independent encoded records."""
    original=wire.decode_input_frames(scope,stream)
    if hashlib.sha256(original).hexdigest()!=expected_hash:
        raise AssertionError('cross-reader changed original mailbox input bytes')
    check_original_input(original)
    return b''.join(wire.input_frames(scope,original))


class MailboxInputWireControls(unittest.TestCase):
    def test_full_extent_context_and_exact_alternate_json_reconstruction(self):
        scope='s'*256;data=encode(sample())+b' '*10
        self.assertEqual(len(data),413136)
        frames=wire.input_frames(scope,data)
        self.assertEqual(len(frames),276)
        self.assertEqual(wire.MAX_RECORDS,276)
        self.assertEqual(wire.MAX_STREAM_BYTES,1131600)
        for index,record in enumerate(frames):
            length=int.from_bytes(record[:4],'big')
            self.assertLessEqual(length,4096);self.assertEqual(length,len(record)-4)
            row=json.loads(record[4:]);self.assertEqual(row['offset'],index*1500)
        self.assertEqual(wire.decode_input_frames(scope,b''.join(frames)),data)
        check_original_input(data)
        for scope in ('','s'*257,'bad.scope','雪',None):
            with self.assertRaises(store.Refused): wire.input_frames(scope,data)
            with self.assertRaises(store.Refused): wire.decode_input_frames(scope,b''.join(frames))

    def test_record_refusals_closed_family_order_extent_and_complete_input(self):
        data=encode(sample());frames=wire.input_frames('scope',data)
        first=json.loads(frames[0][4:]);bad=[]
        for field,value in [('protocol',4),('protocol',True),('kind','guest_task_input'),
                            ('scope_id','private-marker'),('sequence',2),('sequence',True),
                            ('offset',1),('total_bytes',0),('total_bytes',413137),
                            ('data_hex',first['data_hex'][:-1]),('data_hex','AA'+first['data_hex'][2:]),
                            ('extra','private-marker')]:
            changed=copy.deepcopy(first);changed[field]=value
            bad.append(frame(changed)+b''.join(frames[1:]))
        changed=copy.deepcopy(first);changed['data_hex']='5b'+changed['data_hex'][2:]
        bad.append(frame(changed)+b''.join(frames[1:])) # Invalid complete JSON after valid record extents.
        payload=b'{"protocol":5,'+frames[0][5:]
        bad.append(len(payload).to_bytes(4,'big')+payload+b''.join(frames[1:]))
        bad += [b'',b'\0\0\0',b'\0\0\0\0',b'\0\0\x10\x01'+b'x'*4097,
                b''.join(frames)[:-1],b''.join(frames[1:]),b''.join(frames[::-1]),
                b''.join(frames)+frames[-1],b'\0'*(wire.MAX_STREAM_BYTES+1)]
        for stream in bad:
            with self.subTest(length=len(stream)),self.assertRaises(store.Refused) as caught:
                wire.decode_input_frames('scope',stream)
            self.assertNotIn('private-marker',str(caught.exception))

    def test_record_values_follow_canonical_producer_vocabulary_without_normalizing(self):
        value=sample();value['command']['input']['body']='small'
        for change in ('missing_reply','fraction','offset','uuid'):
            modified=copy.deepcopy(value)
            if change=='missing_reply':
                modified['command']['input']['kind']='question'
                modified['command']['root']['input_depth']=0
                modified['command']['root']['root_message_id']=modified['command']['input']['message_id']
                del modified['command']['input']['reply_to']
            elif change=='fraction': modified['command']['input']['created_at']='2000-01-01T00:00:00.1Z'
            elif change=='offset': modified['command']['input']['created_at']='2000-01-01T00:00:00+00:00'
            else: modified['command']['command_id']='mbc_ffffffffffff7fff8fffffffffffffff'
            if change in ('missing_reply','fraction'):
                validate_mailbox(encode(modified)) # Accepted general input DATA; stricter record vocabulary below.
            with self.assertRaises(store.Refused): wire.input_frames('scope',encode(modified))
        for data in (b'{}',b'\xff',b'x'*(wire.MAX_MAILBOX_BYTES+1)):
            with self.assertRaises(store.Refused): wire.input_frames('scope',data)


if __name__=='__main__': unittest.main()
