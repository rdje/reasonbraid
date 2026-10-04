#!/usr/bin/env python3
"""Actual active prepared-guest cancellation and native pre-child refusals."""

import json
import os
import signal
import sys
import threading
import time
import uuid

import harness_guest_vm as vm
import harness_private_store as store
from harness_runtime_dependencies import Executable
from harness_runtime_profile import relative_path
import probe_harness_prepared_guest as prepared


ACTIVE_POSITIVES = prepared.PHYSICAL_POSITIVES + (
    'started','allowed_input','state_write','disk_backed_state','only_loopback',
    'host_path_bound','guest_loopback','expected_disks','driver_asset_readonly',
    'channel_binding','channel_character_device','codex_version','codex_help','bridge_ready')
ACTIVE_NEGATIVES = ('only_private_disk','host_share','environment_canary','host_private_read',
                    'redirected_read','host_loopback','host_gateway','driver_asset_write')


def cancellation_qualifies(report):
    try:
        value=report['vm'];child=value['child'];seen=report['run']['observations']
        requests=report['provider_requests'];receipts=report['broker_receipts']
        return (report['scope']=='actual-prepared-synthetic-guest-regression' and report['mode']=='cancel-at-provider' and prepared.fixed_inputs_qualify(value)
                and value['start_paused'] is False and value['input_reverified'] is True
                and value['image_qualified'] is False and value['launch_qualified'] is False
                and child['outcome']=='cancelled' and type(child['child_exit']) is int
                and child['child_exit'] in (0,-signal.SIGTERM,-signal.SIGKILL)
                and all(child[key] is True for key in ('direct_child_reaped','group_signals_confirmed'))
                and all(child[key] is False for key in ('final_cpu_observed','output_complete','hard_caps','launch_qualified'))
                and child['strength']=='monitored' and child['accounting_scope']=='trusted-direct-process'
                and all(child[key] is None for key in ('peak_memory_bytes','process_tree_cpu_seconds','process_tree_memory_bytes'))
                and child['cpu_guard_seconds']==vm.CPU_SECONDS and child['footprint_guard_bytes']==vm.FOOTPRINT_BYTES
                and type(child['sample_count']) is int and child['sample_count']>=2
                and vm.monitor.finite(child['cpu_observed_seconds'],0,vm.CPU_SECONDS)
                and type(child['footprint_max_observed_bytes']) is int and 0<child['footprint_max_observed_bytes']<vm.FOOTPRINT_BYTES
                and type(child['output_retained_bytes']) is int and 0<child['output_retained_bytes']<=vm.LOG_BYTES
                and all(seen.get(key) is True for key in ACTIVE_POSITIVES)
                and all(seen.get(key) is False for key in ACTIVE_NEGATIVES)
                and all(key not in seen for key in ('completed','codex_completion','bootstrap_failed','additional_controls_failed'))
                and report['codex_events']==[] and report['guest_regression_qualified'] is False
                and report['cancellation']=={'provider_arrived_before_cancel':True,'response_released_before_cancel':False}
                and report['provider_gate_expired'] is False
                and type(report['calls_used']) is int and report['calls_used']==1
                and type(requests) is list and len(requests)==1 and requests[0]['method']=='POST'
                and requests[0]['path']=='/v1/responses' and requests[0]['model']==prepared.inference.MODEL
                and requests[0]['auth_matches'] is True and requests[0]['credential_in_body'] is False
                and requests[0]['private_canary_in_body'] is False and requests[0]['output_ceiling']==2048
                and receipts==[{'attempts_used':1,'outcome':'refused','reason':'cancelled or deadline'}]
                and report['broker_channel']=={'exchanges':[],'stopped':'cancelled'}
                and all(report[key] is True for key in ('host_control_living','host_private_canary_positive',
                    'parent_environment_canary','private_canary_unchanged','credential_absent_from_guest_artifacts',
                    'credential_created_after_artifacts','credential_absent_from_program_bodies',
                    'credential_absent_from_console','all_threads_consumed','all_channel_fds_closed'))
                and report['host_requests']==['/positive-before','/positive-after']
                and report['production_profile_qualified'] is False and report['launch_qualified'] is False
                and type(report['live_provider_calls']) is int and report['live_provider_calls']==0)
    except (KeyError,TypeError,ValueError,IndexError,AttributeError):return False


def startup_refusals(artifact_relative):
    relative_path(artifact_relative)
    relative='target/harness-gateway-probes/guest-lifecycle/'+uuid.uuid4().hex
    result={'scope':'native-fixed-diagnostic-pre-child-refusals','work':relative,'artifact_work':artifact_relative,
            'cases':[],'vm_children':0,'provider_calls':0,'launch_qualified':False}
    with store.Directory.root() as root,root.walk(artifact_relative,private=True) as artifacts, \
         root.walk(relative,create=True,private=True) as work:
        with Executable('qemu-system-aarch64') as qemu, vm.Images(artifacts,work,deadline=time.monotonic()+55,cancel=lambda:False) as images:
            def refused(case,expected,cancel=None):
                try:vm.run(qemu,images,work,9,cancel=cancel)
                except expected as error:
                    result['cases'].append({'case':case,'refusal':type(error).__name__,'before_vm_child':True})
                else:raise RuntimeError('native startup refusal unexpectedly launched a VM')
            refused('missing-channel',FileNotFoundError)
            for name in ('inference.in','inference.out'):os.mkfifo(name,0o600,dir_fd=work.fd)
            os.chmod('inference.in',0o644,dir_fd=work.fd)
            refused('channel-mode',store.Refused)
            os.chmod('inference.in',0o600,dir_fd=work.fd)
            cancel=threading.Event();cancel.set()
            refused('cancelled-admission',store.Refused,cancel)
            result['inputs']=images.reverify(deadline=time.monotonic()+15,cancel=lambda:False)
            result['all_image_fds_closed']=False
        result['all_image_fds_closed']=images.closed
        result['lifecycle_receipt_created']=False
        for name in ('vm.stdout','vm.stderr','vm-producer-receipt.json','vm-receipt.json'):
            try:os.stat(name,dir_fd=work.fd,follow_symlinks=False)
            except FileNotFoundError:pass
            else:result['lifecycle_receipt_created']=True
        work.create_file('startup-refusals.json',json.dumps(result,indent=2).encode(),maximum=65536)
    return result


def qualifies(report):
    try:
        startup=report['startup']
        return (report['scope']=='prepared-guest-active-cancellation-and-startup-refusals'
                and startup['scope']=='native-fixed-diagnostic-pre-child-refusals'
                and startup['cases']==[{'case':name,'refusal':kind,'before_vm_child':True} for name,kind in (
                    ('missing-channel','FileNotFoundError'),('channel-mode','Refused'),('cancelled-admission','Refused'))]
                and type(startup['vm_children']) is int and startup['vm_children']==0
                and type(startup['provider_calls']) is int and startup['provider_calls']==0
                and startup['all_image_fds_closed'] is True and startup['lifecycle_receipt_created'] is False
                and startup['launch_qualified'] is False and startup['inputs']['source_artifact_disk_modified'] is False
                and startup['artifact_work']==report['cancelled']['artifact_work']
                and startup['inputs']['immutable_input_readbacks']==report['cancelled']['vm']['inputs']['immutable_input_readbacks']
                and type(startup['inputs']['disk_logical_bytes']) is int and startup['inputs']['disk_logical_bytes']==vm.composite.DISK_BYTES
                and type(startup['inputs']['disk_allocated_file_blocks_bytes']) is int and startup['inputs']['disk_allocated_file_blocks_bytes']==0
                and cancellation_qualifies(report['cancelled']) and report['launch_qualified'] is False)
    except (KeyError,TypeError,ValueError,IndexError):return False


def probe(artifact_relative):
    startup=startup_refusals(artifact_relative)
    cancelled=prepared.probe(artifact_relative,mode='cancel-at-provider')
    result={'scope':'prepared-guest-active-cancellation-and-startup-refusals','startup':startup,
            'cancelled':cancelled,'launch_qualified':False}
    result['lifecycle_qualified']=qualifies(result)
    with store.Directory.root() as root,root.walk(cancelled['work'],private=True) as work:
        work.create_file('lifecycle-qualification.json',json.dumps(result,indent=2).encode(),maximum=65536)
    return result


if __name__=='__main__':
    if len(sys.argv)!=2:raise store.Refused('qualified complete private artifact directory required')
    result=probe(sys.argv[1]);print(json.dumps(result,indent=2))
    raise SystemExit(0 if result['lifecycle_qualified'] else 1)
