#!/usr/bin/env python3
"""Run the selected prepared host jobs under one retained local launcher."""

import argparse
import json
import subprocess
import sys

from build_macos_host_service import EXECUTABLE, open_prepared_bundle
from harness_private_store import ROOT
from mailbox_worktree import current_worktree, local_path
from run_local_server import UNVERIFIED_SHUTDOWN, observe_owner, settle_group


SERVICES = ("pressure", "dispatcher", "watcher", "fleet")
STOP_ORDER = ("dispatcher", "fleet", "watcher", "pressure")
HOST_STOP_GRACE_SECONDS = 25
READY = "ReasonBraid host services are running."


def local_services(executable):
    command = [executable, "local-services"]
    result = subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=30)
    if result.returncode:
        raise ValueError(result.stderr.strip() or "The ReasonBraid Host bundle did not authorize local services.")
    names = json.loads(result.stdout)
    if (not isinstance(names, list) or not names or names != [service for service in SERVICES if service in names]):
        raise ValueError("The ReasonBraid Host bundle returned an invalid local service list.")
    return names


def run_host_services(executable, owner_stopped):
    children = {}
    failure = None
    unresolved = []
    try:
        for name in local_services(executable):
            if owner_stopped():
                break
            children[name] = subprocess.Popen([executable, f"run-{name}"], stdin=subprocess.DEVNULL,
                                              start_new_session=True)
        ready = False
        while not owner_stopped(0.2):
            departed = next((name for name, child in children.items() if child.poll() is not None), None)
            if departed is not None:
                code = children[departed].returncode
                failure = f"The ReasonBraid {departed} service exited while its launcher was active (status {code})."
                break
            if not ready:
                print(READY, flush=True)
                ready = True
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        failure = str(error)
    finally:
        for name in STOP_ORDER:
            if name not in children:
                continue
            try:
                drained = settle_group(children[name], graceful_seconds=HOST_STOP_GRACE_SECONDS)
            except OSError as error:
                print(f"ReasonBraid could not finish stopping its {name} service. {error}", file=sys.stderr)
                drained = False
            if not drained:
                unresolved.append(name)
    if unresolved:
        print(f"ReasonBraid could not confirm departure of its host services {', '.join(unresolved)}.", file=sys.stderr)
        return UNVERIFIED_SHUTDOWN
    if failure:
        print(failure, file=sys.stderr)
        return 1
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", help="original prepared app path relative to the checkout")
    parser.add_argument("owner", help="private FIFO held open by the retained checkout launcher")
    args = parser.parse_args()
    try:
        with current_worktree() as worktree:
            if worktree[0] != ROOT:
                raise ValueError("Start the owned host services from the ReasonBraid checkout.")
            relative = local_path(args.bundle, worktree).relative_to(ROOT)
            with open_prepared_bundle(relative, worktree) as (app, bundle), observe_owner(args.owner) as owner_stopped:
                if owner_stopped():
                    return 0
                with bundle.walk("Contents/MacOS"):
                    executable = app / "Contents" / "MacOS" / EXECUTABLE
                    return run_host_services(executable, owner_stopped)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.exit(main())
