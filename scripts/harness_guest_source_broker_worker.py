"""Fixed source broker; execution requires its original matching Node grant."""
from pathlib import Path
import selectors
import socket
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_guest_broker_worker import run_execution
from harness_guest_reply_pipe import GuestReplyReader, report_private_error
from harness_guest_source_bridge import require_fixed_stdio, require_bootstrap_bridge
from harness_data_control import FixedDataControl
from harness_worker_control import finish_channel, write_channel_fd, MAX_WAIT_SECONDS
from harness_provider_credentials import guard
import harness_private_store as store

GUEST_CLOCK_STARTED = b'RB-GUEST-CLOCK-1\n'


def _announce_clock(control):
    """Original local start precedes Node's remaining-time calculation.

    Fixed data only: no timestamp, caller deadline or execution permission.
    """
    if type(control) is not FixedDataControl:
        raise store.Refused('original typed guest clock control required')
    deadline = control.startup_started+MAX_WAIT_SECONDS
    remaining = memoryview(GUEST_CLOCK_STARTED)
    with selectors.DefaultSelector() as selector:
        selector.register(write_channel_fd(control), selectors.EVENT_WRITE)
        while remaining:
            guard(deadline, None)
            if not selector.select(0.05):
                continue
            guard(deadline, None)
            try:
                count = control.send(remaining)
            except (BlockingIOError, InterruptedError):
                continue
            if count <= 0:
                raise store.Refused('guest clock preface closed')
            remaining = remaining[count:]
    guard(deadline, None)


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        report_private_error('fixed isolated private source broker required')
        return 2
    bridge = control = reply = None
    entered = returned = False
    try:
        require_fixed_stdio()
        require_bootstrap_bridge()
        # Wrap, never duplicate. stdout's existing FileIO remains physical owner.
        bridge = socket.socket(fileno=1)
        control = FixedDataControl.from_stdio()
        if type(control) is not FixedDataControl:
            raise store.Refused('original typed source control required')
        reply = GuestReplyReader.from_stdio()
        _announce_clock(control)
        entered = True
        result = run_execution(control, source_bridge=bridge, reply_reader=reply)
        returned = True
        if result in ('parent_closed', 'guest_execution_observed'):
            return 0
        report_private_error('fixed source broker stopped before execution')
        return 1
    except BaseException:
        report_private_error('fixed private source broker refused')
        return 1
    finally:
        try:
            # A normal return includes the flow's joined reader cleanup. An
            # uncertain unwind must not close a possibly borrowed read end.
            if control is not None and (not entered or returned):
                finish_channel(control)
        finally:
            try:
                if reply is not None: reply.close()
            finally:
                if bridge is not None:
                    bridge.detach()  # never double-close borrowed stdout


if __name__ == '__main__':
    raise SystemExit(main())
