#!/usr/bin/env python3
"""Read-only daily artifact census; never authorizes or performs retirement."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import time


ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / "target/cleanup_2026-11-06"


def checked_directory(relative: str) -> bool:
    current = ROOT
    for component in Path(relative).parts:
        current = current / component
        try:
            metadata = current.lstat()
        except FileNotFoundError:
            return False
        if not stat.S_ISDIR(metadata.st_mode) or metadata.st_dev != ROOT.stat().st_dev:
            raise RuntimeError(f"not a real repository-volume directory: {relative}")
    return True


def main() -> None:
    if not checked_directory("target"):
        raise RuntimeError("target is missing")
    OUT.mkdir(exist_ok=False)
    records: list[dict] = []

    def run(name: str, command: list[str], *, listing: bool = False) -> None:
        output = OUT / (name + (".nul" if listing else ".log"))
        errors = OUT / (name + ".stderr")
        started = time.monotonic()
        with output.open("xb") as stdout, errors.open("xb") as stderr:
            result = subprocess.run(command, cwd=ROOT, stdout=stdout, stderr=stderr)
        record = {
            "name": name, "command": command, "exit": result.returncode,
            "seconds": time.monotonic() - started,
            "stdout": str(output.relative_to(ROOT)),
            "stderr": str(errors.relative_to(ROOT)),
        }
        for key, path in (("stdout", output), ("stderr", errors)):
            with path.open("rb") as stream:
                record[key + "_sha256"] = hashlib.file_digest(stream, "sha256").hexdigest()
            record[key + "_bytes"] = path.stat().st_size
        data = output.read_bytes()
        if listing:
            record["paths"] = data.count(b"\0")
        records.append(record)
        (OUT / "receipts.json").write_text(json.dumps(records, indent=2) + "\n")
        print(json.dumps(record), flush=True)
        if listing:
            if result.returncode not in (0, 1) or errors.stat().st_size:
                raise RuntimeError(f"listing refused: {name}")
            if data and not data.endswith(b"\0"):
                raise RuntimeError(f"unterminated listing: {name}")
        elif result.returncode:
            raise RuntimeError(f"census refused: {name}")

    probe = subprocess.run(
        ["ps", "-p", str(os.getpid()), "-o", "pid="],
        check=True, capture_output=True, text=True,
    )
    if probe.stdout.strip() != str(os.getpid()):
        raise RuntimeError("native process visibility probe failed")
    run("clusters-dry", ["python3", "-B", "scripts/census_pg_test_clusters.py"])
    run("browser-dry", ["python3", "-B", "scripts/census_retained_fixtures.py",
                        "--population", "browser", "--population", "console"])
    roots = ["target/release", "target/debug/incremental", "target/debug/deps",
             "target/cargo-build/release", "target/cargo-build/debug/incremental",
             "target/cargo-build/debug/deps"]
    present = [path for path in roots if checked_directory(path)]
    (OUT / "roots.json").write_text(json.dumps({
        "present": present, "absent": [path for path in roots if path not in present],
    }, indent=2) + "\n")
    if present:
        run("cache-paths", ["rg", "--files", "--hidden", "--no-ignore", "-0",
                            "-g", "*.bin", "-g", "*.log", *present], listing=True)
    run("top-level-paths", ["rg", "--files", "--hidden", "--no-ignore",
                            "--max-depth", "1", "-0", "-g", "*.bin",
                            "-g", "*.log", ".", "target"], listing=True)
    print("DAILY-REVIEW: completed; all listed artifacts retained", flush=True)


if __name__ == "__main__":
    main()
