import json
import os
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_monitored_worker as monitor
import harness_provider_stdin as stdin
import harness_provider_credentials as credentials
import harness_private_store as store
from test_harness_provider_credentials import key_fixture, frame, KEY
from test_harness_monitored_worker import arguments, limits
import probe_harness_provider_stdin as probe


def lease(profile, *, cancel=None):
    return credentials.CredentialLease(profile,credentials.ValidatedRequest(profile,frame(profile)),
                                       deadline=time.monotonic()+5,cancel=cancel)


def run(source, work, policy=None, cancel=None):
    return monitor._run(arguments('import sys; data=sys.stdin.buffer.read(); print(data.startswith(b\'header = "Authorization: Bearer \') and data.endswith(b\'"\\n\'))'),
                        work,policy or limits(),strength='monitored',accounting_scope='trusted-direct-process',
                        cancel=cancel,_stdin_source=source)


def native_report():
    row={'outcome':'completed','child_exit':0,'direct_child_reaped':True,'group_signals_confirmed':True,
         'output_complete':True,'final_cpu_observed':True,'strength':'monitored','accounting_scope':'trusted-direct-process',
         'hard_caps':False,'launch_qualified':False,'peak_memory_bytes':None,'process_tree_cpu_seconds':None,
         'process_tree_memory_bytes':None,'sample_count':2,'cpu_guard_seconds':1,'footprint_guard_bytes':128*1024*1024,
         'interval_seconds':0.02,'cpu_observed_seconds':0.01,'footprint_max_observed_bytes':8192,'output_retained_bytes':100}
    pipe={'state':'closed','input_bytes':74,'memory_zeroization':False,'credential_file_created':False,'credential_emitted':False,
          'authorization_qualified':False,'transport_qualified':False,'launch_qualified':False}
    return {'scope':'native-checked-anonymous-credential-stdin','consumer':{'header_valid':True,'credential_in_env':False,'key_fd_inherited':False},
            'process':row,'consumer_children':1,'pre_child_refusals':4,'input_before_key_creation':True,
            'all_children_reaped_pipes_closed':True,'pipe_and_key_descriptors_closed':True,'no_handoff_file_created':True,
            'source_key_bytes_unchanged':True,'no_secret_argv_env_receipt_repr_or_hash':True,'closed_pipe':pipe,
            'held_pipe':{**pipe,'state':'held'},'closed_lease':{'state':'closed','memory_zeroization':False},
            'provider_calls':0,'vm_starts':0,'transport_qualified':False,'authorization_qualified':False,'launch_qualified':False}


class CredentialStdinControls(unittest.TestCase):
    def test_fixed_embedded_native_consumer_compiles_before_key_work(self):
        compiled=compile(probe.CONSUMER.replace('KEYFD','3').replace('KEYIDENTITY','(0,0)'),'<fixed-consumer>','exec')
        self.assertIsNotNone(compiled)
        with self.assertRaises(SyntaxError):compile("match=rb'header\n'",'<old-unescaped-source>','exec')

    def test_native_predicate_requires_exact_boolean_and_consumed_guarded_identity(self):
        self.assertTrue(probe.qualifies(native_report()))
        for field,bad in (('header_valid',1),('credential_in_env',0),('key_fd_inherited',0)):
            value=native_report();value['consumer'][field]=bad;self.assertFalse(probe.qualifies(value))
        for field,bad in (('outcome','cleanup_unknown'),('child_exit',True),('direct_child_reaped',False),
                          ('group_signals_confirmed',False),('hard_caps',True),('sample_count',0),
                          ('cpu_observed_seconds',float('nan')),('footprint_guard_bytes',256*1024*1024)):
            value=native_report();value['process'][field]=bad;self.assertFalse(probe.qualifies(value))
        for field,bad in (('consumer_children',2),('pre_child_refusals',3),('provider_calls',False),('vm_starts',1),
                          ('no_handoff_file_created',False),('transport_qualified',True)):
            value=native_report();value[field]=bad;self.assertFalse(probe.qualifies(value))
        value=native_report();value['closed_pipe']['credential_emitted']=True;self.assertFalse(probe.qualifies(value))
        value=native_report();value['held_pipe']['input_bytes']=True;self.assertFalse(probe.qualifies(value))

    def test_exact_readonly_pipe_no_file_or_public_credential_and_closed_endpoints(self):
        with key_fixture() as (work,profile,data),lease(profile) as key:
            before=set((store.ROOT/work.relative).iterdir())
            with stdin.CredentialStdin(key) as source:
                fd=source.fd;source.check()
                expected=b'header = "Authorization: Bearer '+KEY.encode()+b'"\n'
                self.assertEqual(os.read(fd,1024),expected)
                self.assertEqual(os.read(fd,1),b'')
                with self.assertRaises(OSError):os.write(fd,b'changed')
                self.assertNotIn(KEY,repr(source)+json.dumps(source.receipt()))
                self.assertFalse(source.receipt()['memory_zeroization'])
            with self.assertRaises(OSError):os.fstat(fd)
            self.assertEqual(source.receipt()['state'],'closed')
            self.assertEqual(set((store.ROOT/work.relative).iterdir()),before)
            self.assertEqual(profile.credential_directory.read_file('api-key.json'),data)

    def test_maximum_safe_key_header_exceeds_PIPE_BUF_without_blocking(self):
        with key_fixture() as (_,profile,_):
            os.unlink('api-key.json',dir_fd=profile.credential_directory.fd)
            value=json.dumps({'kind':'api-key','version':profile.settings.credential_version,'value':'x'*512}).encode()
            profile.credential_directory.create_file('api-key.json',value,maximum=1024)
            with lease(profile) as key,stdin.CredentialStdin(key) as source:
                received=os.read(source.fd,1024)
                self.assertEqual(received,key.curl_stdin());self.assertGreater(len(received),512)
                self.assertLessEqual(len(received),1024)

    def test_monitored_private_seam_consumes_standard_stdin_without_argv_env_secret(self):
        with key_fixture() as (work,profile,_),lease(profile) as key,stdin.CredentialStdin(key) as source:
            children=[];original=monitor.subprocess.Popen
            def observed(args,**kwargs):
                self.assertNotIn(KEY,str(args)+str(kwargs['env']))
                self.assertEqual(kwargs['stdin'],source.fd)
                child=original(args,**kwargs);children.append(child);return child
            with patch.object(monitor.subprocess,'Popen',side_effect=observed):out,err,result=run(source,work)
            self.assertEqual(out,b'True\n');self.assertEqual(err,b'')
            self.assertEqual(result['outcome'],'completed');self.assertTrue(result['group_signals_confirmed'])
            self.assertTrue(result['direct_child_reaped']);self.assertTrue(result['output_complete'])
            self.assertTrue(all(c.stdout.closed and c.stderr.closed for c in children))
            source.check()

    def test_closed_wrong_source_long_worker_or_cancel_mismatch_refuse_before_child(self):
        with key_fixture() as (work,profile,_),lease(profile) as key,stdin.CredentialStdin(key) as source:
            with patch.object(monitor.subprocess,'Popen') as launch:
                for bad in (object(),False):
                    with self.assertRaises(store.Refused):run(bad,work)
                with self.assertRaises(store.Refused):run(source,work,limits(deadline=key.deadline+0.5))
                with self.assertRaises(store.Refused):run(source,work,cancel=threading.Event())
                with self.assertRaises(store.Refused):
                    monitor._run(arguments('pass'),work,limits(),strength='monitored',
                                 accounting_scope='trusted-direct-process',cancel=None,
                                 _stdin_source=source,input_asset=object())
                source.close()
                with self.assertRaises(store.Refused):run(source,work)
                launch.assert_not_called()

    def test_replaced_pipe_closed_key_cancel_and_key_name_changes_refuse(self):
        with key_fixture() as (_,profile,_),lease(profile) as key,stdin.CredentialStdin(key) as source:
            reader,writer=os.pipe()
            try:
                os.dup2(reader,source.fd,inheritable=False)
                with self.assertRaises(store.Refused):source.check()
            finally:os.close(reader);os.close(writer)
        with key_fixture() as (_,profile,_),lease(profile) as key,stdin.CredentialStdin(key) as source:
            key.close()
            with self.assertRaises(store.Refused):source.check()
        with key_fixture() as (_,profile,_):
            cancel=threading.Event()
            with lease(profile,cancel=cancel) as key,stdin.CredentialStdin(key) as source:
                cancel.set()
                with self.assertRaises(store.Refused):source.check()
        with key_fixture() as (_,profile,_),lease(profile) as key,stdin.CredentialStdin(key) as source:
            os.rename('api-key.json','old-key',src_dir_fd=profile.credential_directory.fd,dst_dir_fd=profile.credential_directory.fd)
            with self.assertRaises(store.Refused):source.check()

    def test_expired_lease_and_uncertain_cleanup_never_qualify_handoff(self):
        with key_fixture() as (work,profile,_),lease(profile) as key,stdin.CredentialStdin(key) as source:
            with patch.object(credentials.time,'monotonic',return_value=key.deadline+1):
                with self.assertRaises(store.Refused):source.check()
            original=monitor.owned.kill_and_reap
            def uncertain(child):
                original(child)
                raise store.Refused('cleanup report unknown')
            with patch.object(monitor.owned,'kill_and_reap',side_effect=uncertain):out,err,result=run(source,work)
            self.assertEqual(result['outcome'],'cleanup_unknown')
            self.assertFalse(result['group_signals_confirmed']);self.assertTrue(result['direct_child_reaped'])
            source.check()  # lease/pipe remain held until the consumed result

    def test_constructor_full_pipe_and_launch_failure_close_owned_descriptors(self):
        with key_fixture() as (work,profile,_),lease(profile) as key:
            opened=[];original=stdin.os.pipe
            def tracked():
                pair=original();opened.extend(pair);return pair
            with patch.object(stdin.os,'pipe',side_effect=tracked),patch.object(stdin.os,'write',side_effect=BlockingIOError):
                with self.assertRaises(store.Refused) as error:stdin.CredentialStdin(key)
            self.assertEqual(str(error.exception),'protected credential stdin refused')
            for fd in opened:
                with self.assertRaises(OSError):os.fstat(fd)
            with stdin.CredentialStdin(key) as source:
                fd=source.fd
                with patch.object(monitor.subprocess,'Popen',side_effect=OSError('private diagnostic')):
                    with self.assertRaises(store.Refused):run(source,work)
            with self.assertRaises(OSError):os.fstat(fd)
