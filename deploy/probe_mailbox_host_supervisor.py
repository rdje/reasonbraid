#!/usr/bin/env python3
"""Exercise host catalog recovery with the rebuilt CLI and a loopback mailbox."""

import argparse
from contextlib import ExitStack, contextmanager, redirect_stdout
import fcntl
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, HTTPServer
from io import StringIO
import json
import os
from pathlib import Path
import plistlib
import pwd
import re
import shutil
import stat
import subprocess
import sys
from tempfile import mkdtemp
from threading import Thread
from time import monotonic_ns
from unittest.mock import patch
from urllib.parse import urlsplit
from uuid import uuid4

from probe_codex_mailbox_wake import ROOT, local_directory, mailbox_fixture, require, timestamp
from probe_pi_listener_exit import wait_for, write_json
from supervise_mailboxes import (main as supervisor_main, read_catalog_report, report_destination,
                                 session_lifecycle_evidence, supervise)
from harness_private_store import Directory
from mailbox_compliance_state import LEDGER, LOCK, publish_state, record_observations
from mailbox_host_ownership import (claim_mailbox_owner, mailbox_owner, open_ownership_store, owner_bytes,
                                    ownership_fingerprints, store_owners, wake_observation_name)
from mailbox_worktree import current_worktree, require_ignored_paths


FIXTURE_WORKER = "00000000-0000-4000-8000-000000000001"


def fixture_stream(binding):
    return {"owned": True, "managed": True, "stream": "ready",
            "owner": {"binding": binding, "worker": {"registration": FIXTURE_WORKER}}}


def probe_catalog_migration(work):
    scope = {"working_directory": ".", "state_directory": str(work.relative_to(ROOT))}
    approved = "https://approved.invalid/onboarding?tenant_id=fixture-tenant"
    refused = "https://refused.invalid/onboarding?tenant_id=fixture-tenant"
    unavailable = "https://unavailable.invalid/onboarding?tenant_id=fixture-tenant"
    catalog = work / "catalog.json"
    entries = [
        {**scope, "role": "legacy mailbox"},
        {**scope, "role": "wrong server", "onboarding_link": refused},
        {**scope, "role": "offline server", "onboarding_link": unavailable},
        {**scope, "role": "legacy mailbox", "onboarding_link": approved},
        {**scope, "role": "another role"},
    ]
    write_json(catalog, {"enrollments": entries})
    calls = []

    def cli(enrollment, *arguments, worktree=None):
        require("onboarding_link" not in enrollment, "The report context contains the private migration input")
        calls.append(arguments)
        if arguments[-1] == refused:
            return subprocess.CompletedProcess(arguments, 1, "", f"The server could not verify {refused}")
        if arguments[-1] == unavailable:
            raise subprocess.TimeoutExpired(arguments, 15)
        detail = "Mailbox listener is stopped." if arguments[0] == "start" else "Saved the verified server."
        return subprocess.CompletedProcess(arguments, 0, detail, "")

    with patch("supervise_mailboxes.run_mailbox", side_effect=cli):
        reports = read_catalog_report(catalog)["enrollments"]
        require(calls == [
            ("migrate-origin", "--as=legacy mailbox", "--", approved),
            ("start", "--as=legacy mailbox", "--preserve-stop"),
            ("migrate-origin", "--as=wrong server", "--", refused),
            ("migrate-origin", "--as=offline server", "--", unavailable),
            ("start", "--as=another role", "--preserve-stop"),
        ], "The host recovered a role before verification or skipped an independent role")
        require([row["role"] for row in reports] == ["legacy mailbox", "wrong server", "offline server", "another role"]
                and [row["ok"] for row in reports] == [True, False, False, True]
                and reports[0]["detail"] == "Mailbox listener is stopped.", "The migration report lost role outcomes")
        report_text = json.dumps(reports)
        require(all(link not in report_text for link in (approved, refused, unavailable)),
                "The host report disclosed an onboarding link")

        calls.clear()
        write_json(catalog, {"enrollments": [*entries, {**entries[3], "onboarding_link": refused}]})
        try:
            read_catalog_report(catalog)
        except ValueError as error:
            require("only one onboarding link" in str(error) and not calls,
                    "A conflicting onboarding link reached the CLI")
        else:
            raise RuntimeError("The host accepted conflicting onboarding links")

    print("The host verified explicit migrations before recovery, preserved reports and isolated failures.")


def probe_catalog_health(work):
    scope = {"working_directory": ".", "state_directory": str(work.relative_to(ROOT))}
    other_scope = {**scope, "state_directory": f"{scope['state_directory']}/missing"}
    separate_state = work / "SeparateState"
    separate_state.mkdir(mode=0o700)
    removed_state = work / "RemovedState"
    removed_state.mkdir(mode=0o700)
    catalog = work / "catalog.json"
    session = f"codex:{uuid4()}"
    link = "https://approved.invalid/onboarding?tenant_id=fixture-tenant"
    second_alias = "alias with expectation"
    discovered = ["ready", "unknown"]
    ready_binding = sha256(b"ready").hexdigest()
    discovered_digest = sha256(b"pi:other-authorized-session").hexdigest()
    scope_supervision = {}
    scope_lifecycle = {}
    status_result = None
    expected_sessions = {
        "ready": session, "standalone": f"claude:{uuid4()}", "wrong": "kimi:kimi-fixture-session",
        "missing": "pi:pi-fixture-session", "bad response": "dsh:dsh-fixture-session",
        "failed": session, "timeout": session,
        "exited": "pi:departed-fixture-session", "stopping": "pi:stopping-fixture-session",
        "old report": session, "bad lifecycle": session,
    }
    entries = [
        scope, other_scope,
        {**scope, "role": "ready", "native_session": session, "onboarding_link": link},
        *({**scope, "role": role, "native_session": native} for role, native in expected_sessions.items()),
    ]
    write_json(catalog, {"enrollments": entries})
    calls = []

    def cli(enrollment, *arguments, worktree=None, state_identity=None, timeout=None):
        require(not {"onboarding_link", "native_session"} & enrollment.keys(), "Private settings left the catalog context")
        calls.append(arguments)
        if arguments == ("saved-roles",):
            if enrollment == other_scope:
                return subprocess.CompletedProcess(arguments, 1, "", f"Discovery failed for {link}")
            return subprocess.CompletedProcess(arguments, 0, json.dumps({"roles": discovered}), "")
        role = enrollment["role"]
        binding = ready_binding if role == second_alias else sha256(role.encode()).hexdigest()
        if arguments == ("status", "--stream", "--owner", f"--as={role}"):
            if status_result is not None:
                return status_result(arguments, binding)
            return subprocess.CompletedProcess(arguments, 0, json.dumps(fixture_stream(binding)), "")
        expected = ("health", f"--as={role}")
        native = expected_sessions.get(role)
        expected += (f"--expect-native-session={native}" if native is not None else "--expect-enrolled-session",)
        require(arguments == expected, "Inspection changed state or queried the wrong enrollment")
        if role == "failed":
            return subprocess.CompletedProcess(arguments, 1, "", f"Could not inspect {native}")
        if role == "timeout":
            raise subprocess.TimeoutExpired(arguments, 15)
        if enrollment["state_directory"] == str(removed_state.relative_to(ROOT)):
            removed_state.rmdir()
        supervision = {"standalone": "standalone", "exited": "absent"}.get(role, "supervised")
        reply = {
            "binding": binding,
            "supervision": {"state": scope_supervision.get(enrollment["state_directory"], supervision),
                            "worker_registration": FIXTURE_WORKER},
        }
        if role != "old report":
            lifecycle = {
                "exited": "expected_session_exit", "stopping": "retained_stop", "bad lifecycle": ["clear"],
            }
            reply["lifecycle"] = {"state": scope_lifecycle.get(enrollment["state_directory"], lifecycle.get(role, "clear"))}
        if native is not None:
            reply["native_pairing"] = {
                "harness": "pi" if role == "bad response" else native.partition(":")[0],
                "state": {"wrong": "mismatched", "missing": "missing"}.get(role, "matching"),
                "session": native,
            }
        elif role == "ready":
            reply["enrollment_expectation"] = {"state": "verified", "session_digest": discovered_digest}
            reply["native_pairing"] = {"harness": "pi", "state": "matching"}
        else:
            reply["enrollment_expectation"] = {"state": "missing"}
        return subprocess.CompletedProcess(arguments, 0, json.dumps(reply), "")

    def inspect():
        output = StringIO()
        arguments = ["supervise_mailboxes.py", "--catalog", str(catalog.relative_to(ROOT)), "--check-health"]
        with patch.object(sys, "argv", arguments), redirect_stdout(output):
            code = supervisor_main()
        private_values = [link, discovered_digest, *(native.partition(":")[2] for native in expected_sessions.values())]
        require(all(value not in output.getvalue() for value in private_values),
                "Inspection disclosed private catalog settings")
        require("_state_identity" not in output.getvalue(), "Inspection exposed internal state-directory identity")
        return code, json.loads(output.getvalue())

    with patch("supervise_mailboxes.run_mailbox", side_effect=cli):
        code, result = inspect()
        rows = result["enrollments"]
        by_role = {row["role"]: row for row in rows}
        require(code == 1 and [row["role"] for row in rows] == [
            "ready", "unknown", None, "standalone", "wrong", "missing", "bad response", "failed", "timeout",
            "exited", "stopping", "old report", "bad lifecycle",
        ] and [row["role"] for row in rows if row["ok"]] == ["ready"],
                "Health inspection lost an enrollment or accepted incomplete evidence")
        require([by_role[role]["native_pairing"]["state"] for role in ("ready", "unknown", "standalone", "wrong", "missing")]
                == ["matching", "expectation_missing", "matching", "mismatched", "missing"]
                and by_role["standalone"]["supervision"]["state"] == "standalone"
                and by_role["ready"]["binding"] == ready_binding, "The report lost independent health evidence")
        require([by_role[role]["lifecycle"]["state"] for role in ("ready", "exited", "stopping", "old report", "bad lifecycle")]
                == ["clear", "expected_session_exit", "retained_stop", "unverified", "unverified"]
                and by_role["exited"]["supervision"]["state"] == "absent"
                and by_role["stopping"]["supervision"]["state"] == "supervised",
                "The report lost retained exit evidence or counted a stopping worker as healthy")
        require(all("detail" in by_role[role] for role in (None, "bad response", "failed", "timeout")),
                "The report lost inspection failures")
        compliance = {
            "ready": ("healthy", "verified_worker"),
            "standalone": ("reminder_candidate", "standalone"),
            "exited": ("intentional_exit", "expected_session_exit"),
            "unknown": ("host_attention", "pairing_expectation_missing"),
            "wrong": ("host_attention", "pairing_mismatched"),
            "stopping": ("host_attention", "retained_stop"),
            "old report": ("host_attention", "unverified"),
            None: ("host_attention", "evidence_unavailable"),
        }
        for role, (state, reason) in compliance.items():
            require(by_role[role]["compliance"] == {"state": state, "reason": reason},
                    f"The compliance check misclassified {role}")

        calls.clear()
        write_json(catalog, {"enrollments": [entries[2], entries[3]]})
        code, result = inspect()
        require(code == 0 and [call[0] for call in calls] == ["health", "status"] and result["enrollments"][0]["ok"],
                "Equivalent explicit entries did not share one successful inspection")

        for state, override in (
            ("connecting", lambda binding: {**fixture_stream(binding), "stream": "connecting"}),
            ("unverified", lambda binding: fixture_stream("0" * 64)),
            ("unverified", lambda binding: {**fixture_stream(binding), "owner": {
                "binding": binding, "worker": {"registration": str(uuid4())},
            }}),
            ("unverified", lambda binding: {**fixture_stream(binding), "stream": None}),
        ):
            status_result = lambda args, binding: subprocess.CompletedProcess(args, 0, json.dumps(override(binding)), "")
            code, result = inspect()
            row, = result["enrollments"]
            require(code == 1 and row["stream"] == {"state": state}
                    and row["compliance"] == {"state": "host_attention", "reason": f"stream_{state}"},
                    "Unverified or disconnected stream evidence looked healthy")
        status_result = None

        for invalid, detail in (
            ({**entries[3], "native_session": f"codex:{uuid4()}"}, "only one native session"),
            ({**scope, "native_session": session}, "requires an exact role"),
        ):
            calls.clear()
            write_json(catalog, {"enrollments": [entries[2], invalid]})
            code, result = inspect()
            require(code == 2 and detail in result["error"] and not calls,
                    "Invalid session settings reached the mailbox CLI")

        discovered = ["ready"]
        expected_sessions[second_alias] = expected_sessions.pop("ready")
        explicit = {**scope, "role": second_alias, "native_session": session}
        independent = {**explicit, "state_directory": str(separate_state.relative_to(ROOT))}
        write_json(catalog, {"enrollments": [scope, explicit, independent]})
        for competing_state in ("supervised", "standalone"):
            scope_supervision[independent["state_directory"]] = competing_state
            code, result = inspect()
            rows = result["enrollments"]
            require(code == 1 and len(rows) == 2 and rows[0]["role"] == second_alias
                    and rows[0]["aliases"] == ["ready", second_alias]
                    and rows[1]["state_directory"] == independent["state_directory"]
                    and "aliases" not in rows[1], "Alias health did not preserve the directory scopes")
            require(all(not row["ok"] and row["competing_workers"] == 2 for row in rows),
                    "Two current workers for the same mailbox appeared healthy")
            require(all(row["compliance"] == {"state": "host_attention", "reason": "competing_workers"}
                        for row in rows), "Competing workers were counted as reminder candidates")
            mailbox, = result["mailboxes"]
            require(mailbox["compliance"] == {"state": "host_attention", "reason": "competing_workers"},
                    "A competing mailbox was eligible for a reminder")

        scope_supervision[independent["state_directory"]] = "absent"
        code, result = inspect()
        rows = result["enrollments"]
        require(code == 1 and [row["ok"] for row in rows] == [True, False]
                and all("competing_workers" not in row for row in rows),
                "An absent worker in another directory hid the one active worker")
        require(rows[1]["compliance"] == {"state": "reminder_candidate", "reason": "absent"},
                "A missing worker with exact eligibility did not qualify")
        mailbox, = result["mailboxes"]
        require(mailbox["compliance"] == {"state": "healthy", "reason": "verified_worker"}
                and mailbox["state_directory"] == explicit["state_directory"] and mailbox["role"] == second_alias,
                "A verified mailbox was treated as absent because of an alternate scope")

        scope_supervision[scope["state_directory"]] = "absent"
        code, result = inspect()
        mailbox, = result["mailboxes"]
        require(code == 1 and mailbox["compliance"] == {"state": "reminder_candidate", "reason": "absent"}
                and mailbox["state_directory"] == explicit["state_directory"],
                "Two absent scopes did not select one exact reminder candidate")

        scope_lifecycle[scope["state_directory"]] = "expected_session_exit"
        code, result = inspect()
        mailbox, = result["mailboxes"]
        require(code == 1 and mailbox["compliance"] == {"state": "intentional_exit", "reason": "expected_session_exit"},
                "An absent alternate scope overrode the exact session exit")
        scope_supervision.clear()
        scope_lifecycle.clear()

        same_state = {**explicit, "working_directory": "target", "state_directory": f"{scope['state_directory']}/."}
        write_json(catalog, {"enrollments": [explicit, same_state]})
        code, result = inspect()
        rows = result["enrollments"]
        require(code == 0 and len(rows) == 2 and all(row["ok"] and "competing_workers" not in row for row in rows),
                "One state directory was counted twice")

        case_alias = separate_state.with_name("separatestate")
        if case_alias.exists() and case_alias.samefile(separate_state):
            scope_supervision[independent["state_directory"]] = "supervised"
            alternate_case = {**independent, "state_directory": str(case_alias.relative_to(ROOT))}
            write_json(catalog, {"enrollments": [independent, alternate_case]})
            code, result = inspect()
            require(code == 0 and len(result["enrollments"]) == 2
                    and all("competing_workers" not in row for row in result["enrollments"]),
                    "Alternate capitalization was counted as a competing worker")

        vanished = {**explicit, "state_directory": str(removed_state.relative_to(ROOT))}
        write_json(catalog, {"enrollments": [vanished]})
        code, result = inspect()
        row, = result["enrollments"]
        require(code == 1 and not row["ok"] and "changed during inspection" in row["detail"]
                and row["compliance"] == {"state": "host_attention", "reason": "evidence_unavailable"}
                and not result["mailboxes"],
                "A state directory removed during inspection supplied trusted evidence")

        conflicting = f"codex:{uuid4()}"
        expected_sessions["ready"] = conflicting
        alternate_session = {**scope, "role": "ready", "native_session": conflicting}
        scope_supervision[independent["state_directory"]] = "absent"
        write_json(catalog, {"enrollments": [alternate_session, independent]})
        code, result = inspect()
        mailbox, = result["mailboxes"]
        require([row["ok"] for row in result["enrollments"]] == [True, False]
                and mailbox["compliance"] == {"state": "host_attention", "reason": "pairing_expectation_conflict"},
                "Separate scopes with different expectations qualified one mailbox")

        write_json(catalog, {"enrollments": [scope, explicit, alternate_session]})
        code, result = inspect()
        rows = result["enrollments"]
        require(code == 1 and len(rows) == 1 and not rows[0]["ok"]
                and rows[0]["native_pairing"] == {"state": "expectation_conflict"}
                and rows[0]["aliases"] == ["ready", second_alias],
                "Conflicting expectations made the same saved mailbox look healthy")
        require(rows[0]["compliance"] == {"state": "host_attention", "reason": "pairing_expectation_conflict"},
                "A conflicting expectation prompted the peer instead of the host")
        mailbox, = result["mailboxes"]
        require(mailbox["compliance"] == rows[0]["compliance"], "A saved alias conflict lost its host assessment")

    print("The host requires verified supervision and an exact pairing, keeps private settings out of reports, and leaves listeners untouched.")


def probe_compliance_state(work):
    private = work / "compliance"
    private.mkdir(mode=0o700)
    binary_dir = work / "bin"
    binary_dir.mkdir(mode=0o700)
    shim = binary_dir / "rb"
    shim.write_text('#!/bin/sh\n'
                    'case "$1 $2 $3" in\n'
                    '  "mailbox listener health") exec cat "$PROBE_HEALTH_RESULT";;\n'
                    '  "mailbox listener status") exec cat "$PROBE_STREAM_RESULT";;\n'
                    '  *) exit 90;;\n'
                    'esac\n', encoding="utf-8")
    shim.chmod(0o700)
    catalog, response = work / "catalog.json", work / "cli-health.json"
    stream_response = work / "cli-stream.json"
    env = dict(os.environ, PATH=f"{binary_dir}{os.pathsep}{os.environ['PATH']}", PROBE_HEALTH_RESULT=str(response),
               PROBE_STREAM_RESULT=str(stream_response))
    command = [
        sys.executable, "-B", "deploy/supervise_mailboxes.py", "--catalog", str(catalog.relative_to(ROOT)),
        "--check-health", "--compliance-state-dir", str(private.relative_to(ROOT)),
    ]
    binding = sha256(b"compliance fixture").hexdigest()
    write_json(stream_response, fixture_stream(binding))
    scope = {"working_directory": ".", "state_directory": str(work.relative_to(ROOT)), "role": "fixture peer"}
    expected = "pi:durable-fixture-session"
    ledger = private / LEDGER

    def observe(supervision, lifecycle="clear", *, include=True):
        enrollments = [{**scope, "native_session": expected}] if include else []
        write_json(catalog, {"enrollments": enrollments})
        write_json(response, {
            "binding": binding,
            "supervision": {"state": supervision, "worker_registration": FIXTURE_WORKER},
            "native_pairing": {"harness": "pi", "state": "matching"},
            "lifecycle": {"state": lifecycle},
        })
        result = subprocess.run(command, cwd=ROOT, env=env, text=True, capture_output=True, timeout=8)
        code = 0 if not include or (supervision == "supervised" and lifecycle == "clear") else 1
        require(result.returncode == code, result.stderr or result.stdout)
        retained = ledger.read_text()
        require(expected not in retained and expected.partition(":")[2] not in retained,
                "The durable state disclosed the native session")
        return json.loads(retained)

    initial = observe("absent")
    first = initial["mailboxes"][binding]
    require(first["episode_started_at_ns"] == first["observed_at_ns"], "The first absence has no episode")
    paused = observe("unverified")["mailboxes"][binding]
    require(paused["episode_started_at_ns"] == first["episode_started_at_ns"]
            and paused["compliance"]["state"] == "host_attention",
            "Unavailable evidence erased the existing reminder episode")
    repeated = observe("absent")["mailboxes"][binding]
    require(repeated["episode_started_at_ns"] == first["episode_started_at_ns"]
            and repeated["observed_at_ns"] > first["observed_at_ns"],
            "A fresh host process restarted the same reminder episode")
    omitted = observe("absent", include=False)
    require(omitted["mailboxes"][binding] == repeated and omitted["observed_at_ns"] > repeated["observed_at_ns"],
            "An omitted mailbox appeared freshly observed")

    candidate = {**scope, "binding": binding, "compliance": {"state": "reminder_candidate", "reason": "absent"}}
    expected_key = sha256(expected.encode()).hexdigest()
    before = ledger.read_bytes()
    record_observations(private, [(candidate, expected_key)], first["observed_at_ns"])
    require(ledger.read_bytes() == before, "An older snapshot replaced fresh compliance evidence")
    with patch("mailbox_compliance_state.os.replace", side_effect=OSError("fixture publication failed")):
        try:
            record_observations(private, [(candidate, expected_key)], omitted["observed_at_ns"] + 1)
        except OSError:
            pass
        else:
            raise RuntimeError("The failed publication unexpectedly succeeded")
    require(ledger.read_bytes() == before and not list(private.glob("*.pending")),
            "A failed publication damaged the active ledger or stranded its temporary file")

    healthy = observe("supervised")["mailboxes"][binding]
    require(healthy["episode_started_at_ns"] is None, "Verified recovery retained an active episode")
    previous_episode = observe("absent")["mailboxes"][binding]["episode_started_at_ns"]
    expected = "pi:replacement-fixture-session"
    changed = observe("absent")["mailboxes"][binding]
    require(changed["episode_started_at_ns"] > previous_episode and changed["session_key"] != first["session_key"],
            "A different verified session inherited the previous episode")
    exited = observe("absent", "expected_session_exit")["mailboxes"][binding]
    require(exited["episode_started_at_ns"] is None and stat.S_IMODE(ledger.stat().st_mode) == 0o600,
            "Intentional exit or private ledger permissions were lost")
    before = ledger.read_bytes()
    with (private / LOCK).open("r+b") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        busy = subprocess.run(command, cwd=ROOT, env=env, text=True, capture_output=True, timeout=8)
    require(busy.returncode == 2 and ledger.read_bytes() == before,
            "A competing writer changed the locked compliance state")
    collision = subprocess.run([*command, "--report-file", str(ledger.relative_to(ROOT))],
                               cwd=ROOT, env=env, text=True, capture_output=True, timeout=8)
    require(collision.returncode == 2 and ledger.read_bytes() == before,
            "The report destination overwrote compliance state")
    observe("absent")
    reserve = [*command, "--reserve-reminders", "0", "900"]
    first_pass = subprocess.run(reserve, cwd=ROOT, env=env, text=True, capture_output=True, timeout=8)
    require(first_pass.returncode == 1, first_pass.stderr or first_pass.stdout)
    reservation, = json.loads(first_pass.stdout)["reminders"]
    retained = json.loads(ledger.read_text())["mailboxes"][binding]["pending_reminder"]
    require(reservation["idempotency_key"] == retained["idempotency_key"] and reservation["role"] == scope["role"],
            "The host emitted a reminder before retaining its exact reservation")
    cooling = subprocess.run(reserve, cwd=ROOT, env=env, text=True, capture_output=True, timeout=8)
    require(cooling.returncode == 1 and not json.loads(cooling.stdout)["reminders"],
            "A fresh host process bypassed the recorded retry interval")
    print("Fresh host processes preserved an exact episode and cleared it on verified recovery or intentional exit.")


def probe_reminder_reservation(work):
    private = work / "paced"
    private.mkdir(mode=0o700)
    binding = sha256(b"paced fixture").hexdigest()
    scope = {"working_directory": ".", "state_directory": str(work.relative_to(ROOT)), "role": "fixture peer"}
    candidate = {**scope, "binding": binding, "compliance": {"state": "reminder_candidate", "reason": "absent"}}
    unavailable = {**candidate, "compliance": {"state": "host_attention", "reason": "unverified"}}
    exited = {**candidate, "compliance": {"state": "intentional_exit", "reason": "expected_session_exit"}}
    session = "pi:paced-fixture-session"
    timing = (100, 400)
    ledger = private / LEDGER

    def observe(at, mailbox=candidate, expected=session):
        samples = [] if mailbox is None else [(mailbox, sha256(expected.encode()).hexdigest())]
        return record_observations(private, samples, at, reminder_timing=timing)

    require(not observe(100), "A new episode skipped the first-notice delay")
    legacy = json.loads(ledger.read_text())
    del legacy["mailboxes"][binding]["pending_reminder"]
    write_json(ledger, legacy)
    require(not observe(199), "Loading an earlier ledger skipped the first-notice delay")
    first, = observe(200)
    require(first["reserved_at_ns"] == 200 and first["retry_at_ns"] == 600,
            "The due observation lost its exact retry time")
    require(not observe(599), "A reservation returned before the retry interval")
    require(not observe(600, unavailable), "Unavailable health evidence generated a reservation")
    retry, = observe(601)
    require(retry["idempotency_key"] == first["idempotency_key"] and retry["reserved_at_ns"] == 200
            and retry["retry_at_ns"] == 1001, "A fresh pass failed to reuse the pending reservation")
    require(not observe(1001, None) and not observe(1000), "An omitted mailbox or stale pass generated a reservation")
    replacement = "pi:replacement-paced-session"
    require(not observe(1100, expected=replacement), "A new session inherited the old reminder deadline")
    fresh, = observe(1200, expected=replacement)
    require(fresh["idempotency_key"] != first["idempotency_key"], "A new session inherited the previous reservation key")
    require(not observe(1210, exited, replacement)
            and json.loads(ledger.read_text())["mailboxes"][binding]["pending_reminder"] is None,
            "A verified exit left a pending reservation")
    print("Reminder reservations respect the initial delay, survive restart and reuse the exact key through paced retries.")


def probe_reminder_delivery(work):
    private = work / "delivery"
    private.mkdir(mode=0o700)
    sender_state = work / "host-sender"
    sender_state.mkdir(mode=0o700)
    shared_state = work / "shared-sender"
    shared_state.mkdir()
    shared_state.chmod(0o755)
    catalog = work / "delivery-catalog.json"
    ledger = private / LEDGER
    binding = sha256(b"reminder delivery fixture").hexdigest()
    peered = {"working_directory": ".", "state_directory": str(work.relative_to(ROOT)), "role": "peer alias"}
    expected = "pi:delivery-fixture-session"
    target = {"binding": binding, "role_id": f"rol_{uuid4()}", "tenant_id": f"ten_{uuid4()}",
              "server": "https://delivery.invalid"}
    sender = {"working_directory": ".", "state_directory": str(sender_state.relative_to(ROOT)),
              "role": "host sender", "sender_id": f"rol_{uuid4()}",
              "server": target["server"], "tenant_id": target["tenant_id"]}
    unrelated = {**sender, "tenant_id": f"ten_{uuid4()}", "sender_id": f"rol_{uuid4()}"}
    replacement = {**sender, "sender_id": f"rol_{uuid4()}"}
    command = ["supervise_mailboxes.py", "--catalog", str(catalog.relative_to(ROOT)), "--check-health",
               "--compliance-state-dir", str(private.relative_to(ROOT)), "--reserve-reminders", "0", "1"]
    at = 0
    phase = None
    health_calls = 0
    post_keys = []
    post_ids = {}
    recovery_calls = []
    scoped = False
    native_override = True
    original_digest = sha256(expected.encode()).hexdigest()
    replacement_digest = sha256(b"pi:replacement-delivery-fixture").hexdigest()

    def cli(scope, *arguments, worktree=None):
        nonlocal health_calls
        if scoped:
            require(worktree is not None and worktree[0] == ROOT, "Compliance lost the authorized worktree")
        if arguments[0] == "start":
            require(scope == peered and arguments[1:] == ("--as=peer alias", "--preserve-stop"),
                    "The standing service changed normal recovery semantics")
            recovery_calls.append(at)
            value = "fixture recovery"
        elif arguments[0] == "health":
            health_calls += 1
            expectation = f"--expect-native-session={expected}" if native_override else "--expect-enrolled-session"
            require(arguments[1:] == ("--as=peer alias", expectation),
                    "Health did not inspect the exact reserved session")
            value = {"binding": binding, "supervision": {"state": "absent"},
                     "native_pairing": {"harness": "pi", "state": "matching"},
                     "lifecycle": {"state": "clear"}}
            if health_calls == 2 and phase == "exited":
                value["lifecycle"]["state"] = "expected_session_exit"
            if phase == "exit_before_pass":
                value["lifecycle"]["state"] = "expected_session_exit"
            if not native_override:
                if phase in {"missing", "unavailable"}:
                    value["enrollment_expectation"] = {"state": phase}
                    del value["native_pairing"]
                else:
                    changed = phase == "replacement" or (phase == "changed_during_pass" and health_calls == 2)
                    digest = replacement_digest if changed else original_digest
                    value["enrollment_expectation"] = {"state": "verified", "session_digest": digest}
        elif arguments[0] == "reminder-target":
            require(scope["role"] == peered["role"] and arguments[1:] ==
                    ("--as=peer alias", f"--if-binding={binding}"), "Target resolution lost the reserved binding")
            value = {**target, "binding": "other"} if phase == "bad_target" else target
            if phase == "superseded":
                record_observations(private, [], at + 1)
        else:
            pending = json.loads(ledger.read_text())["mailboxes"][binding]["pending_reminder"]
            require("sender_key" in pending, "The first network attempt preceded durable sender binding")
            key = pending["idempotency_key"]
            require(scope == sender and arguments ==
                    ("send-reminder", target["role_id"], f"--as={sender['role']}", f"--server={target['server']}",
                     f"--sender-id={sender['sender_id']}", f"--idempotency-key={key}"),
                    "Dispatch changed the sender scope, address or durable key")
            post_keys.append(key)
            if phase == "timeout":
                raise subprocess.TimeoutExpired("fixture send", 15)
            message_id = post_ids.setdefault(key, f"msg_fixture_{len(post_ids) + 1}")
            value = {"sender_id": sender["sender_id"], "recipient_role": target["role_id"], "kind": "other",
                     "reply_to": None, "message_id": message_id}
            if phase == "bad_receipt":
                value["recipient_role"] = f"rol_{uuid4()}"
        return subprocess.CompletedProcess(arguments, 0, json.dumps(value), "")

    def run_pass(outcome, *, scenario=None, send=True, sources=None, advance=1_000_000_000):
        nonlocal phase, at, health_calls
        phase = scenario
        at += advance
        health_calls = 0
        entry = {**peered, "native_session": expected} if native_override else peered
        write_json(catalog, {"enrollments": [entry],
                             "reminder_senders": [sender, unrelated] if sources is None else sources})
        args = [*command, "--send-reminders"] if send else command
        with patch.object(sys, "argv", args), patch("supervise_mailboxes.run_mailbox", side_effect=cli), \
                patch("supervise_mailboxes.time.time_ns", return_value=at), redirect_stdout(StringIO()) as output:
            require(supervisor_main() == 1, "A missing watcher should retain its failed health result")
        report = json.loads(output.getvalue())
        require(all(secret not in output.getvalue() for secret in (expected, original_digest, replacement_digest)),
                "Host reports disclosed a private session or digest")
        reservation = next(iter(report["reminders"]), None)
        key = reservation["idempotency_key"] if reservation is not None else None
        if send:
            wanted = {"binding": binding, "state": outcome}
            if outcome == "accepted":
                wanted["message_id"] = post_ids[key]
            expected_deliveries = [] if outcome is None else [wanted]
            require(report["reminder_delivery"] == expected_deliveries,
                    f"Unexpected delivery report: {report['reminder_delivery']}")
        else:
            require("reminder_delivery" not in report, "Reserving alone attempted delivery")
        return key

    key = run_pass(None, send=False)
    run_pass("target_unverified", scenario="bad_target")
    run_pass("sender_unavailable", sources=[unrelated])
    run_pass("state_unavailable", sources=[{**sender, "state_directory": str(shared_state.relative_to(ROOT))}])
    run_pass("stale_reservation", scenario="exited")
    run_pass("stale_reservation", scenario="superseded")
    require(not post_keys, "An unverified or stale reservation contacted the sender")
    run_pass("send_unconfirmed", scenario="timeout")
    retained = json.loads(ledger.read_text())["mailboxes"][binding]["pending_reminder"]["sender_key"]
    run_pass("sender_changed", sources=[replacement])
    require(post_keys == [key] and json.loads(ledger.read_text())["mailboxes"][binding]["pending_reminder"]["sender_key"] == retained,
            "Replacing a sender redirected a pending retry")
    run_pass("send_unconfirmed", scenario="bad_receipt")

    def fail_settlement(root, directory, state, worktree=None):
        if state["mailboxes"][binding].get("last_delivery") is not None:
            raise OSError("fixture settlement publication failed")
        return publish_state(root, directory, state, worktree)

    with patch("mailbox_compliance_state.publish_state", side_effect=fail_settlement):
        run_pass("settlement_unconfirmed")
    pending = json.loads(ledger.read_text())["mailboxes"][binding]["pending_reminder"]
    require(pending["idempotency_key"] == key and pending["sender_key"] == retained,
            "The failed settlement changed the pending key or sender")
    run_pass("accepted")
    require(post_keys == [key] * 4, "A new invocation changed the key while delivery was unknown")
    settled = json.loads(ledger.read_text())["mailboxes"][binding]
    require(settled["pending_reminder"] is None and settled["last_delivery"] == {
        "count": 1, "message_id": post_ids[key], "confirmed_at_ns": at, "next_notice_at_ns": at + 1_000_000_000,
    }, "The verified receipt and cooldown were not retained")
    run_pass(None, advance=999_999_999)
    require(post_keys == [key] * 4, "A later pass sent before the confirmed delivery cooldown")
    second = run_pass("accepted", advance=1)
    require(second != key and post_keys == [key] * 4 + [second],
            "A later notice replayed the already confirmed delivery")
    run_pass(None, scenario="exit_before_pass")
    closed = json.loads(ledger.read_text())["mailboxes"][binding]
    require(closed["episode_started_at_ns"] is None and closed.get("last_delivery") is None
            and closed["pending_reminder"] is None, "Verified exit left a reminder episode open")
    print("Fresh host passes retain unconfirmed delivery and settle exact receipts before pacing new notices.")

    class EndFixtureLoop(Exception):
        pass

    def wait_between_passes(interval):
        nonlocal phase, at, health_calls
        require(interval == 0.1, "The service ignored its selected recovery interval")
        if phase == "exit_before_pass":
            raise EndFixtureLoop
        phase = "exit_before_pass"
        at += 1_000_000_000
        health_calls = 0

    at += 1_000_000_000
    phase = None
    health_calls = 0
    scoped = True
    service = [argument for argument in command if argument != "--check-health"]
    service += ["--worktree", "--send-reminders", "--interval", "0.1"]
    with patch.object(sys, "argv", service), patch("supervise_mailboxes.run_mailbox", side_effect=cli), \
            patch("supervise_mailboxes.time") as clock, redirect_stdout(StringIO()) as output:
        clock.time_ns.side_effect = lambda: at
        clock.sleep.side_effect = wait_between_passes
        try:
            supervisor_main()
        except EndFixtureLoop:
            pass
        else:
            raise RuntimeError("The standing service returned before its next pass")
    first, second = map(json.loads, output.getvalue().splitlines())
    require(len(recovery_calls) == 2 and all(row["recovery"]["enrollments"][0]["ok"] for row in (first, second)),
            "The standing service missed a recovery pass")
    require(first["health"]["reminder_delivery"][0]["state"] == "accepted"
            and second["health"]["reminder_delivery"] == []
            and second["health"]["mailboxes"][0]["compliance"]["state"] == "intentional_exit",
            "The standing service skipped delivery or ignored the subsequent exit")

    with patch.object(sys, "argv", [*service, "--once"]), patch("supervise_mailboxes.run_mailbox", side_effect=cli), \
            patch("supervise_mailboxes.record_observations", side_effect=OSError("fixture ledger unavailable")), \
            redirect_stdout(StringIO()) as output:
        require(supervisor_main() == 2, "A failed compliance write lost its error outcome")
    failed = json.loads(output.getvalue())
    require(failed["recovery"]["enrollments"][0]["ok"] and failed["health"]["error"] == "fixture ledger unavailable",
            "A failed ledger hid the recovery outcome")
    with current_worktree() as scope:
        try:
            require_ignored_paths(scope, ROOT / "docs" / "book" / "src" / "cli.md")
        except ValueError as error:
            require("must be Git-ignored" in str(error), "The generated destination was refused for the wrong reason")
        else:
            raise RuntimeError("The scoped compliance store accepted a tracked destination")
    print("The scoped supervisor recovers, observes and sends within its worktree and isolates ledger errors.")

    native_override = False
    scoped = False
    posted_before = len(post_keys)
    for unavailable in ("missing", "unavailable"):
        require(run_pass(None, scenario=unavailable) is None, "Unverified enrollment reserved a notice")
    stale = run_pass("stale_reservation", scenario="changed_during_pass")
    require(len(post_keys) == posted_before, "A changed enrollment session contacted the sender")
    replaced = run_pass("accepted", scenario="replacement")
    stored = json.loads(ledger.read_text())["mailboxes"][binding]
    require(replaced != stale and post_keys[posted_before:] == [replaced] and stored["session_key"] == replacement_digest,
            "The fresh enrollment reused the prior session reservation or lost its own receipt")
    print("The configured host sender requires current saved enrollment authority for every notice.")


def probe_catalog_report_separation(work):
    catalog = work / "Catalog.json"
    write_json(catalog, {"enrollments": []})
    catalog.chmod(0o600)
    original = catalog.read_bytes()
    command = [sys.executable, "-B", "deploy/supervise_mailboxes.py", "--catalog", str(catalog.relative_to(ROOT))]
    alias = work / "catalog.json"
    destinations = [catalog]
    if alias.exists() and alias.samefile(catalog):
        destinations.append(alias)
    for destination in destinations:
        result = subprocess.run([*command, "--once", "--report-file", str(destination.relative_to(ROOT))],
                                cwd=ROOT, capture_output=True, text=True, timeout=5)
        require(result.returncode == 2 and "report and catalog must use different files" in result.stderr
                and catalog.read_bytes() == original, "The supervisor opened its catalog for reporting")

    state = work / "mailbox-state"
    state.mkdir(mode=0o700)
    saved = state / "state.json"
    write_json(saved, {"version": 3, "principals": {}, "threads": {}})
    saved.chmod(0o600)
    saved_before = saved.read_bytes()
    scope = {"working_directory": ".", "state_directory": str(state.relative_to(ROOT))}
    sender = {**scope, "role": "fixture sender", "server": "https://report.invalid",
              "tenant_id": f"ten_{uuid4()}", "sender_id": f"rol_{uuid4()}"}
    for entries in ({"enrollments": [scope]}, {"enrollments": [], "reminder_senders": [sender]}):
        write_json(catalog, entries)
        for destination in (saved, state / "state.lock", state / "state.json.next"):
            result = subprocess.run([*command, "--once", "--report-file", str(destination.relative_to(ROOT))],
                                    cwd=ROOT, capture_output=True, text=True, timeout=5)
            require(result.returncode == 2 and "separate from saved mailbox CLI state" in result.stderr
                    and saved.read_bytes() == saved_before,
                    "The supervisor opened a saved mailbox state product for reporting")
            if destination != saved:
                require(not destination.exists(), "The supervisor created a conflicting state product")
    write_json(catalog, {"enrollments": []})

    report_file = work / "report.jsonl"
    report_file.write_text("fixture previous report\n", encoding="utf-8")
    report_file.chmod(0o600)
    reporting = [*command, "--interval", "0.1", "--report-file", str(report_file.relative_to(ROOT))]
    with subprocess.Popen(reporting, cwd=ROOT, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, text=True) as process:
        try:
            wait_for(lambda: b'"enrollments": []' in report_file.read_bytes(), "the first independent catalog report", timeout=5)
            before = report_file.read_bytes()
            require(catalog.read_bytes() == original, "Independent reporting touched the catalog")
            os.replace(report_file, catalog)
            out, err = process.communicate(timeout=5)
            require(process.returncode == 2 and not out and "report and catalog must use different files" in err
                    and catalog.read_bytes() == before, "A still-open report appended to the replacement catalog")
        finally:
            if process.poll() is None:
                process.kill()
    write_json(catalog, {"enrollments": [scope]})
    report_file.write_bytes(before)
    report_file.chmod(0o600)
    replacement = state / "state.json.next"
    with report_destination(report_file, catalog) as output, \
            patch("supervise_mailboxes.read_catalog_report", return_value={"enrollments": []}):
        os.replace(report_file, replacement)
        try:
            supervise(catalog, True, 1, output, report_path=report_file)
        except ValueError as error:
            require("separate from saved mailbox CLI state" in str(error) and replacement.read_bytes() == before,
                    "A still-open report appended to the replacement CLI state")
        else:
            raise RuntimeError("The supervisor accepted a running report moved onto saved CLI state")
    print("The supervisor refused catalog and CLI state aliases, including replacements during a run.")


def fixture_worktree(path):
    path.mkdir(mode=0o700)
    git_env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
    git_env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
    subprocess.run(["git", "init", "--quiet", "--template="], cwd=path, env=git_env, check=True, timeout=5)
    (path / ".gitignore").write_text("/.mailbox/\n", encoding="utf-8")
    private = path / ".mailbox"
    private.mkdir(mode=0o700)
    return private


def probe_host_ownership(work):
    authority = work / "ownership"
    authority.mkdir(mode=0o700)
    relative = authority.relative_to(ROOT).as_posix()

    volume = str(uuid4())
    original = ownership_fingerprints(volume, (5, 11), (5, 22))
    remounted = ownership_fingerprints(volume, (8, 11), (8, 22))
    require(original[0] == remounted[0] and original[1] != remounted[1],
            "A mount device change altered the stable scope or preserved the legacy scope")
    for different in (ownership_fingerprints(str(uuid4()), (5, 11), (5, 22)),
                      ownership_fingerprints(volume, (5, 12), (5, 22)),
                      ownership_fingerprints(volume, (5, 11), (5, 23))):
        require(different[0] != original[0], "A different volume or directory could reuse the stable scope")
    with open_ownership_store(relative) as store:
        native_volume = store.volume
        require((native_volume is not None) == (sys.platform == "darwin"),
                "The registry lost the native mount identity or changed the legacy platform behavior")

    def observe(binding):
        with open_ownership_store(relative) as store:
            return mailbox_owner(store, binding)

    def claim(binding, candidate, directory=relative):
        with open_ownership_store(directory) as store:
            return claim_mailbox_owner(store, binding, candidate)

    scopes = []
    original_directory = Path.cwd()
    try:
        for label in ("original-peer", "competing-peer"):
            workspace = work / label
            data = fixture_worktree(workspace)
            (data / "cli").mkdir(mode=0o700)
            os.chdir(workspace)
            with current_worktree() as worktree:
                owner, legacy = store_owners(worktree, ".mailbox/cli", native_volume)
                scopes.append(owner)
                require(store_owners(worktree, ".mailbox/cli/.", native_volume) == (owner, legacy),
                        "Another spelling changed the exact physical store")
    finally:
        os.chdir(original_directory)

    first, contender = scopes
    require(first["scope"] != contender["scope"], "Independent worktrees had identical owner scopes")
    binding = sha256(b"original fixture binding").hexdigest()
    require(observe(binding) is None and not any(authority.iterdir()),
            "Read-only inspection created ownership state")
    require(claim(binding, first) == first, "The first owner was not retained")
    record = authority / f"owner-{binding}.json"
    snapshot = record.stat()
    require(snapshot.st_mode & 0o077 == 0 and str(work) not in record.read_text(),
            "The ownership record used a host path or public permissions")
    require(claim(binding, contender) == first and claim(binding, first) == first
            and os.path.samestat(snapshot, record.stat()) and observe(binding) == first,
            "A conflict or exact retry changed the durable owner")

    other_binding = sha256(b"another fixture binding").hexdigest()
    lock = authority / f"owner-{other_binding}.lock"
    with lock.open("wb") as held:
        fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
        try:
            claim(other_binding, contender)
        except BlockingIOError:
            require(observe(other_binding) is None, "A busy lock published an owner")
        else:
            raise RuntimeError("Another claim passed a held ownership lock")
        child_code = """import json, sys
from mailbox_host_ownership import claim_mailbox_owner, open_ownership_store
try:
    with open_ownership_store(sys.argv[1]) as store:
        claim_mailbox_owner(store, sys.argv[2], json.loads(sys.argv[3]))
except BlockingIOError:
    raise SystemExit(4)
"""
        python_path = os.pathsep.join(str(ROOT / directory) for directory in ("deploy", "scripts"))
        result = subprocess.run([sys.executable, "-B", "-c", child_code, relative, other_binding, json.dumps(contender)],
                                cwd=ROOT, env=dict(os.environ, PYTHONPATH=python_path),
                                capture_output=True, text=True, timeout=5)
        require(result.returncode == 4, result.stderr or "A separate process passed a held ownership lock")
    require(claim(other_binding, contender) == contender,
            "A different binding failed after its lock released")

    broken = b'{"scope":"invalid","scope":"duplicated"}\n'
    record.write_bytes(broken)
    for operation in (lambda: observe(binding), lambda: claim(binding, contender)):
        try:
            operation()
        except ValueError:
            require(record.read_bytes() == broken, "Invalid ownership evidence was modified")
        else:
            raise RuntimeError("Invalid ownership evidence was accepted")
    try:
        claim(binding, first, "docs")
    except ValueError as error:
        require("Git-ignored" in str(error), "An unignored owner directory failed for the wrong reason")
    else:
        raise RuntimeError("The host accepted an unignored ownership destination")

    moving = work / "moving-ownership"
    moved = work / "retained-ownership"
    moving.mkdir(mode=0o700)
    create_file = Directory.create_file

    def replace_before_publication(directory, name, data):
        create_file(directory, name, data)
        moving.rename(moved)
        moving.mkdir(mode=0o700)

    with patch.object(Directory, "create_file", replace_before_publication):
        try:
            claim(binding, first, moving.relative_to(ROOT).as_posix())
        except ValueError as error:
            require("ownership directory changed" in str(error), "A replacement failed for the wrong reason")
        else:
            raise RuntimeError("Ownership was published through a replaced directory")
    require(not any(moving.iterdir()) and [path.suffix for path in moved.iterdir()] == [".lock"],
            "Replacing a directory disclosed an owner or left a staged snapshot")

    changed_binding = sha256(b"replaced lock fixture binding").hexdigest()
    changed_lock = authority / f"owner-{changed_binding}.lock"

    def replace_lock(directory, name, data):
        create_file(directory, name, data)
        changed_lock.rename(changed_lock.with_suffix(".old"))
        changed_lock.touch(mode=0o600)

    with patch.object(Directory, "create_file", replace_lock):
        try:
            claim(changed_binding, contender)
        except ValueError as error:
            require("lock changed" in str(error) and observe(changed_binding) is None,
                    "A replaced lock did not prevent publication")
        else:
            raise RuntimeError("Ownership was published without the live registry lock")
    print("The private registry keeps exact ownership and uses a stable macOS scope across mount device changes.")


def probe_scoped_ownership(work):
    authority = work / "shared-authority"
    authority.mkdir(mode=0o700)
    registry = authority.relative_to(ROOT).as_posix()
    binding = sha256(b"shared recovery fixture binding").hexdigest()
    peer, contender = (work / name for name in ("enrolled-peer", "duplicate-peer"))
    evidence = {"binding": binding, "supervision": {"state": "supervised", "worker_registration": FIXTURE_WORKER},
                "lifecycle": {"state": "clear"}, "native_pairing": {"harness": "pi", "state": "matching"},
                "enrollment_expectation": {"state": "verified", "session_digest": sha256(b"exact session").hexdigest()}}
    for workspace in (peer, contender):
        state = fixture_worktree(workspace) / "cli"
        state.mkdir(mode=0o700)
        write_json(state / "fixture-health.json", evidence)
        write_json(state / "fixture-stream.json", fixture_stream(binding))

    shim = work / "rb"
    shim.write_text('''#!/bin/sh
test "$1 $2" = "mailbox listener" || exit 90
if [ "$4" = "--help" ]; then
  case "$3" in
    saved-roles) exit 0;;
    health) printf '%s\\n' --expect-enrolled-session;;
    start) test "$FIXTURE_LEGACY_RB" = 1 || printf '%s\\n' --if-binding;;
    *) exit 91;;
  esac
  exit 0
fi
test "$REASONBRAID_CLI_STATE" = "$(pwd -P)/.mailbox/cli" || exit 92
case "$3 $4 $5" in
  'saved-roles  ') printf '%s\\n' '{"roles":["fixture-peer"]}';;
  'health --as=fixture-peer --expect-enrolled-session') cat "$REASONBRAID_CLI_STATE/fixture-health.json";;
  'status --stream --owner') test "$6" = "--as=fixture-peer" || exit 95
    cat "$REASONBRAID_CLI_STATE/fixture-stream.json";;
  'start --as=fixture-peer --preserve-stop')
    test "$6" = "--if-binding=$FIXTURE_BINDING" || exit 93
    if [ "$FIXTURE_HOLD_START" = 1 ]; then
      : > "$REASONBRAID_CLI_STATE/start-entered"
      while [ ! -f "$REASONBRAID_CLI_STATE/start-release" ]; do sleep 0.05; done
    fi
    printf '%s\\n' "$6" >> "$REASONBRAID_CLI_STATE/start.log"
    if [ -f "$REASONBRAID_CLI_STATE/stopped" ]; then
      printf '%s\\n' 'Mailbox listener is stopped.'
    fi;;
  *) exit 94;;
esac
''', encoding="utf-8")
    shim.chmod(0o700)
    env = dict(os.environ, PATH=f"{work}{os.pathsep}{os.environ['PATH']}", FIXTURE_BINDING=binding)
    selection = ["--worktree", "--saved-state-dir", ".mailbox/cli", "--ownership-state-dir", registry]
    command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"), *selection]

    def run(workspace, mode, *, code=0, executable=command, environment=env):
        result = subprocess.run([*executable, *mode], cwd=workspace, env=environment,
                                capture_output=True, text=True, timeout=10)
        require(result.returncode == code, result.stderr or result.stdout)
        return result

    legacy = run(peer, ["--once"], code=2, environment=dict(env, FIXTURE_LEGACY_RB="1"))
    require("start --if-binding" in legacy.stderr and not any(authority.iterdir()),
            "An older CLI could acquire an owner before exact recovery was supported")
    report_alias = authority / f"owner-{binding}.json"
    refused = run(ROOT, ["--once", "--report-file", report_alias.relative_to(ROOT).as_posix()], code=2,
                  executable=[sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                              "--worktree", "--ownership-state-dir", registry])
    require("separate from mailbox ownership" in refused.stderr and not report_alias.exists(),
            "An append target could create or alter an ownership record")
    read_only = json.loads(run(contender, ["--check-health"], code=1).stdout)
    require(read_only["mailboxes"][0]["compliance"]["reason"] == "ownership_unclaimed" and not any(authority.iterdir()),
            "Health inspection reserved a mailbox or counted an unclaimed worker as healthy")
    lock = authority / f"owner-{binding}.lock"
    with lock.open("wb") as held:
        fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
        busy = json.loads(run(contender, ["--once"], code=1).stdout)["enrollments"][0]
        require(busy["host_ownership"] == {"state": "unavailable", "reason": "registry_busy"}
                and not report_alias.exists(), "A busy registry could authorize recovery")

    device = peer.stat().st_dev
    _, legacy_scope = ownership_fingerprints(None, (device, peer.stat().st_ino),
                                              (device, (peer / ".mailbox/cli").stat().st_ino))
    legacy_owner = {"scope": legacy_scope, "worktree": peer.name, "state_directory": ".mailbox/cli"}
    with open_ownership_store(registry) as store:
        require(claim_mailbox_owner(store, binding, legacy_owner) == legacy_owner,
                "The probe could not retain a pre-upgrade owner")
    original_record = report_alias.stat()
    observed = json.loads(run(peer, ["--check-health"]).stdout)["mailboxes"][0]["host_ownership"]
    rejected = json.loads(run(contender, ["--once"], code=1).stdout)["enrollments"][0]["host_ownership"]
    require(observed == {"state": "owned", "owner": legacy_owner} and rejected["state"] == "conflict"
            and os.path.samestat(original_record, report_alias.stat()),
            "Health or a competing scope rewrote the legacy owner")

    if sys.platform == "darwin":
        report_file = ".mailbox/supervision.jsonl"
        renderer = [sys.executable, "-B", str(ROOT / "deploy/render_mailbox_launch_daemon.py"), *selection]
        emitted = subprocess.run([*renderer, "--report-file", report_file], cwd=peer, env=env,
                                 capture_output=True, timeout=10)
        require(emitted.returncode == 0, emitted.stderr.decode())
        job = plistlib.loads(emitted.stdout)
        require(job["ProgramArguments"][-2:] == ["--ownership-state-dir", registry],
                "The rendered startup command dropped the shared registry")
        run(peer, ["--once"], executable=job["ProgramArguments"], environment={**env, **job["EnvironmentVariables"]})
        recovered = json.loads((peer / report_file).read_text())
    else:
        recovered = json.loads(run(peer, ["--once"]).stdout)

    original_start = peer / ".mailbox/cli/start.log"
    duplicate_start = contender / ".mailbox/cli/start.log"
    owner = recovered["enrollments"][0]["host_ownership"]
    require(owner["owner"]["scope"] != legacy_scope if sys.platform == "darwin" else owner["owner"] == legacy_owner,
            "Exact recovery failed to upgrade macOS ownership or rewrote the legacy platform scope")
    require(owner["state"] == "owned" and original_start.read_text().splitlines() == [f"--if-binding={binding}"],
            "The admitted scope did not recover through the exact-binding operation")
    conflict = json.loads(run(contender, ["--once"], code=1).stdout)["enrollments"][0]["host_ownership"]
    require(conflict["state"] == "conflict" and conflict["owner"] == owner["owner"]
            and conflict["candidate"]["worktree"] == contender.name and not duplicate_start.exists(),
            "The competing scope was not reported or started despite the existing owner")
    duplicate_health = json.loads(run(contender, ["--check-health"], code=1).stdout)["mailboxes"][0]
    require(duplicate_health["host_ownership"] == conflict and duplicate_health["compliance"]["reason"] == "ownership_conflict",
            "Ownership conflict did not take precedence over a locally supervised worker")
    require(json.loads(run(peer, ["--check-health"]).stdout)["mailboxes"][0]["compliance"]["state"] == "healthy",
            "The verified owner failed the shared-registry health check")

    entered = original_start.parent / "start-entered"
    release = original_start.parent / "start-release"
    with subprocess.Popen([*command, "--once"], cwd=peer, env=dict(env, FIXTURE_HOLD_START="1"),
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as starting:
        try:
            wait_for(entered.is_file, "the admitted owner to enter its startup command")
            expected_busy = {"state": "unavailable", "reason": "registry_busy"}
            for scope in (peer, contender):
                busy = json.loads(run(scope, ["--once"], code=1).stdout)["enrollments"][0]["host_ownership"]
                require(busy == expected_busy, "Another recovery passed a pending startup")
            observed = json.loads(run(peer, ["--check-health"]).stdout)["mailboxes"][0]["host_ownership"]
            require(observed == owner and len(original_start.read_text().splitlines()) == 1,
                    "Health acquired a lock or another startup ran while the first was pending")
        finally:
            release.touch(mode=0o600)
        output, error = starting.communicate(timeout=10)
        require(starting.returncode == 0 and json.loads(output)["enrollments"][0]["host_ownership"] == owner,
                error or "The admitted startup lost its verified owner before returning")

    (original_start.parent / "stopped").touch(mode=0o600)
    evidence.update(lifecycle={"state": "expected_session_exit"}, supervision={"state": "absent"})
    write_json(original_start.parent / "fixture-health.json", evidence)
    stopped = json.loads(run(peer, ["--once"]).stdout)["enrollments"][0]
    require(stopped["host_ownership"] == owner and stopped["detail"] == "Mailbox listener is stopped.",
            "Recovery lost the retained exact stop or its owner")
    departed = json.loads(run(peer, ["--check-health"], code=1).stdout)["mailboxes"][0]
    require(departed["compliance"]["state"] == "intentional_exit", "The retained exact exit became a reminder candidate")
    require(json.loads(run(contender, ["--once"], code=1).stdout)["enrollments"][0]["host_ownership"] == conflict
            and not duplicate_start.exists(), "Another worktree took over after the owner stopped")

    saved = report_alias.read_bytes()
    expected_starts = original_start.read_bytes()
    report_alias.write_text("{}\n", encoding="utf-8")
    invalid = json.loads(run(peer, ["--once"], code=1).stdout)["enrollments"][0]
    require(invalid["host_ownership"] == {"state": "unavailable", "reason": "registry_unverified"}
            and report_alias.read_text() == "{}\n" and original_start.read_bytes() == expected_starts,
            "Invalid ownership evidence permitted a start or was overwritten")
    report_alias.write_bytes(saved)
    print("Scoped recovery holds exact ownership through startup while health remains read-only.")


def probe_worktree_health(work):
    state = work / "scope"
    state.mkdir(mode=0o700)
    binary_dir = work / "bin"
    binary_dir.mkdir(mode=0o700)
    expected = "pi:worktree-scope-fixture"
    catalog, response = work / "catalog.json", work / "health.json"
    write_json(catalog, {"enrollments": [{
        "working_directory": str(work.relative_to(ROOT)), "state_directory": str(state.relative_to(ROOT)),
        "role": "fixture", "native_session": expected,
    }]})
    binding = sha256(b"worktree health fixture").hexdigest()
    stream_response = work / "stream.json"
    write_json(stream_response, fixture_stream(binding))
    write_json(response, {"binding": binding,
                          "supervision": {"state": "supervised", "worker_registration": FIXTURE_WORKER},
                          "native_pairing": {"harness": "pi", "state": "matching"},
                          "lifecycle": {"state": "clear"}})
    shim = binary_dir / "rb"
    shim.write_text('#!/bin/sh\n'
                    'test "$(pwd -P)" = "$FIXTURE_WORK" && test "$REASONBRAID_CLI_STATE" = "$FIXTURE_STATE" || exit 91\n'
                    'case "$1 $2 $3 $4 $5" in\n'
                    '  "mailbox listener health --as=fixture --expect-native-session=pi:worktree-scope-fixture") '
                    'exec cat "$FIXTURE_HEALTH";;\n'
                    '  "mailbox listener status --stream --owner") test "$6" = "--as=fixture" || exit 92; '
                    'exec cat "$FIXTURE_STREAM";;\n'
                    '  "mailbox listener start --as=fixture --preserve-stop") printf "%s\\n" "Retained fixture stop.";;\n'
                    '  *) exit 90;;\n'
                    'esac\n', encoding="utf-8")
    shim.chmod(0o700)
    env = dict(os.environ, PATH=f"{binary_dir}{os.pathsep}{os.environ['PATH']}",
               FIXTURE_WORK=str(work), FIXTURE_STATE=str(state), FIXTURE_HEALTH=str(response),
               FIXTURE_STREAM=str(stream_response), GIT_WORK_TREE=str(work))
    command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"), "--worktree"]
    catalog_args = ["--catalog", str(catalog.relative_to(ROOT))]

    def inspect(arguments, cwd=ROOT, mode="--check-health"):
        return subprocess.run([*command, mode, *arguments], cwd=cwd, env=env, capture_output=True, text=True, timeout=10)

    result = inspect(catalog_args)
    require(result.returncode == 0, result.stderr or result.stdout)
    health = json.loads(result.stdout)
    require(health["enrollments"][0]["ok"] and expected not in result.stdout and not list(state.iterdir()),
            "Read-only worktree health changed or disclosed its scoped state")
    wrong_root = inspect(catalog_args, cwd=work)
    require(wrong_root.returncode == 2 and "exact Git worktree root" in wrong_root.stderr,
            "Worktree inspection accepted a subdirectory as an authority root")
    escaped = inspect(["--catalog", "../other-project/catalog.json"])
    require(escaped.returncode == 2 and "paths must be relative to the repository" in escaped.stderr,
            "Worktree inspection accepted an escaped catalog")
    report_file = work / "worktree-health-report.jsonl"
    reported = inspect([*catalog_args, "--report-file", str(report_file.relative_to(ROOT))])
    require(reported.returncode == 0 and not reported.stdout and not list(state.iterdir()),
            reported.stderr or "A scoped file report changed the CLI state")
    require(json.loads(report_file.read_text()) == health, "A scoped file report changed the health evidence")
    recovery = inspect(catalog_args, mode="--once")
    require(recovery.returncode == 0, recovery.stderr or recovery.stdout)
    row, = json.loads(recovery.stdout)["enrollments"]
    require(row["ok"] and row["detail"] == "Retained fixture stop.",
            "Scoped recovery changed its worktree, mailbox authority or stop semantics")
    peer = work / "peer"
    private = fixture_worktree(peer)
    write_json(private / "catalog.json", {"enrollments": []})
    persisted = inspect(["--catalog", ".mailbox/catalog.json", "--compliance-state-dir", ".mailbox"], cwd=peer)
    require(persisted.returncode == 0 and json.loads((private / LEDGER).read_text())["mailboxes"] == {},
            persisted.stderr or "A separate worktree did not persist its ledger at the authorized root")
    scoped_catalog = ["--catalog", ".mailbox/catalog.json"]
    separate = inspect([*scoped_catalog, "--report-file", ".mailbox/health.jsonl"], cwd=peer)
    require(separate.returncode == 0 and not separate.stdout
            and json.loads((private / "health.jsonl").read_text())["enrollments"] == [],
            separate.stderr or "A separate worktree did not retain the report in its ignored storage")
    unignored = inspect([*scoped_catalog, "--report-file", "unignored.jsonl"], cwd=peer)
    require(unignored.returncode == 2 and "must be Git-ignored" in unignored.stderr
            and not (peer / "unignored.jsonl").exists(), "A scoped report used an unignored destination")
    print("Health, its private report and stop-preserving recovery used the exact current Git worktree.")


def probe_enrolled_store_health(work):
    peer = work / "enrolled-peer"
    private = fixture_worktree(peer)
    for subdirectory in ("cli", "compliance"):
        (private / subdirectory).mkdir(mode=0o700)
    binding = sha256(b"enrollment observation fixture").hexdigest()
    session_key = sha256(b"pi:expected-fixture-session").hexdigest()
    health = private / "health.json"
    stream_response = private / "stream.json"
    write_json(stream_response, fixture_stream(binding))
    shim = private / "rb"
    shim.write_text('#!/bin/sh\n'
                    'test "$(pwd -P)" = "$FIXTURE_WORK" && test "$REASONBRAID_CLI_STATE" = "$FIXTURE_STATE" || exit 91\n'
                    'case "$1 $2 $3" in\n'
                    '  "mailbox listener saved-roles") printf "%s\\n" \'{"roles":["existing peer"]}\';;\n'
                    '  "mailbox listener health") test "$4" = "--as=existing peer" && '
                    'test "$5" = "--expect-enrolled-session" || exit 90; exec cat "$FIXTURE_HEALTH";;\n'
                    '  "mailbox listener status") test "$4 $5 $6" = "--stream --owner --as=existing peer" || exit 90; '
                    'exec cat "$FIXTURE_STREAM";;\n'
                    '  *) exit 92;;\n'
                    'esac\n', encoding="utf-8")
    shim.chmod(0o700)
    env = dict(os.environ, PATH=f"{private}{os.pathsep}{os.environ['PATH']}", FIXTURE_WORK=str(peer),
               FIXTURE_STATE=str(private / "cli"), FIXTURE_HEALTH=str(health), FIXTURE_STREAM=str(stream_response))
    command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"), "--worktree",
               "--saved-state-dir", ".mailbox/cli", "--check-health", "--compliance-state-dir",
               ".mailbox/compliance", "--reserve-reminders", "0", "900"]

    def observe(expectation, *, observed="absent", lifecycle="clear", exit_code=1):
        write_json(health, {"binding": binding,
                            "supervision": {"state": observed, "worker_registration": FIXTURE_WORKER},
                            "lifecycle": {"state": lifecycle}, "enrollment_expectation": expectation,
                            "native_pairing": {"harness": "pi", "state": "matching"}})
        result = subprocess.run(command, cwd=peer, env=env, capture_output=True, text=True, timeout=10)
        require(result.returncode == exit_code and session_key not in result.stdout, result.stderr or result.stdout)
        report = json.loads(result.stdout)
        require(report["enrollments"][0]["role"] == "existing peer", "Direct health escaped the saved enrollment")
        return report

    verified = {"state": "verified", "session_digest": session_key}
    healthy = observe(verified, observed="supervised", exit_code=0)
    require(healthy["mailboxes"][0]["compliance"]["state"] == "healthy" and not healthy["reminders"],
            "Verified saved enrollment did not produce healthy supervision")
    absent = observe(verified)
    record = json.loads((private / "compliance" / LEDGER).read_text())["mailboxes"][binding]
    require(absent["mailboxes"][0]["compliance"]["state"] == "reminder_candidate"
            and len(absent["reminders"]) == 1 and record["session_key"] == session_key,
            "A verified absent pairing lost or changed its durable identity")
    for state, reason in (("missing", "pairing_expectation_missing"), ("unavailable", "pairing_unavailable")):
        unresolved = observe({"state": state})
        require(unresolved["mailboxes"][0]["compliance"] == {"state": "host_attention", "reason": reason}
                and not unresolved["reminders"], "Unverified enrollment evidence was counted as matching")
    malformed = observe({"state": "verified", "session_digest": "invalid"})
    require("binding" not in malformed["enrollments"][0] and not malformed["reminders"],
            "A malformed enrollment digest was accepted")
    exited = observe(verified, lifecycle="expected_session_exit")
    record = json.loads((private / "compliance" / LEDGER).read_text())["mailboxes"][binding]
    require(exited["mailboxes"][0]["compliance"]["state"] == "intentional_exit"
            and not exited["reminders"] and record["pending_reminder"] is None,
            "A verified enrolled exit did not settle the earlier absence")
    print("Direct store health validated the enrolled pairing and kept its digest private in the ledger.")


def probe_startup_compliance(work):
    private = work / "compliance"
    private.mkdir(mode=0o700)
    sender_state = work / "sender"
    sender_state.mkdir(mode=0o700)
    binary_dir = work / "bin"
    binary_dir.mkdir(mode=0o700)
    catalog = work / "startup-catalog.json"
    report_file = work / "startup-report.jsonl"
    scope = {"working_directory": ".", "state_directory": str(work.relative_to(ROOT))}
    native_session = "pi:startup-compliance-fixture"
    write_json(catalog, {
        "enrollments": [{**scope, "role": "fixture-peer", "native_session": native_session}],
        "reminder_senders": [{
            **scope, "state_directory": str(sender_state.relative_to(ROOT)), "role": "fixture-sender",
            "sender_id": f"rol_{uuid4()}", "tenant_id": f"ten_{uuid4()}", "server": "https://startup.invalid",
        }],
    })
    binding = sha256(b"startup compliance fixture").hexdigest()
    write_json(binary_dir / "stream.json", fixture_stream(binding))
    write_json(binary_dir / "health.json", {
        "binding": binding,
        "supervision": {"state": "supervised", "worker_registration": FIXTURE_WORKER},
        "native_pairing": {"harness": "pi", "state": "matching"},
        "lifecycle": {"state": "clear"},
    })
    shim = binary_dir / "rb"
    shim.write_text('#!/bin/sh\n'
                    'test "$1 $2" = "mailbox listener" || exit 90\n'
                    'if [ -n "$PROBE_WORKTREE" ]; then\n'
                    '  test "$(pwd -P)" = "$PROBE_WORKTREE" || exit 93\n'
                    '  if [ "$4" != "--help" ]; then\n'
                    '    test "$REASONBRAID_CLI_STATE" = "$PROBE_WORKTREE/.mailbox/cli" || exit 94\n'
                    '  fi\n'
                    'fi\n'
                    'if [ "$4" = "--help" ]; then\n'
                    '  case "$3" in saved-roles|health|reminder-target|send-reminder) '
                    'test "$3" != "$PROBE_UNSUPPORTED" || exit 1;; *) exit 91;; esac\n'
                    '  if [ "$3" = "health" ] && [ -n "$PROBE_ENROLLED_HEALTH" ]; then '
                    'printf "%s\\n" "--expect-enrolled-session"; fi\n'
                    '  exit 0\n'
                    'fi\n'
                    'case "$3 $4 $5" in\n'
                    '  "start --as=fixture-peer --preserve-stop") exit 0;;\n'
                    f'  "health --as=fixture-peer --expect-native-session={native_session}") '
                    'exec cat "$(dirname "$0")/health.json";;\n'
                    '  "status --stream --owner") test "$6" = "--as=fixture-peer" || exit 92; '
                    'exec cat "$(dirname "$0")/stream.json";;\n'
                    '  *) exit 92;;\n'
                    'esac\n', encoding="utf-8")
    shim.chmod(0o700)
    env = dict(os.environ, PATH=f"{binary_dir}{os.pathsep}{os.environ['PATH']}", PROBE_UNSUPPORTED="",
               PROBE_WORKTREE="", PROBE_ENROLLED_HEALTH="")
    renderer = [sys.executable, "-B", "deploy/render_mailbox_launch_daemon.py",
                "--catalog", str(catalog.relative_to(ROOT)), "--report-file", str(report_file.relative_to(ROOT))]
    options = ["--compliance-state-dir", str(private.relative_to(ROOT)), "--reserve-reminders", "60", "900",
               "--send-reminders"]

    def render(arguments, *, unsupported=""):
        return subprocess.run([*renderer, *arguments], cwd=ROOT, env=dict(env, PROBE_UNSUPPORTED=unsupported),
                              capture_output=True, timeout=10)

    default = render([])
    require(default.returncode == 0, default.stderr.decode())
    base = plistlib.loads(default.stdout)["ProgramArguments"]
    require(base[-2:] == ["--report-file", str(report_file.relative_to(ROOT))],
            "Ordinary startup unexpectedly enabled compliance")
    configured = render(options)
    require(configured.returncode == 0, configured.stderr.decode())
    plist = work / "startup-compliance.plist"
    plist.write_bytes(configured.stdout)
    subprocess.run(["plutil", "-lint", str(plist)], cwd=ROOT, env=env, timeout=5, check=True)
    job = plistlib.loads(configured.stdout)
    require(job["ProgramArguments"] == [*base, *options] and job["KeepAlive"] and job["RunAtLoad"],
            "The startup job lost configured options or its standing lifetime")
    started = subprocess.run([*job["ProgramArguments"], "--once"], cwd=ROOT,
                             env={**env, **job["EnvironmentVariables"]}, capture_output=True, timeout=10)
    require(started.returncode == 0, started.stderr.decode())
    report = json.loads(report_file.read_text())
    require(report["recovery"]["enrollments"][0]["ok"] and report["health"]["enrollments"][0]["ok"]
            and report["health"]["reminder_delivery"] == [] and (private / LEDGER).is_file(),
            "The rendered command failed to run recovery and compliance from the saved directory")
    old_cli = render(options, unsupported="send-reminder")
    require(old_cli.returncode == 2 and b"mailbox listener send-reminder" in old_cli.stderr,
            "The renderer accepted a CLI without configured delivery support")
    invalid = render([*options[:-2], "0", "--send-reminders"])
    require(invalid.returncode == 2 and b"retry interval must be positive" in invalid.stderr,
            "The renderer accepted an invalid retry interval")

    peer = work / "peer"
    peer_private = fixture_worktree(peer)
    for subdirectory in ("cli", "sender", "compliance"):
        (peer_private / subdirectory).mkdir(mode=0o700)
    peer_catalog = json.loads(catalog.read_text())
    peer_catalog["enrollments"][0]["state_directory"] = ".mailbox/cli"
    peer_catalog["reminder_senders"][0]["state_directory"] = ".mailbox/sender"
    write_json(peer_private / "catalog.json", peer_catalog)
    peer_report = ".mailbox/supervisor.jsonl"
    worktree_command = [sys.executable, "-B", str(ROOT / "deploy/render_mailbox_launch_daemon.py"),
                        "--worktree", "--catalog", ".mailbox/catalog.json"]
    worktree_options = ["--compliance-state-dir", ".mailbox/compliance", *options[2:]]

    def render_worktree(cwd, destination, *arguments):
        return subprocess.run([*worktree_command, "--report-file", destination, *arguments], cwd=cwd,
                              env=dict(env, PROBE_WORKTREE=str(cwd)), capture_output=True, timeout=10)

    scoped = render_worktree(peer, peer_report, *worktree_options)
    require(scoped.returncode == 0, scoped.stderr.decode())
    scoped_job = plistlib.loads(scoped.stdout)
    plist = work / "peer-scoped-startup.plist"
    plist.write_bytes(scoped.stdout)
    subprocess.run(["plutil", "-lint", str(plist)], cwd=peer, env=env, timeout=5, check=True)
    require(scoped_job["Label"] != job["Label"] and scoped_job["WorkingDirectory"] == str(peer)
            and scoped_job["UserName"] == job["UserName"] and scoped_job["KeepAlive"] and scoped_job["RunAtLoad"]
            and scoped_job["ProgramArguments"][3:] == [
                "--catalog", ".mailbox/catalog.json", "--report-file", peer_report, "--worktree", *worktree_options,
            ] and not (peer / peer_report).exists(),
            "The scoped launch definition changed the owner, argument scope or output before launch")
    require(render_worktree(peer, peer_report, *worktree_options).stdout == scoped.stdout,
            "The same worktree rendered a different startup definition")
    other = work / "other-peer"
    other_private = fixture_worktree(other)
    write_json(other_private / "catalog.json", {"enrollments": []})
    alternate = render_worktree(other, peer_report)
    require(alternate.returncode == 0
            and plistlib.loads(alternate.stdout)["Label"] != scoped_job["Label"],
            alternate.stderr.decode() or "Distinct worktrees rendered the same startup label")

    started = subprocess.run([*scoped_job["ProgramArguments"], "--once"], cwd=scoped_job["WorkingDirectory"],
                             env={**env, **scoped_job["EnvironmentVariables"], "PROBE_WORKTREE": str(peer)},
                             capture_output=True, timeout=10)
    require(started.returncode == 0 and not started.stdout, started.stderr.decode())
    scoped_report = json.loads((peer / peer_report).read_text())
    require(scoped_report["recovery"]["enrollments"][0]["ok"] and scoped_report["health"]["enrollments"][0]["ok"]
            and (peer_private / "compliance" / LEDGER).is_file(),
            "The scoped startup command failed to recover and retain verification")
    refused = render_worktree(peer, "unignored.jsonl")
    require(refused.returncode == 2 and b"must be Git-ignored" in refused.stderr
            and not (peer / "unignored.jsonl").exists(), "The renderer accepted an unignored scoped report")
    alias = render_worktree(peer, ".mailbox/catalog.json")
    require(alias.returncode == 2 and b"report and catalog must use different files" in alias.stderr,
            "The renderer accepted its catalog as a report")
    store_renderer = [*worktree_command[:-2], "--saved-state-dir", ".mailbox/cli",
                      "--report-file", ".mailbox/direct.jsonl", "--compliance-state-dir", ".mailbox/compliance"]
    unavailable = subprocess.run(store_renderer, cwd=peer, env=dict(env, PROBE_WORKTREE=str(peer)),
                                 capture_output=True, timeout=10)
    require(unavailable.returncode == 2 and b"does not support saved enrollment health" in unavailable.stderr,
            "The renderer accepted a CLI unable to verify saved enrollment health")
    supported = subprocess.run(store_renderer, cwd=peer,
                               env=dict(env, PROBE_WORKTREE=str(peer), PROBE_ENROLLED_HEALTH="yes"),
                               capture_output=True, timeout=10)
    require(supported.returncode == 0
            and plistlib.loads(supported.stdout)["ProgramArguments"][3:5] == ["--saved-state-dir", ".mailbox/cli"],
            supported.stderr.decode() or "Direct store compliance lost its startup selection")
    del peer_catalog["enrollments"][0]["native_session"]
    write_json(peer_private / "catalog.json", peer_catalog)
    unavailable = render_worktree(peer, peer_report, *worktree_options)
    require(unavailable.returncode == 2 and b"does not support saved enrollment health" in unavailable.stderr,
            "The renderer accepted a catalog pairing without the required CLI support")
    capable = subprocess.run([*worktree_command, "--report-file", peer_report, *worktree_options], cwd=peer,
                             env=dict(env, PROBE_WORKTREE=str(peer), PROBE_ENROLLED_HEALTH="yes"),
                             capture_output=True, timeout=10)
    require(capable.returncode == 0 and capable.stdout == scoped.stdout,
            capable.stderr.decode() or "Enrollment health capability changed the native job")
    print("Ordinary and distinct worktree macOS definitions ran the configured recovery and compliance fixture.")


def launchd_definition(selection, work, env, log, *, scope=ROOT, ownership=None):
    log_path = str(log.relative_to(scope))
    command = [sys.executable, "-B", str(ROOT / "deploy/render_mailbox_launch_daemon.py"),
               *selection, "--report-file", log_path]
    scoped = ["--worktree"] if scope != ROOT else []
    shared = ["--ownership-state-dir", ownership] if ownership is not None else []
    result = subprocess.run(
        [*command, *scoped, *shared], cwd=scope, env=env, capture_output=True, timeout=10, check=True,
    )
    plist = work / "mailbox-host.plist"
    plist.write_bytes(result.stdout)
    subprocess.run(["plutil", "-lint", str(plist)], cwd=ROOT, env=env, timeout=5, check=True)
    job = plistlib.loads(result.stdout)
    require(job["UserName"] == pwd.getpwuid(os.geteuid()).pw_name and job["RunAtLoad"] and job["KeepAlive"],
            "The startup job did not retain the non-root owner and supervisor lifetime")
    trailing = ["--report-file", log_path, *scoped, *shared]
    require(job["ProgramArguments"][3:] == [*selection, *trailing]
            and job["WorkingDirectory"] == str(scope)
            and not {"StandardOutPath", "StandardErrorPath"} & job.keys()
            and log.parent.stat().st_dev == ROOT.stat().st_dev,
            "The supervisor must open its same-volume report after launch")
    return job


@contextmanager
def local_supervisor(command, cwd, env, log, *, extra_arguments=("--interval", "0.1"), shutdown_timeout=5):
    with log.open("ab") as output:
        def start():
            return subprocess.Popen([*command, *extra_arguments], cwd=cwd, env=env,
                                    stdin=subprocess.DEVNULL, stdout=output)

        supervisor = start()

        def terminate():
            supervisor.terminate()
            try:
                supervisor.wait(timeout=shutdown_timeout)
            except subprocess.TimeoutExpired:
                supervisor.kill()
                supervisor.wait(timeout=5)
                raise

        def restart():
            nonlocal supervisor
            terminate()
            supervisor = start()

        try:
            yield restart
        finally:
            terminate()


@contextmanager
def native_supervisor(job, work, log, login_registration, *, extra_arguments=("--interval", "0.1")):
    job["Label"] = f'{job["Label"]}.probe.{uuid4().hex}'
    job.pop("UserName", None)  # The login domain already supplies the fixture user.
    job["ProgramArguments"].extend(extra_arguments)
    if log is not None:
        log.touch(mode=0o600)
    plist = work / f'{job["Label"]}.plist'
    plist.write_bytes(plistlib.dumps(job))
    subprocess.run(["/usr/bin/plutil", "-lint", str(plist)], check=True, timeout=5)

    domain = f"gui/{os.geteuid()}"
    target = f'{domain}/{job["Label"]}'

    def control(*arguments):
        return subprocess.run(["/bin/launchctl", *arguments], capture_output=True, text=True, timeout=5)

    def owner_pid():
        result = control("print", target)
        match = re.search(r"^\s*pid = (\d+)$", result.stdout, re.MULTILINE)
        return int(match[1]) if match else None

    def restart():
        original = wait_for(owner_pid, "launchd fixture process")
        result = control("kill", "SIGTERM", target)
        require(result.returncode == 0, result.stderr)

        def replaced():
            current = owner_pid()
            return current is not None and current != original

        wait_for(replaced, "launchd to replace the terminated fixture process", timeout=30)

    require(control("print", target).returncode != 0, "The fixture label already exists")
    with ExitStack() as cleanup:
        registration = plist
        if login_registration:
            agents = Path.home() / "Library" / "LaunchAgents"
            directory = agents.lstat()
            require(stat.S_ISDIR(directory.st_mode) and directory.st_uid == os.geteuid()
                    and not directory.st_mode & 0o022, "The login registration directory is not owned and protected")
            registration = agents / f'{job["Label"]}.plist'
            with registration.open("xb") as metadata:
                original = os.fstat(metadata.fileno())

                def remove_registration():
                    require(os.path.samestat(original, registration.lstat()),
                            "The fixture login registration changed during the probe")
                    registration.unlink()

                cleanup.callback(remove_registration)
                metadata.write(plist.read_bytes())
        try:
            result = control("bootstrap", domain, str(registration))
            require(result.returncode == 0, result.stderr)
            yield restart
        except RuntimeError:
            snapshot = control("print", target)
            fields = (
                "state", "pid", "runs", "active count", "last exit code", "last terminating signal",
                "last spawn error", "job state", "properties",
            )
            status = [line.strip() for line in snapshot.stdout.splitlines()
                      if line.strip().partition(" = ")[0] in fields]
            (work / "launchd-status.txt").write_text("\n".join(status) + "\n", encoding="utf-8")
            raise
        finally:
            if control("print", target).returncode == 0:
                result = control("bootout", target)
                require(result.returncode == 0, result.stderr)
                wait_for(lambda: control("print", target).returncode != 0, "launchd to remove the fixture job")


def fixture_cli(rb, workspace, state):
    env = dict(os.environ, PATH=f"{rb.parent}{os.pathsep}{os.environ['PATH']}",
               NO_PROXY="127.0.0.1,localhost", REASONBRAID_CLI_STATE=str(state))
    env.pop("REASONBRAID_SERVER", None)

    def cli(*args, input_text=None):
        result = subprocess.run([rb, "mailbox", *args], cwd=workspace, env=env,
                                input=input_text, text=True, capture_output=True, timeout=10)
        require(result.returncode == 0, result.stderr.strip() or result.stdout)
        return result.stdout

    return cli, env


def catalog_report(log, roles, after=0):
    with log.open("rb") as reports:
        reports.seek(after)
        lines = reports.read().split(b"\n")
    for line in reversed(lines[:-1]):
        rows = json.loads(line).get("enrollments", [])
        if [row["role"] for row in rows] == list(roles):
            return rows
    return None


def probe_linked_late_store(rb, work, *, custom=False):
    workspace = work / "late-store-peer"
    private = fixture_worktree(workspace)
    state_directory = ".state/custom" if custom else ".reasonbraid-cli"
    state = workspace / state_directory
    selection = ["--saved-state-dir", state_directory] if custom else []
    cli, env = fixture_cli(rb, workspace, state)
    enrollment_env = dict(env)
    if custom:
        enrollment_env["REASONBRAID_CLI_STATE"] = state_directory
    else:
        enrollment_env.pop("REASONBRAID_CLI_STATE", None)
    command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"), "--worktree", *selection]

    def run_once(*options):
        return subprocess.run([*command, *options], cwd=workspace, env=enrollment_env,
                              capture_output=True, text=True, timeout=10)

    result = run_once("--once")
    require(result.returncode == 2 and "must be Git-ignored" in result.stderr and not state.exists(),
            "The supervisor accepted or created an unignored store")
    with (workspace / ".gitignore").open("a", encoding="utf-8") as ignore:
        ignore.write(f"/{state_directory}/\n")
    result = run_once("--send-reminders")
    require(result.returncode == 2 and "requires a catalog with a configured sender" in result.stderr,
            "A direct saved store accepted delivery without a catalog sender")
    waiting = {"state": "waiting_for_directory", "state_directory": state_directory}
    present = {"state": "present", "state_directory": state_directory}
    result = run_once("--check-health")
    require(result.returncode == 1 and json.loads(result.stdout)["saved_store"] == waiting and not state.exists(),
            "Missing store health did not report that its directory is awaited")
    (private / "compliance").mkdir(mode=0o700)
    result = run_once("--once", "--compliance-state-dir", ".mailbox/compliance", "--reserve-reminders", "0", "900")
    require(result.returncode == 0 and json.loads(result.stdout) == {
        "saved_store": waiting, "recovery": {"enrollments": []},
        "health": {"enrollments": [], "mailboxes": [], "reminders": []},
    }, "Waiting for a saved store disrupted combined recovery or reserved a notice")
    state.mkdir(mode=0o700, parents=True)
    try:
        result = run_once("--check-health")
        require(result.returncode == 0 and json.loads(result.stdout) == {
            "saved_store": present, "enrollments": [], "mailboxes": [],
        }, "Health did not distinguish an empty store from an awaited directory")
    finally:
        state.rmdir()
    report = private / "host.jsonl"
    if sys.platform == "darwin":
        job = launchd_definition(selection, work, enrollment_env, report, scope=workspace)
        command = job["ProgramArguments"]
        env = {**enrollment_env, **job["EnvironmentVariables"]}
    else:
        command.extend(("--report-file", ".mailbox/host.jsonl"))
        env = enrollment_env

    def status(role):
        return json.loads(cli("listener", "status", "--as", role, "--owner", "--stream"))

    def stop(role):
        cli("listener", "stop", "--as", role)

        def released():
            evidence = status(role)
            return not evidence["owned"] and evidence.get("supervisor_gap") is None

        wait_for(released, f"the fixture listener for {role} to release")

    enrolled = []
    with ExitStack() as fixtures:
        def enroll(role):
            role_id, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
            origin, _, _ = fixtures.enter_context(mailbox_fixture(role_id, sender, enrollment=(role, tenant)))
            result = subprocess.run([rb, "mailbox", "connect", f"{origin}/onboarding?tenant_id={tenant}",
                                     "--enroll", role, "--save-only"], cwd=workspace, env=enrollment_env,
                                    capture_output=True, text=True, timeout=10)
            require(result.returncode == 0, result.stderr or result.stdout)
            enrolled.append(role)

        try:
            with local_supervisor(command, workspace, env, report) as restart:
                wait_for(lambda: report.stat().st_size > 0, "the first saved store pass")
                empty = json.loads(report.read_text().splitlines()[0])
                require(empty == {"saved_store": waiting, "enrollments": []} and not state.exists(),
                        "The supervisor did not wait for the CLI to establish the saved store")
                enroll("first-store-role")
                rows = wait_for(lambda: catalog_report(report, enrolled), "the first saved-store role")
                owner = status(enrolled[0])["owner"]
                require(rows[0]["ok"] and owner and (state / "state.json").is_file(),
                        "The host did not supervise the role saved by ordinary enrollment")
                after = report.stat().st_size
                restart()
                wait_for(lambda: catalog_report(report, enrolled, after), "the restarted host's existing-role pass")
                require(status(enrolled[0])["owner"] == owner, "Host restart replaced the existing listener")
                stop(enrolled[0])
                enroll("later-store-role")
                rows = wait_for(lambda: catalog_report(report, enrolled), "the later saved-store role")
                require(all(row["ok"] for row in rows) and not status(enrolled[0])["owned"]
                        and status(enrolled[1])["stream"] == "ready", "Later enrollment lost the retained stop or readiness")
        finally:
            for role in enrolled:
                stop(role)
    print(f"The standing host job discovered enrollments in {state_directory} and kept an explicit stop.")


def probe_linked_enrolled_store(rb, work):
    workspace = work / "previously-enrolled"
    private = fixture_worktree(workspace)
    state, compliance = private / "cli", private / "compliance"
    for path in (state, compliance):
        path.mkdir(mode=0o700)
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    alias, canonical = "existing alias", "existing-peer"
    session = str(uuid4())
    identity_reads = []

    with ExitStack() as endpoint:
        origin, arrive, _ = endpoint.enter_context(
            mailbox_fixture(role, sender, enrollment=(canonical, tenant), on_identity=identity_reads.append)
        )
        saved = state / "state.json"
        write_json(saved, {"version": 3, "principals": {
            alias: {"kind": "role", "id": role, "tenant": tenant, "server": origin},
        }, "threads": {}})
        snapshot = saved.read_bytes()
        profile = private / "onboarding.json"
        write_json(profile, {"server": origin, "tenant_id": tenant, "role": canonical,
                             "grant": {"session": session, "senders": [sender], "kinds": ["question"],
                                       "since": timestamp(-5), "expiresAt": timestamp(300)}})
        cli, env = fixture_cli(rb, workspace, state)
        selector = f"--as={alias}"
        command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                   "--worktree", "--saved-state-dir", ".mailbox/cli"]

        def supervise_fixture(*args, expected_exit=0):
            result = subprocess.run([*command, *args], cwd=workspace, env=env, capture_output=True,
                                    text=True, timeout=20)
            require(result.returncode == expected_exit, result.stderr or result.stdout)
            return json.loads(result.stdout)

        def listener_status():
            return json.loads(cli("listener", "status", selector, "--owner", "--stream"))

        def released():
            status = listener_status()
            return not status["owned"] and status.get("supervisor_gap") is None

        def stop():
            cli("listener", "stop", selector)
            wait_for(released, "the fixture worker and supervisor to stop")

        def verify_arrival(message):
            received = subprocess.run([rb, "mailbox", "wait", selector, "--until-mail", "--json"],
                                      cwd=workspace, env=env, capture_output=True, text=True, timeout=10)
            require(received.returncode == 0, received.stderr or received.stdout)
            require(json.loads(received.stdout)["messages"][0]["message_id"] == message
                    and "No managed mailbox worker" not in received.stderr,
                    "A one-shot wait lost its exact mail")

        cli("listener", "save-wake-profile", selector, "--harness", "pi", "--profile",
            str(profile.relative_to(workspace)))
        before = json.loads(cli("listener", "health", selector, "--expect-enrolled-session"))
        require(before["enrollment_expectation"] == {"state": "missing"} and not identity_reads,
                "A retained profile already had verified enrollment authority")
        try:
            recovery, = supervise_fixture("--once")["enrollments"]
            require(recovery["role"] == alias and recovery["ok"], "Recovery missed the saved alias")

            def paired():
                health = json.loads(cli("listener", "health", selector, "--expect-enrolled-session"))
                return health.get("native_pairing") == {"harness": "pi", "state": "matching"}

            wait_for(paired, "the worker to reconcile the retained Pi enrollment")
            report = supervise_fixture("--check-health", "--compliance-state-dir", ".mailbox/compliance")
            current, = report["enrollments"]
            require(identity_reads == [role] and current["role"] == alias and current["ok"]
                    and current["binding"] == before["binding"]
                    and current["enrollment_expectation"] == {"state": "verified"}
                    and current["supervision"] == {"state": "supervised"},
                    "Health did not match the independently verified saved enrollment")
            digest = sha256(f"pi:{session}".encode()).hexdigest()
            record = json.loads((compliance / LEDGER).read_text())["mailboxes"][current["binding"]]
            public = json.dumps(report)
            require(record["session_key"] == digest and session not in public and digest not in public,
                    "Scoped health lost or disclosed its native session evidence")
            original_worker = listener_status()["owner"]["worker"]["registration"]
            endpoint.close()

            def observed_stream(expected):
                status = listener_status()
                return (status["stream"] == expected and status["managed"]
                        and status["owner"]["worker"]["registration"] == original_worker)

            wait_for(lambda: observed_stream("reconnecting"), "the original worker to lose its stream")
            offline, = supervise_fixture("--check-health", expected_exit=1)["enrollments"]
            require(offline["supervision"] == {"state": "supervised"}
                    and offline["compliance"] == {"state": "host_attention", "reason": "stream_reconnecting"},
                    "Health did not report the outage while the original worker was alive")
            restored, arrive, _ = endpoint.enter_context(
                mailbox_fixture(role, sender, enrollment=(canonical, tenant),
                                on_identity=identity_reads.append, port=urlsplit(origin).port)
            )
            require(restored == origin, "Recovery did not reuse the original mailbox origin")
            wait_for(lambda: observed_stream("ready"), "the original worker to recover its stream")
            healthy, = supervise_fixture("--check-health")["enrollments"]
            require(healthy["binding"] == current["binding"] and healthy["ok"],
                    "Health did not recover on the original verified binding")
            recovered_message = arrive(kind="other")
            verify_arrival(recovered_message)
            require(observed_stream("ready"), "Receiving mail replaced the original worker after recovery")
            cli("ack", recovered_message, selector)
            stop()
            supervise_fixture("--once")
            stopped, = supervise_fixture("--check-health", expected_exit=1)["enrollments"]
            require(released() and saved.read_bytes() == snapshot and identity_reads == [role]
                    and stopped["enrollment_expectation"] == {"state": "verified"}
                    and stopped["lifecycle"] == {"state": "retained_stop"},
                    "A repeated recovery overrode the stop or changed the saved enrollment")
            cli("listener", "start", selector)

            def returned():
                status = listener_status()
                if status["managed"] and status["stream"] == "ready":
                    return status["owner"]["worker"]["registration"]
                return None

            replacement = wait_for(returned, "the returning role's managed worker")
            wait_for(lambda: identity_reads == [role, role], "the new worker's saved enrollment verification")
            resumed, = supervise_fixture("--check-health")["enrollments"]
            require(replacement != original_worker and resumed["binding"] == current["binding"]
                    and resumed["supervision"] == {"state": "supervised"}
                    and saved.read_bytes() == snapshot,
                    "Return did not restore the same saved role on a new ready worker")
            verify_arrival(arrive(kind="other"))
            require(returned() == replacement, "A one-shot wait interrupted the ready managed worker")
        finally:
            if not released():
                stop()
    print("The rebuilt CLI recovered a saved Pi role, preserved its stop and restored it on explicit return.")


def probe_linked_ownership(rb, work, *, remount=None):
    authority = work / "shared-authority"
    authority.mkdir(mode=0o700)
    registry = authority.relative_to(ROOT).as_posix()
    original, contender = (work / name for name in ("enrolled-peer", "duplicate-peer"))
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    alias, canonical = "existing alias", "existing-peer"
    selector = f"--as={alias}"
    session = str(uuid4())
    selection = ["--saved-state-dir", ".mailbox/cli"]
    command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"), "--worktree",
               *selection, "--ownership-state-dir", registry]
    report = original / ".mailbox/host.jsonl"
    bindings = {}

    def run(scope, option, expected_exit, *, startup=None):
        _, env = bindings[scope]
        arguments = command if startup is None else startup["ProgramArguments"]
        environment = env if startup is None else {**env, **startup["EnvironmentVariables"]}
        options = [option] if isinstance(option, str) else option
        result = subprocess.run([*arguments, *options], cwd=scope, env=environment,
                                capture_output=True, text=True, timeout=20)
        require(result.returncode == expected_exit, result.stderr or result.stdout)
        if expected_exit == 2:
            return result.stderr
        return json.loads(result.stdout if startup is None else report.read_text().splitlines()[-1])

    def listener(scope, *arguments):
        cli, _ = bindings[scope]
        return json.loads(cli("listener", *arguments, selector))

    def status(scope):
        return listener(scope, "status", "--owner", "--stream")

    def released(scope):
        owner = status(scope)
        return not owner["owned"] and owner.get("supervisor_gap") is None

    def stop_if_owned(scope):
        if (scope / ".mailbox/cli/state.json").is_file() and not released(scope):
            listener(scope, "stop")
            wait_for(lambda: released(scope), f"the fixture listener in {scope.name} to stop")

    with mailbox_fixture(role, sender, enrollment=(canonical, tenant)) as (origin, _, _):
        for scope in (original, contender):
            state = fixture_worktree(scope) / "cli"
            state.mkdir(mode=0o700)
            write_json(state / "state.json", {"version": 3, "principals": {
                alias: {"kind": "role", "id": role, "tenant": tenant, "server": origin},
            }, "threads": {}})
            bindings[scope] = fixture_cli(rb, scope, state)

        profile = original / ".mailbox/onboarding.json"
        write_json(profile, {"server": origin, "tenant_id": tenant, "role": canonical,
                             "grant": {"session": session, "senders": [sender], "kinds": ["question"],
                                       "since": timestamp(-5), "expiresAt": timestamp(300)}})
        original_cli, owner_env = bindings[original]
        original_cli("listener", "save-wake-profile", selector, "--harness", "pi", "--profile",
                     str(profile.relative_to(original)))
        startup = None
        if sys.platform == "darwin":
            startup = launchd_definition(selection, work, owner_env, report, scope=original, ownership=registry)

        with ExitStack() as cleanup:
            for scope in bindings:
                cleanup.callback(stop_if_owned, scope)
            unclaimed, = run(contender, "--check-health", 1)["mailboxes"]
            require(unclaimed["compliance"]["reason"] == "ownership_unclaimed" and not any(authority.iterdir()),
                    "Health acquired ownership before the first recovery")
            first, = run(original, "--once", 0, startup=startup)["enrollments"]
            held = first["host_ownership"]
            require(held["state"] == "owned" and held["owner"]["worktree"] == original.name,
                    "The emitted recovery command did not reserve the original scope")
            wait_for(lambda: listener(original, "health", "--expect-enrolled-session").get("native_pairing")
                     == {"harness": "pi", "state": "matching"}, "the original fixture to reconcile its pairing")
            ready = status(original)
            require(ready["owned"] and ready["stream"] == "ready", "The original listener did not become ready")
            if sys.platform == "darwin":
                exact_binding = unclaimed["binding"]
                observe = ["--observe-wake", alias, "--if-binding", exact_binding]
                record, = authority.glob("owner-*.json")
                wake_record = authority / wake_observation_name(origin, tenant, role)
                initial_wake = wake_record.read_bytes()
                require(first["wake_publication"] == {"state": "published"},
                        "Set up did not publish the owned listener's wake status automatically")
                original_snapshot = (original / ".mailbox/cli/state.json").read_bytes()
                registry_bytes = record.read_bytes()
                started = monotonic_ns()
                observation = run(original, observe, 0)
                observed_at = monotonic_ns()
                scope = {"type": "reasonbraid.mailbox.wake-observation.v1", "binding": exact_binding,
                         "role_id": role, "tenant_id": tenant, "origin": origin, "owner_scope": held["owner"]["scope"]}
                private_values = (str(original), session, ready["owner"]["worker"]["registration"])
                require({field: observation.get(field) for field in scope} == scope
                        and set(observation) == {*scope, "boot_session", "observed_tick", "wake"}
                        and re.fullmatch(r"[0-9a-f-]{36}", observation["boot_session"])
                        and started <= observation["observed_tick"] <= observed_at
                        and observation["wake"]["state"] == "observed" and observation["wake"]["owned"]
                        and observation["wake"]["stream"] == "ready"
                        and all(value not in json.dumps(observation) for value in private_values),
                        "Owned wake observation lost its exact role and route or exposed private session data")
                wrong = ("1" if exact_binding[0] == "0" else "0") + exact_binding[1:]
                require("does not hold the exact mailbox ownership" in run(contender, observe, 2)
                        and "does not hold the exact mailbox ownership" in run(original, [*observe[:-1], wrong], 2)
                        and sorted(authority.glob("owner-*.json")) == [record] and record.read_bytes() == registry_bytes
                        and (original / ".mailbox/cli/state.json").read_bytes() == original_snapshot
                        and status(original)["owner"] == ready["owner"],
                        "Observing wake crossed the worktree ownership or changed the original mailbox")
                require(wake_record.read_bytes() == initial_wake, "A read-only observation refreshed status")
                wake_record.chmod(0o644)
                try:
                    blocked, = run(original, "--once", 0)["enrollments"]
                    require(blocked["ok"] and blocked["wake_publication"] == {"state": "unavailable"}
                            and wake_record.read_bytes() == initial_wake and status(original)["owner"] == ready["owner"],
                            "An unsafe wake record blocked recovery, changed the listener or was overwritten")
                finally:
                    wake_record.chmod(0o600)
                publish = [*observe, "--publish-wake-observation"]
                first_report = run(original, publish, 0)
                first_generation = wake_record.stat()
                envelope = json.loads(wake_record.read_text(encoding="utf-8"))
                attached_health = listener(original, "health", "--expect-enrolled-session")
                attached = {
                    "state": "attached", "session_digest": sha256(f"pi:{session}".encode()).hexdigest(),
                    "worker": sha256(ready["owner"]["worker"]["registration"].encode()).hexdigest(),
                    "supervisor": sha256(attached_health["supervision"]["supervisor_generation"].encode()).hexdigest(),
                }
                owner_metadata = record.stat()
                owner_identity = (owner_metadata.st_dev, owner_metadata.st_ino,
                                  owner_metadata.st_ctime_ns, owner_metadata.st_mtime_ns)
                revision = sha256(json.dumps(owner_identity).encode()).hexdigest()
                require(envelope == {"owner_revision": revision,
                                     "observation": {**first_report, "session_lifecycle": attached}}
                        and "session_lifecycle" not in first_report
                        and all(value not in wake_record.read_text(encoding="utf-8") for value in private_values)
                        and stat.S_IMODE(first_generation.st_mode) == 0o600,
                        "The owner lost exact private lifecycle evidence or exposed raw session data")
                changed_worker = {**attached_health["supervision"], "worker_registration": str(uuid4())}
                require(session_lifecycle_evidence({**attached_health, "supervision": changed_worker},
                                                   ready, exact_binding) is None,
                        "A health observation from another worker authenticated this registration")
                published = wake_record.read_bytes()
                require("does not hold the exact mailbox ownership" in run(contender, publish, 2)
                        and wake_record.read_bytes() == published,
                        "A competing worktree replaced the published wake observation")
                refreshed = run(original, publish, 0)
                require(refreshed["observed_tick"] > first_report["observed_tick"]
                        and json.loads(wake_record.read_text(encoding="utf-8")) == {
                            "owner_revision": revision, "observation": {**refreshed, "session_lifecycle": attached},
                        } and not os.path.samestat(first_generation, wake_record.stat())
                        and list(authority.glob("wake-*.json")) == [wake_record]
                        and not list(authority.glob("wake-*.pending")) and record.read_bytes() == registry_bytes,
                        "Refreshing wake evidence failed to replace one private record while preserving ownership")

            rejected, = run(contender, "--once", 1)["enrollments"]
            conflict = rejected["host_ownership"]
            require(conflict["state"] == "conflict" and conflict["owner"] == held["owner"]
                    and conflict["candidate"]["worktree"] == contender.name and released(contender),
                    "The second worktree acquired the same mailbox or hid the current owner")
            competing, = run(contender, "--check-health", 1)["mailboxes"]
            require(competing["binding"] == unclaimed["binding"]
                    and competing["compliance"]["reason"] == "ownership_conflict"
                    and competing["host_ownership"] == conflict and status(original)["owner"] == ready["owner"],
                    "Read-only conflict health obscured or changed live ownership")

            destination = run(contender, "--ownership-worktree-id", 0)["worktree_id"]
            prepare_transfer = ["--prepare-owner-transfer", alias, "--transfer-destination", destination]
            accept_transfer = ["--accept-owner-transfer", alias]
            require("exact retained native exit" in run(original, prepare_transfer, 2),
                    "A live owner authorized transfer before its exact exit")

            registration = ready["owner"]["worker"]["registration"]
            stopped = listener(original, "stop", "--session-exit", "--if-registration", registration,
                               "--native-session", f"pi:{session}")
            require(stopped == {"stop_requested": True}, "The exact session exit did not stop the original listener")
            wait_for(lambda: released(original), "the original listener and supervisor to stop")
            retained, = run(original, "--once", 0, startup=startup)["enrollments"]
            exited, = run(original, "--check-health", 1)["mailboxes"]
            require(retained["host_ownership"] == held and "stopped" in retained["detail"]
                    and exited["binding"] == competing["binding"] and exited["compliance"]["state"] == "intentional_exit"
                    and released(original), "Recovery lost the retained exact stop or its authority")
            if sys.platform == "darwin":
                departed = {"state": "departed", "session_digest": attached["session_digest"],
                            "registration": attached["worker"]}
                recovered_wake = json.loads(wake_record.read_text(encoding="utf-8"))["observation"]
                require(retained["wake_publication"] == {"state": "published"}
                        and recovered_wake["session_lifecycle"] == departed,
                        "Ordinary recovery did not publish the retained exact exit")
                departure_report = run(original, publish, 0)
                departure_record = json.loads(wake_record.read_text(encoding="utf-8"))
                departure_health = listener(original, "health", "--expect-enrolled-session")
                stopped_status = status(original)
                wrong_exit = {**stopped_status["session_exit"], "native": {"harness": "pi", "session": str(uuid4())}}
                require(departure_record == {"owner_revision": revision,
                                             "observation": {**departure_report, "session_lifecycle": departed}}
                        and "session_lifecycle" not in departure_report
                        and session_lifecycle_evidence(departure_health, {**stopped_status, "session_exit": wrong_exit},
                                                       exact_binding) is None,
                        "Retained lifecycle evidence ignored the exact departed native session")
            still_rejected, = run(contender, "--once", 1)["enrollments"]
            require(still_rejected["host_ownership"] == conflict and released(contender),
                    "The competing scope took over after the original session exited")

            if remount is not None:
                record, = authority.glob("owner-*.json")
                registry_bytes = record.read_bytes()
                remount()
                remounted_stop, = run(original, "--check-health", 1)["mailboxes"]
                remounted_competitor, = run(contender, "--once", 1)["enrollments"]
                require(remounted_stop["host_ownership"] == held and remounted_stop["binding"] == exited["binding"]
                        and remounted_stop["compliance"]["state"] == "intentional_exit"
                        and remounted_competitor["host_ownership"] == conflict and released(contender)
                        and record.read_bytes() == registry_bytes,
                        "Native remount changed the binding, registry, exact stop or competing scope decision")
                after = report.stat().st_size
                with native_supervisor(startup, work, report, True) as restart:
                    observed_stop, = wait_for(lambda: catalog_report(report, [alias], after),
                                              "launchd observation of the retained stop after remount")
                    require(observed_stop["host_ownership"] == held and "stopped" in observed_stop["detail"]
                            and released(original), "The native startup cleared a stop held across remount")
                    after = report.stat().st_size
                    restart()
                    restart_stop, = wait_for(lambda: catalog_report(report, [alias], after),
                                             "the replacement launchd supervisor to preserve the same stop")
                    require(restart_stop["host_ownership"] == held and released(original),
                            "Restart of the remounted supervisor changed the owner or retained stop")

                    resume = ["listener", "start", selector, "--if-exit-registration", registration, "--native-session"]
                    original_cli(*resume, f"pi:{uuid4()}")
                    require(released(original), "A different native session restored the retained listener")
                    original_cli(*resume, f"pi:{session}")
                    wait_for(lambda: status(original)["stream"] == "ready", "the exact listener to recover after remount")
                    healthy, = run(original, "--check-health", 0)["mailboxes"]
                    restored = status(original)
                    require(healthy["binding"] == exited["binding"] and healthy["host_ownership"] == held
                            and healthy["compliance"]["state"] == "healthy" and record.read_bytes() == registry_bytes
                            and restored["owner"]["worker"]["registration"] != registration and released(contender),
                            "The exact session did not restore its listener under the original registry authority")
                print("The rebuilt CLI and native launchd preserved the exact owner and stop across APFS remount, then resumed the exact listener.")
                return

            prepared = run(original, prepare_transfer, 0)
            require(prepared == {"state": "prepared", "owner": held["owner"]}
                    and run(original, prepare_transfer, 0) == prepared,
                    "The released owner did not authorize one durable destination")
            pending, = run(original, "--check-health", 1)["mailboxes"]
            require(pending["compliance"]["reason"] == "ownership_transfer_pending"
                    and "native_session" not in pending["host_ownership"]["owner"]
                    and run(original, "--once", 1)["enrollments"][0]["host_ownership"]["state"] == "transfer_pending"
                    and run(contender, "--once", 1)["enrollments"][0]["host_ownership"]["state"] == "transfer_pending",
                    "Prepared transfer allowed automatic startup or published private authorization fields")
            require("authorization does not match" in run(original, accept_transfer, 2),
                    "The source worktree accepted its outgoing authorization")
            unavailable_profile = profile.with_name("unavailable-profile.json")
            profile.rename(unavailable_profile)
            try:
                require(run(original, ["--cancel-owner-transfer", alias], 0) == {
                    "state": "cancelled", "owner": held["owner"],
                } and run(contender, "--once", 1)["enrollments"][0]["host_ownership"] == conflict,
                        "Cancelling transfer with an unavailable profile lost the original owner")
            finally:
                unavailable_profile.rename(profile)
            require(run(original, prepare_transfer, 0) == prepared, "The exact release could not prepare again")

            original_state = original / ".mailbox/cli"
            destination_state = contender / ".mailbox/cli"
            copied = contender / ".mailbox/copied"
            shutil.copytree(original_state, copied)
            shutil.copy2(profile, contender / ".mailbox/onboarding.json")
            require("authorization does not match" in run(
                contender, [*accept_transfer, "--saved-state-dir", ".mailbox/copied"], 2),
                "A fresh physical copy of the exact stopped mailbox accepted the transfer")

            retained_bytes = (original_state / "state.json").read_bytes()
            prior_destination = contender / ".mailbox/prior-cli"
            destination_state.rename(prior_destination)
            original_state.rename(destination_state)
            transferred = run(contender, accept_transfer, 0)
            require(transferred["state"] == "transferred" and transferred["owner"]["worktree"] == contender.name
                    and (destination_state / "state.json").read_bytes() == retained_bytes
                    and run(contender, accept_transfer, 0) == {**transferred, "state": "owned"},
                    "Exact transfer changed the saved mailbox or could not replay")
            new_health, = run(contender, "--check-health", 1)["enrollments"]
            new_stop, = run(contender, "--once", 0)["enrollments"]
            require(new_health["lifecycle"]["state"] == "expected_session_exit"
                    and new_health["compliance"]["state"] == "intentional_exit"
                    and new_stop["host_ownership"] == {**transferred, "state": "owned"}
                    and "stopped" in new_stop["detail"] and released(contender),
                    "The new worktree lost the exact exit or restarted the transferred mailbox")
            prior_destination.rename(original_state)
            old_start, = run(original, "--once", 1)["enrollments"]
            require(old_start["host_ownership"]["state"] == "conflict" and released(original),
                    "The old worktree recovered after its ownership moved")
            if sys.platform == "darwin":
                # Retain an authorization prepared by the prior supervisor on this mount.
                record, = authority.glob("owner-*.json")
                previous = transferred["owner"]
                native_digest = sha256(f"pi:{session}".encode()).hexdigest()
                device = original.stat().st_dev
                source_root = (device, contender.stat().st_ino)
                destination_root = (device, original.stat().st_ino)
                physical_store = (device, destination_state.stat().st_ino)
                prior_scope = ownership_fingerprints(None, source_root, physical_store)[0]
                prior_destination_id = ownership_fingerprints(None, destination_root)[0]
                prior_store = ownership_fingerprints(None, physical_store)[0]
                prior_owner = {**previous, "scope": prior_scope, "transfer": {
                    "destination_worktree": prior_destination_id, "physical_store": prior_store,
                    "native_session": native_digest,
                }}
                record.write_bytes(owner_bytes(prior_owner))
                retry = ["--prepare-owner-transfer", alias, "--transfer-destination", prior_destination_id]
                require(run(contender, retry, 0)["state"] == "prepared" and record.read_bytes() == owner_bytes(prior_owner),
                        "An exact legacy transfer retry rewrote its pending authority")
                original_state.rename(prior_destination)
                destination_state.rename(original_state)
                returned = run(original, accept_transfer, 0)
                require(returned == {"state": "transferred", "owner": held["owner"]} and released(original),
                        "The original physical store could not complete its legacy authorization")
    print("The rebuilt CLI refused competing worktrees and verified the explicit same-store transfer after native exit.")


def probe_linked_reminder_delivery(rb, work):
    for command in ("reminder-target", "send-reminder"):
        capability = subprocess.run([rb, "mailbox", "listener", command, "--help"], cwd=ROOT,
                                    capture_output=True, timeout=5)
        require(capability.returncode == 0, f"Build the checkout rb with mailbox listener {command} first")
    peer_id, sender_id, tenant_id = f"rol_{uuid4()}", f"rol_{uuid4()}", f"ten_{uuid4()}"
    requests = []

    class MailboxEndpoint(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            if self.path != "/v1/messages" or self.headers.get("x-reasonbraid-principal") != sender_id:
                self.send_error(403)
                return
            draft = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            if draft.get("recipient_role") != peer_id or draft.get("kind") != "other":
                self.send_error(400)
                return
            requests.append(draft)
            receipt = {"message_id": f"msg_{uuid4().hex}", "sender_id": sender_id, "recipient_role": peer_id,
                       "kind": "other", "reply_to": None}
            payload = json.dumps(receipt).encode()
            self.send_response(201)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)

    with HTTPServer(("127.0.0.1", 0), MailboxEndpoint) as endpoint:
        thread = Thread(target=endpoint.serve_forever, kwargs={"poll_interval": 0.1})
        thread.start()
        try:
            origin = f"http://127.0.0.1:{endpoint.server_port}"
            exercise_linked_reminder(rb, work, origin, tenant_id, peer_id, sender_id, requests)
        finally:
            endpoint.shutdown()
            thread.join()
    print("The standing supervisor delivered and settled an exact notice through the rebuilt CLI and a loopback mailbox.")


def exercise_linked_reminder(rb, work, origin, tenant_id, peer_id, sender_id, requests):
    recipient_state = work / "peer"
    sender_state = work / "sender"
    binary_dir = work / "bin"
    private = work / "compliance"
    for path in (recipient_state, sender_state, binary_dir, private):
        path.mkdir(mode=0o700)
    for state, alias, role_id in ((recipient_state, "peer-alias", peer_id), (sender_state, "host-alias", sender_id)):
        saved = state / "state.json"
        write_json(saved, {"version": 3, "principals": {
            alias: {"kind": "role", "id": role_id, "tenant": tenant_id, "server": origin},
        }, "threads": {}})
        saved.chmod(0o600)
    catalog = work / "linked-catalog.json"
    write_json(catalog, {
        "enrollments": [{"working_directory": ".", "state_directory": str(recipient_state.relative_to(ROOT)),
                         "role": "peer-alias", "native_session": "pi:linked-compliance-fixture"}],
        "reminder_senders": [{"working_directory": ".", "state_directory": str(sender_state.relative_to(ROOT)),
                              "role": "host-alias", "sender_id": sender_id, "tenant_id": tenant_id, "server": origin}],
    })
    shim = binary_dir / "rb"
    shim.write_text('#!/bin/sh\n'
                    'case "$1 $2 $3" in\n'
                    '  "mailbox listener start") test "$4 $5" = "--as=peer-alias --preserve-stop"; exit $?;;\n'
                    '  "mailbox listener health") test "$4 $5" = '
                    '"--as=peer-alias --expect-native-session=pi:linked-compliance-fixture" || exit 90; '
                    'exec cat "$(dirname "$0")/health.json";;\n'
                    '  "mailbox listener status") test "$4 $5 $6" = "--stream --owner --as=peer-alias" || exit 91; '
                    'exec cat "$(dirname "$0")/stream.json";;\n'
                    'esac\n'
                    'exec "$PROBE_LINKED_RB" "$@"\n', encoding="utf-8")
    shim.chmod(0o700)
    env = dict(os.environ, PATH=f"{binary_dir}{os.pathsep}{os.environ['PATH']}", PROBE_LINKED_RB=str(rb),
               NO_PROXY="127.0.0.1,localhost")
    command = [sys.executable, "-B", "deploy/supervise_mailboxes.py", "--once",
               "--catalog", str(catalog.relative_to(ROOT)), "--compliance-state-dir", str(private.relative_to(ROOT)),
               "--reserve-reminders", "0", "3600", "--send-reminders"]
    binding = sha256(json.dumps([origin, peer_id], separators=(",", ":")).encode()).hexdigest()
    write_json(binary_dir / "stream.json", fixture_stream(binding))

    def observe(supervision, lifecycle, exit_code):
        write_json(binary_dir / "health.json", {"binding": binding,
                                              "supervision": {"state": supervision, "worker_registration": FIXTURE_WORKER},
                                              "native_pairing": {"harness": "pi", "state": "matching"},
                                              "lifecycle": {"state": lifecycle}})
        result = subprocess.run(command, cwd=ROOT, env=env, capture_output=True, text=True, timeout=15)
        require(result.returncode == exit_code, result.stderr or result.stdout)
        report = json.loads(result.stdout)
        require(report["recovery"]["enrollments"][0]["ok"], "The combined pass lost its recovery outcome")
        return report["health"]

    require(observe("supervised", "clear", 0)["reminder_delivery"] == [] and not requests,
            "The host sent a notice for a healthy watcher")
    health = observe("absent", "clear", 1)
    outcome, = health["reminder_delivery"]
    key = health["reminders"][0]["idempotency_key"]
    notice = ("ReasonBraid could not verify the supervised mailbox watcher for this enrollment. "
              "The host will recheck the watcher.")
    require(outcome["state"] == "accepted" and len(requests) == 1
            and requests[0]["recipient_role"] == peer_id and requests[0]["idempotency_key"] == key
            and requests[0]["body"] == notice,
            f"The real CLI did not send the exact reserved notice: {outcome['state']}")
    retained = json.loads((private / LEDGER).read_text())["mailboxes"][binding]
    require(retained["pending_reminder"] is None and retained["last_delivery"]["message_id"] == outcome["message_id"],
            "The real server receipt was not settled in the host's ledger")
    require(observe("absent", "clear", 1)["reminder_delivery"] == [] and len(requests) == 1,
            "The host retried a confirmed notice before the cooldown")
    require(observe("absent", "expected_session_exit", 1)["reminder_delivery"] == [] and len(requests) == 1,
            "A native exit generated a reminder")
    closed = json.loads((private / LEDGER).read_text())["mailboxes"][binding]
    require(closed["episode_started_at_ns"] is None and closed.get("last_delivery") is None,
            "The exit left the earlier notice episode active")


def probe_legacy_catalog(rb, work, *, worktree=False):
    state = work / "state"
    state.mkdir(mode=0o700)
    cli, env = fixture_cli(rb, work, state)
    alias = "legacy mailbox"
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    state_file = state / "state.json"
    principal = {"kind": "role", "id": role, "tenant": tenant}
    write_json(state_file, {"version": 1, "principals": {alias: principal}, "threads": {}})
    identities = []

    def status():
        return json.loads(cli("listener", "status", "--as", alias, "--stream", "--owner"))

    def saved_roles():
        return json.loads(cli("listener", "saved-roles"))["roles"]

    mailbox = mailbox_fixture(role, sender, enrollment=("canonical-peer", tenant), on_identity=identities.append)
    with mailbox as (origin, _, _):
        require(not saved_roles(), "The fixture must start without a verified origin")
        link = f"{origin}/onboarding?tenant_id={tenant}"
        catalog = work / "catalog.json"
        log = work / "host.log"
        write_json(catalog, {"enrollments": [{
            "working_directory": str(work.relative_to(ROOT)), "state_directory": str(state.relative_to(ROOT)),
            "role": alias, "onboarding_link": link,
        }]})
        command = [sys.executable, "-B", "deploy/supervise_mailboxes.py", "--catalog", str(catalog.relative_to(ROOT))]
        if worktree:
            command.append("--worktree")
        try:
            with local_supervisor(command, ROOT, env, log) as restart:
                initial = wait_for(lambda: catalog_report(log, (alias,)), "legacy role's first catalog pass")
                require(initial[0]["ok"], initial[0]["detail"])
                before = status()
                require(before["managed"] and before["stream"] == "ready" and before["owner"] is not None,
                        "The migrated role did not get a managed listener")
                snapshot = state_file.read_bytes()
                migrated = json.loads(snapshot)["principals"]
                require(migrated == {alias: {**principal, "server": origin}} and saved_roles() == [alias],
                        "Migration changed the exact saved identity or left the origin unverified")

                offset = log.stat().st_size
                restart()
                replay = wait_for(lambda: catalog_report(log, (alias,), offset), "legacy catalog pass after restart")
                require(replay[0]["ok"] and status()["owner"] == before["owner"],
                        "A repeated migration replaced the ready listener")
                require(identities == [role] and state_file.read_bytes() == snapshot,
                        "The restarted host reverified or changed a migrated role")
                require(link not in log.read_text(encoding="utf-8"), "The host report disclosed the onboarding link")
        finally:
            if alias in saved_roles():
                cli("listener", "stop", "--as", alias)

                def released():
                    observed = status()
                    return not observed["owned"] and observed.get("supervisor_gap") is None

                wait_for(released, "the migrated fixture's listener and supervisor to stop")

    print("The host migrated the existing alias once and retained its ready listener across restart.")


def probe(rb, work, launchd_mode, login_registration, *, scoped=False, discover_store=False):
    if scoped:
        scope = workspace = work / "peer"
        data = fixture_worktree(scope)
    else:
        scope, data = ROOT, work
        workspace = work / "workspace"
        workspace.mkdir(mode=0o700)
    state = data / "state"
    state.mkdir(mode=0o700)
    cli, env = fixture_cli(rb, workspace, state)
    authority = work / "host-registry" if scoped and discover_store and launchd_mode == "native" else None
    registry = authority.relative_to(ROOT).as_posix() if authority is not None else None
    if authority is not None:
        authority.mkdir(mode=0o700)

    def status(role):
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness", "--as", role))

    with ExitStack() as fixtures:
        profiles = {}
        for role in ("host-ready", "host-stopped", "host-later"):
            recipient, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
            base, _, _ = fixtures.enter_context(mailbox_fixture(recipient, sender, enrollment=(role, tenant)))
            profiles[role] = base, tenant, recipient

        def guide(role):
            origin, tenant, _ = profiles[role]
            return f"{origin}/onboarding?tenant_id={tenant}"

        def enroll(role):
            cli("connect", guide(role), "--enroll", role, "--save-only")

        def published_wake(role, *, owned, after=-1):
            origin, tenant, recipient = profiles[role]
            record = authority / wake_observation_name(origin, tenant, recipient)

            def matching_sample():
                try:
                    sample = json.loads(record.read_text(encoding="utf-8"))["observation"]
                except FileNotFoundError:
                    return None
                require((sample["origin"], sample["tenant_id"], sample["role_id"]) == profiles[role],
                        "The published sample did not identify the fixture mailbox")
                wake = sample["wake"]
                if (sample["observed_tick"] > after and wake["state"] == "observed" and wake["owned"] is owned
                        and (not owned or wake["stream"] == "ready")):
                    return sample
                return None

            return wait_for(matching_sample, f"a fresh owned wake record for {role}")

        enroll("host-ready")
        enroll("host-stopped")
        ready_alias = " host-ready alias "
        _, _, ready_id = profiles["host-ready"]
        cli("connect", guide("host-ready"), "--as", ready_alias, "--save-only", input_text=f"{ready_id}\n")

        def stop(role):
            cli("listener", "stop", "--as", role)

            def released():
                result = status(role)
                return not result["owned"] and result.get("supervisor_gap") is None

            wait_for(released, f"{role}'s listener and supervisor to stop")

        def entry(role):
            enrollment = {"working_directory": str(workspace.relative_to(scope)),
                          "state_directory": str(state.relative_to(scope))}
            if role is not None:
                enrollment["role"] = role
            return enrollment

        catalog = data / "catalog.json"
        selection = (["--saved-state-dir", str(state.relative_to(scope))] if discover_store
                     else ["--catalog", str(catalog.relative_to(scope))])

        def publish(*roles):
            pending = catalog.with_suffix(".pending")
            write_json(pending, {"enrollments": [entry(role) for role in roles]})
            pending.replace(catalog)

        def report(*roles, after=0):
            return catalog_report(log, roles, after)

        later_enrolled = False
        try:
            cli("listener", "start", "--as", "host-stopped")
            stop("host-stopped")
            command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"), *selection]
            if scoped:
                command.append("--worktree")
            if registry is not None:
                command.extend(("--ownership-state-dir", registry))
            host_env = dict(env, REASONBRAID_SERVER="http://127.0.0.1:1",
                            REASONBRAID_CODEX_ONBOARDING_PROFILE="target/unavailable-onboarding.json")
            if discover_store:
                saved = state / "state.json"
                saved_before = saved.read_bytes()
                refused = subprocess.run([*command, "--once", "--report-file", str(saved.relative_to(scope))],
                                         cwd=scope, env=host_env, capture_output=True, text=True, timeout=5)
                require(refused.returncode == 2 and "separate from saved mailbox CLI state" in refused.stderr
                        and saved.read_bytes() == saved_before, "Store discovery used saved CLI state as a report")
                state.chmod(0o755)
                try:
                    refused = subprocess.run([*command, "--once"], cwd=scope, env=host_env, capture_output=True,
                                             text=True, timeout=5)
                    require(refused.returncode == 2 and "private" in refused.stderr,
                            "Store discovery accepted a directory accessible by other users")
                finally:
                    state.chmod(0o700)
            else:
                publish("not-enrolled", "host-stopped")
                catalog.chmod(0o644)
                refused = subprocess.run([*command, "--once"], cwd=scope, env=host_env, capture_output=True,
                                         text=True, timeout=5)
                require(refused.returncode == 2 and "error" in json.loads(refused.stdout),
                        "The supervisor accepted a catalog readable by other users")
                catalog.chmod(0o600)

            log = data / "host.log"
            if launchd_mode:
                log.write_text("unchanged\n", encoding="utf-8")
                log.chmod(0o644)
                refused = subprocess.run([*command, "--once", "--report-file", str(log.relative_to(scope))],
                                         cwd=scope, env=host_env, capture_output=True, text=True, timeout=5)
                require(refused.returncode == 2 and log.read_text(encoding="utf-8") == "unchanged\n",
                        "The supervisor wrote to a report readable by other users")
                log.unlink()
                job = launchd_definition(selection, work, host_env, log, scope=scope, ownership=registry)
            else:
                job = None
            if launchd_mode == "native":
                supervisor = native_supervisor(job, work, log, login_registration)
            elif job:
                supervisor = local_supervisor(job["ProgramArguments"], job["WorkingDirectory"],
                                              job["EnvironmentVariables"], log)
            else:
                supervisor = local_supervisor(command, ROOT, host_env, log)
            with supervisor as restart:
                first_timeout = 25 if launchd_mode == "native" else 10
                if discover_store:
                    wait_for(lambda: report(ready_alias, "host-stopped"), "first direct store pass", timeout=first_timeout)
                    before = status("host-ready")
                    require(before["stream"] == "ready", "The earlier saved role did not recover")
                else:
                    initial = wait_for(lambda: report("not-enrolled", "host-stopped"), "first host pass",
                                       timeout=first_timeout)
                    require(not initial[0]["ok"] and initial[1]["ok"], "One invalid role prevented recovery of another")
                    require(not status("host-stopped")["owned"], "The first pass overrode the operator stop")
                    publish("not-enrolled", ready_alias, "host-stopped")
                    changed = wait_for(lambda: report("not-enrolled", ready_alias, "host-stopped"),
                                       "next host pass with a new role")
                    before = status("host-ready")
                    require(changed[1]["ok"] and before["stream"] == "ready", "The newly registered role did not recover")
                    wait_for(lambda: status("host-ready").get("automatic_wake") == "profile_required",
                             "the new role's independent saved profile lookup")
                    publish("host-ready", "host-stopped")
                    wait_for(lambda: report("host-ready", "host-stopped"), "host pass after catalog cleanup")
                    require(status("host-ready")["owner"] == before["owner"], "Recheck replaced the healthy worker")
                    publish(None)
                discovered = wait_for(lambda: report(ready_alias, "host-stopped"), "existing roles from one store")
                require(all(row["ok"] for row in discovered), "Discovery refused a saved role or its exact alias")
                require(not status("host-stopped")["owned"], "Discovery overrode the operator stop")
                if authority is not None:
                    require(all(row["wake_publication"] == {"state": "published"} for row in discovered),
                            "The native job did not publish the owned roles")
                    initial_wake = published_wake("host-ready", owned=True)
                    initial_stop = published_wake("host-stopped", owned=False)
                    published_wake("host-ready", owned=True, after=initial_wake["observed_tick"])
                    published_wake("host-stopped", owned=False, after=initial_stop["observed_tick"])
                    require(status("host-ready")["owner"] == before["owner"], "Publication replaced the worker")
                offset = log.stat().st_size
                restart()
                restarted_at = monotonic_ns()
                recovered = wait_for(lambda: report(ready_alias, "host-stopped", after=offset),
                                     "fresh catalog pass after supervisor restart")
                require(all(row["ok"] for row in recovered), "The restarted job failed to recover the catalog")
                require(status("host-ready")["owner"] == before["owner"], "Restart replaced the healthy worker")
                require(not status("host-stopped")["owned"], "Restart overrode the operator stop")
                if authority is not None:
                    resumed = published_wake("host-ready", owned=True, after=restarted_at)
                    published_wake("host-stopped", owned=False, after=restarted_at)
                    require(resumed["boot_session"] == initial_wake["boot_session"]
                            and resumed["owner_scope"] == initial_wake["owner_scope"],
                            "Native restart changed the boot identity or mailbox ownership")
                enroll("host-later")
                later_enrolled = True
                wait_for(lambda: report(ready_alias, "host-later", "host-stopped"), "role enrolled after startup")
                require(status("host-later")["stream"] == "ready", "Ordinary enrollment did not join host recovery")
                require(status("host-ready")["owner"] == before["owner"], "Discovery duplicated an aliased worker")
                require(not status("host-stopped")["owned"], "A catalog change overrode the operator stop")
                if authority is not None:
                    published_wake("host-later", owned=True)
                    require(len(list(authority.glob("wake-*.json"))) == 3,
                            "Role aliases produced extra registry records")
                if discover_store:
                    require(not catalog.exists(), "Direct store discovery depended on a catalog")
        finally:
            if later_enrolled:
                stop("host-later")
            stop("host-ready")
            stop("host-stopped")

    print("The restarted host retained the ready listener and operator stop and discovered a later enrollment.")
    if launchd_mode == "native":
        print("Launchd replaced the terminated fixture process and the restarted job retained the same ready listener.")
    if authority is not None:
        print("The native job refreshed wake and retained-stop samples across restart and published a new enrollment.")


def probe_login_reconciliation(rb, work, *, fleet=False, watch=False, native_fleet=False):
    registry = work / "host-registry"
    registry.mkdir(mode=0o700)
    owner_directory = Path(pwd.getpwuid(os.geteuid()).pw_dir) / "Library" / "LaunchAgents"
    supervisor = str(ROOT / "deploy/supervise_mailboxes.py")
    installer = str(ROOT / "deploy/reconcile_mailbox_launch_agent.py")
    domain = f"gui/{os.geteuid()}"
    compliance = ("--compliance-state-dir", ".mailbox/compliance", "--reserve-reminders", "60", "900", "--send-reminders")
    approved = {}

    def setup(name, *selection):
        scope = work / name
        data = fixture_worktree(scope)
        cli, env = fixture_cli(rb, scope, data / "cli")
        args = [sys.executable, "-B", supervisor, "--worktree", "--ownership-worktree-id"]
        result = subprocess.run(args, cwd=scope, env=env, capture_output=True, check=True, timeout=10)
        identity = json.loads(result.stdout)["worktree_id"]
        approved[name] = identity
        label = "org.reasonbraid.mailbox-host." + sha256(os.fsencode(scope)).hexdigest()[:20]
        command = [sys.executable, "-B", installer, *selection, "--report-file",
                   ".mailbox/host.jsonl", "--ownership-state-dir", registry.relative_to(ROOT).as_posix()]
        definition = owner_directory / f"{label}.plist"
        (data / "launchd-label").write_text(label + "\n", encoding="utf-8")

        def run(*options, fingerprint=identity, expected=0, report=".mailbox/host.jsonl"):
            arguments = [*command, "--if-worktree", fingerprint, *options]
            arguments[arguments.index("--report-file") + 1] = report
            result = subprocess.run(arguments, cwd=scope, env=env, capture_output=True, text=True, timeout=30)
            require(result.returncode == expected, result.stderr or result.stdout)
            if expected != 0:
                return result.stderr
            outcome = json.loads(result.stdout)
            require(outcome["label"] == label, "The reconciliation targeted a different job")
            return outcome["state"]

        def loaded():
            return subprocess.run(["/bin/launchctl", "print", f"{domain}/{label}"],
                                  capture_output=True, text=True, timeout=5)

        require(not definition.exists() and loaded().returncode != 0, "A fixture registration already exists")
        return data, cli, run, definition, loaded

    data, cli, run, definition, loaded = setup("existing-worktree", "--catalog", ".mailbox/catalog.json", *compliance)
    later_data, later_cli, run_later, later_definition, later_loaded = setup("later-worktree", "--saved-state-dir", ".mailbox/cli")
    require("does not match the authorized fingerprint" in run(fingerprint="0" * 64, expected=2)
            and not definition.exists() and loaded().returncode != 0,
            "The host registered a worktree without its exact authorization")
    require("requires a configured reminder sender" in run_later(*compliance, expected=2)
            and not later_definition.exists() and later_loaded().returncode != 0,
            "The host registered a sending job without catalog sender authority")
    fleet_file = work / "approved-worktrees.json"
    fleet_entries = [
        {"worktree_id": approved["existing-worktree"], "catalog": ".mailbox/catalog.json",
         "report_file": ".mailbox/host.jsonl", "compliance_state_dir": ".mailbox/compliance",
         "reserve_reminders": [60, 900], "send_reminders": True},
        {"worktree_id": approved["later-worktree"], "saved_state_dir": ".mailbox/cli", "report_file": ".mailbox/host.jsonl"},
        {"worktree_id": "0" * 64, "report_file": ".mailbox/host.jsonl"},
    ]
    fleet_env = dict(os.environ, PATH=f"{rb.parent}{os.pathsep}{os.environ['PATH']}")
    fleet_command = [sys.executable, "-B", "deploy/reconcile_mailbox_fleet.py",
                     "--fleet-file", fleet_file.relative_to(ROOT).as_posix(), "--workspace-parent", str(work),
                     "--ownership-state-dir", registry.relative_to(ROOT).as_posix()]
    fleet_log = work / "fleet.jsonl"

    def publish_fleet(entries):
        pending = fleet_file.with_suffix(".pending")
        write_json(pending, {"worktrees": entries})
        pending.replace(fleet_file)

    def observed_fleet(predicate, *, after=0):
        if not fleet_log.exists():
            return False
        return any(predicate(json.loads(line)) for line in fleet_log.read_bytes()[after:].split(b"\n")[:-1])

    def fleet_states(frame, states):
        return [row["state"] for row in frame.get("worktrees", [])] == states

    def apply_fleet(expected):
        result = subprocess.run(fleet_command, cwd=ROOT, env=fleet_env, capture_output=True, text=True, timeout=40)
        require(result.returncode == expected, result.stderr or result.stdout)
        if expected == 2:
            return result.stderr
        outcomes = json.loads(result.stdout)["worktrees"]
        require([outcome["worktree_id"] for outcome in outcomes] == [entry["worktree_id"] for entry in fleet_entries],
                "The fleet reconciler changed the approved scopes or their order")
        return [outcome["state"] for outcome in outcomes]

    with ExitStack() as fixtures:
        def watch_fleet_at_login():
            label = f"org.reasonbraid.mailbox-fleet.probe.{uuid4().hex}"
            target = f"{domain}/{label}"
            native_definition = owner_directory / f"{label}.plist"
            command = [*fleet_command[:2], "deploy/reconcile_mailbox_fleet_launch_agent.py", *fleet_command[3:],
                       "--interval", "0.1", "--label", label, "--report-file", fleet_log.relative_to(ROOT).as_posix()]
            (work / "fleet-launchd-label").write_text(label + "\n", encoding="utf-8")

            def register(*options, expected=0):
                result = subprocess.run([*command, *options], cwd=ROOT, env=fleet_env, capture_output=True,
                                        text=True, timeout=30)
                require(result.returncode == expected, result.stderr or result.stdout)
                if expected != 0:
                    return result.stderr
                outcome = json.loads(result.stdout)
                require(outcome["label"] == label, "The fleet reconciler registered a different label")
                return outcome["state"]

            def pid():
                result = subprocess.run(["/bin/launchctl", "print", target],
                                        capture_output=True, text=True, timeout=5)
                owner = re.search(r"^\s*pid = (\d+)$", result.stdout, re.MULTILINE)
                return owner[1] if owner is not None else None

            def stop_watch():
                if not native_definition.exists():
                    return
                parked_catalog = fleet_file.with_suffix(".retired")
                fleet_file.rename(parked_catalog)
                try:
                    require(register("--remove") == "removed" and pid() is None and not native_definition.exists(),
                            "Exact fleet removal failed after withdrawing its catalog")
                finally:
                    parked_catalog.replace(fleet_file)

            snapshot = fleet_file.read_bytes()
            require(not native_definition.exists() and pid() is None, "A fleet fixture registration already exists")
            require("must use different files"
                    in register("--report-file", fleet_file.relative_to(ROOT).as_posix(), expected=2)
                    and fleet_file.read_bytes() == snapshot and not native_definition.exists(),
                    "Fleet registration used its approval catalog as the runtime report")
            fixtures.callback(stop_watch)
            require(register() == "loaded", "The host did not register the fleet reconciler")
            original = wait_for(pid, "the running registered fleet reconciler")
            wait_for(lambda: observed_fleet(lambda frame: fleet_states(frame, ["present", "worktree_unavailable"])),
                     "the retained native fleet job after its first pass")
            require(stat.S_IMODE(fleet_log.stat().st_mode) == 0o600 and register() == "present" and pid() == original,
                    "The running fleet job did not retain its private report or PID")
            offset = fleet_log.stat().st_size
            subprocess.run(["/bin/launchctl", "kill", "SIGTERM", target], capture_output=True, check=True, timeout=10)
            wait_for(lambda: (current := pid()) is not None and current != original,
                     "the replacement registered fleet process", timeout=30)
            wait_for(lambda: observed_fleet(
                lambda frame: fleet_states(frame, ["present", "worktree_unavailable"]), after=offset),
                "a fresh approved fleet report after native restart", timeout=20)
            return stop_watch

        def watch_fleet():
            if native_fleet:
                return watch_fleet_at_login()
            with fleet_log.open("ab") as output:
                process = subprocess.Popen([*fleet_command, "--watch", "--interval", "0.1"],
                                           cwd=ROOT, env=fleet_env, stdin=subprocess.DEVNULL, stdout=output)

            def stop_watch():
                if process.poll() is None:
                    process.terminate()
                require(process.wait(timeout=15) == 0, "The fleet watch process did not stop cleanly")

            fixtures.callback(stop_watch)
            return stop_watch

        for alias, state, command, apply in (
                ("existing", data, cli, run), ("later", later_data, later_cli, run_later)):
            recipient, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
            base, _, _ = fixtures.enter_context(mailbox_fixture(recipient, sender, enrollment=(alias, tenant)))
            if alias == "later":
                if not fleet:
                    fixtures.callback(apply, "--remove")
                    require(apply() == "loaded", "The host did not register a watcher before enrollment")
                report_file = state / "host.jsonl"
                wait_for(lambda: report_file.exists() and catalog_report(report_file, ()) is not None,
                         "the empty authorized worktree")
            store = state / "cli"
            store.mkdir(mode=0o700, exist_ok=True)
            command("connect", f"{base}/onboarding?tenant_id={tenant}", "--enroll", alias, "--save-only")

            def listener(*options, mailbox=alias, request=command):
                return json.loads(request("listener", *options, "--as", mailbox))

            def stop(inspect=listener):
                inspect("stop")

                def released():
                    observed = inspect("status", "--owner")
                    return not observed["owned"] and observed.get("supervisor_gap") is None

                wait_for(released, "fixture listener release")

            fixtures.callback(stop)
            if alias == "existing":
                session = str(uuid4())
                profile = state / "profile.json"
                write_json(profile, {"server": base, "tenant_id": tenant, "role": alias,
                                     "grant": {"session": session, "senders": [sender], "kinds": ["question"],
                                               "since": timestamp(-5), "expiresAt": timestamp(300)}})
                command("listener", "save-wake-profile", "--as", alias, "--harness", "pi", "--profile",
                        ".mailbox/profile.json")
                sender_state = state / "sender"
                sender_state.mkdir(mode=0o700)
                write_json(sender_state / "state.json", {"version": 3, "threads": {}, "principals": {
                    "host-sender": {"kind": "role", "id": sender, "tenant": tenant, "server": base},
                }})
                (state / "compliance").mkdir(mode=0o700)
                write_json(state / "catalog.json", {
                    "enrollments": [{"working_directory": ".", "state_directory": ".mailbox/cli",
                                     "role": alias, "native_session": f"pi:{session}"}],
                    "reminder_senders": [{"working_directory": ".", "state_directory": ".mailbox/sender",
                                          "role": "host-sender", "server": base, "tenant_id": tenant, "sender_id": sender}],
                })
                fixtures.callback(apply, "--remove")
                if watch:
                    fixtures.callback(run_later, "--remove")
                    publish_fleet([fleet_entries[0], fleet_entries[2]])
                    stop_fleet_watch = watch_fleet()
                    wait_for(lambda: observed_fleet(
                        lambda frame: fleet_states(frame, ["loaded", "worktree_unavailable"])),
                        "the first approved fleet pass")
                    publish_fleet([fleet_entries[0], fleet_entries[0]])
                    wait_for(lambda: observed_fleet(
                        lambda frame: frame.get("state") == "error"
                        and "repeats an approved worktree fingerprint" in frame["detail"]),
                        "a recoverable fleet catalog error")
                    require(loaded().returncode == 0 and not later_definition.exists(),
                            "An invalid fleet catalog stopped or provisioned a native job")
                    parking = work / "temporarily-unreachable"
                    parking.mkdir(mode=0o700)
                    parked = parking / later_data.parent.name
                    later_data.parent.rename(parked)
                    try:
                        publish_fleet(fleet_entries)
                        wait_for(lambda: observed_fleet(
                            lambda frame: fleet_states(frame, ["present", "worktree_unavailable", "worktree_unavailable"])),
                            "the corrected catalog with one temporarily unreachable worktree")
                    finally:
                        parked.rename(later_data.parent)
                    wait_for(lambda: observed_fleet(
                        lambda frame: fleet_states(frame, ["present", "loaded", "worktree_unavailable"])),
                        "provisioning of the newly reachable approved worktree")
                elif fleet:
                    fixtures.callback(run_later, "--remove")
                    write_json(fleet_file, {"worktrees": [fleet_entries[0], fleet_entries[0]]})
                    require("repeats an approved worktree fingerprint" in apply_fleet(2)
                            and not definition.exists() and not later_definition.exists(),
                            "An invalid fleet catalog registered a job")
                    write_json(fleet_file, {"worktrees": fleet_entries})
                    require(apply_fleet(1) == ["loaded", "loaded", "worktree_unavailable"],
                            "The fleet command failed to register the exact available scopes independently")
                else:
                    require(apply() == "loaded", "The host did not register the existing watcher")
            wait_for(lambda: listener("status", "--stream").get("stream") == "ready",
                     f"the authorized {alias} listener", timeout=25)

        original = definition.read_bytes()
        original_file = definition.stat()
        before = re.search(r"^\s*pid = (\d+)$", loaded().stdout, re.MULTILINE)
        if watch:
            wait_for(lambda: observed_fleet(lambda frame: fleet_states(frame, ["present", "present", "worktree_unavailable"])),
                     "the fleet watch to retain both jobs")
            stop_fleet_watch()
            require(loaded().returncode == 0 and later_loaded().returncode == 0,
                    "Stopping the fleet watcher stopped one of its existing native mailbox jobs")
        require(before is not None and run() == "present", "The second reconciliation did not retain the running job")
        if fleet:
            require(apply_fleet(1) == ["present", "present", "worktree_unavailable"],
                    "Fleet reconciliation did not retain both running jobs")
        after = re.search(r"^\s*pid = (\d+)$", loaded().stdout, re.MULTILINE)
        require(after is not None and after[1] == before[1] and definition.read_bytes() == original
                and os.path.samestat(original_file, definition.stat()),
                "The second reconciliation reloaded or rewrote the current job")
        job = plistlib.loads(original)
        require(job["WorkingDirectory"] == str(data.parent) and "UserName" not in job
                and stat.S_IMODE(original_file.st_mode) == 0o600 and job["RunAtLoad"] and job["KeepAlive"],
                "The installed login definition lost its verified private worktree scope")
        arguments = job["ProgramArguments"]
        compliance_start = arguments.index(compliance[0])
        require(arguments[compliance_start:compliance_start + len(compliance)] == list(compliance),
                "The installed job lost the compliance ledger or the authorized reminder schedule")

        def healthy():
            path = data / "host.jsonl"
            if not path.exists():
                return None
            for line in reversed(path.read_bytes().split(b"\n")[:-1]):
                current = json.loads(line).get("health", {})
                mailboxes = current.get("mailboxes", [])
                if len(mailboxes) == 1 and mailboxes[0]["compliance"]["state"] == "healthy":
                    return current
            return None

        observed = wait_for(healthy, "the native job's verified compliance observation", timeout=25)
        mailbox, = observed["mailboxes"]
        ledger = json.loads((data / "compliance" / LEDGER).read_text(encoding="utf-8"))
        require(mailbox["role"] == "existing" and mailbox["binding"] in ledger["mailboxes"]
                and observed["reminders"] == [] and observed["reminder_delivery"] == [],
                "The native job lost exact health or scheduled a notice for a healthy enrollment")
        alternate_root = work / "different-worktree"
        alternate_data = fixture_worktree(alternate_root)
        refused = subprocess.run([*job["ProgramArguments"], "--once"], cwd=alternate_root,
                                 env=job["EnvironmentVariables"], capture_output=True, text=True, timeout=15)
        require(refused.returncode == 2 and "does not match the authorized fingerprint" in refused.stderr
                and not (alternate_data / "host.jsonl").exists() and not (alternate_data / "cli").exists(),
                "The installed supervisor accepted a different worktree at startup")
        for operation in ((), ("--remove",)):
            require("A different login definition" in run(*operation, expected=2, report=".mailbox/other.jsonl")
                    and definition.read_bytes() == original,
                    "A different configuration replaced or removed the existing login definition")
        require(run("--remove") == "removed" and run("--remove") == "absent"
                and not definition.exists() and loaded().returncode != 0
                and later_definition.exists() and later_loaded().returncode == 0,
                "Removing one exact login job affected the other authorized worktree")
    require(not later_definition.exists() and later_loaded().returncode != 0,
            "A native fixture registration remained after cleanup")
    print("The host registered both scopes, reused the running job, and removed each exact native registration.")
    if native_fleet:
        print("The registered fleet watch recovered after native restart and kept a private report.")
    elif watch:
        print("The fleet watch recovered from a malformed catalog and provisioned the newly reachable approved worktree.")
    elif fleet:
        print("One host operation reconciled the available approved worktrees and reported the unavailable scope.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--launchd", dest="launchd", action="store_const", const="command",
                      help="exercise the generated macOS startup command")
    mode.add_argument("--launchd-native", dest="launchd", action="store_const", const="native",
                      help="restart a temporary macOS launchd job in the current login domain")
    mode.add_argument("--migration-contract", action="store_true", help="check the host's legacy migration dispatch")
    mode.add_argument("--health-contract", action="store_true", help="check read-only catalog health dispatch")
    mode.add_argument("--report-contract", action="store_true", help="check catalog and report file separation")
    mode.add_argument("--worktree-health-contract", action="store_true", help="check the exact current Git worktree health scope")
    mode.add_argument("--ownership-contract", action="store_true", help="check private host-wide mailbox ownership decisions")
    mode.add_argument("--compliance-contract", action="store_true", help="check durable compliance observations across processes")
    mode.add_argument("--reminder-delivery-contract", action="store_true", help="check reserved delivery through an isolated sender")
    mode.add_argument("--startup-compliance-contract", action="store_true", help="check configured macOS startup arguments")
    mode.add_argument("--linked-default-store", action="store_true", help="discover ordinary CLI enrollments after host startup")
    mode.add_argument("--linked-custom-store", action="store_true", help="discover later enrollments in an explicit CLI store")
    mode.add_argument("--linked-enrolled-store", action="store_true", help="reconcile a retained profile through the rebuilt CLI")
    mode.add_argument("--linked-ownership", action="store_true", help="prove exclusive host ownership through the rebuilt CLI")
    mode.add_argument("--launchd-reconcile", action="store_true", help="reconcile real macOS login jobs in fixture worktrees")
    mode.add_argument("--launchd-reconcile-fleet", action="store_true", help="reconcile several approved fixture worktrees together")
    mode.add_argument("--launchd-watch-fleet", action="store_true", help="watch fleet approvals against native mailbox jobs")
    mode.add_argument("--launchd-register-fleet", action="store_true", help="register and restart the native fleet procedure")
    mode.add_argument("--linked-reminder-delivery", action="store_true", help="check host delivery through the rebuilt CLI")
    mode.add_argument("--legacy-catalog", action="store_true", help="migrate an isolated legacy role through the linked CLI")
    mode.add_argument("--worktree-legacy-catalog", action="store_true", help="recover a legacy role in an explicit worktree")
    parser.add_argument("--launchd-login-registration", action="store_true",
                        help="stage only the temporary launchd definition in the native per-user registration directory")
    parser.add_argument("--worktree-startup", action="store_true",
                        help="run the generated startup probe in a separate fixture Git worktree")
    parser.add_argument("--discover-saved-store", action="store_true",
                        help="select the fixture worktree's verified saved store directly")
    args = parser.parse_args()
    if args.launchd_login_registration and args.launchd != "native":
        parser.error("--launchd-login-registration requires --launchd-native")
    if args.worktree_startup and args.launchd is None:
        parser.error("--worktree-startup requires --launchd or --launchd-native")
    if args.discover_saved_store and not args.worktree_startup:
        parser.error("--discover-saved-store requires --worktree-startup")
    if (args.launchd_reconcile or args.launchd_reconcile_fleet or args.launchd_watch_fleet
            or args.launchd_register_fleet) and sys.platform != "darwin":
        parser.error("Native login reconciliation requires macOS")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="mailbox-host-supervisor.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    if args.migration_contract:
        probe_catalog_migration(work)
        return
    if args.health_contract:
        probe_catalog_health(work)
        return
    if args.report_contract:
        probe_catalog_report_separation(work)
        return
    if args.worktree_health_contract:
        probe_worktree_health(work)
        probe_enrolled_store_health(work)
        return
    if args.ownership_contract:
        probe_host_ownership(work)
        probe_scoped_ownership(work)
        return
    if args.compliance_contract:
        probe_compliance_state(work)
        probe_reminder_reservation(work)
        return
    if args.reminder_delivery_contract:
        probe_reminder_delivery(work)
        return
    if args.startup_compliance_contract:
        probe_startup_compliance(work)
        return
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running this probe")
    if args.linked_default_store or args.linked_custom_store:
        probe_linked_late_store(rb, work, custom=args.linked_custom_store)
    elif args.linked_enrolled_store:
        probe_linked_enrolled_store(rb, work)
    elif args.linked_ownership:
        probe_linked_ownership(rb, work)
    elif args.launchd_reconcile or args.launchd_reconcile_fleet or args.launchd_watch_fleet or args.launchd_register_fleet:
        watch = args.launchd_watch_fleet or args.launchd_register_fleet
        probe_login_reconciliation(rb, work, fleet=args.launchd_reconcile_fleet or watch, watch=watch,
                                   native_fleet=args.launchd_register_fleet)
    elif args.linked_reminder_delivery:
        probe_linked_reminder_delivery(rb, work)
    elif args.legacy_catalog or args.worktree_legacy_catalog:
        probe_legacy_catalog(rb, work, worktree=args.worktree_legacy_catalog)
    else:
        probe(rb, work, args.launchd, args.launchd_login_registration, scoped=args.worktree_startup,
              discover_store=args.discover_saved_store)


if __name__ == "__main__":
    main()
