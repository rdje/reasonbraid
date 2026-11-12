#!/usr/bin/env python3
"""Actual fixed-main VM/SDK diagnostic and refusal controls; DATA, no Node grant."""
import array
from contextlib import ExitStack, contextmanager
import errno
import fcntl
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
from harness_mailbox_lifecycle_wire import parse_lifecycle_frame, MAX_STREAM_BYTES as MAX_LIFECYCLE_BYTES
from harness_mailbox_provider import MODEL, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES
from harness_mailbox_source_messages import response_frame, parse_response
from harness_mailbox_startup_channel import CLOCK_STARTED
from harness_mailbox_startup_wire import parse_preparation
from harness_owned_child import kill_and_reap
from harness_provider_fixture import HeldBytes
from harness_serial_startup import BOOTSTRAP
from harness_runtime_profile import relative_path
import harness_private_store as store
from probe_harness_guest import host_positive
from probe_harness_mailbox_input import sample_bytes, ANSWER

ROOT = Path(__file__).resolve().parents[1]
SCOPE = 'actual-fixed-mailbox-main-vm-sdk-first-call'
PARENT_SCOPE = 'actual-fixed-mailbox-main-vm-sdk-parent-stop'
PARENT_CASES = frozenset(('parent-eof', 'parent-extra'))
SOURCE_SCOPE = 'actual-fixed-mailbox-main-vm-sdk-source-refusal'
SOURCE_CASES = {'source-eof': b'E', 'source-foreign': b'F', 'source-truncated': b'T'}
CURRENT_SCOPE = 'actual-fixed-mailbox-main-vm-sdk-current-source-refusal'
CURRENT_CASES = {'request-replaced': b'R', 'request-mutated': b'M'}
MAX_TERMINAL_BYTES = MAX_STREAM_BYTES+MAX_LIFECYCLE_BYTES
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
        except BrokenPipeError as error:
            error.diagnostic_written_bytes = len(data)-len(remaining)
            raise
        if count <= 0:
            raise store.Refused('fixed-main diagnostic writer closed')
        remaining = remaining[count:]
    return len(data)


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


def _response_plan(command, call):
    """Closed diagnostic bytes only. The original main/source grants nothing."""
    modes = {b'G': 'response', b'C': 'cleanup', b'E': 'eof', b'F': 'foreign', b'T': 'truncated',
             b'R': 'request-replaced', b'M': 'request-mutated'}
    if type(command) is not bytes or command not in modes:
        raise store.Refused('diagnostic response continuation refused')
    parse_call(_json_frame(call)[4:])
    if command in (b'C', b'E'):
        return modes[command], b'', b''
    body = full_response(ANSWER)
    labels = dict(call)
    if command == b'F':
        digest = labels['request_sha256']
        labels['request_sha256'] = ('0' if digest[0] != '0' else '1')+digest[1:]
    metadata = response_frame({'protocol': 5, 'kind': 'mailbox_source_response', 'call': labels,
        'response_bytes': len(body)+(1 if command == b'T' else 0), 'response_sha256': hashlib.sha256(body).hexdigest()})
    return modes[command], metadata, body


def _reordered_request(raw):
    """Change JSON spelling only, preserving exact extent and decoded values."""
    try:
        if type(raw) is not bytes or not 1 <= len(raw) <= MAX_REQUEST_BYTES:
            raise ValueError()
        body = strict_json(raw)
        if type(body) is not dict or len(body) < 2:
            raise ValueError()
        changed = json.dumps(dict(reversed(tuple(body.items()))), allow_nan=False,
                             separators=(',', ':')).encode('ascii')
        if len(changed) != len(raw) or changed == raw or strict_json(changed) != body:
            raise ValueError()
        return changed
    except (ValueError, TypeError, UnicodeError, OverflowError):
        raise store.Refused('same-extent equivalent diagnostic JSON required') from None


def _identity(fd):
    row = os.fstat(fd)
    return [row.st_dev, row.st_ino]


def _mutate_request(outer, call, work_fd, request_fd, original, command, cut):
    """Fault only this diagnostic's actual private request; never a grant API."""
    if command not in (b'R', b'M') or not call.work.startswith(outer.relative+'/provider-attempts/mailbox-call-'):
        raise store.Refused('same private diagnostic request work required')
    if (len(original) != call.request_bytes or hashlib.sha256(original).hexdigest() != call.request_sha256
            or outer.read_file('received-request.raw', maximum=MAX_REQUEST_BYTES) != original):
        raise store.Refused('verified original request copy required before diagnostic mutation')
    owned_fds = []
    with store.Directory.root() as root, root.walk(call.work, private=True) as staged:
        owned_fds.extend((root.fd, staged.fd))
        if _identity(staged.fd) != _identity(work_fd):
            raise store.Refused('actual received request directory required')
        with HeldBytes(staged, 'request.json', original, maximum=MAX_REQUEST_BYTES) as guard:
            owned_fds.append(guard.fd)
            before = _identity(guard.fd)
            if before != _identity(request_fd) or os.get_inheritable(request_fd):
                raise store.Refused('actual original request lease required')
            if fcntl.fcntl(request_fd, fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY:
                raise store.Refused('read-only original request lease required')
            if time.monotonic() >= cut:
                raise store.Refused('original diagnostic mutation cut expired')
            if command == b'R':
                staged.create_file('request-replacement.json', original, maximum=MAX_REQUEST_BYTES)
                guard.check(); staged.check()
                # Atomic name replacement, no transient missing name. The original
                # bytes were copied and verified above; its actual FD remains held.
                os.replace('request-replacement.json', 'request.json',
                           src_dir_fd=staged.fd, dst_dir_fd=staged.fd)
                os.fsync(staged.fd)
            else:
                changed = _reordered_request(original)
                staged.check(); guard.check()
                fd = os.open('request.json', os.O_WRONLY | os.O_NONBLOCK | os.O_NOFOLLOW | os.O_CLOEXEC,
                             dir_fd=staged.fd)
                owned_fds.append(fd)
                try:
                    store.validate(fd, staged.device, directory=False, private=True)
                    if _identity(fd) != before:
                        raise store.Refused('same actual request inode required before write')
                    offset = 0
                    while offset < len(changed):
                        if time.monotonic() >= cut:
                            raise store.Refused('original diagnostic mutation cut expired')
                        try:
                            count = os.pwrite(fd, changed[offset:offset+65536], offset)
                        except InterruptedError:
                            continue
                        if not 0 < count <= min(65536, len(changed)-offset):
                            raise store.Refused('diagnostic request mutation made no progress')
                        offset += count
                    os.fsync(fd)
                finally:
                    os.close(fd)
            held = os.pread(request_fd, MAX_REQUEST_BYTES+1, 0)
            named = staged.read_file('request.json', maximum=MAX_REQUEST_BYTES)
            if len(held) != len(original) or len(named) != len(original) or strict_json(named) != strict_json(original):
                raise store.Refused('complete equivalent diagnostic request mutation required')
            refusal = None
            try:
                guard.check()
            except store.Refused as error:
                refusal = str(error)
            if refusal is None:
                raise store.Refused('actual current request guard did not refuse mutation')
            named_stat = os.stat('request.json', dir_fd=staged.fd, follow_symlinks=False)
            row = {'kind': 'request-replaced' if command == b'R' else 'request-mutated',
                'request_bytes': len(original), 'original_sha256': hashlib.sha256(original).hexdigest(),
                'held_after_sha256': hashlib.sha256(held).hexdigest(), 'named_after_sha256': hashlib.sha256(named).hexdigest(),
                'original_identity': before, 'held_after_identity': _identity(request_fd),
                'named_after_identity': [named_stat.st_dev, named_stat.st_ino],
                'held_after_links': os.fstat(request_fd).st_nlink, 'named_same_json': True,
                'source_directory_matches': True, 'guard_refused': True, 'guard_refusal': refusal,
                'readonly_request_lease': fcntl.fcntl(request_fd, fcntl.F_GETFL) & os.O_ACCMODE == os.O_RDONLY,
                'mutation_before_response': True}
            outer.create_file('request-held-after.raw', held, maximum=MAX_REQUEST_BYTES)
            outer.create_file('request-named-after.raw', named, maximum=MAX_REQUEST_BYTES)
    row['mutation_scopes_closed'] = _closed(owned_fds)
    return row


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
                mode, metadata, response = _response_plan(command, row)
                if command in (b'R', b'M'):
                    mutation = _mutate_request(work, labels, capsule._fds[0], capsule._fds[1], request, command, cut)
                    try:
                        capsule.check()
                        mutation['lease_snapshot_current'] = True
                    except store.Refused:
                        mutation['lease_snapshot_current'] = False
                    work.create_file('request-mutation.json', json.dumps(mutation).encode(), maximum=4096)
                written, outcome = 0, 'empty'
                if metadata:
                    work.create_file('diagnostic-response.frame', metadata, maximum=MAX_FRAME_BYTES+4)
                    work.create_file('diagnostic-response.raw', response, maximum=MAX_RESPONSE_BYTES)
                    try:
                        written = _write(writer._fd, metadata+response, cut)
                        outcome = 'sent'
                    except BrokenPipeError as error:
                        if command not in (b'F', b'R', b'M'):
                            raise
                        written = error.diagnostic_written_bytes
                        outcome = 'reader_closed'
                if command not in (b'R', b'M'):
                    capsule.check()
                fds = list(capsule._fds); capsule.close(); capsule = None
                if not _closed(fds):
                    raise store.Refused('diagnostic source leases remain open')
                peer.update(response_bytes=len(response), leases_closed=True, cleanup_only=command == b'C',
                    response_mode=mode, response_metadata_hex=metadata.hex(),
                    response_wire_bytes_written=written, response_write_outcome=outcome,
                    response_sha256=hashlib.sha256(response).hexdigest() if response else None)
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
            and peer['response_mode'] == 'response'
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
            and 'error' not in row and not any(key in row for key in ('parent_stop', 'source_refusal', 'current_source')))
    except (KeyError, TypeError, ValueError, AttributeError, store.Refused):
        return False


def _stopped_observations(row):
    """Shared negative snapshot DATA. Cause/ordering remain the caller's checks."""
    try:
        life = row['lifecycle']; capture = life['capture']; peer = row['peer']
        call = parse_call(_json_frame(row['call'])[4:])
        parse_lifecycle_frame(call.scope_id, _json_frame(life))
        return (type(row['input_bytes']) is int and row['input_bytes'] == MAX_MAILBOX_BYTES
            and row['input_sha256'] == hashlib.sha256(sample_bytes()).hexdigest()
            and type(row['worker_exit']) is int and row['worker_exit'] == 1
            and type(row['peer_exit']) is int and row['peer_exit'] == 0
            and type(peer['leases']) is int and peer['leases'] == 8
            and type(peer['sequence']) is int and peer['sequence'] == call.sequence == 1
            and peer['scope_id'] == call.scope_id and peer['input_sha256'] == call.input_sha256 == row['input_sha256']
            and type(peer['request_bytes']) is int and peer['request_bytes'] == call.request_bytes
            and peer['request_sha256'] == call.request_sha256
            and call.work.startswith(row['work']+'/provider-attempts/mailbox-call-')
            and peer['final_user_matches'] is True and peer['leases_closed'] is True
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
                'main_source_unchanged', 'private_lookups_empty', 'credential_unopened', 'ready_received'))
            and type(row['main_source_sha256']) is str and DIGEST.fullmatch(row['main_source_sha256']) is not None
            and type(row['provider_posts']) is int and row['provider_posts'] == 0
            and all(row[key] is False for key in ('runtime_substitution', 'main_wrapper',
                'node_original_qualified', 'source_grant_qualified', 'production_mailbox_qualified', 'full_verification'))
            and 'answer_bytes' not in row and 'answer_sha256' not in row and 'error' not in row)
    except (KeyError, TypeError, ValueError, AttributeError, store.Refused):
        return False


def qualifies_parent_stop(row):
    """Judge actual parent stop while the reply remains held; no Node proof."""
    try:
        peer = row['peer']
        return (_stopped_observations(row) and row['scope'] == PARENT_SCOPE and row['parent_stop'] in PARENT_CASES
            and 'source_refusal' not in row and 'current_source' not in row
            and peer['cleanup_only'] is True and peer['response_mode'] == 'cleanup'
            and type(peer['response_bytes']) is int and peer['response_bytes'] == 0
            and all(row[key] is True for key in ('parent_stimulus_after_full_request',
                'peer_alive_before_stimulus', 'peer_alive_after_worker_join', 'peer_cleanup_after_worker_join')))
    except (KeyError, TypeError, ValueError, AttributeError):
        return False


def qualifies_source_refusal(row):
    """Judge actual source refusal while parent input stays open. No use grant."""
    try:
        if (not _stopped_observations(row) or row['scope'] != SOURCE_SCOPE or 'parent_stop' in row or 'current_source' in row
                or row['source_refusal'] not in SOURCE_CASES
                or not all(row[key] is True for key in ('source_stimulus_after_full_request',
                    'parent_input_held_before_source', 'parent_input_held_after_worker_join'))
                or type(row['parent_post_execute_bytes']) is not int or row['parent_post_execute_bytes'] != 0):
            return False
        peer, case = row['peer'], row['source_refusal']
        if (peer['cleanup_only'] is not False or type(peer['response_bytes']) is not int
                or type(peer['response_wire_bytes_written']) is not int):
            return False
        if case == 'source-eof':
            return (peer['response_mode'] == 'eof' and peer['response_bytes'] == 0
                and peer['response_metadata_hex'] == '' and peer['response_sha256'] is None
                and peer['response_wire_bytes_written'] == 0 and peer['response_write_outcome'] == 'empty')
        encoded = peer['response_metadata_hex']
        if type(encoded) is not str or not 10 <= len(encoded) <= 2*(MAX_FRAME_BYTES+4):
            return False
        frame = bytes.fromhex(encoded)
        if len(frame) != int.from_bytes(frame[:4], 'big')+4:
            return False
        metadata = parse_response(frame[4:])
        call = parse_call(_json_frame(row['call'])[4:])
        response = full_response(ANSWER); digest = hashlib.sha256(response).hexdigest()
        if (peer['response_bytes'] != len(response) or peer['response_sha256'] != digest
                or metadata.response_sha256 != digest):
            return False
        total, written = len(frame)+len(response), peer['response_wire_bytes_written']
        if case == 'source-truncated':
            return (peer['response_mode'] == 'truncated' and metadata.call == call
                and metadata.response_bytes == len(response)+1
                and peer['response_write_outcome'] == 'sent' and written == total)
        expected = dict(row['call']); current = call.request_sha256
        expected['request_sha256'] = ('0' if current[0] != '0' else '1')+current[1:]
        return (peer['response_mode'] == 'foreign' and metadata.call == parse_call(_json_frame(expected)[4:])
            and metadata.response_bytes == len(response)
            and ((peer['response_write_outcome'] == 'sent' and written == total)
                or (peer['response_write_outcome'] == 'reader_closed' and len(frame) <= written < total)))
    except (KeyError, TypeError, ValueError, AttributeError, store.Refused):
        return False


def qualifies_current_source(row):
    """Judge actual current-request faults, never original source permission."""
    try:
        if (not _stopped_observations(row) or row['scope'] != CURRENT_SCOPE
                or any(key in row for key in ('parent_stop', 'source_refusal'))
                or row['current_source'] not in CURRENT_CASES
                or not all(row[key] is True for key in ('source_stimulus_after_full_request',
                    'parent_input_held_before_source', 'parent_input_held_after_worker_join'))
                or type(row['parent_post_execute_bytes']) is not int or row['parent_post_execute_bytes'] != 0):
            return False
        peer, mutation, case = row['peer'], row['mutation'], row['current_source']
        call = parse_call(_json_frame(row['call'])[4:])
        if (mutation['kind'] != case or mutation['original_sha256'] != call.request_sha256
                or type(mutation['request_bytes']) is not int or mutation['request_bytes'] != call.request_bytes
                or not all(mutation[key] is True for key in ('named_same_json', 'source_directory_matches',
                    'guard_refused', 'readonly_request_lease', 'mutation_before_response', 'mutation_scopes_closed'))
                or type(mutation['lease_snapshot_current']) is not bool
                or type(mutation['held_after_links']) is not int):
            return False
        identities = [mutation[key] for key in ('original_identity', 'held_after_identity', 'named_after_identity')]
        if any(type(value) is not list or len(value) != 2
                or any(type(item) is not int or not 0 < item < 2**64 for item in value) for value in identities):
            return False
        if identities[0] != identities[1]:
            return False
        if case == 'request-replaced':
            current = (identities[2] != identities[0] and mutation['held_after_links'] == 0
                and mutation['held_after_sha256'] == mutation['named_after_sha256'] == call.request_sha256
                and mutation['guard_refusal'] == 'single-link regular file required')
        else:
            current = (identities[2] == identities[0] and mutation['held_after_links'] == 1
                and mutation['held_after_sha256'] == mutation['named_after_sha256'] != call.request_sha256
                and type(mutation['named_after_sha256']) is str
                and DIGEST.fullmatch(mutation['named_after_sha256']) is not None
                and mutation['guard_refusal'] == 'held private fixture bytes changed')
        encoded = peer['response_metadata_hex']
        if (not current or type(encoded) is not str or not 10 <= len(encoded) <= 2*(MAX_FRAME_BYTES+4)
                or peer['cleanup_only'] is not False or peer['response_mode'] != case
                or type(peer['response_bytes']) is not int or type(peer['response_wire_bytes_written']) is not int):
            return False
        frame = bytes.fromhex(encoded)
        if len(frame) != int.from_bytes(frame[:4], 'big')+4:
            return False
        metadata = parse_response(frame[4:]); body = full_response(ANSWER)
        total, written = len(frame)+len(body), peer['response_wire_bytes_written']
        return (metadata.call == call and metadata.response_bytes == peer['response_bytes'] == len(body)
            and metadata.response_sha256 == peer['response_sha256'] == hashlib.sha256(body).hexdigest()
            and ((peer['response_write_outcome'] == 'sent' and written == total)
                or (peer['response_write_outcome'] == 'reader_closed' and 0 <= written < total)))
    except (KeyError, TypeError, ValueError, AttributeError, store.Refused):
        return False


def probe(artifact_relative, *, parent_stop=None, source_refusal=None, current_source=None):
    relative_path(artifact_relative)
    if parent_stop is not None and (type(parent_stop) is not str or parent_stop not in PARENT_CASES):
        raise store.Refused('fixed diagnostic parent-stop case required')
    if source_refusal is not None and (type(source_refusal) is not str or source_refusal not in SOURCE_CASES):
        raise store.Refused('fixed diagnostic source-refusal case required')
    if current_source is not None and (type(current_source) is not str or current_source not in CURRENT_CASES):
        raise store.Refused('fixed diagnostic current-source case required')
    if sum(value is not None for value in (parent_stop, source_refusal, current_source)) > 1:
        raise store.Refused('one fixed diagnostic stimulus required')
    relative = 'target/harness-gateway-probes/mailbox-fixed-main/'+uuid.uuid4().hex
    raw = sample_bytes()
    source_hash = hashlib.sha256((ROOT/MAIN).read_bytes()).hexdigest()
    private_fault = source_refusal is not None or current_source is not None
    scope_kind = (CURRENT_SCOPE if current_source is not None else SOURCE_SCOPE if source_refusal is not None
                  else PARENT_SCOPE if parent_stop is not None else SCOPE)
    report = {'scope': scope_kind, 'work': relative, 'artifacts': artifact_relative,
        'input_bytes': len(raw), 'input_sha256': hashlib.sha256(raw).hexdigest(),
        'main_source_sha256': source_hash, 'runtime_substitution': False, 'main_wrapper': False,
        'node_original_qualified': False, 'source_grant_qualified': False,
        'production_mailbox_qualified': False, 'full_verification': False}
    if parent_stop is not None:
        report['parent_stop'] = parent_stop
    if source_refusal is not None:
        report['source_refusal'] = source_refusal
    if current_source is not None:
        report['current_source'] = current_source
    if private_fault:
        report['parent_post_execute_bytes'] = 0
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
                held_parent = os.fstat(incoming.fileno())
                parent_pin = (held_parent.st_dev, held_parent.st_ino, held_parent.st_mode)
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
                        command = (CURRENT_CASES[current_source] if current_source is not None
                                   else SOURCE_CASES[source_refusal] if source_refusal is not None else b'G')
                        if private_fault:
                            report['parent_input_held_before_source'] = not incoming.closed
                        _write(peer.stdin.fileno(), command, cut); peer.stdin.close()
                        if private_fault:
                            report['source_stimulus_after_full_request'] = True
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
                        if len(terminal)+len(frame) > MAX_TERMINAL_BYTES:
                            raise store.Refused('bounded diagnostic terminal stream required')
                        terminal.extend(frame); frames += 1
                        if strict_json(frame[4:]).get('kind') == 'guest_mailbox_lifecycle':
                            lifecycle = parse_lifecycle_frame(scope, frame)
                        else:
                            if len(answer)+len(frame) > MAX_STREAM_BYTES:
                                raise store.Refused('bounded complete diagnostic answer required')
                            answer.extend(frame)
                    report['lifecycle'] = lifecycle.as_value() if lifecycle is not None else None
                    work.create_file('terminal.frames', bytes(terminal), maximum=MAX_TERMINAL_BYTES)
                    report.update(answer_stream_bytes=len(answer), terminal_frame_count=frames)
                    if parent_stop is None and not private_fault:
                        result = decode_answer_frames(scope, 1, bytes(answer))
                        if result['kind'] != 'answer':
                            raise store.Refused('actual diagnostic answer required')
                        work.create_file('answer.raw', result['body'], maximum=65536)
                        report.update(answer_bytes=len(result['body']), answer_sha256=hashlib.sha256(result['body']).hexdigest())
                    else:
                        _finish(worker); worker_joined = True
                        report.update(worker_joined=True, worker_exit=worker.returncode)
                        if parent_stop is not None:
                            report['peer_alive_after_worker_join'] = peer.poll() is None
                            _write(peer.stdin.fileno(), b'C', cut); peer.stdin.close()
                            report['peer_cleanup_after_worker_join'] = True
                        else:
                            held_parent = os.fstat(incoming.fileno())
                            report['parent_input_held_after_worker_join'] = (not incoming.closed
                                and (held_parent.st_dev, held_parent.st_ino, held_parent.st_mode) == parent_pin)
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
                if current_source is not None:
                    report['mutation'] = strict_json(work.read_file('request-mutation.json', maximum=4096))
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
    judge = (qualifies_current_source if current_source is not None else qualifies_source_refusal
             if source_refusal is not None else qualifies_parent_stop if parent_stop is not None else qualifies)
    report['diagnostic_qualified'] = judge(report)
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
    elif len(sys.argv) == 4 and sys.argv[1] == '--source-refusal':
        result = probe(sys.argv[3], source_refusal=sys.argv[2]); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result['diagnostic_qualified'] else 1)
    elif len(sys.argv) == 4 and sys.argv[1] == '--current-source':
        result = probe(sys.argv[3], current_source=sys.argv[2]); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result['diagnostic_qualified'] else 1)
    elif len(sys.argv) == 2:
        result = probe(sys.argv[1]); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result['diagnostic_qualified'] else 1)
    else:
        raise SystemExit('mailbox artifact directory; optional --parent-stop/--source-refusal/--current-source CASE')
