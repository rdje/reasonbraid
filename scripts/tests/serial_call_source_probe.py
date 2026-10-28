"""Fixed controlled source peer, not a product worker or provider/Node grant.

Quiescent stdin0 adopts actual opened inputs; fixed reply writer2 emits only
known test data with those original capsule labels. stdout1 is private diagnostics.
"""
import json
import os
from pathlib import Path
import selectors
import socket
import sys
import time
import traceback

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_reply_pipe import GuestReplyWriter
from harness_guest_source_bridge import require_fixed_stdio
from harness_provider_credentials import guard


def main():
    assert (len(sys.argv)==1 and sys.flags.isolated and sys.flags.no_site
            and sys.flags.ignore_environment and sys.dont_write_bytecode)
    require_fixed_stdio()
    cut=time.monotonic()+5
    bridge=socket.socket(fileno=0)
    writer=None
    try:
        writer=GuestReplyWriter.from_stdio()
        receiver=GuestInputReceiver(bridge,deadline=cut)
        with receiver.receive() as capsule:
            capsule.check()
            body=b'controlled slot '+str(capsule.sequence).encode()+b'\n'
            metadata=json.dumps({'protocol':2,'kind':'guest_source_response',
                'scope_id':capsule.scope_id,'sequence':capsule.sequence,
                'response_bytes':len(body)},separators=(',',':')).encode()
            data=len(metadata).to_bytes(4,'big')+metadata+body
            with selectors.DefaultSelector() as selector:
                selector.register(writer._fd,selectors.EVENT_WRITE)
                while data:
                    guard(cut,None)
                    capsule.check()
                    writer.check()
                    if not selector.select(.05): continue
                    try: count=os.write(writer._fd,data)
                    except (BlockingIOError,InterruptedError): continue
                    assert count>0
                    data=data[count:]
        return 0
    finally:
        try:
            if writer is not None: writer.close()
        finally:
            bridge.detach()  # Borrow physical stdin; process exit owns stdio2 EOF.


if __name__=='__main__':
    try: status=main()
    except BaseException:
        traceback.print_exc(file=sys.stdout)
        status=1
    raise SystemExit(status)
