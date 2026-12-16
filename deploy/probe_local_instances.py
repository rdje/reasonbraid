#!/usr/bin/env python3
"""Verify automatic retained instance allocation and independent lifecycle."""

import argparse
from contextlib import contextmanager, ExitStack
from datetime import datetime, timedelta
import fcntl
import json
import os
from pathlib import Path
import re
import shutil
import signal
import socket
import stat
import subprocess
from tempfile import mkdtemp
from threading import Event

from probe_claude_cli_mailbox_wake import ROLE, probe as probe_claude
from probe_claude_mailbox_wake import (
    prepare_claude_fixture, provider_fixture as claude_provider, provider_request, run_claude_fixture,
)
from probe_codex_mailbox_wake import (
    accepts_connections as codex_connections, app_server, isolate_codex, managed_daemon_probe,
    prepare_probe as prepare_codex, provider_fixture as codex_provider,
)
from probe_multi_peer_mailbox import RB, ROOT, Peer, local_directory, require, send_message, settle_message, wait_for
from request_local_reload import reload_control, require_private


def listening(port):
    with socket.socket() as connection:
        connection.settimeout(0.5)
        return connection.connect_ex(("127.0.0.1", port)) == 0


def listed():
    result = subprocess.run([RB, "instance", "list", "--json"], cwd=ROOT, capture_output=True,
                            text=True, timeout=15)
    require(result.returncode == 0, f"Could not list local instances. {result.stderr.strip()}")
    return {entry["port"]: entry for entry in json.loads(result.stdout)["instances"]}


def verify_listing(instance, listings):
    port, pg_port, _, onboarding, _ = instance
    require(listings.get(port) == {
        "server": f"http://127.0.0.1:{port}",
        "port": port,
        "pg_port": pg_port,
        "tenant_id": onboarding.split("=")[-1],
        "onboarding_url": onboarding,
    }, "The instance list did not show the exact serving tenant and onboarding URL")


def verify_selected_status(instance, state):
    port = instance[0]
    snapshot = json.loads(subprocess.check_output(
        [RB, "instance", "status", str(port), "--json"], cwd=ROOT, text=True, timeout=15,
    ))
    require(snapshot["port"] == port and snapshot["state"] == state,
            f"Instance status did not report port {port} as {state}")
    require(datetime.fromisoformat(snapshot["observed_at"]).utcoffset() == timedelta(0),
            "The instance observation timestamp was not in UTC")
    if state == "serving":
        verify_listing(instance, {port: snapshot["instance"]})
    else:
        require(snapshot["instance"] is None, "Unverified status exposed serving instance details")


def stop_instance(port, *, missing=False):
    result = subprocess.run([RB, "instance", "stop", str(port)], cwd=ROOT, capture_output=True,
                            text=True, timeout=100)
    if missing:
        require(result.returncode != 0 and "No running retained ReasonBraid instance" in result.stderr,
                "A stop request accepted an unrelated service")
    else:
        require(result.returncode == 0 and "ReasonBraid stopped." in result.stdout,
                f"The stop command did not confirm shutdown. {result.stderr.strip()}")


def verify_unconfirmed_stop(instance):
    port, pg_port, pid, _, _ = instance
    runtime = reload_control(str(port)).parent
    attachment = runtime / "mailbox-attachments.lock"
    require_private(attachment, stat.S_ISREG)
    launcher = process_fingerprint(pid)
    require(launcher, "The launcher was absent before the unconfirmed shutdown control")
    with attachment.open("rb") as lease:
        fcntl.flock(lease, fcntl.LOCK_SH | fcntl.LOCK_NB)
        result = subprocess.run([RB, "instance", "stop", str(port)], cwd=ROOT, capture_output=True,
                                text=True, timeout=40)
        require(result.returncode != 0 and "could not confirm shutdown" in result.stderr,
                f"The stop did not report the outstanding attachment. {result.stderr.strip()}")
        require(attachment.is_file() and not listening(port) and not listening(pg_port),
                "An unconfirmed stop must retain diagnostics and retire its two ports")
    wait_for(lambda: process_fingerprint(pid) != launcher, "the unconfirmed launcher to exit")
    require_private(runtime, stat.S_ISDIR)
    shutil.rmtree(runtime)


def listener_status(peer, alias):
    return json.loads(peer.mailbox("listener", "status", "--as", alias, "--stream", "--owner"))


def ready_registration(peer, alias, *, attached=False):
    status = listener_status(peer, alias)
    if (status["stream"] == "ready" and status["owned"] and status["managed"]
            and (not attached or status.get("instance_attachment") == "attached")):
        return status["owner"]["worker"]["registration"]
    return None


def stop_binding(peer, alias):
    peer.mailbox("listener", "stop", "--as", alias)

    def stopped():
        status = listener_status(peer, alias)
        return not status["owned"] and "supervisor_gap" not in status

    wait_for(stopped, f"the {alias} listener and supervisor to stop")


def process_fingerprint(pid):
    observed = subprocess.run(["ps", "-p", str(pid), "-o", "lstart="],
                              capture_output=True, text=True, timeout=3)
    return observed.stdout if observed.returncode == 0 else None


def process_rows():
    result = subprocess.check_output(["ps", "-ax", "-o", "pid=", "-o", "ppid=", "-o", "command="],
                                     text=True, timeout=3)
    return [(int(pid), int(parent), command) for pid, parent, command in
            (line.split(maxsplit=2) for line in result.splitlines())]


def server_processes(service, processes):
    port, _, launcher, *_ = service
    runtime = reload_control(str(port)).parent
    wrappers = [pid for pid, parent, command in processes if parent == launcher
                and f"deploy/run_local_server.py {runtime / 'launcher-lifetime'} " in command]
    require(len(wrappers) == 1, "The selected launcher did not have one exact server wrapper")
    servers = [pid for pid, parent, command in processes if parent == wrappers[0]
               and command.startswith(f"{runtime / 'rb-server'} ")]
    require(len(servers) == 1, "The selected wrapper did not own its exact serving binary")
    return wrappers[0], servers[0]


@contextmanager
def temporarily_suspend_server(service):
    _, server = server_processes(service, process_rows())
    started = process_fingerprint(server)
    require(started, "The fixture server was absent before the transport interruption")
    os.kill(server, signal.SIGSTOP)
    try:
        yield
    finally:
        if process_fingerprint(server) == started:
            os.kill(server, signal.SIGCONT)


def connecting_registration(peer):
    status = listener_status(peer, peer.name)
    if status["owned"] and status["managed"] and status["stream"] in {"connecting", "reconnecting"}:
        return status["owner"]["worker"]["registration"]
    return None


def reap_direct_listener(listener):
    if listener.poll() is None:
        listener.terminate()
        try:
            listener.wait(timeout=10)
        except subprocess.TimeoutExpired:
            listener.kill()
            listener.wait(timeout=5)


def receive_on_binding(peer, alias, sender, delivery):
    message_id, body = delivery
    messages = json.loads(peer.mailbox("wait", "--as", alias, "--until-mail", "--json"))["messages"]
    require([(item["message_id"], item["sender_id"], item["body"]) for item in messages]
            == [(message_id, sender.role_id, body)], f"The wrong notification reached {alias}")
    acknowledgement = json.loads(peer.mailbox("ack", message_id, "--as", alias, "--json"))
    require(acknowledgement["message_id"] == message_id and not acknowledgement["replayed"],
            f"{alias} did not first acknowledge its exact message")


def verify_parallel_bindings(first, second):
    work = Path(mkdtemp(prefix="peer-instances-", dir=local_directory(ROOT, "target")))
    with ExitStack() as listeners:
        peer = Peer(work, "shared-peer", first[3])
        first_sender = Peer(work, "first-sender", first[3])
        second_sender = Peer(work, "second-sender", second[3])
        second_origin, _, second_tenant = second[3].partition("/onboarding?tenant_id=")
        second_state = f".project-data/reasonbraid-local/{second[0]}/cli"
        mirror = json.loads(subprocess.check_output(
            [RB, "--server", second_origin, "enroll", "role", peer.name, "--tenant", second_tenant, "--json"],
            cwd=ROOT, env=dict(os.environ, REASONBRAID_CLI_STATE=second_state),
            text=True, timeout=15,
        ))
        alternate = "shared-peer-second"
        require(peer.role_id != mirror["principal_id"], "The peer roles shared an identity across instances")
        peer.mailbox("connect", second[3], "--as", alternate, "--save-only",
                     payload=f'{mirror["principal_id"]}\n')
        saved = json.loads(peer.mailbox("listener", "saved-roles"))["roles"]
        require(set(saved) == {peer.name, alternate}, "The original saved connection was lost")
        peer.mailbox("inbox", "--as", alternate, "--server", peer.origin, "--json", failure=True)

        registrations = {}
        for alias in (peer.name, alternate):
            listeners.callback(stop_binding, peer, alias)
            peer.mailbox("listener", "start", "--as", alias)
            registrations[alias] = wait_for(lambda: ready_registration(peer, alias),
                                            f"the {alias} listener to become ready")
        require(registrations[peer.name] != registrations[alternate],
                "The two saved connections shared a listener registration")

        first_delivery = send_message(first_sender, peer, body="Verify the specification in the first instance.")
        second_delivery = send_message(second_sender, peer, body="Review the generated model in the second instance.")
        for alias, sender, delivery in ((peer.name, first_sender, first_delivery),
                                        (alternate, second_sender, second_delivery)):
            receive_on_binding(peer, alias, sender, delivery)
            reply = f"The review for {alias} is complete."
            receipt = json.loads(peer.mailbox("reply", delivery[0], reply, "--as", alias, "--json"))
            settle_message(sender, (receipt["message_id"], reply), None)

        stop_binding(peer, peer.name)
        remaining = send_message(second_sender, peer, body="The second connection is still needed.")
        receive_on_binding(peer, alternate, second_sender, remaining)
        require(ready_registration(peer, alternate) == registrations[alternate],
                "Stopping the first listener changed the second listener")

        direct_stderr = work / "direct-mailbox-listener.stderr"
        with temporarily_suspend_server(first), direct_stderr.open("wb") as diagnostics:
            verify_selected_status(first, "unavailable")
            verify_selected_status(second, "serving")
            direct = subprocess.Popen(
                [RB, "mailbox", "listener", "run", "--as", first_sender.name],
                cwd=first_sender.workspace, env=first_sender.env,
                stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=diagnostics,
            )
            listeners.callback(reap_direct_listener, direct)
            peer.mailbox("listener", "start", "--as", peer.name)
            during = [wait_for(lambda: connecting_registration(binding),
                               f"{binding.name} to register while the instance cannot answer identity")
                      for binding in (peer, first_sender)]
        after = [wait_for(lambda: ready_registration(binding, binding.name, attached=True),
                          f"{binding.name} to resume streaming and attach its original listener")
                 for binding in (peer, first_sender)]
        require(after == during, "The identity interruption replaced a listener registration")
        verify_selected_status(first, "serving")
        caught_up = send_message(first_sender, peer, body="The first instance has returned from its outage.")
        receive_on_binding(peer, peer.name, first_sender, caught_up)
        worker = listener_status(peer, peer.name)["owner"]["worker"]["pid"]
        supervisor = int(subprocess.check_output(
            ["ps", "-p", str(worker), "-o", "ppid="], text=True, timeout=3,
        ))
        processes = {name: (pid, process_fingerprint(pid)) for name, pid in (
            ("worker", worker), ("supervisor", supervisor), ("direct listener", direct.pid),
        )}
        supervisor_command = subprocess.check_output(
            ["ps", "-p", str(supervisor), "-o", "command="], text=True, timeout=3,
        )
        require(all(identity for _, identity in processes.values())
                and "mailbox listener supervise" in supervisor_command,
                "The first instance did not have an exact managed worker and its supervisor")
        queued = send_message(first_sender, peer, body="Read this after the first instance restarts.")
        launcher = process_fingerprint(first[2])
        require(launcher, "The first instance's launcher departed before the stop request")
        with temporarily_suspend_server(first):
            stop_instance(first[0])
        wait_for(lambda: process_fingerprint(first[2]) != launcher,
                 "the first instance's launcher to exit")
        surviving = send_message(second_sender, peer, body="The first instance shut down.")
        receive_on_binding(peer, alternate, second_sender, surviving)
        require(ready_registration(peer, alternate) == registrations[alternate],
                "Stopping the first instance changed the second listener")
        try:
            wait_for(lambda: direct.poll() is not None
                     and all(process_fingerprint(pid) != expected for pid, expected in processes.values()),
                     "the stopped instance's direct listener, peer worker, and supervisor to exit", timeout=10)
        except RuntimeError as error:
            survivors = {}
            for name, (pid, expected) in processes.items():
                if process_fingerprint(pid) == expected:
                    state = subprocess.run(["ps", "-p", str(pid), "-o", "stat="],
                                           capture_output=True, text=True, timeout=3)
                    survivors[name] = {"pid": pid, "state": state.stdout.strip()}
            raise RuntimeError(f"{error}. Direct exit: {direct.poll()}. Observed survivors: {survivors}") from error
        exit_code = direct.wait(timeout=3)
        require(exit_code == 0,
                f"The direct mailbox listener exited with {exit_code}. "
                f"{direct_stderr.read_text(errors='replace').strip()}")
        stopped = listener_status(peer, peer.name)
        require(not stopped["owned"] and "instance_attachment" not in stopped,
                "A stopped listener retained an active owner or attachment observation")
    return work, peer, first_sender, queued


@contextmanager
def instance(*, restart=None, unconfirmed=False, start_options=()):
    environment = dict(os.environ)
    environment.pop("REASONBRAID_LOCAL_HOST_APP", None)
    if restart is None:
        command = [RB, "instance", "start", *start_options]
    else:
        port, pg_port = restart
        environment.update(REASONBRAID_LOCAL_PORT=str(port), REASONBRAID_LOCAL_PG_PORT=str(pg_port))
        command = ["python3", "-B", "deploy/start_local_service.py"]
    result = subprocess.run(command, cwd=ROOT, env=environment, capture_output=True, text=True, timeout=85)
    require(result.returncode == 0, f"Could not start the private instance. {result.stderr.strip()}")
    onboarding = re.search(r"^http://127\.0\.0\.1:(\d+)/onboarding\?tenant_id=ten_\S+$",
                           result.stdout, re.MULTILINE)
    log = re.search(r"^Service log is at (\.project-data/reasonbraid-local/\d+/service/run-[a-zA-Z0-9_]+/service\.log)\.$",
                    result.stdout, re.MULTILINE)
    require(onboarding and log, "The launcher did not report its private instance and log")
    port = int(onboarding[1])
    log_path = ROOT / log[1]
    store = ROOT / ".project-data/reasonbraid-local" / str(port)
    require(log_path.resolve() == log_path and log_path.is_relative_to(store),
            "The launcher reported an unrelated service log")
    pid = int(log_path.with_name("supervisor.pid").read_text())
    process_query = ["ps", "-p", str(pid), "-o", "lstart=", "-o", "command="]
    command_line = subprocess.check_output(process_query, text=True)
    launched = re.search(rf"scripts/dev\.sh --prebuilt --retain-data --port {port} --pg-port (\d+)\s*$",
                         command_line)
    require(launched and os.getpgid(pid) == pid, "The instance does not have the recorded supervisor")
    pg_port = int(launched[1])
    log_bytes = log_path.read_text()
    try:
        require(port != pg_port and listening(port) and listening(pg_port),
                "The instance did not bind two separate live ports")
        yield port, pg_port, pid, onboarding[0], log_bytes
    finally:
        stop_notice = ("ReasonBraid could not confirm departure of its attached mailbox processes."
                       if unconfirmed else "ReasonBraid stopped.")
        current = subprocess.run(process_query, capture_output=True, text=True)
        if current.returncode == 0 and stop_notice not in log_path.read_text():
            require(current.stdout == command_line, "The original supervisor's process ID was reused")
            os.kill(pid, signal.SIGTERM)
        wait_for(lambda: not listening(port) and not listening(pg_port)
                 and stop_notice in log_path.read_text(),
                 f"the retained instance on {port} to stop", timeout=25)


def remove_fixture_store(service):
    port, pg_port, *_ = service
    require(not listening(port) and not listening(pg_port), "A fixture stayed live after shutdown")
    store = ROOT / ".project-data/reasonbraid-local" / str(port)
    require_private(store, stat.S_ISDIR)
    require(store.resolve() == store, "The retired fixture's storage changed")
    shutil.rmtree(store)


@contextmanager
def reserved_fixture_port():
    for _ in range(32):
        with socket.socket() as held:
            held.bind(("127.0.0.1", 0))
            port = held.getsockname()[1]
            if not os.path.lexists(ROOT / ".project-data/reasonbraid-local" / str(port)):
                yield port
                return
    raise RuntimeError("Could not reserve a fixture port with no retained store")


def refuse_start(options, reason):
    result = subprocess.run([RB, "instance", "start", *options], cwd=ROOT, capture_output=True,
                            text=True, timeout=15)
    require(result.returncode != 0 and reason in result.stderr,
            f"The requested options were not refused as expected. {result.stderr.strip()}")


def exercise_configured_ports():
    with reserved_fixture_port() as port, reserved_fixture_port() as pg_port:
        server = ("--port", str(port))
        database = ("--pg-port", str(pg_port))
        refuse_start(server + ("--pg-port", str(port)), "need different ports")
        refuse_start(("--port", "0"), "invalid value")
        refuse_start(("--pg-port", "65536"), "invalid value")
        refuse_start(server, f"ReasonBraid port {port} is unavailable")
        refuse_start(database, f"PostgreSQL port {pg_port} is unavailable")
        missing = subprocess.run([RB, "instance", "status", str(port), "--json"],
                                 cwd=ROOT, capture_output=True, text=True, timeout=15)
        require(missing.returncode != 0 and not missing.stdout
                and f"No retained ReasonBraid instance on port {port}" in missing.stderr,
                "A port with no retained instance did not return the expected status error")
        require(not os.path.lexists(ROOT / ".project-data/reasonbraid-local" / str(port)),
                "A refused start created a retained store")

    with instance(start_options=server + database) as fixed:
        require(fixed[:2] == (port, pg_port), "The instance changed an explicitly requested port")
        verify_listing(fixed, listed())
        state = ROOT / ".project-data/reasonbraid-local" / str(port) / "cli/state.json"
        saved = state.read_bytes()
        stop_instance(port)
    refuse_start(server, f"port {port} already names a retained instance")
    require(state.read_bytes() == saved and port not in listed(),
            "The refused port reused or changed a stopped instance")
    remove_fixture_store(fixed)

    with reserved_fixture_port() as server_port:
        pass
    with instance(start_options=("--port", str(server_port))) as server_only:
        require(server_only[0] == server_port, "The instance changed the requested ReasonBraid port")
        # Pick a free database port while both ports of the first instance
        # are live, and keep that instance alive while opening the second.
        with reserved_fixture_port() as database_port:
            pass
        with instance(start_options=("--pg-port", str(database_port))) as database_only:
            require(database_only[1] == database_port, "The instance changed the requested PostgreSQL port")
            require(len({*server_only[:2], *database_only[:2]}) == 4,
                    "The automatic selections shared a live or explicitly requested port")
            inventory = listed()
            verify_listing(server_only, inventory)
            verify_listing(database_only, inventory)
            stop_instance(database_only[0])
        verify_listing(server_only, listed())
    remove_fixture_store(server_only)
    remove_fixture_store(database_only)
    print("New instances honored both requested ports and either requested port with the other automatic.")
    print("Invalid, equal, occupied and retained-store port requests were refused and left the sibling independent.")


def exercise():
    with socket.socket() as held, socket.socket() as database:
        held.bind(("127.0.0.1", 0))
        database.bind(("127.0.0.1", 0))
        port = str(held.getsockname()[1])
        blocked = subprocess.run(
            ["bash", "scripts/dev.sh", "--prebuilt", "--retain-data",
             "--port", port, "--pg-port", str(database.getsockname()[1])],
            cwd=ROOT, capture_output=True, text=True, timeout=15,
        )
        require(blocked.returncode == os.EX_TEMPFAIL and f"could not open port {port}" in blocked.stderr,
                "The retained launcher did not identify a confirmed port collision")

    with ExitStack() as running:
        with instance() as first:
            second = running.enter_context(instance())
            require(len({*first[:2], *second[:2]}) == 4 and first[2] != second[2],
                    "Independent instances shared a port or supervisor")
            require(first[3].split("=")[-1] != second[3].split("=")[-1],
                    "An automatic start reused the other instance's tenant")
            listings = listed()
            verify_listing(first, listings)
            verify_listing(second, listings)
            verify_selected_status(first, "serving")
            verify_selected_status(second, "serving")
            human = subprocess.check_output([RB, "instance", "list"], cwd=ROOT, text=True, timeout=15)
            require(first[3] in human and second[3] in human, "The text view omitted a peer onboarding link")
            status_text = subprocess.check_output([RB, "instance", "status", str(first[0])],
                                                  cwd=ROOT, text=True, timeout=15)
            require("is serving" in status_text and first[3] in status_text and second[3] not in status_text,
                    "The selected status text did not identify only the original instance")
            reload = subprocess.run(["python3", "-B", "deploy/request_local_reload.py"], cwd=ROOT,
                                    env=dict(os.environ, REASONBRAID_LOCAL_PORT=str(first[0])),
                                    capture_output=True, text=True, timeout=65)
            require(reload.returncode == 0 and "already serving" in reload.stdout,
                    f"The existing reload request no longer works. {reload.stderr.strip()}")
            work, peer, sender, queued = verify_parallel_bindings(first, second)
        require(listening(second[0]) and listening(second[1]) and os.getpgid(second[2]) == second[2],
                "Stopping the first instance affected the second")
        with socket.socket() as other:
            other.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            other.bind(("127.0.0.1", first[0]))
            other.listen()
            listings = listed()
            require(first[0] not in listings, "An unrelated listener revived a stopped instance record")
            verify_listing(second, listings)
            verify_selected_status(first, "inactive")
            verify_selected_status(second, "serving")
            stop_instance(first[0], missing=True)
            require(listening(first[0]), "A refused stop affected an unrelated listener")
        with instance(restart=first[:2], unconfirmed=True) as recovered:
            require(recovered[3] == first[3] and "Reused the local database." in recovered[4],
                    "Restart changed the original retained database or tenant")
            require(listening(second[0]) and listening(second[1]), "Restart affected the second instance")
            verify_listing(recovered, listed())
            verify_selected_status(recovered, "serving")
            receive_on_binding(peer, peer.name, sender, queued)
            verify_unconfirmed_stop(recovered)
            verify_listing(second, listed())
    listings = listed()
    require(all(instance[0] not in listings for instance in (first, second)),
            "The live inventory retained a stopped fixture")
    for service in (first, second):
        verify_selected_status(service, "inactive")
        remove_fixture_store(service)
    shutil.rmtree(work)
    print("Two automatic starts used four different ports and two supervisor groups.")
    print("Both onboarding links appeared in the live inventory. An unrelated listener on a stopped port was excluded.")
    print("Selected instance status followed serving, unavailable, inactive and retained return across two instances.")
    print("One peer exchanged exact mail on two independent listeners with the same enrollment name.")
    print("The late listeners kept their registrations after the identity outage and exited when their unavailable instance stopped.")
    print("The sibling instance kept delivering on its original registration through shutdown.")
    print("The stop command refused an unrelated listener. The original tenant and queued mail survived restart.")
    print("An outstanding attachment returned a bounded, unconfirmed stop while the sibling stayed available.")


def exercise_claude_shutdown():
    claude = shutil.which("claude")
    require(claude, "Install Claude Code to run the stock shutdown control")
    work = Path(mkdtemp(prefix="peer-claude-stop-", dir=local_directory(ROOT, "target")))
    native = work / "native"
    native.mkdir(mode=0o700)
    independent = work / "independent"
    independent.mkdir(mode=0o700)
    history = Event()
    with instance() as primary, instance() as secondary:
        receiver = Peer(work, ROLE, primary[3])
        sender = Peer(work, "claude-sender", primary[3])
        survivor = Peer(work, "sibling-recipient", secondary[3])
        correspondent = Peer(work, "sibling-sender", secondary[3])
        survivor.mailbox("listener", "start", "--as", survivor.name)
        try:
            registration = wait_for(survivor.ready, "the sibling instance's listener")

            with (claude_provider() as (independent_port, independent_requests, _, _),
                  run_claude_fixture(*prepare_claude_fixture(claude, independent, independent_port)) as session,
                  claude_provider(resumed_history=history) as (port, requests, _, _)):
                session.control("initialize")

                def ordinary_turn(prompt):
                    session.prompt(prompt)
                    provider_request(independent_requests, "ordinary")
                    result = session.wait_frame(lambda item: item.get("type") == "result")
                    require(result.get("subtype") == "success", "The unrelated native session could not work")

                ordinary_turn("Initial ordinary prompt")
                independent_process = process_fingerprint(session.process.pid)
                require(independent_process, "The unrelated session departed before the stop")

                def stop_with_recovery_active(native_pid):
                    recovery = int(subprocess.check_output(["ps", "-p", str(native_pid), "-o", "ppid="],
                                                           text=True, timeout=3))
                    command = subprocess.check_output(["ps", "-p", str(recovery), "-o", "command="],
                                                      text=True, timeout=3)
                    require("mailbox listener claude-recover" in command and "--managed-grant" in command,
                            "Claude Code did not belong to the exact managed recovery wrapper")
                    processes = {pid: process_fingerprint(pid) for pid in (recovery, native_pid)}
                    require(all(processes.values()), "Recovery departed before the instance stop")
                    stop_instance(primary[0])
                    delivery = send_message(correspondent, survivor, body="Keep this sibling instance active.")
                    settle_message(survivor, delivery, None)
                    require(survivor.ready() == registration, "The sibling changed mailbox listeners")
                    wait_for(lambda: all(process_fingerprint(pid) != started for pid, started in processes.items()),
                             "the selected instance's recovered Claude process and wrapper to exit", timeout=6)
                    require(process_fingerprint(session.process.pid) == independent_process,
                            "Instance shutdown affected an independently started native owner")
                    ordinary_turn("Ordinary recovery")

                probe_claude(native, claude, RB, port, receiver.origin, receiver.role_id, sender.role_id,
                             requests, history, lambda: send_message(sender, receiver)[0], "managed",
                             tenant=receiver.tenant_id, stop_instance=stop_with_recovery_active)
        finally:
            survivor.stop()
    for port, *_ in (primary, secondary):
        store = ROOT / ".project-data/reasonbraid-local" / str(port)
        require_private(store, stat.S_ISDIR)
        shutil.rmtree(store)
    shutil.rmtree(work)
    print("The same native Claude session survived mailbox worker replacement and departed with its exact instance.")
    print("The sibling mailbox and original independently launched Claude process kept working.")


def exercise_codex_shutdown():
    codex = shutil.which("codex")
    require(codex, "Install Codex to run the stock daemon shutdown control")
    codex = Path(codex).resolve()
    work = Path(mkdtemp(prefix="cx-stop-", dir=local_directory(ROOT, "target")))
    native = work / "native"
    independent = work / "independent"
    for path in (native, independent):
        path.mkdir(mode=0o700)
    independent_workspace = independent / "workspace"
    independent_workspace.mkdir(mode=0o700)
    with instance() as primary, instance() as secondary:
        receiver = Peer(work, "wake-probe", primary[3])
        sender = Peer(work, "codex-sender", primary[3])
        survivor = Peer(work, "sibling-recipient", secondary[3])
        correspondent = Peer(work, "sibling-sender", secondary[3])
        survivor.mailbox("listener", "start", "--as", survivor.name)
        try:
            registration = wait_for(survivor.ready, "the sibling instance's listener")
            with codex_provider() as (independent_port, _), codex_provider() as (port, requests):
                separate_env = isolate_codex(independent, independent_port)
                endpoint = independent / "s"
                with app_server(codex, separate_env, independent, endpoint, "independent") as daemon:
                    grant, env = prepare_codex(codex, native, port, receiver.origin, receiver.role_id, sender.role_id,
                                               tenant=receiver.tenant_id)

                    def stop_with_daemon_active(pid):
                        require(pid != daemon.pid, "The managed and independent App Servers shared a process")
                        owner = int(subprocess.check_output(["ps", "-p", str(pid), "-o", "ppid="],
                                                           text=True, timeout=3))
                        command = subprocess.check_output(["ps", "-p", str(owner), "-o", "command="],
                                                          text=True, timeout=3)
                        require("codex-instance-daemon" in command, "The stock daemon has no instance wrapper")
                        started = process_fingerprint(owner)
                        stop_instance(primary[0])
                        wait_for(lambda: process_fingerprint(owner) != started, "the daemon's instance wrapper to exit")

                    managed_daemon_probe(codex, str(RB), native, grant, env, requests,
                                         lambda: send_message(sender, receiver)[0],
                                         stop_instance=stop_with_daemon_active)
                    delivery = send_message(correspondent, survivor, body="The sibling instance can still deliver.")
                    settle_message(survivor, delivery, None)
                    require(survivor.ready() == registration, "The sibling changed mailbox listeners")
                    require(daemon.poll() is None and codex_connections(endpoint), "The independent Codex App Server stopped")
                    result = subprocess.run(
                        [codex, "exec", "--remote", f"unix://{endpoint}", "--json", "synthetic baseline"],
                        cwd=independent_workspace, env=separate_env, stdin=subprocess.DEVNULL, capture_output=True,
                        text=True, timeout=25,
                    )
                    require(result.returncode == 0, f"The independent Codex daemon could not work. {result.stderr}")
        finally:
            survivor.stop()
    for port, *_ in (primary, secondary):
        store = ROOT / ".project-data/reasonbraid-local" / str(port)
        require_private(store, stat.S_ISDIR)
        shutil.rmtree(store)
    shutil.rmtree(work)
    print("The selected Codex daemon survived worker replacement and departed with its exact instance.")
    print("The sibling mailbox and independently launched Codex App Server kept working.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--configured-ports", action="store_true", help="exercise explicit or mixed port choices")
    mode.add_argument("--claude-shutdown", action="store_true", help="exercise stock Claude recovery at instance shutdown")
    mode.add_argument("--codex-shutdown", action="store_true", help="exercise stock Codex daemon recovery at instance shutdown")
    options = parser.parse_args()
    if options.configured_ports:
        exercise_configured_ports()
    elif options.claude_shutdown:
        exercise_claude_shutdown()
    elif options.codex_shutdown:
        exercise_codex_shutdown()
    else:
        exercise()
        exercise_configured_ports()
