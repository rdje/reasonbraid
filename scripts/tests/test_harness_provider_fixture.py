from contextlib import contextmanager
import json
import os
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_provider_fixture as transport
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_provider_credentials import CredentialLease, ValidatedRequest
from harness_provider_stdin import CredentialStdin
from probe_harness_provider_fixture import (
    consume_pending, missing_task_answer_response, FixedTaskResponses, TASK_ANSWERS, server,
    MAILBOX_CEILING_ANSWER, mailbox_ceiling_response,
    mailbox_usage_response,
)
from probe_harness_startup import response_stream
from test_harness_provider_credentials import key_fixture, frame, KEY
from test_harness_provider_response import output, process

CA=b'-----BEGIN CERTIFICATE-----\nprivate synthetic fixture\n-----END CERTIFICATE-----\n'


class PublicTool:
    def __init__(self,name): self.name=name; self.path=Path('/public/provider-curl'); self.closed=False
    def check(self):
        if self.closed: raise store.Refused('closed fixture tool')
    def close(self): self.closed=True


@contextmanager
def inputs():
    with key_fixture() as (work,profile,_):
        request=ValidatedRequest(profile,frame(profile))
        with CredentialLease(profile,request,deadline=time.monotonic()+5) as lease:
            work.create_file('request.json',request.encoded,maximum=2*1024*1024)
            work.create_file('certificate.pem',CA)
            with patch.object(transport,'Executable',PublicTool),patch.object(transport,'qualify_runtime',return_value={'query':True}), \
                    transport.FixtureRuntime(work) as runtime, transport.HeldBytes(work,'request.json',request.encoded,maximum=2*1024*1024) as body, \
                    transport.HeldBytes(work,'certificate.pem',CA,maximum=4096) as ca, CredentialStdin(lease) as source:
                yield lease,source,runtime,body,ca,work


class ProviderFixtureControls(unittest.TestCase):
    def test_fixed_absent_usage_omits_whole_object_without_inventing_counts(self):
        events = [json.loads(line[6:]) for line in mailbox_usage_response('absent').decode().splitlines()
                  if line.startswith('data: ')]
        self.assertEqual(events[3]['delta'], 'reasonbraid synthetic startup response')
        responses = [event['response'] for event in events if 'response' in event]
        self.assertEqual(len(responses), 2)
        self.assertTrue(all('usage' not in response for response in responses))
        self.assertEqual(responses[-1]['status'], 'completed')
        with self.assertRaises(store.Refused):
            with server(None, object(), KEY, held_mailbox_usage='absent'):
                self.fail('unheld absent-usage selector accepted')

    def test_fixed_over_bound_usage_retains_exact_counts_without_clamping(self):
        for case, expected in (('over-input', (11, 1)), ('over-output', (1, 2049))):
            packet = mailbox_usage_response(case)
            events = [json.loads(line[6:]) for line in packet.decode().splitlines()
                      if line.startswith('data: ')]
            usage = events[-1]['response']['usage']
            self.assertEqual((usage['input_tokens'], usage['output_tokens']), expected)
            self.assertTrue(all(type(usage[k]) is int for k in ('input_tokens', 'output_tokens')))
            self.assertEqual(usage['total_tokens'], sum(expected))
            self.assertEqual(events[3]['delta'], 'reasonbraid synthetic startup response')
            with self.assertRaises(store.Refused):
                with server(None, object(), KEY, held_mailbox_usage=case):
                    self.fail('unheld over-bound response selector accepted')

    def test_fixed_held_usage_keeps_unknown_and_zero_independent_of_totals_and_details(self):
        for case in ('unknown', 'zero'):
            packet = mailbox_usage_response(case)
            events = [json.loads(line[6:]) for line in packet.decode().splitlines()
                      if line.startswith('data: ')]
            usage = events[-1]['response']['usage']
            self.assertEqual(usage['total_tokens'], 73)
            self.assertEqual(usage['input_tokens_details'], {'cached_tokens': 7})
            self.assertEqual(usage['output_tokens_details'], {'reasoning_tokens': 11})
            for field in ('input_tokens', 'output_tokens'):
                if case == 'unknown':
                    self.assertNotIn(field, usage)
                else:
                    self.assertIs(type(usage[field]), int)
                    self.assertEqual(usage[field], 0)
            with self.assertRaises(store.Refused):
                with server(None, object(), KEY, held_mailbox_usage=case):
                    self.fail('unheld mailbox usage selector accepted')
        for bad in (None, True, 0, {}, 'caller'):
            with self.assertRaises(store.Refused):
                mailbox_usage_response(bad)
        for bad in (True, 0, {}, 'caller'):
            with self.assertRaises(store.Refused):
                with server(None, object(), KEY, held_mailbox_usage=bad):
                    self.fail('untyped mailbox usage selector accepted')
        with self.assertRaises(store.Refused):
            with server(None, object(), KEY, arrival=threading.Event(), release=threading.Event(),
                        held_mailbox_usage='zero', held_mailbox_ceiling=True):
                self.fail('combined held response modes accepted')

    def test_fixed_held_mailbox_answer_preserves_full_utf8_without_widening_generic_capture(self):
        raw = MAILBOX_CEILING_ANSWER.encode('utf-8')
        self.assertEqual(len(raw), 65536)
        self.assertEqual(raw[:2], b'\r\n')
        self.assertEqual(raw[-5:], b'\t x\r\n')
        with self.assertRaises(UnicodeDecodeError):
            raw[:1500].decode('utf-8')
        packet = mailbox_ceiling_response()
        self.assertEqual(transport.OUTPUT_BYTES, 16384)
        self.assertGreater(len(packet), transport.OUTPUT_BYTES)
        self.assertLessEqual(len(packet), 2*1024*1024)
        events = [json.loads(line[6:]) for line in packet.decode().splitlines() if line.startswith('data: ')]
        self.assertEqual(events[3]['delta'], MAILBOX_CEILING_ANSWER)
        self.assertEqual(events[-1]['response']['output'][0]['content'][0]['text'], MAILBOX_CEILING_ANSWER)
        for bad in (None, 1, 'full', True):
            with self.assertRaises(store.Refused):
                with server(None, object(), KEY, held_mailbox_ceiling=bad):
                    self.fail('unheld or untyped full fixture selector accepted')

    def test_default_response_bytes_and_bounded_text_are_preserved(self):
        import hashlib
        self.assertEqual(hashlib.sha256(response_stream()).hexdigest(),
                         '9db12608c44a364c1731f3bf80222f57c1938a1ca9814fbe49c8c1e2817563ed')
        answer = 'literal quote " and newline\n雪'
        events = [json.loads(line[6:]) for line in response_stream(answer=answer).decode().splitlines()
                  if line.startswith('data: ')]
        self.assertEqual(len(events), 6)
        self.assertEqual(events[3]['delta'], answer)
        self.assertEqual(events[4]['item']['content'][0]['text'], answer)
        self.assertEqual(events[5]['response']['output'][0]['content'][0]['text'], answer)
        for bad in (None, True, b'bytes', '', 'x'*1025, '雪'*342, '\ud800'):
            with self.assertRaises(ValueError): response_stream(answer=bad)

    def test_two_fixed_task_answers_are_distinct_bounded_and_exhaust(self):
        responses = FixedTaskResponses()
        packets = []
        for expected, answer in enumerate(TASK_ANSWERS):
            index, packet = responses.next_response()
            self.assertEqual(index, expected)
            self.assertLessEqual(len(packet), 16384)
            events = [json.loads(line[6:]) for line in packet.decode().splitlines()
                      if line.startswith('data: ')]
            self.assertEqual(events[3]['delta'], answer)
            self.assertEqual(events[-1]['response']['output'][0]['content'][0]['text'], answer)
            packets.append(packet)
        self.assertNotEqual(packets[0], packets[1])
        with self.assertRaisesRegex(store.Refused, 'sequence exhausted'):
            responses.next_response()

    def test_fixed_task_answer_selection_is_unique_across_actual_threads(self):
        responses = FixedTaskResponses()
        start = threading.Barrier(3)
        packets, errors = [], []
        def take():
            try:
                start.wait(timeout=2)
                packets.append(responses.next_response())
            except Exception as error: errors.append(error)
        threads = [threading.Thread(target=take) for _ in range(2)]
        for thread in threads: thread.start()
        start.wait(timeout=2)
        for thread in threads: thread.join(timeout=2)
        self.assertTrue(all(not thread.is_alive() for thread in threads))
        self.assertEqual(errors, [])
        self.assertEqual(sorted(index for index, _ in packets), [0, 1])
        with self.assertRaises(store.Refused): responses.next_response()

    def test_two_answer_fixture_incompatible_selectors_refuse_before_material(self):
        cases = [{'distinct_task_answers': bad} for bad in (1, 'true', None)]
        cases += [{'distinct_task_answers': True, **extra} for extra in (
            {'case': 'status'}, {'tls_version': '1.2-only'}, {'action_mode': 'filesystem'},
            {'arrival': threading.Event()}, {'release': threading.Event()},
            {'missing_task_answer': True}, {'redirect_port': 12345},
        )]
        for options in cases:
            with self.assertRaisesRegex(store.Refused, '^fixed unheld two-task response fixture required$'):
                with server(None, None, 'synthetic-unused', **options):
                    self.fail('incompatible fixture reached TLS material')

    def test_missing_task_answer_fixture_completes_source_without_agent_message(self):
        data = missing_task_answer_response()
        self.assertLessEqual(len(data), 2048)
        events = [json.loads(line[6:]) for line in data.decode().splitlines()
                  if line.startswith('data: ')]
        self.assertEqual([event['type'] for event in events],
                         ['response.created', 'response.completed'])
        self.assertEqual([event['sequence_number'] for event in events], [0, 1])
        self.assertTrue(all(event['response']['output'] == [] for event in events))
        self.assertEqual(events[-1]['response']['status'], 'completed')
        self.assertEqual(events[-1]['response']['usage']['output_tokens'], 0)
        self.assertNotIn(b'output_text', data)
        self.assertNotEqual(data, response_stream())

    def test_held_private_file_is_readonly_cursor_independent_and_closes(self):
        with inputs() as (_,_,_,body,_,_):
            os.lseek(body.fd,0,os.SEEK_END);body.check();body.rewind()
            self.assertEqual(os.read(body.fd,len(body.expected)),body.expected)
            self.assertNotIn(KEY,repr(body))
            with self.assertRaises(OSError): os.write(body.fd,b'changed')
            fd=body.fd
        with self.assertRaises(OSError): os.fstat(fd)

    def test_same_bytes_name_replacement_or_in_place_change_refuses(self):
        for replacement in (True,False):
            with inputs() as (_,_,_,body,_,work):
                if replacement:
                    os.rename('request.json','original.json',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                    work.create_file('request.json',body.expected,maximum=2*1024*1024)
                else:
                    fd=os.open('request.json',os.O_WRONLY,dir_fd=work.fd)
                    try: os.pwrite(fd,b' ',0)
                    finally: os.close(fd)
                with self.assertRaises(store.Refused): body.check()

    def test_arguments_are_bounded_fixed_route_stdin_header_and_exact_two_fds(self):
        with inputs() as (lease,source,runtime,body,ca,_):
            args=transport.arguments(runtime,12345,body,ca)
            self.assertEqual(len(args),32);self.assertEqual(args[-1],transport.ENDPOINT)
            self.assertIn(transport.HOST+':443:127.0.0.1:12345',args)
            self.assertIn('@/dev/fd/'+str(body.fd),args);self.assertIn('/dev/fd/'+str(ca.fd),args)
            self.assertIn('--tlsv1.3',args);self.assertIn('--tls-max',args)
            self.assertNotIn('--location',args);self.assertNotIn('--insecure',args);self.assertNotIn(KEY,str(args))
            for port in (True,0,65536,'12345'):
                with self.assertRaises(store.Refused): transport.arguments(runtime,port,body,ca)
            self.assertNotIn(lease.fd,(body.fd,ca.fd));self.assertNotIn(source.fd,(body.fd,ca.fd))

    def test_actual_engine_result_is_filtered_and_output_never_used_as_guest_authority(self):
        with inputs() as (lease,source,runtime,body,ca,work):
            raw=output()
            with patch.object(monitor,'_run',return_value=(raw,b'',process(raw))) as run:
                accepted,evidence=transport.dispatch(lease,source,runtime,body,ca,12345,work)
            self.assertEqual(accepted.body,response_stream());self.assertFalse(accepted.receipt()['usage_qualified'])
            self.assertIs(evidence,run.return_value[2]);self.assertEqual(run.call_args.kwargs['_pass_fds'],(body.fd,ca.fd))
            self.assertIs(run.call_args.kwargs['_stdin_source'],source)
            self.assertLessEqual(run.call_args.args[2].deadline,lease.deadline)

    def test_wrong_source_raw_runtime_or_wrong_body_refuses_without_child(self):
        with inputs() as (lease,source,runtime,body,ca,work),patch.object(monitor,'_run') as run:
            for bad_source,bad_runtime,bad_body in ((object(),runtime,body),(source,runtime.curl,body),(source,runtime,ca)):
                with self.assertRaises(store.Refused): transport.dispatch(lease,bad_source,bad_runtime,bad_body,ca,12345,work)
            run.assert_not_called()

    def test_closed_runtime_changed_CA_and_expired_lease_refuse_without_child(self):
        for case in ('runtime','ca','deadline'):
            with inputs() as (lease,source,runtime,body,ca,work),patch.object(monitor,'_run') as run:
                if case=='runtime': runtime.close()
                elif case=='ca':
                    os.rename('certificate.pem','original.pem',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                    work.create_file('certificate.pem',CA)
                else: lease.deadline=time.monotonic()-1
                with self.assertRaises(store.Refused): transport.dispatch(lease,source,runtime,body,ca,12345,work)
                run.assert_not_called()

    def test_reflection_or_partial_actual_child_has_only_coarse_error_and_no_retry(self):
        with inputs() as (lease,source,runtime,body,ca,work):
            raw=output(b'data: '+json.dumps({'type':'response.completed','text':KEY}).encode()+b'\n\n')
            bad=process(output());bad['outcome']='cleanup_unknown'
            for data,err,evidence in ((raw,b'',process(raw)),(output(),b'private diagnostic',process(output())),(output(),b'',bad)):
                with patch.object(monitor,'_run',return_value=(data,err,evidence)) as run:
                    with self.assertRaises(store.Refused) as error: transport.dispatch(lease,source,runtime,body,ca,12345,work)
                    self.assertEqual(str(error.exception),'fixed protected TLS fixture refused');self.assertNotIn(KEY,str(error.exception))
                    self.assertEqual(run.call_count,1)

    def test_cleanup_pending_transfers_actual_handle_and_retains_caller_ownership(self):
        with inputs() as (lease,source,runtime,body,ca,work):
            pending=monitor.CleanupPending(object(),{'outcome':'cleanup_unknown'})
            with patch.object(monitor,'_run',side_effect=pending):
                with self.assertRaises(monitor.CleanupPending) as error: transport.dispatch(lease,source,runtime,body,ca,12345,work)
            self.assertIs(error.exception,pending)
            lease.check();source.check();body.check();ca.check();runtime.check()

    def test_probe_cleanup_waits_for_actual_reaping_and_closes_both_pipes(self):
        from io import BytesIO
        from types import SimpleNamespace
        child=SimpleNamespace(returncode=None,stdout=BytesIO(),stderr=BytesIO())
        attempts=[]
        def consumed(actual):
            self.assertIs(actual,child);attempts.append(actual)
            if len(attempts)==1: raise store.Refused('still owned')
            actual.returncode=-9
        with patch.object(monitor.owned,'kill_and_reap',side_effect=consumed) as cleanup,patch.object(transport.time,'sleep'):
            consume_pending(monitor.CleanupPending(child,{'outcome':'cleanup_unknown'}))
            self.assertEqual(cleanup.call_count,2)
        self.assertTrue(child.stdout.closed and child.stderr.closed)

    def test_runtime_query_requires_exact_version_backend_complete_child_and_closes_on_failure(self):
        for raw,stderr in ((b'curl 8.7.1 libcurl/8.7.1 LibreSSL/3.3.6\n',b''),
                           (b'curl 8.22.0 libcurl/8.22.0 other TLS\n',b''),
                           (b'curl 8.22.0 libcurl/8.22.0 OpenSSL/3.6.4 \n',b'diagnostic')):
            with key_fixture() as (work,_,_),patch.object(transport,'Executable',PublicTool), \
                    patch.object(monitor,'monitored_command',return_value=(raw,stderr,process(raw+stderr))):
                with self.assertRaises(store.Refused): transport.FixtureRuntime(work)
        raw=b'curl 8.22.0 libcurl/8.22.0 OpenSSL/3.6.4 \n'
        with key_fixture() as (work,_,_),patch.object(transport,'Executable',PublicTool), \
                patch.object(monitor,'monitored_command',return_value=(raw,b'',process(raw))):
            with transport.FixtureRuntime(work) as runtime:self.assertEqual(runtime.curl.name,'provider-curl')
            self.assertTrue(runtime.curl.closed)

    def test_empty_oversized_missing_symlink_or_public_file_refuses_without_leaked_reader(self):
        with inputs() as (_,_,_,_,_,work):
            for name,expected,maximum in (('request.json',b'',16),('request.json',b'x'*17,16),('missing',b'x',16)):
                with self.assertRaises((store.Refused,OSError)): transport.HeldBytes(work,name,expected,maximum=maximum)
            os.symlink('request.json','link',dir_fd=work.fd)
            with self.assertRaises(OSError): transport.HeldBytes(work,'link',b'x',maximum=16)
            work.create_file('public',b'x');os.chmod('public',0o644,dir_fd=work.fd)
            with self.assertRaises(store.Refused): transport.HeldBytes(work,'public',b'x',maximum=16)
