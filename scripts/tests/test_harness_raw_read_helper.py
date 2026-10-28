"""Actual isolated helper/FD ownership; no parent routing, Node or model work."""
import array
from collections import Counter
from contextlib import ExitStack
import errno
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import harness_raw_read_helper as helper
import harness_raw_read_protocol as wire
from project_env import local_directory

# Test-only observation after actual adoption/receipt, with unchanged native
# results. All FD inventory is in the helper's isolated quiescent process.
DRIVER = r'''
import errno,json,os,stat,sys
from pathlib import Path
sys.path.insert(0,ROOT+'/scripts')
import harness_raw_read_helper as helper

def live():
    result={}
    for name in os.listdir('/dev/fd'):
        fd=int(name)
        try: held=os.fstat(fd)
        except OSError as error:
            if error.errno!=errno.EBADF: raise
        else: result[fd]=(held.st_dev,held.st_ino,held.st_mode)
    return result
before=live();observed=[];marked=[];known=[];pieces=0;filler_peak=0;native_events=[]
import socket
import harness_startup_rights as startup
original_recvmsg=socket.socket.recvmsg
original_snapshot=startup._descriptor_snapshot

def native_recvmsg(channel,*args,**kwargs):
    try: result=original_recvmsg(channel,*args,**kwargs)
    except OSError as error:
        native_events.append(['recvmsg_error',error.errno]);raise
    else:
        native_events.append(['recvmsg',len(result[0]),result[2]]);return result

def snapshot(directory):
    try: result=original_snapshot(directory)
    except OSError as error:
        native_events.append(['snapshot_error',error.errno]);raise
    else:
        native_events.append(['snapshot',len(result)]);return result
socket.socket.recvmsg=native_recvmsg
startup._descriptor_snapshot=snapshot
pin=os.stat('canary');original_drain=helper._drain

def drain(fds):
    fds=tuple(fds)
    for fd in fds:
        held=os.fstat(fd)
        known.append((held.st_dev,held.st_ino)==(pin.st_dev,pin.st_ino))
        observed.append(fd);marked.append(not os.get_inheritable(fd))
    errors=original_drain(fds)
    if fds and INJECT_CLOSE:
        errors.append(OSError(errno.EIO,'controlled post-close failure'))
    if fds and MANY_FAILURES:
        errors.extend(OSError(errno.EIO,'controlled imported close failure') for _ in fds)
    return errors
helper._drain=drain
original_mark=os.set_inheritable

def mark(fd, flag):
    original_mark(fd, flag)
    if MANY_FAILURES and fd not in before:
        raise OSError(errno.EIO,'controlled imported mark failure')
os.set_inheritable=mark
original_piece=helper._Receiver._piece

def piece(self,*args):
    global pieces,filler_peak
    fillers=[]
    if PRESSURE:
        while True:
            try: fillers.append(os.dup(1))
            except OSError as error:
                if error.errno!=errno.EMFILE: raise
                break
        for _ in range(6): os.close(fillers.pop())
        filler_peak=max(filler_peak,len(fillers))
    try:
        result=original_piece(self,*args)
        pieces+=1
        if LATE and pieces==1: Path('first-piece').write_bytes(b'consumed')
        return result
    finally:
        for fd in fillers: os.close(fd)
helper._Receiver._piece=piece
if INJECT_ENCODING:
    def refuse_encoding(error): raise ValueError('controlled failure encoding refusal')
    helper.wire.error_payload=refuse_encoding
status=helper.main()
after=live();remaining=[]
for fd in observed:
    try: os.fstat(fd)
    except OSError as error:
        if error.errno!=errno.EBADF: raise
    else: remaining.append(fd)
def pins(table):
    result={}
    for fd,(device,inode,mode) in table.items():
        # Observed Darwin EOF changes socket permission bits after data drain.
        # Retain socket identity/type and complete mode checks on other roles.
        stable=stat.S_IFMT(mode) if fd==0 and stat.S_ISSOCK(mode) else mode
        result[fd]=(device,inode,stable)
    return result

Path('facts.json').write_text(json.dumps({'imports':len(observed),
    'marked':all(marked),'known':all(known),'remaining':len(remaining),
    'originals_preserved':pins(before)==pins(after),
    'before':before,'after':after,
    'pieces':pieces,'filler_peak':filler_peak,'native_events':native_events,'exit':status}))
raise SystemExit(status)
'''


class RawReadHelperControls(unittest.TestCase):
    def run_helper(self, name, minimum, maximum, action, *, rights=0, pressure=False,
                   late=False, inject_close=False, inject_encoding=False, many_failures=False,
                   instrument=True):
        directory = Path(tempfile.mkdtemp(prefix=name+'-', dir=local_directory(ROOT, 'target/harness-raw-read-tests')))
        (directory/'canary').write_bytes(b'owned raw read canary\n')
        os.chmod(directory/'canary', 0o600)
        with ExitStack() as held:
            sender, source = socket.socketpair()
            held.enter_context(sender); held.enter_context(source)
            source.setblocking(False)
            request_read, request_write = os.pipe()
            request_read = held.enter_context(os.fdopen(request_read, 'rb', buffering=0))
            request_write = held.enter_context(os.fdopen(request_write, 'wb', buffering=0))
            canary = held.enter_context((directory/'canary').open('rb'))
            code = ('ROOT='+repr(str(ROOT))+'\nPRESSURE='+repr(pressure)+'\nLATE='+repr(late)
                    +'\nINJECT_CLOSE='+repr(inject_close)+'\nINJECT_ENCODING='+repr(inject_encoding)
                    +'\nMANY_FAILURES='+repr(many_failures)+'\n'+DRIVER)
            command = [sys.executable, '-I', '-B', '-S']
            command += ['-c', code] if instrument else [helper.__file__]
            child = subprocess.Popen(command, cwd=directory, stdin=source, stdout=subprocess.PIPE,
                                     stderr=request_read, env={**os.environ, 'LANG':'C'})
            request_read.close()
            try:
                request_write.write(wire.request_frame(minimum, maximum))
                if action == 'cancel':
                    request_write.close()
                elif action == 'extra':
                    request_write.write(b'x')
                    sender.sendall(b'abcd')
                elif action == 'deadline':
                    pass  # Keep both original peer and request writer held.
                elif action == 'late':
                    sender.sendall(b'abcd')
                    cut = time.monotonic()+3
                    while not (directory/'first-piece').exists():
                        self.assertLess(time.monotonic(), cut, 'first actual native piece must complete')
                        time.sleep(.005)
                    sender.sendmsg([b'efgh'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                              array.array('i', [canary.fileno()]*rights))])
                else:
                    data = b'abcdNEXT' if action == 'next' else b'x'*wire.MAX_READ if action == 'maximum' else b'abcd'
                    sender.sendmsg([data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                            array.array('i', [canary.fileno()]*rights))] if rights else [])
                    if action == 'eof': sender.shutdown(socket.SHUT_WR)
                    if action == 'closed': sender.close()
                output, _ = child.communicate(timeout=8)
                facts = json.loads((directory/'facts.json').read_text()) if instrument else None
                (directory/'result.bin').write_bytes(output)
                result = wire.parse_result(output, minimum, maximum)
                self.payload_bytes = len(output)-wire.RESULT_HEADER
                summary = None if facts is None else {key:value for key,value in facts.items()
                                                      if key not in ('before','after')}
                error_counts = Counter(result.errors)
                print(json.dumps({'case':name,'rc':child.returncode,'facts':summary,
                    'status':result.status,'payload_bytes':len(output)-wire.RESULT_HEADER,
                    'error_counts':[{'record':list(key),'count':count} for key,count in error_counts.items()],
                    'evidence':directory.relative_to(ROOT).as_posix()}, sort_keys=True))
                if action == 'next':
                    source.settimeout(1)
                    self.assertEqual(source.recv(4), b'NEXT')  # Exact borrowed cursor.
                if facts is not None:
                    self.assertTrue(facts['originals_preserved'], facts)
                    self.assertTrue(facts['marked'] and facts['known'], facts)
                    self.assertEqual(facts['remaining'], 0, facts)
                return result, facts, child.returncode
            finally:
                request_write.close()
                if child.poll() is None:
                    child.kill()
                    child.communicate(timeout=3)

    def test_exact_data_next_bytes_and_queued_peer_exit_preserve_originals(self):
        for action, minimum, maximum, status in (
                ('next', 4, 4, wire.DATA), ('progress', 1, 8, wire.DATA),
                ('closed', 4, 4, wire.DATA), ('eof', 8, 8, wire.EOF),
                ('maximum', wire.MAX_READ, wire.MAX_READ, wire.DATA)):
            with self.subTest(action=action):
                result, facts, code = self.run_helper(action, minimum, maximum, action)
                expected = b'x'*wire.MAX_READ if action == 'maximum' else b'abcd'
                self.assertEqual((result.status, result.data, code), (status, expected, 0))
                self.assertEqual(facts['imports'], 0)

    def test_actual_ancillary_and_table_pressure_refuse_and_drain_all_imports(self):
        for count, pressure in ((1, False), (64, False), (64, True)):
            with self.subTest(rights=count, pressure=pressure):
                result, facts, code = self.run_helper('rights', 4, 4, 'data', rights=count, pressure=pressure)
                self.assertIn(result.status, (wire.REFUSED, wire.ERROR))
                self.assertEqual(result.data, b'')
                self.assertEqual(code, 0 if result.status == wire.REFUSED else 1)
                attempts = [event for event in facts['native_events'] if event[0].startswith('recvmsg')]
                self.assertTrue(attempts, 'actual native receipt must be attempted')
                for event in attempts:
                    if event[0] == 'recvmsg_error':
                        self.assertTrue(any(row[1] == event[1] for row in result.errors),
                                        'retain the actual native refusal errno')
                if pressure: self.assertGreater(facts['filler_peak'], 0)

    def test_later_ancillary_after_actual_first_piece_refuses_without_partial_data(self):
        result, facts, _ = self.run_helper('later-rights', 8, 8, 'late', rights=1, late=True)
        self.assertIn(result.status, (wire.REFUSED, wire.ERROR))
        self.assertEqual(result.data, b'')
        self.assertEqual(facts['pieces'], 1)

    def test_cancel_and_extra_private_request_refuse_before_data(self):
        for action in ('cancel', 'extra'):
            result, facts, code = self.run_helper(action, 4, 4, action)
            self.assertEqual((result.status, result.data, code), (wire.REFUSED, b'', 0))
            self.assertEqual(facts['imports'], 0)

    def test_private_read_deadline_refuses_without_reanchoring_or_input(self):
        started = time.monotonic()
        result, facts, code = self.run_helper('deadline', 4, 4, 'deadline')
        self.assertEqual((result.status, result.data, code), (wire.REFUSED, b'', 0))
        self.assertGreaterEqual(time.monotonic()-started, 5)
        self.assertEqual(facts['imports'], 0)
        self.assertTrue(any('private raw read deadline' in row[2] for row in result.errors))

    def test_labeled_post_close_failure_retains_original_refusal_and_native_cause(self):
        result, facts, code = self.run_helper('close-failure', 4, 4, 'data', rights=1, inject_close=True)
        if facts['imports'] == 0:
            self.skipTest('kernel discarded rights before import; no actual imported close to inject')
        self.assertEqual((result.status, result.data, code), (wire.ERROR, b'', 1))
        self.assertTrue(any(row[0] == 'harness_private_store.Refused' for row in result.errors))
        self.assertTrue(any(row[1] == errno.EIO for row in result.errors))

    def test_many_labeled_native_failures_form_a_large_report_without_losing_causes(self):
        result, facts, code = self.run_helper('many-failures', 4, 4, 'data', rights=120, many_failures=True)
        if facts['imports'] == 0:
            self.skipTest('kernel discarded rights before import; no actual imported mark/close to inject')
        self.assertEqual((result.status, result.data, code), (wire.ERROR, b'', 1))
        native = [row for row in result.errors if row[1] == errno.EIO]
        self.assertEqual(len(native), 2*facts['imports'])
        count = facts['imports']
        self.assertTrue(all('mark failure' in row[2] for row in native[:count]))
        self.assertTrue(all('close failure' in row[2] for row in native[count:]))
        self.assertGreater(self.payload_bytes, 16384, 'exercise a bounded large diagnostic report')

    def test_failed_failure_encoding_is_explicitly_incomplete_without_data(self):
        result, _, code = self.run_helper('encoding-failure', 4, 4, 'data', rights=1, inject_encoding=True)
        self.assertEqual((result.status, result.data, result.errors, code), (wire.INCOMPLETE, b'', (), 1))

    def test_actual_fixed_main_positive_has_no_test_factory_or_role_selector(self):
        result, _, code = self.run_helper('fixed-main', 4, 4, 'data', instrument=False)
        self.assertEqual((result.status, result.data, code), (wire.DATA, b'abcd', 0))
        for flags, extra in ((['-B'], ()), (['-I','-B','-S'], ('foreign',))):
            result = subprocess.run([sys.executable,*flags,helper.__file__,*extra],
                                    cwd=ROOT,input=b'not sockets',capture_output=True,timeout=3)
            self.assertEqual((result.returncode,result.stdout,result.stderr),(2,b'',b''))


if __name__ == '__main__':
    unittest.main()
