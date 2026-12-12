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
from uuid import uuid4

from coordinate_host import DEFAULT_HOST_USED_PERCENT, coordinator_directory_fingerprint, positive_integer
from harness_private_store import ROOT
from mailbox_host_ownership import open_ownership_store, volume_identity
from mailbox_worktree import current_worktree, require_ignored_paths
from render_host_coordinator_launch_agent import (DISPATCH_LABEL, LABEL, add_dispatcher_options, dispatcher_options,
                                                  launch_agent, select_mailbox)
from run_named_mailbox_watcher import add_named_watcher_options, select_named_watcher, watcher_options


BUNDLE_ID = "org.reasonbraid.host-service"
PRESSURE_LABEL = f"{LABEL}.pressure"
NAMED_DISPATCH_LABEL = f"{DISPATCH_LABEL}.named"
NAMED_WATCHER_LABEL = "org.reasonbraid.mailbox-host"
EXECUTABLE = "ReasonBraidHost"
MINIMUM_MACOS = "13.0"


def build(args, worktree, mailbox, named_watcher):
    instance = uuid4().hex
    bundle_id = f"{BUNDLE_ID}.{instance}"
    labels = {}
    definitions = {}
    queue = fingerprint = None
    if args.state_dir is not None:
        pressure_label = f"{PRESSURE_LABEL}.{instance}"
        with open_ownership_store(args.state_dir, identify_volume=False) as store:
            fingerprint = coordinator_directory_fingerprint(store.root, store.directory)
            definitions["pressure"] = launch_agent(args.state_dir, args.max_used_percent, pressure_label)
            queue = store.directory.relative
        labels["pressure"] = pressure_label

    dispatcher = None
    if mailbox is not None:
        labels["dispatcher"] = f"{NAMED_DISPATCH_LABEL}.{instance}"
        definitions["dispatcher"] = definitions["pressure"]
        dispatcher = dispatcher_options(mailbox)
        if mailbox.ownership_state_dir is not None:
            with open_ownership_store(mailbox.ownership_state_dir, identify_volume=False) as registry:
                dispatcher.extend(("--if-ownership-state",
                                   coordinator_directory_fingerprint(registry.root, registry.directory)))
    watcher = None
    if named_watcher:
        labels["watcher"] = f"{NAMED_WATCHER_LABEL}.{instance}"
        watcher, definitions["watcher"] = watcher_options(args, worktree)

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
        "instance": instance,
        "bundleInode": bundle.stat().st_ino,
        "queue": queue,
        "queueFingerprint": fingerprint,
        "checkoutInode": worktree[1].check().st_ino,
        "checkoutVolume": volume_identity(worktree),
        "maximumUsedPercent": args.max_used_percent,
        "python": interpreter.relative_to(ROOT).as_posix() if project_runtime else str(interpreter),
        "pythonInCheckout": project_runtime,
        "dispatcherArguments": dispatcher,
        "watcherArguments": watcher,
    }) + "\n", encoding="utf-8")
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": bundle_id,
        "CFBundleExecutable": EXECUTABLE,
        "CFBundleName": "ReasonBraid Host",
        "CFBundleDisplayName": "ReasonBraid Host",
        "CFBundlePackageType": "APPL",
        "CFBundleVersion": "1",
        "LSMinimumSystemVersion": MINIMUM_MACOS,
        "LSUIElement": True,
        "NSRemovableVolumesUsageDescription": (
            "ReasonBraid Host needs access to its repository and configured services' data on this volume."
        ),
    }))
    for service, label in labels.items():
        definition = {
            "Label": label,
            "BundleProgram": f"Contents/MacOS/{EXECUTABLE}",
            "ProgramArguments": [EXECUTABLE, f"run-{service}"],
            **{key: definitions[service][key] for key in ("RunAtLoad", "KeepAlive", "ThrottleInterval")},
        }
        (service_dir / f"{label}.plist").write_bytes(plistlib.dumps(definition))

    swift = "/usr/bin/swiftc"
    subprocess.run([swift, "-warnings-as-errors", "-target", f"{platform.machine()}-apple-macosx{MINIMUM_MACOS}",
                    "-module-cache-path", str(modules), "-o",
                    str(contents / "MacOS" / EXECUTABLE), "deploy/macos_host_service.swift"],
                   cwd=ROOT, check=True, timeout=90)
    subprocess.run(["/usr/bin/codesign", "--sign", "-", str(bundle)], check=True, timeout=15)
    subprocess.run(["/usr/bin/codesign", "--verify", "--strict", str(bundle)], check=True, timeout=15)
    shutil.rmtree(modules)
    return {"bundle": bundle.relative_to(ROOT).as_posix(), "bundle_id": bundle_id,
            "labels": labels, "state": "prepared"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir", help="existing private checkout-relative coordinator queue")
    parser.add_argument("--max-used-percent", type=positive_integer, default=DEFAULT_HOST_USED_PERCENT)
    add_dispatcher_options(parser)
    add_named_watcher_options(parser)
    args = parser.parse_args()
    if sys.platform != "darwin" or os.geteuid() == 0:
        parser.error("build from the non-root macOS checkout account")
    mailbox = select_mailbox(parser, args)
    named_watcher = select_named_watcher(parser, args)
    if args.state_dir is None and (not named_watcher or mailbox is not None):
        parser.error("provide --state-dir for the coordinator, or select a named watcher")
    os.umask(0o077)
    try:
        with current_worktree() as worktree:
            if worktree[0] != ROOT:
                raise ValueError("Build the ReasonBraid Host bundle from its checkout.")
            result = build(args, worktree, mailbox, named_watcher)
        print(json.dumps(result))
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
