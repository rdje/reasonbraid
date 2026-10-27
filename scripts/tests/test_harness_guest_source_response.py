"""Actual source/key/socket custody; producer/runtime/issuer evidence simulated."""
import copy
from contextlib import contextmanager, nullcontext
import json
import os
from pathlib import Path
import pickle
import socket
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from harness_guest_call import parse_offer
from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_input_sender import GuestInputSender
import harness_guest_source_response as module
import harness_private_store as store
import harness_provider_fixture as transport
from test_harness_fixture_worker import completed_result
from test_harness_guest_input_capsule import pair
from test_harness_guest_input_sender import original
from test_harness_guest_input_match import key,session,synthetic_runtimes
from test_harness_worker_control import read


@contextmanager
def bound(*, response=True):
    with original() as (call,inputs,_),pair() as (bridge,channel),synthetic_runtimes():
        offer = parse_offer(call.offer_frame()[4:])
        receiver = GuestInputReceiver(channel,deadline=inputs._deadline)
        GuestInputSender(call,bridge).publish()
        operation = receiver.receive_for_response if response else receiver.receive
        with operation() as capsule:
            key(inputs._profile)
            with session(inputs,capsule,offer) as owned:
                yield receiver,capsule,owned,bridge,inputs


def completed(owned):
    with patch.object(transport,'dispatch_completed',side_effect=lambda *args:completed_result(args[0])):
        return owned.call.dispatch_completed()


def receive(bridge):
    bridge.settimeout(2)
    metadata = json.loads(read(bridge,int.from_bytes(read(bridge,4),'big')))
    body = read(bridge,metadata['response_bytes'])
    if bridge.recv(1) != b'':
        raise AssertionError('one response EOF required')
    return metadata,body


class GuestSourceResponseControls(unittest.TestCase):
    def test_original_response_sends_after_cleanup_once_without_key_or_session_retention(self):
        with bound() as (receiver,capsule,owned,bridge,inputs):
            result = completed(owned)
            expected = result[0].response_body_for(owned.request)
            owner = receiver.prepare_response(owned,result)
            key_fd,leases = owned.lease.fd,capsule._fds
            owned.close();capsule.close()
            for fd in (key_fd,*leases):
                with self.assertRaises(OSError): os.fstat(fd)
            self.assertIsNone(owner.send())
            metadata,body = receive(bridge)
            self.assertEqual(body,expected)
            self.assertEqual(metadata,{'protocol':2,'kind':'guest_source_response',
                'scope_id':capsule.scope_id,'sequence':capsule.sequence,'response_bytes':len(expected)})
            self.assertTrue(owner._sent)
            self.assertIs(owner._receiver,receiver)
            self.assertNotIn('response.completed',repr(owner))
            self.assertFalse(any(getattr(owner,name) is owned or getattr(owner,name) is owned.lease
                                 for name in owner.__slots__))
            for action in (lambda:copy.copy(owner),lambda:copy.deepcopy(owner),
                           lambda:pickle.dumps(owner),lambda:module.GuestSourceResponse()):
                with self.assertRaises(TypeError): action()
            with self.assertRaises(store.Refused): owner.send()
            self.assertGreater(os.fstat(receiver._channel.fileno()).st_ino,0)

    def test_unconsumed_closed_legacy_and_forged_inputs_refuse_without_response(self):
        for failure in ('unused','closed','legacy','forged','foreign_request'):
            with self.subTest(failure=failure),bound(response=failure!='legacy') as (receiver,capsule,owned,bridge,inputs):
                result = completed_result(owned.lease) if failure == 'unused' else completed(owned)
                if failure == 'closed': owned.close()
                elif failure == 'forged': result = ({'body':b'forged'}, {})
                elif failure == 'foreign_request':
                    offer = owned._call_offer
                    with session(inputs,capsule,offer) as other:
                        result = completed(other)
                with self.assertRaises(store.Refused): receiver.prepare_response(owned,result)
                self.assertTrue(receiver._response_attempted)
                bridge.settimeout(2);self.assertEqual(bridge.recv(1),b'')
                with self.assertRaises(store.Refused): receiver.prepare_response(owned,result)

    def test_repeated_preparation_refuses_without_replacing_original_owner(self):
        with bound() as (receiver,capsule,owned,bridge,inputs):
            result = completed(owned);owner = receiver.prepare_response(owned,result)
            with self.assertRaises(store.Refused): receiver.prepare_response(owned,result)
            self.assertIs(owner._receiver,receiver)
            self.assertIs(receiver._response_capsule,capsule)
            bridge.settimeout(2);self.assertEqual(bridge.recv(1),b'')

    def test_cancel_and_expiry_do_not_send_or_reset_original_attempt(self):
        for failure in ('cancel','expiry'):
            with self.subTest(failure=failure),bound() as (receiver,capsule,owned,bridge,inputs):
                owner = receiver.prepare_response(owned,completed(owned))
                owned.close();capsule.close()
                if failure == 'cancel': owner._cancel.set()
                clock = patch.object(module.time,'monotonic',return_value=owner._deadline+1) if failure=='expiry' else nullcontext()
                with clock:
                    with self.assertRaises(store.Refused): owner.send()
                self.assertTrue(owner._attempted);self.assertFalse(owner._sent)
                bridge.settimeout(2);self.assertEqual(bridge.recv(1),b'')
                with self.assertRaises(store.Refused): owner.send()

    def test_partial_send_preserves_original_error_and_retained_physical_bridge(self):
        with bound() as (receiver,capsule,owned,bridge,inputs):
            owner = receiver.prepare_response(owned,completed(owned))
            owned.close();capsule.close()
            original = OSError('controlled original response send failure')
            native = socket.socket.send;written = []
            def send(sock,data,*args):
                if sock is receiver._channel:
                    if written: raise original
                    count = native(sock,data[:1],*args);written.append(count);return count
                return native(sock,data,*args)
            with patch.object(socket.socket,'send',send):
                with self.assertRaises(OSError) as caught: owner.send()
            self.assertIs(caught.exception,original)
            self.assertEqual(written,[1]);self.assertFalse(owner._sent)
            bridge.settimeout(2)
            self.assertEqual(bridge.recv(8),owner._frame[:1]);self.assertEqual(bridge.recv(1),b'')
            self.assertGreater(os.fstat(receiver._channel.fileno()).st_ino,0)

    def test_replaced_bridge_refuses_without_shutting_down_unrelated_socket(self):
        with bound() as (receiver,capsule,owned,_,inputs),pair() as (foreign,peer):
            owner = receiver.prepare_response(owned,completed(owned))
            owned.close();capsule.close()
            os.dup2(foreign.fileno(),receiver._channel.fileno(),inheritable=False)
            with self.assertRaises(store.Refused): owner.send()
            foreign.sendall(b'unrelated original socket')
            self.assertEqual(peer.recv(64),b'unrelated original socket')


if __name__ == '__main__':
    unittest.main()
