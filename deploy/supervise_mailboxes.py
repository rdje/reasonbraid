#!/usr/bin/env python3
"""Recover managed listeners and inspect enrolled mailbox health on the host."""

import argparse
from contextlib import ExitStack, contextmanager, nullcontext
from dataclasses import dataclass
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import re
from select import select
import shutil
import stat
import subprocess
import sys
import time
from urllib.parse import urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from coordinate_host import native_boot_session
from fleet_listener import FleetListeners
from harness_private_store import Directory, ROOT, validate
from mailbox_compliance_state import record_observations, reminder_dispatch, valid_message_id, verify_storage_paths
from mailbox_host_ownership import (hold_mailbox_claim, locked_owner_record, mailbox_owner, open_ownership_store,
                                    ownership_fingerprints, publish_owned_wake, require_named_ownership, store_owners,
                                    volume_identity, worktree_fingerprints)
from mailbox_worktree import current_worktree, local_path, require_ignored_paths, worktree_directory, worktree_root


SCOPE_FIELDS = {"working_directory", "state_directory"}
ROLE_FIELDS = SCOPE_FIELDS | {"role"}
CATALOG_FIELDS = ROLE_FIELDS | {"onboarding_link", "native_session"}
SENDER_FIELDS = ROLE_FIELDS | {"server", "tenant_id", "sender_id"}
CLI_STATE_FILES = {"state.json", "state.lock", "state.json.next"}
DEFAULT_SAVED_STATE_DIR = ".reasonbraid-cli"
WAKE_PROBE_TIMEOUT = 2
UUID_TEXT = r"[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}"
HARNESSES = {"codex", "claude", "kimi", "pi", "dsh"}
LIVE_WORKER_STATES = {"standalone", "supervisor_unavailable", "supervised"}
SUPERVISION_STATES = LIVE_WORKER_STATES | {"absent", "unverified"}
STREAM_STATES = {"connecting", "ready", "reconnecting"}
PAIRING_STATES = {"matching", "mismatched", "missing", "unavailable"}
LIFECYCLE_STATES = {
    "clear", "retained_stop", "expected_session_exit", "different_session_exit", "unscoped_session_exit", "unverified",
}


@dataclass(frozen=True)
class SavedRoleStore:
    directory: str


def unique_fields(pairs):
    fields = {}
    for key, value in pairs:
        if key in fields:
            raise ValueError(f"duplicate catalog field {key!r}")
        fields[key] = value
    return fields


def saved_name(role):
    return isinstance(role, str) and bool(role.strip()) and "\0" not in role


def binding_key(enrollment, role):
    return enrollment["state_directory"], enrollment["working_directory"], role


def canonical_id(value, prefix):
    return isinstance(value, str) and re.fullmatch(f"{prefix}_{UUID_TEXT}", value) is not None


def server_reference(value):
    if not isinstance(value, str) or not value or len(value.encode("utf-8")) > 4096:
        return False
    if any(character.isspace() or ord(character) < 32 or character in "?#" for character in value):
        return False
    url = urlsplit(value)
    return url.scheme in {"http", "https"} and bool(url.hostname) and url.username is None


def reminder_senders(entries):
    if not isinstance(entries, list):
        raise ValueError("reminder_senders must be a list")
    senders = {}
    for entry in entries:
        if (not isinstance(entry, dict) or set(entry) != SENDER_FIELDS
                or not saved_name(entry["role"]) or not server_reference(entry["server"])
                or not canonical_id(entry["tenant_id"], "ten") or not canonical_id(entry["sender_id"], "rol")):
            raise ValueError("each reminder sender requires an exact saved role, canonical IDs, server and scope")
        for field in SCOPE_FIELDS:
            local_path(entry[field])
        key = entry["server"], entry["tenant_id"]
        if key in senders:
            raise ValueError("each server and tenant may specify only one reminder sender")
        senders[key] = entry
    return senders


def load_catalog(path, worktree=None):
    if isinstance(path, SavedRoleStore):
        if worktree is None:
            raise ValueError("--saved-state-dir requires --worktree")
        state = local_path(path.directory, worktree)
        require_ignored_paths(worktree, *(state / name for name in sorted(CLI_STATE_FILES)))
        try:
            with worktree_directory(state, worktree, private=True):
                return [{"working_directory": ".", "state_directory": path.directory}], {}, {}
        except FileNotFoundError:
            return [], {}, {}
    with worktree_directory(path.parent, worktree) as directory:
        catalog = json.loads(directory.read_file(path.name), object_pairs_hook=unique_fields)
    if not isinstance(catalog, dict) or not {"enrollments"} <= catalog.keys() <= {"enrollments", "reminder_senders"}:
        raise ValueError("a mailbox catalog requires an enrollments list")
    enrollments = catalog["enrollments"]
    if not isinstance(enrollments, list):
        raise ValueError("enrollments must be a list")
    settings = {}
    for enrollment in enrollments:
        if not isinstance(enrollment, dict) or not SCOPE_FIELDS <= enrollment.keys() <= CATALOG_FIELDS:
            raise ValueError("catalog entries require working and state directories")
        role_settings = enrollment.keys() - ROLE_FIELDS
        if role_settings and "role" not in enrollment:
            raise ValueError("an onboarding link or native session requires an exact role")
        if any(not isinstance(enrollment[field], str) for field in SCOPE_FIELDS):
            raise ValueError("catalog directories must be strings")
        if "role" in enrollment and not saved_name(enrollment["role"]):
            raise ValueError("each mailbox role must be a saved name")
        if not role_settings:
            continue
        binding = binding_key(enrollment, enrollment["role"])
        configured = settings.setdefault(binding, {})
        if "onboarding_link" in enrollment:
            link = enrollment["onboarding_link"]
            if not saved_name(link) or link.strip() != link or len(link.encode("utf-8")) > 4096:
                raise ValueError("an onboarding link must be nonempty and fit in 4096 bytes without surrounding whitespace")
            if configured.setdefault("onboarding_link", link) != link:
                raise ValueError("each catalog role allows only one onboarding link in its work and state scope")
        if "native_session" in enrollment:
            native = enrollment["native_session"]
            if not isinstance(native, str) or not re.fullmatch(r"[a-z]+:[A-Za-z0-9._-]{1,256}", native):
                raise ValueError("a native session must use HARNESS:SESSION")
            if native.partition(":")[0] not in HARNESSES:
                raise ValueError("a native session requires codex, claude, kimi, pi or dsh")
            if configured.setdefault("native_session", native) != native:
                raise ValueError("each catalog role allows only one native session in its work and state scope")
    return enrollments, settings, reminder_senders(catalog.get("reminder_senders", []))


def run_mailbox(enrollment, *arguments, worktree=None, state_identity=None, executable=None, timeout=15,
                listeners=None, fleet_binding=None):
    if worktree is not None and arguments[0] not in {
        "saved-roles", "health", "status", "migrate-origin", "start", "reminder-target", "send-reminder",
    }:
        raise ValueError("The scoped supervisor only supports mailbox supervision operations.")
    work = local_path(enrollment["working_directory"], worktree)
    state = local_path(enrollment["state_directory"], worktree)
    env = {name: value for name, value in os.environ.items()
           if name != "REASONBRAID_SERVER"
           and not (name.startswith("REASONBRAID_") and name.endswith("_ONBOARDING_PROFILE"))}
    env["REASONBRAID_CLI_STATE"] = str(state)
    if executable is None:
        executable = shutil.which("rb")
    if executable is None:
        raise ValueError("the host supervisor could not find rb on its PATH")
    with (worktree_directory(work, worktree),
          worktree_directory(state, worktree, private=state_identity is not None) as selected):
        if state_identity is not None:
            observed = selected.check()
            if (observed.st_dev, observed.st_ino) != state_identity or not selected.still_named_by(worktree[1]):
                raise ValueError("The admitted mailbox state directory changed before recovery.")
        command = [Path(executable).absolute(), "mailbox", "listener", *arguments]
        if listeners is None:
            result = subprocess.run(command, cwd=work, env=env, stdin=subprocess.DEVNULL,
                                    capture_output=True, text=True, timeout=timeout)
        else:
            if (worktree is None or state_identity is None or arguments[0] != "start"
                    or not fleet_binding or f"--if-binding={fleet_binding}" not in arguments
                    or "--preserve-stop" not in arguments):
                raise ValueError("Fleet listeners require a verified worktree recovery.")

            def worker_pid():
                status = run_mailbox(enrollment, "status", "--stream", "--owner", f"--as={enrollment['role']}",
                                     worktree=worktree, state_identity=state_identity, executable=executable,
                                     timeout=WAKE_PROBE_TIMEOUT)
                return managed_worker_pid(status, fleet_binding)

            result = listeners.recover(command, work, env, timeout, worker_pid)
        if state_identity is not None and not selected.still_named_by(worktree[1]):
            raise ValueError("The admitted mailbox state directory changed during recovery.")
        return result


def managed_worker_pid(status, binding):
    if status.returncode:
        return None
    report = json.loads(status.stdout, object_pairs_hook=unique_fields)
    owner = report.get("owner") if isinstance(report, dict) else None
    if not isinstance(owner, dict) or owner.get("binding") != binding or report.get("managed") is not True:
        return None
    worker = owner.get("worker")
    pid = worker.get("pid") if isinstance(worker, dict) else None
    return pid if type(pid) is int and pid > 0 else None


@contextmanager
def assess_ownership(store, enrollment, evidence, worktree, *, claim=False, hold=False):
    if "binding" not in evidence:
        yield {"state": "unavailable", "reason": "binding_unverified"}
        return
    binding = evidence["binding"]
    try:
        candidate, legacy = store_owners(worktree, enrollment["state_directory"], store.volume,
                                        evidence["_state_identity"])
    except (OSError, ValueError):
        yield {"state": "unavailable", "reason": "store_unverified"}
        return
    with ExitStack() as stack:
        try:
            if claim:
                owner = stack.enter_context(hold_mailbox_claim(store, binding, candidate, legacy))
            elif hold:
                owner, _ = stack.enter_context(locked_owner_record(store, binding))
            else:
                owner = mailbox_owner(store, binding)
        except BlockingIOError:
            yield {"state": "unavailable", "reason": "registry_busy"}
            return
        except (OSError, ValueError, subprocess.TimeoutExpired):
            yield {"state": "unavailable", "reason": "registry_unverified"}
            return
        if owner is None:
            yield {"state": "unclaimed", "candidate": candidate}
        elif "transfer" in owner:
            yield {"state": "transfer_pending", "owner": {key: value for key, value in owner.items() if key != "transfer"},
                   "candidate": candidate}
        elif owner["scope"] not in (candidate["scope"], legacy["scope"]):
            yield {"state": "conflict", "owner": owner, "candidate": candidate}
        else:
            yield {"state": "owned", "owner": owner}


def reconcile(enrollment, onboarding_link, worktree=None, ownership_store=None, listeners=None):
    selector = f"--as={enrollment['role']}"
    report = dict(enrollment)
    try:
        if onboarding_link is not None:
            migration = run_mailbox(enrollment, "migrate-origin", selector, "--", onboarding_link, worktree=worktree)
            if migration.returncode != 0:
                reason = migration.stderr.strip().replace(onboarding_link, "[onboarding link]") or "No CLI detail."
                return {**enrollment, "ok": False, "detail": f"Origin verification failed. {reason}"}
        arguments = ["start", selector, "--preserve-stop"]
        scope = {"worktree": worktree}
        reservation = nullcontext()
        if ownership_store is not None:
            evidence = enrollment_health(enrollment, None, worktree)
            reservation = assess_ownership(ownership_store, enrollment, evidence, worktree, claim=True)
        with reservation as ownership:
            if ownership is not None:
                report["host_ownership"] = ownership
                if ownership["state"] != "owned":
                    return {**report, "ok": False, "detail": "The mailbox does not have a verified owner in this scope."}
                require_named_ownership(ownership_store)
                arguments.append(f"--if-binding={evidence['binding']}")
                scope["state_identity"] = evidence["_state_identity"]
            if listeners is not None:
                if ownership is None:
                    raise ValueError("Fleet listeners require a verified mailbox owner.")
                scope.update(listeners=listeners, fleet_binding=evidence["binding"])
            result = run_mailbox(enrollment, *arguments, **scope)
            if ownership is not None and sys.platform == "darwin" and result.returncode == 0:
                try:
                    owner = ownership["owner"]
                    observation = sample_owned_wake(evidence, worktree, ownership_store, owner, include_session=True)
                    publish_owned_wake(ownership_store, owner, observation)
                    state = "published" if observation["wake"]["state"] == "observed" else "unavailable"
                except (OSError, ValueError, subprocess.TimeoutExpired):
                    state = "unavailable"
                report["wake_publication"] = {"state": state}
    except subprocess.TimeoutExpired:
        return {**report, "ok": False, "detail": "The mailbox recovery command timed out."}
    except (OSError, ValueError) as error:
        return {**report, "ok": False, "detail": str(error)}
    detail = result.stdout.strip() if result.returncode == 0 else result.stderr.strip()
    return {**report, "ok": result.returncode == 0, "detail": detail}


def observation_state(observation, supported):
    state = observation.get("state") if isinstance(observation, dict) else None
    return state if isinstance(state, str) and state in supported else None


def status_label(value):
    return value if isinstance(value, str) and re.fullmatch(r"[a-z][a-z0-9_]{0,79}", value) else None


def wake_labels(observation, *, published=False):
    if not isinstance(observation, dict):
        return {}
    summary = {}
    for field in ("state", "reason", "hold_reason", "admission", "observer"):
        label = status_label(observation.get(field))
        if label is not None:
            summary[field] = label
    if published:
        attempt_status = observation.get("last_attempt_status")
    else:
        attempt = observation.get("last_attempt")
        attempt_status = attempt.get("status") if isinstance(attempt, dict) else None
    label = status_label(attempt_status)
    if label is not None:
        summary["last_attempt_status"] = label
    return summary


def summarize_wake_status(report, binding=None, *, published=False):
    unavailable = {"state": "unavailable"}
    if (not isinstance(report, dict) or type(report.get("managed")) is not bool
            or type(report.get("owned")) is not bool):
        return unavailable
    owner = report.get("owner")
    if published and report.get("state") != "observed":
        return unavailable
    if not published and report["owned"] and (not isinstance(owner, dict) or owner.get("binding") != binding):
        return unavailable
    summary = {"state": "observed", "owned": report["owned"], "managed": report["managed"],
               "stream": status_label(report.get("stream"))}
    automatic = status_label(report.get("automatic_wake"))
    if automatic is not None:
        summary["automatic_wake"] = automatic
    for name in ("codex_wake", "claude_wake", "pi_wake", "dsh_wake"):
        labels = wake_labels(report.get(name), published=published)
        if labels:
            summary[name] = labels
    kimi = report.get("kimi" if published else "harness")
    if isinstance(kimi, dict) and kimi.get("observer") == "kimi_code_cli":
        summary["kimi"] = {**wake_labels(kimi, published=published), "wake": wake_labels(kimi.get("wake"), published=published)}
    return summary


def reported_pairing(report, expected_harness=None):
    observed = report.get("native_pairing")
    state = observation_state(observed, PAIRING_STATES)
    if state is None:
        raise ValueError("invalid native pairing evidence")
    harness = observed.get("harness")
    if (not isinstance(harness, str) or harness not in HARNESSES
            or (expected_harness is not None and harness != expected_harness)):
        raise ValueError("invalid native pairing harness")
    return {"harness": harness, "state": state}


def observe_worker_stream(enrollment, binding, registration, worktree, state_identity):
    if not saved_name(registration):
        return "unverified"
    try:
        result = run_mailbox(enrollment, "status", "--stream", "--owner", f"--as={enrollment['role']}",
                             worktree=worktree, state_identity=state_identity, timeout=WAKE_PROBE_TIMEOUT)
        if result.returncode:
            return "unverified"
        report = json.loads(result.stdout, object_pairs_hook=unique_fields)
        owner = report.get("owner") if isinstance(report, dict) else None
        if (not isinstance(owner, dict) or owner.get("binding") != binding
                or report.get("managed") is not True or report.get("owned") is not True):
            return "unverified"
        worker = owner.get("worker")
        if not isinstance(worker, dict) or worker.get("registration") != registration:
            return "unverified"
        stream = report.get("stream")
        return stream if isinstance(stream, str) and stream in STREAM_STATES else "unverified"
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return "unverified"


def enrollment_health(enrollment, native_session, worktree=None, ownership_store=None, *, check_stream=False):
    arguments = ["health", f"--as={enrollment['role']}"]
    if native_session is not None:
        arguments.append(f"--expect-native-session={native_session}")
    else:
        arguments.append("--expect-enrolled-session")
    failure = {**enrollment, "ok": False}
    if ownership_store is not None:
        failure["host_ownership"] = {"state": "unavailable", "reason": "binding_unverified"}
    try:
        root_path = local_path(".", worktree)
        state_path = local_path(enrollment["state_directory"], worktree)
        with worktree_directory(root_path, worktree) as root, worktree_directory(state_path, worktree) as state_directory:
            result = run_mailbox(enrollment, *arguments, worktree=worktree)
            state_identity = os.fstat(state_directory.fd)
            if not state_directory.still_named_by(root):
                return {**failure, "detail": "The mailbox state directory changed during inspection."}
            if result.returncode != 0:
                return {**failure, "detail": "The mailbox health command failed."}
            report = json.loads(result.stdout, object_pairs_hook=unique_fields)
            if not isinstance(report, dict):
                raise ValueError("expected a health report")
            binding = report.get("binding")
            witness = report.get("supervision")
            supervision = observation_state(witness, SUPERVISION_STATES)
            if not isinstance(binding, str) or not re.fullmatch(r"[0-9a-f]{64}", binding) or supervision is None:
                raise ValueError("invalid supervision evidence")
            stream = "unverified"
            if check_stream and supervision == "supervised":
                identity = (state_identity.st_dev, state_identity.st_ino) if worktree is not None else None
                stream = observe_worker_stream(enrollment, binding, witness.get("worker_registration"), worktree, identity)
                if not state_directory.still_named_by(root):
                    return {**failure, "detail": "The mailbox state directory changed during inspection."}
        lifecycle = observation_state(report.get("lifecycle"), LIFECYCLE_STATES) or "unverified"
        pairing = {"state": "expectation_missing"}
        session_key = None
        enrolled_state = None
        if native_session is not None:
            pairing = reported_pairing(report, native_session.partition(":")[0])
            session_key = sha256(native_session.encode()).hexdigest()
        else:
            expectation = report.get("enrollment_expectation")
            enrolled_state = observation_state(expectation, {"missing", "unavailable", "verified"})
            if enrolled_state is None:
                raise ValueError("invalid enrollment expectation evidence")
            if enrolled_state == "verified":
                session_key = expectation.get("session_digest")
                if not isinstance(session_key, str) or not re.fullmatch(r"[0-9a-f]{64}", session_key):
                    raise ValueError("invalid enrollment session digest")
                pairing = reported_pairing(report)
            elif enrolled_state == "unavailable":
                pairing = {"state": "unavailable"}
    except subprocess.TimeoutExpired:
        return {**failure, "detail": "The mailbox health command timed out."}
    except (OSError, ValueError):
        return {**failure, "detail": "Mailbox health evidence could not be read."}
    evidence = {
        **enrollment,
        "binding": binding,
        "ok": (supervision == "supervised" and pairing["state"] == "matching" and lifecycle == "clear"
               and (not check_stream or stream == "ready")),
        "supervision": {"state": supervision},
        **({"stream": {"state": stream}} if check_stream else {}),
        "native_pairing": pairing,
        "lifecycle": {"state": lifecycle},
        **({"enrollment_expectation": {"state": enrolled_state}} if enrolled_state is not None else {}),
        "_session_key": session_key,
        "_state_identity": (state_identity.st_dev, state_identity.st_ino),
    }
    if ownership_store is not None:
        with assess_ownership(ownership_store, enrollment, evidence, worktree) as ownership:
            evidence["host_ownership"] = ownership
            evidence["ok"] = evidence["ok"] and ownership["state"] == "owned"
    return evidence


def change_mailbox_owner(store, worktree, enrollment, action, destination):
    binding = enrollment_health(enrollment, None, worktree).get("binding")
    if binding is None:
        raise ValueError("The selected mailbox binding could not be verified.")
    path = local_path(enrollment["state_directory"], worktree)
    with (locked_owner_record(store, binding) as (current, publish),
          worktree_directory(path, worktree, private=True) as selected):
        if current is None:
            raise ValueError("The mailbox has no retained owner to transfer.")
        evidence = enrollment_health(enrollment, None, worktree)
        identity = selected.check()
        state_identity = (identity.st_dev, identity.st_ino)
        if evidence.get("binding") != binding or evidence.get("_state_identity") != state_identity:
            raise ValueError("The exact mailbox or its saved store changed during transfer.")
        owner, legacy = store_owners(worktree, enrollment["state_directory"], store.volume, state_identity)
        from_owner = current["scope"] in (owner["scope"], legacy["scope"])
        pending = current.get("transfer")
        if action == "accept" and pending is None and from_owner:
            return {"state": "owned", "owner": current}
        if action != "accept" and not from_owner:
            raise ValueError("Only the retained mailbox owner can prepare or cancel a transfer.")
        decision = "cancelled"
        if action != "cancel":
            session = evidence.get("_session_key")
            if (session is None or evidence["supervision"]["state"] != "absent"
                    or evidence["lifecycle"]["state"] != "expected_session_exit"):
                raise ValueError("Transfer requires the exact retained native exit and no running listener.")
            worktree_keys = worktree_fingerprints(worktree, store.volume)
            physical_keys = ownership_fingerprints(store.volume, state_identity)
            if action == "accept":
                if (from_owner or pending is None or pending["destination_worktree"] not in worktree_keys
                        or pending["physical_store"] not in physical_keys or pending["native_session"] != session):
                    raise ValueError("The authorization does not match this worktree, physical store and native session.")
                decision = "transferred"
            else:
                if destination in worktree_keys:
                    raise ValueError("Choose a different destination worktree for the transfer.")
                if pending is None:
                    owner = {**owner, "transfer": {"destination_worktree": destination,
                                                   "physical_store": physical_keys[0], "native_session": session}}
                else:
                    if (pending["destination_worktree"] != destination or pending["physical_store"] not in physical_keys
                            or pending["native_session"] != session):
                        raise ValueError("Cancel the existing authorization before preparing a different transfer.")
                    owner = current
                decision = "prepared"
        if owner != current:
            if not selected.still_named_by(worktree[1]):
                raise ValueError("The saved mailbox store moved during transfer.")
            publish(owner)
        return {"state": decision, "owner": {key: value for key, value in owner.items() if key != "transfer"}}


def saved_roles(enrollment, worktree=None):
    if "role" in enrollment:
        return [enrollment["role"]]
    result = run_mailbox(enrollment, "saved-roles", worktree=worktree)
    if result.returncode != 0:
        raise ValueError(result.stderr.strip() or "the CLI could not list saved mailbox roles")
    payload = json.loads(result.stdout)
    roles = payload.get("roles") if isinstance(payload, dict) else None
    if not isinstance(roles, list) or not all(saved_name(role) for role in roles):
        raise ValueError("the CLI returned an invalid saved role list")
    return roles


def merge_health_aliases(outcomes):
    groups = {}
    for index, row in enumerate(outcomes):
        binding = row.get("binding")
        key = binding_key(row, binding) if binding is not None else index
        groups.setdefault(key, []).append(row)

    reports = []
    for group in groups.values():
        if len(group) == 1:
            reports.append(group[0])
            continue
        verified = [row for row in group if row.get("_session_key") is not None]
        explicit = [row for row in verified if "enrollment_expectation" not in row]
        expected = {row["_session_key"]: row for row in explicit or verified}
        primary = next(iter(expected.values()), group[0])
        report = {**primary, "aliases": [row["role"] for row in group]}
        if len(expected) > 1:
            report.update(
                ok=False,
                native_pairing={"state": "expectation_conflict"},
                detail="Saved aliases declare different native sessions for this mailbox.",
            )
        reports.append(report)
    return reports


def mark_competing_workers(outcomes):
    live = []
    state_directories = {}
    for row in outcomes:
        identity = row.pop("_state_identity", None)
        if identity is not None and row["supervision"]["state"] in LIVE_WORKER_STATES:
            live.append(row)
            state_directories.setdefault(row["binding"], set()).add(identity)
    for row in live:
        worker_count = len(state_directories[row["binding"]])
        if worker_count > 1:
            row["ok"] = False
            row["competing_workers"] = worker_count


def classify_compliance(row):
    ownership = row.get("host_ownership", {}).get("state", "owned")
    if ownership != "owned":
        return {"state": "host_attention", "reason": f"ownership_{ownership}"}
    if row["ok"]:
        return {"state": "healthy", "reason": "verified_worker"}
    if row.get("competing_workers"):
        return {"state": "host_attention", "reason": "competing_workers"}
    if "binding" not in row:
        return {"state": "host_attention", "reason": "evidence_unavailable"}
    pairing = row["native_pairing"]["state"]
    if pairing != "matching":
        return {"state": "host_attention", "reason": f"pairing_{pairing}"}
    lifecycle = row["lifecycle"]["state"]
    if lifecycle == "expected_session_exit":
        return {"state": "intentional_exit", "reason": lifecycle}
    if lifecycle != "clear":
        return {"state": "host_attention", "reason": lifecycle}
    supervision = row["supervision"]["state"]
    if supervision in {"absent", "standalone", "supervisor_unavailable"}:
        return {"state": "reminder_candidate", "reason": supervision}
    if supervision == "supervised" and "stream" in row:
        return {"state": "host_attention", "reason": f"stream_{row['stream']['state']}"}
    return {"state": "host_attention", "reason": supervision}


def summarize_mailboxes(outcomes):
    by_binding = {}
    for row in outcomes:
        if "binding" in row:
            by_binding.setdefault(row["binding"], []).append(row)

    priority = {"healthy": 0, "intentional_exit": 1, "host_attention": 2, "reminder_candidate": 3}
    conflict_reasons = {"competing_workers", "pairing_expectation_conflict", "ownership_conflict"}
    mailboxes = []
    for binding, rows in by_binding.items():
        configured = []
        expected_sessions = set()
        conflicts = []
        for row in rows:
            expected = row.get("_session_key")
            if expected is not None:
                configured.append(row)
                expected_sessions.add(expected)
            if row["compliance"]["reason"] in conflict_reasons:
                conflicts.append(row)
        selected = min(conflicts or configured or rows, key=lambda row: priority[row["compliance"]["state"]])
        assessment = selected["compliance"]
        if not conflicts and len(expected_sessions) > 1:
            assessment = {"state": "host_attention", "reason": "pairing_expectation_conflict"}
        mailboxes.append({
            "binding": binding,
            "role": selected["role"],
            "working_directory": selected["working_directory"],
            "state_directory": selected["state_directory"],
            "compliance": assessment,
            "_session_key": selected.get("_session_key"),
            **({"host_ownership": selected["host_ownership"]} if "host_ownership" in selected else {}),
        })
    return mailboxes


def resolve_reminder_target(reservation, worktree=None, *, executable=None, state_identity=None, timeout=None):
    options = {} if executable is None else {"executable": executable}
    if state_identity is not None:
        options["state_identity"] = state_identity
    if timeout is not None:
        options["timeout"] = timeout
    result = run_mailbox(reservation, "reminder-target", f"--as={reservation['role']}",
                         f"--if-binding={reservation['binding']}", worktree=worktree, **options)
    if result.returncode != 0:
        raise ValueError("The reserved mailbox no longer resolves.")
    target = json.loads(result.stdout, object_pairs_hook=unique_fields)
    if (not isinstance(target, dict) or target.get("binding") != reservation["binding"]
            or not canonical_id(target.get("role_id"), "rol") or not canonical_id(target.get("tenant_id"), "ten")
            or not server_reference(target.get("server"))):
        raise ValueError("The reserved mailbox did not return its exact authority.")
    return target


def registration_digest(registration):
    if isinstance(registration, str) and re.fullmatch(UUID_TEXT, registration):
        return sha256(registration.encode()).hexdigest()
    return None


def session_lifecycle_evidence(health, status, binding):
    if not isinstance(status, dict) or not isinstance(health, dict) or health.get("binding") != binding:
        return None
    expectation = health.get("enrollment_expectation")
    if observation_state(expectation, {"verified"}) != "verified":
        return None
    session = expectation.get("session_digest")
    if not isinstance(session, str) or not re.fullmatch(r"[0-9a-f]{64}", session):
        return None
    pairing = reported_pairing(health)
    if pairing["state"] != "matching":
        return None
    supervision = health.get("supervision")
    lifecycle = observation_state(health.get("lifecycle"), LIFECYCLE_STATES)
    if (lifecycle == "clear" and status.get("owned") is True and status.get("managed") is True
            and status.get("stream") == "ready" and "session_exit" not in status
            and observation_state(supervision, SUPERVISION_STATES) == "supervised"):
        owner = status.get("owner")
        worker = owner.get("worker") if isinstance(owner, dict) and owner.get("binding") == binding else None
        registration = supervision.get("worker_registration")
        worker_digest = registration_digest(registration)
        supervisor_digest = registration_digest(supervision.get("supervisor_generation"))
        if (isinstance(worker, dict) and worker.get("registration") == registration
                and worker_digest is not None and supervisor_digest is not None):
            return {"state": "attached", "session_digest": session, "worker": worker_digest,
                    "supervisor": supervisor_digest}

    if (lifecycle == "expected_session_exit" and status.get("owned") is False
            and observation_state(supervision, SUPERVISION_STATES) == "absent"):
        departure = status.get("session_exit")
        native = departure.get("native") if isinstance(departure, dict) else None
        if isinstance(native, dict) and native.get("harness") == pairing["harness"]:
            native_session = native.get("session")
            registration = registration_digest(departure.get("registration"))
            if (isinstance(native_session, str) and registration is not None
                    and sha256(f"{pairing['harness']}:{native_session}".encode()).hexdigest() == session):
                return {"state": "departed", "session_digest": session, "registration": registration}
    return None


def sample_owned_wake(evidence, worktree, store, owner, *, include_session):
    """Sample the exact mailbox while the caller holds its ownership lock."""
    binding = evidence["binding"]
    options = {"state_identity": evidence["_state_identity"], "timeout": WAKE_PROBE_TIMEOUT}
    target = resolve_reminder_target(evidence, worktree, **options)
    boot = native_boot_session()
    report = None
    try:
        status = run_mailbox(evidence, "status", "--stream", "--owner", "--harness",
                             f"--as={evidence['role']}", worktree=worktree, **options)
        if status.returncode == 0:
            report = json.loads(status.stdout, object_pairs_hook=unique_fields)
    except (subprocess.TimeoutExpired, ValueError):
        pass
    session = None
    if include_session and isinstance(report, dict) and (report.get("owned") is True or "session_exit" in report):
        try:
            health = run_mailbox(evidence, "health", "--expect-enrolled-session", f"--as={evidence['role']}",
                                 worktree=worktree, **options)
            if health.returncode == 0:
                session = session_lifecycle_evidence(json.loads(health.stdout, object_pairs_hook=unique_fields),
                                                     report, binding)
        except (OSError, subprocess.TimeoutExpired, ValueError):
            pass
    observed_tick = time.monotonic_ns()
    if (mailbox_owner(store, binding) != owner
            or resolve_reminder_target(evidence, worktree, **options) != target):
        raise ValueError("The exact mailbox or its owner changed during wake observation.")
    return {"type": "reasonbraid.mailbox.wake-observation.v1", "binding": binding,
            "role_id": target["role_id"], "tenant_id": target["tenant_id"], "origin": target["server"],
            "owner_scope": owner["scope"], "boot_session": boot, "observed_tick": observed_tick,
            "wake": summarize_wake_status(report, binding),
            **({"session_lifecycle": session} if session is not None else {})}


def observe_owned_wake(enrollment, binding, worktree, store, *, publish=False):
    if mailbox_owner(store, binding) is None:
        raise ValueError("The observing worktree does not hold the exact mailbox ownership.")
    state_path = local_path(enrollment["state_directory"], worktree)
    with worktree_directory(state_path, worktree, private=True) as selected:
        state = selected.check()
        identity = (state.st_dev, state.st_ino)
        evidence = {**enrollment, "binding": binding, "_state_identity": identity}
        with assess_ownership(store, enrollment, evidence, worktree, hold=True) as ownership:
            if ownership["state"] != "owned":
                raise ValueError("The observing worktree does not hold the exact mailbox ownership.")
            observation = sample_owned_wake(evidence, worktree, store, ownership["owner"], include_session=publish)
            if publish:
                publish_owned_wake(store, ownership["owner"], observation)
                observation.pop("session_lifecycle", None)
            return observation


def send_reserved_reminder(sender, target, key, worktree=None):
    result = run_mailbox(sender, "send-reminder", target["role_id"], f"--as={sender['role']}",
                         f"--server={target['server']}", f"--sender-id={sender['sender_id']}",
                         f"--idempotency-key={key}", worktree=worktree)
    if result.returncode != 0:
        raise ValueError("Delivery receipt unavailable.")
    receipt = json.loads(result.stdout, object_pairs_hook=unique_fields)
    if (not isinstance(receipt, dict) or receipt.get("sender_id") != sender["sender_id"]
            or receipt.get("recipient_role") != target["role_id"] or receipt.get("kind") != "other"
            or "reply_to" not in receipt or receipt["reply_to"] is not None):
        raise ValueError("The receipt did not match the reserved notice.")
    message_id = receipt.get("message_id")
    if not valid_message_id(message_id):
        raise ValueError("The receipt did not contain a valid message ID.")
    return message_id


def dispatch_reminder(path, reservation, observed_at_ns, native_session, senders, worktree=None, ownership_store=None):
    binding = reservation["binding"]
    outcome = {"binding": binding}
    try:
        target = resolve_reminder_target(reservation, worktree)
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return {**outcome, "state": "target_unverified"}
    sender = senders.get((target["server"], target["tenant_id"]))
    if sender is None or sender["sender_id"] == target["role_id"]:
        return {**outcome, "state": "sender_unavailable"}
    enrollment = {field: reservation[field] for field in ROLE_FIELDS}
    current = enrollment_health(enrollment, native_session, worktree, ownership_store)
    if current.get("binding") != binding or classify_compliance(current)["state"] != "reminder_candidate":
        return {**outcome, "state": "stale_reservation"}
    sender_scope = [target["server"], target["tenant_id"], sender["sender_id"]]
    sender_key = sha256(json.dumps(sender_scope).encode()).hexdigest()
    sender_path = local_path(sender["state_directory"], worktree)
    try:
        with (worktree_root(worktree) as (root_path, root),
              root.walk(sender_path.relative_to(root_path).as_posix(), private=True) as sender_directory,
              reminder_dispatch(path, reservation, observed_at_ns, sender_key, current["_session_key"],
                                worktree=worktree) as (state, settle)):
            if state != "ready":
                return {**outcome, "state": state}
            if not sender_directory.still_named_by(root):
                return {**outcome, "state": "state_unavailable"}
            ownership_context = (assess_ownership(ownership_store, enrollment, current, worktree, hold=True)
                                 if ownership_store is not None else nullcontext())
            with ownership_context as ownership:
                if ownership is not None and ownership["state"] != "owned":
                    return {**outcome, "state": "stale_reservation"}
                try:
                    message_id = send_reserved_reminder(sender, target, reservation["idempotency_key"], worktree)
                except (OSError, ValueError, subprocess.TimeoutExpired):
                    return {**outcome, "state": "send_unconfirmed"}
                try:
                    settle(message_id, time.time_ns())
                except (OSError, ValueError):
                    return {**outcome, "state": "settlement_unconfirmed"}
            return {**outcome, "state": "accepted", "message_id": message_id}
    except (OSError, ValueError):
        return {**outcome, "state": "state_unavailable"}


def inspect_enrollments(enrollments, settings, *, check_health, worktree=None, ownership_store=None, listeners=None):
    outcomes = []
    seen = set()
    for entry in enrollments:
        enrollment = {field: value for field, value in entry.items() if field in ROLE_FIELDS}
        try:
            roles = saved_roles(enrollment, worktree)
        except (OSError, ValueError, subprocess.TimeoutExpired) as error:
            detail = "Saved mailbox roles could not be read." if check_health else str(error)
            outcomes.append({**enrollment, "role": None, "ok": False, "detail": detail})
            continue
        for role in roles:
            binding = binding_key(enrollment, role)
            if binding in seen:
                continue
            seen.add(binding)
            selected = {**enrollment, "role": role}
            configured = settings.get(binding, {})
            if check_health:
                outcomes.append(enrollment_health(selected, configured.get("native_session"), worktree, ownership_store,
                                                  check_stream=True))
            else:
                outcomes.append(reconcile(selected, configured.get("onboarding_link"), worktree, ownership_store,
                                          listeners))
    return outcomes


def catalog_health(enrollments, settings, senders, compliance_state, reminder_timing, send_reminders,
                   worktree=None, ownership_store=None):
    observed_at_ns = time.time_ns() if compliance_state is not None else None
    outcomes = inspect_enrollments(enrollments, settings, check_health=True, worktree=worktree,
                                   ownership_store=ownership_store)
    outcomes = merge_health_aliases(outcomes)
    mark_competing_workers(outcomes)
    for row in outcomes:
        row["compliance"] = classify_compliance(row)
    mailboxes = summarize_mailboxes(outcomes)
    observations = []
    for mailbox in mailboxes:
        session_key = mailbox.pop("_session_key")
        observations.append((mailbox, session_key))
    for row in outcomes:
        row.pop("_session_key", None)
    report = {"enrollments": outcomes, "mailboxes": mailboxes}
    if compliance_state is not None:
        reservations = record_observations(compliance_state, observations, observed_at_ns,
                                          reminder_timing=reminder_timing, worktree=worktree)
        if reminder_timing is not None:
            report["reminders"] = reservations
        if send_reminders:
            report["reminder_delivery"] = [
                dispatch_reminder(compliance_state, reservation, observed_at_ns,
                                  settings.get(binding_key(reservation, reservation["role"]), {}).get("native_session"),
                                  senders, worktree, ownership_store)
                for reservation in reservations
            ]
    return report


def read_catalog_report(path, *, check_health=False, compliance_state=None, reminder_timing=None, send_reminders=False,
                        worktree=None, ownership_store=None, listeners=None):
    enrollments, settings, senders = load_catalog(path, worktree)
    report = {}
    if isinstance(path, SavedRoleStore):
        report["saved_store"] = {"state": "present" if enrollments else "waiting_for_directory",
                                 "state_directory": path.directory}
    if check_health:
        if send_reminders and not senders:
            raise ValueError("--send-reminders requires a configured reminder sender")
        health = catalog_health(enrollments, settings, senders, compliance_state, reminder_timing, send_reminders,
                                worktree, ownership_store)
        return {**report, **health}
    recovery = {"enrollments": inspect_enrollments(enrollments, settings, check_health=False, worktree=worktree,
                                                   ownership_store=ownership_store, listeners=listeners)}
    if compliance_state is None:
        return {**report, **recovery}
    try:
        health = catalog_health(enrollments, settings, senders, compliance_state, reminder_timing, send_reminders,
                                worktree, ownership_store)
    except (OSError, ValueError) as error:
        health = {"error": str(error)}
    return {**report, "recovery": recovery, "health": health}


def same_report_file(directory, name, opened):
    try:
        candidate = os.stat(name, dir_fd=directory.fd, follow_symlinks=False)
    except FileNotFoundError:
        return False
    return os.path.samestat(candidate, opened)


def require_separate_report(catalog, path, directory, worktree, descriptor=None, *, ownership_store=None):
    if path == catalog:
        raise ValueError("The supervisor report and catalog must use different files.")
    require_ignored_paths(worktree, path)
    if ownership_store is not None:
        require_named_ownership(ownership_store)
        if os.path.samestat(directory.check(), ownership_store.directory.check()):
            raise ValueError("The supervisor report must be separate from mailbox ownership records.")
    opened = None
    if descriptor is not None:
        opened = validate(descriptor, directory.device, directory=False, private=True)
        if isinstance(catalog, Path):
            try:
                with worktree_directory(catalog.parent, worktree) as parent:
                    if same_report_file(parent, catalog.name, opened):
                        raise ValueError("The supervisor report and catalog must use different files.")
            except FileNotFoundError:
                pass

    reserved_name = path.name.casefold() in CLI_STATE_FILES
    if opened is None and not reserved_name:
        return
    try:
        enrollments, _, senders = load_catalog(catalog, worktree)
    except (OSError, ValueError):
        if reserved_name:
            raise ValueError("Use a report name separate from reserved mailbox CLI state.")
        enrollments, senders = [], {}
    scopes = {entry["state_directory"] for entry in [*enrollments, *senders.values()]}
    report_parent = os.fstat(directory.fd)
    for scope in scopes:
        try:
            with worktree_directory(local_path(scope, worktree), worktree) as state:
                same_directory = os.path.samestat(os.fstat(state.fd), report_parent)
                same_file = opened is not None and any(same_report_file(state, name, opened) for name in CLI_STATE_FILES)
        except (OSError, ValueError):
            continue
        if same_file or (same_directory and reserved_name):
            raise ValueError("The supervisor report must be separate from saved mailbox CLI state.")
    if opened is not None and not same_report_file(directory, path.name, opened):
        raise ValueError("The supervisor report changed during supervision.")


@contextmanager
def report_destination(path, catalog, worktree=None, *, ownership_store=None):
    if path is None:
        yield sys.stdout
        return
    with worktree_directory(path.parent, worktree) as directory:
        require_separate_report(catalog, path, directory, worktree, ownership_store=ownership_store)
        descriptor = os.open(path.name, os.O_WRONLY | os.O_APPEND | os.O_CREAT |
                             os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, 0o600, dir_fd=directory.fd)
        try:
            require_separate_report(catalog, path, directory, worktree, descriptor, ownership_store=ownership_store)
            with os.fdopen(descriptor, "a", encoding="utf-8", closefd=False) as report:
                yield report
        finally:
            os.close(descriptor)


def supervise(path, once, interval, output, *, check_health=False, compliance_state=None, reminder_timing=None,
              send_reminders=False, worktree=None, report_path=None, ownership_store=None, fleet_parent_fd=None,
              listeners=None):
    previous = None
    while True:
        if fleet_parent_fd is not None and select([fleet_parent_fd], [], [], 0)[0]:
            return 0
        if listeners is not None:
            listeners.reap()
        try:
            report = read_catalog_report(path, check_health=check_health, compliance_state=compliance_state,
                                         reminder_timing=reminder_timing, send_reminders=send_reminders,
                                         worktree=worktree, ownership_store=ownership_store, listeners=listeners)
            checks = (report["recovery"], report["health"]) if "recovery" in report else (report,)
            if any("error" in check for check in checks):
                exit_code = 2
            elif check_health and report.get("saved_store", {}).get("state") == "waiting_for_directory":
                exit_code = 1
            else:
                exit_code = int(any(not row["ok"] for check in checks for row in check["enrollments"]))
        except (OSError, ValueError) as error:
            report = {"error": str(error)}
            exit_code = 2
        if report != previous:
            if report_path is not None:
                with worktree_directory(report_path.parent, worktree) as directory:
                    require_separate_report(path, report_path, directory, worktree, output.fileno(),
                                            ownership_store=ownership_store)
            print(json.dumps(report), file=output, flush=True)
            previous = report
        if once or check_health:
            return exit_code
        if fleet_parent_fd is None:
            time.sleep(interval)
        else:
            select([fleet_parent_fd], [], [], interval)


def add_enrollment_options(parser):
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--catalog", help="private mailbox catalog relative to the selected root")
    source.add_argument("--saved-state-dir", help="discover verified roles in one saved CLI store in the selected worktree")
    parser.add_argument("--worktree", action="store_true",
                        help="scope supervision to the current Git worktree, using its default CLI store if no source is set")
    parser.add_argument("--ownership-state-dir",
                        help="share an existing private host ownership registry relative to the ReasonBraid checkout")


def select_catalog(catalog, saved_state_dir, worktree):
    if catalog is not None:
        return local_path(catalog, worktree)
    if saved_state_dir is None and worktree is None:
        raise ValueError("use --catalog or select an authorized --worktree")
    store = SavedRoleStore(DEFAULT_SAVED_STATE_DIR if saved_state_dir is None else saved_state_dir)
    load_catalog(store, worktree)
    return store


def ownership_configuration(path, worktree, executable, *, fingerprint=None):
    if path is None:
        return nullcontext()
    if worktree is None:
        raise ValueError("--ownership-state-dir requires --worktree")
    if executable is None:
        raise ValueError("the host supervisor could not find rb on its PATH")
    for command, option in (("start", b"--if-binding"), ("health", b"--expect-enrolled-session")):
        result = subprocess.run([executable, "mailbox", "listener", command, "--help"], cwd=worktree[0],
                                stdin=subprocess.DEVNULL, capture_output=True, timeout=5)
        if result.returncode != 0 or option not in result.stdout.split():
            raise ValueError(f"the selected rb does not support mailbox listener {command} {option.decode()}")
    return open_ownership_store(path, fingerprint=fingerprint)


def add_compliance_options(parser):
    parser.add_argument("--compliance-state-dir", help="check health and retain observations in an existing private directory")
    parser.add_argument("--reserve-reminders", type=int, nargs=2, metavar=("FIRST_DELAY_SECONDS", "RETRY_SECONDS"),
                        help="reserve eligible reminders with the specified initial delay and retry interval")
    parser.add_argument("--send-reminders", action="store_true", help="send fresh notices through configured host roles")


def reminder_schedule(compliance_state_dir, reserve_reminders, send_reminders):
    if send_reminders and reserve_reminders is None:
        raise ValueError("--send-reminders requires --reserve-reminders")
    if reserve_reminders is None:
        return None
    if compliance_state_dir is None:
        raise ValueError("--reserve-reminders requires --compliance-state-dir")
    first_delay, retry_interval = reserve_reminders
    if first_delay < 0 or retry_interval <= 0:
        raise ValueError("the first reminder delay must be nonnegative and the retry interval must be positive")
    return first_delay * 1_000_000_000, retry_interval * 1_000_000_000


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_enrollment_options(parser)
    parser.add_argument("--report-file", help="append reports to a private file relative to the selected root")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--once", action="store_true", help="make one supervisor pass and exit")
    mode.add_argument("--check-health", action="store_true", help="inspect current enrollment health once")
    mode.add_argument("--observe-wake", metavar="ROLE", help="observe wake only for the exact owned role")
    mode.add_argument("--ownership-worktree-id", action="store_true", help="print the selected worktree fingerprint")
    mode.add_argument("--prepare-owner-transfer", metavar="ROLE", help="authorize a released mailbox to move")
    mode.add_argument("--accept-owner-transfer", metavar="ROLE", help="accept the authorized relocated mailbox")
    mode.add_argument("--cancel-owner-transfer", metavar="ROLE", help="revoke a pending authorization at its source")
    parser.add_argument("--transfer-destination", help="fingerprint from the authorized destination worktree")
    parser.add_argument("--if-binding", help="exact mailbox binding for the wake observation")
    parser.add_argument("--if-worktree", help="authorized worktree fingerprint required at startup")
    parser.add_argument("--if-ownership-state", help="authorized physical registry fingerprint required at startup")
    parser.add_argument("--fleet-parent-fd", type=int, help=argparse.SUPPRESS)
    parser.add_argument("--publish-wake-observation", action="store_true", help="also retain the wake observation in the host registry")
    add_compliance_options(parser)
    parser.add_argument("--interval", type=float, default=15, help="seconds between recovery passes")
    args = parser.parse_args()
    if not math.isfinite(args.interval) or args.interval <= 0:
        parser.error("--interval must be positive and finite")
    if args.catalog is None and args.send_reminders:
        parser.error("--send-reminders requires a catalog with a configured sender")
    transfer = next(((action, role) for action, role in (("prepare", args.prepare_owner_transfer),
                    ("accept", args.accept_owner_transfer), ("cancel", args.cancel_owner_transfer))
                     if role is not None), None)
    if args.transfer_destination is not None and args.prepare_owner_transfer is None:
        parser.error("--transfer-destination requires --prepare-owner-transfer")
    if args.prepare_owner_transfer is not None and not re.fullmatch(r"[0-9a-f]{64}", args.transfer_destination or ""):
        parser.error("--prepare-owner-transfer requires the exact --transfer-destination worktree fingerprint")
    if args.ownership_worktree_id and not args.worktree:
        parser.error("--ownership-worktree-id requires --worktree")
    if args.if_worktree is not None and (not args.worktree or not re.fullmatch(r"[0-9a-f]{64}", args.if_worktree)):
        parser.error("--if-worktree requires --worktree and the exact worktree fingerprint")
    if args.if_ownership_state is not None and (args.ownership_state_dir is None or transfer or args.observe_wake
                                              or not re.fullmatch(r"[0-9a-f]{64}", args.if_ownership_state)):
        parser.error("--if-ownership-state requires a supervisor run with an exact ownership registry")
    if transfer is not None and (not args.worktree or args.ownership_state_dir is None or args.catalog is not None
                                 or not saved_name(transfer[1])):
        parser.error("owner transfer requires --worktree, --ownership-state-dir and one saved role")
    if args.if_binding is not None and args.observe_wake is None:
        parser.error("--if-binding requires --observe-wake")
    if args.publish_wake_observation and args.observe_wake is None:
        parser.error("--publish-wake-observation requires --observe-wake")
    if args.observe_wake is not None:
        if (sys.platform != "darwin" or not args.worktree or args.ownership_state_dir is None
                or not re.fullmatch(r"[0-9a-f]{64}", args.if_binding or "") or not saved_name(args.observe_wake)):
            parser.error("wake observation requires macOS, --worktree, --ownership-state-dir, a saved role and --if-binding")
        outputs = (args.catalog, args.report_file, args.compliance_state_dir, args.reserve_reminders)
        if any(option is not None for option in outputs) or args.send_reminders:
            parser.error("wake observation uses a single saved store and the selected host registry")
    try:
        if args.fleet_parent_fd is not None:
            fd = args.fleet_parent_fd
            if (fd < 3 or args.if_worktree is None or args.if_ownership_state is None or args.once or args.check_health
                    or not stat.S_ISFIFO(os.fstat(fd).st_mode)):
                raise ValueError("The fleet watcher requires a supervised worktree and a parent pipe.")
            os.set_inheritable(fd, False)
        reminder_timing = reminder_schedule(args.compliance_state_dir, args.reserve_reminders, args.send_reminders)
        with (current_worktree() if args.worktree else nullcontext()) as worktree:
            if args.ownership_worktree_id or args.if_worktree is not None:
                preferred, _ = worktree_fingerprints(worktree, volume_identity(worktree))
                if args.if_worktree is not None and args.if_worktree != preferred:
                    raise ValueError("The supervisor worktree does not match the authorized fingerprint.")
                if args.ownership_worktree_id:
                    print(json.dumps({"worktree_id": preferred}))
                    return 0
            catalog = select_catalog(args.catalog, args.saved_state_dir, worktree)
            if args.observe_wake is not None:
                enrollment = {"role": args.observe_wake, "working_directory": ".", "state_directory": catalog.directory}
                with ownership_configuration(args.ownership_state_dir, worktree, shutil.which("rb")) as store:
                    print(json.dumps(observe_owned_wake(enrollment, args.if_binding, worktree, store,
                                                        publish=args.publish_wake_observation)))
                return 0
            if transfer is not None:
                action, role = transfer
                enrollment = {"role": role, "working_directory": ".", "state_directory": catalog.directory}
                with ownership_configuration(args.ownership_state_dir, worktree, shutil.which("rb")) as store:
                    outcome = change_mailbox_owner(store, worktree, enrollment, action, args.transfer_destination)
                print(json.dumps(outcome))
                return 0
            report_path = local_path(args.report_file, worktree) if args.report_file is not None else None
            compliance_state = local_path(args.compliance_state_dir, worktree) if args.compliance_state_dir is not None else None
            if compliance_state is not None:
                verify_storage_paths(compliance_state, catalog if isinstance(catalog, Path) else None, report_path,
                                     worktree=worktree)
            with (ownership_configuration(args.ownership_state_dir, worktree, shutil.which("rb"),
                                          fingerprint=args.if_ownership_state) as ownership_store,
                  report_destination(report_path, catalog, worktree, ownership_store=ownership_store) as output,
                  (FleetListeners() if args.fleet_parent_fd is not None else nullcontext()) as listeners):
                return supervise(catalog, args.once, args.interval, output,
                                 check_health=args.check_health, compliance_state=compliance_state,
                                 reminder_timing=reminder_timing, send_reminders=args.send_reminders,
                                 worktree=worktree, report_path=report_path, ownership_store=ownership_store,
                                 fleet_parent_fd=args.fleet_parent_fd, listeners=listeners)
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.exit(main())
