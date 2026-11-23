"""Fixed isolated system producer; original source/control custody before I/O."""
from contextlib import ExitStack
import os
from pathlib import Path
import socket
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_control_reader import finish_flow, finish_before_exit
from harness_data_control import FixedDataControl
from harness_fixture_worker import _read
from harness_guest_reply_pipe import GuestReplyWriter
from harness_guest_source_bridge import prepare_bridge, require_fixed_stdio, require_bootstrap_bridge
import harness_private_store as store
from harness_provider_credentials import guard
from harness_source_fixture_worker import SOURCE_CLOCK_STARTED, _announce_clock
from harness_system_input_capsule import SystemInputReceiver
from harness_system_source_offer import SystemSourceOffer, parse_offer
from harness_system_source_response import prepare_response
from harness_system_worker_control import SystemWorkerControl
from harness_system_worker_session import SystemWorkerSession
from harness_worker_control import (MAX_FRAME_BYTES, prepare_channel, channel_started,
                                    is_control_channel, finish_channel)
from harness_worker_parent import ParentWatch


def _raise(errors, message):
    if len(errors) == 1:
        raise errors[0]
    if errors:
        raise BaseExceptionGroup(message, errors) from None


def _cause(errors):
    if len(errors) == 1:
        return errors[0]
    return BaseExceptionGroup('system flow failures', list(errors)) if errors else None


def _shutdown_original(bridge, identity):
    if identity is None or type(bridge) is not socket.socket:
        return
    try:
        held = os.fstat(bridge.fileno())
    except (OSError, ValueError):
        return
    if (held.st_dev, held.st_ino) != identity:
        return  # A reused descriptor is not this original bridge.
    errors = []
    for direction in (socket.SHUT_WR, socket.SHUT_RD):
        try:
            bridge.shutdown(direction)
        except OSError:
            pass
        except BaseException as error:
            errors.append(error)
    _raise(errors, 'original system bridge shutdown failures')


def _consume(channel, offer, receiver, capsule, *, started, reply_writer):
    """Own original Session/capsule cleanup, then publication, then reader join."""
    watcher = control = response = None
    failures = []
    outcome = None
    try:
        if (type(offer) is not SystemSourceOffer or type(receiver) is not SystemInputReceiver
                or receiver._adopted_capsule is not capsule):
            raise store.Refused('actual original system source composition required')
        deadline = started + offer.system.lifetime_ms/1000
        ready_cut = min(deadline, started+5)
        guard(ready_cut, None)
        with ExitStack() as sources:
            sources.enter_context(capsule)
            watcher = ParentWatch(channel, deadline=deadline)
            session = sources.enter_context(SystemWorkerSession(
                offer.system.profile, offer.system.work, deadline=deadline, cancel=watcher.cancel,
                input_capsule=capsule, call_offer=offer.call))
            control = SystemWorkerControl(channel, session, watcher, offer.system.call_id,
                                          ready_deadline=ready_cut)
            try:
                control.announce()
            except store.Refused:
                if watcher.cancel.is_set() and watcher.reason in ('parent_closed', 'unexpected_input'):
                    outcome = watcher.reason
                else:
                    raise
            if outcome is None:
                while time.monotonic() < deadline:
                    if watcher.cancel.is_set():
                        outcome = watcher.reason or 'cancelled'
                        break
                    if watcher.available.wait(min(.05, max(0, deadline-time.monotonic()))):
                        control.dispatch()
                        completion = control.completion()
                        response = prepare_response(receiver, control, pipe=reply_writer)
                        break
                else:
                    outcome = 'deadline'
        # Every protected Session/capsule context has exited before either
        # publication. The actual watcher remains held through both attempts.
        if outcome is None:
            for operation in (response.send,
                              lambda: completion.send(channel, deadline=min(deadline, time.monotonic()+5))):
                try:
                    operation()
                except BaseException as error:
                    failures.append(error)
            if not failures:
                outcome = 'provider_completed'
    except BaseException as error:
        failures.append(error)
    finally:
        if response is not None:
            try:
                response.close()
            except BaseException as error:
                failures.append(error)
        if control is not None:
            try:
                control.close()
            except BaseException as error:
                failures.append(error)
        try:
            finish_flow(watcher, channel, _cause(failures))
        except BaseException as error:
            # finish_flow preserves the original cause when adding a join error.
            failures = [error]
    _raise(failures, 'original system producer flow failures')
    return outcome


def run_worker(channel, bridge, *, reply_writer=None):
    """Own known control, borrow fixed bridge, adopt sources before threads.

    Anonymous roles/labels authenticate no Node. Only a later original fixed
    launcher/admission grants execution. Retain actual read cleanup before exit.
    """
    capsule = receiver = None
    identity = None
    delegated = False
    failures = []
    outcome = None
    try:
        if type(bridge) is socket.socket:
            held = os.fstat(bridge.fileno())
            identity = held.st_dev, held.st_ino
        if not is_control_channel(channel):
            raise store.Refused('actual original system control channel required')
        started = channel_started(channel)
        prepare_bridge(channel, bridge)
        prepare_channel(channel)
        if reply_writer is not None:
            if type(reply_writer) is not GuestReplyWriter:
                raise store.Refused('actual original system reply writer required')
            reply_writer.check()
        ready_cut = started+5
        _announce_clock(channel, ready_cut)
        size = int.from_bytes(_read(channel, 4, ready_cut), 'big')
        if not 0 < size <= MAX_FRAME_BYTES:
            raise store.Refused('bounded original system preparation required')
        offer = parse_offer(_read(channel, size, ready_cut))
        ready_cut = min(ready_cut, started+offer.system.lifetime_ms/1000)
        guard(ready_cut, None)
        receiver = SystemInputReceiver(bridge, deadline=ready_cut)
        capsule = receiver.receive() if reply_writer is not None else receiver.receive_for_response()
        if capsule.scope_id != offer.call.scope_id or capsule.sequence != offer.call.sequence:
            raise store.Refused('original received system source labels required')
        guard(ready_cut, None)
        delegated = True
        outcome = _consume(channel, offer, receiver, capsule, started=started, reply_writer=reply_writer)
    except BaseException as error:
        failures.append(error)
    finally:
        if capsule is not None:
            try:
                capsule.close()
            except BaseException as error:
                failures.append(error)
        if not delegated and is_control_channel(channel):
            try:
                finish_flow(None, channel, _cause(failures))
            except BaseException as error:
                failures = [error]
        try:
            _shutdown_original(bridge, identity)
        except BaseException as error:
            failures.append(error)
    _raise(failures, 'system source startup and cleanup failures')
    return outcome


def main():
    # stdout1 is a source bridge and stderr2 is response DATA. Neither is a
    # diagnostic stream. Exit status is coarse; no raw exception is printed.
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        return 2
    bridge = channel = reply = None
    entered = returned = False
    failures = []
    status = 1
    try:
        require_fixed_stdio()
        require_bootstrap_bridge()
        bridge = socket.socket(fileno=1)
        channel = FixedDataControl.from_stdio()
        if type(channel) is not FixedDataControl:
            raise store.Refused('actual original fixed system pipe control required')
        reply = GuestReplyWriter.from_stdio()
        entered = True
        result = run_worker(channel, bridge, reply_writer=reply)
        returned = True
        status = 0 if result in ('parent_closed', 'provider_completed') else 1
    except BaseException as error:
        failures.append(error)
        finish_before_exit(error)
    finally:
        if channel is not None and (not entered or returned):
            try:
                finish_channel(channel)
            except BaseException as error:
                failures.append(error)
        if reply is not None:
            try:
                reply.close()
            except BaseException as error:
                failures.append(error)
        if bridge is not None:
            try:
                bridge.detach()  # stdio1 retains physical close; no alias destructor.
            except BaseException as error:
                failures.append(error)
        for error in failures:
            finish_before_exit(error)
    return 1 if failures else status


if __name__ == '__main__':
    raise SystemExit(main())
