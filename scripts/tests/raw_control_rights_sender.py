"""Fixed test-only raw API peer; readiness labels grant no work or authority."""
import array
import json
import os
from pathlib import Path
import selectors
import socket
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
from harness_fixture_worker import read_offer
import harness_private_store as store


def main():
    modes = ('bytes-live', 'bytes-half', 'bytes-closed',
             'rights-live', 'rights-half', 'rights-closed')
    if (len(sys.argv) != 2 or sys.argv[1] not in modes or not sys.flags.isolated
            or not sys.flags.no_site or not sys.flags.ignore_environment
            or not sys.dont_write_bytecode):
        raise store.Refused('fixed raw API observation invocation required')
    mode = sys.argv[1]
    cut = time.monotonic()+5
    relative = Path.cwd().relative_to(ROOT).as_posix()
    with store.Directory.root() as root, root.walk(relative, private=True) as work:
        fd = os.open('raw-rights-canary', os.O_RDONLY|os.O_NOFOLLOW|os.O_CLOEXEC,
                     dir_fd=work.fd)
        with os.fdopen(fd, 'rb', buffering=0) as canary, socket.socket(fileno=0) as channel:
            assert canary.read() == b'raw native rights canary\n'
            offer = read_offer(channel, deadline=cut)
            payload = json.dumps({'protocol': 1, 'kind': 'ready',
                'scope_id': offer.scope_id, 'call_id': offer.call_id,
                'request_bytes': 16, 'output_tokens': 8, 'response_bytes': 32},
                separators=(',', ':')).encode()
            data = len(payload).to_bytes(4, 'big')+payload
            rights = mode.startswith('rights-')
            first = True
            with selectors.DefaultSelector() as selector:
                selector.register(channel, selectors.EVENT_WRITE)
                while data:
                    assert time.monotonic() < cut
                    if not selector.select(.05):
                        continue
                    ancillary = [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                  array.array('i', [canary.fileno()]))] if first and rights else []
                    try:
                        count = channel.sendmsg([data], ancillary)
                    except BlockingIOError:
                        continue
                    assert count > 0
                    first = False
                    data = data[count:]
            if mode.endswith('-half'):
                channel.shutdown(socket.SHUT_WR)
            if not mode.endswith('-closed'):
                with selectors.DefaultSelector() as selector:
                    selector.register(channel, selectors.EVENT_READ)
                    while True:
                        assert time.monotonic() < cut
                        if not selector.select(.05):
                            continue
                        try:
                            data = channel.recv(1)
                        except BlockingIOError:
                            continue
                        assert data == b'', 'raw observer accepts no grant or extra input'
                        break
    print(json.dumps({'mode': mode, 'rights_sent': int(rights), 'original_closed': True}))


if __name__ == '__main__':
    main()
