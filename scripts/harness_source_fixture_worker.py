"""Fixed source-bound producer; original input leases before threads or exec."""
from pathlib import Path
import selectors
import socket
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import harness_fixture_worker as fixture
from harness_data_control import FixedDataControl
from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_source_bridge import prepare_bridge, require_fixed_stdio, require_bootstrap_bridge
import harness_private_store as store
from harness_provider_credentials import guard
from harness_source_fixture_offer import parse_offer
from harness_worker_control import (MAX_FRAME_BYTES, prepare_channel, write_channel_fd,
                                    channel_started, finish_channel)
from harness_guest_reply_pipe import GuestReplyWriter, report_private_error

SOURCE_CLOCK_STARTED = b'RB-SOURCE-CLOCK-1\n'


def _announce_clock(channel, deadline):
    """Bounded preface after local origin; data only, never ready or a grant."""
    remaining = memoryview(SOURCE_CLOCK_STARTED)
    with selectors.DefaultSelector() as selector:
        selector.register(write_channel_fd(channel), selectors.EVENT_WRITE)
        while remaining:
            guard(deadline, None)
            if not selector.select(min(0.05, max(0, deadline-time.monotonic()))):
                continue
            guard(deadline, None)
            try:
                count = channel.send(remaining)
            except BlockingIOError:
                continue
            if count <= 0:
                raise store.Refused('source clock preface closed')
            remaining = remaining[count:]
    guard(deadline, None)


def run_worker(channel, bridge, *, reply_writer=None):
    """Own control, borrow fixed bridge, consume source leases before watchers.

    Anonymous shape authenticates no creator. The original fixed Node launcher,
    actual input matching and fresh Node Dispatch remain separate prerequisites.
    Caller closes the bridge physically and detaches a borrowed stdio wrapper.
    """
    capsule = receiver = None
    delegated = False
    try:
        started = channel_started(channel)
        prepare_bridge(channel, bridge)
        prepare_channel(channel)
        if reply_writer is not None:
            if type(reply_writer) is not GuestReplyWriter:
                raise store.Refused('original typed source reply writer required')
            reply_writer.check()
        ready_cut = started+5
        # Node must consume this preface before calculating remaining lifetime.
        # Its later remaining duration is anchored to our earlier original
        # start. No timestamp, remote epoch or fresh grant lifetime is accepted.
        _announce_clock(channel, ready_cut)
        size = int.from_bytes(fixture._read(channel, 4, ready_cut), 'big')
        if not 0 < size <= MAX_FRAME_BYTES:
            raise store.Refused('bounded source preparation required')
        offer = parse_offer(fixture._read(channel, size, ready_cut))
        deadline = started+offer.fixture.lifetime_ms/1000
        ready_cut = min(ready_cut, deadline)
        guard(ready_cut, None)
        receiver = GuestInputReceiver(bridge, deadline=ready_cut)
        capsule = receiver.receive() if reply_writer is not None else receiver.receive_for_response()
        if capsule.scope_id != offer.call.scope_id or capsule.sequence != offer.call.sequence:
            raise store.Refused('original received source labels required')
        guard(ready_cut, None)
        delegated = True
        return fixture._run_prepared_worker(channel, offer.fixture, started=started,
            input_capsule=capsule, call_offer=offer.call, response_source=receiver,
            reply_writer=reply_writer)
    finally:
        try:
            if capsule is not None:
                capsule.close()
        finally:
            try:
                if not delegated:
                    finish_channel(channel)
            finally:
                if type(bridge) is socket.socket:
                    if receiver is not None:
                        receiver._shutdown()
                    else:
                        for direction in (socket.SHUT_WR,socket.SHUT_RD):
                            try:
                                bridge.shutdown(direction)
                            except OSError:
                                pass


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        report_private_error('fixed isolated private source producer required')
        return 2
    bridge = channel = reply = None
    entered = returned = False
    try:
        require_fixed_stdio()
        require_bootstrap_bridge()
        bridge = socket.socket(fileno=1)
        channel = FixedDataControl.from_stdio()
        if type(channel) is not FixedDataControl:
            raise store.Refused('original typed source control required')
        reply = GuestReplyWriter.from_stdio()
        entered = True
        result = run_worker(channel, bridge, reply_writer=reply)
        returned = True
        if result in ('parent_closed', 'provider_completed'):
            return 0
        report_private_error('fixed source producer stopped before dispatch')
        return 1
    except Exception:
        report_private_error('fixed private source producer refused')
        return 1
    finally:
        try:
            if channel is not None and (not entered or returned):
                finish_channel(channel)
        finally:
            try:
                if reply is not None: reply.close()
            finally:
                if bridge is not None: bridge.detach()


if __name__ == '__main__':
    raise SystemExit(main())
