#!/usr/bin/env python3
"""Actual fixed loopback TLS response refusals; no external provider or VM."""

import json
import os
import sys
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
from harness_provider_response import MARKER
from probe_harness_provider_fixture import server, response_case, RESPONSE_CASES, consume_pending
from probe_harness_provider_tls import material, completed
from probe_harness_startup import response_stream


def run():
    with store.Directory.root() as root,root.walk('target/harness-gateway-probes/provider-adverse-responses',create=True,private=True) as parent, \
            parent.walk(uuid.uuid4().hex,create=True,private=True) as work:
        for name in ('secrets','attempts'): os.mkdir(name,0o700,dir_fd=work.fd)
        settings={'version':1,'profile':PROFILE_ID,'endpoint':transport.ENDPOINT,'model':'operator-model-fixture',
            'credential':{'path':work.relative+'/secrets/api-key.json','version':'synthetic-key-v1'},
            'attempts':work.relative+'/attempts','tls':{'minimum':'1.3','trust':'system'}}
        work.create_file('provider.json',json.dumps(settings).encode(),maximum=4096)
        children=[]; real=monitor.subprocess.Popen; engine=monitor._run; value=None; observed=[]
        def child(args, **kwargs):
            if value is not None and value in str(args)+str(kwargs['env']): raise store.Refused('synthetic secret arguments refused')
            actual=real(args,**kwargs);children.append(actual);return actual
        def consumed_engine(*args, **kwargs):
            try: result=engine(*args, **kwargs)
            except monitor.CleanupPending as pending:
                consume_pending(pending);raise store.Refused('fixed TLS cleanup was pending') from None
            observed.append(result)
            return result
        with patch.object(monitor.subprocess,'Popen',side_effect=child),patch.object(monitor,'_run',side_effect=consumed_engine), \
                QualifiedProviderProfile(work.relative+'/provider.json') as profile:
            request=ValidatedRequest(profile,json.dumps({'version':1,'method':'POST','path':'/v1/responses','body':{
                'model':settings['model'],'input':[{'role':'user','content':'synthetic adverse response fixture'}],
                'tools':[],'stream':True,'store':False}}).encode())
            generated=material(work);certificate=work.read_file('certificate.pem',maximum=4096)
            with transport.FixtureRuntime(work) as runtime:
                value='synthetic-'+uuid.uuid4().hex
                envelope=json.dumps({'kind':'api-key','version':'synthetic-key-v1','value':value}).encode()
                profile.credential_directory.create_file('api-key.json',envelope,maximum=1024)
                with CredentialLease(profile,request,deadline=time.monotonic()+5) as initial:
                    initial.check();work.create_file('request.json',request.encoded,maximum=2*1024*1024)
                cases={};fds=[]
                with transport.HeldBytes(work,'request.json',request.encoded,maximum=2*1024*1024) as body, \
                        transport.HeldBytes(work,'certificate.pem',certificate,maximum=4096) as ca:
                    fds.extend((body.fd,ca.fd,runtime.curl.fd))
                    for case in RESPONSE_CASES:
                        before=len(observed);child_before=len(children);accepted=None;refused=False
                        with CredentialLease(profile,request,deadline=time.monotonic()+5) as lease,CredentialStdin(lease) as source:
                            fds.extend((lease.fd,source.fd))
                            with server(work,request,value,case) as (port,state):
                                try: accepted,process=transport.dispatch(lease,source,runtime,body,ca,port,work)
                                except store.Refused as error:
                                    if str(error)!='fixed protected TLS fixture refused' or value in str(error):
                                        raise store.Refused('coarse fixture refusal required') from None
                                    refused=True
                            if len(observed)!=before+1: raise store.Refused('exact actual child observation required')
                            raw,diagnostic,process=observed[-1]
                            status,content_type,expected=response_case(case,value)
                            if case!='oversize':
                                expected_meta=MARKER+str(status).encode()+b'\n0\n0\n'+content_type.encode()+b'\n'
                                bytes_match=raw==expected+expected_meta
                            else: bytes_match=raw==expected[:len(raw)]
                            cases[case]={'refused':refused,'accepted_data':accepted is not None,
                                'response_matches':accepted is not None and accepted.body==response_stream(),
                                'private_child_bytes_match_fixed_case':bytes_match,'diagnostic_bytes':len(diagnostic),
                                'planned_body_bytes':len(expected),'credential_http_children':len(children)-child_before,
                                'process':process,**state}
                            # Reflected output is retained only in trusted memory.
                            observed[-1]=(b'',b'',process)
                    body.check();ca.check();runtime.check()
            closed=True
            for fd in fds:
                try:os.fstat(fd)
                except OSError:pass
                else:closed=False
            report={'scope':'actual-fixed-protected-TLS-adverse-responses','work':work.relative,'profile_sha256':profile.sha256,
                'material':generated,'runtime_query':runtime.query,'cases':cases,'public_children':len(children),
                'fixture_http_posts':sum(len(row['requests']) for row in cases.values()),
                'all_children_reaped_pipes_closed':all(c.returncode is not None and c.stdout.closed and c.stderr.closed for c in children),
                'all_held_descriptors_closed':closed,'source_key_bytes_unchanged':profile.credential_directory.read_file('api-key.json',maximum=1024)==envelope,
                'source_request_bytes_unchanged':work.read_file('request.json',maximum=2*1024*1024)==request.encoded,
                'source_certificate_bytes_unchanged':work.read_file('certificate.pem',maximum=4096)==certificate,
                'no_header_or_raw_response_file':{p.name for p in (store.ROOT/work.relative).iterdir()}=={
                    'secrets','attempts','provider.json','openssl.cnf','certificate.pem','server-key.pem','request.json'},
                'input_before_key_creation':True,'reflection_check_before_request_persistence':True,
                'provider_calls':0,'vm_starts':0,'production_transport_qualified':False,'authorization_qualified':False,'launch_qualified':False}
            if value in json.dumps(report): raise store.Refused('private matrix result required')
        report['matrix_qualified']=qualifies(report)
        work.create_file('native-receipt.json',json.dumps(report,indent=2).encode(),maximum=32768)
        return report


def qualifies(report):
    try:
        if report['scope']!='actual-fixed-protected-TLS-adverse-responses' or set(report['cases'])!=set(RESPONSE_CASES): return False
        for key,expected in (('public_children',len(RESPONSE_CASES)+2),('fixture_http_posts',len(RESPONSE_CASES)),('provider_calls',0),('vm_starts',0)):
            if type(report[key]) is not int or report[key]!=expected: return False
        if not all(completed(report[key],success=True) for key in ('material','runtime_query')): return False
        if any(report[key] is not True for key in ('all_children_reaped_pipes_closed','all_held_descriptors_closed',
            'source_key_bytes_unchanged','source_request_bytes_unchanged','source_certificate_bytes_unchanged',
            'no_header_or_raw_response_file','input_before_key_creation','reflection_check_before_request_persistence')): return False
        if any(report[key] is not False for key in ('production_transport_qualified','authorization_qualified','launch_qualified')): return False
        for case,row in report['cases'].items():
            positive=case=='positive';process=row['process']
            if row['refused'] is not (not positive) or row['accepted_data'] is not positive or row['response_matches'] is not positive: return False
            if row['private_child_bytes_match_fixed_case'] is not True or row['threads_consumed'] is not True: return False
            for key,expected in (('credential_http_children',1),('diagnostic_bytes',0),('handler_errors',0)):
                if type(row[key]) is not int or row[key]!=expected: return False
            if type(row['pre_http_disconnects']) is not int or not 0<=row['pre_http_disconnects']<=1: return False
            if len(row['requests'])!=1: return False
            request=row['requests'][0]
            if request['method']!='POST' or request['tls']!='TLSv1.3' or request['credential_in_body'] is not False: return False
            if any(request[key] is not True for key in ('path_matches','host_matches','body_matches','content_type_matches','authorization_matches')): return False
            if type(row['planned_body_bytes']) is not int or not 0<row['planned_body_bytes']<=transport.OUTPUT_BYTES+64: return False
            if case!='oversize':
                if not completed(process,success=True): return False
                content_type='application/json' if case=='type' else 'text/event-stream'
                metadata_bytes=len(MARKER+b'200\n0\n0\n'+content_type.encode()+b'\n')
                total=row['planned_body_bytes']+metadata_bytes
                if process['output_retained_bytes']!=total or process['output_observed_bytes']!=total: return False
            elif (process['outcome']!='output_limit' or process['direct_child_reaped'] is not True or process['group_signals_confirmed'] is not True
                    or process['output_complete'] is not False or type(process['output_observed_bytes']) is not int
                    or process['output_observed_bytes']<=transport.OUTPUT_BYTES
                    or type(process['output_retained_bytes']) is not int or not 0<=process['output_retained_bytes']<=transport.OUTPUT_BYTES
                    or process['strength']!='monitored' or process['accounting_scope']!='trusted-direct-process'
                    or process['hard_caps'] is not False or process['launch_qualified'] is not False
                    or process['peak_memory_bytes'] is not None or process['process_tree_cpu_seconds'] is not None
                    or process['process_tree_memory_bytes'] is not None
                    or type(process['child_exit']) is not int or type(process['sample_count']) is not int or process['sample_count']<=0
                    or type(process['cpu_guard_seconds']) not in (int,float) or process['cpu_guard_seconds']!=2
                    or type(process['footprint_guard_bytes']) is not int or process['footprint_guard_bytes']!=128*1024*1024
                    or process['interval_seconds']!=0.02 or not monitor.finite(process['cpu_observed_seconds'],0,2)
                    or type(process['footprint_max_observed_bytes']) is not int or not 0<=process['footprint_max_observed_bytes']<=128*1024*1024
                    or not monitor.finite(process['elapsed_seconds'],0,10)): return False
        return True
    except (KeyError,TypeError,ValueError): return False


if __name__=='__main__':
    try:
        report=run();print(json.dumps(report,indent=2))
        raise SystemExit(0 if report['matrix_qualified'] else 1)
    except (store.Refused,OSError,ValueError):
        print('fixed adverse TLS response diagnostic refused',file=sys.stderr)
        raise SystemExit(1)
