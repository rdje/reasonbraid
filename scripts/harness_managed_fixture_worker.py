"""Fixed managed fixture entry; original pipe startup, no selectors."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_fixture_worker import run_worker
from harness_managed_control import fixture_control


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        print('fixed isolated managed fixture required', file=sys.stderr)
        return 2
    try:
        # The factory owns startup failure; the original flow owns its channel
        # on entry through input cleanup and confirmed sole-reader join. An
        # uncertain unwind must retain any read end that may still be borrowed.
        result = run_worker(fixture_control())
        if result in ('parent_closed', 'provider_completed'):
            return 0  # Lifecycle only; no usage, task outcome or refund receipt.
        print('fixed managed fixture stopped', file=sys.stderr)
        return 1
    except BaseException:
        print('fixed managed fixture refused', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
