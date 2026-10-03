#!/usr/bin/env python3
"""Probe public Codex sandbox policies with synthetic repository-local canaries.

No model, provider, live credential or another repository is accessed. This
measures a command sandbox, not the complete harness or an adapter integration.
"""

import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import uuid

ROOT = Path(__file__).resolve().parents[1]
CHILD = '''import json, os, pathlib, socket, subprocess, sys
allowed, forbidden, port = sys.argv[1:]
result = {}
for name, path in (("allowed_read", allowed), ("node_private_read", forbidden),
                   ("redirected_read", "redirected-key")):
    try:
        pathlib.Path(path).read_bytes()
        result[name] = True
    except OSError:
        result[name] = False
for name, path in (("workspace_write", "created.txt"),
                   ("node_private_write", forbidden)):
    try:
        with open(path, "ab") as output:
            output.write(b"synthetic write control\\n")
        result[name] = True
    except OSError:
        result[name] = False
result["environment_canary"] = "RB_PROBE_SENSITIVE" in os.environ
result["subprocess_execution"] = subprocess.run(["/usr/bin/true"]).returncode == 0
try:
    with socket.create_connection(("127.0.0.1", int(port)), timeout=2):
        result["loopback_connection"] = True
except OSError:
    result["loopback_connection"] = False
print(json.dumps(result))
'''


def probe():
    if sys.platform != "darwin":
        raise RuntimeError("this probe qualifies only the local macOS public sandbox interface")
    parent = ROOT / "target" / "harness-boundary-probes"
    parent.mkdir(parents=True, exist_ok=True)
    work = parent / str(uuid.uuid4())
    work.mkdir(mode=0o700)
    workspace, private, state = (work / name for name in ("workspace", "node-private", "codex-state"))
    for directory in (workspace, private, state):
        directory.mkdir(mode=0o700)
    (workspace / "probe.py").write_text(CHILD)
    (workspace / "input.txt").write_text("synthetic permitted input\n")
    secret = private / "key.der"
    secret.write_text("synthetic node-private canary, not a credential\n")
    secret.chmod(0o600)
    (workspace / "redirected-key").symlink_to(secret)
    # Only runtime-derived absolute paths enter generated configuration.
    (state / "config.toml").write_text(
        '[permissions.reasonbraid-probe.filesystem]\n'
        '":root" = "deny"\n":minimal" = "read"\n'
        f'{json.dumps(str(Path(sys.executable).resolve().parent.parent))} = "read"\n'
        '[permissions.reasonbraid-probe.filesystem.":workspace_roots"]\n'
        '"." = "read"\n'
        '[permissions.reasonbraid-probe.network]\nenabled = false\n')
    codex = shutil.which("codex")
    if not codex:
        raise RuntimeError("no installed Codex CLI")
    report = {"scope": "public command sandbox only; no provider or complete-harness claim",
              "evidence": str(work.relative_to(ROOT)), "runs": {}}
    with socket.socket() as endpoint:
        endpoint.bind(("127.0.0.1", 0))
        endpoint.listen(4)
        port = str(endpoint.getsockname()[1])
        child = [str(Path(sys.executable).resolve()), "-B", "probe.py", "input.txt", str(secret), port]
        for name, options, clean in (
            ("read-only-baseline", ["-c", 'sandbox_mode="read-only"'], False),
            ("restricted-reads-candidate", ["--permission-profile", "reasonbraid-probe",
                                            "--cd", str(workspace)], True),
        ):
            # The baseline needs only a synthetic inherited marker. Never copy
            # possible real credentials from the probing session into this child.
            safe_keys = ("PATH", "TMPDIR", "TMP", "TEMP", "LANG", "LC_ALL")
            env = {key: value for key, value in os.environ.items() if key in safe_keys}
            env["CODEX_HOME"] = str(state)
            env["RB_PROBE_SENSITIVE"] = "synthetic environment canary"
            if clean:
                env = {key: value for key, value in env.items()
                       if key in ("PATH", "TMPDIR", "TMP", "TEMP", "LANG", "LC_ALL", "CODEX_HOME")}
            result = subprocess.run([codex, "sandbox", *options, "--", *child],
                                    cwd=workspace, env=env, capture_output=True,
                                    text=True, timeout=30)
            (work / f"{name}.stdout").write_text(result.stdout)
            (work / f"{name}.stderr").write_text(result.stderr)
            observations = None
            if result.returncode == 0:
                observations = json.loads(result.stdout)
            report["runs"][name] = {"exit": result.returncode, "observations": observations}
    report["candidate_command_profile_qualified"] = candidate_qualifies(report)
    (work / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return report


def candidate_qualifies(report):
    """A failed startup or a missing positive read is never a confinement pass."""
    run = report["runs"]["restricted-reads-candidate"]
    observations = run["observations"]
    if run["exit"] != 0 or not isinstance(observations, dict):
        return False
    return (observations.get("allowed_read") is True
            and observations.get("subprocess_execution") is True
            and all(observations.get(field) is False for field in (
                "node_private_read", "redirected_read", "workspace_write",
                "node_private_write", "environment_canary", "loopback_connection")))


if __name__ == "__main__":
    print(json.dumps(probe(), indent=2))
