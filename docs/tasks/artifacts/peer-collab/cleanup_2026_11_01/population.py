"""Read-only frozen/residue observer; only the published PG guard removes data."""
from pathlib import Path
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
import re
import stat
import subprocess
import time

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / "target/cleanup_2026-11-01"
DEVICE = ROOT.stat().st_dev
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("phase", choices=("freeze", "preflight", "residue"))
phase = parser.parse_args().phase
output = OUT / (phase + ".json")
assert not output.exists(), "preserve prior observation"
assert OUT.is_dir() and not OUT.is_symlink() and OUT.stat().st_dev == DEVICE


def command(argv, cwd=ROOT, accepted=(0,)):
    result = subprocess.run(argv, cwd=cwd, capture_output=True, text=True)
    assert result.returncode in accepted, (argv, result.returncode, result.stderr)
    return result.stdout


def digest(path):
    info = path.lstat()
    assert stat.S_ISREG(info.st_mode) and info.st_dev == DEVICE, path
    return {"bytes": info.st_size, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}


def bank(path):
    info = path.lstat()
    assert stat.S_ISDIR(info.st_mode) and info.st_dev == DEVICE, path
    metadata = hashlib.sha256()
    files = size = 0
    for directory, dirs, names in os.walk(path, followlinks=False):
        dirs.sort()
        for name in sorted(dirs + names):
            child = Path(directory) / name
            cs = child.lstat()
            assert cs.st_dev == DEVICE and not stat.S_ISLNK(cs.st_mode), child
            metadata.update(json.dumps([str(child.relative_to(path)), cs.st_dev,
                cs.st_ino, cs.st_mode, cs.st_size, cs.st_mtime_ns]).encode() + b"\n")
            if not stat.S_ISDIR(cs.st_mode):
                assert stat.S_ISREG(cs.st_mode), child
                files += 1
                size += cs.st_size
    receipts = {name: digest(path / name) for name in ("runner.json", "retired.json")
                if (path / name).exists()}
    return {"device": info.st_dev, "inode": info.st_ino, "files": files,
            "bytes": size, "tree_metadata_sha256": metadata.hexdigest(), "receipts": receipts}


own = command(["ps", "-p", str(os.getpid()), "-o", "pid=,comm="])
assert own.split()[0] == str(os.getpid())
processes = command(["ps", "-axo", "pid=,comm="])
postgres = [line for line in processes.splitlines() if len(line.split(None, 1)) == 2
            and Path(line.split(None, 1)[1]).name in ("postgres", "postmaster")]
assert not postgres, postgres
common = (ROOT / command(["git", "rev-parse", "--git-common-dir"]).strip()).resolve()
worktrees = []
for field in command(["git", "worktree", "list", "--porcelain", "-z"]).split("\0"):
    if field.startswith("worktree "):
        tree = Path(field[len("worktree "):]).resolve()
        if tree != ROOT and tree.is_relative_to(ROOT / "target"):
            other = (tree / command(["git", "rev-parse", "--git-common-dir"], cwd=tree).strip()).resolve()
            assert other == common and tree.stat().st_dev == DEVICE, tree
            worktrees.append(tree)
places = [ROOT / "target/pg-tests"] + [p / "target/pg-tests" for p in worktrees]
clusters = {}
for place in places:
    if place.is_dir():
        for path in sorted(place.iterdir()):
            if path.name.startswith("run-") and path.is_dir():
                clusters[str(path.relative_to(ROOT))] = bank(path)
pins = {}
for directory in sorted((ROOT / "target").glob("mailbox_*2026-11-01*")):
    assert directory.is_dir() and not directory.is_symlink(), directory
    for path in sorted(directory.rglob("*")):
        if not path.is_dir():
            pins[str(path.relative_to(ROOT))] = digest(path)
report = {"owner": "PEER-COLLAB.4.4.11.2", "at": datetime.now(timezone.utc).isoformat(),
          "repository_device": DEVICE, "worktrees": [str(p.relative_to(ROOT)) for p in worktrees],
          "clusters": clusters, "current_mailbox_evidence": pins,
          "native_visibility_positive": own.strip(), "postgres_processes": postgres}
if phase == "freeze":
    raw = (OUT / "clusters_dry.log").read_text()
    rows = {}
    for line in raw.splitlines():
        parts = line.split()
        if len(parts) >= 7 and (parts[0].startswith("run-") or parts[0].startswith("target/")):
            label = parts[0] if parts[0].startswith("target/") else "target/pg-tests/" + parts[0]
            rows[label] = (int(parts[3]), int(parts[4]))
    assert rows.keys() == clusters.keys()
    assert all(rows[p] == (r["files"], r["bytes"]) for p, r in clusters.items())
    kept = {m[1] if m[1].startswith("target/") else "target/pg-tests/" + m[1]
            for m in re.finditer(r"^KEEP ([^:]+):", raw, re.M)}
    counts = re.search(r"^retirable: (\d+); kept: (\d+)$", raw, re.M)
    eligible = sorted(clusters.keys() - kept)
    assert counts and int(counts[1]) == len(eligible) and int(counts[2]) == len(kept)
    assert len(eligible) <= 10, "unexpectedly expanded selection"
    report["eligible"] = eligible
    # Independently inspect every uncited whole cluster, including any too young
    # for the guard. No uncited age-only candidate may cross the floor mid-act.
    for label, row in clusters.items():
        path = ROOT / label
        if "retired.json" in row["receipts"]:
            assert label not in eligible
            continue
        cited = command(["git", "grep", "-l", "-F", "--", path.name], accepted=(0, 1))
        if cited:
            assert label not in eligible
            continue
        assert label in eligible, "uncited excluded candidate needs separate review"
        receipt = json.loads((path / "runner.json").read_text())
        assert receipt["state"] == "stopped" and receipt["command_exit"] is not None
        assert not (path / "data/postmaster.pid").exists()
        assert time.time() - path.stat().st_mtime > 3600
        assert not command(["git", "grep", "-l", "-F", "--", path.name[4:]], accepted=(0, 1))
else:
    before = json.loads((OUT / "freeze.json").read_text())
    for key in ("repository_device", "worktrees", "current_mailbox_evidence"):
        assert report[key] == before[key], key
    eligible = before["eligible"]
    report["eligible"] = eligible
    if phase == "preflight":
        assert clusters == before["clusters"], "frozen cluster identities changed"
        assert (datetime.now(timezone.utc) - datetime.fromisoformat(before["at"])).total_seconds() < 300
        for label in eligible:
            assert not command(["git", "grep", "-l", "-F", "--", Path(label).name], accepted=(0, 1))
    else:
        assert clusters.keys() == before["clusters"].keys() - set(eligible)
        assert all(row == before["clusters"][p] for p, row in clusters.items())
        raw = (OUT / "retire.log").read_text()
        removed = {m[1]: int(m[2]) for m in re.finditer(r"^removed (\S+) \((\d+) bytes\)$", raw, re.M)}
        assert removed == {p: before["clusters"][p]["bytes"] for p in eligible}
        assert f"residue verified: {len(clusters)} cluster(s) remain, {sum(removed.values())} bytes removed" in raw
        after = (OUT / "clusters_after.log").read_text()
        assert f"retirable: 0; kept: {len(clusters)}" in after
        assert "STRAY: none" in after
output.write_text(json.dumps(report, indent=2) + "\n")
print(phase, "clusters", len(clusters), "eligible", len(report["eligible"]),
      "mailbox evidence hashes", len(pins), "native process visibility positive; PG processes0")
