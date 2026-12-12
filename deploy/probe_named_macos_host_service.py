#!/usr/bin/env python3
"""Prepare or exercise the isolated named macOS coordinator and fleet."""

import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
from tempfile import mkdtemp
from urllib.parse import urlsplit
from uuid import UUID, uuid4

from probe_codex_mailbox_wake import ROOT, local_directory, mailbox_fixture, require
from harness_private_store import Directory, validate
from mailbox_host_ownership import mailbox_owner, open_ownership_store
from probe_mailbox_host_supervisor import fixture_cli, fixture_worktree, local_supervisor
from probe_pi_listener_exit import wait_for, write_json


COORDINATOR_NAME = "coordinator fixture"
PEER_NAME = "fleet peer fixture"
LABEL_PREFIXES = {"pressure": "org.reasonbraid.host-coordinator.pressure",
                  "dispatcher": "org.reasonbraid.host-coordinator.mailbox.named",
                  "fleet": "org.reasonbraid.mailbox-fleet"}


def run_json(command, *, cwd=ROOT, timeout=16):
    result = subprocess.run(command, cwd=cwd, capture_output=True, text=True, timeout=timeout)
    require(result.returncode == 0, result.stderr.strip() or f"The fixture command exited {result.returncode}.")
    return json.loads(result.stdout)


def enroll(fixtures, rb, worktree, state, alias, tenant, principal, sender):
    origin, _, _ = fixtures.enter_context(mailbox_fixture(principal, sender, enrollment=(alias, tenant)))
    cli, env = fixture_cli(rb, worktree, state)
    cli("connect", f"{origin}/onboarding?tenant_id={tenant}", "--enroll", alias, "--save-only")
    binding = json.loads(cli("listener", "health", "--as", alias))["binding"]
    records = {"principal": principal, "sender": sender, "tenant": tenant, "binding": binding, "port": urlsplit(origin).port}
    return cli, env, records


def verify_definition(prepared):
    relative = Path(prepared["bundle"])
    require(relative.parent.parent == Path("target") and relative.parent.name.startswith("reasonbraid-host-service.")
            and relative.name == "ReasonBraid Host.app", "The fixture app is outside its prepared checkout directory.")
    app = ROOT / relative
    instance = re.fullmatch(r"org\.reasonbraid\.host-service\.([0-9a-f]{32})", prepared["bundle_id"])
    require(instance is not None, "The fixture app identifier is invalid.")
    labels = prepared["labels"]
    require(labels == {service: f"{prefix}.{instance[1]}" for service, prefix in LABEL_PREFIXES.items()},
            "The bundle did not prepare the three requested services.")
    with Directory.root() as root, root.walk(relative.parent.as_posix(), private=True) as parent:
        fd = os.open(relative.name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=parent.fd)
        try:
            original = validate(fd, parent.device, directory=True, private=True)
            subprocess.run(["/usr/bin/codesign", "--verify", "--strict", app], check=True, timeout=15)
            current = os.stat(relative.name, dir_fd=parent.fd, follow_symlinks=False)
            require(parent.still_named_by(root) and os.path.samestat(original, current),
                    "The prepared fixture app changed during verification.")
        finally:
            os.close(fd)
    for service, label in labels.items():
        path = app / "Contents/Library/LaunchAgents" / f"{label}.plist"
        definition = plistlib.loads(path.read_bytes())
        require(definition["Label"] == label and definition["BundleProgram"] == "Contents/MacOS/ReasonBraidHost"
                and definition["ProgramArguments"] == ["ReasonBraidHost", f"run-{service}"],
                f"The bundle has an unrelated {service} startup definition.")
    return app / "Contents/MacOS/ReasonBraidHost"


def require_unregistered(helper, labels):
    for service, label in labels.items():
        state = run_json([helper, "status", service])["state"]
        native = subprocess.run(["/bin/launchctl", "print", f"gui/{os.geteuid()}/{label}"],
                                capture_output=True, timeout=5)
        require(state in ("not_found", "not_registered") and native.returncode == 113,
                f"The foreground fixture found a registered {service} job.")


def exercise(helper, work, queue, registry, approved_peer, peer_cli, binding, environment):
    def pressure():
        return run_json([helper, "health", "pressure"])["pressure"]

    def dispatcher():
        return run_json([helper, "health", "dispatcher"])["dispatcher"]

    def fleet():
        return run_json([helper, "health", "fleet"])["fleet"]

    def completed_dispatch(prior=None):
        report = dispatcher()
        sample = report["observation"]
        return (sample if report["writer_active"] and report["fresh"] and sample["pid"] != prior
                and sample["intake"].get("page_complete") else None)

    def peer_status():
        return json.loads(peer_cli("listener", "status", "--as", approved_peer, "--owner", "--stream"))

    def stop_peer():
        peer_cli("listener", "stop", "--as", approved_peer)
        wait_for(lambda: not peer_status()["owned"], "the fixture mailbox worker to stop", timeout=12)

    require(not pressure()["fresh"] and not dispatcher()["writer_active"] and not fleet()["registry_active"],
            "An isolated service was already active before foreground startup.")
    try:
        with ExitStack() as processes:
            def start(service):
                return processes.enter_context(local_supervisor([helper, f"run-{service}"], ROOT, environment,
                                                               work / f"{service}.log", extra_arguments=(), shutdown_timeout=20))

            start("pressure")
            wait_for(lambda: pressure()["fresh"], "a pressure sample in the exact queue", timeout=18)
            full = run_json([sys.executable, "-B", "deploy/coordinate_host.py", "--state-dir", queue, "pressure", "--last"])
            sample = full["observation"]
            require(sample["max_used_percent"] == 84 and sample["host_ceiling_percent"] == 88,
                    "The prepared pressure service did not use the bounded fixture cap.")
            start("fleet")
            wait_for(lambda: fleet()["registry_active"], "the fleet to hold its registry lease", timeout=18)
            wait_for(lambda: peer_status()["stream"] == "ready", "the approved worktree's listener stream", timeout=20)
            initial_peer = peer_status()
            with open_ownership_store(registry) as store:
                initial_owner = mailbox_owner(store, binding)
            require(initial_peer["owner"] and initial_owner is not None, "The fleet did not establish exact mailbox custody.")

            restart_dispatcher = start("dispatcher")
            before = wait_for(completed_dispatch, "the named dispatcher to read its fixture mailbox", timeout=18)
            require(before["state_dir"] == queue and before["mailbox"] == "coordinator fixture"
                    and before["grant_wake_observations"]["state"] == "observed",
                    "The dispatcher did not retain the prepared queue, mailbox and registry.")
            restart_dispatcher()
            after = wait_for(lambda: completed_dispatch(before["pid"]), "the independently restarted dispatcher", timeout=18)
            with open_ownership_store(registry) as store:
                retained_owner = mailbox_owner(store, binding)
            require(after["observed_tick"] > before["observed_tick"] and pressure()["fresh"] and fleet()["registry_active"]
                    and retained_owner == initial_owner and peer_status()["owner"] == initial_peer["owner"],
                    "Dispatcher recovery disturbed a peer owner, fleet lease or pressure writer.")
    finally:
        stop_peer()
    require(not dispatcher()["writer_active"] and not fleet()["registry_active"],
            "A foreground writer or fleet controller retained its lease after cleanup.")


def probe(work, *, prepare_only=False):
    queue, registry, coordinator_state = (work / name for name in ("queue", "registry", "mailbox"))
    for directory in (queue, registry, coordinator_state):
        directory.mkdir(mode=0o700)
    peer = work / "peer"
    peer_data = fixture_worktree(peer)
    identity = run_json([sys.executable, "-B", ROOT / "deploy/supervise_mailboxes.py", "--worktree", "--ownership-worktree-id"],
                        cwd=peer)["worktree_id"]
    approvals = work / "approved.json"
    write_json(approvals, {"worktrees": [{"worktree_id": identity, "saved_state_dir": ".mailbox/cli",
                                        "report_file": ".mailbox/watcher.jsonl"}]})
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running the integrated host fixture.")
    coordinator, recipient, sender, tenant = (f"{kind}_{uuid4()}" for kind in ("rol", "rol", "rol", "ten"))
    state, owner_store = (path.relative_to(ROOT).as_posix() for path in (queue, registry))
    with ExitStack() as fixtures:
        _, env, coordinator_box = enroll(fixtures, rb, ROOT, coordinator_state, COORDINATOR_NAME, tenant, coordinator, sender)
        peer_cli, _, peer_box = enroll(fixtures, rb, peer, peer_data / "cli", PEER_NAME, tenant, recipient, sender)
        prepared = run_json([sys.executable, "-B", "deploy/build_macos_host_service.py", "--state-dir", state,
                             "--max-used-percent", "84", "--dispatcher", "--mailbox", COORDINATOR_NAME,
                             "--mailbox-state-dir", coordinator_state.relative_to(ROOT).as_posix(),
                             "--binding", coordinator_box["binding"], "--allow-role", recipient, "--ownership-state-dir", owner_store,
                             "--fleet-file", approvals.relative_to(ROOT).as_posix(), "--fleet-ownership-state-dir", owner_store,
                             "--fleet-report-file", (work / "fleet.jsonl").relative_to(ROOT).as_posix(),
                             "--fleet-workspace-parent", work.relative_to(ROOT).as_posix(), "--fleet-interval", "0.5"], timeout=95)
        write_json(work / "app.json", prepared)
        helper = verify_definition(prepared)
        require_unregistered(helper, prepared["labels"])
        write_json(work / "fixture.json", {"coordinator": coordinator_box, "peer": peer_box})
        if prepare_only:
            print("The prepared app and both loopback identities are ready for a later invocation.")
            return
        exercise(helper, work, state, owner_store, PEER_NAME, peer_cli, peer_box["binding"], env)
        require_unregistered(helper, prepared["labels"])
    print("The named pressure, dispatcher and fleet shared the fixture scope and retired without native registration.")


def restore_mailbox(fixtures, rb, worktree, state, alias, box):
    require(type(box["port"]) is int and 0 < box["port"] <= 65535, "The fixture mailbox port is invalid.")
    for field, kind in (("principal", "rol"), ("sender", "rol"), ("tenant", "ten")):
        prefix, _, identity = box[field].partition("_")
        require(prefix == kind and str(UUID(identity)) == identity, "A fixture mailbox identity is invalid.")
    origin, _, _ = fixtures.enter_context(mailbox_fixture(box["principal"], box["sender"], enrollment=(alias, box["tenant"]),
                                                         port=box["port"]))
    cli, _ = fixture_cli(rb, worktree, state)
    health = json.loads(cli("listener", "health", "--as", alias, "--server", origin))
    require(health["binding"] == box["binding"], "A saved fixture mailbox binding changed.")
    inbox = json.loads(cli("inbox", "--as", alias, "--server", origin, "--json"))
    require(inbox["messages"] == [], "A restored fixture mailbox must start with an empty inbox.")


def check_prepared(relative):
    require(relative.parent == Path("target") and relative.name.startswith("named-macos-host."),
            "Select the repository-relative diagnostic directory from the original fixture.")
    with Directory.root() as root, root.walk(relative.as_posix(), private=True) as fixture:
        prepared = json.loads(fixture.read_file("app.json", maximum=8192))
        records = json.loads(fixture.read_file("fixture.json", maximum=8192))
    work = ROOT / relative
    peer = work / "peer"
    rb = ROOT / "target/debug/rb"
    helper = verify_definition(prepared)
    require_unregistered(helper, prepared["labels"])
    with ExitStack() as fixtures:
        restore_mailbox(fixtures, rb, ROOT, work / "mailbox", COORDINATOR_NAME, records["coordinator"])
        restore_mailbox(fixtures, rb, peer, peer / ".mailbox/cli", PEER_NAME, records["peer"])
        require_unregistered(helper, prepared["labels"])
    print("The original app and both saved loopback mailboxes verified without native registration.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare-only", action="store_true", help="retain a fixture without starting services")
    mode.add_argument("--check-prepared", type=Path, help="verify the original checkout-relative fixture")
    args = parser.parse_args()
    require(sys.platform == "darwin" and os.geteuid() != 0, "Run the named host fixture in the non-root macOS account.")
    os.umask(0o077)
    if args.check_prepared is not None:
        check_prepared(args.check_prepared)
        return
    work = local_directory(ROOT, "target")
    fixture = Path(mkdtemp(prefix="named-macos-host.", dir=work))
    print(f"Probe diagnostics: {fixture.relative_to(ROOT)}", flush=True)
    probe(fixture, prepare_only=args.prepare_only)


if __name__ == "__main__":
    main()
