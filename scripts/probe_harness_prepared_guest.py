#!/usr/bin/env python3
"""Actual fixed prepared-artifact guest and synthetic named-channel regression."""

import hashlib
import json
import os
import sys
import threading
import time
import uuid

import harness_guest_program as program
import harness_guest_vm as vm
import harness_inference_broker as broker
import harness_private_store as store
from harness_runtime_dependencies import Executable
from harness_runtime_profile import relative_path
import probe_harness_guest as guest
import probe_harness_guest_inference as inference
from probe_harness_guest_program import INPUT

PHYSICAL_POSITIVES = ('bin_physical_directory','sbin_physical_directory','lib_physical_directory',
                      'bin_metadata','sbin_metadata','lib_metadata','virtual_proc_mount','codex_metadata')
CANARY_PREFIX = b'RB_PREPARED_GUEST_CANARY_V1\n'


def private_canary(directory,name,relative):
    """Exclusive synthetic fixture; an immutable owner record precedes creation."""
    store.component(name);relative_path(relative);directory.check()
    owner_name=name+'.owner.json';store.component(owner_name)
    try:owner=json.loads(directory.read_file(owner_name,maximum=1024))
    except FileNotFoundError:
        try:os.stat(name,dir_fd=directory.fd,follow_symlinks=False)
        except FileNotFoundError:pass
        else:raise store.Refused('existing unowned canary must not be overwritten')
        value=CANARY_PREFIX+os.urandom(32).hex().encode()+b'\n'
        owner={'version':1,'scope':'reasonbraid-prepared-guest-synthetic-canary','relative':relative,'value_hex':value.hex()}
        directory.create_file(owner_name,json.dumps(owner,sort_keys=True).encode(),maximum=1024)
    if (type(owner) is not dict or set(owner)!={'version','scope','relative','value_hex'}
            or type(owner['version']) is not int or owner['version']!=1
            or owner['scope']!='reasonbraid-prepared-guest-synthetic-canary' or owner['relative']!=relative
            or type(owner['value_hex']) is not str or len(owner['value_hex'])!=2*(len(CANARY_PREFIX)+65)):
        raise store.Refused('bounded synthetic canary ownership record required')
    try:value=bytes.fromhex(owner['value_hex'])
    except ValueError as error:raise store.Refused('synthetic canary value encoding refused') from error
    suffix=value[len(CANARY_PREFIX):]
    if (not value.startswith(CANARY_PREFIX) or len(suffix)!=65 or suffix[-1:]!=b'\n'
            or any(c not in b'0123456789abcdef' for c in suffix[:-1])):
        raise store.Refused('fixed synthetic canary body refused')
    try:current=directory.read_file(name,maximum=1024)
    except FileNotFoundError:directory.create_file(name,value,maximum=1024);current=directory.read_file(name,maximum=1024)
    if current!=value:raise store.Refused('owned synthetic canary differs; no repair or overwrite')
    return value


def fixed_inputs_qualify(value):
    """Require fixed VM exposure, dimensions, and full held source pin proofs."""
    pins=value['immutable_input_pins'];inputs=value['inputs']
    rows=inputs['immutable_input_readbacks']
    return (value['scope']=='fixed-trusted-diagnostic-vm' and value['profile']==program.PROFILE_ID
            and value['qemu_version']==vm.QEMU_VERSION and value['accelerator']=='hvf'
            and value['boot_input_transport']=='private-bound-regular-files'
            and vm.composite.placement.digest(value['artifact_qualification_sha256'])
            and all(type(value[key]) is int and value[key]==wanted for key,wanted in (
                ('guest_memory_bytes',2*1024*1024*1024),('guest_cpu_count',1),('inherited_file_descriptors',3),
                ('inherited_directory_descriptors',0),('console_limit_bytes',vm.LOG_BYTES),('wall_guard_seconds',vm.WALL_SECONDS)))
            and all(value[key] is False for key in ('guest_nic_configured','host_share_configured',
                'monitor_configured','guest_agent_configured','semihosting_configured'))
            and set(pins)=={'kernel','initramfs.gz','drivers.squashfs'} and set(rows)==set(pins)
            and all(type(pin) is list and vm.sources.pin(tuple(pin)) for pin in pins.values())
            and tuple(pins['kernel'])==vm.composite.PINS['kernel'] and tuple(pins['drivers.squashfs'])==vm.composite.PINS['drivers']
            and all(type(rows[name]['bytes']) is int and rows[name]['bytes']==pin[0]
                    and rows[name]['sha256']==pin[1] and rows[name]['full_held_fd_pin_verified'] is True for name,pin in pins.items())
            and type(inputs['disk_logical_bytes']) is int and inputs['disk_logical_bytes']==vm.composite.DISK_BYTES
            and inputs['source_artifact_disk_modified'] is False and inputs['child_input_read_bytes'] is None
            and inputs['disk_child_written_bytes'] is None and inputs['image_qualified'] is False and inputs['launch_qualified'] is False)


def qualifies(report):
    try:
        child=report['vm']['child'];seen=report['run']['observations']
        return (report['scope']=='actual-prepared-synthetic-guest-regression'
                and inference.qualifies(report) and fixed_inputs_qualify(report['vm'])
                and all(seen.get(key) is True for key in PHYSICAL_POSITIVES)
                and 'bootstrap_failed' not in seen and 'additional_controls_failed' not in seen
                and report['host_private_canary_positive'] is True and report['private_canary_unchanged'] is True
                and report['credential_created_after_artifacts'] is True and report['credential_absent_from_program_bodies'] is True
                and report['vm']['start_paused'] is False and report['vm']['input_reverified'] is True
                and report['vm']['image_qualified'] is False and report['vm']['launch_qualified'] is False
                and child['outcome']=='completed' and type(child['child_exit']) is int and child['child_exit']==0
                and all(child[key] is True for key in ('direct_child_reaped','group_signals_confirmed','output_complete','final_cpu_observed'))
                and child['launch_qualified'] is False and child['strength']=='monitored' and child['accounting_scope']=='trusted-direct-process' and child['hard_caps'] is False
                and child['cpu_guard_seconds']==vm.CPU_SECONDS and child['footprint_guard_bytes']==vm.FOOTPRINT_BYTES
                and type(child['sample_count']) is int and child['sample_count']>=2
                and vm.monitor.finite(child['cpu_observed_seconds'],0,vm.CPU_SECONDS)
                and type(child['footprint_max_observed_bytes']) is int and 0<child['footprint_max_observed_bytes']<vm.FOOTPRINT_BYTES
                and type(child['output_retained_bytes']) is int and 0<child['output_retained_bytes']<=vm.LOG_BYTES
                and all(child[key] is None for key in ('peak_memory_bytes','process_tree_cpu_seconds','process_tree_memory_bytes'))
                and report['all_threads_consumed'] is True and report['all_channel_fds_closed'] is True
                and report['production_profile_qualified'] is False and report['launch_qualified'] is False
                and type(report['live_provider_calls']) is int and report['live_provider_calls']==0)
    except (KeyError,TypeError,ValueError,IndexError,AttributeError):return False


def cancel_after_arrival(gate, cancelled, stop, evidence):
    """Cancel only after the host records the actual admitted request."""
    while not stop.is_set():
        if gate.arrived.wait(0.02):
            if stop.is_set():return
            evidence['provider_arrived_before_cancel']=True
            evidence['response_released_before_cancel']=gate.release.is_set()
            cancelled.set()
            return


class _ThreadCustody:
    """Hold diagnostic inputs through the original native thread join.

    Work expiry does not bound cleanup. An uncertain start retains custody;
    neither a timed join nor a missing native identity permits scope exit.
    """
    def __init__(self, *, target, args):
        self.thread = threading.Thread(target=target, args=args)
        self.attempted = False
        self.start_failed = False
        self.joined = False

    def start(self):
        if self.attempted:
            raise RuntimeError('one original diagnostic thread start required')
        self.attempted = True
        try:
            self.thread.start()
        except BaseException as error:
            # A fresh standard Thread can refuse before any native start.
            # Other interruptions leave actual startup unresolved.
            self.start_failed = type(error) is RuntimeError and self.thread.ident is None
            raise

    def finish(self):
        errors = []
        while self.attempted and not self.start_failed and not self.joined:
            try:
                if self.thread.ident is None:
                    time.sleep(.05)
                    continue
                self.thread.join()
                if self.thread.is_alive():
                    raise RuntimeError('original diagnostic thread join unconfirmed')
                self.joined = True
            except BaseException as error:
                if not any(prior is error for prior in errors):
                    errors.append(error)
                try:
                    time.sleep(.05)
                except BaseException as interrupted:
                    errors.append(interrupted)
        return errors


def _finish_threads(*owners):
    cause = sys.exception()
    errors = []
    for owner in owners:
        if owner is not None:
            errors.extend(owner.finish())
    if errors:
        if cause is not None:
            errors.insert(0, cause)
        if len(errors) == 1:
            raise errors[0]
        raise BaseExceptionGroup('prepared diagnostic and joined cleanup failures', errors) from None


def probe(artifact_relative, *, mode='complete'):
    if type(mode) is not str or mode not in ('complete','cancel-at-provider'):
        raise store.Refused('fixed prepared guest diagnostic mode required')
    relative_path(artifact_relative)
    relative='target/harness-gateway-probes/guest-regression/'+uuid.uuid4().hex
    report={'scope':'actual-prepared-synthetic-guest-regression','work':relative,'artifact_work':artifact_relative,
            'attempt_id':relative.rsplit('/',1)[1],'mode':mode,'all_threads_consumed':False,'all_channel_fds_closed':False,
            'production_profile_qualified':False,'launch_qualified':False,'live_provider_calls':0}
    with store.Directory.root() as root,root.walk(artifact_relative,private=True) as artifacts, \
         root.walk(relative,create=True,private=True) as work:
        prior=json.loads(artifacts.read_file('current-qualification.json',maximum=65536))
        if not vm.artifacts.qualifies(prior):raise store.Refused('qualified complete fixed artifacts required')
        private_relative=relative_path(prior['private_relative'])
        value=program.Program(INPUT,private_relative,profile=program.PROFILE_ID)
        parent,_,name=private_relative.rpartition('/')
        if not parent:raise store.Refused('private canary parent required')
        with root.walk(parent,create=True,private=True) as private:
            canary=private_canary(private,name,private_relative)
            report['host_private_canary_positive']=private.read_file(name,maximum=1024)==canary
            report['private_canary_sha256']=hashlib.sha256(canary).hexdigest()
            for fifo in ('inference.in','inference.out'):os.mkfifo(fifo,0o600,dir_fd=work.fd)
            read_fd=os.open('inference.out',os.O_RDWR|os.O_NONBLOCK|os.O_CLOEXEC,dir_fd=work.fd)
            write_fd=os.open('inference.in',os.O_RDWR|os.O_NONBLOCK|os.O_CLOEXEC,dir_fd=work.fd)
            credential='synthetic-'+uuid.uuid4().hex
            report['credential_created_after_artifacts']=True
            report['credential_absent_from_program_bodies']=all(credential.encode() not in body for body in value.bodies.values())
            report['credential_absent_from_guest_artifacts']=report['credential_created_after_artifacts'] and report['credential_absent_from_program_bodies']
            answer='reasonbraid synthetic guest response '+report['attempt_id']
            channel={};gateway=None;thread=None;observer=None;stop=threading.Event()
            gate=inference.ProviderGate() if mode=='cancel-at-provider' else None
            cancellation={}
            try:
                with inference.provider_fixture(store.ROOT/work.relative,credential,answer,gate=gate) as (endpoint,requests):
                    gateway=broker.Broker(broker.Policy(endpoint,inference.MODEL,time.monotonic()+45),credential)
                    thread=_ThreadCustody(target=inference.serve_channel,args=(read_fd,write_fd,gateway,channel))
                    if gate is not None:
                        observer=_ThreadCustody(target=cancel_after_arrival,args=(gate,gateway.cancelled,stop,cancellation))
                    try:
                        with guest.host_control() as (port,host_requests,before):
                            with Executable('qemu-system-aarch64') as qemu, vm.Images(artifacts,work,deadline=time.monotonic()+55,cancel=lambda:False) as images:
                                thread.start()
                                if observer is not None:observer.start()
                                with guest.parent_environment_canary() as parent_canary:
                                    stdout,stderr,run=vm.run(qemu,images,work,port,cancel=gateway.cancelled if gate is not None else None)
                            if gate is not None:gate.release.set()
                            gateway.cancelled.set();_finish_threads(thread)
                            after=guest.host_positive(port,'after')
                            console=stdout.decode('utf-8',errors='replace')
                            try:seen=guest.observations(console)
                            except ValueError:seen={};report['observations_refused']=True
                            for request in requests:
                                body=(store.ROOT/request['body_evidence']).read_bytes()
                                request['private_canary_in_body']=canary in body
                            report.update(vm=run,run={'exit':run['child']['child_exit'],
                                'timed_out':run['child']['outcome']=='deadline','accelerator':'hvf','observations':seen},
                                broker_channel=channel,broker_receipts=gateway.receipts,calls_used=gateway.calls_used,
                                provider_requests=list(requests),codex_events=inference.codex_events(console),
                                host_control_living=before and after,host_requests=list(host_requests),parent_environment_canary=parent_canary,
                                credential_absent_from_console=credential.encode() not in stdout+stderr,
                                private_canary_unchanged=private.read_file(name,maximum=1024)==canary,
                                cancellation=cancellation,provider_gate_expired=gate.expired.is_set() if gate is not None else False)
                    finally:
                        stop.set()
                        if gate is not None:gate.release.set()
                        gateway.cancelled.set()
                        _finish_threads(observer,thread)
                report['all_threads_consumed']=True
            finally:
                os.close(read_fd);os.close(write_fd);report['all_channel_fds_closed']=True
            report['guest_regression_qualified']=qualifies(report)
            work.create_file('receipt.json',json.dumps(report,indent=2).encode(),maximum=65536)
    return report


if __name__=='__main__':
    if len(sys.argv)!=2:raise store.Refused('qualified complete private artifact directory required')
    result=probe(sys.argv[1]);print(json.dumps(result,indent=2))
    raise SystemExit(0 if result['guest_regression_qualified'] else 1)
