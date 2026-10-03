#!/usr/bin/env python3
"""Qualify offline identity preparation with the new and retained previous node.

Constructs ADR-037 version-1 pending-record states with synthetic identities;
does not kill the production writer or authenticate against a live server.
The preceding Rust controls own production-writer termination qualification.
Generated evidence remains under target/identity-rollback-rehearsal.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import struct
import subprocess
import sys
import uuid

from probe_identity_pair import ROOT, generate_pair, pair_verifies, reader_attempted_handshake

PENDING = ".rb-identity-pending"


def private_write(path, data):
    with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as output:
        output.write(data)
        output.flush()
        os.fsync(output.fileno())


def pending_record(certificate, key, version=1):
    # Published ADR-037 framing, independent of the Rust encoder/parser.
    return struct.pack(">4sIII", b"RBID", version, len(certificate), len(key)) + certificate + key


def material(directory):
    return tuple((directory / name).read_bytes() for name in ("cert.der", "key.der"))


def copy_pair(source, destination):
    destination.mkdir(mode=0o700)
    for name in ("cert.der", "key.der"):
        private_write(destination / name, (source / name).read_bytes())


def offline(binary, directory):
    result = subprocess.run(
        [str(binary), "--recover-identity", "--journal", str(directory / "node.db")],
        cwd=ROOT, capture_output=True, text=True, timeout=60)
    (directory / "offline.txt").write_text(result.stdout + result.stderr)
    return result.returncode


def reader(binary, directory):
    with socket.socket() as endpoint:
        endpoint.bind(("127.0.0.1", 0))  # held, not listening
        result = subprocess.run(
            [str(binary), "--journal", str(directory / "node.db"), "--server",
             f"http://127.0.0.1:{endpoint.getsockname()[1]}", "--node-id",
             "nod_00000000-0000-7000-8000-000000000423", "--fake-script",
             '[{"step":"complete"}]'], cwd=ROOT, capture_output=True, text=True, timeout=60)
    output = result.stdout + result.stderr
    (directory / "reader.txt").write_text(output)
    return {"exit": result.returncode, "attempted_handshake": reader_attempted_handshake(output)}


def qualify(new_binary, old_binary):
    parent = ROOT / "target" / "identity-rollback-rehearsal"
    parent.mkdir(parents=True, exist_ok=True)
    work = parent / str(uuid.uuid4())
    work.mkdir(mode=0o700)
    old, new = (work / name for name in ("source-old", "source-new"))
    generate_pair(old)
    generate_pair(new)
    old_material, new_material = material(old), material(new)
    record = pending_record(*new_material)
    checks = []

    # Qualify both offline preparation for rollback and ordinary new-reader
    # startup from separately constructed copies of each coherent/mixed state.
    for boundary in ("no-intent", "intent-before-finals", "certificate-published", "both-finals"):
        for mode in ("offline-then-previous", "new-reader-restart"):
            directory = work / f"{boundary}-{mode}"
            copy_pair(new if boundary == "both-finals" else old, directory)
            if boundary == "certificate-published":
                (directory / "cert.der").write_bytes(new_material[0])
            expected = old_material if boundary == "no-intent" else new_material
            if boundary != "no-intent":
                private_write(directory / PENDING, record)
            if mode == "offline-then-previous":
                prepared = offline(new_binary, directory) == 0
                no_journal = not (directory / "node.db").exists()
                idempotent = offline(new_binary, directory) == 0
                previous = reader(old_binary, directory) if prepared and idempotent else {}
                reached = previous.get("attempted_handshake", False)
            else:
                prepared, no_journal, idempotent = True, None, None
                reached = reader(new_binary, directory)["attempted_handshake"]
            coherent = pair_verifies(directory)
            exact = material(directory) == expected
            retired = not (directory / PENDING).exists()
            held = prepared and reached and coherent and exact and retired
            if mode == "offline-then-previous":
                held = held and no_journal and idempotent
            checks.append({"state": boundary, "mode": mode, "held": held,
                           "pair_verifies": coherent, "expected_pair": exact,
                           "pending_retired": retired, "reader_attempted_handshake": reached,
                           "offline_created_no_journal": no_journal,
                           "offline_idempotent": idempotent})

    # A coherent older pair is deliberately available underneath bad intent.
    # Refusal must preserve all evidence rather than silently choosing that pair.
    for label, payload in (("unsupported-record", pending_record(*new_material, version=2)),
                           ("truncated-record", record[:-1])):
        directory = work / label
        copy_pair(old, directory)
        private_write(directory / PENDING, payload)
        exit_code = offline(new_binary, directory)
        held = (exit_code != 0 and material(directory) == old_material
                and (directory / PENDING).read_bytes() == payload
                and not (directory / "node.db").exists())
        checks.append({"state": label, "held": held, "refused": exit_code != 0,
                       "old_pair_and_pending_preserved": held})

    for label in ("unsafe-legacy-permissions", "redirected-legacy-key", "mixed-without-intent"):
        directory = work / label
        copy_pair(old, directory)
        if label == "unsafe-legacy-permissions":
            (directory / "key.der").chmod(0o644)
        elif label == "redirected-legacy-key":
            shutil.copyfile(directory / "key.der", directory / "key-target.der")
            (directory / "key.der").unlink()
            (directory / "key.der").symlink_to("key-target.der")
        else:
            (directory / "cert.der").write_bytes(new_material[0])
        before = material(directory)
        exit_code = offline(new_binary, directory)
        held = (exit_code != 0 and material(directory) == before
                and not (directory / "node.db").exists())
        if label == "unsafe-legacy-permissions":
            held = held and (directory / "key.der").stat().st_mode & 0o777 == 0o644
        elif label == "redirected-legacy-key":
            held = held and (directory / "key.der").is_symlink()
        checks.append({"state": label, "held": held, "refused": exit_code != 0,
                       "original_state_preserved": held})

    report = {"publisher": "constructed ADR-037 states, not production fault injection",
              "new_sha256": hashlib.sha256(new_binary.read_bytes()).hexdigest(),
              "old_sha256": hashlib.sha256(old_binary.read_bytes()).hexdigest(),
              "checks": checks, "passed": sum(check["held"] for check in checks),
              "total": len(checks), "evidence": str(work.relative_to(ROOT)),
              "limits": "local process restart and previous reader; no server authentication, provider, power-loss or network-filesystem claim"}
    (work / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--new", required=True, type=Path)
    parser.add_argument("--old", required=True, type=Path)
    args = parser.parse_args()
    binaries = []
    for argument in (args.new, args.old):
        binary = (ROOT / argument).resolve()
        binary.relative_to(ROOT)
        if not binary.is_file():
            parser.error(f"no binary at {argument}")
        binaries.append(binary)
    report = qualify(*binaries)
    print(json.dumps(report, indent=2))
    return 0 if report["passed"] == report["total"] else 1


if __name__ == "__main__":
    sys.exit(main())
