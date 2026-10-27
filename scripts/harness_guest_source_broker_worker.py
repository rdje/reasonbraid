"""Fixed source broker; execution requires its original matching Node grant."""
from pathlib import Path
import socket
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_guest_broker_worker import run_execution
from harness_guest_reply_pipe import GuestReplyReader, report_private_error
from harness_guest_source_bridge import require_fixed_stdio


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        report_private_error('fixed isolated private source broker required')
        return 2
    bridge = control = reply = None
    try:
        require_fixed_stdio()
        # Wrap, never duplicate. stdout's existing FileIO remains physical owner.
        bridge = socket.socket(fileno=1)
        control = socket.socket(fileno=0)
        reply = GuestReplyReader.from_stdio()
        result = run_execution(control, source_bridge=bridge, reply_reader=reply)
        if result in ('parent_closed', 'guest_execution_observed'):
            return 0
        report_private_error('fixed source broker stopped before execution')
        return 1
    except BaseException:
        report_private_error('fixed private source broker refused')
        return 1
    finally:
        try:
            if control is not None:
                control.close()
        finally:
            try:
                if reply is not None: reply.close()
            finally:
                if bridge is not None:
                    bridge.detach()  # never double-close borrowed stdout


if __name__ == '__main__':
    raise SystemExit(main())
