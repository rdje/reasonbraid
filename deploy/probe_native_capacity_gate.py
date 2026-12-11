"""Hold a native harness fixture at its verified idle point for capacity sampling."""

import json
import os
from pathlib import Path
from time import monotonic, sleep


ROOT = Path(__file__).resolve().parents[1]
GATE_ENV = "REASONBRAID_NATIVE_CAPACITY_GATE"


def pause_at_idle(harness, session, worker):
    configured = os.environ.get(GATE_ENV)
    if configured is None:
        return
    relative = Path(configured)
    gate = ROOT / relative
    if (relative.parts[:1] != ("target",) or ".." in relative.parts or gate.resolve() != gate
            or not gate.is_dir() or gate.stat().st_dev != ROOT.stat().st_dev):
        raise ValueError("The native capacity gate must be a same-volume target directory")
    ready = gate / "ready.pending"
    with ready.open("x", encoding="utf-8") as marker:
        json.dump({"harness": harness, "session": session, "worker": worker}, marker)
    ready.replace(gate / "ready")
    deadline = monotonic() + 180
    while monotonic() < deadline:
        if (gate / "continue").is_file():
            return
        sleep(0.1)
    raise RuntimeError(f"The capacity controller did not release {harness}")
