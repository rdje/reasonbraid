"""Fixed action-qualified serial entrypoint; accepts no selector arguments.

Original protected image hashing precedes readiness and any VM grant. Existing
serial custody, clocks, source admission and actual cleanup remain mandatory.
"""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_serial_broker_worker import main

if __name__ == '__main__':
    raise SystemExit(main(require_serial_actions=True))
