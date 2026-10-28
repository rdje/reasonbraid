"""Fixed private preparation and one protected dispatch; no guest selectors."""
from contextlib import ExitStack
from dataclasses import dataclass
import math
from pathlib import Path
import selectors
import socket
import sys
import time

# Isolated execution omits ambient import paths. Only our fixed source directory
# is added; private work/peer data never selects modules or programs.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_runtime_profile import relative_path
from harness_worker_control import (FixtureWorkerControl, IDENTIFIER, MAX_FRAME_BYTES,
                                    prepare_channel, validate_dispatch, channel_started)
from harness_worker_parent import ParentWatch
from harness_control_reader import ControlReader, ReaderCleanupPending, finish_flow, finish_before_exit
from harness_worker_completion import WorkerCompletion
from harness_worker_session import FixtureWorkerSession

FIELDS = {'protocol', 'kind', 'scope_id', 'call_id', 'profile', 'work', 'port', 'lifetime_ms'}


@dataclass(frozen=True, repr=False)
class PrepareOffer:
    scope_id: str
    call_id: str
    profile: str
    work: str
    port: int
    lifetime_ms: int

    def __repr__(self):
        return '<PrepareOffer private configuration labels>'


def parse_offer(data):
    try:
        if type(data) is not bytes or not 0 < len(data) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded prepare offer required')
        value = strict_json(data)
        if (type(value) is not dict or set(value) != FIELDS
                or type(value['protocol']) is not int or value['protocol'] != 1
                or value['kind'] != 'prepare'
                or any(type(value[name]) is not str or not IDENTIFIER.fullmatch(value[name])
                       for name in ('scope_id', 'call_id'))
                or any(type(value[name]) is not str for name in ('profile', 'work'))
                or type(value['port']) is not int or not 1 <= value['port'] <= 65535
                or type(value['lifetime_ms']) is not int or not 1 <= value['lifetime_ms'] <= 30000):
            raise store.Refused('fixed preparation configuration required')
        relative_path(value['profile']); relative_path(value['work'])
        return PrepareOffer(*(value[name] for name in
                              ('scope_id', 'call_id', 'profile', 'work', 'port', 'lifetime_ms')))
    except (store.Refused, ValueError, TypeError):
        raise store.Refused('private fixture prepare offer refused') from None


def _read(channel, count, deadline):
    reader = ControlReader(channel)
    try:
        data = bytearray()
        with selectors.DefaultSelector() as selector:
            selector.register(reader.fileno(), selectors.EVENT_READ)
            while len(data) < count:
                remaining = deadline-time.monotonic()
                if remaining <= 0:
                    raise store.Refused('private prepare deadline')
                if not selector.select(min(remaining, .05)):
                    continue
                try:
                    chunk = reader.receive(count-len(data), count-len(data), deadline=deadline)
                except BlockingIOError:
                    continue
                if not chunk:
                    raise store.Refused('private prepare channel closed')
                data.extend(chunk)
        if time.monotonic() >= deadline:
            raise store.Refused('private prepare deadline')
    except BaseException as initial:
        reader.remember(initial)
        try:
            reader.close()
        except ReaderCleanupPending:
            raise reader.pending from initial
        raise
    reader.close()
    return bytes(data)


def read_offer(channel, *, deadline):
    prepare_channel(channel)
    if (type(deadline) not in (int, float) or not math.isfinite(deadline)
            or not 0 < deadline - time.monotonic() <= 5):
        raise store.Refused('finite private prepare deadline required')
    size = int.from_bytes(_read(channel, 4, deadline), 'big')
    if not 0 < size <= MAX_FRAME_BYTES:
        raise store.Refused('bounded private prepare extent required')
    return parse_offer(_read(channel, size, deadline))


def run_worker(channel):
    """Existing fixed fixture flow; transfer channel and join its sole reader."""
    delegated = False
    try:
        started = channel_started(channel)
        offer = read_offer(channel, deadline=started+5)
        delegated = True
        return _run_prepared_worker(channel, offer, started=started)
    finally:
        if not delegated:
            finish_flow(None, channel, sys.exception())


def _run_prepared_worker(channel, offer, *, started, input_capsule=None, call_offer=None,
                         response_source=None, reply_writer=None):
    """One original session/dispatch/completion loop; exact source leases optional.

    Source bootstrap receives rights before calling this helper. Keep source
    leases outer to protected Session cleanup, and keep the parent reader alive
    through both cleanup and completion publication. No caller callback is used.
    """
    watcher = control = completion = response = None
    try:
        if response_source is not None:
            from harness_guest_input_capsule import GuestInputReceiver
            if (type(response_source) is not GuestInputReceiver or input_capsule is None
                    or response_source._adopted_capsule is not input_capsule):
                raise store.Refused('original response-capable source receiver required')
        if reply_writer is not None:
            from harness_guest_reply_pipe import GuestReplyWriter
            if type(reply_writer) is not GuestReplyWriter or response_source is None:
                raise store.Refused('original typed source reply writer required')
            reply_writer.check()
        deadline = started + offer.lifetime_ms/1000
        ready_deadline = min(deadline, started+5)
        with ExitStack() as inputs:
            if input_capsule is not None:
                inputs.enter_context(input_capsule)
            watcher = ParentWatch(channel, deadline=deadline)
            session = inputs.enter_context(FixtureWorkerSession(
                offer.profile, offer.work, offer.port, deadline=deadline,
                cancel=watcher.cancel, input_capsule=input_capsule, call_offer=call_offer))
            control = FixtureWorkerControl(channel, session.call, offer.scope_id, offer.call_id,
                                           deadline=ready_deadline)
            # Arm before bytes are announced: an immediate valid Node reply
            # cannot race an unarmed reader. Invocation still waits for announce.
            watcher.arm(deadline=min(deadline, time.monotonic()+5))
            try:
                control.announce()
            except store.Refused:
                # Parent loss/extra bytes can race the sender's final protected
                # check after bytes were written. Preserve cancellation without
                # re-announcing or qualifying readiness, work or accounting.
                if watcher.cancel.is_set() and watcher.reason in ('parent_closed', 'unexpected_input'):
                    return watcher.reason
                raise
            while time.monotonic() < deadline:
                if watcher.cancel.is_set():
                    return watcher.reason
                if watcher.available.wait(min(0.05, max(0, deadline-time.monotonic()))):
                    session.check()
                    original = session.call
                    validate_dispatch(watcher.frame, original, offer.scope_id, offer.call_id)
                    session.check()
                    # Exact protected instance consumes itself before real I/O.
                    # Response/key/body never enters stdout or lifecycle labels.
                    result = original.dispatch_completed()
                    session.check()
                    completion = WorkerCompletion(result, session.request, offer.scope_id, offer.call_id,
                                                  lifetime=deadline, cancel=watcher.cancel)
                    if response_source is not None:
                        response = response_source.prepare_response(session,result,pipe=reply_writer)
                    break
            else:
                return 'deadline'
        # Publish only after session inputs and any source leases have closed.
        # The sole parent watcher stays alive through cleanup and this write.
        failures = []
        if response is not None:
            try:
                response.send()
            except BaseException as error:
                failures.append(error)
        # A separate original Node channel may still collect admitted counts
        # after response delivery fails. Never overwrite that original cause.
        try:
            completion.send(channel, deadline=min(deadline, time.monotonic()+5))
        except BaseException as error:
            failures.append(error)
        if len(failures) == 1:
            raise failures[0]
        if failures:
            raise BaseExceptionGroup('source response and completion publication failed',failures)
        return 'provider_completed'
    finally:
        # This flow owns the channel. End its sole original reader before
        # draining typed read custody; an unconfirmed join cannot close it.
        finish_flow(watcher, channel, sys.exception())


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        print('fixed isolated private worker required', file=sys.stderr)
        return 2
    try:
        result = run_worker(socket.socket(fileno=0))
        if result in ('parent_closed', 'provider_completed'):
            return 0  # lifecycle only, no Node usage/unused/refund/completion receipt
        print('fixed fixture preparation stopped before dispatch', file=sys.stderr)
        return 1
    except Exception as error:
        finish_before_exit(error)
        print('fixed private fixture preparation refused', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
