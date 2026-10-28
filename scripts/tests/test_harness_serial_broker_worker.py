"""Fixed main/typed preparation; runtime qualification simulated, no execution.

Subjects: harness_serial_broker_worker.py, harness_serial_startup.py,
harness_serial_broker.py, harness_guest_broker_inputs.py,
harness_guest_source_broker_worker.py, harness_control_reader.py.
"""
import array
from contextlib import contextmanager, ExitStack
import json
import os
from pathlib import Path
import select
import socket
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
import harness_serial_broker_worker as worker
from harness_serial_startup import SerialStartup, BOOTSTRAP
from harness_control_reader import ControlReader, ReaderCleanupPending, finish_before_exit
from test_harness_guest_broker_inputs import sources


def exact(stream, size, cut):
    result = bytearray()
    while len(result) < size:
        remaining = cut-time.monotonic()
        assert remaining > 0 and select.select([stream], [], [], remaining)[0], 'report deadline'
        piece = stream.read(size-len(result))
        assert piece, 'report ended before complete frame'
        result.extend(piece)
    return bytes(result)


@contextmanager
def roles():
    """All created owners are explicit; no FD census after any thread starts."""
    with ExitStack() as held:
        sender, bootstrap = socket.socketpair()
        held.enter_context(sender)
        held.enter_context(bootstrap)
        bridge, producer = socket.socketpair()
        held.enter_context(bridge)
        held.enter_context(producer)
        bridge.setblocking(False)
        pipes = []
        for _ in range(3):
            read, write = os.pipe()
            os.set_blocking(read, False)
            os.set_blocking(write, False)
            pipes.append((held.enter_context(os.fdopen(read, 'rb', buffering=0)),
                          held.enter_context(os.fdopen(write, 'wb', buffering=0))))
        (incoming, node_write), (node_read, outgoing), (reply, reply_write) = pipes
        rights = [incoming.fileno(), outgoing.fileno(), bridge.fileno(), reply.fileno()]
        def publish():
            assert sender.sendmsg([BOOTSTRAP+b'\x01'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                                       array.array('i', rights))]) == len(BOOTSTRAP)+1
            sender.shutdown(socket.SHUT_WR)
            incoming.close()
            outgoing.close()
            bridge.close()
            reply.close()
        yield bootstrap, node_write, node_read, producer, reply_write, publish


def flow_case(case):
    saved = os.dup(0)
    try:
        with roles() as (bootstrap, node_write, node_read, producer, reply, publish):
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            publish()
            startup = SerialStartup.from_stdio()
            try:
                with sources() as (value, _, _, _):
                    value.update(protocol=3, kind='prepare_guest_serial_broker', lifetime_ms=5000)
                    value['provider']['lifetime_ms'] = 5000
                    payload = json.dumps(value).encode()
                    # Actual import before the sole cancellation reader/controller threads.
                    slots = [startup._slots[0].bridge.fileno(), startup._slots[0].reply_reader._fd]
                    pins = {fd:(os.fstat(fd).st_dev, os.fstat(fd).st_ino) for fd in slots}
                    def held_slots():
                        assert all((os.fstat(fd).st_dev, os.fstat(fd).st_ino)==pin
                                   for fd,pin in pins.items())
                    errors, notices = [], []
                    def parent():
                        try:
                            frame = len(payload).to_bytes(4,'big')+payload
                            assert node_write.write(frame)==len(frame)
                            cut = startup.startup_started+5
                            size = int.from_bytes(exact(node_read,4,cut),'big')
                            notices.append(json.loads(exact(node_read,size,cut)))
                            if case == 'extra': assert node_write.write(b'x')==1
                            else: node_write.close()
                        except BaseException as error:
                            errors.append(error)
                            node_write.close()
                    native_close = ControlReader.close
                    interruptions = []
                    def close(reader):
                        held_slots()
                        if reader.thread is not None and not interruptions:
                            error = InterruptedError('controlled original join interruption')
                            interruptions.append(error)
                            reader.remember(error)
                            raise reader.pending
                        return native_close(reader)
                    controller = threading.Thread(target=parent)
                    controller.start()
                    try:
                        with patch.object(ControlReader,'close',new=close if case=='pending' else native_close):
                            try:
                                result = worker.run_preparation(startup)
                            except ReaderCleanupPending as error:
                                assert case=='pending'
                                held_slots()
                                finish_before_exit(error)
                                assert error.reader.closed and interruptions[0] in error.errors
                                result = 'pending_consumed'
                    finally:
                        controller.join()
                    assert not errors, errors
                    assert notices==[{'protocol':3,'kind':'guest_serial_broker_ready',
                                      'scope_id':value['scope_id']}]
                    assert result==({'extra':'unexpected_input','pending':'pending_consumed'}.get(case,'parent_closed'))
                    assert startup._claimed==[False]
                    held_slots()
                    startup.finish()
                    for fd in slots:
                        try: os.fstat(fd)
                        except OSError: pass
                        else: raise AssertionError('slot survived joined root finish')
                    return {'case':case,'ready':True,'slots_claimed':0,'pending_join_consumed':case=='pending'}
            finally:
                startup.finish()
    finally:
        os.dup2(saved,0)
        os.close(saved)


class SerialBrokerWorkerControls(unittest.TestCase):
    def test_actual_typed_preparation_ready_parent_eof_extra_and_pending_cleanup(self):
        for case in ('valid','extra','pending'):
            with self.subTest(case=case):
                result=subprocess.run([sys.executable,'-I','-B','-S',__file__,'--flow',case],
                                      cwd=ROOT,capture_output=True,timeout=12)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())

    def test_fixed_main_null_stdio_clock_and_actual_startup_before_post_entry_seam(self):
        code = '''
import os,sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
import harness_serial_broker_worker as worker
from harness_serial_startup import SerialStartup
def observed(startup):
 assert type(startup) is SerialStartup and startup.capacity==1
 startup.check()
 assert startup._claimed==[False] and not startup._preparation_attempted
 assert not any(os.get_inheritable(fd) for fd in (0,1,2))
 assert startup.control.send(b'BOUND')==5
 return 'parent_closed'
worker.run_preparation=observed
raise SystemExit(worker.main())
'''
        with roles() as (bootstrap, incoming, outgoing, _, _, publish):
            child=subprocess.Popen([sys.executable,'-I','-B','-S','-c',code],cwd=ROOT,
                                   stdin=bootstrap,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            try:
                publish()
                report=exact(outgoing,len(worker.GUEST_CLOCK_STARTED)+5,time.monotonic()+5)
                self.assertEqual(report,worker.GUEST_CLOCK_STARTED+b'BOUND')
                self.assertEqual(child.wait(timeout=5),0)
                self.assertEqual(outgoing.read(),b'')
            finally:
                incoming.close()
                child.wait(timeout=6)

    def test_fixed_flags_args_and_wrong_null_roles_refuse(self):
        script=str(ROOT/'scripts/harness_serial_broker_worker.py')
        for flags,args,expected in ((['-B'],[],2),(['-I','-B','-S'],['foreign'],2),
                                    (['-I','-B','-S'],[],1)):
            result=subprocess.run([sys.executable,*flags,script,*args],cwd=ROOT,
                                  input=b'not bootstrap',capture_output=True,timeout=5)
            self.assertEqual(result.returncode,expected)
            self.assertEqual(result.stdout,b'')
            self.assertEqual(result.stderr,b'')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--flow':
        print(json.dumps(flow_case(sys.argv[2]),sort_keys=True))
    else:
        unittest.main()
