from contextlib import contextmanager
import json
import os
from pathlib import Path
import sys
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_provider_fixture as transport
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_provider_credentials import CredentialLease, ValidatedRequest
from harness_provider_stdin import CredentialStdin
from probe_harness_provider_fixture import consume_pending, missing_task_answer_response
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
