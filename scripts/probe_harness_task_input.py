#!/usr/bin/env python3
"""Public firmware/CLI stdin diagnostic; no Node authority or live provider."""
from contextlib import ExitStack
import hashlib
import json
import os
import re
import sys
import time
import uuid

import harness_guest_program as program
import harness_guest_sources as sources
import harness_guest_vm as vm
import harness_inference_broker as broker
import harness_private_store as store
from harness_runtime_dependencies import Executable
from harness_runtime_profile import relative_path
import probe_harness_guest as guest
import probe_harness_guest_inference as inference
from probe_harness_prepared_guest import _ThreadCustody, _finish_threads

MAX_TASK_BYTES = 32768
FIRMWARE_NAME = 'opt/reasonbraid/task-v1'


def task_bytes(objective):
    value = {'kind':'guest_task', 'profile':'darwin_arm64_serial_task', 'version':1,
             'work':{'kind':'contribute', 'agent_role':'analyst',
                     'subject':'Synthetic task-input diagnostic', 'objective':objective}}
    return json.dumps(value, ensure_ascii=False, separators=(',',':')).encode('utf-8')


def samples():
    remaining = MAX_TASK_BYTES - len(task_bytes(''))
    boundary = task_bytes('"' * (remaining // 2) + ' ' * (remaining % 2))
    assert len(boundary) == MAX_TASK_BYTES
    return {'simple':task_bytes('Return the supplied synthetic response for task alpha.'),
            'opaque':task_bytes('Task beta: Ω / 日本語\n$(touch /data/workspace/task-evaluated) '
                                '`touch /data/workspace/task-evaluated`\n"quoted"\u0000'),
            'boundary':boundary}


def validate_task(task):
    if type(task) is not bytes or not 1 <= len(task) <= MAX_TASK_BYTES:
        raise store.Refused('bounded diagnostic task bytes required')
    try:
        task.decode('utf-8')
    except UnicodeError as error:
        raise store.Refused('diagnostic task must be UTF-8') from error


def firmware_argument(work):
    # QEMU's public key/value option grammar doubles literal path commas.
    path = str(store.ROOT / work.relative / 'task-input.json').replace(',', ',,')
    return 'name=' + FIRMWARE_NAME + ',file=' + path


def user_texts(body):
    return [part['text'] for item in body['input'] if item.get('role') == 'user'
            for part in item['content'] if part.get('type') == 'input_text']


def qualifies(report, task):
    try:
        validate_task(task)
        child, seen = report['vm']['child'], report['observations']
        events = report['codex_events']
        messages = [event['item'].get('text') for event in events
                    if event.get('type') == 'item.completed' and event.get('item',{}).get('type') == 'agent_message']
        rows = report['provider_requests']
        return (report['scope'] == 'public-firmware-cli-stdin-diagnostic'
                and report['program_variant'] == program.TASK_INPUT_DIAGNOSTIC
                and report['task_bytes'] == len(task) and type(report['task_bytes']) is int
                and report['task_sha256'] == hashlib.sha256(task).hexdigest()
                and report['guest_task_bytes'] == len(task)
                and report['guest_task_sha256'] == report['task_sha256']
                and report['provider_last_user_texts'] == [task.decode('utf-8')]
                and all(seen.get(key) is True for key in ('firmware_task_read','codex_version',
                    'codex_help','bridge_ready','codex_completion','channel_binding','channel_character_device'))
                and seen.get('user_config_loaded') is False
                and 'additional_controls_failed' not in seen and 'bootstrap_failed' not in seen
                and report['task_input_unchanged'] is True and report['all_threads_consumed'] is True
                and report['all_channel_fds_closed'] is True
                and report['task_shell_marker_absent'] is True
                and child['outcome'] == 'completed' and type(child['child_exit']) is int and child['child_exit'] == 0
                and all(child[key] is True for key in ('direct_child_reaped','group_signals_confirmed',
                                                     'output_complete','final_cpu_observed'))
                and child['hard_caps'] is False and child['launch_qualified'] is False
                and report['vm']['inputs']['source_artifact_disk_modified'] is False
                and report['vm']['input_reverified'] is True
                and len(rows) == 1 and rows[0]['auth_matches'] is True
                and rows[0]['credential_in_body'] is False and rows[0]['model'] == inference.MODEL
                and report['broker_channel']['exchanges'] == [{'status':200,'response_bytes':report['response_bytes']}]
                and report['calls_used'] == 1 and messages == [report['expected_answer']]
                and sum(event.get('type') == 'turn.completed' for event in events) == 1
                and not any(event.get('type') in ('error','turn.failed') for event in events)
                and report['live_provider_calls'] == 0 and type(report['live_provider_calls']) is int
                and report['production_task_qualified'] is False and report['launch_qualified'] is False)
    except (KeyError,TypeError,ValueError,AttributeError,store.Refused):
        return False


def run_vm(qemu, images, work, port):
    args = vm.arguments(qemu,images,work,port) + ['-fw_cfg',firmware_argument(work)]
    version = qemu.query(['-no-user-config','--version'],work,deadline=time.monotonic()+5,cancel=None)
    if version.split(b'\n',1)[0] != b'QEMU emulator version ' + vm.QEMU_VERSION.encode():
        raise store.Refused('pinned public diagnostic QEMU version required')
    images.check(); qemu.check(); vm.check_channel(work)
    stdout,stderr,child = vm.monitor._run(args,work,
        vm.monitor.Limits(vm.CPU_SECONDS,vm.FOOTPRINT_BYTES,time.monotonic()+vm.WALL_SECONDS,
                          output_bytes=vm.LOG_BYTES),
        strength='monitored',accounting_scope='trusted-direct-process',cancel=None,
        _admission=vm.admission,_pass_fds=images.pass_fds)
    result = {'scope':'public-task-input-diagnostic-vm','qemu_version':vm.QEMU_VERSION,
              'firmware_name':FIRMWARE_NAME,'child':child,'input_reverified':False,
              'immutable_input_pins':{name:list(pin) for name,pin in images.pins.items()},
              'artifact_qualification_sha256':images.artifact_sha256,
              'production_task_qualified':False,'launch_qualified':False}
    work.create_file('vm.stdout',stdout,maximum=vm.LOG_BYTES)
    work.create_file('vm.stderr',stderr,maximum=vm.LOG_BYTES)
    work.create_file('vm-producer-receipt.json',json.dumps(result,indent=2).encode(),maximum=65536)
    result['inputs'] = images.reverify(deadline=time.monotonic()+15,cancel=lambda:False)
    qemu.check(); result['input_reverified'] = True
    return stdout,stderr,result


def probe(artifact_relative, task):
    validate_task(task)
    relative_path(artifact_relative)
    relative = 'target/harness-gateway-probes/task-input/' + uuid.uuid4().hex
    digest = hashlib.sha256(task).hexdigest()
    report = {'scope':'public-firmware-cli-stdin-diagnostic','work':relative,
              'program_variant':program.TASK_INPUT_DIAGNOSTIC,
              'task_bytes':len(task),'task_sha256':digest,'all_threads_consumed':False,
              'all_channel_fds_closed':False,'live_provider_calls':0,
              'production_task_qualified':False,'launch_qualified':False}
    with store.Directory.root() as root, root.walk(artifact_relative,private=True) as artifacts, \
            root.walk(relative,create=True,private=True) as work, ExitStack() as descriptors:
        prior = json.loads(artifacts.read_file('current-qualification.json',maximum=65536))
        if not vm.artifacts.qualifies(prior) or prior.get('program_variant') != program.TASK_INPUT_DIAGNOSTIC:
            raise store.Refused('fully reverified fixed task-input diagnostic artifact required')
        work.create_file('task-input.json',task,maximum=MAX_TASK_BYTES)
        for fifo in ('inference.in','inference.out'):
            os.mkfifo(fifo,0o600,dir_fd=work.fd)
        read_fd = os.open('inference.out',os.O_RDWR|os.O_NONBLOCK|os.O_CLOEXEC,dir_fd=work.fd)
        descriptors.callback(os.close,read_fd)
        write_fd = os.open('inference.in',os.O_RDWR|os.O_NONBLOCK|os.O_CLOEXEC,dir_fd=work.fd)
        descriptors.callback(os.close,write_fd)
        credential = 'synthetic-' + uuid.uuid4().hex
        answer = 'reasonbraid synthetic task response ' + relative.rsplit('/',1)[1]
        channel = {}
        with inference.provider_fixture(store.ROOT/work.relative,credential,answer) as (endpoint,requests):
            gateway = broker.Broker(broker.Policy(endpoint,inference.MODEL,time.monotonic()+45),credential)
            thread = _ThreadCustody(target=inference.serve_channel,args=(read_fd,write_fd,gateway,channel))
            try:
                with sources.PreparedSource(work,'task-input.json',(len(task),digest),
                        deadline=time.monotonic()+5,cancel=lambda:False) as held, \
                        guest.host_control() as (port,_,_), Executable('qemu-system-aarch64') as qemu, \
                        vm.Images(artifacts,work,deadline=time.monotonic()+55,cancel=lambda:False) as images:
                    thread.start()
                    stdout,stderr,run = run_vm(qemu,images,work,port)
                    vm.verify_fd(work,held.fd,(len(task),digest),deadline=time.monotonic()+5,cancel=lambda:False)
                    report['task_input_unchanged'] = work.read_file('task-input.json',maximum=MAX_TASK_BYTES) == task
            finally:
                gateway.cancelled.set()
                _finish_threads(thread)
            report['all_threads_consumed'] = True
            console = stdout.decode('utf-8',errors='replace')
            seen = guest.observations(console)
            sizes = re.findall(r'^RB_TASK_INPUT_BYTES ([0-9]+)\r?$',console,re.MULTILINE)
            hashes = re.findall(r'^RB_TASK_INPUT_SHA256 ([0-9a-f]{64})  /data/state/task-input.json\r?$',console,re.MULTILINE)
            bodies = [json.loads((store.ROOT/row['body_evidence']).read_bytes()) for row in requests]
            texts = [user_texts(body) for body in bodies]
            # Last user input follows the CLI's separate environment context.
            report.update(vm=run,observations=seen,guest_task_bytes=int(sizes[0]) if len(sizes)==1 else None,
                guest_task_sha256=hashes[0] if len(hashes)==1 else None,provider_requests=list(requests),
                provider_last_user_texts=[items[-1] if items else None for items in texts],
                broker_channel=channel,calls_used=gateway.calls_used,codex_events=inference.codex_events(console),
                expected_answer=answer,response_bytes=len(inference.response_stream().replace(inference.ANSWER.encode(),answer.encode())),
                task_shell_marker_absent=seen.get('task_shell_marker_absent') is True,
                stderr_bytes=len(stderr))
        descriptors.close()
        report['all_channel_fds_closed'] = True
        report['diagnostic_qualified'] = qualifies(report,task)
        work.create_file('receipt.json',json.dumps(report,indent=2).encode(),maximum=131072)
    return report


if __name__ == '__main__':
    if len(sys.argv) != 3 or sys.argv[2] not in samples():
        raise store.Refused('qualified diagnostic artifact and fixed simple/opaque/boundary case required')
    result = probe(sys.argv[1],samples()[sys.argv[2]])
    print(json.dumps(result,indent=2))
    raise SystemExit(0 if result['diagnostic_qualified'] else 1)
