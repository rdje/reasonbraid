#!/usr/bin/env python3
"""Fixed synthetic credential TLS trust, cancellation and identity census."""

import json
import os
from pathlib import Path
import shutil
import sys
import threading
import time
from unittest.mock import patch
import uuid

import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as transport
from harness_provider_credentials import CredentialLease, ValidatedRequest
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_stdin import CredentialStdin
from harness_guest_assets import PROFILE_ID
from probe_harness_provider_fixture import server, consume_pending
from probe_harness_provider_tls import material, completed, run_command
from probe_harness_startup import response_stream

CASES=('positive','untrusted-ca','wrong-name','tls12-only','cancelled','deadline')
PRE_CASES=('port','precancel','preexpired','body-replaced','ca-replaced','key-replaced','profile-replaced')


def wrong_name_material(work):
    tool=shutil.which('openssl')
    if tool is None: raise store.Refused('public fixture TLS tool unavailable')
    work.create_file('openssl.cnf',b'[req]\ndistinguished_name=dn\n[dn]\n')
    for name in ('certificate.pem','server-key.pem'): work.create_file(name,b'')
    _,_,process=run_command([str(Path(tool).resolve(strict=True)),'req','-x509','-newkey','rsa:2048','-nodes','-days','1',
        '-subj','/CN=wrong.example.invalid','-config','openssl.cnf',
        '-addext','subjectAltName=DNS:wrong.example.invalid','-keyout','server-key.pem','-out','certificate.pem'],work)
    if not completed(process,success=True): raise store.Refused('bounded wrong-name generation refused')
    work.read_file('certificate.pem',maximum=4096);work.read_file('server-key.pem',maximum=4096)
    return process


def run():
    with store.Directory.root() as root,root.walk('target/harness-gateway-probes/provider-lifecycle',create=True,private=True) as parent, \
            parent.walk(uuid.uuid4().hex,create=True,private=True) as work, \
            work.walk('alternate-ca',create=True,private=True) as alternate,work.walk('wrong-name',create=True,private=True) as wrong:
        for name in ('secrets','attempts'): os.mkdir(name,0o700,dir_fd=work.fd)
        settings={'version':1,'profile':PROFILE_ID,'endpoint':transport.ENDPOINT,'model':'operator-model-fixture',
            'credential':{'path':work.relative+'/secrets/api-key.json','version':'synthetic-key-v1'},
            'attempts':work.relative+'/attempts','tls':{'minimum':'1.3','trust':'system'}}
        profile_bytes=json.dumps(settings).encode();work.create_file('provider.json',profile_bytes,maximum=4096)
        children=[];observed=[];real=monitor.subprocess.Popen;engine=monitor._run;value=None
        def child(args,**kwargs):
            if value is not None and value in str(args)+str(kwargs['env']): raise store.Refused('synthetic secret arguments refused')
            actual=real(args,**kwargs);children.append(actual);return actual
        def consumed_engine(*args,**kwargs):
            try:result=engine(*args,**kwargs)
            except monitor.CleanupPending as pending:
                consume_pending(pending);raise store.Refused('fixed TLS cleanup was pending') from None
            observed.append(result);return result
        with patch.object(monitor.subprocess,'Popen',side_effect=child),patch.object(monitor,'_run',side_effect=consumed_engine), \
                QualifiedProviderProfile(work.relative+'/provider.json') as profile:
            request=ValidatedRequest(profile,json.dumps({'version':1,'method':'POST','path':'/v1/responses','body':{
                'model':settings['model'],'input':[{'role':'user','content':'synthetic TLS lifecycle fixture'}],
                'tools':[],'stream':True,'store':False}}).encode())
            generated={'main':material(work),'alternate':material(alternate),'wrong-name':wrong_name_material(wrong)}
            certificate=work.read_file('certificate.pem',maximum=4096)
            alternate_cert=alternate.read_file('certificate.pem',maximum=4096);wrong_cert=wrong.read_file('certificate.pem',maximum=4096)
            work.create_file('alternate-ca.pem',alternate_cert);work.create_file('wrong-name-ca.pem',wrong_cert)
            with transport.FixtureRuntime(work) as runtime:
                value='synthetic-'+uuid.uuid4().hex;envelope=json.dumps({'kind':'api-key','version':'synthetic-key-v1','value':value}).encode()
                profile.credential_directory.create_file('api-key.json',envelope,maximum=1024)
                with CredentialLease(profile,request,deadline=time.monotonic()+5) as initial:
                    initial.check();work.create_file('request.json',request.encoded,maximum=2*1024*1024)
                fds=[runtime.curl.fd];cases={};pre={}
                for case in CASES:
                    hold=case in ('cancelled','deadline');cancel=threading.Event()
                    arrival=threading.Event() if hold else None;release=threading.Event() if hold else None
                    controller=None;controller_state={'arrival_seen':False,'cancel_after_arrival':False,'controller_consumed':True}
                    before=len(observed);child_before=len(children);accepted=None;refused=False
                    ca_name='alternate-ca.pem' if case=='untrusted-ca' else 'wrong-name-ca.pem' if case=='wrong-name' else 'certificate.pem'
                    ca_bytes=alternate_cert if case=='untrusted-ca' else wrong_cert if case=='wrong-name' else certificate
                    with CredentialLease(profile,request,deadline=time.monotonic()+(0.15 if case=='deadline' else 5),cancel=cancel) as lease, \
                            transport.HeldBytes(work,'request.json',request.encoded,maximum=2*1024*1024) as body, \
                            transport.HeldBytes(work,ca_name,ca_bytes,maximum=4096) as ca,CredentialStdin(lease) as source:
                        fds.extend((lease.fd,body.fd,ca.fd,source.fd))
                        with server(work,request,value,tls_version='1.2-only' if case=='tls12-only' else '1.3',
                                    tls_directory=wrong if case=='wrong-name' else None,arrival=arrival,release=release) as (port,state):
                            if case=='cancelled':
                                def cancel_after_arrival():
                                    controller_state['arrival_seen']=arrival.wait(1)
                                    if controller_state['arrival_seen']:
                                        cancel.set();controller_state['cancel_after_arrival']=True
                                controller=threading.Thread(target=cancel_after_arrival);controller.start()
                            try:
                                try:accepted,process=transport.dispatch(lease,source,runtime,body,ca,port,work)
                                except store.Refused as error:
                                    if str(error)!='fixed protected TLS fixture refused': raise
                                    refused=True
                            finally:
                                if hold:release.set()
                                if controller is not None:
                                    controller.join(timeout=2);controller_state['controller_consumed']=not controller.is_alive()
                                    if controller.is_alive(): raise store.Refused('fixture cancellation controller pending')
                        if len(observed)!=before+1: raise store.Refused('actual lifecycle child observation required')
                        raw,diagnostic,process=observed[-1]
                        if value.encode() in raw or value.encode() in diagnostic: raise store.Refused('private lifecycle reflection refused')
                        cases[case]={'refused':refused,'accepted_data':accepted is not None,
                            'response_matches':accepted is not None and accepted.body==response_stream(),
                            'credential_http_children':len(children)-child_before,'stdout_bytes':len(raw),'diagnostic_bytes':len(diagnostic),
                            'no_key_in_private_diagnostic':True,'process':process,**state,**controller_state}
                        observed[-1]=(b'',b'',process)
                for case in PRE_CASES:
                    cancel=threading.Event();before=len(children);observation_before=len(observed);changed=False;same=False
                    with CredentialLease(profile,request,deadline=time.monotonic()+5,cancel=cancel) as lease, \
                            transport.HeldBytes(work,'request.json',request.encoded,maximum=2*1024*1024) as body, \
                            transport.HeldBytes(work,'certificate.pem',certificate,maximum=4096) as ca,CredentialStdin(lease) as source:
                        fds.extend((lease.fd,body.fd,ca.fd,source.fd))
                        if case in ('body-replaced','ca-replaced','key-replaced','profile-replaced'):
                            directory=profile.credential_directory if case=='key-replaced' else work
                            name,original,data,held=(('request.json','original-request.json',request.encoded,body.fd) if case=='body-replaced' else
                                ('certificate.pem','original-certificate.pem',certificate,ca.fd) if case=='ca-replaced' else
                                ('api-key.json','original-key.json',envelope,lease.fd) if case=='key-replaced' else
                                ('provider.json','original-provider.json',profile_bytes,profile.fd))
                            metadata=os.fstat(held);os.rename(name,original,src_dir_fd=directory.fd,dst_dir_fd=directory.fd)
                            directory.create_file(name,data,maximum=2*1024*1024 if case=='body-replaced' else 4096)
                            named=os.stat(name,dir_fd=directory.fd,follow_symlinks=False)
                            changed=(metadata.st_dev,metadata.st_ino)!=(named.st_dev,named.st_ino)
                            same=os.pread(held,len(data)+1,0)==data and directory.read_file(name,maximum=2*1024*1024 if case=='body-replaced' else 4096)==data
                        elif case=='precancel':cancel.set()
                        elif case=='preexpired':lease.deadline=time.monotonic()-1
                        refused=False
                        try:transport.dispatch(lease,source,runtime,body,ca,True if case=='port' else 12345,work)
                        except store.Refused as error:
                            refused=str(error)=='fixed protected TLS fixture refused' and value not in str(error)
                        pre[case]={'refused':refused,'child_starts':len(children)-before,'actual_engine_results':len(observed)-observation_before,
                            'same_byte_replacement':same,'held_named_identity_changed':changed}
            closed=True
            for fd in fds:
                try:os.fstat(fd)
                except OSError:pass
                else:closed=False
            report={'scope':'actual-fixed-protected-TLS-lifecycle','work':work.relative,'profile_sha256':profile.sha256,
                'material':generated,'runtime_query':runtime.query,'cases':cases,'pre_child':pre,'public_children':len(children),
                'fixture_http_posts':sum(len(row['requests']) for row in cases.values()),
                'all_children_reaped_pipes_closed':all(c.returncode is not None and c.stdout.closed and c.stderr.closed for c in children),
                'all_held_descriptors_closed':closed,'source_key_bytes_unchanged':profile.credential_directory.read_file('api-key.json',maximum=1024)==envelope,
                'source_request_bytes_unchanged':work.read_file('request.json',maximum=2*1024*1024)==request.encoded,
                'source_certificate_bytes_unchanged':work.read_file('certificate.pem',maximum=4096)==certificate,
                'original_and_replacement_objects_retained':all((store.ROOT/work.relative/name).exists() for name in
                    ('original-request.json','original-certificate.pem','original-provider.json','secrets/original-key.json')),
                'provider_calls':0,'vm_starts':0,'production_transport_qualified':False,'authorization_qualified':False,'launch_qualified':False}
            if value in json.dumps(report): raise store.Refused('private lifecycle result required')
        report['lifecycle_qualified']=qualifies(report)
        work.create_file('native-receipt.json',json.dumps(report,indent=2).encode(),maximum=32768)
        return report


def qualifies(report):
    try:
        if report['scope']!='actual-fixed-protected-TLS-lifecycle' or set(report['cases'])!=set(CASES) or set(report['pre_child'])!=set(PRE_CASES): return False
        for key,expected in (('public_children',10),('fixture_http_posts',3),('provider_calls',0),('vm_starts',0)):
            if type(report[key]) is not int or report[key]!=expected:return False
        if set(report['material'])!={'main','alternate','wrong-name'} or not all(completed(row,success=True) for row in report['material'].values()):return False
        if not completed(report['runtime_query'],success=True):return False
        if any(report[key] is not True for key in ('all_children_reaped_pipes_closed','all_held_descriptors_closed','source_key_bytes_unchanged',
            'source_request_bytes_unchanged','source_certificate_bytes_unchanged','original_and_replacement_objects_retained')):return False
        if any(report[key] is not False for key in ('production_transport_qualified','authorization_qualified','launch_qualified')):return False
        for case,row in report['cases'].items():
            positive=case=='positive';hold=case in ('cancelled','deadline');http=positive or hold;p=row['process']
            if row['refused'] is not (not positive) or row['accepted_data'] is not positive or row['response_matches'] is not positive:return False
            if row['threads_consumed'] is not True or row['controller_consumed'] is not True or row['no_key_in_private_diagnostic'] is not True:return False
            if type(row['credential_http_children']) is not int or row['credential_http_children']!=1 or type(row['handler_errors']) is not int or row['handler_errors']!=0:return False
            if any(type(row[key]) is not int or not 0<=row[key]<=16384 for key in ('stdout_bytes','diagnostic_bytes')):return False
            total=row['stdout_bytes']+row['diagnostic_bytes']
            if any(type(p[key]) is not int or p[key]!=total for key in ('output_observed_bytes','output_retained_bytes')):return False
            if len(row['requests'])!=int(http) or row['response_hold_timed_out'] is not False:return False
            if row['response_hold_observed'] is not hold or row['response_hold_released'] is not hold:return False
            for counter in ('pre_http_disconnects','post_http_disconnects'):
                if type(row[counter]) is not int or not 0<=row[counter]<=1:return False
            if http:
                req=row['requests'][0]
                if req['method']!='POST' or req['tls']!='TLSv1.3' or req['credential_in_body'] is not False:return False
                if any(req[key] is not True for key in ('path_matches','host_matches','body_matches','content_type_matches','authorization_matches')):return False
            if positive:
                if not completed(p,success=True) or row['diagnostic_bytes']!=0:return False
            elif not hold:
                if not completed(p,success=False) or p['child_exit']!=(35 if case=='tls12-only' else 60):return False
            else:
                if (p['outcome']!=case or p['direct_child_reaped'] is not True or p['group_signals_confirmed'] is not True
                        or p['output_complete'] is not False or type(p['child_exit']) is not int or row['stdout_bytes']!=0
                        or row['diagnostic_bytes']!=0 or p['strength']!='monitored' or p['hard_caps'] is not False
                        or p['launch_qualified'] is not False or p['peak_memory_bytes'] is not None
                        or p['process_tree_cpu_seconds'] is not None or p['process_tree_memory_bytes'] is not None
                        or p['accounting_scope']!='trusted-direct-process' or type(p['sample_count']) is not int or p['sample_count']<=0
                        or type(p['cpu_guard_seconds']) not in (int,float) or p['cpu_guard_seconds']!=2
                        or type(p['footprint_guard_bytes']) is not int or p['footprint_guard_bytes']!=128*1024*1024
                        or p['interval_seconds']!=0.02 or not monitor.finite(p['cpu_observed_seconds'],0,2)
                        or type(p['footprint_max_observed_bytes']) is not int or not 0<=p['footprint_max_observed_bytes']<=128*1024*1024
                        or not monitor.finite(p['elapsed_seconds'],0,10)):return False
                if case=='cancelled' and (row['arrival_seen'] is not True or row['cancel_after_arrival'] is not True):return False
        for case,row in report['pre_child'].items():
            if row['refused'] is not True:return False
            if any(type(row[k]) is not int or row[k]!=0 for k in ('child_starts','actual_engine_results')):return False
            replaced=case.endswith('-replaced')
            if row['same_byte_replacement'] is not replaced or row['held_named_identity_changed'] is not replaced:return False
        return True
    except (KeyError,TypeError,ValueError,IndexError):return False


if __name__=='__main__':
    try:
        report=run();print(json.dumps(report,indent=2));raise SystemExit(0 if report['lifecycle_qualified'] else 1)
    except (store.Refused,OSError,ValueError):
        print('fixed credential TLS lifecycle diagnostic refused',file=sys.stderr);raise SystemExit(1)
