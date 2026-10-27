#!/usr/bin/env python3
"""Bounded paused native QEMU FD startup/cancellation; no guest instructions."""

import json
import os
import re
import signal
import sys
import threading
import time
import uuid

import harness_guest_vm as vm
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_runtime_dependencies import Executable
from harness_runtime_profile import relative_path


def qualifies(result):
    try:
        value=result['vm'];child=value['child'];inputs=value['inputs']
        pins=value['immutable_input_pins'];readbacks=inputs['immutable_input_readbacks']
        if (set(pins)!={'kernel','initramfs.gz','drivers.squashfs'}
                or any(type(pin) is not list or not vm.sources.pin(tuple(pin)) for pin in pins.values())
                or tuple(pins['kernel'])!=vm.composite.PINS['kernel']
                or tuple(pins['drivers.squashfs'])!=vm.composite.PINS['drivers']
                or not vm.composite.placement.digest(value['artifact_qualification_sha256'])
                or set(readbacks)!=set(pins)):
            return False
        for name,pin in pins.items():
            row=readbacks[name]
            if (type(row['bytes']) is not int or row['bytes']!=pin[0] or row['sha256']!=pin[1]
                    or row['full_held_fd_pin_verified'] is not True):return False
        return (result['scope']=='native-paused-fixed-vm-descriptor-startup'
                and monitor.supported_host_profile(result["host_profile"]) and result['provider_calls']==0
                and type(result['provider_calls']) is int and type(result['vm_children']) is int and result['vm_children']==1
                and result['full_guest_qualified'] is False and result['launch_qualified'] is False
                and result['stderr_expected_termination_only'] is True and value['start_paused'] is True
                and value['input_reverified'] is True and value['image_qualified'] is False and value['launch_qualified'] is False
                and value['scope']=='fixed-trusted-diagnostic-vm' and value['profile']==vm.composite.program.PROFILE_ID
                and value['qemu_version']==vm.QEMU_VERSION and value['accelerator']=='hvf'
                and value['boot_input_transport']=='private-bound-regular-files'
                and all(type(value[key]) is int and value[key]==wanted for key,wanted in (
                    ('guest_memory_bytes',2*1024*1024*1024),('guest_cpu_count',1),('inherited_file_descriptors',3),
                    ('inherited_directory_descriptors',0),('console_limit_bytes',vm.LOG_BYTES),('wall_guard_seconds',vm.WALL_SECONDS),('stdout_bytes',0)))
                and all(value[key] is False for key in ('guest_nic_configured','host_share_configured','monitor_configured','guest_agent_configured','semihosting_configured'))
                and child['outcome']=='cancelled' and type(child['child_exit']) is int
                and child['child_exit'] in (0,-signal.SIGTERM,-signal.SIGKILL)
                and child['direct_child_reaped'] is True and child['group_signals_confirmed'] is True
                and child['strength']=='monitored' and child['accounting_scope']=='trusted-direct-process'
                and child['hard_caps'] is False and child['launch_qualified'] is False
                and all(child[key] is None for key in ('peak_memory_bytes','process_tree_cpu_seconds','process_tree_memory_bytes'))
                and monitor.finite(child['cpu_observed_seconds'],0,vm.CPU_SECONDS)
                and type(child['footprint_max_observed_bytes']) is int and 0<child['footprint_max_observed_bytes']<vm.FOOTPRINT_BYTES
                and type(child['sample_count']) is int and child['sample_count']>=2
                and child['cpu_guard_seconds']==vm.CPU_SECONDS and child['footprint_guard_bytes']==vm.FOOTPRINT_BYTES
                and type(child['output_retained_bytes']) is int and 0<=child['output_retained_bytes']<=vm.LOG_BYTES
                and type(value['stderr_bytes']) is int and 0<=value['stderr_bytes']<=vm.LOG_BYTES
                and value['stdout_bytes']+value['stderr_bytes']==child['output_retained_bytes']
                and set(inputs['immutable_input_readbacks'])=={'kernel','initramfs.gz','drivers.squashfs'}
                and all(row['full_held_fd_pin_verified'] is True for row in inputs['immutable_input_readbacks'].values())
                and type(inputs['disk_logical_bytes']) is int and inputs['disk_logical_bytes']==vm.composite.DISK_BYTES
                and inputs['source_artifact_disk_modified'] is False and inputs['child_input_read_bytes'] is None
                and inputs['disk_child_written_bytes'] is None and inputs['image_qualified'] is False and inputs['launch_qualified'] is False)
    except (KeyError,TypeError,ValueError,IndexError,AttributeError):return False


def probe(artifact_relative):
    relative_path(artifact_relative)
    if not monitor.supported_host():raise store.Refused('qualified native diagnostic metric host required')
    relative='target/harness-gateway-probes/guest-vm-startup/'+uuid.uuid4().hex
    result={'scope':'native-paused-fixed-vm-descriptor-startup',"host_profile": monitor.host_profile(),'work':relative,
            'artifact_work':artifact_relative,'vm_children':1,'provider_calls':0,'full_guest_qualified':False,'launch_qualified':False}
    with store.Directory.root() as root,root.walk(artifact_relative,private=True) as source, \
         root.walk(relative,create=True,private=True) as work:
        for name in ('inference.in','inference.out'):os.mkfifo(name,0o600,dir_fd=work.fd)
        with Executable('qemu-system-aarch64') as qemu, vm.Images(source,work,deadline=time.monotonic()+55,cancel=lambda:False) as images:
            cancel=threading.Event();timer=threading.Timer(2,cancel.set)
            timer.start()
            try:stdout,stderr,value=vm.run(qemu,images,work,9,cancel=cancel,start_paused=True)
            finally:timer.cancel();timer.join()
        expected=not stderr or re.fullmatch(rb'qemu-system-aarch64: terminating on signal 15 from pid [0-9]+ \([^\n]{1,256}\)\n',stderr) is not None
        result.update(vm=value,stderr_expected_termination_only=expected)
        result['paused_startup_qualified']=qualifies(result)
        work.create_file('receipt.json',json.dumps(result,indent=2).encode(),maximum=65536)
    return result


if __name__=='__main__':
    if len(sys.argv)!=2:raise store.Refused('qualified complete private artifact directory required')
    result=probe(sys.argv[1]);print(json.dumps(result,indent=2))
    raise SystemExit(0 if result['paused_startup_qualified'] else 1)
