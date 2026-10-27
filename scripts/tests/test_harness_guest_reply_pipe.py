"""Isolated actual stdio2 pipe ownership; no Node, provider, key or VM."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_private_store as store


PRELUDE = r'''
import copy,json,os,pickle,signal,sys,threading
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path.cwd()/'scripts'))
import harness_guest_reply_pipe as module
import harness_private_store as store
cls=module.GuestReplyReader if sys.argv[1]=='reader' else module.GuestReplyWriter
def live():
    result={}
    for fd in range(128):
        try: value=os.fstat(fd)
        except OSError: continue
        result[fd]=(value.st_dev,value.st_ino)
    return result
'''


def probe(code, *, role='writer', actual='writer'):
    descriptors = set()
    pair = None
    process = None
    output = b''
    try:
        if actual == 'socket':
            pair = socket.socketpair()
            endpoint,peer = pair
        else:
            reader,writer = os.pipe()
            descriptors.update((reader,writer))
            endpoint,peer = (reader,writer) if actual=='reader' else (writer,reader)
        process = subprocess.Popen([sys.executable,'-I','-B','-S','-c',PRELUDE+code,role],
            cwd=store.ROOT,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=endpoint)
        if actual == 'socket':
            endpoint.close()
        else:
            os.close(endpoint);descriptors.remove(endpoint)
            if actual == 'reader':
                os.write(peer,b'ra');os.close(peer);descriptors.remove(peer)
        output,_ = process.communicate(timeout=3)
        if actual == 'writer':
            data = bytearray()
            while True:
                chunk = os.read(peer,4096)
                if not chunk: break
                data.extend(chunk)
            body = bytes(data)
        elif actual == 'socket':
            peer.settimeout(1);body = peer.recv(8192)
        else:
            body = b''
        if process.returncode:
            raise AssertionError(f'isolated pipe probe status={process.returncode}, stdout={output!r}, data={body!r}')
        return json.loads(output),body
    finally:
        if process is not None and process.poll() is None:
            process.kill();process.communicate()
        for fd in descriptors: os.close(fd)
        if pair is not None:
            for channel in pair: channel.close()


class GuestReplyPipeControls(unittest.TestCase):
    def test_original_stdio_roles_duplicate_without_closing_slot_or_allowing_copy_or_retry(self):
        code = r'''
before=signal.pthread_sigmask(signal.SIG_BLOCK,set())
owned=cls.from_stdio();fd=owned._fd
assert fd!=2
owned.check()
assert not os.get_inheritable(fd) and not os.get_inheritable(2)
assert not os.get_blocking(fd) and not os.get_blocking(2)
assert signal.pthread_sigmask(signal.SIG_BLOCK,set())==before
if cls is module.GuestReplyReader:
    assert os.read(fd,1)==b'r'
else: os.write(fd,b'reply')
for operation in (lambda:copy.copy(owned),lambda:copy.deepcopy(owned),
                  lambda:pickle.dumps(owned),lambda:cls(),lambda:setattr(owned,'_fd',2)):
    try: operation()
    except (TypeError,AttributeError): pass
    else: raise AssertionError('copy/constructor/mutation escaped')
owned.close();owned.close()
try: os.fstat(fd)
except OSError: pass
else: raise AssertionError('owned duplicate stayed open')
os.fstat(2)
if cls is module.GuestReplyReader: assert os.read(2,1)==b'a'
else: os.write(2,b'borrowed-owner')
for operation in (owned.check,cls.from_stdio):
    try: operation()
    except store.Refused: pass
    else: raise AssertionError('closed owner or spent slot reused')
print(json.dumps({'role':sys.argv[1],'slot_retained':True,'mask_restored':True,'duplicate_closed':True}))
'''
        for role in ('reader','writer'):
            with self.subTest(role=role):
                value,body = probe(code,role=role,actual=role)
                self.assertEqual(value,{'role':role,'slot_retained':True,'mask_restored':True,'duplicate_closed':True})
                self.assertEqual(body,b'replyborrowed-owner' if role=='writer' else b'')

    def test_wrong_access_socket_and_other_thread_refuse_before_duplicate_and_do_not_reset(self):
        code = r'''
baseline=live();before=signal.pthread_sigmask(signal.SIG_BLOCK,set())
try: cls.from_stdio()
except store.Refused: pass
else: raise AssertionError('foreign slot accepted')
assert live()==baseline
assert signal.pthread_sigmask(signal.SIG_BLOCK,set())==before
try: cls.from_stdio()
except store.Refused: pass
else: raise AssertionError('failed slot reset')
print(json.dumps({'refused':True,'no_duplicate':True}))
'''
        for role,actual in (('reader','writer'),('writer','reader'),('writer','socket')):
            with self.subTest(role=role,actual=actual):
                value,body = probe(code,role=role,actual=actual)
                self.assertEqual(value,{'refused':True,'no_duplicate':True})
                self.assertEqual(body,b'')
        thread_code = r'''
baseline=live();stop=threading.Event()
thread=threading.Thread(target=lambda:stop.wait(2));thread.start()
try:
    try: cls.from_stdio()
    except store.Refused: pass
    else: raise AssertionError('adoption allowed after watcher startup')
finally: stop.set();thread.join()
assert not thread.is_alive() and live()==baseline
try: cls.from_stdio()
except store.Refused: pass
else: raise AssertionError('thread-refused slot reset')
print(json.dumps({'refused':True,'thread_joined':True}))
'''
        value,body = probe(thread_code)
        self.assertEqual(value,{'refused':True,'thread_joined':True});self.assertEqual(body,b'')

    def test_interrupted_adoption_and_restore_drain_duplicate_and_preserve_original_errors(self):
        code = r'''
baseline=live();before=signal.pthread_sigmask(signal.SIG_BLOCK,set())
original=KeyboardInterrupt('original adoption interruption')
native_mark=os.set_inheritable;native_mask=signal.pthread_sigmask
def mark(fd,flag):
    native_mark(fd,flag)
    if fd!=2:
        active=native_mask(signal.SIG_BLOCK,set())
        assert signal.valid_signals()-{signal.SIGKILL,signal.SIGSTOP}<=active
        if CASE=='mark': raise original
def mask(how,values):
    result=native_mask(how,values)
    if how==signal.SIG_SETMASK and CASE=='restore': raise original
    return result
with patch.object(module.os,'set_inheritable',mark),patch.object(module.signal,'pthread_sigmask',mask):
    try: cls.from_stdio()
    except KeyboardInterrupt as error: assert error is original
    else: raise AssertionError('interrupted adoption returned owner')
assert live()==baseline
assert native_mask(signal.SIG_BLOCK,set())==before
os.fstat(2)
print(json.dumps({'original_error':True,'duplicate_drained':True,'mask_restored':True}))
'''
        for failure in ('mark','restore'):
            with self.subTest(failure=failure):
                value,body = probe('CASE='+repr(failure)+'\n'+code)
                self.assertEqual(value,{'original_error':True,'duplicate_drained':True,'mask_restored':True})
                self.assertEqual(body,b'')

    def test_ambiguous_close_claims_number_and_keeps_original_cause_without_closing_reuse(self):
        code = r'''
owned=cls.from_stdio();fd=owned._fd
original=OSError('original released-close error');native=os.close
replacement=[]
def close(value):
    native(value)
    if value==fd:
        reused=os.dup(2)
        assert reused==fd
        replacement.append(reused)
        raise original
try:
    with patch.object(module.os,'close',close):
        try: owned.close()
        except OSError as error: assert error is original
        else: raise AssertionError('ambiguous close ignored')
    assert owned._fd==-1 and owned._close_error is original
    for operation in (owned.close,owned.check):
        try: operation()
        except store.Refused: pass
        else: raise AssertionError('ambiguous close retried')
    os.write(replacement[0],b'unrelated-owner')
    os.fstat(2)
finally:
    for actual in replacement: native(actual)
print(json.dumps({'original_error':True,'number_claimed':True,'replacement_retained':True}))
'''
        value,body = probe(code)
        self.assertEqual(value,{'original_error':True,'number_claimed':True,'replacement_retained':True})
        self.assertEqual(body,b'unrelated-owner')


if __name__ == '__main__':
    unittest.main()
