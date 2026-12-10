#!/usr/bin/env python3
"""Recover managed listeners for a host's registered local enrollments."""

import argparse
from contextlib import contextmanager
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from harness_private_store import Directory, ROOT, validate


SCOPE_FIELDS = {"working_directory", "state_directory"}


def local_path(value):
    if not isinstance(value, str) or not value:
        raise ValueError("a catalog path must be a nonempty string")
    path = Path(value)
    if path.is_absolute() or ".." in path.parts:
        raise ValueError("catalog paths must be relative to the repository")
    return ROOT / path


def unique_fields(pairs):
    fields = {}
    for key, value in pairs:
        if key in fields:
            raise ValueError(f"duplicate catalog field {key!r}")
        fields[key] = value
    return fields


def saved_name(role):
    return isinstance(role, str) and bool(role.strip()) and "\0" not in role


def load_catalog(path):
    with Directory.root(path.parent) as directory:
        catalog = json.loads(directory.read_file(path.name), object_pairs_hook=unique_fields)
    if not isinstance(catalog, dict) or set(catalog) != {"enrollments"}:
        raise ValueError("a mailbox catalog requires an enrollments list")
    enrollments = catalog["enrollments"]
    if not isinstance(enrollments, list):
        raise ValueError("enrollments must be a list")
    for enrollment in enrollments:
        if not isinstance(enrollment, dict) or set(enrollment) not in (SCOPE_FIELDS, SCOPE_FIELDS | {"role"}):
            raise ValueError("each catalog entry requires working and state directories and allows one role")
        if any(not isinstance(enrollment[field], str) for field in SCOPE_FIELDS):
            raise ValueError("catalog directories must be strings")
        if "role" in enrollment and not saved_name(enrollment["role"]):
            raise ValueError("each mailbox role must be a saved name")
    return enrollments


def run_mailbox(enrollment, *arguments):
    work = local_path(enrollment["working_directory"])
    state = local_path(enrollment["state_directory"])
    env = {name: value for name, value in os.environ.items()
           if name != "REASONBRAID_SERVER"
           and not (name.startswith("REASONBRAID_") and name.endswith("_ONBOARDING_PROFILE"))}
    env["REASONBRAID_CLI_STATE"] = str(state)
    executable = shutil.which("rb")
    if executable is None:
        raise ValueError("the host supervisor could not find rb on its PATH")
    with Directory.root(work), Directory.root(state):
        return subprocess.run(
            [Path(executable).absolute(), "mailbox", "listener", *arguments], cwd=work, env=env,
            stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=15,
        )


def reconcile(enrollment):
    try:
        result = run_mailbox(enrollment, "start", f"--as={enrollment['role']}", "--preserve-stop")
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        return {**enrollment, "ok": False, "detail": str(error)}
    detail = result.stdout.strip() if result.returncode == 0 else result.stderr.strip()
    return {**enrollment, "ok": result.returncode == 0, "detail": detail}


def saved_roles(enrollment):
    if "role" in enrollment:
        return [enrollment["role"]]
    result = run_mailbox(enrollment, "saved-roles")
    if result.returncode != 0:
        raise ValueError(result.stderr.strip() or "the CLI could not list saved mailbox roles")
    payload = json.loads(result.stdout)
    roles = payload.get("roles") if isinstance(payload, dict) else None
    if not isinstance(roles, list) or not all(saved_name(role) for role in roles):
        raise ValueError("the CLI returned an invalid saved role list")
    return roles


def recover_catalog(path):
    outcomes = []
    seen = set()
    for enrollment in load_catalog(path):
        try:
            roles = saved_roles(enrollment)
        except (OSError, ValueError, subprocess.TimeoutExpired) as error:
            outcomes.append({**enrollment, "role": None, "ok": False, "detail": str(error)})
            continue
        for role in roles:
            binding = (enrollment["state_directory"], enrollment["working_directory"], role)
            if binding in seen:
                continue
            seen.add(binding)
            outcomes.append(reconcile({**enrollment, "role": role}))
    return outcomes


@contextmanager
def report_destination(path):
    if path is None:
        yield sys.stdout
        return
    with Directory.root(path.parent) as directory:
        descriptor = os.open(path.name, os.O_WRONLY | os.O_APPEND | os.O_CREAT |
                             os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, 0o600, dir_fd=directory.fd)
        try:
            validate(descriptor, directory.device, directory=False, private=True)
            with os.fdopen(descriptor, "a", encoding="utf-8", closefd=False) as report:
                yield report
        finally:
            os.close(descriptor)


def supervise(path, once, interval, output):
    previous = None
    while True:
        try:
            outcomes = recover_catalog(path)
            report = {"enrollments": outcomes}
            exit_code = int(any(not row["ok"] for row in outcomes))
        except (OSError, ValueError) as error:
            report = {"error": str(error)}
            exit_code = 2
        if report != previous:
            print(json.dumps(report), file=output, flush=True)
            previous = report
        if once:
            return exit_code
        time.sleep(interval)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", required=True, help="private mailbox catalog relative to this repository")
    parser.add_argument("--report-file", help="append reports to a private file relative to this repository")
    parser.add_argument("--once", action="store_true", help="make one recovery pass and exit")
    parser.add_argument("--interval", type=float, default=15, help="seconds between recovery passes")
    args = parser.parse_args()
    if not math.isfinite(args.interval) or args.interval <= 0:
        parser.error("--interval must be positive and finite")
    try:
        catalog = local_path(args.catalog)
        report_path = local_path(args.report_file) if args.report_file is not None else None
        with report_destination(report_path) as output:
            return supervise(catalog, args.once, args.interval, output)
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.exit(main())
