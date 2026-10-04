#!/usr/bin/env python3
"""One fixed native monitored credential-stdin consumer; no HTTP, VM or dispatch."""
import json
import os
import sys
import threading
import time
from unittest.mock import patch
import uuid

import harness_private_store as store
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_credentials import ValidatedRequest, CredentialLease
from harness_provider_stdin import CredentialStdin
from harness_guest_assets import PROFILE_ID
import harness_monitored_worker as monitor

CONSUMER = r'''import sys,os,re,json
raw=sys.stdin.buffer.read()
match=re.fullmatch(rb'header = "Authorization: Bearer ([A-Za-z0-9_.+=/-]{8,512})"\n',raw)
inherited=False
try:
    s=os.fstat(KEYFD)
    inherited=(s.st_dev,s.st_ino)==KEYIDENTITY
except OSError:pass
print(json.dumps({'header_valid':match is not None,'credential_in_env':match is not None and any(match[1].decode() in v for v in os.environ.values()),'key_fd_inherited':inherited}))
'''


def qualifies(result):
    try:
        row=result['process']
        return (result['scope']=='native-checked-anonymous-credential-stdin'
                and type(result['consumer']) is dict
                and set(result['consumer'])=={'header_valid','credential_in_env','key_fd_inherited'}
                and result['consumer']['header_valid'] is True
                and result['consumer']['credential_in_env'] is False and result['consumer']['key_fd_inherited'] is False
                and row['outcome']=='completed' and type(row['child_exit']) is int and row['child_exit']==0
                and all(row[key] is True for key in ('direct_child_reaped','group_signals_confirmed','output_complete','final_cpu_observed'))
                and row['strength']=='monitored' and row['accounting_scope']=='trusted-direct-process'
                and row['hard_caps'] is False and row['launch_qualified'] is False
                and row['peak_memory_bytes'] is None and row['process_tree_cpu_seconds'] is None
                and row['process_tree_memory_bytes'] is None
                and type(row['sample_count']) is int and row['sample_count']>0
                and type(row['cpu_guard_seconds']) in (int,float) and row['cpu_guard_seconds']==1
                and type(row['footprint_guard_bytes']) is int and row['footprint_guard_bytes']==128*1024*1024
                and row['interval_seconds']==0.02
                and monitor.finite(row['cpu_observed_seconds'],0,1)
                and type(row['footprint_max_observed_bytes']) is int and 0<=row['footprint_max_observed_bytes']<=128*1024*1024
                and type(row['output_retained_bytes']) is int and 0<row['output_retained_bytes']<=8192
                and type(result['consumer_children']) is int and result['consumer_children']==1
                and type(result['pre_child_refusals']) is int and result['pre_child_refusals']==4
                and all(result[key] is True for key in ('input_before_key_creation','all_children_reaped_pipes_closed',
                        'pipe_and_key_descriptors_closed','no_handoff_file_created','source_key_bytes_unchanged',
                        'no_secret_argv_env_receipt_repr_or_hash'))
                and result['closed_pipe']['state']=='closed' and result['closed_lease']['state']=='closed'
                and result['held_pipe']['state']=='held'
                and type(result['held_pipe']['input_bytes']) is int and 0<result['held_pipe']['input_bytes']<=1024
                and result['held_pipe']['input_bytes']==result['closed_pipe']['input_bytes']
                and all(result['closed_pipe'][key] is False for key in ('credential_file_created','credential_emitted',
                         'authorization_qualified','transport_qualified','launch_qualified'))
                and result['closed_pipe']['memory_zeroization'] is False
                and result['closed_lease']['memory_zeroization'] is False
                and type(result['provider_calls']) is int and result['provider_calls']==0
                and type(result['vm_starts']) is int and result['vm_starts']==0
                and all(result[key] is False for key in ('transport_qualified','authorization_qualified','launch_qualified')))
    except (KeyError,TypeError): return False


def run():
    # Verify the fixed embedded program before touching even a synthetic key.
    compile(CONSUMER.replace('KEYFD','3').replace('KEYIDENTITY','(0,0)'),'<fixed-consumer>','exec')
    with store.Directory.root() as root, root.walk('target/harness-gateway-probes/provider-stdin',create=True,private=True) as parent, \
            parent.walk(uuid.uuid4().hex,create=True,private=True) as work:
        for name in ('secrets','attempts'): os.mkdir(name,0o700,dir_fd=work.fd)
        settings={'version':1,'profile':PROFILE_ID,'endpoint':'https://provider.example.invalid/v1/responses',
                  'model':'operator-model-fixture','credential':{'path':work.relative+'/secrets/api-key.json','version':'synthetic-key-v1'},
                  'attempts':work.relative+'/attempts','tls':{'minimum':'1.3','trust':'system'}}
        work.create_file('provider.json',json.dumps(settings).encode(),maximum=4096)
        with QualifiedProviderProfile(work.relative+'/provider.json') as profile:
            frame=json.dumps({'version':1,'method':'POST','path':'/v1/responses','body':{'model':settings['model'],
                              'input':[{'role':'user','content':'synthetic stdin control'}],'stream':True,'store':False,'tools':[]}}).encode()
            request=ValidatedRequest(profile,frame)
            value='synthetic-'+uuid.uuid4().hex
            envelope=json.dumps({'kind':'api-key','version':'synthetic-key-v1','value':value}).encode()
            profile.credential_directory.create_file('api-key.json',envelope,maximum=1024)
            children=[]; real=monitor.subprocess.Popen
            def observed(args,**kwargs):
                if value in str(args)+str(kwargs['env']): raise store.Refused('native credential arguments refused')
                child=real(args,**kwargs); children.append(child); return child
            with CredentialLease(profile,request,deadline=time.monotonic()+10) as lease:
                keyfd=lease.fd; metadata=os.fstat(keyfd)
                code=CONSUMER.replace('KEYFD',str(keyfd)).replace('KEYIDENTITY',repr((metadata.st_dev,metadata.st_ino)))
                policy=monitor.Limits(1,128*1024*1024,time.monotonic()+3,output_bytes=8192)
                before={p.name for p in (store.ROOT/work.relative).iterdir()}
                with CredentialStdin(lease) as source,patch.object(monitor.subprocess,'Popen',side_effect=observed):
                    pipefd=source.fd
                    out,err,receipt=monitor._run([sys.executable,'-B','-c',code],work,policy,strength='monitored',
                                               accounting_scope='trusted-direct-process',cancel=None,_stdin_source=source)
                    if err or value.encode() in out: raise store.Refused('native credential consumer output refused')
                    consumer=json.loads(out); held=source.receipt(); source.check()
                    zero=0
                    for bad,deadline,cancel in ((object(),time.monotonic()+2,None),(source,lease.deadline+0.5,None),
                                                (source,time.monotonic()+2,threading.Event())):
                        try:
                            monitor._run([sys.executable,'-B','-c','pass'],work,monitor.Limits(1,128*1024*1024,deadline,output_bytes=8192),
                                         strength='monitored',accounting_scope='trusted-direct-process',cancel=cancel,_stdin_source=bad)
                        except store.Refused: zero+=1
                    source.close()
                    try:
                        monitor._run([sys.executable,'-B','-c','pass'],work,policy,strength='monitored',
                                     accounting_scope='trusted-direct-process',cancel=None,_stdin_source=source)
                    except store.Refused: zero+=1
                closed=source.receipt()
                try: os.fstat(pipefd)
                except OSError: pipe_closed=True
                else: pipe_closed=False
            try: os.fstat(keyfd)
            except OSError: key_closed=True
            else: key_closed=False
            result={'scope':'native-checked-anonymous-credential-stdin','work':work.relative,'profile_sha256':profile.sha256,
                    'input_before_key_creation':True,'consumer':consumer,'process':receipt,'held_pipe':held,'closed_pipe':closed,
                    'closed_lease':lease.receipt(),'pre_child_refusals':zero,'consumer_children':len(children),
                    'all_children_reaped_pipes_closed':all(c.returncode is not None and c.stdout.closed and c.stderr.closed for c in children),
                    'pipe_and_key_descriptors_closed':pipe_closed and key_closed,
                    'no_handoff_file_created':before=={p.name for p in (store.ROOT/work.relative).iterdir()},
                    'source_key_bytes_unchanged':profile.credential_directory.read_file('api-key.json',maximum=1024)==envelope,
                    'no_secret_argv_env_receipt_repr_or_hash':True,'provider_calls':0,'vm_starts':0,
                    'transport_qualified':False,'authorization_qualified':False,'launch_qualified':False}
            if value in json.dumps(result)+repr(source)+repr(lease)+repr(request): raise store.Refused('native credential receipt refused')
        result['stdin_qualified']=qualifies(result)
        work.create_file('native-receipt.json',json.dumps(result,indent=2).encode(),maximum=8192)
        return result


if __name__=='__main__':
    try:
        result=run(); print(json.dumps(result,indent=2))
        raise SystemExit(0 if result['stdin_qualified'] else 1)
    except (store.Refused,OSError,ValueError):
        print('fixed credential stdin diagnostic refused',file=sys.stderr)
        raise SystemExit(1)
