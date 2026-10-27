"""Untrusted non-success notice labels and original call comparison, not receipts."""
from dataclasses import FrozenInstanceError
import json
from pathlib import Path
import sys
import threading
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_notice as notice
import harness_private_store as store
from harness_guest_broker_call import GuestBrokerCall
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import prepare, sources
from test_harness_provider_credentials import frame


def message(**changes):
    return {'protocol':2,'kind':'guest_call_notice','scope_id':'original-scope',
            'sequence':1,'disposition':'refused',**changes}


def encoded(**changes):
    return json.dumps(message(**changes),separators=(',',':')).encode()


class GuestNoticeControls(unittest.TestCase):
    def test_fixed_dispositions_and_boundaries_are_immutable_private_data(self):
        for disposition in ('refused','unknown'):
            value = notice.parse_notice(encoded(disposition=disposition))
            self.assertEqual((value.scope_id,value.sequence,value.disposition),
                             ('original-scope',1,disposition))
            self.assertEqual(repr(value),'<GuestCallNotice private reply labels>')
            with self.assertRaises(FrozenInstanceError):
                value.disposition = 'completed'
        value = notice.parse_notice(encoded(scope_id='a'*256,sequence=2**63-1))
        self.assertEqual(value.sequence,2**63-1)

    def test_hostile_fields_types_json_and_success_or_usage_claims_refuse(self):
        for field,bad in [('protocol',1),('protocol',True),('protocol',2.0),('kind','dispatch'),
                          ('scope_id',''),('scope_id','bad.dot'),('scope_id','a'*257),
                          ('sequence',0),('sequence',-1),('sequence',True),('sequence',1.0),
                          ('sequence',2**63),('disposition','completed'),('disposition','unused'),
                          ('disposition',None),('usage',{'input_tokens':1}),('response',b'body'.decode()),
                          ('authorized',True),('call_id','invented')]:
            with self.subTest(field=field,bad=bad),self.assertRaises(store.Refused):
                notice.parse_notice(encoded(**{field:bad}))
        for field in message():
            value = message(); del value[field]
            with self.subTest(missing=field),self.assertRaises(store.Refused):
                notice.parse_notice(json.dumps(value).encode())
        raw = encoded()
        for value in (b'',b'{}',b'[]',b'null',b'\xff',b'{',raw+b'{}',b' '*4097,
                      bytearray(raw),raw.decode(),raw[:-1]+b',"sequence":1}',
                      raw.replace(b'"sequence":1',b'"sequence":NaN'),b'['*2000+b']'*2000):
            with self.subTest(kind=type(value)),self.assertRaises(store.Refused):
                notice.parse_notice(value)

    def test_original_call_label_comparison_survives_close_without_consuming_or_releasing_state(self):
        with sources() as (value,_,_,_):
            configure(value); cancel = threading.Event()
            with prepare(value,cancel=cancel.is_set) as inputs:
                send(inputs,frame(inputs.profile))
                call = GuestBrokerCall(inputs,1)
                try:
                    data = encoded(scope_id=inputs.offer.guest.scope_id)
                    parsed = call.parse_notice(data)
                    self.assertEqual(parsed.disposition,'refused')
                    self.assertFalse(call._publication_attempted)
                    call.check_preparation()
                    for changes in ({'scope_id':'foreign'},{'sequence':2}):
                        with self.assertRaises(store.Refused):
                            call.parse_notice(encoded(**changes))
                    call.close()
                    self.assertEqual(call.parse_notice(data),parsed)
                finally:
                    call.close()
            self.assertEqual(call.parse_notice(data),parsed)  # immutable comparison only


if __name__ == '__main__':
    unittest.main()
