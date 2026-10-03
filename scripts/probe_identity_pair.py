#!/usr/bin/env python3
"""Probe a node reader against a constructed interrupted identity publication.

This reproduces the writer's two native renames with synthetic certificates;
it does NOT inject a kill into rb-node's production writer. The node reader is
the supplied real binary. No enrollment, provider or live credential is used.
All generated state is retained under the repository's target directory.
"""

import argparse
import json
import os
from pathlib import Path
import select
import shutil
import signal
import socket
import subprocess
import sys
import uuid

ROOT = Path(__file__).resolve().parents[1]


def run(argv, cwd):
    return subprocess.run(argv, cwd=cwd, capture_output=True, timeout=60, check=True)


def generate_pair(directory):
    directory.mkdir(mode=0o700)
    run(["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt",
         "ec_paramgen_curve:P-256", "-nodes", "-keyout", "key.pem", "-out",
         "cert.pem", "-subj", "/CN=synthetic-identity-pair", "-days", "1"], directory)
    run(["openssl", "pkcs8", "-topk8", "-nocrypt", "-in", "key.pem",
         "-outform", "DER", "-out", "key.der"], directory)
    run(["openssl", "x509", "-in", "cert.pem", "-outform", "DER",
         "-out", "cert.der"], directory)
    for path in directory.iterdir():
        path.chmod(0o600)


def pair_verifies(directory):
    """Sign with the stored key, verify with the stored certificate's key."""
    challenge = directory / "challenge.txt"
    challenge.write_bytes(b"ReasonBraid synthetic pair coherence control\n")
    public = run(["openssl", "x509", "-inform", "DER", "-in", "cert.der",
                  "-pubkey", "-noout"], directory).stdout
    (directory / "public.pem").write_bytes(public)
    run(["openssl", "dgst", "-sha256", "-sign", "key.der", "-keyform", "DER",
         "-out", "signature.bin", "challenge.txt"], directory)
    result = subprocess.run(
        ["openssl", "dgst", "-sha256", "-verify", "public.pem", "-signature",
         "signature.bin", "challenge.txt"], cwd=directory,
        capture_output=True, timeout=60)
    if result.returncode not in (0, 1):
        raise RuntimeError("signature verification could not run")
    return result.returncode == 0


def interrupted_publisher(directory):
    """The two-rename boundary as built in identity.rs, paused after cert."""
    directory = Path(directory).resolve()
    directory.relative_to(ROOT / "target" / "identity-pair-probe")
    for name in ("cert", "key"):
        with (directory / f"{name}.next").open("rb") as staged:
            os.fsync(staged.fileno())
    os.replace(directory / "cert.next", directory / "cert.der")
    print("certificate published; key not published", flush=True)
    os.kill(os.getpid(), signal.SIGSTOP)
    os.replace(directory / "key.next", directory / "key.der")


def reader_attempted_handshake(output):
    # Require the actual transport error at this route. A generic failure, a
    # key parser error or a storage refusal proves nothing about pair loading.
    return "Channel(Http(" in output and "/v1/nodes/handshake" in output


def probe(binary):
    parent = ROOT / "target" / "identity-pair-probe"
    parent.mkdir(parents=True, exist_ok=True)
    work = parent / str(uuid.uuid4())
    work.mkdir(mode=0o700)
    old, new, torn = (work / name for name in ("old", "new", "interrupted"))
    generate_pair(old)
    generate_pair(new)
    torn.mkdir(mode=0o700)
    for name in ("cert", "key"):
        shutil.copyfile(old / f"{name}.der", torn / f"{name}.der")
        shutil.copyfile(new / f"{name}.der", torn / f"{name}.next")
        (torn / f"{name}.der").chmod(0o600)
        (torn / f"{name}.next").chmod(0o600)
    child = subprocess.Popen(
        [sys.executable, "-B", __file__, "--interrupt-writer", str(torn)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        ready, _, _ = select.select([child.stdout], [], [], 60)
        if not ready or child.stdout.readline() != b"certificate published; key not published\n":
            raise RuntimeError("publisher did not reach the controlled boundary")
    finally:
        child.kill()
        child.communicate(timeout=60)
    if child.returncode != -signal.SIGKILL:
        raise RuntimeError("publisher was not killed at the controlled boundary")
    # Keep an assigned loopback socket bound but not listening. No service can
    # occupy it while the node runs, and a connection must fail rather than send
    # even synthetic identity material to an unrelated local service.
    with socket.socket() as closed_endpoint:
        closed_endpoint.bind(("127.0.0.1", 0))
        port = closed_endpoint.getsockname()[1]
        result = subprocess.run(
            [str(binary), "--journal", str(torn / "node.db"), "--server",
             f"http://127.0.0.1:{port}", "--node-id", "nod_00000000-0000-7000-8000-000000000422",
             "--fake-script", '[{"step":"complete"}]'], cwd=ROOT,
            capture_output=True, text=True, timeout=60)
    output = result.stdout + result.stderr
    report = {
        "publisher": "constructed two-rename sequence, not production fault injection",
        "killed_after_certificate_rename": True,
        "old_pair_verifies": pair_verifies(old),
        "new_pair_verifies": pair_verifies(new),
        "interrupted_pair_verifies": pair_verifies(torn),
        "reader_exit": result.returncode,
        "reader_attempted_handshake": reader_attempted_handshake(output),
        "evidence": str(work.relative_to(ROOT)),
    }
    if not report["old_pair_verifies"] or not report["new_pair_verifies"]:
        raise RuntimeError("coherent-pair positive controls failed")
    if report["interrupted_pair_verifies"]:
        raise RuntimeError("interrupted-pair negative control did not discriminate")
    (work / "reader.txt").write_text(output)
    (work / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="target/debug/rb-node")
    parser.add_argument("--interrupt-writer", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.interrupt_writer:
        interrupted_publisher(args.interrupt_writer)
        return
    binary = (ROOT / args.binary).resolve()
    binary.relative_to(ROOT)
    print(json.dumps(probe(binary), indent=2))


if __name__ == "__main__":
    main()
