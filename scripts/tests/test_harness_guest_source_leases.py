"""Actual source-owned rights survive local broker closure; no dispatch authority."""

import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
from harness_guest_broker_call import GuestBrokerCall
from harness_guest_input_sender import GuestInputSender, _sources
import harness_private_store as store
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import prepare, sources
from test_harness_provider_credentials import frame

SOURCE = r'''
from contextlib import ExitStack
import hashlib,json,os,socket,sys,time
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_guest_call import parse_offer
from harness_guest_input_capsule import GuestInputReceiver
from harness_inference_broker import strict_json
from harness_provider_credentials import ValidatedRequest
from harness_provider_fixture import HeldBytes
from harness_provider_profile import QualifiedProviderProfile
import harness_private_store as store
bridge=socket.socket(fileno=0)
try:
    with GuestInputReceiver(bridge,deadline=time.monotonic()+5).receive() as capsule:
        with ExitStack() as inputs:
            offer=parse_offer(bytes.fromhex(sys.argv[2]))
            profile=inputs.enter_context(QualifiedProviderProfile(sys.argv[3]))
            root=inputs.enter_context(store.Directory.root())
            work=inputs.enter_context(root.walk(offer.work,private=True))
            raw=work.read_file('request.json',maximum=store.MAX_BYTES)
            request=ValidatedRequest(profile,json.dumps({'version':1,'method':'POST',
                'path':'/v1/responses','body':strict_json(raw)}).encode())
            body=inputs.enter_context(HeldBytes(work,'request.json',raw,maximum=store.MAX_BYTES))
            ca_raw=work.read_file('certificate.pem',maximum=4096)
            ca=inputs.enter_context(HeldBytes(work,'certificate.pem',ca_raw,maximum=4096))
            def check():
                capsule.match_inputs(profile=profile,work=work,body=body,
                    certificate=ca,request=request,offer=offer)
                assert os.pread(capsule._fds[1],store.MAX_BYTES,0)==raw
                assert os.pread(capsule._fds[2],4096,0)==ca_raw
            check()
            print('adopted-and-matched',flush=True)
            assert os.read(int(sys.argv[1]),1)==b'c'
            valid=True
            try:
                check()  # sender's original Call and Inputs are already closed
            except store.Refused:
                if sys.argv[4]!='mutated': raise
                valid=False
            assert valid==(sys.argv[4]=='unchanged')
            print(json.dumps({'request_sha256':hashlib.sha256(raw).hexdigest(),
                'held_rights':len(capsule._fds),'source_inputs_valid':valid}),flush=True)
            assert os.read(int(sys.argv[1]),1)==b'x'
    print('source-scopes-closed',flush=True)
finally:
    bridge.detach()
'''


class GuestSourceLeaseControls(unittest.TestCase):
    def test_actual_receiver_sources_remain_usable_after_all_broker_local_copies_close(self):
        self.inspect_after_local_close(mutate=False)

    def test_local_close_does_not_allow_recapturing_changed_source_versions(self):
        self.inspect_after_local_close(mutate=True)

    def inspect_after_local_close(self, *, mutate):
        with sources() as (value, _, _, _):
            configure(value)
            cancel = threading.Event()
            inputs = prepare(value, cancel=cancel.is_set)
            call = process = None
            bridge = receiver = None
            gate_read = gate_write = -1
            try:
                send(inputs, frame(inputs.profile))
                call = GuestBrokerCall(inputs, 1)
                encoded = call.offer_frame()[4:]
                expected = hashlib.sha256(call._staged.request.encoded).hexdigest()
                body = call._staged.request.encoded
                work_relative = call._staged.work_relative
                original_fds = _sources(call)
                bridge, receiver = socket.socketpair()
                gate_read, gate_write = os.pipe()
                process = subprocess.Popen([sys.executable,'-I','-B','-S','-c',SOURCE,
                    str(gate_read),encoded.hex(),value['provider']['profile'],
                    'mutated' if mutate else 'unchanged'],
                    stdin=receiver,stdout=subprocess.PIPE,stderr=subprocess.PIPE,
                    pass_fds=(gate_read,),cwd=ROOT)
                receiver.close()
                os.close(gate_read)
                gate_read = -1
                sender = GuestInputSender(call, bridge)
                sender.publish()
                self.assertEqual(process.stdout.readline(), b'adopted-and-matched\n')
                self.assertIsNone(process.poll())
                sender.close()
                call.close()
                inputs.close()
                self.assertTrue(call._closed and inputs._closed and inputs._guest._closed)
                for fd in original_fds:
                    with self.assertRaises(OSError):
                        os.fstat(fd)
                if mutate:
                    # Deliberately violate the immutable-file contract in this
                    # owned fixture. Equal bytes must not recapture a version.
                    with (store.ROOT/work_relative/'request.json').open('wb') as changed:
                        changed.write(body)
                os.write(gate_write,b'c')
                observation=json.loads(process.stdout.readline())
                self.assertEqual(observation,{'request_sha256':expected,'held_rights':8,
                                             'source_inputs_valid':not mutate})
                self.assertIsNone(process.poll())  # validity is not process cleanup
                os.write(gate_write,b'x')
                output,diagnostic=process.communicate(timeout=4)
                self.assertEqual(process.returncode,0,diagnostic.decode(errors='replace'))
                self.assertEqual(output,b'source-scopes-closed\n')
            finally:
                if gate_write >= 0:
                    os.close(gate_write)
                if gate_read >= 0:
                    os.close(gate_read)
                for channel in (bridge,receiver):
                    if channel is not None:
                        channel.close()
                if process is not None:
                    if process.poll() is None:
                        process.kill()
                    process.communicate()
                if call is not None:
                    call.close()
                inputs.close()


if __name__ == '__main__':
    unittest.main()
