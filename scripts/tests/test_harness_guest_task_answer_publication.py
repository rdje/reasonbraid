"""Controlled cleaned publisher guards/order/once; native task owns origin proof."""
from contextlib import contextmanager
import json
import socket
from pathlib import Path
import sys
import threading
import time
from types import SimpleNamespace
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from harness_guest_broker_execution import GuestBrokerExecution
import harness_private_store as store
from test_harness_guest_task_answer import console, events, result


@contextmanager
def publisher(text='opaque 雪\n\0', task=True):
    # Native local streams and controlled publisher fields exercise data/guard
    # behavior only. They establish no original Node or cleanup proof.
    parent_channel, peer = socket.socketpair()
    parent_channel.setblocking(False);peer.setblocking(False)
    inputs = SimpleNamespace(_closed=True, _deadline=time.monotonic()+2,
        _guest=SimpleNamespace(_closed=True,_task_input=object() if task else None),
        _serial_startup=object() if task else None, _reader=object(),
        offer=SimpleNamespace(guest=SimpleNamespace(scope_id='original_scope')))
    delivery = SimpleNamespace(require_original=lambda *args:None)
    call = SimpleNamespace(_inputs=inputs,_closed=True,_response_delivered=True,
                           response_delivery=delivery,_sequence=7)
    exchange = SimpleNamespace(call=call,_closed=True,error=None,notice=None,reply=object())
    turn = SimpleNamespace(exchange=exchange,exchanges=(exchange,),_closed=True,
        _thread=SimpleNamespace(ident=1,is_alive=lambda:False),error=None,_serial=True)
    parent = SimpleNamespace(_lock=threading.RLock(),_retired=((exchange,object()),),channel=parent_channel)
    owner = object.__new__(GuestBrokerExecution)
    for key,value in dict(_lock=threading.RLock(),_inputs=inputs,_parent=parent,_turn=turn,
        _attempted=True,_closed=True,_running_thread=None,_result=result(console(events(text))),
        _vm_error=None,_errors=[],_observation_attempted=False).items():
        object.__setattr__(owner,key,value)
    try:
        yield owner,peer
    finally:
        parent_channel.close();peer.close()


def read_frame(peer):
    cut=time.monotonic()+1
    def exact(size):
        data=bytearray()
        while len(data)<size:
            if time.monotonic()>=cut:raise AssertionError('publication test deadline')
            try:part=peer.recv(size-len(data))
            except BlockingIOError:continue
            if not part:raise AssertionError('partial publication')
            data.extend(part)
        return bytes(data)
    return json.loads(exact(int.from_bytes(exact(4),'big')))


class TaskAnswerPublicationControls(unittest.TestCase):
    def test_task_answer_precedes_lifecycle_with_empty_and_opaque_exact_bytes_once(self):
        for text in ('','opaque 雪\n\0'):
            with publisher(text) as (owner,peer):
                owner.publish_observation()
                chunk,observed=read_frame(peer),read_frame(peer)
                self.assertEqual(chunk['kind'],'guest_task_answer')
                self.assertEqual(chunk['source_sequence'],7)
                self.assertEqual(bytes.fromhex(chunk['data_hex']),text.encode())
                self.assertEqual(chunk['total_bytes'],len(text.encode()))
                self.assertEqual(observed['kind'],'guest_execution_observed')
                self.assertEqual(observed['protocol'],3)
                with self.assertRaises(store.Refused):owner.publish_observation()

    def test_ordinary_serial_keeps_lifecycle_only(self):
        with publisher(task=False) as (owner,peer):
            owner.publish_observation()
            self.assertEqual(read_frame(peer)['kind'],'guest_execution_observed')

    def test_missing_retirement_cleanup_invalid_answer_and_expired_cut_consume_claim(self):
        for case in ('retirement','cleanup','answer','cut'):
            with self.subTest(case=case),publisher() as (owner,peer):
                if case=='retirement':owner._parent._retired=()
                if case=='cleanup':owner._inputs._guest._closed=False
                if case=='answer':object.__setattr__(owner,'_result',result(b'missing CLI data'))
                if case=='cut':owner._inputs._deadline=time.monotonic()-1
                with self.assertRaises(store.Refused):owner.publish_observation()
                self.assertTrue(owner._observation_attempted)
                with self.assertRaises(store.Refused):owner.publish_observation()
                with self.assertRaises(BlockingIOError):peer.recv(1)


if __name__ == '__main__':
    unittest.main()
