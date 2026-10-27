"""Fixed source-bound producer; original input leases before threads or exec."""
from pathlib import Path
import socket
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import harness_fixture_worker as fixture
from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_source_bridge import prepare_bridge
import harness_private_store as store
from harness_provider_credentials import guard
from harness_source_fixture_offer import parse_offer
from harness_worker_control import MAX_FRAME_BYTES, prepare_channel


def run_worker(channel, bridge):
    """Own control, borrow fixed bridge, consume source leases before watchers.

    Anonymous shape authenticates no creator. The original fixed Node launcher,
    actual input matching and fresh Node Dispatch remain separate prerequisites.
    Caller closes the bridge physically and detaches a borrowed stdio wrapper.
    """
    capsule = receiver = None
    try:
        started = time.monotonic()
        prepare_bridge(channel, bridge)
        prepare_channel(channel)
        ready_cut = started+5
        size = int.from_bytes(fixture._read(channel, 4, ready_cut), 'big')
        if not 0 < size <= MAX_FRAME_BYTES:
            raise store.Refused('bounded source preparation required')
        offer = parse_offer(fixture._read(channel, size, ready_cut))
        deadline = started+offer.fixture.lifetime_ms/1000
        ready_cut = min(ready_cut, deadline)
        guard(ready_cut, None)
        receiver = GuestInputReceiver(bridge, deadline=ready_cut)
        capsule = receiver.receive_for_response()
        if capsule.scope_id != offer.call.scope_id or capsule.sequence != offer.call.sequence:
            raise store.Refused('original received source labels required')
        guard(ready_cut, None)
        return fixture._run_prepared_worker(channel, offer.fixture, started=started,
            input_capsule=capsule, call_offer=offer.call, response_source=receiver)
    finally:
        try:
            if capsule is not None:
                capsule.close()
        finally:
            try:
                if type(channel) is socket.socket:
                    channel.close()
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
        print('fixed isolated private source producer required', file=sys.stderr)
        return 2
    bridge = channel = None
    try:
        bridge = socket.socket(fileno=1)
        channel = socket.socket(fileno=0)
        result = run_worker(channel, bridge)
        if result in ('parent_closed', 'provider_completed'):
            return 0
        print('fixed source producer stopped before dispatch', file=sys.stderr)
        return 1
    except Exception:
        print('fixed private source producer refused', file=sys.stderr)
        return 1
    finally:
        try:
            if channel is not None:
                channel.close()
        finally:
            if bridge is not None:
                bridge.detach()


if __name__ == '__main__':
    raise SystemExit(main())
