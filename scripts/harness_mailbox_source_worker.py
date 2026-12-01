"""Fixed mailbox source main; no original Node or VM authority."""
from contextlib import ExitStack, contextmanager
from pathlib import Path
import socket
import sys
import time
import traceback
from urllib.parse import urlsplit

sys.path.insert(0,str(Path(__file__).resolve().parent))
from harness_guest_input_capsule import GuestInputReceiver, OpenedInputCapsule
from harness_guest_reply_pipe import GuestReplyWriter
from harness_guest_source_bridge import require_fixed_stdio, require_bootstrap_bridge, prepare_bridge
from harness_mailbox_provider import MAX_REQUEST_BYTES
from harness_mailbox_request_inputs import MailboxValidatedRequest
from harness_mailbox_source_channel import _operation, _receive_preparation
from harness_mailbox_source_credential import MailboxSourceCredential, _HeaderState, _hold_header
from harness_mailbox_source_startup import MailboxSourceStartup, MailboxSourceCleanupPending
from harness_mailbox_source_transport import MailboxPreparedSourceCall, _SourceCallState, _prepare_call
from harness_mailbox_source_wire import MailboxSourceData, MailboxSystemSourceData, parse_selected_preparation
from harness_mailbox_system_input_match import match_system_inputs
import harness_private_store as store
import harness_provider_fixture as transport
from harness_provider_profile import QualifiedProviderProfile
import harness_provider_system as system_transport
from harness_startup_rights import _raise_cleanup
from harness_system_input_capsule import OpenedSystemInputCapsule, SystemInputReceiver


def _finish_inputs(startup, failures):
    """Never unwind actual inputs while a registered consumer remains live."""
    pending_seen = False
    while True:
        try:
            startup.finish_parent_watch()
        except BaseException as error:
            if not any(prior is error for prior in failures): failures.append(error)
        try:
            startup.finish()
        except MailboxSourceCleanupPending as pending:
            if not pending_seen:
                failures.append(pending)
                pending_seen = True
            try:
                time.sleep(.05)
            except BaseException as error:
                failures.append(error)
        except BaseException as error:
            failures.append(error)
            return
        else:
            return


@contextmanager
def _open_system_inputs(startup, capsule):
    """Keep the original protected request and seven received leases in scope."""
    if type(startup) is not MailboxSourceStartup or type(capsule) is not OpenedSystemInputCapsule:
        raise store.Refused('actual system mailbox source owners required')
    startup.check_preparation()
    data = startup.preparation_data
    if type(data) is not MailboxSystemSourceData:
        raise store.Refused('original system mailbox preparation required')
    capsule.check()
    with ExitStack() as inputs:
        profile = inputs.enter_context(QualifiedProviderProfile(data.provider_profile))
        root = inputs.enter_context(store.Directory.root())
        work = inputs.enter_context(root.walk(data.call.work, private=True))
        raw = work.read_file('request.json', maximum=MAX_REQUEST_BYTES)
        request = MailboxValidatedRequest.for_system_profile(profile, raw, data.call)
        body = inputs.enter_context(transport.HeldBytes(
            work, 'request.json', raw, maximum=MAX_REQUEST_BYTES))
        match_system_inputs(capsule, profile=profile, work=work, body=body,
                            request=request, call=data.call)
        startup.check_preparation()
        yield profile, work, body, request


class _SystemHeaderState(_HeaderState):
    __slots__ = ()

    def _match_sources(self, call):
        capsule, profile, work, body, request = self._inputs
        match_system_inputs(capsule, profile=profile, work=work, body=body,
                            request=request, call=call)


def _prepare_system_credential(startup, capsule, *, profile, work, body, request):
    """Claim the same header operation for the actual retained system offer."""
    with _operation(startup, '_credential_attempted', writing=False):
        startup.check_preparation()
        if type(startup.preparation_data) is not MailboxSystemSourceData:
            raise store.Refused('system mailbox source preparation required')
        state = _SystemHeaderState(startup, (capsule, profile, work, body, request))
        return _hold_header(startup, state)


class _SystemSourceCallState(_SourceCallState):
    __slots__ = ()
    _timeout = 30

    def _invocation(self, _root):
        _capsule, profile, work, body, _request = self._credential._inputs
        target = profile.settings.endpoint
        if (type(self._runtime) is not system_transport.SystemRuntime
                or urlsplit(target).hostname == transport.HOST):
            raise store.Refused('actual protected system mailbox transport required')
        self._runtime.check()
        body.rewind()
        arguments = system_transport._arguments(self._runtime, body, target)
        return arguments, work, (body.fd,)


def _prepare_system_call(credential, runtime):
    if (type(credential) is not MailboxSourceCredential
            or type(credential._state) is not _SystemHeaderState
            or type(runtime) is not system_transport.SystemRuntime):
        raise store.Refused('actual system source credential and runtime required')
    return _prepare_call(credential, runtime, _SystemSourceCallState)


def _run_received(startup,capsule,reply):
    """Actual received owners only; cleanup stays inside opened input lifetimes.

    No task/command/runtime/result/cut selector. Original Node/key/source binding
    and a fresh authorization remain the original launcher's separate duties.
    """
    if type(startup) is not MailboxSourceStartup or type(reply) is not GuestReplyWriter:
        raise store.Refused('actual received source owners required')
    startup.check_preparation()
    data = startup.preparation_data
    system = type(data) is MailboxSystemSourceData
    if not ((system and type(capsule) is OpenedSystemInputCapsule)
            or (type(data) is MailboxSourceData and type(capsule) is OpenedInputCapsule)):
        raise store.Refused('original mailbox preparation and capsule family required')
    work, failures, result = None, [], None
    with ExitStack() as inputs:
        try:
            # Runtime qualification consumes its own pending query before any
            # executable/work unwind. Stdin preparation still precedes threads.
            if system:
                profile, work, body, request = inputs.enter_context(_open_system_inputs(startup, capsule))
                credential = _prepare_system_credential(startup, capsule, profile=profile,
                                                        work=work, body=body, request=request)
                runtime = inputs.enter_context(system_transport.SystemRuntime(
                    work, deadline=startup.deadline, cancel=startup._cancel))
                call = _prepare_system_call(credential, runtime)
            else:
                profile = inputs.enter_context(QualifiedProviderProfile(data.provider_profile))
                root = inputs.enter_context(store.Directory.root())
                work = inputs.enter_context(root.walk(data.call.work,private=True))
                raw = work.read_file('request.json',maximum=MAX_REQUEST_BYTES)
                certificate = work.read_file('certificate.pem',maximum=4096)
                request = MailboxValidatedRequest(profile,raw,data.call)
                body = inputs.enter_context(transport.HeldBytes(work,'request.json',raw,maximum=MAX_REQUEST_BYTES))
                ca = inputs.enter_context(transport.HeldBytes(work,'certificate.pem',certificate,maximum=4096))
                credential = startup.prepare_credential(capsule,profile=profile,work=work,
                    body=body,certificate=ca,request=request)
                runtime = inputs.enter_context(transport.FixtureRuntime(work,
                    deadline=startup.deadline,cancel=startup._cancel))
                call = MailboxPreparedSourceCall.from_credential(credential,runtime)
            startup.announce_readiness()
            if startup.receive_dispatch() is None:
                result = 'parent_closed'
            else:
                startup.start_parent_watch()  # Actual root owns even failed starts.
                startup.check_dispatch()
                call.dispatch_completed()
                publication = startup.prepare_publication(reply)
                publication.send_response()
                publication.send_completion()
                result = 'provider_completed'
        except BaseException as error:
            failures.append(error)
        finally:
            _finish_inputs(startup,failures)
            if failures and work is not None:
                try:
                    trace = ''.join(''.join(traceback.format_exception(error)) for error in failures).encode()
                    work.create_file('source-error.log',trace,maximum=2*1024*1024)
                except BaseException as error:
                    failures.append(error)
            _raise_cleanup(failures)
    return result


def run_source(startup,bridge,reply):
    """Fixed bootstrap-to-input receive before any watcher or runtime actor."""
    if type(startup) is not MailboxSourceStartup or type(reply) is not GuestReplyWriter:
        raise store.Refused('actual source startup/reply required')
    prepare_bridge(startup.control,bridge)
    startup.announce_clock()
    data = _receive_preparation(startup, decode=parse_selected_preparation)
    receiver = SystemInputReceiver if type(data) is MailboxSystemSourceData else GuestInputReceiver
    deadline = min(startup.deadline, startup.startup_started+5)
    with receiver(bridge, deadline=deadline).receive() as capsule:
        return _run_received(startup,capsule,reply)


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        return 2
    startup = reply = bridge = None
    failures, status = [], 1
    try:
        require_fixed_stdio()
        require_bootstrap_bridge()
        reply = GuestReplyWriter.from_stdio()
        startup = MailboxSourceStartup.from_stdio()
        bridge = socket.socket(fileno=1)  # Borrow; original stdio lives until exit.
        status = 0 if run_source(startup,bridge,reply) in ('parent_closed','provider_completed') else 1
    except BaseException as error:
        failures.append(error)
    finally:
        if startup is not None:
            _finish_inputs(startup,failures)
        if reply is not None:
            try:
                reply.close()
            except BaseException as error:
                failures.append(error)
        if bridge is not None:
            try:
                bridge.detach()
            except BaseException as error:
                failures.append(error)
    # Stdio2 carries private framed response bytes. Never corrupt it with
    # unframed diagnostics or publish exception/material text on refusal.
    return status if not failures else 1


if __name__ == '__main__':
    raise SystemExit(main())
