"""Native standalone raw CLI probe; no Node launch/origin or spending receipt.

The Rust qualification owns actual original turn/configuration data. This fixed
probe owns each actual direct raw main and uses isolated reads for its replies.
No runtime/session/main is replaced. Ancillary sends use only one owned canary.
"""
import array
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
from harness_control_reader import ControlReader

MAINS = {
    'fixture': 'harness_fixture_worker.py',
    'guest': 'harness_guest_worker.py',
    'broker': 'harness_guest_broker_worker.py',
}


def run(family, frame, mode, work):
    parent, endpoint = socket.socketpair()
    reader, child = None, None
    canary = (work/f'canary-{mode}').open('x+b')
    canary.write(b'owned standalone raw canary\n'); canary.flush()
    pin = os.fstat(canary.fileno())
    inherited = os.get_inheritable(canary.fileno())
    assert not inherited
    cut = time.monotonic()+5
    try:
        child = subprocess.Popen([sys.executable, '-I', '-B', '-S',
            str(ROOT/'scripts'/MAINS[family])], cwd=ROOT,
            stdin=endpoint, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        endpoint.close()
        if mode == 'prepare-rights':
            assert parent.sendmsg([frame], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                array.array('i', [canary.fileno()]))]) == len(frame)
        else:
            parent.sendall(frame)
            reader = ControlReader(parent)
            size = int.from_bytes(reader.receive(4, 4, deadline=cut), 'big')
            assert 0 < size <= 4096
            ready = json.loads(reader.receive(size, size, deadline=cut))
            original = json.loads(frame[4:])
            expected = ({'protocol', 'kind', 'scope_id', 'call_id', 'request_bytes',
                         'output_tokens', 'response_bytes'} if family == 'fixture'
                        else {'protocol', 'kind', 'scope_id'})
            assert set(ready) == expected
            assert ready['scope_id'] == original['scope_id']
            assert ready['protocol'] == (2 if family == 'broker' else 1)
            assert ready['kind'] == {'fixture': 'ready', 'guest': 'guest_ready',
                                      'broker': 'guest_broker_ready'}[family]
            if family == 'fixture':
                assert ready['call_id'] == original['call_id']
                assert ready['output_tokens'] == 8
                assert ready['request_bytes'] == len((ROOT/original['work']/'request.json').read_bytes())
                assert ready['response_bytes'] > 0
            if mode == 'active-rights':
                assert parent.sendmsg([b'x'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                    array.array('i', [canary.fileno()]))]) == 1
            else:
                parent.shutdown(socket.SHUT_WR)  # Actual idle parent EOF after Ready.
        status = child.wait(timeout=8)
        stdout, stderr = child.stdout.read(), child.stderr.read()
        assert stdout == b'' and b'Traceback' not in stderr, (status, stdout, stderr)
        assert status == (0 if mode == 'positive' else 1), (status, stderr)
        if mode != 'positive':
            assert stderr, 'refusal remains visible without private diagnostics'
        if reader is not None:
            reader.close()
            assert reader.closed and reader.pending_read is None
        assert os.fstat(canary.fileno()) == pin
        assert os.get_inheritable(canary.fileno()) == inherited
        canary.seek(0); assert canary.read() == b'owned standalone raw canary\n'
        return {'family': family, 'mode': mode, 'ready': mode != 'prepare-rights',
                'main_exit': status, 'direct_child_consumed': True,
                'test_reader_consumed': reader is None or reader.closed}
    finally:
        if reader is not None:
            reader.close()
        parent.close(); endpoint.close()
        if child is not None:
            child.wait()  # Exact original wait owner, no detached reaper or retry.
            child.stdout.close(); child.stderr.close()
        canary.close()


def main():
    assert len(sys.argv) == 3 and sys.argv[1] in MAINS
    relative = Path(sys.argv[2])
    assert not relative.is_absolute() and '..' not in relative.parts
    path = ROOT/relative
    assert path.resolve().is_relative_to(ROOT) and path.stat().st_dev == ROOT.stat().st_dev
    frame = path.read_bytes()
    assert 4 < len(frame) <= 4100 and int.from_bytes(frame[:4], 'big') == len(frame)-4
    facts = [run(sys.argv[1], frame, mode, path.parent)
             for mode in ('positive', 'prepare-rights', 'active-rights')]
    print(json.dumps(facts, separators=(',', ':')))


if __name__ == '__main__':
    main()
