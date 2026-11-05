import array, json, os, socket, subprocess, sys, tempfile
from pathlib import Path
root = Path.cwd()
run = Path(tempfile.mkdtemp(prefix='queued-writer-', dir='target/ci-repair_2026-11-05'))
script = r"""
import array,os,socket,sys,time
from pathlib import Path
run=Path(sys.argv[1]);cut=time.monotonic()+10
print('B',end='',flush=True)
while not (run/'adopt').exists():
    assert time.monotonic()<cut
    time.sleep(.001)
s=socket.socket(fileno=0)
data,anc,flags,addr=s.recvmsg(100,socket.CMSG_SPACE(array.array('i').itemsize))
a=array.array('i');a.frombytes(anc[0][2]);fd=a[0]
try:
    assert data==b'writer'
    print('A',end='',flush=True)
    while not (run/'write').exists():
        assert time.monotonic()<cut
        time.sleep(.001)
    assert os.write(fd,b'C')==1
finally:
    os.close(fd)
"""
r, w = os.pipe()
os.set_blocking(r, False)
a, b = socket.socketpair()
child = None
try:
    child = subprocess.Popen([sys.executable, '-I', '-B', '-S', '-c', script, str(run)], stdin=b, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    b.close()
    assert child.stdout.read(1) == b'B'
    a.sendmsg([b'writer'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', [w]))])
    os.close(w)
    w = None

    def observe():
        try:
            return {'read': os.read(r, 1).hex()}
        except BlockingIOError as e:
            return {'errno': e.errno, 'kind': 'would_block'}
    before = observe()
    (run / 'adopt').touch()
    assert child.stdout.read(1) == b'A'
    after = observe()
    (run / 'write').touch()
    out, err = child.communicate(timeout=10)
    delivered = os.read(r, 1)
    final = os.read(r, 1)
    result = {
        'platform': sys.platform,
        'before_adoption': before,
        'after_adoption': after,
        'delivered': delivered.hex(),
        'final': final.hex(),
        'child_exit': child.returncode,
        'stdout': out.decode(),
        'stderr': err.decode(),
        'scope': 'native kernel pipe/queued-SCM_RIGHTS only; no production readiness qualification',
    }
    (run / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
    print(run)
    print(json.dumps(result, indent=2))
    assert child.returncode == 0 and delivered == b'C' and (final == b'') and (not err)
finally:
    (run / 'adopt').touch()
    (run / 'write').touch()
    if child is not None and child.poll() is None:
        try:
            child.wait(timeout=12)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
            raise
    for s in (a, b):
        s.close()
    os.close(r)
    if w is not None:
        os.close(w)
