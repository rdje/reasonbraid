"""Subjects: startup_refusal_probe.py, startup_refusal_probe_controls.py.

Only portable result-persistence controls; native sampler qualification remains
the artifact's explicit --self-control invocation on macOS.
"""

from pathlib import Path
import sys
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
CONTROLS = ROOT / "docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05"
with patch.object(sys, "path", [str(CONTROLS), *sys.path]):
    from startup_refusal_probe_controls import ImmediateFailureControls
