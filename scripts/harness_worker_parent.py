"""Sole bounded parent reader through fixed fixture dispatch and cleanup."""
import math
import selectors
import threading
import time

import harness_private_store as store
from harness_worker_control import MAX_FRAME_BYTES


class ParentWatch:
    """Receive at most one framed request; EOF/extra input cancels the lease.

    Frame bytes are data. The main worker validates exact protected preparation
    before invoking anything. Keep this owner joined after session cleanup.
    """
    def __init__(self, channel, *, deadline=None):
        self.channel = channel
        self.deadline = time.monotonic()+30 if deadline is None else deadline
        self.cancel = threading.Event()
        self.available = threading.Event()
        self._armed = threading.Event()
        self._stop = threading.Event()
        self._grant_deadline = None
        self.frame = None
        self.reason = None
        self._thread = threading.Thread(target=self._watch, name='reasonbraid-fixture-parent')
        self._thread.start()

    def arm(self, *, deadline):
        if (self._armed.is_set() or self.cancel.is_set()
                or type(deadline) not in (int, float) or not math.isfinite(deadline)
                or not 0 < deadline-time.monotonic() <= 5 or deadline > self.deadline):
            raise store.Refused('one finite original dispatch wait required')
        self._grant_deadline = deadline
        self._armed.set()

    def _cancel(self, reason):
        self.reason = reason
        self.cancel.set()

    def _watch(self):
        buffer = bytearray()
        size = None
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(self.channel, selectors.EVENT_READ)
                while not self._stop.is_set():
                    now = time.monotonic()
                    if now >= self.deadline:
                        self._cancel('deadline'); return
                    if (self._armed.is_set() and self.frame is None
                            and now >= self._grant_deadline):
                        self._cancel('grant_deadline'); return
                    if not selector.select(0.05):
                        continue
                    try:
                        data = self.channel.recv(MAX_FRAME_BYTES+5-len(buffer))
                    except BlockingIOError:
                        continue
                    if not data:
                        self._cancel('parent_closed'); return
                    if not self._armed.is_set() or self.frame is not None:
                        self._cancel('unexpected_input'); return
                    buffer.extend(data)
                    if size is None and len(buffer) >= 4:
                        size = int.from_bytes(buffer[:4], 'big')
                        if not 0 < size <= MAX_FRAME_BYTES:
                            self._cancel('unexpected_input'); return
                    if size is not None and len(buffer) >= size+4:
                        if len(buffer) != size+4:
                            self._cancel('unexpected_input'); return
                        self.frame = bytes(buffer[4:])
                        buffer.clear()
                        self.available.set()
        except BaseException:
            self._cancel('parent_channel_error')

    def close(self):
        self._stop.set()
        self._thread.join()
