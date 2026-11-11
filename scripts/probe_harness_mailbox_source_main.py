#!/usr/bin/env python3
"""Actual unchanged fixed-source main TLS diagnostic; no Node/VM/billing grant."""
from contextlib import ExitStack
import hashlib
import json
import os
import selectors
import signal
import socket
import sys
import threading
import time
from unittest.mock import patch
import uuid

from harness_guest_assets import PROFILE_ID
from harness_guest_input_capsule import encode_capsule, source_pin
from harness_mailbox_call_wire import call_frame, parse_call
from harness_mailbox_fixture import full_response
from harness_mailbox_provider import MODEL, MAX_REQUEST_BYTES
from harness_mailbox_request_inputs import MailboxValidatedRequest
from harness_mailbox_source_channel import CLOCK_STARTED
from harness_mailbox_source_startup import BOOTSTRAP
from harness_mailbox_source_wire import preparation_frame
import harness_mailbox_source_messages as wire
import harness_monitored_worker as monitor
import harness_owned_child as owned
import harness_private_store as store
from harness_provider_credentials import CredentialLease, guard
import harness_provider_fixture as transport
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_stdin import CredentialStdin
from harness_runtime_dependencies import PublicCommandCleanupPending
from probe_harness_mailbox_input import sample_bytes, ANSWER
from probe_harness_mailbox_source_transport import _channels, _rights, _finish_child, request_bytes
from probe_harness_mailbox_source_child import closed, transfer
from probe_harness_provider_fixture import server
from probe_harness_provider_tls import material, completed

SCOPE='actual-fixed-source-main-full-mailbox-tls-diagnostic'
ENTRY='scripts/harness_mailbox_source_worker.py'
PENDING_ENTRY='scripts/probe_harness_mailbox_source_main_pending_child.py'
PROTOCOL_CASES=('parent-eof','zero-dispatch','foreign-call','expired-dispatch')
TLS_CASES=('wrong-trust','tls12-only','raw-key','escaped-value','escaped-key')
CANCEL_CASES=('cancelled','parent-read-failure')
PENDING_FLAGS=('actual_pending_child','first_failure_is_pending','native_scope_retained',
    'child_unreaped_before_recovery','first_cause_retained','material_and_inputs_held',
    'parent_reader_retained','finish_retains_actual_pending','child_reaped_after_recovery',
    'child_pipes_closed_after_recovery','launch_material_absent','native_children_reaped',
    'native_pipes_closed','runtime_query_joined','root_finished','parent_reader_joined',
    'native_scope_joined','header_retired','stdin_retired','pending_cause_retained',
    'first_failure_group_retained','original_pending_process_unchanged')
PARENT_FLAGS=('validated_before_key_creation','raw_request_unchanged','key_file_unchanged',
    'parent_held_fds_closed','parent_children_reaped','parent_child_pipes_closed',
    'source_group_cleanup_confirmed','source_stdio_copies_closed','fixture_threads_consumed',
    'response_readback_matches','private_python_cache_empty','key_current_through_source_join',
    'source_exited_before_parent_signals')
SOURCE_FLAGS=('ready_matched','dispatch_sent','response_received','completion_received','complete_call_matched')
REPORT_FIELDS=frozenset(PARENT_FLAGS)|{'scope','case','source_entrypoint','work','host_profile',
    'input_bytes','input_sha256','request_bytes','request_sha256','source_native_child_count',
    'source_native_rows_observed','live_provider_calls','vm_starts','original_node_qualified',
    'production_transport_qualified','launch_qualified','runtime_qualification_renewed',
    'source','source_exit','http_requests','material','closed_key','closed_stdin','parent_native_children',
    'source_read_error_kind','source_error_log','response_not_created',
    'alternative_tls_material','fixture_responses_written','parent_cancel_probe','source_pending_probe'}


class _SourceEnded(store.Refused):
    """Actual unreaped source exit before complete bytes, never an unused proof."""


class _ControlledParentReadFailure(RuntimeError):
    """Fixed diagnostic interruption after real POST arrival, before reply I/O."""


def _read(fd,count,child,cut):
    data=bytearray()
    with selectors.DefaultSelector() as selector:
        selector.register(fd,selectors.EVENT_READ)
        while len(data)<count:
            guard(cut,None)
            try:
                piece=os.read(fd,count-len(data))
            except (BlockingIOError,InterruptedError):
                piece=None
            if piece:
                data.extend(piece)
                continue
            if piece==b'' or owned.exited_unreaped(child):
                # Exit can race the first nonblocking read; consume any final
                # actual buffered bytes before declaring an incomplete frame.
                try:piece=os.read(fd,count-len(data))
                except (BlockingIOError,InterruptedError):piece=None
                if piece:
                    data.extend(piece)
                    continue
                raise _SourceEnded('source exited before complete private bytes')
            selector.select(min(.02,max(0,cut-time.monotonic())))
    return bytes(data)


def _message(fd,parser,child,cut):
    size=int.from_bytes(_read(fd,4,child,cut),'big')
    if not 1<=size<=wire.MAX_FRAME_BYTES:
        raise store.Refused('bounded original source-main metadata required')
    return parser(_read(fd,size,child,cut))


def _exchange(profile,work,body,ca,key,source,port,call_value,cache,case,arrival=None):
    owned.available()
    child,failure=None,None
    cleanup=[]
    observed={**dict.fromkeys(SOURCE_FLAGS,False),'response_bytes':None,'response_sha256':None,
              'calls':None,'input_tokens':None,'output_tokens':None}
    result={'source':observed,'source_read_error_kind':None,'parent_cancel_probe':None}
    first_read_failure=None
    with _channels() as (bootstrap,child_bootstrap,bridge,child_bridge,pairs):
        (incoming,node_write),(node_read,outgoing),(reply_read,reply_write)=pairs
        environment={'PATH':os.environ.get('PATH',os.defpath),'LANG':'C','LC_ALL':'C',
            'HOME':str(store.ROOT/cache.relative),'TMPDIR':str(store.ROOT/cache.relative),
            'XDG_CACHE_HOME':str(store.ROOT/cache.relative),'PYTHONNOUSERSITE':'1'}
        command=[sys.executable,'-I','-B','-S','-X','pycache_prefix='+str(store.ROOT/cache.relative),
                 str(store.ROOT/(PENDING_ENTRY if case=='cleanup-pending' else ENTRY))]
        try:
            saved=signal.pthread_sigmask(signal.SIG_BLOCK,
                signal.valid_signals()-{signal.SIGKILL,signal.SIGSTOP})
            try:
                child=monitor.subprocess.Popen(command,stdin=child_bootstrap,stdout=child_bridge,
                    stderr=reply_write.fd,close_fds=True,start_new_session=True,
                    cwd=store.ROOT/work.relative,env=environment)
            finally:
                signal.pthread_sigmask(signal.SIG_SETMASK,saved)
            child_bootstrap.close();child_bridge.close()
            key.check();body.check();ca.check();profile.check();source.check()
            _rights(bootstrap,BOOTSTRAP,[incoming.fd,outgoing.fd,source.fd],key.deadline)
            bootstrap.shutdown(socket.SHUT_WR)
            if _read(node_read.fd,len(CLOCK_STARTED),child,key.deadline)!=CLOCK_STARTED:
                raise store.Refused('original source-main clock required')
            key.check()
            lifetime=int((key.deadline-time.monotonic())*1000)
            transfer(node_write.fd,preparation_frame({'protocol':5,'kind':'prepare_mailbox_source',
                'provider_profile':profile.relative,'fixture_port':port,'lifetime_ms':lifetime,
                'call':call_value}),key.deadline,writing=True)
            descriptors=[work.fd,body.fd,ca.fd,profile.fd,profile.directory.fd,
                profile.credential_directory.fd,profile.attempts.fd,profile.root.fd]
            pins=[source_pin(fd,role,work.device) for role,fd in enumerate(descriptors)]
            _rights(bridge,encode_capsule(call_value['scope_id'],call_value['sequence'],pins),
                descriptors,key.deadline)
            expected=parse_call(call_frame(call_value)[4:])
            ready=_message(node_read.fd,wire.parse_ready,child,key.deadline)
            if ready.call!=expected or ready.response_bytes!=wire.MAX_RESPONSE_BYTES:
                raise store.Refused('complete original source-main Ready required')
            observed['ready_matched']=True
            key.check();body.check();ca.check()
            if case=='parent-eof':
                node_write.close()
            else:
                dispatched=dict(call_value)
                if case=='foreign-call':dispatched['request_sha256']='0'*64
                frame=wire.dispatch_frame({'protocol':5,'kind':wire.DISPATCH,
                    'call':dispatched,'response_bytes':wire.MAX_RESPONSE_BYTES})
                if case=='zero-dispatch':frame=b'\0'*4
                if case=='expired-dispatch':
                    # Source captured its five-second wait before Ready I/O.
                    # Parent key/overall cut remains live; no new source timer.
                    time.sleep(5.1)
                    key.check()
                transfer(node_write.fd,frame,key.deadline,writing=True)
                observed['dispatch_sent']=True
                if case in CANCEL_CASES:
                    if arrival is None or not arrival.wait(min(2,max(0,key.deadline-time.monotonic()))):
                        raise store.Refused('actual main POST arrival required before cancellation')
                    key.check()
                    result['parent_cancel_probe']={'post_arrived':True,'control_closed':False,
                        'first_read_failure':None,'first_failure_preserved':False}
                    if case=='parent-read-failure':
                        first_read_failure=_ControlledParentReadFailure('controlled first main parent reply interruption')
                        raise first_read_failure
                    node_write.close()
                    result['parent_cancel_probe']['control_closed']=node_write.fd==-1 and node_write.error is None
                try:
                    response=_message(reply_read.fd,wire.parse_response,child,key.deadline)
                    if response.call!=expected:
                        raise store.Refused('original source-main response Call required')
                    raw=_read(reply_read.fd,response.response_bytes,child,key.deadline)
                    if hashlib.sha256(raw).hexdigest()!=response.response_sha256:
                        raise store.Refused('complete original source-main body digest required')
                    complete=_message(node_read.fd,wire.parse_completed,child,key.deadline)
                    if (complete.call!=expected or complete.response_bytes!=len(raw)
                            or complete.response_sha256!=response.response_sha256):
                        raise store.Refused('same original source-main completion required')
                    key.check()
                    work.create_file('source-response.raw',raw,maximum=wire.MAX_RESPONSE_BYTES)
                    observed.update(response_received=True,completion_received=True,complete_call_matched=True,
                        response_bytes=len(raw),response_sha256=response.response_sha256,calls=complete.calls,
                        input_tokens=complete.input_tokens,output_tokens=complete.output_tokens)
                except _SourceEnded as error:
                    if case=='positive':raise
                    result['source_read_error_kind']=type(error).__name__
            # Reading completion is earlier than the source's final current
            # check. Keep its actual control writer/key/inputs until source exit.
            while not owned.exited_unreaped(child):
                key.check();guard(key.deadline,None);time.sleep(.01)
        except BaseException as error:
            failure=error
        finally:
            if child is not None:
                for close in (node_write.close,bootstrap.close,bridge.close):
                    try:close()
                    except BaseException as error:cleanup.append(error)
                if result['parent_cancel_probe'] is not None:
                    result['parent_cancel_probe']['control_closed']=node_write.fd==-1 and node_write.error is None
                try:_finish_child(child)
                except BaseException as error:cleanup.append(error)
        if child is None:
            if failure is not None:raise failure
            raise store.Refused('actual source-main child required')
        try:key.check()
        except BaseException as error:cleanup.append(error)
        if cleanup:
            if failure is not None:cleanup.insert(0,failure)
            raise BaseExceptionGroup('source-main flow and joined cleanup failures',cleanup)
        if failure is not None:
            if failure is not first_read_failure or case!='parent-read-failure':raise failure
            result['source_read_error_kind']=type(failure).__name__
            result['parent_cancel_probe'].update(first_read_failure=type(failure).__name__,first_failure_preserved=True)
        result.update(source_exit=child.returncode,source_group_cleanup_confirmed=True,
            key_current_through_source_join=True,source_exited_before_parent_signals=True)
    result['source_stdio_copies_closed']=(child_bootstrap.fileno()==child_bridge.fileno()==-1
        and all(end.fd==-1 and end.error is None for end in (incoming,outgoing,reply_write)))
    return result


def qualifies(report):
    """Grade closed diagnostic DATA only; run() supplies actual observations."""
    try:
        if type(report) is not dict or type(report.get('source')) is not dict:
            return False
        if set(report) not in (REPORT_FIELDS,REPORT_FIELDS|{'diagnostic_qualified'}):
            return False
        if (type(report.get('http_requests')) is not list or len(report['http_requests'])!=1
                or type(report['http_requests'][0]) is not dict):
            return False
        original=sample_bytes();raw=request_bytes(original);body=full_response(ANSWER)
        source=report['source'];request=report['http_requests'][0]
        return (report['scope']==SCOPE and report['case']=='positive'
            and report['source_entrypoint']==ENTRY and monitor.supported_host_profile(report['host_profile'])
            and all(report[name] is True for name in PARENT_FLAGS)
            and all(source[name] is True for name in SOURCE_FLAGS)
            and set(source)==set(SOURCE_FLAGS)|{'response_bytes','response_sha256','calls','input_tokens','output_tokens'}
            and type(report['source_exit']) is int and report['source_exit']==0
            and type(report['parent_native_children']) is int and report['parent_native_children']==2
            and report['source_native_child_count'] is None and report['source_native_rows_observed'] is False
            and report['source_read_error_kind'] is None and report['source_error_log'] is None
            and report['response_not_created'] is False
            and report['alternative_tls_material'] is None
            and report['parent_cancel_probe'] is None and report['source_pending_probe'] is None
            and type(report['fixture_responses_written']) is int and report['fixture_responses_written']==1
            and type(report['input_bytes']) is int and report['input_bytes']==len(original)
            and report['input_sha256']==hashlib.sha256(original).hexdigest()
            and type(report['request_bytes']) is int and report['request_bytes']==len(raw)
            and report['request_sha256']==request['body_sha256']==hashlib.sha256(raw).hexdigest()
            and type(source['response_bytes']) is int and source['response_bytes']==len(body)
            and source['response_sha256']==hashlib.sha256(body).hexdigest()
            and all(type(source[name]) is int and source[name]==1 for name in ('calls','input_tokens','output_tokens'))
            and len(report['http_requests'])==1 and request['method']=='POST' and request['tls']=='TLSv1.3'
            and request['credential_in_body'] is False and all(request[name] is True for name in
                ('path_matches','host_matches','body_matches','content_type_matches','authorization_matches'))
            and report['closed_key']['state']==report['closed_stdin']['state']=='closed'
            and completed(report['material'],success=True)
            and all(type(report[name]) is int and report[name]==0 for name in ('live_provider_calls','vm_starts'))
            and all(report[name] is False for name in ('original_node_qualified','production_transport_qualified',
                'launch_qualified','runtime_qualification_renewed')))
    except (KeyError,TypeError,ValueError,IndexError):
        return False


def _refusal_common(report, *, pending=False):
    """Shared observed lifetime/input facts; no execution authority from DATA."""
    try:
        if type(report) is not dict or set(report) not in (REPORT_FIELDS,REPORT_FIELDS|{'diagnostic_qualified'}):
            return False
        source=report['source'];original=sample_bytes();raw=request_bytes(original)
        return (report['scope']==SCOPE and report['source_entrypoint']==(PENDING_ENTRY if pending else ENTRY)
            and monitor.supported_host_profile(report['host_profile'])
            and all(report[name] is True for name in PARENT_FLAGS if name!='response_readback_matches')
            and report['response_readback_matches'] is False and report['response_not_created'] is True
            and ((type(report['source_native_child_count']) is int and report['source_native_child_count']==2
                and report['source_native_rows_observed'] is True and type(report['source_pending_probe']) is dict)
                if pending else (report['source_native_child_count'] is None
                    and report['source_native_rows_observed'] is False and report['source_pending_probe'] is None))
            and report['closed_key']['state']==report['closed_stdin']['state']=='closed'
            and type(report['input_bytes']) is int and report['input_bytes']==len(original)
            and report['input_sha256']==hashlib.sha256(original).hexdigest()
            and type(report['request_bytes']) is int and report['request_bytes']==len(raw)
            and report['request_sha256']==hashlib.sha256(raw).hexdigest()
            and type(source) is dict
            and set(source)==set(SOURCE_FLAGS)|{'response_bytes','response_sha256','calls','input_tokens','output_tokens'}
            and source['ready_matched'] is True
            and all(source[name] is False for name in ('response_received','completion_received','complete_call_matched'))
            and all(source[name] is None for name in ('response_bytes','response_sha256','calls','input_tokens','output_tokens'))
            and completed(report['material'],success=True)
            and all(type(report[name]) is int and report[name]==0 for name in ('live_provider_calls','vm_starts'))
            and all(report[name] is False for name in ('original_node_qualified','production_transport_qualified',
                'launch_qualified','runtime_qualification_renewed')))
    except (KeyError,TypeError,ValueError):
        return False


def qualifies_protocol(report):
    """Protocol refusal DATA only, never known-unused/refund or replay authority."""
    try:
        if not _refusal_common(report) or type(report['case']) is not str or report['case'] not in PROTOCOL_CASES:
            return False
        case=report['case']
        return (type(report['parent_native_children']) is int and report['parent_native_children']==2
            and type(report['source_exit']) is int and report['source_exit']==(0 if case=='parent-eof' else 1)
            and report['source_read_error_kind']==(None if case=='parent-eof' else '_SourceEnded')
            and report['source_error_log']==(None if case=='parent-eof' else report['work']+'/attempts/call-1/source-error.log')
            and type(report['http_requests']) is list and not report['http_requests']
            and report['source']['dispatch_sent'] is (case!='parent-eof')
            and report['alternative_tls_material'] is None
            and report['parent_cancel_probe'] is None
            and type(report['fixture_responses_written']) is int and report['fixture_responses_written']==0)
    except (KeyError,TypeError,ValueError):
        return False


def qualifies_tls(report):
    """Real TLS/reflection refusal observations, without invented source rows."""
    try:
        if not _refusal_common(report) or type(report['case']) is not str or report['case'] not in TLS_CASES:
            return False
        case=report['case'];handshake=case in ('wrong-trust','tls12-only')
        if (type(report['source_exit']) is not int or report['source_exit']!=1
                or type(report['parent_native_children']) is not int
                or report['parent_native_children']!=(3 if case=='wrong-trust' else 2)
                or report['source']['dispatch_sent'] is not True or report['parent_cancel_probe'] is not None
                or report['source_read_error_kind']!='_SourceEnded'
                or report['source_error_log']!=report['work']+'/attempts/call-1/source-error.log'
                or type(report['http_requests']) is not list
                or type(report['fixture_responses_written']) is not int
                or report['fixture_responses_written']!=(0 if handshake else 1)):
            return False
        if case=='wrong-trust':
            if not completed(report['alternative_tls_material'],success=True):return False
        elif report['alternative_tls_material'] is not None:return False
        if handshake:return not report['http_requests']
        if len(report['http_requests'])!=1 or type(report['http_requests'][0]) is not dict:return False
        request=report['http_requests'][0]
        return (request['method']=='POST' and request['tls']=='TLSv1.3'
            and request['body_sha256']==report['request_sha256'] and request['credential_in_body'] is False
            and all(request[name] is True for name in
                ('path_matches','host_matches','body_matches','content_type_matches','authorization_matches')))
    except (KeyError,TypeError,ValueError,IndexError):
        return False


def qualifies_cancel(report):
    """Held-POST cancellation facts; no source-internal status or no-use claim."""
    try:
        if not _refusal_common(report) or type(report['case']) is not str or report['case'] not in CANCEL_CASES:
            return False
        case=report['case'];probe=report['parent_cancel_probe']
        if (type(probe) is not dict or set(probe)!={'post_arrived','control_closed','first_read_failure',
                'first_failure_preserved','hold_observed','hold_released','hold_timed_out'}):
            return False
        fault=case=='parent-read-failure'
        if (not all(probe[name] is True for name in ('post_arrived','control_closed','hold_observed','hold_released'))
                or probe['hold_timed_out'] is not False or probe['first_failure_preserved'] is not fault
                or probe['first_read_failure']!=('_ControlledParentReadFailure' if fault else None)
                or report['source_read_error_kind']!=('_ControlledParentReadFailure' if fault else '_SourceEnded')
                or type(report['source_exit']) is not int or report['source_exit']!=1
                or type(report['parent_native_children']) is not int or report['parent_native_children']!=2
                or report['source']['dispatch_sent'] is not True or report['alternative_tls_material'] is not None
                or report['source_error_log']!=report['work']+'/attempts/call-1/source-error.log'
                or type(report['fixture_responses_written']) is not int or report['fixture_responses_written'] not in (0,1)
                or type(report['http_requests']) is not list or len(report['http_requests'])!=1):
            return False
        request=report['http_requests'][0]
        return (type(request) is dict and request['method']=='POST' and request['tls']=='TLSv1.3'
            and request['body_sha256']==report['request_sha256'] and request['credential_in_body'] is False
            and all(request[name] is True for name in
                ('path_matches','host_matches','body_matches','content_type_matches','authorization_matches')))
    except (KeyError,TypeError,ValueError,IndexError):
        return False


def qualifies_pending(report):
    """Closed fault-wrapper DATA; original uncertainty survives actual recovery."""
    from probe_harness_mailbox_source_pending import _uncertain_process
    try:
        if not _refusal_common(report,pending=True) or report['case']!='cleanup-pending':
            return False
        probe=report['source_pending_probe']
        fields=set(PENDING_FLAGS)|{'scope','main_status','original_roots','injected_refusals',
            'native_recoveries','native_children','inspection_errors','recovered_child_exit',
            'original_pending_process','retained_process'}
        if (set(probe)!=fields or probe['scope']!='actual-main-pending-post-cleanup-observation'
                or not all(probe[name] is True for name in PENDING_FLAGS)
                or not all(type(probe[name]) is int and probe[name]==expected for name,expected in
                    (('main_status',1),('original_roots',1),('injected_refusals',1),('native_recoveries',1),
                     ('native_children',2),('inspection_errors',0),('recovered_child_exit',0)))
                or not _uncertain_process(probe['original_pending_process'])
                or not _uncertain_process(probe['retained_process'])
                or json.dumps(probe['original_pending_process'],sort_keys=True,allow_nan=False)
                    !=json.dumps(probe['retained_process'],sort_keys=True,allow_nan=False)
                or type(report['source_exit']) is not int or report['source_exit']!=1
                or type(report['parent_native_children']) is not int or report['parent_native_children']!=2
                or report['source_read_error_kind']!='_SourceEnded'
                or report['source_error_log']!=report['work']+'/attempts/call-1/source-error.log'
                or report['source']['dispatch_sent'] is not True
                or report['parent_cancel_probe'] is not None or report['alternative_tls_material'] is not None
                or type(report['fixture_responses_written']) is not int or report['fixture_responses_written']!=1
                or type(report['http_requests']) is not list or len(report['http_requests'])!=1):
            return False
        request=report['http_requests'][0]
        return (type(request) is dict and request['method']=='POST' and request['tls']=='TLSv1.3'
            and request['body_sha256']==report['request_sha256'] and request['credential_in_body'] is False
            and all(request[name] is True for name in
                ('path_matches','host_matches','body_matches','content_type_matches','authorization_matches')))
    except (KeyError,TypeError,ValueError,IndexError):
        return False


def _run_case(case):
    if type(case) is not str or case not in ('positive','cleanup-pending',*PROTOCOL_CASES,*TLS_CASES,*CANCEL_CASES):
        raise store.Refused('fixed source-main diagnostic case required')
    original=sample_bytes();raw=request_bytes(original)
    relative='target/harness-gateway-probes/mailbox-source-main/'+uuid.uuid4().hex
    report={'scope':SCOPE,'case':case,'source_entrypoint':PENDING_ENTRY if case=='cleanup-pending' else ENTRY,'work':relative,
        'host_profile':monitor.host_profile(),'input_bytes':len(original),'input_sha256':hashlib.sha256(original).hexdigest(),
        'request_bytes':len(raw),'request_sha256':hashlib.sha256(raw).hexdigest(),
        'source_native_child_count':None,'source_native_rows_observed':False,'live_provider_calls':0,'vm_starts':0,
        'original_node_qualified':False,'production_transport_qualified':False,'launch_qualified':False,
        'runtime_qualification_renewed':False,'alternative_tls_material':None}
    with store.Directory.root() as root,root.walk(relative,create=True,private=True) as work:
        for name in ('secrets','attempts'):os.mkdir(name,0o700,dir_fd=work.fd)
        settings={'version':1,'profile':PROFILE_ID,'endpoint':transport.ENDPOINT,'model':MODEL,
            'credential':{'path':work.relative+'/secrets/api-key.json','version':'synthetic-mailbox-v1'},
            'attempts':work.relative+'/attempts','tls':{'minimum':'1.3','trust':'system'}}
        work.create_file('provider.json',json.dumps(settings).encode(),maximum=4096)
        work.create_file('original-input.json',original,maximum=len(original))
        children,held,value=[],[],None
        native_popen,native_engine=monitor.subprocess.Popen,monitor._run
        def observed(arguments,**options):
            if value is not None and value in str(arguments)+str(options.get('env')):
                raise store.Refused('parent credential in arguments or environment')
            child=native_popen(arguments,**options);children.append(child);return child
        def consumed_engine(*args,**options):
            try:return native_engine(*args,**options)
            except monitor.CleanupPending as pending:
                PublicCommandCleanupPending(pending.child,args[1],errors=pending.errors).finish_before_unwind()
                raise store.Refused('source-main parent material cleanup was pending') from pending
        with patch.object(monitor.subprocess,'Popen',side_effect=observed), \
                patch.object(monitor,'_run',side_effect=consumed_engine), \
                QualifiedProviderProfile(work.relative+'/provider.json') as profile, \
                profile.attempts.walk('call-1',create=True,private=True) as call_work, \
                call_work.walk('python-cache',create=True,private=True) as cache,ExitStack() as case_scopes:
            value_call={'protocol':5,'kind':'guest_mailbox_call','scope_id':'fixed_source_main_tls','sequence':1,
                'work':call_work.relative,'request_bytes':len(raw),'output_tokens':2048,
                'request_sha256':hashlib.sha256(raw).hexdigest(),'input_sha256':hashlib.sha256(original).hexdigest()}
            call=parse_call(call_frame(value_call)[4:])
            report['validated_before_key_creation']=not (store.ROOT/settings['credential']['path']).exists()
            request=MailboxValidatedRequest(profile,raw,call);request.check(profile)
            report['material']=material(call_work)
            certificate=call_work.read_file('certificate.pem',maximum=4096)
            tls_work=None
            if case=='wrong-trust':
                tls_work=case_scopes.enter_context(call_work.walk('different-trust',create=True,private=True))
                report['alternative_tls_material']=material(tls_work)
            value='synthetic-'+uuid.uuid4().hex
            envelope=json.dumps({'kind':'api-key','version':'synthetic-mailbox-v1','value':value}).encode()
            profile.credential_directory.create_file('api-key.json',envelope,maximum=1024)
            with CredentialLease(profile,request,deadline=time.monotonic()+25) as key:
                call_work.create_file('request.json',raw,maximum=MAX_REQUEST_BYTES)
                with transport.HeldBytes(call_work,'request.json',raw,maximum=MAX_REQUEST_BYTES) as body, \
                        transport.HeldBytes(call_work,'certificate.pem',certificate,maximum=4096) as ca, \
                        CredentialStdin(key) as source:
                    held.extend((key.fd,body.fd,ca.fd,source.fd))
                    response_case=case if case in ('raw-key','escaped-value','escaped-key') else 'positive'
                    arrival=release=None
                    if case in CANCEL_CASES:
                        arrival,release=threading.Event(),threading.Event()
                        options={'arrival':arrival,'release':release}
                    else:
                        options=({'tls_version':'1.2-only' if case=='tls12-only' else '1.3','tls_directory':tls_work}
                            if case in TLS_CASES else {'mailbox_answer':ANSWER})
                    with server(call_work,request,value,response_case,**options) as (port,state):
                        try:
                            report.update(_exchange(profile,call_work,body,ca,key,source,port,value_call,cache,case,arrival))
                        finally:
                            # This follows actual source cleanup, even after the
                            # controlled first parent failure or another error.
                            if release is not None:release.set()
                    report.update(http_requests=state['requests'],fixture_threads_consumed=state['threads_consumed'],
                                  fixture_responses_written=state['responses_written'])
                    if report['parent_cancel_probe'] is not None:
                        report['parent_cancel_probe'].update(hold_observed=state['response_hold_observed'],
                            hold_released=state['response_hold_released'],hold_timed_out=state['response_hold_timed_out'])
                    report['source_pending_probe']=None
                    if case=='cleanup-pending':
                        report['source_pending_probe']=json.loads(call_work.read_file('source-pending-probe.json',maximum=64*1024))
                        report['source_native_child_count']=report['source_pending_probe']['native_children']
                        report['source_native_rows_observed']=True
                    present=(store.ROOT/call_work.relative/'source-response.raw').exists()
                    report['response_not_created']=not present
                    report['response_readback_matches']=(present and
                        call_work.read_file('source-response.raw',maximum=wire.MAX_RESPONSE_BYTES)==full_response(ANSWER))
                    log=call_work.relative+'/source-error.log'
                    report['source_error_log']=log if (store.ROOT/log).exists() else None
                    report['raw_request_unchanged']=call_work.read_file('request.json',maximum=MAX_REQUEST_BYTES)==raw
                    key.check()
                report['closed_stdin']=source.receipt()
            report['closed_key']=key.receipt()
            report['parent_held_fds_closed']=closed(held)
            report['key_file_unchanged']=profile.credential_directory.read_file('api-key.json',maximum=1024)==envelope
            report['private_python_cache_empty']=not any((store.ROOT/cache.relative).iterdir())
        report.update(parent_native_children=len(children),parent_children_reaped=all(child.returncode is not None for child in children),
            parent_child_pipes_closed=all(pipe is None or pipe.closed for child in children for pipe in (child.stdout,child.stderr)))
        if value in json.dumps(report):raise store.Refused('source-main public diagnostic material refused')
    report['diagnostic_qualified']=(qualifies(report) if case=='positive' else
        qualifies_protocol(report) if case in PROTOCOL_CASES else qualifies_tls(report) if case in TLS_CASES else
        qualifies_cancel(report) if case in CANCEL_CASES else qualifies_pending(report))
    return report


def run():
    return _run_case('positive')


if __name__=='__main__':
    if len(sys.argv)!=1:raise SystemExit('fixed source-main diagnostic accepts no selectors')
    os.umask(0o077)
    result=run();print(json.dumps(result,sort_keys=True,indent=2));raise SystemExit(0 if result['diagnostic_qualified'] else 1)
