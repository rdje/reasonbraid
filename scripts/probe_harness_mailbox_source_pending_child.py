#!/usr/bin/env python3
"""Fixed isolated cleanup-fault diagnostic child, never a source wire selector."""
import os
from pathlib import Path
import signal
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from probe_harness_mailbox_source_child import run_pending


if __name__ == '__main__':
    if len(sys.argv) != 1:
        raise SystemExit('fixed source pending-cleanup diagnostic accepts no selectors')
    os.umask(0o077)
    signal.pthread_sigmask(signal.SIG_SETMASK, set())
    raise SystemExit(0 if run_pending() else 1)
