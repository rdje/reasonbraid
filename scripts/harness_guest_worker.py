"""Fixed private guest preparation/readiness; no VM or inference dispatch.

read_offer borrows the original anonymous channel and absolute cut; the fixed
run_preparation flow owns it through protected session cleanup. Parsing and
readiness labels authenticate no sender and grant no inference or renewed time.
"""
from dataclasses import dataclass
import json
import math
from pathlib import Path
import selectors
import socket
import sys
import time

# Isolated worker execution admits only this fixed source directory. Work and
# peer input cannot select a module path. Source holding is entrypoint-only.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_fixture_worker import _read
from harness_guest_session import GuestSession
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_runtime_profile import _preparation_guard, relative_path
from harness_worker_control import (IDENTIFIER, MAX_FRAME_BYTES, MAX_WAIT_SECONDS, prepare_channel,
                                    write_channel_fd, channel_started, finish_channel)
from harness_worker_parent import ParentWatch

FIELDS = frozenset({'protocol', 'kind', 'scope_id', 'runtime_profile', 'artifacts',
                    'port', 'lifetime_ms'})


@dataclass(frozen=True, slots=True, repr=False)
class GuestPrepareOffer:
    scope_id: str
    runtime_profile: str
    artifacts: str
    port: int
    lifetime_ms: int

    def __repr__(self):
        return '<GuestPrepareOffer private configuration labels>'


def parse_offer(data):
    """Decode only fixed bounded labels matching HostGuestConfig's data rules."""
    try:
        if type(data) is not bytes or not 0 < len(data) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded guest prepare offer required')
        value = strict_json(data)
        if (type(value) is not dict or set(value) != FIELDS
                or type(value['protocol']) is not int or value['protocol'] != 1
                or type(value['kind']) is not str or value['kind'] != 'prepare_guest'
                or type(value['scope_id']) is not str
                or not IDENTIFIER.fullmatch(value['scope_id'])
                or any(type(value[name]) is not str for name in ('runtime_profile', 'artifacts'))
                or type(value['port']) is not int or not 1 <= value['port'] <= 65535
                or type(value['lifetime_ms']) is not int or not 1 <= value['lifetime_ms'] <= 30000):
            raise store.Refused('fixed guest preparation data required')
        relative_path(value['runtime_profile'])
        relative_path(value['artifacts'])
        if value['runtime_profile'] == value['artifacts']:
            raise store.Refused('distinct guest preparation paths required')
        return GuestPrepareOffer(*(value[name] for name in
                                   ('scope_id', 'runtime_profile', 'artifacts', 'port', 'lifetime_ms')))
    except (store.Refused, ValueError, TypeError):
        raise store.Refused('private guest prepare offer refused') from None


def read_offer(channel, *, deadline):
    """Borrow one channel, read one bounded frame, retain the original cut.

    The caller closes the channel on every refusal and gives any subsequent
    bytes to its sole lifecycle reader. This function never owns a process or
    treats the offered lifetime as a renewed admission or spending allowance.
    """
    try:
        if (type(deadline) not in (int, float) or not math.isfinite(deadline)
                or not 0 < deadline - time.monotonic() <= MAX_WAIT_SECONDS):
            raise store.Refused('finite private guest prepare deadline required')
        prepare_channel(channel)
        size = int.from_bytes(_read(channel, 4, deadline), 'big')
        if not 0 < size <= MAX_FRAME_BYTES:
            raise store.Refused('bounded private guest prepare extent required')
        offer = parse_offer(_read(channel, size, deadline))
        if time.monotonic() >= deadline:
            raise store.Refused('private guest prepare deadline')
        return offer
    except (store.Refused, OSError, TypeError, ValueError, OverflowError):
        raise store.Refused('private guest prepare channel refused') from None


def _prepared_current(session, watcher, deadline):
    _preparation_guard(deadline, watcher.cancel.is_set)
    session.check()
    _preparation_guard(deadline, watcher.cancel.is_set)


def _announce(channel, offer, session, watcher, deadline):
    # One call from the original preparation flow. Labels are readiness data,
    # never source authentication, a work grant, usage or task completion.
    data = json.dumps({'protocol': 1, 'kind': 'guest_ready', 'scope_id': offer.scope_id},
                      separators=(',', ':'), allow_nan=False).encode('ascii')
    if not 0 < len(data) <= MAX_FRAME_BYTES:
        raise store.Refused('bounded private guest readiness required')
    data = len(data).to_bytes(4, 'big') + data
    with selectors.DefaultSelector() as selector:
        selector.register(write_channel_fd(channel), selectors.EVENT_WRITE)
        while data:
            _prepared_current(session, watcher, deadline)
            remaining = deadline - time.monotonic()
            if not selector.select(min(max(remaining, 0), 0.05)):
                continue
            _prepared_current(session, watcher, deadline)
            try:
                count = channel.send(data)
            except BlockingIOError:
                continue
            if count <= 0:
                raise store.Refused('private guest readiness closed')
            data = data[count:]
    _prepared_current(session, watcher, deadline)


def run_preparation(channel):
    """Own channel/session through readiness, parent cancellation and cleanup.

    The private worker lifetime starts before the first prepare read. No grant
    is accepted in this preparation-only phase: the sole parent reader stays
    unarmed and any further input cancels. No VM/broker/provider starts here.
    """
    watcher = None
    try:
        started = channel_started(channel)
        offer = read_offer(channel, deadline=started+MAX_WAIT_SECONDS)
        deadline = started + offer.lifetime_ms/1000
        _preparation_guard(deadline, None)
        watcher = ParentWatch(channel, deadline=deadline)
        with GuestSession(offer.runtime_profile, offer.artifacts,
                          deadline=deadline, cancel=watcher.cancel.is_set) as session:
            try:
                _announce(channel, offer, session, watcher,
                          min(deadline, started+MAX_WAIT_SECONDS))
            except store.Refused:
                if watcher.cancel.is_set():
                    return watcher.reason
                raise
            while time.monotonic() < deadline:
                if watcher.cancel.wait(min(0.05, max(0, deadline-time.monotonic()))):
                    return watcher.reason
                session.check()
            return 'deadline'
    finally:
        # An uncertain reader join retains its borrowed read end. The fixed
        # process remains the owner; never close/reuse that FD underneath it.
        cause = sys.exception()
        try:
            if watcher is not None:
                watcher.close()
            finish_channel(channel)
        except BaseException as cleanup:
            if cause is not None:
                raise BaseExceptionGroup('guest preparation and cleanup failed', [cause, cleanup]) from None
            raise


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        print('fixed isolated private guest worker required', file=sys.stderr)
        return 2
    try:
        result = run_preparation(socket.socket(fileno=0))
        if result == 'parent_closed':
            return 0  # consumed preparation lifecycle only, no usage/task receipt
        print('fixed guest preparation stopped before execution', file=sys.stderr)
        return 1
    except Exception:
        print('fixed private guest preparation refused', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
