"""Physical source-call/DATA controls for harness_mailbox_source_transport.py."""
import copy
from contextlib import contextmanager
import json
import os
from pathlib import Path
import pickle
import resource
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
import harness_mailbox_source_transport as mailbox
from harness_mailbox_source_credential import PREFIX, SUFFIX
from harness_mailbox_fixture import full_response
from harness_mailbox_transport import MailboxPreparedFixtureCall
import harness_private_store as store
import harness_provider_fixture as transport
from harness_provider_receipt import CompletedResponse
from harness_provider_response import AcceptedStream
import test_harness_mailbox_input_match as source_fixture
from test_harness_mailbox_input_match import bound
from test_harness_mailbox_request_inputs import KEY
from test_harness_mailbox_source_channel import boot, refused
from test_harness_mailbox_source_credential import begin, arguments
from test_harness_provider_fixture import PublicTool
from test_harness_provider_response import output, process, event
from test_harness_mailbox_transport import ANSWER, padded_response


@contextmanager
def inputs(case):
    key = b'not-synthetic-key' if case == 'key-domain' else KEY.encode()
    with patch.object(source_fixture, 'CERTIFICATE',
            b'not a certificate' if case == 'certificate' else source_fixture.CERTIFICATE), \
            boot(header_bytes=PREFIX+key+SUFFIX) as (root, node_read, node_write, _, _), \
            bound() as (capsule, files, relative):
        begin(root, node_read, node_write, files, relative)
        credential = root.prepare_credential(capsule, **arguments(files))
        with patch.object(transport, 'Executable', PublicTool), \
                patch.object(transport, 'qualify_runtime', return_value={'controlled_query_data':True}), \
                transport.FixtureRuntime(files['work']) as runtime:
            yield root, credential, runtime, capsule, files
        root.finish()


def run_case(case):
    resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    with inputs(case) as (root, credential, runtime, capsule, files):
        for action in (mailbox.MailboxPreparedSourceCall,
                       lambda: mailbox.MailboxPreparedSourceCall.from_credential(object(), runtime),
                       lambda: mailbox.MailboxPreparedSourceCall.from_credential(credential, object()),
                       lambda: mailbox.MailboxPreparedSourceCall.from_credential(credential, runtime, port=12345)):
            try: action()
            except (TypeError, store.Refused): pass
            else: raise AssertionError('caller selected source-call fields or reconstructed owner')
        if case in ('key-domain', 'certificate'):
            refused(lambda: mailbox.MailboxPreparedSourceCall.from_credential(credential, runtime))
            assert root._source_call_attempted and root.retained_source_call() is None
            assert root._source_call_state._errors and root._stdin_state is None
            refused(lambda: mailbox.MailboxPreparedSourceCall.from_credential(credential, runtime))
            root.finish()
            return {'case':case, 'call_completed':False, 'native_children':0, 'controls_scope':'physical/DATA'}
        prepared = mailbox.MailboxPreparedSourceCall.from_credential(credential, runtime)
        state = prepared._state
        assert root.retained_source_call()._state is state
        refused(lambda: mailbox.MailboxPreparedSourceCall.from_credential(credential, runtime))
        prepared.check(); credential.check()
        for action in (lambda: copy.copy(prepared), lambda: copy.deepcopy(prepared),
                       lambda: pickle.dumps(prepared), lambda: setattr(prepared, '_state', object())):
            try: action()
            except (TypeError, AttributeError): pass
            else: raise AssertionError('copied/reconstructed source-call alias')
        if case == 'alias-loss':
            prepared = None
            prepared = root.retained_source_call()
            assert prepared._state is state
            prepared.check()
        raw = output(full_response(ANSWER))
        if case in ('ceiling', 'over-ceiling'):
            raw = output(padded_response(mailbox.OUTPUT_BYTES-1024-8192)+(b' ' if case == 'over-ceiling' else b''))
        elif case == 'raw-reflection': raw = output(event({'type':'response.completed', 'text':KEY}))
        elif case == 'escaped-reflection':
            escaped = ''.join(f'\\u{ord(char):04x}' for char in KEY)
            raw = output(('data: {"type":"response.completed","text":"'+escaped+'"}\n\n').encode())
            assert KEY.encode() not in raw
        elif case == 'bad-completion': raw = output(event({'type':'response.failed'}))
        elif case == 'metadata': raw = output(full_response(ANSWER), b'302\n0\n0\ntext/event-stream\n')
        row = process(raw)
        if case == 'unreaped-data': row['direct_child_reaped'] = False
        stderr = b'private diagnostic' if case == 'stderr' else b''
        engine_calls = []
        failure = store.Refused('controlled source engine refusal')
        def engine(args, work, limits, **options):
            engine_calls.append(True)
            assert root._native_active is not None
            assert args == transport.arguments(runtime, root.preparation_data.fixture_port,
                                               files['body'], files['certificate'])
            assert work is files['work'] and limits.output_bytes == mailbox.OUTPUT_BYTES
            assert limits.deadline <= root.deadline and options['cancel'] is root._cancel
            assert options['_pass_fds'] == (files['body'].fd, files['certificate'].fd)
            assert options['_stdin_source'] is root._stdin_state
            assert options['_admission'] is mailbox._admit
            assert options['_before_spawn']() is None
            assert mailbox.monitor._checked_stdin_fd(root._stdin_state, limits.deadline,
                                                     root._cancel, None) == root._stdin_state._fd
            assert options['_errors'] is state._errors and not options['_errors']
            assert options['_capture'] is state._capture and not options['_capture']
            if case == 'engine-error':
                options['_capture'].append((b'', b'', {'outcome':'controlled_partial_data'}))
                raise failure
            if case == 'post-cancel': root.close()
            options['_capture'].append((raw, stderr, row))
            return raw, stderr, row
        if case == 'before-cancel': root.close()
        elif case == 'changed-source': capsule.close()
        facts = None
        with patch.object(mailbox.monitor, '_run', side_effect=engine):
            if case in ('positive', 'alias-loss', 'ceiling'):
                facts = prepared.dispatch_completed()
                request = files['request']
                self_body = facts.response_body_for(request)
                assert self_body == raw.rsplit(b'\nRB_PROVIDER_META\n',1)[0]
                assert facts.belongs_to(request) and not facts.belongs_to(object())
                assert facts.usage == {'input_tokens':1, 'output_tokens':1}
                assert not facts.receipt()['accounting_authority']
                assert prepared.private_causes == ()
                view = prepared.process_data; view['child_exit'] = 9
                assert prepared.process_data['child_exit'] == 0
                source_stream = AcceptedStream(credential, raw, b'', row)
                refused(lambda: source_stream.check_origin(root.retained_credential()))
                assert CompletedResponse(source_stream, credential).belongs_to(request)
                # Exact source credential is never treated as a legacy key-file lease.
                refused(lambda: MailboxPreparedFixtureCall(credential, root._stdin_state,
                    runtime, files['body'], files['certificate'], 12345, files['work']))
            else:
                refused(prepared.dispatch_completed)
                assert prepared.private_causes
                if case == 'engine-error':
                    assert prepared.private_causes[0] is failure
                    assert prepared.process_data == {'outcome':'controlled_partial_data'}
                elif case in ('before-cancel', 'changed-source'):
                    assert not engine_calls and prepared.process_data is None
                else: assert prepared.process_data == row
            assert prepared.used
            first = prepared.private_causes[:1]
            refused(prepared.dispatch_completed)
            assert prepared.private_causes[:1] == first
        assert len(engine_calls) == (0 if case in ('before-cancel','changed-source') else 1)
        assert KEY not in repr(prepared)
        root.finish()
        refused(prepared.check)
        assert root.retained_source_call()._state is state
        if facts is not None:
            assert facts.response_body_for(files['request']) == self_body
        return {'case':case, 'call_completed':facts is not None, 'native_children':0,
                'controls_scope':'physical/DATA', 'once_engine_calls':len(engine_calls)}


class MailboxSourceTransportControls(unittest.TestCase):
    def test_actual_source_factory_closed_family_once_and_response_data(self):
        for case in ('positive', 'alias-loss', 'ceiling', 'over-ceiling', 'key-domain',
                     'certificate', 'raw-reflection', 'escaped-reflection', 'bad-completion',
                     'metadata', 'unreaped-data', 'stderr', 'engine-error', 'before-cancel',
                     'post-cancel', 'changed-source'):
            with self.subTest(case=case), \
                    tempfile.TemporaryDirectory(prefix='mailbox-source-call-cache-', dir=ROOT/'target') as cache:
                result = subprocess.run([sys.executable, '-X', 'pycache_prefix='+cache,
                    '-I', '-B', '-S', __file__, '--child', case], cwd=ROOT,
                    capture_output=True, timeout=18)
                self.assertEqual(result.returncode,0,(case,result.stdout,result.stderr))
                value = json.loads(result.stdout); print(json.dumps(value,sort_keys=True))
                self.assertEqual(value['native_children'],0)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else:
        unittest.main()
