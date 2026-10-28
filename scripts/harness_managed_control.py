"""Fixed managed startup: original pipes and a causal preface before any read.

No caller FD, clock value, role, command or socket fallback is accepted. The
prefaces are bounded data; only the original Node owner can calculate its
remaining allowance after observing one. They grant no work or renewed time.
"""
import selectors
import time

from harness_data_control import FixedDataControl
from harness_guest_source_bridge import require_fixed_stdio
import harness_private_store as store
from harness_provider_credentials import guard
from harness_worker_control import MAX_WAIT_SECONDS, write_channel_fd, finish_channel


def _open(preface):
    require_fixed_stdio()  # Quiescent original stdio, before factory/watchers/exec.
    control = FixedDataControl.from_stdio()
    try:
        if type(control) is not FixedDataControl:
            raise store.Refused('original typed managed control required')
        deadline = control.startup_started+MAX_WAIT_SECONDS
        remaining = memoryview(preface)
        with selectors.DefaultSelector() as selector:
            selector.register(write_channel_fd(control), selectors.EVENT_WRITE)
            while remaining:
                guard(deadline, None)
                if not selector.select(min(0.05, max(0, deadline-time.monotonic()))):
                    continue
                guard(deadline, None)
                try:
                    count = control.send(remaining)
                except (BlockingIOError, InterruptedError):
                    continue
                if count <= 0:
                    raise store.Refused('managed clock preface closed')
                remaining = remaining[count:]
        guard(deadline, None)
        return control  # The fixed preparation flow owns cleanup from here.
    except BaseException as cause:
        try:
            finish_channel(control)  # No reader has been created yet.
        except BaseException as cleanup:
            raise BaseExceptionGroup('managed startup and cleanup failed', [cause, cleanup])
        raise


def fixture_control():
    """Attempt the sole fixed fixture startup; no supplied descriptor or cut."""
    return _open(b'RB-SOURCE-CLOCK-1\n')


def guest_control():
    """Attempt the sole fixed guest/preparation startup, never a work grant."""
    return _open(b'RB-GUEST-CLOCK-1\n')
