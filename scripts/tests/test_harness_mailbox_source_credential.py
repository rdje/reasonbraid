"""Actual matched header custody for harness_mailbox_source_credential.py."""
import copy
from dataclasses import asdict
import json
import os
from pathlib import Path
import pickle
import resource
import selectors
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
import harness_mailbox_source_credential as credential
from harness_mailbox_source_startup import MailboxSourceCleanupPending
from harness_mailbox_source_wire import preparation_frame
import harness_private_store as store
from test_harness_mailbox_input_match import bound
from test_harness_mailbox_request_inputs import KEY
from test_harness_mailbox_source_channel import boot, clock, refused


def begin(startup, node_read, node_write, inputs, relative, *, lifetime=30000):
    clock(startup, node_read)
    value = {'protocol': 5, 'kind': 'prepare_mailbox_source',
             'provider_profile': relative, 'fixture_port': 12345, 'lifetime_ms': lifetime,
             'call': {'protocol': 5, 'kind': 'guest_mailbox_call', **asdict(inputs['call'])}}
    os.write(node_write, preparation_frame(value))
    startup.receive_preparation()


def arguments(inputs):
    return {name: inputs[name] for name in ('profile', 'work', 'body', 'certificate', 'request')}


def current_cleanup(startup, alias):
    entered, release, finished = threading.Event(), threading.Event(), threading.Event()
    native, errors = credential.match_inputs, []
    def matching(*args, **kwargs):
        native(*args, **kwargs)
        entered.set(); assert release.wait(3)
    def check():
        try: alias.check()
        except BaseException as error: errors.append(error)
    def finish():
        try: startup.finish()
        except BaseException as error: errors.append(error)
        finally: finished.set()
    with patch.object(credential, 'match_inputs', matching):
        checking = threading.Thread(target=check)
        checking.start()
        assert entered.wait(2)
        closing = threading.Thread(target=finish)
        closing.start()
        try:
            cut = time.monotonic()+1
            while not startup._stopped and time.monotonic() < cut: time.sleep(.001)
            assert startup._stopped and not finished.is_set()
            # Close waiting for the state lock leaves the root lock available.
            refused(startup.check)
        finally:
            release.set(); checking.join(3); closing.join(3)
    assert not checking.is_alive() and not closing.is_alive() and finished.is_set()
    assert len(errors) == 1 and isinstance(errors[0], store.Refused), errors
    assert startup._finished and alias._state._closed and alias._state._value is None


def pending_header(startup, capsule, kwargs):
    entered, release, errors = threading.Event(), threading.Event(), []
    native = credential.selectors.DefaultSelector
    class Paused(native):
        def select(self, timeout=None):
            entered.set(); assert release.wait(3)
            return super().select(0)
    def prepare():
        try: startup.prepare_credential(capsule, **kwargs)
        except BaseException as error: errors.append(error)
    held = (startup._control.fileno(), startup._header)
    with patch.object(credential.selectors, 'DefaultSelector', Paused):
        preparing = threading.Thread(target=prepare)
        preparing.start()
        try:
            assert entered.wait(2)
            assert startup._credential_state is not None and startup.retained_credential() is None
            refused(lambda: startup.prepare_credential(capsule, **kwargs))
            startup.check_preparation()
            try: startup.finish()
            except MailboxSourceCleanupPending as pending:
                assert pending.owner is startup
            else: raise AssertionError('active header read lost its original custody')
            assert all(os.fstat(fd) for fd in held)
        finally:
            release.set(); preparing.join(3)
    assert not preparing.is_alive() and len(errors) == 1 and isinstance(errors[0], store.Refused), errors
    assert startup._active is None and startup.retained_credential() is None
    state = startup._credential_state
    startup.finish()
    assert state._closed and state._value is None


def run_case(case):
    resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    value = b'K'*512 if case == 'maximum' else (b'12345678' if case == 'minimum' else KEY.encode())
    raw = credential.PREFIX+value+credential.SUFFIX
    if case == 'short': raw = credential.PREFIX+b'1234567'+credential.SUFFIX
    elif case == 'long': raw = credential.PREFIX+b'K'*513+credential.SUFFIX
    elif case == 'empty': raw = b''
    elif case == 'partial': raw = raw[:-2]
    elif case == 'crlf': raw = raw[:-1]+b'\r\n'
    elif case == 'nul': raw = credential.PREFIX+b'abcdefgh\0'+credential.SUFFIX
    elif case == 'quote': raw = credential.PREFIX+b'abcdefgh"'+credential.SUFFIX
    elif case == 'extra': raw += b'url = "https://other.invalid"\n'
    elif case == 'prefix': raw = b'!'+raw[1:]
    elif case == 'pending': raw = b''
    reads, names = [], []
    with boot(header_bytes=raw, keep_header_writer=case == 'pending') as (startup, node_read, node_write, _, _), \
            bound(reflection=case == 'reflection') as (capsule, inputs, relative):
        source_profile = relative+'-foreign' if case == 'profile' else relative
        begin(startup, node_read, node_write, inputs, source_profile,
              lifetime=1000 if case == 'expired' else 30000)
        kwargs = arguments(inputs)
        if case == 'request': kwargs['request'] = object()
        elif case == 'capsule': capsule.close()
        elif case == 'changed-name':
            work = inputs['work']
            os.rename('request.json', 'old-request.json', src_dir_fd=work.fd, dst_dir_fd=work.fd)
            work.create_file('request.json', inputs['body'].expected, maximum=2*1024*1024)
        elif case == 'expired': time.sleep(max(0, startup.deadline-time.monotonic())+.02)
        native_read, native_open = os.read, os.open
        def read(fd, count):
            if fd == startup._header:
                reads.append(count)
                if case == 'fragmented': count = min(count, 3)
            return native_read(fd, count)
        def opened(name, *args, **kwargs):
            names.append(str(name)); return native_open(name, *args, **kwargs)
        alias = None
        try:
            with patch.object(os, 'read', side_effect=read), patch.object(os, 'open', side_effect=opened):
                if case == 'pending':
                    pending_header(startup, capsule, kwargs)
                elif case in ('profile', 'request', 'capsule', 'changed-name', 'expired',
                              'short', 'long', 'empty', 'partial', 'crlf', 'nul', 'quote',
                              'extra', 'prefix', 'reflection'):
                    refused(lambda: startup.prepare_credential(capsule, **kwargs))
                    assert startup._credential_attempted and startup.retained_credential() is None
                    refused(lambda: startup.prepare_credential(capsule, **arguments(inputs)))
                    if case in ('profile', 'request', 'capsule', 'changed-name', 'expired'):
                        assert not reads
                        assert native_read(startup._header, 1024) == raw
                    else: assert reads
                else:
                    alias = startup.prepare_credential(capsule, **kwargs)
                    alias.check()
                    assert alias._state._value == value
                    assert alias._state._deadline == startup.deadline
                    assert alias._state._startup() is startup
                    assert startup.retained_credential()._state is alias._state
                    refused(lambda: startup.prepare_credential(capsule, **kwargs))
                    alias.check()
                    state = alias._state
                    alias = None  # Actual original state survives complete-alias loss.
                    alias = startup.retained_credential()
                    assert alias._state is state
                    alias.check()
                    for action in (credential.MailboxSourceCredential, lambda: copy.copy(alias),
                                   lambda: copy.deepcopy(alias), lambda: pickle.dumps(alias),
                                   lambda: setattr(alias, '_state', object())):
                        try: action()
                        except (TypeError, AttributeError): pass
                        else: raise AssertionError('copied/reconstructed private header alias')
                    assert KEY not in repr(alias)
                    if case == 'current-cleanup': current_cleanup(startup, alias)
                    elif case == 'late-capsule':
                        capsule.close(); refused(alias.check)
            assert not any('api-key.json' in name for name in names)
            if case != 'reflection':
                assert not (store.ROOT/inputs['profile'].settings.credential_path).exists()
        finally:
            state = startup._credential_state
            startup.finish()
            if state is not None: assert state._closed and state._value is None
        if alias is not None:
            refused(alias.check)
            assert startup.retained_credential()._state is alias._state
        return {'case': case, 'actual_header_reads': len(reads),
                'key_file_opened': False, 'root_cleanup_consumed': startup._finished,
                'complete_alias': alias is not None, 'provider_calls': 0}


class MailboxSourceCredentialControls(unittest.TestCase):
    def test_actual_matched_once_header_and_incomplete_cleanup(self):
        for case in ('valid', 'minimum', 'maximum', 'fragmented', 'profile', 'request', 'capsule',
                     'changed-name', 'expired', 'short', 'long', 'empty', 'partial', 'crlf',
                     'nul', 'quote', 'extra', 'prefix', 'reflection', 'pending',
                     'late-capsule', 'current-cleanup'):
            with self.subTest(case=case), \
                    tempfile.TemporaryDirectory(prefix='mailbox-key-source-cache-', dir=ROOT/'target') as cache:
                result = subprocess.run([sys.executable, '-X', 'pycache_prefix='+cache,
                    '-I', '-B', '-S', __file__, '--child', case], cwd=ROOT,
                    capture_output=True, timeout=15)
                self.assertEqual(result.returncode, 0, (case, result.stdout, result.stderr))
                value = json.loads(result.stdout)
                print(json.dumps(value, sort_keys=True))
                self.assertFalse(value['key_file_opened'])
                self.assertTrue(value['root_cleanup_consumed'])


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
