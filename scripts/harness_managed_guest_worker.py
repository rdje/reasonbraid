"""Fixed managed guest preparation entry; original pipe startup, no selectors."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_guest_worker import run_preparation
from harness_managed_control import guest_control


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        print('fixed isolated managed guest preparation required', file=sys.stderr)
        return 2
    try:
        # The factory owns startup failure; the original flow owns its channel
        # on entry through input cleanup and confirmed sole-reader join. An
        # uncertain unwind must retain any read end that may still be borrowed.
        result = run_preparation(guest_control())
        if result in ('parent_closed',):
            return 0  # Lifecycle only; no usage, task outcome or refund receipt.
        print('fixed managed guest preparation stopped', file=sys.stderr)
        return 1
    except BaseException:
        print('fixed managed guest preparation refused', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
