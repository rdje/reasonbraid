#!/usr/bin/env python3
"""Fixed isolated diagnostic source; synthetic TLS, never an original Node grant."""
from contextlib import ExitStack, nullcontext
import copy
import errno
import hashlib
import json
import os
from pathlib import Path
import selectors
import signal
import socket
import sys
import threading
import time
import traceback
from unittest.mock import patch
import uuid

# -I -S deliberately ignores ambient Python paths and site configuration.
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'scripts'))

from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_reply_pipe import GuestReplyWriter
from harness_guest_source_bridge import require_fixed_stdio, require_bootstrap_bridge, prepare_bridge
from harness_control_reader import ControlReader, finish_before_exit
from harness_mailbox_fixture import full_response
from harness_mailbox_provider import MAX_REQUEST_BYTES
from harness_mailbox_request_inputs import MailboxValidatedRequest
from harness_mailbox_source_startup import MailboxSourceStartup, MailboxSourceCleanupPending
from harness_mailbox_source_transport import MailboxPreparedSourceCall
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as transport
from harness_provider_profile import QualifiedProviderProfile
from harness_runtime_dependencies import PublicCommandCleanupPending
import harness_runtime_dependencies as dependencies
from harness_startup_rights import _raise_cleanup
from probe_harness_mailbox_input import ANSWER

MAX_REPORT = 16384


def closed(descriptors):
    """Inspect just our recorded numbers at an exclusive, joined boundary."""
    for fd in descriptors:
        try:
            os.fstat(fd)
        except OSError as error:
            if error.errno != errno.EBADF:
                raise
        else:
            return False
    return True


def transfer(fd, count_or_bytes, deadline, *, writing=False):
    """Bounded diagnostic I/O only; no readiness, origin or use grant."""
    data = memoryview(count_or_bytes) if writing else bytearray()
    with selectors.DefaultSelector() as selector:
        selector.register(fd, selectors.EVENT_WRITE if writing else selectors.EVENT_READ)
        while (len(data) > 0 if writing else len(data) < count_or_bytes):
            remaining = deadline-time.monotonic()
            if remaining <= 0:
                raise store.Refused('bounded source diagnostic I/O expired')
            if not selector.select(min(.05, remaining)):
                continue
            try:
                if writing:
                    count = os.write(fd, data)
                    if count <= 0:
                        raise store.Refused('source diagnostic writer closed')
                    data = data[count:]
                else:
                    piece = os.read(fd, count_or_bytes-len(data))
                    if not piece:
                        raise store.Refused('complete source diagnostic bytes required')
                    data.extend(piece)
            except (BlockingIOError, InterruptedError):
                continue
    return None if writing else bytes(data)


class _ParentCancellation:
    """Sole diagnostic reader after all quiescent adoption/stdin preparation.

    No grants or commands are read here. EOF, extra input or the original cut
    stops the actual root/event. Root retains the read FD until this reader joins.
    """
    def __init__(self, startup):
        if type(startup) is not MailboxSourceStartup:
            raise store.Refused('actual diagnostic source root required')
        startup.check()
        self.root, self.stop, self.reason = startup, threading.Event(), None
        self.native_active = self.inputs_held = self.finish_pending = False
        self.pending, self.selector_fd = None, None
        self.reader = ControlReader(startup.control)

    def start(self):
        if self.reader.thread is not None:
            raise store.Refused('source diagnostic parent watcher already started')
        return self.reader.start(self._watch, name='mailbox-diagnostic-parent', stop=self.stop)

    def _cancel(self, reason):
        with self.root._lock:
            self.reason = reason
            self.root.close()
            active = self.root._native_active
            self.native_active = active is not None and active[1] is self.root._stdin_state
            if self.native_active:
                # As-of custody inspection after cancellation, not a current
                # permission. Hold root lock until its active scope is observed.
                self.inputs_held = (self.root._credential_state._value is not None
                    and all(os.fstat(fd) for fd in (self.root._header,
                        self.root._control.fileno(), self.root._stdin_state._fd)))
                try:
                    self.root.finish()
                except MailboxSourceCleanupPending as pending:
                    self.pending = pending  # Actual owner, not supplied DATA.
                    self.finish_pending = pending.owner is self.root and not self.root._finished
                else:
                    raise store.Refused('source retired an active diagnostic native scope')

    def _watch(self):
        try:
            with selectors.DefaultSelector() as selector:
                self.selector_fd = selector.fileno()
                selector.register(self.reader.fileno(), selectors.EVENT_READ)
                while not self.stop.is_set():
                    if time.monotonic() >= self.root.deadline:
                        self._cancel('deadline')
                        return
                    if not selector.select(.02) or self.stop.is_set():
                        continue
                    try:
                        piece = self.reader.receive(1, 1, deadline=self.root.deadline, stop=self.stop)
                    except (BlockingIOError, InterruptedError):
                        continue
                    self._cancel('parent_closed' if not piece else 'unexpected_input')
                    return
        except BaseException as error:
            self.reader.remember(error)
            try:
                self.root.close()
            except BaseException as cleanup:
                self.reader.remember(cleanup)

    def close(self):
        try:
            self.reader.close()
        except BaseException as error:
            self.reader.remember(error)
            # Keep actual root/inputs through interrupted or unknown starts and
            # joins. This returns only once the actual reader has been consumed.
            finish_before_exit(self.reader.pending)
        self.reader.raise_errors()


class _UnconfirmedCleanup:
    """Fixed diagnostic fault at native cleanup only; real Child/recovery remain."""
    def __init__(self, root, work, children):
        self.root, self.work, self.children = root, work, children
        self.first = store.Refused('controlled first native cleanup refusal')
        self.child, self.pending = None, None
        self.refusals = self.recoveries = 0
        self.observed, self.inspection_errors = {}, []
        self._reap = dependencies.kill_and_reap
        self._patches = ExitStack()

    def __enter__(self):
        try:
            self._patches.enter_context(patch.object(monitor.owned, 'kill_and_reap', side_effect=self._refuse))
            self._patches.enter_context(patch.object(dependencies, 'kill_and_reap', side_effect=self._recover))
        except BaseException:
            self._patches.close()
            raise
        return self

    def __exit__(self, *args):
        return self._patches.__exit__(*args)

    def _refuse(self, child):
        self.refusals += 1
        self.child = child  # Actual Popen supplied by the monitor, before refusal.
        raise self.first

    def _recover(self, child):
        self.recoveries += 1
        pending = self.root._native_pending
        self.pending = pending
        with self.root._lock:
            active = self.root._native_active
            self.observed.update(
                actual_pending_child=(type(pending) is monitor.CleanupPending
                    and pending.child is child is self.child and any(child is made for made in self.children)),
                first_failure_is_pending=self.root._failure is pending,
                native_scope_retained=active is not None and active[1] is self.root._stdin_state,
                child_unreaped_before_recovery=child.returncode is None,
                first_cause_retained=type(pending) is monitor.CleanupPending
                    and len(pending.errors) == 1 and pending.errors[0] is self.first)
            if type(pending) is monitor.CleanupPending:
                self.observed['original_pending_process'] = copy.deepcopy(pending.receipt)
            try:
                state = self.root._credential_state
                _capsule, profile, work, body, ca, _request = state._inputs
                self.observed['material_and_inputs_held'] = (work is self.work and state._value is not None
                    and all(os.fstat(fd) for fd in (self.root._header, self.root._stdin_state._fd,
                        self.root._control.fileno(), work.fd, body.fd, ca.fd, profile.fd, *_capsule._fds)))
                self.observed['finish_retains_actual_pending'] = False
                if self.observed['native_scope_retained']:
                    try:
                        self.root.finish()
                    except MailboxSourceCleanupPending as owner:
                        self.observed['finish_retains_actual_pending'] = (owner.owner is self.root
                            and any(cause is pending for cause in owner.causes) and not self.root._finished)
            except BaseException as error:
                # Diagnostic inspection must never strand the actual native
                # child. A false observation refuses grading after real cleanup.
                self.observed['material_and_inputs_held'] = False
                self.inspection_errors.append(error)
        self._reap(child)  # Real public native helper, retaining original inputs.
        self.observed.update(child_reaped_after_recovery=child.returncode is not None,
            child_pipes_closed_after_recovery=child.stdout.closed and child.stderr.closed,
            recovered_child_exit=child.returncode)
        _raise_cleanup(self.inspection_errors)

    def accepts(self, error):
        def leaves(value):
            if isinstance(value, BaseExceptionGroup):
                return [leaf for nested in value.exceptions for leaf in leaves(nested)]
            return [value]
        actual = leaves(error)
        return (self.pending is not None and isinstance(error, BaseExceptionGroup) and len(actual) == 2
            and any(value is self.pending for value in actual) and any(value is self.first for value in actual))

    def report(self):
        return {**self.observed, 'injected_refusals':self.refusals, 'native_recoveries':self.recoveries}


def _run(*, pending_cleanup):
    startup = reply = bridge = None
    children, failures, held, separate_sessions = [], [], [], []
    stage, report, key_opens, dispatch_error = 'stdio', {}, [], None
    watcher = None
    cleanup_probe = None
    native_popen, native_open = monitor.subprocess.Popen, os.open

    def observed(arguments, **options):
        if startup is not None and startup._credential_state is not None:
            with startup._credential_state._lock:
                value = startup._credential_state._value
                if value and value.decode('ascii') in str(arguments)+str(options.get('env')):
                    raise store.Refused('source credential in arguments or environment')
        child = native_popen(arguments, **options)
        children.append(child)  # Actual object, before any observation/wait.
        try:
            separate_sessions.append(os.getpgid(child.pid) != os.getpgrp())
        except OSError:
            separate_sessions.append(None)  # Refuse grading, never strand Child.
        return child

    def opened(path, *arguments, **options):
        if Path(path).name == 'api-key.json':
            key_opens.append(True)
        return native_open(path, *arguments, **options)

    try:
        require_fixed_stdio()
        require_bootstrap_bridge()
        reply = GuestReplyWriter.from_stdio()
        stage = 'bootstrap'
        startup = MailboxSourceStartup.from_stdio()
        held.extend((*startup._control._fds, startup._header))
        bridge = socket.socket(fileno=1)  # Borrow fixed stdout, never print here.
        prepare_bridge(startup.control, bridge)
        with ExitStack() as inputs, patch.object(monitor.subprocess, 'Popen', side_effect=observed), \
                patch.object(os, 'open', side_effect=opened):
            try:
                startup.announce_clock()
                data = startup.receive_preparation()
                stage = 'capsule'
                capsule = inputs.enter_context(GuestInputReceiver(bridge,
                    deadline=min(startup.deadline, startup.startup_started+5)).receive())
                held.extend(capsule._fds)
                profile = inputs.enter_context(QualifiedProviderProfile(data.provider_profile))
                root = inputs.enter_context(store.Directory.root())
                work = inputs.enter_context(root.walk(data.call.work, private=True))
                raw = work.read_file('request.json', maximum=MAX_REQUEST_BYTES)
                certificate = work.read_file('certificate.pem', maximum=4096)
                request = MailboxValidatedRequest(profile, raw, data.call)
                body = inputs.enter_context(transport.HeldBytes(work, 'request.json', raw, maximum=MAX_REQUEST_BYTES))
                ca = inputs.enter_context(transport.HeldBytes(work, 'certificate.pem', certificate, maximum=4096))
                held.extend((profile.fd, profile.root.fd, profile.directory.fd,
                    profile.credential_directory.fd, profile.attempts.fd, root.fd, work.fd, body.fd, ca.fd))
                stage = 'credential'
                credential = startup.prepare_credential(capsule, profile=profile,
                    work=work, body=body, certificate=ca, request=request)
                stage = 'runtime'
                # A query precedes the source native scope. Consume its actual
                # pending Child inside these input/work lifetimes on all exits.
                native_engine = monitor._run
                def consumed_query(*arguments, **options):
                    try:
                        return native_engine(*arguments, **options)
                    except monitor.CleanupPending as pending:
                        owner = PublicCommandCleanupPending(pending.child, work, errors=pending.errors)
                        owner.finish_before_unwind()
                        raise store.Refused('source runtime query cleanup was pending') from None
                with patch.object(monitor, '_run', side_effect=consumed_query):
                    runtime = inputs.enter_context(transport.FixtureRuntime(work,
                        deadline=startup.deadline, cancel=startup._cancel))
                held.append(runtime.curl.fd)
                stage = 'prepare-call'
                prepared = MailboxPreparedSourceCall.from_credential(credential, runtime)
                held.append(startup._stdin_state._fd)
                watcher = _ParentCancellation(startup)
                watcher.start()  # Retain the owner before any native thread start.
                stage = 'dispatch'
                cleanup_probe = _UnconfirmedCleanup(startup, work, children) if pending_cleanup else None
                try:
                    with (cleanup_probe if cleanup_probe is not None else nullcontext()):
                        facts = prepared.dispatch_completed()
                except BaseException as error:
                    if not isinstance(error, store.Refused) and not (cleanup_probe is not None and cleanup_probe.accepts(error)):
                        raise
                    # Preserve the actual row/cause and all cleanup observations
                    # for negative diagnostics. No error text/material crosses
                    # the reply pipe, and a refusal still exits unsuccessfully.
                    dispatch_error = error
                else:
                    response = facts.response_body_for(request)
                    work.create_file('source-response.raw', response, maximum=2*1024*1024)
                    report.update(response_bytes=len(response), response_sha256=hashlib.sha256(response).hexdigest(),
                        full_answer_matches=response==full_response(ANSWER))
                try:
                    prepared.dispatch_completed()
                except store.Refused:
                    once = True
                else:
                    raise store.Refused('source diagnostic repeated native dispatch')
                current = True
                try:
                    credential.check(); prepared.check(); runtime.check()
                except store.Refused:
                    if not startup._cancel.is_set():
                        raise
                    current = False  # Cancellation is never current permission.
                capture = prepared._state._capture
                if not capture:
                    raise store.Refused('actual source native capture required')
                stdout, stderr, _process = capture[-1]
                with credential._state._lock:
                    if current:
                        credential.check()
                    secret = credential._state._value
                    if secret is None or startup._finished:
                        raise store.Refused('source material retired before native capture observation')
                    escaped = ''.join('\\u%04x' % byte for byte in secret).encode('ascii')
                    raw_reflection = secret in stdout or secret in stderr
                    escaped_reflection = escaped in stdout or escaped in stderr
                del secret, escaped, stdout, stderr, _process
                report.update(request_bytes=len(raw), request_sha256=hashlib.sha256(raw).hexdigest(),
                    once_refusal=once, dispatch_refused=dispatch_error is not None,
                    current_after_dispatch=current, diagnostic_error=False,
                    cancellation_observed=startup._cancel.is_set(),
                    raw_credential_in_capture=raw_reflection,
                    escaped_credential_in_capture=escaped_reflection,
                    refusal_error_kind=None if dispatch_error is None else type(dispatch_error).__name__,
                    process=prepared.process_data, runtime_query=runtime.query,
                    private_cause_count=len(prepared.private_causes),
                    cut_anchored=startup.deadline==startup.startup_started+data.lifetime_ms/1000)
                if cleanup_probe is not None:
                    report['cleanup_probe'] = cleanup_probe.report()
                stage = 'finish'
            finally:
                # Sole reader joins before root drain; native scope has already
                # returned. Preserve simultaneous causes before inputs unwind.
                cleanup_errors = []
                if watcher is not None:
                    try:
                        watcher.close()
                    except BaseException as error:
                        cleanup_errors.append(error)
                    report.update(parent_watch_joined=watcher.reader.closed
                            and (watcher.reader.thread is None or not watcher.reader.thread.is_alive()),
                        parent_watch_reason=watcher.reason, native_active_at_cancel=watcher.native_active,
                        source_inputs_held_at_cancel=watcher.inputs_held,
                        root_finish_pending_at_cancel=watcher.finish_pending)
                    if watcher.selector_fd is not None:
                        held.append(watcher.selector_fd)
                try:
                    startup.finish()
                except BaseException as error:
                    cleanup_errors.append(error)
                if cleanup_errors and sys.exception() is not None:
                    cleanup_errors.insert(0, sys.exception())
                _raise_cleanup(cleanup_errors)
        report.update(source_imports_and_inputs_closed=closed(held),
            source_finished=startup._finished and startup._native_active is None
                and (startup._native_pending is None or startup._native_pending.child.returncode is not None)
                and startup._active is None,
            pending_child_retained=startup._native_pending is not None,
            retained_pending_child_reaped=(startup._native_pending is None
                or startup._native_pending.child.returncode is not None),
            source_material_retired=startup._credential_state._value is None,
            source_stdin_closed=startup._stdin_state._closed and startup._stdin_state._fd == -1,
            native_children=len(children), key_file_opens=len(key_opens),
            native_sessions_separate=len(separate_sessions) == len(children)
                and all(value is True for value in separate_sessions),
            all_children_reaped=all(child.returncode is not None for child in children),
            all_child_pipes_closed=all(child.stdout.closed and child.stderr.closed for child in children),
            host_profile=monitor.host_profile(), success=dispatch_error is None)
    except BaseException as error:
        failures.append(error)
    finally:
        if startup is not None:
            try:
                startup.finish()
            except BaseException as error:
                failures.append(error)
        if bridge is not None:
            try:
                bridge.detach()
            except BaseException as error:
                failures.append(error)
    if failures or dispatch_error is not None:
        # Full private trace stays on the repository volume. The pipe reports
        # only stage and relative evidence path, never exception/material text.
        relative = 'target/harness-gateway-probes/mailbox-source-error-'+uuid.uuid4().hex+'.log'
        causes = failures + ([] if dispatch_error is None else [dispatch_error])
        trace = ''.join(''.join(traceback.format_exception(error)) for error in causes).encode()
        with store.Directory.root() as root:
            parent, name = relative.rsplit('/', 1)
            with root.walk(parent, create=True, private=True) as logs:
                logs.create_file(name, trace, maximum=2*1024*1024)
        if failures:
            report = {'success':False, 'stage':stage, 'diagnostic_error':True}
        report['private_error_log'] = relative
    payload = json.dumps(report, separators=(',', ':'), allow_nan=False).encode('ascii')
    try:
        if reply is None or not 0 < len(payload) <= MAX_REPORT:
            raise store.Refused('bounded source diagnostic reply unavailable')
        reply.check()
        transfer(reply._fd, len(payload).to_bytes(4, 'big')+payload, time.monotonic()+1, writing=True)
    finally:
        if reply is not None:
            reply.close()
    return not failures and dispatch_error is None


def run():
    return _run(pending_cleanup=False)


def run_pending():
    """Separate fixed diagnostic entrypoint; no fault selector in source wire."""
    return _run(pending_cleanup=True)


if __name__ == '__main__':
    if len(sys.argv) != 1:
        raise SystemExit('fixed source diagnostic accepts no selectors')
    os.umask(0o077)
    # Parent masks main-thread signals only through actual Child registration.
    # Restore the fixed child's normal signal mask before any owned resources,
    # imports/adoption, watchers or native descendants can need cancellation.
    signal.pthread_sigmask(signal.SIG_SETMASK, set())
    raise SystemExit(0 if run() else 1)
