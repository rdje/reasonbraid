#!/usr/bin/env python3
"""Prepare a local ReasonBraid Host bundle without registering a login item."""

import argparse
import json
import os
from pathlib import Path
import platform
import plistlib
import shutil
import subprocess
import sys
from tempfile import mkdtemp

from coordinate_host import DEFAULT_HOST_USED_PERCENT, coordinator_directory_fingerprint, positive_integer
from harness_private_store import ROOT
from mailbox_host_ownership import open_ownership_store, volume_identity
from mailbox_worktree import current_worktree, require_ignored_paths
from render_host_coordinator_launch_agent import LABEL, launch_agent


BUNDLE_ID = "org.reasonbraid.host-service"
PRESSURE_LABEL = f"{LABEL}.pressure"
EXECUTABLE = "ReasonBraidHost"
MINIMUM_MACOS = "13.0"


def build(args, worktree):
    with open_ownership_store(args.state_dir, identify_volume=False) as store:
        fingerprint = coordinator_directory_fingerprint(store.root, store.directory)
        job = launch_agent(args.state_dir, args.max_used_percent, PRESSURE_LABEL)
        queue = store.directory.relative

    with worktree[1].walk("target") as target:
        build_dir = Path(mkdtemp(prefix="reasonbraid-host-service.", dir=ROOT / target.relative))
    bundle = build_dir / "ReasonBraid Host.app"
    require_ignored_paths(worktree, build_dir, bundle)
    contents = bundle / "Contents"
    service_dir = contents / "Library" / "LaunchAgents"
    modules = build_dir / "modules"
    for path in (contents / "MacOS", contents / "Resources", service_dir, modules):
        path.mkdir(parents=True, mode=0o700)

    interpreter = Path(sys.executable)
    project_runtime = interpreter.is_relative_to(ROOT)
    (contents / "Resources" / "pressure.json").write_text(json.dumps({
        "queue": queue,
        "queueFingerprint": fingerprint,
        "checkoutInode": worktree[1].check().st_ino,
        "checkoutVolume": volume_identity(worktree),
        "maximumUsedPercent": args.max_used_percent,
        "python": interpreter.relative_to(ROOT).as_posix() if project_runtime else str(interpreter),
        "pythonInCheckout": project_runtime,
    }) + "\n", encoding="utf-8")
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": BUNDLE_ID,
        "CFBundleExecutable": EXECUTABLE,
        "CFBundleName": "ReasonBraid Host",
        "CFBundleDisplayName": "ReasonBraid Host",
        "CFBundlePackageType": "APPL",
        "CFBundleVersion": "1",
        "LSMinimumSystemVersion": MINIMUM_MACOS,
        "LSUIElement": True,
        "NSRemovableVolumesUsageDescription": (
            "ReasonBraid Host needs access to its repository and writes memory-pressure samples "
            "to the coordinator queue on this volume."
        ),
    }))
    (service_dir / f"{PRESSURE_LABEL}.plist").write_bytes(plistlib.dumps({
        "Label": job["Label"],
        "BundleProgram": f"Contents/MacOS/{EXECUTABLE}",
        "ProgramArguments": [EXECUTABLE, "run-pressure"],
        "RunAtLoad": job["RunAtLoad"],
        "KeepAlive": job["KeepAlive"],
        "ThrottleInterval": job["ThrottleInterval"],
    }))

    swift = "/usr/bin/swiftc"
    subprocess.run([swift, "-warnings-as-errors", "-target", f"{platform.machine()}-apple-macosx{MINIMUM_MACOS}",
                    "-module-cache-path", str(modules), "-o",
                    str(contents / "MacOS" / EXECUTABLE), "deploy/macos_host_service.swift"],
                   cwd=ROOT, check=True, timeout=90)
    subprocess.run(["/usr/bin/codesign", "--sign", "-", str(bundle)], check=True, timeout=15)
    subprocess.run(["/usr/bin/codesign", "--verify", "--strict", str(bundle)], check=True, timeout=15)
    shutil.rmtree(modules)
    return bundle.relative_to(ROOT)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir", required=True, help="existing private checkout-relative coordinator queue")
    parser.add_argument("--max-used-percent", type=positive_integer, default=DEFAULT_HOST_USED_PERCENT)
    args = parser.parse_args()
    if sys.platform != "darwin" or os.geteuid() == 0:
        parser.error("build from the non-root macOS checkout account")
    os.umask(0o077)
    try:
        with current_worktree() as worktree:
            if worktree[0] != ROOT:
                raise ValueError("Build the ReasonBraid Host bundle from its checkout.")
            bundle = build(args, worktree)
        print(json.dumps({"bundle": bundle.as_posix(), "state": "prepared"}))
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
