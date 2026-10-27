"""Fixed source-bridge preparation only; no call, export, VM or provider grant."""
from pathlib import Path
import socket
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_guest_broker_worker import run_preparation


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        print('fixed isolated private source broker required', file=sys.stderr)
        return 2
    bridge = control = None
    try:
        # Wrap, never duplicate. stdout's existing FileIO remains physical owner.
        bridge = socket.socket(fileno=1)
        control = socket.socket(fileno=0)
        result = run_preparation(control, source_bridge=bridge)
        if result == 'parent_closed':
            return 0
        print('fixed source broker stopped before execution', file=sys.stderr)
        return 1
    except Exception:
        print('fixed private source broker refused', file=sys.stderr)
        return 1
    finally:
        try:
            if control is not None:
                control.close()
        finally:
            if bridge is not None:
                bridge.detach()  # never double-close the borrowed stdout slot


if __name__ == '__main__':
    raise SystemExit(main())
