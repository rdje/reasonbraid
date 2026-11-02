#!/usr/bin/env python3
"""Actual fixed full mailbox firmware/CLI diagnostic; no Node or usage proof."""
import errno
import hashlib
import json
import os
import re
import sys
import time
import uuid

import harness_guest_program as program
from harness_mailbox_answer import MAX_CAPTURE_BYTES
from harness_mailbox_fixture import provider_fixture
from harness_mailbox_firmware_wire import FIRMWARE_NAME, MAX_PARTS
from harness_mailbox_images import MailboxBootSources, BOOT_PINS
from harness_mailbox_input import MAX_MAILBOX_BYTES, validate_mailbox
from harness_mailbox_provider import MailboxDiagnosticBroker, MODEL, MAX_RESPONSE_BYTES
from harness_mailbox_vm import MailboxVmPreparation
import harness_inference_broker as broker
import harness_private_store as store
from harness_runtime_profile import relative_path
from probe_harness_guest import host_positive, observations
from probe_harness_guest_inference import serve_channel
from probe_harness_prepared_guest import _ThreadCustody

SCOPE = 'actual-fixed-full-mailbox-firmware-cli-diagnostic'
ANSWER = '\x01' * 65536


def sample_bytes():
    """Full valid opaque DATA, including literal shell text and maximum widths."""
    counts={name:2**64-1 for name in ('calls','input_tokens','output_tokens','wall_clock_seconds')}
    start,end='+262142-12-31T23:59:59.999999996Z','+262142-12-31T23:59:59.999999999Z'
    prefix='Ω / 日本語\n$(touch /data/workspace/mailbox-evaluated) `touch /data/workspace/mailbox-evaluated` "quoted"\\end\r\n'
    body=prefix+'\x01'*(65536-len(prefix.encode('utf-8')))
    value={'kind':'guest_mailbox','profile':'darwin_arm64_serial_mailbox','version':1,'command':{
        'command_id':'mbc_ffffffff-ffff-7fff-8fff-ffffffffffff',
        'input':{'tenant_id':'ten_ffffffff-ffff-7fff-8fff-ffffffffffff','message_id':'\x01'*1024,
            'sender_role':'rol_ffffffff-ffff-7fff-8fff-fffffffffffe','recipient_role':'rol_ffffffff-ffff-7fff-8fff-ffffffffffff',
            'kind':'reply','body':body,'reply_to':'\x03'*1024,'created_at':start,'expires_at':end},
        'root':{'root_message_id':'\x02'*1024,'input_depth':2**32-2,'limits':{
            'per_attempt':counts.copy(),'per_root':counts.copy(),'max_reply_depth':2**32-1,
            'max_concurrent':2**32-1,'issued_at':start,'expires_at':end}},
        'reservation':{'reservation_id':'mrv_ffffffff-ffff-7fff-8fff-ffffffffffff','held':counts.copy(),
            'issued_at':'+262142-12-31T23:59:59.999999997Z','expires_at':'+262142-12-31T23:59:59.999999998Z'},
        'policy_version':2**64-1,'authorization_id':'authz_ffffffff-ffff-7fff-8fff-ffffffffffff','lease_epoch':2**63-1}}
    data=json.dumps(value,ensure_ascii=True,separators=(',',':')).encode('ascii')
    if len(data)>MAX_MAILBOX_BYTES:raise store.Refused('fixed full mailbox diagnostic sample changed')
    data+=b' '*(MAX_MAILBOX_BYTES-len(data))
    validate_mailbox(data)
    return data


def _closed(descriptors):
    for fd in descriptors:
        try:os.fstat(fd)
        except OSError as error:
            if error.errno!=errno.EBADF:raise
        else:return False
    return True


def _finish_channel(thread,gateway,errors):
    original=sys.exception()
    gateway.cancelled.set()
    errors.extend(thread.finish())
    if errors:
        causes=[]
        for error in ([original] if original is not None else [])+errors:
            if not any(prior is error for prior in causes):causes.append(error)
        if len(causes)==1:raise causes[0]
        raise BaseExceptionGroup('mailbox source and consumed join failures',causes) from None


def _save_capture(prepared,report):
    capture=prepared.captured_data()
    if capture is None:return
    stdout,stderr,child=capture
    prepared.work.create_file('vm.stdout',stdout,maximum=MAX_CAPTURE_BYTES)
    prepared.work.create_file('vm.stderr',stderr,maximum=MAX_CAPTURE_BYTES)
    snapshot=prepared.result.data() if prepared.result is not None else {'child':child}
    snapshot.update(private_cause_count=len(prepared.private_causes),capture_is_data=True)
    prepared.work.create_file('vm-observations.json',json.dumps(snapshot,indent=2).encode(),maximum=65536)
    report.update(stdout_bytes=len(stdout),stderr_bytes=len(stderr))


def qualifies(report):
    """Judge this diagnostic's observations DATA, never original host authority."""
    try:
        child=report['vm']['child'];seen=report['observations'];rows=report['provider_requests']
        return (report['scope']==SCOPE and report['program_variant']==program.MAILBOX_INPUT_DIAGNOSTIC
            and type(report['input_bytes']) is int and report['input_bytes']==MAX_MAILBOX_BYTES
            and report['input_sha256']==hashlib.sha256(sample_bytes()).hexdigest()
            and report['firmware_carrier']==FIRMWARE_NAME
            and type(report['firmware_parts_observed']) is int and report['firmware_parts_observed']==MAX_PARTS
            and type(report['owned_preparation_descriptors']) is int and report['owned_preparation_descriptors']==6+1+MAX_PARTS
            and report['inherited_descriptors']==3 and type(report['inherited_descriptors']) is int
            and report['guest_input_bytes']==report['input_bytes']
            and report['guest_input_sha256']==report['input_sha256']
            and report['provider_final_user_matches_input'] is True
            and report['provider_final_user_sha256']==report['input_sha256']
            and report['projected_answer_bytes']==65536 and type(report['projected_answer_bytes']) is int
            and report['projected_answer_sha256']==hashlib.sha256(ANSWER.encode()).hexdigest()
            and report['full_answer_matches'] is True and report['answer_projection_refused'] is False
            and report['vm']['input_and_boot_reverified'] is True
            and type(report['private_cause_count']) is int and report['private_cause_count']==0
            and report['vm']['provider_usage'] is None and report['vm']['outer_outcome'] is None
            and child['outcome']=='completed' and type(child['child_exit']) is int and child['child_exit']==0
            and all(child[name] is True for name in ('direct_child_reaped','group_signals_confirmed','output_complete','final_cpu_observed'))
            and child['hard_caps'] is False and child['launch_qualified'] is False
            and report['immutable_input_pins']=={name:list(pin) for name,pin in BOOT_PINS.items()}
            and all(seen.get(name) is True for name in ('firmware_mailbox_read','codex_version','codex_help',
                'bridge_ready','codex_completion','channel_binding','channel_character_device','mailbox_shell_marker_absent','firmware_mailbox_manifest'))
            and seen.get('user_config_loaded') is False
            and 'additional_controls_failed' not in seen and 'bootstrap_failed' not in seen
            and len(rows)==1 and rows[0]['auth_matches'] is True and rows[0]['credential_in_body'] is False
            and rows[0]['model']==MODEL and report['calls_used']==1 and type(report['calls_used']) is int
            and report['broker_channel']['exchanges']==[{'status':200,'response_bytes':1181558}]
            and all(report[name] is True for name in ('all_source_threads_consumed','all_fixture_threads_consumed',
                'all_fixture_socket_fds_closed','all_preparation_fds_closed','all_boot_fds_closed','all_directory_fds_closed',
                'host_control_before','host_control_after','original_input_unchanged'))
            and report['stdout_bytes']+report['stderr_bytes']<=MAX_CAPTURE_BYTES
            and report['live_provider_calls']==0 and type(report['live_provider_calls']) is int
            and report['production_mailbox_qualified'] is False and report['launch_qualified'] is False)
    except (KeyError,TypeError,ValueError,AttributeError,store.Refused):return False


def probe(artifact_relative):
    relative_path(artifact_relative)
    raw=sample_bytes();validate_mailbox(raw)
    relative='target/harness-gateway-probes/mailbox-native/'+uuid.uuid4().hex
    cut=time.monotonic()+55
    report={'scope':SCOPE,'work':relative,'artifact_work':artifact_relative,
        'program_variant':program.MAILBOX_INPUT_DIAGNOSTIC,'firmware_carrier':FIRMWARE_NAME,
        'inherited_descriptors':3,
        'input_bytes':len(raw),'input_sha256':hashlib.sha256(raw).hexdigest(),
        'immutable_input_pins':{name:list(pin) for name,pin in BOOT_PINS.items()},
        'answer_projection_refused':False,'full_answer_matches':False,
        'live_provider_calls':0,'production_mailbox_qualified':False,'launch_qualified':False}
    with store.Directory.root() as root,root.walk(artifact_relative,private=True) as artifacts, \
            root.walk(relative,create=True,private=True) as work:
        directory_fds=[root.fd,artifacts.fd,work.fd]
        with MailboxBootSources(artifacts,deadline=cut,cancel=lambda:False) as boot:
            boot_fds=[boot._qualification.fd,*(source.fd for source in boot._sources.values())]
            with MailboxVmPreparation(boot,work,raw) as prepared:
                prep_fds=[prepared.input._held.fd,prepared._qemu.fd,prepared._disk_fd,prepared._disk_read_fd,
                          *(fd for _,fd,_ in prepared._fifos),*prepared._firmware.descriptor_data]
                report['owned_preparation_descriptors']=len(prep_fds)
                try:
                    credential='synthetic-'+uuid.uuid4().hex
                    with provider_fixture(work,credential,ANSWER,deadline=cut) as (endpoint,state):
                        gateway=MailboxDiagnosticBroker(broker.Policy(endpoint,MODEL,cut,
                            max_response_bytes=MAX_RESPONSE_BYTES),credential,prepared.input)
                        channels={name:fd for name,fd,_ in prepared._fifos};channel={};errors=[]
                        def source():
                            try:serve_channel(channels['inference.out'],channels['inference.in'],gateway,channel)
                            except BaseException as error:errors.append(error)
                        thread=_ThreadCustody(target=source,args=())
                        try:
                            report['host_control_before']=host_positive(state['port'],'before')
                            thread.start()
                            result=prepared.execute(state['port'])
                        finally:_finish_channel(thread,gateway,errors)
                        report['all_source_threads_consumed']=thread.joined
                        report['host_control_after']=host_positive(state['port'],'after')
                        report['vm']=result.data()
                        report['private_cause_count']=len(prepared.private_causes)+len(gateway.private_causes)
                        prepared.input.check()
                        report['original_input_unchanged']=work.read_file('mailbox-input.json',maximum=MAX_MAILBOX_BYTES)==raw
                        text=result.stdout.decode('utf-8',errors='replace')
                        parts=re.findall(r'^RB_MAILBOX_INPUT_PARTS ([0-9]+)\r?$',text,re.MULTILINE)
                        report['firmware_parts_observed']=int(parts[0]) if len(parts)==1 else None
                        sizes=re.findall(r'^RB_MAILBOX_INPUT_BYTES ([0-9]+)\r?$',text,re.MULTILINE)
                        hashes=re.findall(r'^RB_MAILBOX_INPUT_SHA256 ([0-9a-f]{64})  /data/state/mailbox-input.json\r?$',text,re.MULTILINE)
                        report.update(observations=observations(text),guest_input_bytes=int(sizes[0]) if len(sizes)==1 else None,
                            guest_input_sha256=hashes[0] if len(hashes)==1 else None,
                            provider_requests=list(state['requests']),calls_used=gateway.calls_used,broker_channel=channel)
                        if len(state['requests'])==1:
                            body=broker.strict_json(work.read_file('provider-request-0.json',maximum=2*1024*1024))
                            users=[item['content'][0]['text'] for item in body['input'] if item.get('role')=='user']
                            final=users[-1].encode('utf-8') if users else b''
                            report['provider_final_user_matches_input']=final==raw
                            report['provider_final_user_sha256']=hashlib.sha256(final).hexdigest()
                        try:
                            answer=result.answer_data()
                            if answer['kind']=='answer':
                                work.create_file('answer.raw',answer['body'],maximum=65536)
                                report.update(projected_answer_bytes=len(answer['body']),
                                    projected_answer_sha256=hashlib.sha256(answer['body']).hexdigest(),
                                    full_answer_matches=answer['body']==ANSWER.encode())
                        except store.Refused:report['answer_projection_refused']=True
                    report['all_fixture_threads_consumed']=state['all_threads_consumed']
                    report['all_fixture_socket_fds_closed']=state['all_socket_fds_closed']
                finally:
                    original=sys.exception()
                    try:_save_capture(prepared,report)
                    except BaseException as error:
                        if original is None:raise
                        raise BaseExceptionGroup('mailbox execution and retained capture failures',[original,error]) from None
        report['all_preparation_fds_closed']=_closed(prep_fds)
        report['all_boot_fds_closed']=_closed(boot_fds)
    report['all_directory_fds_closed']=_closed(directory_fds)
    report['diagnostic_qualified']=qualifies(report)
    return report


if __name__=='__main__':
    os.umask(0o077)
    if len(sys.argv)!=2:raise SystemExit('one repository-relative current mailbox artifact directory required')
    result=probe(sys.argv[1])
    print(json.dumps(result,indent=2))
    raise SystemExit(0 if result['diagnostic_qualified'] else 1)
