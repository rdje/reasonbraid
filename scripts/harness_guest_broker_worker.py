"""Original protocol2 preparation/readiness library; no VM/provider grant or CLI."""
import json
import math
import selectors
import socket
import time

from harness_fixture_worker import _read
from harness_guest_broker import parse_offer
from harness_guest_broker_inputs import GuestBrokerInputs
import harness_private_store as store
from harness_runtime_profile import _preparation_guard
from harness_worker_control import MAX_FRAME_BYTES, MAX_WAIT_SECONDS, prepare_channel
from harness_guest_notice_parent import GuestNoticeParent as ParentWatch


def read_offer(channel, *, deadline):
    """Borrow one original anonymous channel and finite cut; consume one frame.

    Return bounded payload plus parsed labels. Neither authenticates a worker or
    Node. The owning flow closes on refusal and assigns its sole later reader.
    """
    try:
        if (type(deadline) not in (int, float) or not math.isfinite(deadline)
                or not 0 < deadline-time.monotonic() <= MAX_WAIT_SECONDS):
            raise store.Refused('finite original broker prepare cut required')
        prepare_channel(channel)
        size = int.from_bytes(_read(channel, 4, deadline), 'big')
        if not 0 < size <= MAX_FRAME_BYTES:
            raise store.Refused('bounded broker prepare extent required')
        payload = _read(channel, size, deadline)
        offer = parse_offer(payload)
        if time.monotonic() >= deadline:
            raise store.Refused('broker prepare deadline')
        return payload, offer
    except (store.Refused, OSError, TypeError, ValueError, OverflowError):
        raise store.Refused('private broker prepare channel refused') from None


def _announce(channel, prepared, deadline):
    payload = json.dumps({'protocol': 2, 'kind': 'guest_broker_ready',
                          'scope_id': prepared.offer.guest.scope_id},
                         separators=(',', ':'), allow_nan=False).encode('ascii')
    if not 0 < len(payload) <= MAX_FRAME_BYTES:
        raise store.Refused('bounded broker readiness required')
    data = len(payload).to_bytes(4, 'big')+payload
    with selectors.DefaultSelector() as selector:
        selector.register(channel, selectors.EVENT_WRITE)
        while data:
            prepared.check_preparation()
            remaining = deadline-time.monotonic()
            if remaining <= 0:
                raise store.Refused('broker readiness deadline')
            if not selector.select(min(remaining, 0.05)):
                continue
            prepared.check_preparation()
            if time.monotonic() >= deadline:
                raise store.Refused('broker readiness deadline')
            try:
                count = channel.send(data)
            except BlockingIOError:
                continue
            if count <= 0:
                raise store.Refused('broker readiness channel closed')
            data = data[count:]
    prepared.check_preparation()
    if time.monotonic() >= deadline:
        raise store.Refused('broker readiness deadline')


def run_preparation(channel):
    """Own original inputs, sole unarmed parent watcher and channel through exit.

    The absolute lifetime starts before the first read. EOF/expiry/extra input
    cancels; no grant is accepted, no call/VM/provider runs. The current fixed
    protocol1 CLI does not select this library; explicit Node startup is later.
    """
    watcher = None
    try:
        started = time.monotonic()
        payload, offer = read_offer(channel, deadline=started+MAX_WAIT_SECONDS)
        deadline = started+offer.guest.lifetime_ms/1000
        _preparation_guard(deadline, None)
        watcher = ParentWatch(channel, deadline=deadline)
        with GuestBrokerInputs(payload, deadline=deadline, cancel=watcher.cancel.is_set,
                               control_channel=channel) as prepared:
            try:
                _announce(channel, prepared, min(deadline, started+MAX_WAIT_SECONDS))
            except store.Refused:
                if watcher.cancel.is_set():
                    return watcher.reason
                raise
            while time.monotonic() < deadline:
                if watcher.cancel.wait(min(0.05, max(0, deadline-time.monotonic()))):
                    return watcher.reason
                prepared.check()
            return 'deadline'
    finally:
        try:
            if watcher is not None:
                watcher.close()
        finally:
            if type(channel) is socket.socket:
                channel.close()
