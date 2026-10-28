"""Strict protocol3 data only; harness_serial_control.py establishes no receipt."""
from dataclasses import FrozenInstanceError
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_serial_control as serial
import harness_guest_call as legacy_call
import harness_guest_notice as legacy_notice
from harness_guest_execution_grant import parse_execution_grant as legacy_execution
import harness_private_store as store
from test_harness_guest_call import labels


def encoded(value):
    return json.dumps(value,separators=(',',':')).encode()


class SerialControlDataControls(unittest.TestCase):
    def test_exact_data_families_immutable_consumed_and_legacy_refusal(self):
        execution=encoded({'protocol':3,'kind':'execute_guest','scope_id':'original-scope'})
        consumed=encoded({'protocol':3,'kind':'source_consumed','scope_id':'original-scope','sequence':1})
        notice=encoded({'protocol':3,'kind':'guest_call_notice','scope_id':'original-scope',
                        'sequence':1,'disposition':'unknown'})
        self.assertEqual(serial.parse_execution_grant(execution),'original-scope')
        data=serial.parse_source_consumed(consumed)
        self.assertEqual((data.scope_id,data.sequence),('original-scope',1))
        with self.assertRaises(FrozenInstanceError): data.sequence=2
        self.assertNotIn('original-scope',repr(data))
        self.assertEqual(serial.parse_notice(notice).disposition,'unknown')
        old=legacy_call.encode_offer('original-scope',1,'target/private/call-1',128,64,'a'*64)
        new=serial._offer_frame(old)
        self.assertEqual(int.from_bytes(new[:4],'big'),len(new)-4)
        self.assertEqual(serial.parse_offer(new[4:]).request_bytes,128)
        for parser,data in ((legacy_execution,execution),(legacy_notice.parse_notice,notice),
                            (legacy_call.parse_offer,new[4:])):
            with self.assertRaises(store.Refused): parser(data)
        with self.assertRaises(store.Refused): serial.parse_offer(old[4:])

    def test_exact_fields_types_signed_bounds_selectors_and_duplicates_refuse(self):
        families=[(serial.parse_execution_grant,{'protocol':3,'kind':'execute_guest',
                   'scope_id':'original-scope'}),
                  (serial.parse_source_consumed,{'protocol':3,'kind':'source_consumed',
                   'scope_id':'original-scope','sequence':1}),
                  (serial.parse_notice,{'protocol':3,'kind':'guest_call_notice',
                   'scope_id':'original-scope','sequence':1,'disposition':'refused'}),
                  (serial.parse_offer,labels(protocol=3))]
        for parser,original in families:
            mutations=[('protocol',2),('protocol',True),('protocol',3.0),('kind','foreign'),
                       ('scope_id','bad.dot'),('scope_id','x'*257),('authorized',True),
                       ('usage',{}),('cleanup',True),('deadline',100),('fd',3)]
            if 'sequence' in original:
                mutations.extend([('sequence',0),('sequence',True),('sequence',1.0),('sequence',2**63)])
            if 'disposition' in original: mutations.append(('disposition','completed'))
            if 'request_bytes' in original:
                mutations.extend([('request_bytes',2*1024*1024+1),('output_tokens',2049),
                                  ('work','../foreign'),('request_sha256','A'*64)])
            for field,value in mutations:
                changed=dict(original);changed[field]=value
                with self.subTest(parser=parser.__name__,field=field),self.assertRaises(store.Refused):
                    parser(encoded(changed))
            for field in original:
                changed=dict(original);del changed[field]
                with self.subTest(missing=field),self.assertRaises(store.Refused): parser(encoded(changed))
            raw=encoded(original)
            for data in (b'',b'null',b'\xff',b' '*4097,raw+b'{}',bytearray(raw),raw.decode(),
                         raw[:-1]+b',"protocol":3}',raw.replace(b'"protocol":3',b'"protocol":NaN')):
                with self.assertRaises(store.Refused): parser(data)
        for frame in (b'',b'\x00'*4,b'\x00\x00\x00\x02{}',b'\x00\x00\x00\x01{}'):
            with self.assertRaises(store.Refused): serial._offer_frame(frame)


if __name__=='__main__': unittest.main()
