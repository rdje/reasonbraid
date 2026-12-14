#!/usr/bin/env python3
"""Prepare or exercise the isolated named macOS coordinator and fleet."""

import argparse
from contextlib import ExitStack, contextmanager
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

from coordinate_host import queue_database, supports_cleanup_identity
from coordinate_host_mailbox import GRANT_TYPE, REQUEST_TYPE
from probe_codex_mailbox_wake import ROOT, local_directory, mailbox_fixture, require
from harness_private_store import Directory, validate
from mailbox_host_ownership import mailbox_owner, open_ownership_store
from probe_mailbox_host_supervisor import fixture_cli, fixture_worktree, local_supervisor
from probe_pi_listener_exit import wait_for, write_json


COORDINATOR_NAME = "coordinator fixture"
PEER_NAME = "fleet peer fixture"
NATIVE_START_TIMEOUT = 90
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


def verify_definition(prepared, *, services=tuple(LABEL_PREFIXES)):
    relative = Path(prepared["bundle"])
    require(relative.parent.parent == Path("target") and relative.parent.name.startswith("reasonbraid-host-service.")
            and relative.name == "ReasonBraid Host.app", "The fixture app is outside its prepared checkout directory.")
    app = ROOT / relative
    instance = re.fullmatch(r"org\.reasonbraid\.host-service\.([0-9a-f]{32})", prepared["bundle_id"])
    require(instance is not None, "The fixture app identifier is invalid.")
    labels = prepared["labels"]
    require(labels == {service: f"{LABEL_PREFIXES[service]}.{instance[1]}" for service in services},
            "The bundle did not prepare the requested services.")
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


def launchctl(prepared, service, *arguments):
    target = f"gui/{os.geteuid()}/{prepared['labels'][service]}"
    return subprocess.run(["/bin/launchctl", *arguments, target], capture_output=True, text=True, timeout=5)


def require_unregistered(helper, prepared, *services):
    for service in services or prepared["labels"]:
        state = run_json([helper, "status", service])["state"]
        native = launchctl(prepared, service, "print")
        require(state in ("not_found", "not_registered") and native.returncode == 113,
                f"The fixture could not confirm absence of its exact {service} job.")


def native_pid(prepared, service):
    result = launchctl(prepared, service, "print")
    if result.returncode == 113:
        return None
    require(result.returncode == 0, f"Could not inspect the fixture {service} job: {result.stderr.strip()}")
    parent = re.search(r"^\s*parent bundle identifier = (.+)$", result.stdout, re.MULTILINE)
    require(parent is not None and parent[1] == prepared["bundle_id"],
            f"The fixture {service} job did not belong to the exact prepared app.")
    pid = re.search(r"^\s*pid = (\d+)$", result.stdout, re.MULTILINE)
    return int(pid[1]) if pid else None


@contextmanager
def registered_service(helper, prepared, service):
    require_unregistered(helper, prepared, service)

    def enabled():
        return run_json([helper, "status", service])["state"] == "enabled"

    def restart():
        previous = native_pid(prepared, service)
        require(previous is not None, f"The fixture {service} job was absent before restart.")
        result = launchctl(prepared, service, "kill", "SIGTERM")
        require(result.returncode == 0, f"Could not restart the exact fixture {service}: {result.stderr.strip()}")

        def replaced():
            current = native_pid(prepared, service)
            return current if current != previous else None

        current = wait_for(replaced, f"launchd to replace the fixture {service}", timeout=35)
        print(f"Native {service} PID changed from {previous} to {current}.", flush=True)

    try:
        registration = run_json([helper, "register", service])
        print(f"Native {service} registration returned {registration['state']}.", flush=True)
        if registration["state"] == "requires_approval":
            wait_for(enabled, f"macOS to approve the fixture {service}", timeout=NATIVE_START_TIMEOUT)
        repeat = run_json([helper, "register", service])
        require(repeat == {"state": "enabled", "changed": False},
                f"Repeating registration altered the enabled fixture {service}.")
        wait_for(lambda: native_pid(prepared, service), f"native {service} process", timeout=NATIVE_START_TIMEOUT)
        yield restart
    finally:
        stopped = run_json([helper, "unregister", service], timeout=40)
        require(stopped["state"] in ("not_found", "not_registered"), f"The native {service} stayed registered.")
        require_unregistered(helper, prepared, service)
        repeat = run_json([helper, "unregister", service], timeout=40)
        require(repeat["state"] in ("not_found", "not_registered") and repeat["changed"] is False,
                f"Repeating removal altered the retired fixture {service}.")
        print(f"Native {service} label is absent.", flush=True)


def exercise(helper, work, queue, registry, peer_cli, binding, environment, *, prepared=None):
    def pressure():
        return run_json([helper, "health", "pressure"])["pressure"]

    def newer_pressure(before):
        sample = pressure()
        return sample if sample["fresh"] and (before is None or sample["observed_at"] > before) else None

    def dispatcher():
        return run_json([helper, "health", "dispatcher"])["dispatcher"]

    def fleet():
        return run_json([helper, "health", "fleet"])["fleet"]

    def fleet_ready():
        current = fleet()
        return current["registry_active"] and current["state"] == "observed" and current["approved"] == current["reachable"] == 1

    def completed_dispatch(prior=None):
        report = dispatcher()
        sample = report["observation"]
        if not (report["writer_active"] and report["fresh"] and sample["pid"] != prior
                and sample["intake"].get("page_complete")):
            return None
        return sample if prepared is None or sample["pid"] == native_pid(prepared, "dispatcher") else None

    def peer_status():
        return json.loads(peer_cli("listener", "status", "--as", PEER_NAME, "--owner", "--stream"))

    def stop_peer():
        def retired():
            status = peer_status()
            return not status["owned"] and not status["managed"]

        status = peer_status()
        if status["owned"] or status["managed"]:
            peer_cli("listener", "stop", "--as", PEER_NAME)
            wait_for(retired, "the fixture mailbox worker and supervisor to stop", timeout=12)

    last_pressure = pressure()["observed_at"]
    require(not dispatcher()["writer_active"] and not fleet()["registry_active"],
            "An isolated writer or fleet controller was already active before startup.")
    readiness_timeout = 20 if prepared is None else NATIVE_START_TIMEOUT
    try:
        with ExitStack() as processes:
            def start(service):
                if prepared is None:
                    launch = local_supervisor([helper, f"run-{service}"], ROOT, environment,
                                              work / f"{service}.log", extra_arguments=(), shutdown_timeout=20)
                else:
                    launch = registered_service(helper, prepared, service)
                return processes.enter_context(launch)

            restart_pressure = start("pressure")
            wait_for(lambda: newer_pressure(last_pressure), "a new pressure sample in the exact queue", timeout=readiness_timeout)
            full = run_json([sys.executable, "-B", "deploy/coordinate_host.py", "--state-dir", queue, "pressure", "--last"])
            sample = full["observation"]
            require(sample["max_used_percent"] == 84 and sample["host_ceiling_percent"] == 88,
                    "The prepared pressure service did not use the bounded fixture cap.")
            print("The exact queue has a fresh pressure sample with the fixture cap and host ceiling.", flush=True)
            restart_fleet = start("fleet")
            wait_for(fleet_ready, "the fleet to hold its registry lease", timeout=readiness_timeout)
            wait_for(lambda: peer_status()["stream"] == "ready", "the approved worktree's listener stream",
                     timeout=readiness_timeout)
            initial_peer = peer_status()
            with open_ownership_store(registry) as store:
                initial_owner = mailbox_owner(store, binding)
            require(initial_peer["owner"] and initial_owner is not None, "The fleet did not establish exact mailbox custody.")
            print("The fleet has one reachable approved worktree and its listener stream is ready.", flush=True)

            restart_dispatcher = start("dispatcher")
            before = wait_for(completed_dispatch, "the named dispatcher to read its fixture mailbox", timeout=readiness_timeout)
            require(before["state_dir"] == queue and before["mailbox"] == COORDINATOR_NAME
                    and before["grant_wake_observations"]["state"] == "observed",
                    "The dispatcher did not retain the prepared queue, mailbox and registry.")
            print("The dispatcher completed a read of the exact fixture mailbox.", flush=True)

            def same_peer(*, replaced=False):
                with open_ownership_store(registry) as store:
                    retained_owner = mailbox_owner(store, binding)
                current = peer_status()["owner"]
                if retained_owner != initial_owner or not current or current["binding"] != binding:
                    return False
                if replaced:
                    return current["worker"]["registration"] != initial_peer["owner"]["worker"]["registration"]
                return current == initial_peer["owner"]

            def sibling_pids(except_service):
                if prepared is None:
                    return {}
                pids = {service: native_pid(prepared, service) for service in prepared["labels"] if service != except_service}
                require(all(pids.values()), "A sibling native fixture process was absent during restart.")
                return pids

            siblings = sibling_pids("dispatcher")
            restart_dispatcher()
            after = wait_for(lambda: completed_dispatch(before["pid"]), "the independently restarted dispatcher",
                             timeout=readiness_timeout)
            require(after["observed_tick"] > before["observed_tick"] and pressure()["fresh"] and fleet_ready()
                    and same_peer() and sibling_pids("dispatcher") == siblings,
                    "Dispatcher recovery disturbed a peer owner, fleet lease or pressure writer.")
            if prepared is not None:
                siblings = sibling_pids("pressure")
                restart_pressure()
                prior = pressure()["observed_at"]
                wait_for(lambda: newer_pressure(prior), "a new sample from the restarted pressure writer",
                         timeout=readiness_timeout)
                require(fleet_ready() and completed_dispatch() and same_peer() and sibling_pids("pressure") == siblings,
                        "Pressure recovery disturbed the dispatcher or fleet custody.")

                siblings = sibling_pids("fleet")
                restart_fleet()
                wait_for(fleet_ready, "the restarted fleet to reclaim its registry lease", timeout=readiness_timeout)
                wait_for(lambda: peer_status()["stream"] == "ready" and same_peer(replaced=True),
                         "the replacement fleet worker on the original binding",
                         timeout=readiness_timeout)
                require(pressure()["fresh"] and completed_dispatch() and sibling_pids("fleet") == siblings,
                        "Fleet recovery disturbed a sibling job.")
        wait_for(lambda: not peer_status()["owned"] and peer_status().get("supervisor_gap") is None,
                 "the fleet to retire its listener and supervisor", timeout=15)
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
        require_unregistered(helper, prepared)
        write_json(work / "fixture.json", {"coordinator": coordinator_box, "peer": peer_box})
        if prepare_only:
            print("The prepared app and both loopback identities are ready for a later invocation.")
            return
        exercise(helper, work, state, owner_store, peer_cli, peer_box["binding"], env)
        require_unregistered(helper, prepared)
    print("The named pressure, dispatcher and fleet shared the fixture scope and retired without native registration.")


def probe_cleanup_queue(work):
    queue, mailbox = (work / name for name in ("queue", "mailbox"))
    for directory in (queue, mailbox):
        directory.mkdir(mode=0o700)
    state = queue.relative_to(ROOT).as_posix()
    saved_mailbox = mailbox.relative_to(ROOT).as_posix()
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running the coordinator fixture.")
    coordinator, peer, tenant = (f"{kind}_{uuid4()}" for kind in ("rol", "rol", "ten"))
    notice_id = f"msg_{uuid4().hex}"
    delivered = []

    def grant_delivery(request, _arrive):
        if request.command != "POST" or request.path != "/v1/messages":
            return False
        data = json.loads(request.rfile.read(int(request.headers["Content-Length"])))
        if (request.headers.get("x-reasonbraid-principal") != coordinator
                or data.get("recipient_role") != peer or data.get("kind") != "other"):
            request.send_error(403)
            return True
        body = json.loads(data["body"])
        if body.get("type") != GRANT_TYPE or delivered and delivered[0] != body:
            request.send_error(409)
            return True
        replayed = bool(delivered)
        if not replayed:
            delivered.append(body)
        request.write_json({"message_id": notice_id, "sender_id": coordinator, "recipient_role": peer,
                            "kind": "other", "reply_to": None, "replayed": replayed}, 200 if replayed else 201)
        return True

    with mailbox_fixture(coordinator, peer, enrollment=(COORDINATOR_NAME, tenant), on_request=grant_delivery) as fixture:
        origin, arrive, _ = fixture
        cli, env = fixture_cli(rb, ROOT, mailbox)
        cli("connect", f"{origin}/onboarding?tenant_id={tenant}", "--enroll", COORDINATOR_NAME, "--save-only")
        binding = json.loads(cli("listener", "health", "--as", COORDINATOR_NAME))["binding"]
        prepared = run_json([sys.executable, "-B", "deploy/build_macos_host_service.py", "--state-dir", state,
                             "--max-used-percent", "84", "--dispatcher", "--mailbox", COORDINATOR_NAME,
                             "--mailbox-state-dir", saved_mailbox, "--binding", binding, "--allow-role", peer], timeout=95)
        write_json(work / "app.json", prepared)
        helper = verify_definition(prepared, services=("pressure", "dispatcher"))
        require_unregistered(helper, prepared)
        config = json.loads((helper.parents[1] / "Resources/pressure.json").read_bytes())
        with queue_database(state, change=True, create=True) as db:
            require(not supports_cleanup_identity(db), "The fixture did not start on the deployed baseline schema.")
        operator = [sys.executable, "-B", "deploy/coordinate_host.py", "--state-dir", state]
        upgraded = run_json([*operator, "enable-launch-cleanup", "--if-queue", config["queueFingerprint"]])
        require(upgraded["schema_version"] == 14 and not upgraded["replayed"], "The fixture queue did not upgrade.")

        def healthy_pressure():
            value = run_json([helper, "health", "pressure"])["pressure"]
            return value["fresh"]

        def fresh_dispatch():
            value = run_json([helper, "health", "dispatcher"])["dispatcher"]
            return value["observation"] if value["writer_active"] and value["fresh"] else None

        with ExitStack() as processes:
            for service in ("pressure", "dispatcher"):
                processes.enter_context(local_supervisor([helper, f"run-{service}"], ROOT, env,
                                                         work / f"{service}.log", extra_arguments=(), shutdown_timeout=20))
            wait_for(healthy_pressure, "fresh pressure on the upgraded queue", timeout=25)
            wait_for(fresh_dispatch, "the named dispatcher on the upgraded queue", timeout=25)
            source = arrive(kind="other", body=json.dumps({"type": REQUEST_TYPE, "duration_seconds": 180,
                            "peak_bytes": 16777216, "pausable": False, "shared": True}))

            def notified():
                observation = fresh_dispatch()
                if observation and observation["scheduling"].get("notice_message") == notice_id:
                    return observation["scheduling"]

            received = wait_for(notified, "delivery of the fixture's exact grant", timeout=30)
            require(len(delivered) == 1 and delivered[0]["source_message"] == source
                    and delivered[0]["grant_id"] == received["grant_id"]
                    and delivered[0]["request_id"] == received["request_id"],
                    "The upgraded dispatcher delivered a grant for another request.")
            grant = received["grant_id"]
            check = ('import json, os, sys; scope=json.loads(os.environ["REASONBRAID_MANAGED_HOST_WINDOW"])["cleanup"]; '
                     'assert scope["grant_id"] == sys.argv[1] and scope["state_dir"] == sys.argv[2]')
            outcome = run_json([sys.executable, "-B", "deploy/run_host_grant.py", "--state-dir", state, grant,
                                "--", sys.executable, "-B", "-c", check, grant, state])
            require(outcome["decision"] == "completed" and outcome["departure"]["exit_code"] == 0,
                    "The upgraded launcher did not supply the exact cleanup binding and complete.")

            def released():
                receipt = run_json([*operator, "status", "--request", received["request_id"]])
                return receipt if receipt["request"]["state"] == "released" else None

            receipt = wait_for(released, "dispatcher release of the completed grant", timeout=30)
            require(receipt["request"]["grant_id"] == grant and receipt["launch_recovery"] == outcome["departure"],
                    "The dispatcher released a different grant or changed its departure evidence.")
        require_unregistered(helper, prepared)
        require(run_json([helper, "health", "dispatcher"])["dispatcher"]["writer_active"] is False,
                "The fixture dispatcher retained the queue after foreground cleanup.")
    print("The named pressure and dispatcher used schema 14, delivered the exact grant and released its verified workload.")


def restore_mailbox(fixtures, rb, worktree, state, alias, box):
    require(type(box["port"]) is int and 0 < box["port"] <= 65535, "The fixture mailbox port is invalid.")
    for field, kind in (("principal", "rol"), ("sender", "rol"), ("tenant", "ten")):
        prefix, _, identity = box[field].partition("_")
        require(prefix == kind and str(UUID(identity)) == identity, "A fixture mailbox identity is invalid.")
    origin, _, _ = fixtures.enter_context(mailbox_fixture(box["principal"], box["sender"], enrollment=(alias, box["tenant"]),
                                                         port=box["port"]))
    cli, env = fixture_cli(rb, worktree, state)
    health = json.loads(cli("listener", "health", "--as", alias, "--server", origin))
    require(health["binding"] == box["binding"], "A saved fixture mailbox binding changed.")
    inbox = json.loads(cli("inbox", "--as", alias, "--server", origin, "--json"))
    require(inbox["messages"] == [], "A restored fixture mailbox must start with an empty inbox.")
    return cli, env


def verify_fixture_scope(relative, helper, records, approvals):
    queue, registry, mailbox = (relative / part for part in ("queue", "registry", "mailbox"))
    config = json.loads((helper.parents[1] / "Resources/pressure.json").read_bytes())
    dispatcher = config["dispatcherArguments"]
    expected_dispatcher = [
        "--rb-path", "target/debug/rb", "--mailbox", COORDINATOR_NAME,
        "--mailbox-state-dir", mailbox.as_posix(), "--binding", records["coordinator"]["binding"],
        "--allow-role", records["peer"]["principal"], f"--ownership-state-dir={registry}", "--if-ownership-state",
    ]
    require(config["queue"] == queue.as_posix() and config["maximumUsedPercent"] == 84
            and dispatcher[:-1] == expected_dispatcher and re.fullmatch(r"[a-f0-9]{64}", dispatcher[-1]),
            "The prepared app does not select this fixture's coordinator and mailbox.")
    require(config["fleetArguments"] == [
        f"--fleet-file={relative / 'approved.json'}", f"--report-file={relative / 'fleet.jsonl'}",
        f"--ownership-state-dir={registry}", f"--if-registry={dispatcher[-1]}",
        f"--workspace-parent={relative}", "--interval=0.5",
    ], "The prepared app does not select this fixture's fleet.")
    identity = run_json([sys.executable, "-B", ROOT / "deploy/supervise_mailboxes.py", "--worktree", "--ownership-worktree-id"],
                        cwd=ROOT / relative / "peer")["worktree_id"]
    require(approvals == {"worktrees": [{"worktree_id": identity, "saved_state_dir": ".mailbox/cli",
                                        "report_file": ".mailbox/watcher.jsonl"}]},
            "The fleet approval does not select the single synthetic worktree.")
    return queue.as_posix(), registry.as_posix()


def check_prepared(relative, *, native=False):
    require(relative.parent == Path("target") and relative.name.startswith("named-macos-host."),
            "Select the repository-relative diagnostic directory from the original fixture.")
    with Directory.root() as root, root.walk(relative.as_posix(), private=True) as fixture:
        prepared = json.loads(fixture.read_file("app.json", maximum=8192))
        records = json.loads(fixture.read_file("fixture.json", maximum=8192))
        approvals = json.loads(fixture.read_file("approved.json", maximum=8192))
    work = ROOT / relative
    peer = work / "peer"
    rb = ROOT / "target/debug/rb"
    helper = verify_definition(prepared)
    queue, registry = verify_fixture_scope(relative, helper, records, approvals)
    require_unregistered(helper, prepared)
    with ExitStack() as fixtures:
        restore_mailbox(fixtures, rb, ROOT, work / "mailbox", COORDINATOR_NAME, records["coordinator"])
        peer_cli, env = restore_mailbox(fixtures, rb, peer, peer / ".mailbox/cli", PEER_NAME, records["peer"])
        try:
            if native:
                exercise(helper, work, queue, registry, peer_cli, records["peer"]["binding"], env, prepared=prepared)
        finally:
            require_unregistered(helper, prepared)
    if native:
        print("All three native fixture jobs recovered independently and their exact labels are absent.")
    else:
        print("The original app and both saved loopback mailboxes verified without native registration.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare-only", action="store_true", help="retain a fixture without starting services")
    mode.add_argument("--check-prepared", type=Path, help="verify the original checkout-relative fixture")
    mode.add_argument("--native-prepared", type=Path, help="temporarily register, restart and remove the three exact fixture jobs")
    mode.add_argument("--cleanup-queue", action="store_true", help="exercise the named coordinator on an upgraded fixture queue")
    args = parser.parse_args()
    require(sys.platform == "darwin" and os.geteuid() != 0, "Run the named host fixture in the non-root macOS account.")
    os.umask(0o077)
    if args.check_prepared is not None:
        check_prepared(args.check_prepared)
        return
    if args.native_prepared is not None:
        check_prepared(args.native_prepared, native=True)
        return
    work = local_directory(ROOT, "target")
    fixture = Path(mkdtemp(prefix="named-macos-host.", dir=work))
    print(f"Probe diagnostics: {fixture.relative_to(ROOT)}", flush=True)
    if args.cleanup_queue:
        probe_cleanup_queue(fixture)
    else:
        probe(fixture, prepare_only=args.prepare_only)


if __name__ == "__main__":
    main()
