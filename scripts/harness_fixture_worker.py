"""Fixed private preparation bootstrap. No dispatch/grant command exists here."""
from dataclasses import dataclass
import math
from pathlib import Path
import selectors
import socket
import sys
import threading
import time

# Isolated execution omits ambient import paths. Only our fixed source directory
# is added; private work/peer data never selects modules or programs.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_runtime_profile import relative_path
from harness_worker_control import FixtureWorkerControl, IDENTIFIER, MAX_FRAME_BYTES, prepare_channel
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
    data = bytearray()
    with selectors.DefaultSelector() as selector:
        selector.register(channel, selectors.EVENT_READ)
        while len(data) < count:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise store.Refused('private prepare deadline')
            if not selector.select(min(remaining, 0.05)):
                continue
            try:
                chunk = channel.recv(count - len(data))
            except BlockingIOError:
                continue
            if not chunk:
                raise store.Refused('private prepare channel closed')
            data.extend(chunk)
    if time.monotonic() >= deadline:
        raise store.Refused('private prepare deadline')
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


class ParentWatch:
    """One owned reader until fixed grant parsing is implemented separately.

    EOF, errors or any extra byte cancel preparation. No byte authorizes work.
    Caller joins the watcher after protected session cleanup, before returning.
    """
    def __init__(self, channel):
        self.channel = channel
        self.cancel = threading.Event()
        self._stop = threading.Event()
        self.reason = None
        self._thread = threading.Thread(target=self._watch, name='reasonbraid-fixture-parent')
        self._thread.start()

    def _watch(self):
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(self.channel, selectors.EVENT_READ)
                while not self._stop.is_set():
                    if not selector.select(0.05):
                        continue
                    try:
                        data = self.channel.recv(1)
                    except BlockingIOError:
                        continue
                    self.reason = 'unexpected_input' if data else 'parent_closed'
                    self.cancel.set()
                    return
        except BaseException:
            self.reason = 'parent_channel_error'
            self.cancel.set()

    def close(self):
        self._stop.set()
        self._thread.join()


def run_worker(channel):
    """Prepare/announce once, then wait for parent loss or bounded lifetime.

    Return labels describe preparation lifecycle only, never agent completion,
    provider consumption, known unused accounting, authorization or refunds.
    The caller transfers this channel. All paths close it and join the watcher.
    """
    watcher = control = None
    try:
        offer = read_offer(channel, deadline=time.monotonic()+5)
        started = time.monotonic()
        deadline = started + offer.lifetime_ms/1000
        ready_deadline = min(deadline, started+5)
        watcher = ParentWatch(channel)
        with FixtureWorkerSession(offer.profile, offer.work, offer.port,
                                  deadline=deadline, cancel=watcher.cancel) as session:
            control = FixtureWorkerControl(channel, session.call, offer.scope_id, offer.call_id,
                                           deadline=ready_deadline)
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
                if watcher.cancel.wait(min(0.05, max(0, deadline-time.monotonic()))):
                    return watcher.reason
            return 'deadline'
    finally:
        try:
            if control is not None:
                control.close()
        finally:
            try:
                if watcher is not None:
                    watcher.close()
            finally:
                if type(channel) is socket.socket:
                    channel.close()


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        print('fixed isolated private worker required', file=sys.stderr)
        return 2
    try:
        result = run_worker(socket.socket(fileno=0))
        if result == 'parent_closed':
            return 0  # cleanup of preparation, no dispatched work/completion receipt
        print('fixed fixture preparation stopped before dispatch', file=sys.stderr)
        return 1
    except Exception:
        print('fixed private fixture preparation refused', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
