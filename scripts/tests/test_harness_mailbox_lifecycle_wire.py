"""Strict lifecycle snapshot DATA and independent Rust byte interchange."""
import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_mailbox_lifecycle_wire as wire
import harness_private_store as store


def sample(scope='scope'):
    return {'protocol':5,'kind':'guest_mailbox_lifecycle','scope_id':scope,
        'source_sequence':1,'vm_thread':'joined','call_flow_completed':True,
        'answer_published':True,'failure_observed':False,'work_stopped':False,
        'capture':{'child_exit':0,'outcome':'completed','direct_child_reaped':True,
            'group_signals_confirmed':True,'output_complete':True,'final_cpu_observed':True,
            'input_and_boot_reverified':True}}


def framed(value):
    payload=json.dumps(value,separators=(',',':')).encode('ascii')
    return len(payload).to_bytes(4,'big')+payload


def cross_lifecycle_frames(scope,stream):
    cursor=0;result=[]
    while cursor<len(stream):
        size=int.from_bytes(stream[cursor:cursor+4],'big')
        end=cursor+size+4
        data=wire.parse_lifecycle_frame(scope,stream[cursor:end])
        result.append(wire.lifecycle_frame(data.as_value()));cursor=end
        assert len(result)<=32
    assert cursor==len(stream) and result
    return b''.join(result)


class MailboxLifecycleWireControls(unittest.TestCase):
    def test_asof_capture_thread_stop_and_failure_facts_stay_separate(self):
        row=sample('s'*256)
        data=wire.parse_lifecycle_frame(row['scope_id'],wire.lifecycle_frame(row))
        self.assertEqual(data.as_value(),row)
        self.assertEqual((wire.MAX_FRAME_BYTES,wire.MAX_STREAM_BYTES),(1024,1028))
        self.assertLess(len(wire.lifecycle_frame(row)),1028)
        # Historical full send can coexist with a later fault/stop. No success
        # or known-unused conclusion follows from either observation.
        row['failure_observed']=row['work_stopped']=True
        self.assertEqual(wire.parse_lifecycle_frame(row['scope_id'],wire.lifecycle_frame(row)).as_value(),row)
        for state in sorted(wire.THREAD_STATES):
            empty=sample();empty.update(source_sequence=None,vm_thread=state,call_flow_completed=False,
                                       answer_published=False,capture=None,failure_observed=True,work_stopped=True)
            self.assertEqual(wire.parse_lifecycle_frame('scope',wire.lifecycle_frame(empty)).as_value(),empty)
        for outcome in sorted(wire.OUTCOMES):
            row=sample();row['answer_published']=False
            row['capture'].update(outcome=outcome,child_exit=-9,output_complete=False,
                                  final_cpu_observed=False,input_and_boot_reverified=False)
            self.assertEqual(wire.parse_lifecycle_frame('scope',wire.lifecycle_frame(row)).as_value(),row)
        for exit_code in (-2**31,2**31-1):
            row=sample();row.update(answer_published=False,source_sequence=8);row['capture']['child_exit']=exit_code
            self.assertEqual(wire.parse_lifecycle_frame('scope',wire.lifecycle_frame(row)).as_value(),row)

    def test_closed_fields_exact_types_required_nulls_and_relationships(self):
        rows=[];original=sample()
        for name in original:
            row=copy.deepcopy(original);del row[name];rows.append(row)
        mutations=[('protocol',True),('protocol',5.0),('protocol',4),('kind',{'guest_mailbox_lifecycle':None}),
            ('kind','guest_task_lifecycle'),('scope_id',''),('scope_id','s'*257),('scope_id','雪'),
            ('scope_id','scope\n'),('source_sequence',True),('source_sequence',0),('source_sequence',9),
            ('source_sequence',None),('source_sequence',1.0),('vm_thread',{'joined':None}),
            ('vm_thread','unknown'),('vm_thread','not_attempted'),('capture',None),
            ('call_flow_completed',False),('extra','private_marker')]
        mutations.extend((name,value) for name in wire.FLAGS for value in (0,1,None,'true'))
        for name,value in mutations:
            row=copy.deepcopy(original);row[name]=value;rows.append(row)
        for name in original['capture']:
            row=copy.deepcopy(original);del row['capture'][name];rows.append(row)
        for name,value in [('child_exit',True),('child_exit',0.0),('child_exit',2**31),
            ('child_exit',-2**31-1),('child_exit',1),('outcome',{'completed':None}),
            ('outcome','private_marker'),('outcome','child_failed'),('extra','private_marker')]:
            row=copy.deepcopy(original);row['capture'][name]=value;rows.append(row)
        for name in wire.CAPTURE_FLAGS:
            for value in (False,1,None):
                row=copy.deepcopy(original);row['capture'][name]=value;rows.append(row)
        empty=sample();empty.update(source_sequence=None,vm_thread='not_created',call_flow_completed=False,
                                    answer_published=False,capture=None)
        for nullable in ('source_sequence','capture'):
            row=copy.deepcopy(empty);del row[nullable];rows.append(row)
        for row in rows:
            with self.subTest(row=row):
                for function in (lambda:wire.lifecycle_frame(row),
                                 lambda:wire.parse_lifecycle_frame('scope',framed(row))):
                    with self.assertRaises(store.Refused) as caught:function()
                    self.assertEqual(str(caught.exception),wire.REFUSAL)
        # Partial capture observations can complete the local Call scope while
        # remaining ineligible for a published answer.
        row=sample();row['answer_published']=False;row['capture']['output_complete']=False
        self.assertTrue(wire.parse_lifecycle_frame('scope',wire.lifecycle_frame(row)).call_flow_completed)

    def test_complete_finite_frame_refuses_duplicates_extra_bytes_and_wrong_context(self):
        row=sample();good=wire.lifecycle_frame(row);payload=good[4:]
        duplicate=b'{"protocol":5,'+payload[1:]
        nested=payload.replace(b'"child_exit":0',b'"child_exit":0,"child_exit":0')
        nonfinite=payload.replace(b'"child_exit":0',b'"child_exit":NaN')
        bad=[b'',b'\0'*3,b'\0'*4,good[:-1],good+b'x',good+good,
             (1025).to_bytes(4,'big')+b' '*1025,b'\xff'*4,b'\x00\x00\x00\x01{']
        bad.extend(len(value).to_bytes(4,'big')+value for value in (duplicate,nested,nonfinite,b'\xff'))
        for stream in bad:
            with self.assertRaises(store.Refused) as caught:wire.parse_lifecycle_frame('scope',stream)
            self.assertEqual(str(caught.exception),wire.REFUSAL)
        padded=payload+b' '*(1024-len(payload))
        self.assertEqual(wire.parse_lifecycle_frame('scope',(1024).to_bytes(4,'big')+padded).as_value(),row)
        with self.assertRaises(store.Refused):
            wire.parse_lifecycle_frame('scope',(1025).to_bytes(4,'big')+padded+b' ')
        for scope in ('other','','s'*257,'scope\n','雪',None):
            with self.assertRaises(store.Refused):wire.parse_lifecycle_frame(scope,good)
        data=wire.parse_lifecycle_frame('scope',good)
        self.assertNotIn('scope',repr(data));self.assertNotIn('completed',repr(data.capture))
        copied=data.as_value();copied['capture']['outcome']='private_marker'
        self.assertEqual(data.capture.outcome,'completed')
        with self.assertRaises(AttributeError):data.answer_published=False


if __name__=='__main__':unittest.main()
