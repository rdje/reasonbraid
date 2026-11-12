"""Original native request plus exact typed private request/certificate staging."""
import copy
import errno
import gc
import json
import os
from pathlib import Path
import pickle
import select
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import harness_mailbox_producer_request as module
import harness_mailbox_sources as sources
import harness_private_store as store
from test_harness_mailbox_provider import body, frame
from test_harness_mailbox_startup import run_case
from test_harness_mailbox_work import controlled
from test_harness_serial_startup import live


def run_request(case):
    def inspect(startup, parent):
        baseline = live()
        with controlled(startup, parent, 'original'):
            source = sources.MailboxProfileSources.from_startup(startup)
            source.prepare_work()
            state = source._state
            producer = source.prepare_producer_inputs()
            stop, errors, writer = threading.Event(), [], None
            original = startup.input
            value = body(original)
            if case == 'changed-text': value['input'][1]['content'][0]['text'] = original[:-1].decode()
            if case == 'remote-tool': value['tools'] = [{'type':'web_search'}]
            raw = frame(value)
            if case == 'duplicate': raw = b'{"version":1,' + raw[1:]
            if case == 'route': raw = raw.replace(b'/v1/responses', b'/v1/other')
            if case == 'normal': raw = raw.replace(b'POST', b'P\\u004fST')
            wire = b'RBINF1 ' + str(len(raw)).encode() + b'\n' + raw
            def write():
                try:
                    remaining = memoryview(wire)
                    fd = state.vm._fifos[1][1]
                    while remaining and not stop.is_set():
                        if not select.select([], [fd], [], .02)[1]: continue
                        try: count = os.write(fd, remaining)
                        except (BlockingIOError, InterruptedError): continue
                        assert count > 0
                        remaining = remaining[count:]
                    assert not remaining
                except BaseException as error:
                    errors.append(error)
            staged = None
            failure = None
            try:
                assert producer.retained_request() is None
                if case != 'before-read':
                    writer = threading.Thread(target=write)
                    writer.start()
                    assert producer.read_request() == raw
                    writer.join(2)
                    assert not writer.is_alive() and not errors
                if case == 'cancel': startup.close()
                if case == 'replace-input':
                    work = ROOT / state.work.relative
                    (work / 'mailbox-input.json').rename(work / 'original-input.json')
                    (work / 'mailbox-input.json').write_bytes(original)
                    (work / 'mailbox-input.json').chmod(0o600)
                create = store.Directory.create_file
                selected = state.certificate.expected
                exact = OSError(errno.EIO, 'controlled selected-certificate copy refusal')
                observed = []
                def creating(directory, name, data, *, maximum):
                    if name == 'certificate.pem':
                        owner = producer._staged
                        assert producer.retained_request() is None and owner.canonical_data is None
                        assert owner._body.fd >= 0 and owner._body.expected == owner._canonical
                        assert state.certificate.expected == selected
                        observed.append(directory.relative)
                        if case == 'copy-fault': raise exact
                        if case == 'close-active':
                            held = tuple(live())
                            try: source.close()
                            except module.MailboxProducerStagePending as pending:
                                assert pending.owner is owner
                            else: raise AssertionError('active staging lost outer source scopes')
                            assert all(os.fstat(fd) for fd in held)
                            assert not state.finished and not state.vm._closed and not owner._finished
                    return create(directory, name, data, maximum=maximum)
                with patch.object(store.Directory, 'create_file', creating):
                    try: staged = producer.prepare_request()
                    except BaseException as error: failure = error
                negative = case in ('before-read','changed-text','remote-tool','duplicate','route',
                                    'cancel','replace-input','copy-fault','close-active')
                if negative:
                    assert failure is not None and staged is None
                    assert producer.retained_request() is None
                    owner = producer._staged
                    assert owner.canonical_data is None and owner._finished
                    assert owner.private_causes == producer.private_causes == source.private_causes == (failure,)
                    if case == 'copy-fault': assert failure is exact
                    assert state.finished and state.vm._closed and producer._finished
                    attempts = list((parent / 'provider-attempts').iterdir())
                    assert len(attempts) == (1 if case in ('copy-fault','close-active') else 0)
                    if attempts:
                        assert (attempts[0] / 'request.json').is_file()
                        assert not (attempts[0] / 'certificate.pem').exists() or case == 'close-active'
                else:
                    assert failure is None and type(staged) is module.MailboxProducerRequest
                    assert producer.retained_request() is staged and observed == [staged.work_relative]
                    assert staged.deadline == producer.deadline == startup.deadline
                    canonical = staged.canonical_data
                    decoded = json.loads(canonical)
                    assert decoded['input'][1]['content'][0]['text'].encode() == original
                    assert decoded['max_output_tokens'] == 2048
                    assert staged._body.expected == canonical and staged._certificate.expected == selected
                    assert (ROOT / staged.work_relative / 'request.json').read_bytes() == canonical
                    assert (ROOT / staged.work_relative / 'certificate.pem').read_bytes() == selected
                    assert os.stat(ROOT / staged.work_relative).st_mode & 0o777 == 0o700
                    staged.check_preparation()
                    for operation in (module.MailboxProducerRequest, lambda: copy.copy(staged),
                                      lambda: pickle.dumps(staged), lambda: producer.prepare_request(raw)):
                        with unittest.TestCase().assertRaises(TypeError): operation()
                    if case == 'normal':
                        del staged
                        gc.collect()
                        staged = startup.retained_profile_sources().retained_producer_inputs().retained_request()
                        staged.check_preparation()
                    elif case == 'replace-request':
                        path = ROOT / staged.work_relative
                        (path / 'request.json').rename(path / 'original-request.json')
                        (path / 'request.json').write_bytes(canonical)
                        (path / 'request.json').chmod(0o600)
                        with unittest.TestCase().assertRaises(store.Refused): staged.check()
                        with unittest.TestCase().assertRaises(store.Refused): source.check()
                    elif case == 'cancel-metadata':
                        startup.close()
                        staged.check()
                        with unittest.TestCase().assertRaises(store.Refused): staged.check_preparation()
                with unittest.TestCase().assertRaises(store.Refused): producer.prepare_request()
                assert not any(startup._root._claimed), 'file preparation created an original Call/slot'
                assert not (parent / 'credentials/unopened.key').exists()
                assert producer.request_data == (raw if case != 'before-read' else None)
            finally:
                stop.set()
                if writer is not None: writer.join(2)
                assert writer is None or not writer.is_alive()
                source.close()
            assert state.finished and producer._finished and state.vm._closed
            assert live() == baseline
            if staged is not None:
                assert staged._finished and staged._body.fd == staged._certificate.fd == staged._work.fd == -1
                assert producer.retained_request() is staged and staged.canonical_data == canonical
            return {'case':case,'closed':True,'canonical_bytes':len(staged.canonical_data) if staged else 0,
                    'full_input_bytes':len(original),'no_call_or_key':True}
    return run_case('full', inspect)


class MailboxProducerRequestControls(unittest.TestCase):
    def child(self, case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-stage-python-lookup-') as lookup:
            self.assertEqual(list(Path(lookup).iterdir()), [])
            result = subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                                     __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=15)
            self.assertEqual(list(Path(lookup).iterdir()), [])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
        self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout)
        self.assertEqual(record['leftovers'],0)
        self.assertTrue(record['sources']['closed'])
        print(result.stdout.decode().strip())

    def test_original_full_input_and_selected_certificate_staged_after_alias_loss(self): self.child('normal')
    def test_missing_original_read_spends_factory(self): self.child('before-read')
    def test_changed_full_original_text_refuses_before_work(self): self.child('changed-text')
    def test_remote_tool_refuses_before_work(self): self.child('remote-tool')
    def test_duplicate_json_refuses_before_work(self): self.child('duplicate')
    def test_foreign_route_refuses_before_work(self): self.child('route')
    def test_cancel_before_staging_refuses_before_work(self): self.child('cancel')
    def test_equal_byte_replaced_input_refuses_before_work(self): self.child('replace-input')
    def test_partial_copy_failure_retains_original_and_closes_root(self): self.child('copy-fault')
    def test_same_thread_close_keeps_outer_scopes_during_staging(self): self.child('close-active')
    def test_equal_byte_replaced_request_refuses(self): self.child('replace-request')
    def test_canceled_metadata_does_not_reissue_permission(self): self.child('cancel-metadata')


if __name__ == '__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child': print(json.dumps(run_request(sys.argv[2]),sort_keys=True))
    else: unittest.main()
