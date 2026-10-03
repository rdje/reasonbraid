#!/usr/bin/env python3
"""Read-only pinned-asset and completed guest-attempt storage census."""

import hashlib
import json
import os
from pathlib import Path
import stat
import sys

import probe_harness_guest as guest
import probe_harness_guest_channel as channel
import probe_harness_guest_inference as inference

ROOT = Path(__file__).resolve().parents[1]
ASSETS = {**guest.ASSETS, channel.PACKAGE: (channel.SIZE, channel.DIGEST)}


def safe_path(root, relative):
    path = Path(relative)
    if path.is_absolute() or ".." in path.parts or not path.parts:
        raise ValueError("repository-relative path required")
    current = root
    device = root.stat().st_dev
    for part in path.parts:
        current /= part
        metadata = current.lstat()
        if stat.S_ISLNK(metadata.st_mode) or metadata.st_dev != device:
            raise ValueError("unsafe or off-volume census input")
    return current


def asset_row(root, relative, expected):
    path = safe_path(root, relative)
    descriptor = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
    try:
        before = os.fstat(descriptor)
        if not stat.S_ISREG(before.st_mode) or before.st_size != expected[0]:
            raise ValueError("asset type or publisher size mismatch")
        digest = hashlib.sha256()
        with os.fdopen(descriptor, "rb", closefd=False) as source:
            for chunk in iter(lambda: source.read(1024 * 1024), b""):
                digest.update(chunk)
        after = os.fstat(descriptor)
        if ((before.st_size, before.st_mtime_ns, before.st_ctime_ns)
                != (after.st_size, after.st_mtime_ns, after.st_ctime_ns)
                or digest.hexdigest() != expected[1]):
            raise ValueError("asset changed or publisher digest mismatch")
        return {"path": str(Path(relative)), "logical_bytes": before.st_size,
                "allocated_bytes": before.st_blocks * 512, "sha256": digest.hexdigest()}
    finally:
        os.close(descriptor)


def attempt_rows(root, relative):
    directory = safe_path(root, relative)
    if not directory.is_dir():
        raise ValueError("completed attempt directory required")
    rows = []
    pending = [directory]
    while pending:
        for path in sorted(pending.pop().iterdir()):
            metadata = path.lstat()
            if stat.S_ISLNK(metadata.st_mode) or metadata.st_dev != root.stat().st_dev:
                raise ValueError("unsafe or off-volume attempt artifact")
            if stat.S_ISDIR(metadata.st_mode):
                pending.append(path)
            elif stat.S_ISREG(metadata.st_mode) or stat.S_ISFIFO(metadata.st_mode):
                rows.append({"path": str(path.relative_to(root)), "logical_bytes": metadata.st_size,
                             "allocated_bytes": metadata.st_blocks * 512})
            else:
                raise ValueError("unexpected attempt artifact type")
    return rows


def totals(rows):
    return {field: sum(row[field] for row in rows) for field in ("logical_bytes", "allocated_bytes")}


def assess(receipt):
    path = safe_path(ROOT, receipt)
    if not path.is_file() or path.stat().st_size > 65536:
        raise ValueError("bounded completed receipt required")
    report = json.loads(path.read_bytes())
    if not inference.qualifies(report):
        raise ValueError("actual guest inference is unqualified")
    expected = "target/harness-gateway-probes/guest-inference/" + report["attempt_id"]
    if report.get("evidence") != expected:
        raise ValueError("receipt attempt binding mismatch")
    own_receipt = safe_path(ROOT, expected + "/receipt.json")
    if (not own_receipt.is_file() or own_receipt.stat().st_size > 65536
            or own_receipt.read_bytes() != path.read_bytes()):
        raise ValueError("completed producer receipt mismatch")
    assets = [asset_row(ROOT, "target/harness-gateway-probes/assets/" + filename, expected)
              for filename, expected in ASSETS.items()]
    attempt = attempt_rows(ROOT, report["evidence"])
    return {"scope": "retained completed synthetic attempt and pinned assets; storage census only",
            "receipt": str(Path(receipt)), "assets": assets, "assets_total": totals(assets),
            "attempt": attempt, "attempt_total": totals(attempt), "all_same_volume": True,
            "elapsed_seconds_excluding_preparation": report["run"]["elapsed_seconds"],
            "production_profile_qualified": False}


def main():
    if len(sys.argv) != 2:
        raise ValueError("one repository-relative completed receipt is required")
    print(json.dumps(assess(sys.argv[1]), indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
