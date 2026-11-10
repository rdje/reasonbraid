#!/usr/bin/env python3
"""Actual isolated-source full synthetic mailbox TLS; no Node or VM proof."""
import array
from contextlib import contextmanager, ExitStack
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
from harness_inference_broker import strict_json
from harness_mailbox_call_wire import call_frame, parse_call
from harness_mailbox_fixture import full_response
from harness_mailbox_provider import MODEL, MAX_REQUEST_BYTES
from harness_mailbox_request_inputs import MailboxValidatedRequest
from harness_mailbox_source_channel import CLOCK_STARTED
from harness_mailbox_source_startup import BOOTSTRAP
from harness_mailbox_source_wire import preparation_frame
import harness_monitored_worker as monitor
import harness_owned_child as owned
import harness_private_store as store
from harness_provider_credentials import CredentialLease, guard
import harness_provider_fixture as transport
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_response import child_complete
from harness_provider_stdin import CredentialStdin
from harness_runtime_dependencies import PublicCommandCleanupPending
from probe_harness_mailbox_input import sample_bytes, ANSWER
from probe_harness_mailbox_source_child import closed, transfer, MAX_REPORT
from probe_harness_provider_fixture import server, response_case
from probe_harness_provider_tls import material, completed

SCOPE = 'actual-isolated-source-full-mailbox-tls-diagnostic'
CASES = ('positive', 'wrong-trust', 'tls12-only', 'raw-key', 'escaped-value', 'escaped-key',
         'cancelled', 'parent-read-failure', 'cleanup-pending')
FOOTER = b'\nRB_PROVIDER_META\n200\n0\n0\ntext/event-stream\n'
PARENT_FLAGS = ('validated_before_key_creation', 'raw_request_unchanged',
    'key_file_unchanged', 'parent_held_fds_closed', 'parent_children_reaped',
    'parent_child_pipes_closed', 'source_group_cleanup_confirmed',
    'source_stdio_copies_closed', 'fixture_threads_consumed', 'response_readback_matches',
    'private_python_cache_empty', 'key_current_through_source_join', 'source_exited_before_parent_signals')
SOURCE_FLAGS = ('full_answer_matches', 'once_refusal', 'cut_anchored',
    'source_imports_and_inputs_closed', 'source_finished', 'source_material_retired',
    'source_stdin_closed', 'all_children_reaped', 'all_child_pipes_closed', 'success',
    'parent_watch_joined', 'native_sessions_separate')


def request_bytes(original):
    return json.dumps({'model':MODEL, 'stream':True, 'store':False, 'max_output_tokens':2048,
        'input':[{'role':'user', 'content':[{'type':'input_text', 'text':original.decode('utf-8')}]}]},
        indent=1).encode()


def qualifies(report):
    """Grade diagnostic DATA. Actual evidence comes only from executing run()."""
    try:
        if type(report) is not dict:
            return False
        source = report['source']
        request = report['http_requests'][0]
        original, response = sample_bytes(), full_response(ANSWER)
        raw = request_bytes(original)
        child_complete(source['process'], len(response)+len(FOOTER))
        query = source['runtime_query']
        child_complete(query, query['output_observed_bytes'])
        return (report['scope'] == SCOPE and report['case'] == 'positive' and type(source) is dict
            and monitor.supported_host_profile(report['host_profile'])
            and source['host_profile'] == report['host_profile']
            and all(report[name] is True for name in PARENT_FLAGS)
            and all(source[name] is True for name in SOURCE_FLAGS)
            and source['dispatch_refused'] is False and source['current_after_dispatch'] is True
            and source['diagnostic_error'] is False and source['refusal_error_kind'] is None
            and source['cancellation_observed'] is False and source['parent_watch_reason'] is None
            and source['raw_credential_in_capture'] is False and source['escaped_credential_in_capture'] is False
            and report['closed_key']['state'] == report['closed_stdin']['state'] == 'closed'
            and type(report['input_bytes']) is int and report['input_bytes'] == len(original)
            and report['input_sha256'] == hashlib.sha256(original).hexdigest()
            and type(source['request_bytes']) is int and type(report['request_bytes']) is int
            and source['request_bytes'] == report['request_bytes'] == len(raw)
            and source['request_sha256'] == report['request_sha256'] == request['body_sha256']
                == hashlib.sha256(raw).hexdigest()
            and type(source['response_bytes']) is int and source['response_bytes'] == len(response)
            and source['response_sha256'] == hashlib.sha256(response).hexdigest()
            and len(report['http_requests']) == 1 and request['method'] == 'POST'
            and request['tls'] == 'TLSv1.3' and request['credential_in_body'] is False
            and all(request[name] is True for name in ('path_matches', 'host_matches',
                'body_matches', 'content_type_matches', 'authorization_matches'))
            and completed(report['material'], success=True)
            and all(type(value) is int and value == expected for value, expected in (
                (report['parent_native_children'], 2), (source['native_children'], 2),
                (report['native_children'], 4), (report['source_exit'], 0),
                (source['private_cause_count'], 0), (source['key_file_opens'], 0),
                (report['live_provider_calls'], 0), (report['vm_starts'], 0)))
            and all(report[name] is False for name in ('original_node_qualified',
                'production_transport_qualified', 'launch_qualified')))
    except (KeyError, TypeError, ValueError, IndexError):
        return False


def _rights(channel, frame, descriptors, deadline):
    """Send fixed-role imports on the first byte, then the bounded remainder."""
    with selectors.DefaultSelector() as selector:
        selector.register(channel, selectors.EVENT_WRITE)
        while True:
            guard(deadline, None)
            if not selector.select(min(.05, max(0, deadline-time.monotonic()))):
                continue
            try:
                count = channel.sendmsg([frame[:1]], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                    array.array('i', descriptors))])
            except (BlockingIOError, InterruptedError):
                continue
            if count != 1:
                raise store.Refused('source diagnostic first byte refused')
            break
    transfer(channel.fileno(), frame[1:], deadline, writing=True)


def _finish_child(child, *, reply=None, capture=None):
    """Wait for source-owned nested cleanup before any source-group signal.

    A source's monitored curl has its own session. Killing the source earlier
    would destroy that native cleanup owner. The caller revokes original input
    first and retains key/inputs/Child until exit, even after the original cut.
    Bounded diagnostic draining is cleanup, never renewed use permission.
    """
    errors = []

    def drain():
        nonlocal reply
        if reply is None or capture is None:
            return
        while True:
            try:
                piece = os.read(reply.fd, max(1, MAX_REPORT+5-len(capture)))
            except (BlockingIOError, InterruptedError):
                return
            except BaseException as error:
                errors.append(error)
                reply = None
                return
            if not piece:
                return
            capture.extend(piece)
            if len(capture) > MAX_REPORT+4:
                errors.append(store.Refused('source cleanup diagnostic bound exceeded'))
                reply = None
                return

    while child.returncode is None:
        try:
            drain()
            if not owned.exited_unreaped(child):
                time.sleep(.02)
                continue
            drain()  # Child has closed its writer; consume remaining metadata.
            owned.kill_and_reap(child)
        except BaseException as error:
            errors.append(error)
            if child.returncode is None:
                try:
                    time.sleep(.05)
                except BaseException as interrupted:
                    errors.append(interrupted)
    if errors:
        raise BaseExceptionGroup('source diagnostic child cleanup failed', errors)


class _PipeEnd:
    """Claim one actual diagnostic pipe end before close; never retry a number."""
    def __init__(self, fd):
        self.fd, self.error = fd, None

    def close(self):
        if self.error is not None:
            raise self.error
        if self.fd >= 0:
            fd, self.fd = self.fd, -1
            try:
                os.close(fd)
            except BaseException as error:
                self.error = error
                raise


class _ControlledParentReadFailure(RuntimeError):
    """One fixed diagnostic interruption; no caller-supplied exception/command."""


@contextmanager
def _channels():
    """Register each actual endpoint before unmasking pending main-thread signals."""
    with ExitStack() as resources:
        saved = signal.pthread_sigmask(signal.SIG_BLOCK,
            signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP})
        try:
            bootstrap, child_bootstrap = socket.socketpair()
            resources.enter_context(bootstrap); resources.enter_context(child_bootstrap)
            bridge, child_bridge = socket.socketpair()
            resources.enter_context(bridge); resources.enter_context(child_bridge)
            pairs = []
            for _ in range(3):
                pair = tuple(_PipeEnd(fd) for fd in os.pipe())
                for end in pair:
                    resources.callback(end.close)
                    os.set_inheritable(end.fd, False)
                    os.set_blocking(end.fd, False)
                pairs.append(pair)
            bootstrap.setblocking(False); bridge.setblocking(False)
        finally:
            signal.pthread_sigmask(signal.SIG_SETMASK, saved)
        yield bootstrap, child_bootstrap, bridge, child_bridge, pairs


def _exchange(profile, work, body, ca, key, source, port, call_value, cache, *, arrival=None,
              interrupt_reply=False, pending_cleanup=False):
    owned.available()
    child, imported, failure = None, None, None
    captured, cleanup_errors = bytearray(), []
    with _channels() as (bootstrap, child_bootstrap, bridge, child_bridge, pairs):
        (incoming, node_write), (node_read, outgoing), (reply_read, reply_write) = pairs
        environment = {'PATH':os.environ.get('PATH', os.defpath), 'LANG':'C', 'LC_ALL':'C',
            'HOME':str(store.ROOT/cache.relative), 'TMPDIR':str(store.ROOT/cache.relative),
            'XDG_CACHE_HOME':str(store.ROOT/cache.relative), 'PYTHONNOUSERSITE':'1'}
        child_entry = ('probe_harness_mailbox_source_pending_child.py' if pending_cleanup
                       else 'probe_harness_mailbox_source_child.py')
        command = [sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+str(store.ROOT/cache.relative),
            str(store.ROOT/'scripts'/child_entry)]
        try:
            saved = signal.pthread_sigmask(signal.SIG_BLOCK,
                signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP})
            try:
                child = monitor.subprocess.Popen(command, stdin=child_bootstrap, stdout=child_bridge,
                    stderr=reply_write.fd, close_fds=True, start_new_session=True,
                    cwd=store.ROOT/work.relative, env=environment)
            finally:
                signal.pthread_sigmask(signal.SIG_SETMASK, saved)
            child_bootstrap.close(); child_bridge.close()
            # Parent pipe originals stay held through source exit. The bounded
            # frame plus actual source join establishes completion without an
            # EOF claim while this parent's reply-write copy is still held.
            _rights(bootstrap, BOOTSTRAP, [incoming.fd, outgoing.fd, source.fd], key.deadline)
            bootstrap.shutdown(socket.SHUT_WR)
            if transfer(node_read.fd, len(CLOCK_STARTED), key.deadline) != CLOCK_STARTED:
                raise store.Refused('original source clock required')
            key.check(); body.check(); ca.check(); profile.check()
            lifetime = int((key.deadline-time.monotonic())*1000)
            frame = preparation_frame({'protocol':5, 'kind':'prepare_mailbox_source',
                'provider_profile':profile.relative, 'fixture_port':port,
                'lifetime_ms':lifetime, 'call':call_value})
            transfer(node_write.fd, frame, key.deadline, writing=True)
            descriptors = [work.fd, body.fd, ca.fd, profile.fd, profile.directory.fd,
                profile.credential_directory.fd, profile.attempts.fd, profile.root.fd]
            pins = [source_pin(fd, role, work.device) for role, fd in enumerate(descriptors)]
            _rights(bridge, encode_capsule(call_value['scope_id'], call_value['sequence'], pins),
                descriptors, key.deadline)
            if arrival is not None:
                if not arrival.wait(min(2, max(0, key.deadline-time.monotonic()))):
                    raise store.Refused('source diagnostic POST did not arrive')
                key.check()
                if interrupt_reply:
                    raise _ControlledParentReadFailure('controlled source parent reply interruption')
                node_write.close()  # Actual original publisher EOF, once.
            size = int.from_bytes(transfer(reply_read.fd, 4, key.deadline), 'big')
            if not 0 < size <= MAX_REPORT:
                raise store.Refused('bounded source diagnostic frame required')
            imported = strict_json(transfer(reply_read.fd, size, key.deadline))
            while not owned.exited_unreaped(child):
                key.check()
                guard(key.deadline, None)
                time.sleep(.01)
        except BaseException as error:
            failure = error
        finally:
            if child is not None:
                # Abort incomplete publication and revoke the original source.
                # These actual owners close once; no descriptor-table sweep.
                for close in (node_write.close, bootstrap.close, bridge.close):
                    try:
                        close()
                    except BaseException as error:
                        cleanup_errors.append(error)
                try:
                    _finish_child(child, reply=reply_read if imported is None else None, capture=captured)
                except BaseException as error:
                    cleanup_errors.append(error)
        if child is None:
            if failure is not None:
                raise failure
            raise store.Refused('source diagnostic child unavailable')
        if imported is None and captured:
            try:
                size = int.from_bytes(captured[:4], 'big')
                if not 0 < size <= MAX_REPORT or len(captured) != 4+size:
                    raise store.Refused('complete bounded source cleanup reply required')
                imported = strict_json(bytes(captured[4:]))
            except BaseException as error:
                cleanup_errors.append(error)
        try:
            key.check()
        except BaseException as error:
            cleanup_errors.append(error)
        if cleanup_errors:
            if failure is not None:
                cleanup_errors.insert(0, failure)
            raise BaseExceptionGroup('source diagnostic flow and cleanup failed', cleanup_errors)
        result = {'source':imported, 'source_exit':child.returncode,
            'source_group_cleanup_confirmed':True, 'key_current_through_source_join':True,
            'source_exited_before_parent_signals':True,
            'parent_read_interruption_consumed':type(failure) is _ControlledParentReadFailure}
    result['source_stdio_copies_closed'] = (child_bootstrap.fileno() == child_bridge.fileno() == -1
        and all(end.fd == -1 and end.error is None for end in (incoming, outgoing, reply_write)))
    if failure is not None:
        if type(failure) is _ControlledParentReadFailure:
            failure.diagnostic_data = result  # Actual observation, never a permit.
        raise failure
    return result


def _run_case(case):
    if type(case) is not str or case not in CASES:
        raise store.Refused('fixed isolated-source diagnostic case required')
    original = sample_bytes()
    raw = request_bytes(original)
    relative = 'target/harness-gateway-probes/mailbox-source-transport/'+uuid.uuid4().hex
    report = {'scope':SCOPE, 'case':case, 'work':relative, 'host_profile':monitor.host_profile(),
        'input_bytes':len(original), 'input_sha256':hashlib.sha256(original).hexdigest(),
        'request_bytes':len(raw), 'request_sha256':hashlib.sha256(raw).hexdigest(),
        'live_provider_calls':0, 'vm_starts':0, 'original_node_qualified':False,
        'production_transport_qualified':False, 'launch_qualified':False}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as work:
        for name in ('secrets', 'attempts'):
            os.mkdir(name, 0o700, dir_fd=work.fd)
        settings = {'version':1, 'profile':PROFILE_ID, 'endpoint':transport.ENDPOINT, 'model':MODEL,
            'credential':{'path':work.relative+'/secrets/api-key.json', 'version':'synthetic-mailbox-v1'},
            'attempts':work.relative+'/attempts', 'tls':{'minimum':'1.3', 'trust':'system'}}
        work.create_file('provider.json', json.dumps(settings).encode(), maximum=4096)
        work.create_file('original-input.json', original, maximum=len(original))
        children, held, value = [], [], None
        native_popen, native_engine = monitor.subprocess.Popen, monitor._run
        def observed(arguments, **options):
            if value is not None and value in str(arguments)+str(options.get('env')):
                raise store.Refused('parent credential in arguments or environment')
            child = native_popen(arguments, **options)
            children.append(child)
            return child
        def consumed_engine(*arguments, **options):
            try:
                return native_engine(*arguments, **options)
            except monitor.CleanupPending as pending:
                owner = PublicCommandCleanupPending(pending.child, arguments[1], errors=pending.errors)
                owner.finish_before_unwind()
                raise store.Refused('parent TLS material cleanup was pending') from None
        with patch.object(monitor.subprocess, 'Popen', side_effect=observed), \
                patch.object(monitor, '_run', side_effect=consumed_engine), \
                QualifiedProviderProfile(work.relative+'/provider.json') as profile, \
                profile.attempts.walk('call-1', create=True, private=True) as call_work, \
                call_work.walk('python-cache', create=True, private=True) as cache, ExitStack() as case_resources:
            call_value = {'protocol':5, 'kind':'guest_mailbox_call', 'scope_id':'isolated_source_tls',
                'sequence':1, 'work':call_work.relative, 'request_bytes':len(raw), 'output_tokens':2048,
                'request_sha256':hashlib.sha256(raw).hexdigest(),
                'input_sha256':hashlib.sha256(original).hexdigest()}
            data = parse_call(call_frame(call_value)[4:])
            report['validated_before_key_creation'] = not (store.ROOT/settings['credential']['path']).exists()
            request = MailboxValidatedRequest(profile, raw, data)
            request.check(profile)
            report['material'] = material(call_work)
            certificate = call_work.read_file('certificate.pem', maximum=4096)
            tls_work = None
            if case == 'wrong-trust':
                # A second actual certificate/key, never a synthetic TLS row.
                # Keep its held directory through the whole fixture/source join.
                tls_work = case_resources.enter_context(call_work.walk('different-trust', create=True, private=True))
                report['alternative_tls_material'] = material(tls_work)
            value = 'synthetic-'+uuid.uuid4().hex
            envelope = json.dumps({'kind':'api-key', 'version':'synthetic-mailbox-v1', 'value':value}).encode()
            profile.credential_directory.create_file('api-key.json', envelope, maximum=1024)
            with CredentialLease(profile, request, deadline=time.monotonic()+25) as key:
                call_work.create_file('request.json', raw, maximum=MAX_REQUEST_BYTES)
                with transport.HeldBytes(call_work, 'request.json', raw, maximum=MAX_REQUEST_BYTES) as body, \
                        transport.HeldBytes(call_work, 'certificate.pem', certificate, maximum=4096) as ca, \
                        CredentialStdin(key) as source:
                    held.extend((key.fd, body.fd, ca.fd, source.fd))
                    case_name = case if case in ('raw-key', 'escaped-value', 'escaped-key') else 'positive'
                    fixture_options = ({'mailbox_answer':ANSWER} if case in ('positive','cleanup-pending') else
                        {'tls_version':'1.2-only' if case == 'tls12-only' else '1.3', 'tls_directory':tls_work})
                    arrival = release = None
                    if case in ('cancelled', 'parent-read-failure'):
                        arrival, release = threading.Event(), threading.Event()
                        fixture_options.update(arrival=arrival, release=release)
                    if case_name != 'positive':
                        report['expected_native_output_bytes'] = len(response_case(case_name, value)[2])+len(FOOTER)
                    with server(call_work, request, value, case_name, **fixture_options) as (port, state):
                        try:
                            try:
                                report.update(_exchange(profile, call_work, body, ca, key, source,
                                    port, call_value, cache, arrival=arrival,
                                    interrupt_reply=case == 'parent-read-failure', pending_cleanup=case == 'cleanup-pending'))
                            except _ControlledParentReadFailure as error:
                                if case != 'parent-read-failure':
                                    raise
                                report.update(error.diagnostic_data)
                                report['parent_first_failure_preserved'] = True
                        finally:
                            if release is not None:
                                release.set()  # Source/native joins have been consumed.
                    report.update(http_requests=state['requests'], fixture_threads_consumed=state['threads_consumed'],
                        handler_errors=state['handler_errors'], pre_http_disconnects=state['pre_http_disconnects'],
                        response_hold_observed=state['response_hold_observed'],
                        response_hold_released=state['response_hold_released'],
                        response_hold_timed_out=state['response_hold_timed_out'])
                    if report['source_exit'] == 0:
                        response = call_work.read_file('source-response.raw', maximum=2*1024*1024)
                        report['response_readback_matches'] = response==full_response(ANSWER)
                    report['raw_request_unchanged'] = call_work.read_file('request.json', maximum=MAX_REQUEST_BYTES)==raw
                    report['response_not_created'] = not (store.ROOT/call_work.relative/'source-response.raw').exists()
                    key.check()
                report['closed_stdin'] = source.receipt()
            report['closed_key'] = key.receipt()
            report['parent_held_fds_closed'] = closed(held)
            report['key_file_unchanged'] = profile.credential_directory.read_file('api-key.json', maximum=1024)==envelope
            report['private_python_cache_empty'] = not any((store.ROOT/cache.relative).iterdir())
        report.update(parent_native_children=len(children), native_children=len(children)+report['source'].get('native_children', 0),
            parent_children_reaped=all(child.returncode is not None for child in children),
            parent_child_pipes_closed=all(pipe is None or pipe.closed
                for child in children for pipe in (child.stdout, child.stderr)))
        if value in json.dumps(report):
            raise store.Refused('source diagnostic public material refused')
    report['diagnostic_qualified'] = qualifies(report)
    return report


def run():
    return _run_case('positive')


if __name__ == '__main__':
    if len(sys.argv) != 1:
        raise SystemExit('fixed isolated-source TLS diagnostic accepts no selectors')
    os.umask(0o077)
    result = run()
    print(json.dumps(result, indent=2))
    raise SystemExit(0 if result['diagnostic_qualified'] else 1)
