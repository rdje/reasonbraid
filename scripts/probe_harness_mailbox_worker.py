#!/usr/bin/env python3
"""Actual fixed-main VM/SDK positive and parent stop; diagnostic DATA, no Node grant."""
import array
from contextlib import ExitStack, contextmanager
import errno
import hashlib
import json
import os
from pathlib import Path
import select
import socket
import subprocess
import sys
import time
import traceback
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parent))

from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_reply_pipe import GuestReplyWriter
from harness_guest_assets import PROFILE_ID
from harness_inference_broker import strict_json
from harness_mailbox_answer_wire import decode_answer_frames, MAX_STREAM_BYTES
from harness_mailbox_call_wire import parse_call, DIGEST
from harness_mailbox_execute_wire import execution_frame
from harness_mailbox_fixture import full_response, provider_fixture
from harness_mailbox_input import MAX_MAILBOX_BYTES
from harness_mailbox_input_wire import input_frames, MAX_FRAME_BYTES
from harness_mailbox_lifecycle_wire import parse_lifecycle_frame
from harness_mailbox_provider import MODEL, MAX_REQUEST_BYTES
from harness_mailbox_source_messages import response_frame
from harness_mailbox_startup_channel import CLOCK_STARTED
from harness_mailbox_startup_wire import parse_preparation
from harness_owned_child import kill_and_reap
from harness_serial_startup import BOOTSTRAP
from harness_runtime_profile import relative_path
import harness_private_store as store
from probe_harness_guest import host_positive
from probe_harness_mailbox_input import sample_bytes, ANSWER

ROOT = Path(__file__).resolve().parents[1]
SCOPE = 'actual-fixed-mailbox-main-vm-sdk-first-call'
PARENT_SCOPE = 'actual-fixed-mailbox-main-vm-sdk-parent-stop'
PARENT_CASES = frozenset(('parent-eof', 'parent-extra'))
MAIN = 'scripts/harness_mailbox_worker.py'
STARTUP_MS = 30000


def _read(fd, size, cut, *, eof=False):
    data = bytearray()
    while len(data) < size:
        remaining = cut-time.monotonic()
        if remaining <= 0:
            raise store.Refused('fixed-main diagnostic read cut expired')
        if not select.select([fd], [], [], min(.05, remaining))[0]:
            continue
        try:
            piece = os.read(fd, size-len(data))
        except (BlockingIOError, InterruptedError):
            continue
        if not piece:
            if eof and not data:
                return None
            raise store.Refused('incomplete fixed-main diagnostic input')
        data.extend(piece)
    return bytes(data)


def _write(fd, data, cut):
    remaining = memoryview(data)
    while remaining:
        seconds = cut-time.monotonic()
        if seconds <= 0:
            raise store.Refused('fixed-main diagnostic write cut expired')
        if not select.select([], [fd], [], min(.05, seconds))[1]:
            continue
        try:
            count = os.write(fd, remaining[:65536])
        except (BlockingIOError, InterruptedError):
            continue
        if count <= 0:
            raise store.Refused('fixed-main diagnostic writer closed')
        remaining = remaining[count:]


def _frame(fd, cut, *, eof=False):
    prefix = _read(fd, 4, cut, eof=eof)
    if prefix is None:
        return None
    size = int.from_bytes(prefix, 'big')
    if not 1 <= size <= MAX_FRAME_BYTES:
        raise store.Refused('bounded fixed-main diagnostic frame required')
    return prefix+_read(fd, size, cut)


def _json_frame(row):
    raw = json.dumps(row, separators=(',', ':'), allow_nan=False).encode('ascii')
    if not 1 <= len(raw) <= MAX_FRAME_BYTES:
        raise store.Refused('bounded diagnostic JSON required')
    return len(raw).to_bytes(4, 'big')+raw


@contextmanager
def _roles():
    """Fresh physical bootstrap/source pipes; constructs no Node or spending owner."""
    with ExitStack() as stack:
        sender, bootstrap = socket.socketpair()
        stack.enter_context(sender); stack.enter_context(bootstrap)
        publisher, receiver = socket.socketpair()
        stack.enter_context(publisher); stack.enter_context(receiver)
        publisher.setblocking(False)
        pairs = []
        for _ in range(3):
            read, write = os.pipe()
            os.set_blocking(read, False); os.set_blocking(write, False)
            pairs.append((stack.enter_context(os.fdopen(read, 'rb', buffering=0)),
                          stack.enter_context(os.fdopen(write, 'wb', buffering=0))))
        (incoming, control_write), (control_read, outgoing), (reply, reply_write) = pairs
        fds = [sender.fileno(), bootstrap.fileno(), publisher.fileno(), receiver.fileno(),
               *(item.fileno() for pair in pairs for item in pair)]
        def publish():
            rights = [incoming.fileno(), outgoing.fileno(), publisher.fileno(), reply.fileno()]
            payload = BOOTSTRAP+b'\x01'
            if sender.sendmsg([payload], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', rights))]) != len(payload):
                raise store.Refused('complete native diagnostic bootstrap required')
            sender.shutdown(socket.SHUT_WR)
            incoming.close(); outgoing.close(); publisher.close(); reply.close()
        yield bootstrap, control_write, control_read, receiver, reply_write, publish, fds


def _closed(fds):
    for fd in fds:
        try:
            os.fstat(fd)
        except OSError as error:
            if error.errno != errno.EBADF:
                raise
        else:
            return False
    return True


def _finish(child):
    """Consume the actual child, retaining its PID until any required group signal."""
    if child is None:
        return
    try:
        child.wait(timeout=10)
    except subprocess.TimeoutExpired:
        kill_and_reap(child)
        raise store.Refused('diagnostic child required forceful cleanup') from None
    finally:
        for pipe in (child.stdin, child.stdout, child.stderr):
            if pipe is not None:
                pipe.close()


def _peer(bridge_fd, cut, relative):
    """Quiescent actual lease receiver. Synthetic bytes grant no source permission."""
    relative_path(relative)
    writer = GuestReplyWriter.from_stdio()
    capsule = None
    os.set_inheritable(bridge_fd, False)
    with socket.socket(fileno=bridge_fd) as bridge:
        bridge.setblocking(False)
        try:
            frame = _frame(0, cut)
            labels = parse_call(frame[4:]); row = strict_json(frame[4:])
            capsule = GuestInputReceiver(bridge, deadline=cut).receive()
            capsule.check()
            if (capsule.scope_id, capsule.sequence) != (labels.scope_id, labels.sequence):
                raise store.Refused('actual diagnostic lease/Call association required')
            request = os.pread(capsule._fds[1], MAX_REQUEST_BYTES+1, 0)
            if len(request) != labels.request_bytes or hashlib.sha256(request).hexdigest() != labels.request_sha256:
                raise store.Refused('complete diagnostic request FD required')
            with store.Directory.root() as root, root.walk(relative, private=True) as work:
                original = work.read_file('original-input.raw', maximum=MAX_MAILBOX_BYTES)
                if labels.input_sha256 != hashlib.sha256(original).hexdigest():
                    raise store.Refused('same diagnostic full input required')
                body = strict_json(request)
                users = [item['content'][0]['text'] for item in body['input'] if item.get('role') == 'user']
                if body.get('model') != MODEL or not users or users[-1].encode('utf-8') != original:
                    raise store.Refused('independent full SDK input comparison failed')
                work.create_file('received-request.raw', request, maximum=MAX_REQUEST_BYTES)
                capsule.check()
                peer = {'scope_id': labels.scope_id, 'sequence': labels.sequence, 'leases': len(capsule._fds),
                    'request_bytes': len(request), 'request_sha256': hashlib.sha256(request).hexdigest(),
                    'input_sha256': hashlib.sha256(original).hexdigest(), 'final_user_matches': True}
                print(json.dumps(peer, separators=(',', ':')), flush=True)
                command = _read(0, 1, cut)
                if command not in (b'G', b'C'):
                    raise store.Refused('diagnostic response continuation refused')
                response = b''
                if command == b'G':
                    response = full_response(ANSWER)
                    metadata = response_frame({'protocol': 5, 'kind': 'mailbox_source_response', 'call': row,
                        'response_bytes': len(response), 'response_sha256': hashlib.sha256(response).hexdigest()})
                    _write(writer._fd, metadata+response, cut)
                capsule.check()
                fds = list(capsule._fds); capsule.close(); capsule = None
                if not _closed(fds):
                    raise store.Refused('diagnostic source leases remain open')
                peer.update(response_bytes=len(response), leases_closed=True, cleanup_only=command == b'C')
                work.create_file('peer-observations.json', json.dumps(peer).encode(), maximum=4096)
        finally:
            if capsule is not None:
                capsule.close()
            writer.close()  # Physical stdio2 stays held until actual process exit.


def qualifies(row):
    """Judge this diagnostic's DATA; never create an original Node/use permit."""
    try:
        life = row['lifecycle']; capture = life['capture']; peer = row['peer']
        call = parse_call(_json_frame(row['call'])[4:])
        parse_lifecycle_frame(call.scope_id, _json_frame(life))
        return (row['scope'] == SCOPE and type(row['input_bytes']) is int and row['input_bytes'] == MAX_MAILBOX_BYTES
            and row['input_sha256'] == hashlib.sha256(sample_bytes()).hexdigest()
            and type(row['answer_bytes']) is int and row['answer_bytes'] == 65536
            and row['answer_sha256'] == hashlib.sha256(ANSWER.encode()).hexdigest()
            and row['worker_exit'] == 0 and type(row['worker_exit']) is int
            and row['peer_exit'] == 0 and type(row['peer_exit']) is int
            and peer['leases'] == 8 and type(peer['leases']) is int
            and peer['sequence'] == 1 and type(peer['sequence']) is int
            and peer['scope_id'] == life['scope_id'] and peer['input_sha256'] == row['input_sha256']
            and call.sequence == 1 and call.input_sha256 == row['input_sha256']
            and peer['request_bytes'] == call.request_bytes and type(peer['request_bytes']) is int
            and peer['request_sha256'] == call.request_sha256
            and type(peer['response_bytes']) is int and peer['response_bytes'] == len(full_response(ANSWER))
            and call.work.startswith(row['work']+'/provider-attempts/mailbox-call-')
            and peer['final_user_matches'] is True and peer['leases_closed'] is True
            and peer['cleanup_only'] is False
            and life['vm_thread'] == 'joined' and life['source_sequence'] == 1
            and life['call_flow_completed'] is True and life['answer_published'] is True
            and life['failure_observed'] is False and life['work_stopped'] is True
            and capture['child_exit'] == 0 and capture['outcome'] == 'completed'
            and all(capture[key] is True for key in ('direct_child_reaped', 'group_signals_confirmed',
                'output_complete', 'final_cpu_observed', 'input_and_boot_reverified'))
            and all(row[key] is True for key in ('worker_joined', 'peer_joined', 'fixture_thread_joined',
                'fixture_socket_closed', 'parent_descriptors_closed', 'host_control_before', 'host_control_after',
                'main_source_unchanged', 'private_lookups_empty', 'credential_unopened', 'ready_received'))
            and type(row['main_source_sha256']) is str and DIGEST.fullmatch(row['main_source_sha256']) is not None
            and row['provider_posts'] == 0 and type(row['provider_posts']) is int
            and row['runtime_substitution'] is False and row['main_wrapper'] is False
            and row['node_original_qualified'] is False and row['source_grant_qualified'] is False
            and row['production_mailbox_qualified'] is False and row['full_verification'] is False
            and 'error' not in row)
    except (KeyError, TypeError, ValueError, AttributeError, store.Refused):
        return False


def qualifies_parent_stop(row):
    """Judge two actual parent-stop diagnostics' DATA, never Node completion."""
    try:
        life = row['lifecycle']; capture = life['capture']; peer = row['peer']
        call = parse_call(_json_frame(row['call'])[4:])
        parse_lifecycle_frame(call.scope_id, _json_frame(life))
        return (row['scope'] == PARENT_SCOPE and row['parent_stop'] in PARENT_CASES
            and type(row['input_bytes']) is int and row['input_bytes'] == MAX_MAILBOX_BYTES
            and row['input_sha256'] == hashlib.sha256(sample_bytes()).hexdigest()
            and type(row['worker_exit']) is int and row['worker_exit'] == 1
            and type(row['peer_exit']) is int and row['peer_exit'] == 0
            and type(peer['leases']) is int and peer['leases'] == 8
            and type(peer['sequence']) is int and peer['sequence'] == call.sequence == 1
            and peer['scope_id'] == call.scope_id and peer['input_sha256'] == call.input_sha256 == row['input_sha256']
            and type(peer['request_bytes']) is int and peer['request_bytes'] == call.request_bytes
            and peer['request_sha256'] == call.request_sha256
            and call.work.startswith(row['work']+'/provider-attempts/mailbox-call-')
            and peer['final_user_matches'] is True and peer['leases_closed'] is True and peer['cleanup_only'] is True
            and type(peer['response_bytes']) is int and peer['response_bytes'] == 0
            and life['vm_thread'] == 'joined' and life['source_sequence'] == 1
            and life['call_flow_completed'] is False and life['answer_published'] is False
            and life['failure_observed'] is True and life['work_stopped'] is True
            and capture['outcome'] == 'cancelled'
            and all(capture[key] is True for key in ('direct_child_reaped', 'group_signals_confirmed',
                'input_and_boot_reverified'))
            and capture['output_complete'] is False and capture['final_cpu_observed'] is False
            and type(row['answer_stream_bytes']) is int and row['answer_stream_bytes'] == 0
            and type(row['terminal_frame_count']) is int and row['terminal_frame_count'] == 1
            and all(row[key] is True for key in ('worker_joined', 'peer_joined', 'fixture_thread_joined',
                'fixture_socket_closed', 'parent_descriptors_closed', 'host_control_before', 'host_control_after',
                'main_source_unchanged', 'private_lookups_empty', 'credential_unopened', 'ready_received',
                'parent_stimulus_after_full_request', 'peer_alive_before_stimulus',
                'peer_alive_after_worker_join', 'peer_cleanup_after_worker_join'))
            and type(row['main_source_sha256']) is str and DIGEST.fullmatch(row['main_source_sha256']) is not None
            and type(row['provider_posts']) is int and row['provider_posts'] == 0
            and all(row[key] is False for key in ('runtime_substitution', 'main_wrapper',
                'node_original_qualified', 'source_grant_qualified', 'production_mailbox_qualified', 'full_verification'))
            and 'answer_bytes' not in row and 'answer_sha256' not in row and 'error' not in row)
    except (KeyError, TypeError, ValueError, AttributeError, store.Refused):
        return False


def probe(artifact_relative, *, parent_stop=None):
    relative_path(artifact_relative)
    if parent_stop is not None and (type(parent_stop) is not str or parent_stop not in PARENT_CASES):
        raise store.Refused('fixed diagnostic parent-stop case required')
    relative = 'target/harness-gateway-probes/mailbox-fixed-main/'+uuid.uuid4().hex
    raw = sample_bytes()
    source_hash = hashlib.sha256((ROOT/MAIN).read_bytes()).hexdigest()
    report = {'scope': SCOPE if parent_stop is None else PARENT_SCOPE, 'work': relative, 'artifacts': artifact_relative,
        'input_bytes': len(raw), 'input_sha256': hashlib.sha256(raw).hexdigest(),
        'main_source_sha256': source_hash, 'runtime_substitution': False, 'main_wrapper': False,
        'node_original_qualified': False, 'source_grant_qualified': False,
        'production_mailbox_qualified': False, 'full_verification': False}
    if parent_stop is not None:
        report['parent_stop'] = parent_stop
    worker = peer = None
    worker_joined = False
    errors, parent_fds = [], []
    fixture = None
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as work:
        parent_fds.extend((root.fd, work.fd))
        for name in ('runtime-attempts', 'provider-attempts', 'credentials', 'worker-lookup', 'peer-lookup'):
            with work.walk(name, create=True, private=True):
                pass
        for name, value in (
                ('runtime.json', {'version': 1, 'profile': PROFILE_ID, 'assets': 'target/harness-gateway-probes/assets',
                    'attempts': relative+'/runtime-attempts'}),
                ('provider.json', {'version': 1, 'profile': PROFILE_ID, 'endpoint': 'https://provider.example.invalid/v1/responses',
                    'model': MODEL, 'credential': {'path': relative+'/credentials/unopened.key', 'version': 'v1'},
                    'attempts': relative+'/provider-attempts', 'tls': {'minimum': '1.3', 'trust': 'system'}})):
            work.create_file(name, json.dumps(value).encode(), maximum=4096)
        work.create_file('certificate.pem', b'-----BEGIN CERTIFICATE-----\ndiagnostic opaque certificate DATA\n-----END CERTIFICATE-----\n', maximum=4096)
        work.create_file('original-input.raw', raw, maximum=MAX_MAILBOX_BYTES)
        try:
            with _roles() as (bootstrap, incoming, outgoing, receiver, reply, publish, role_fds), \
                    provider_fixture(work, 'synthetic-'+uuid.uuid4().hex, ANSWER, deadline=time.monotonic()+50) as (_endpoint, fixture):
                parent_fds.extend(role_fds)
                scope = 'mailbox-'+uuid.uuid4().hex
                port = fixture['port']
                settings = {'protocol': 5, 'kind': 'prepare_mailbox', 'profile': 'darwin_arm64_serial_mailbox',
                    'scope_id': scope, 'runtime_profile': relative+'/runtime.json', 'provider_profile': relative+'/provider.json',
                    'artifacts': artifact_relative, 'certificate': relative+'/certificate.pem',
                    'host_control_port': port, 'fixture_port': port+1 if port < 65535 else port-1,
                    'startup_lifetime_ms': STARTUP_MS, 'call_lifetime_ms': 5000}
                preparation = _json_frame(settings); parse_preparation(preparation[4:])
                report['host_control_before'] = host_positive(port, 'before')
                cut = time.monotonic()+STARTUP_MS/1000  # Before child start; never renewed on Ready/Call.
                worker = subprocess.Popen([sys.executable, '-I', '-B', '-S', '-X',
                    'pycache_prefix='+str(ROOT/relative/'worker-lookup'), str(ROOT/MAIN)], cwd=ROOT/relative,
                    stdin=bootstrap, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
                report['worker_pid'] = worker.pid
                try:
                    publish(); bootstrap.close()
                    if _read(outgoing.fileno(), len(CLOCK_STARTED), cut) != CLOCK_STARTED:
                        raise store.Refused('original fixed-main clock required')
                    _write(incoming.fileno(), preparation, cut)
                    for frame in input_frames(scope, raw):
                        _write(incoming.fileno(), frame, cut)
                    ready = _frame(outgoing.fileno(), cut)
                    if strict_json(ready[4:]) != {'protocol': 5, 'kind': 'guest_mailbox_ready', 'scope_id': scope}:
                        raise store.Refused('matching original fixed-main Ready required')
                    report['ready_received'] = True
                    _write(incoming.fileno(), execution_frame({'protocol': 5, 'kind': 'guest_mailbox_execute',
                        'scope_id': scope, 'input_sha256': hashlib.sha256(raw).hexdigest()}), cut)
                    call_frame = _frame(outgoing.fileno(), cut)
                    work.create_file('received-call.frame', call_frame, maximum=MAX_FRAME_BYTES+4)
                    report['call'] = strict_json(call_frame[4:])
                    call = parse_call(call_frame[4:])
                    if (call.scope_id != scope or call.sequence != 1 or call.input_sha256 != report['input_sha256']
                            or not call.work.startswith(relative+'/provider-attempts/mailbox-call-')):
                        raise store.Refused('same original fixed-main first Call required')
                    peer = subprocess.Popen([sys.executable, '-I', '-B', '-S', '-X',
                        'pycache_prefix='+str(ROOT/relative/'peer-lookup'), str(Path(__file__).resolve()), '--peer',
                        str(receiver.fileno()), str(cut), relative], cwd=ROOT/relative,
                        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=reply,
                        pass_fds=(receiver.fileno(),), start_new_session=True)
                    report['peer_pid'] = peer.pid
                    receiver.close(); reply.close()
                    _write(peer.stdin.fileno(), call_frame, cut)
                    line = bytearray()
                    while not line.endswith(b'\n'):
                        if len(line) >= 4096:
                            raise store.Refused('bounded diagnostic peer acknowledgement required')
                        line.extend(_read(peer.stdout.fileno(), 1, cut))
                    report['peer_ready'] = strict_json(bytes(line))
                    ready_peer = report['peer_ready']
                    if (ready_peer.get('scope_id') != call.scope_id or ready_peer.get('sequence') != call.sequence
                            or ready_peer.get('leases') != 8 or ready_peer.get('request_bytes') != call.request_bytes
                            or ready_peer.get('request_sha256') != call.request_sha256
                            or ready_peer.get('input_sha256') != call.input_sha256
                            or ready_peer.get('final_user_matches') is not True):
                        raise store.Refused('actual full request/source peer acknowledgement required')
                    if parent_stop is None:
                        _write(peer.stdin.fileno(), b'G', cut); peer.stdin.close()
                    else:
                        report['peer_alive_before_stimulus'] = peer.poll() is None
                        if parent_stop == 'parent-eof':
                            incoming.close()
                        else:
                            _write(incoming.fileno(), b'!', cut)
                        report['parent_stimulus_after_full_request'] = True
                        # The peer still owns the reply writer and eight leases.
                        # It receives no continuation until the actual worker wait.
                    answer = bytearray(); terminal = bytearray(); lifecycle = None; frames = 0
                    while True:
                        frame = _frame(outgoing.fileno(), cut, eof=True)
                        if frame is None:
                            break
                        if lifecycle is not None:
                            raise store.Refused('no frame after diagnostic lifecycle allowed')
                        if len(terminal)+len(frame) > MAX_STREAM_BYTES+1028:
                            raise store.Refused('bounded diagnostic terminal stream required')
                        terminal.extend(frame); frames += 1
                        if strict_json(frame[4:]).get('kind') == 'guest_mailbox_lifecycle':
                            lifecycle = parse_lifecycle_frame(scope, frame)
                        else:
                            if len(answer)+len(frame) > MAX_STREAM_BYTES:
                                raise store.Refused('bounded complete diagnostic answer required')
                            answer.extend(frame)
                    report['lifecycle'] = lifecycle.as_value() if lifecycle is not None else None
                    work.create_file('terminal.frames', bytes(terminal), maximum=MAX_STREAM_BYTES+1028)
                    report.update(answer_stream_bytes=len(answer), terminal_frame_count=frames)
                    if parent_stop is None:
                        result = decode_answer_frames(scope, 1, bytes(answer))
                        if result['kind'] != 'answer':
                            raise store.Refused('actual diagnostic answer required')
                        work.create_file('answer.raw', result['body'], maximum=65536)
                        report.update(answer_bytes=len(result['body']), answer_sha256=hashlib.sha256(result['body']).hexdigest())
                    else:
                        _finish(worker); worker_joined = True
                        report.update(worker_joined=True, worker_exit=worker.returncode)
                        report['peer_alive_after_worker_join'] = peer.poll() is None
                        _write(peer.stdin.fileno(), b'C', cut); peer.stdin.close()
                        report['peer_cleanup_after_worker_join'] = True
                    report['host_control_after'] = host_positive(port, 'after')
                finally:
                    original = sys.exception()
                    incoming.close()  # Ends admission before any diagnostic cleanup wait.
                    if peer is not None and peer.stdin is not None:
                        peer.stdin.close()  # On failure, end a still-held continuation wait.
                    for child, name in ((peer, 'peer'), (worker, 'worker')):
                        if name == 'worker' and worker_joined:
                            continue
                        try:
                            _finish(child)
                            report[name+'_joined'] = child is not None
                            report[name+'_exit'] = child.returncode if child is not None else None
                        except BaseException as error:
                            errors.append(error)
                    if errors:
                        raise BaseExceptionGroup('diagnostic native cleanup failed',
                            ([original] if original is not None else [])+errors)
                report['peer'] = strict_json(work.read_file('peer-observations.json', maximum=4096))
                report['provider_posts'] = len(fixture['requests'])
        except BaseException as error:
            report['error'] = ''.join(traceback.format_exception(error))
            for name in ('peer-error.log',):
                try:
                    report[name] = work.read_file(name, maximum=65536).decode('utf-8', errors='replace')
                except FileNotFoundError:
                    pass
        report['fixture_thread_joined'] = fixture is not None and fixture['all_threads_consumed']
        report['fixture_socket_closed'] = fixture is not None and fixture['all_socket_fds_closed']
        report['main_source_unchanged'] = hashlib.sha256((ROOT/MAIN).read_bytes()).hexdigest() == source_hash
        report['private_lookups_empty'] = all(not list((ROOT/relative/name).iterdir()) for name in ('worker-lookup', 'peer-lookup'))
        report['credential_unopened'] = not (ROOT/relative/'credentials/unopened.key').exists()
    report['parent_descriptors_closed'] = _closed(parent_fds)
    report['diagnostic_qualified'] = (qualifies if parent_stop is None else qualifies_parent_stop)(report)
    (ROOT/relative/'report.json').write_text(json.dumps(report, indent=2)+'\n')
    return report


if __name__ == '__main__':
    os.umask(0o077)
    if len(sys.argv) == 5 and sys.argv[1] == '--peer':
        relative_path(sys.argv[4])  # Validate before even the error-log path is used.
        try:
            _peer(int(sys.argv[2]), float(sys.argv[3]), sys.argv[4])
        except BaseException:
            (ROOT/sys.argv[4]/'peer-error.log').write_text(traceback.format_exc())
            raise SystemExit(1) from None
    elif len(sys.argv) == 4 and sys.argv[1] == '--parent-stop':
        result = probe(sys.argv[3], parent_stop=sys.argv[2]); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result['diagnostic_qualified'] else 1)
    elif len(sys.argv) == 2:
        result = probe(sys.argv[1]); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result['diagnostic_qualified'] else 1)
    else:
        raise SystemExit('mailbox artifact directory; optional --parent-stop parent-eof|parent-extra required')
