"""Freeze the declared cleanup population independently of the retirement guard."""
from pathlib import Path
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
import re
import stat
import subprocess

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / "target/cleanup_2026-10-24"
DEV = ROOT.stat().st_dev
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('phase', choices=('freeze', 'residue'))
phase = parser.parse_args().phase
assert OUT.is_dir() and not OUT.is_symlink() and OUT.stat().st_dev == DEV
assert not (OUT / (phase + '.json')).exists(), 'retain prior custody'


def command(argv, cwd=ROOT, accepted=(0,)):
    p = subprocess.run(argv, cwd=cwd, capture_output=True)
    assert p.returncode in accepted, (argv, p.returncode, p.stderr)
    return p


def digest(path):
    st = path.lstat()
    assert stat.S_ISREG(st.st_mode) and st.st_dev == DEV, path
    h = hashlib.sha256()
    with path.open("rb") as source:
        while block := source.read(1024 * 1024):
            h.update(block)
    return {"bytes": st.st_size, "sha256": h.hexdigest()}


def tree_bank(path):
    st = path.lstat()
    assert stat.S_ISDIR(st.st_mode) and st.st_dev == DEV, path
    stack = [path]
    count = size = 0
    links = []
    while stack:
        for child in stack.pop().iterdir():
            cs = child.lstat()
            assert cs.st_dev == DEV, child
            if stat.S_ISDIR(cs.st_mode):
                stack.append(child)
            else:
                assert not stat.S_ISLNK(cs.st_mode), child
                count += 1
                size += cs.st_size
    receipts = {name: digest(path / name) for name in ("runner.json", "retired.json")
                if (path / name).exists()}
    return {"device": st.st_dev, "inode": st.st_ino, "files": count,
            "bytes": size, "receipts": receipts}


own = command(["ps", "-p", str(os.getpid()), "-o", "pid=,lstart=,args="])
assert own.stdout.split()[0] == str(os.getpid()).encode()
snapshot = command(["ps", "-axo", "pid=,comm="])
postgres = []
for line in snapshot.stdout.decode().splitlines():
    fields = line.strip().split(None, 1)
    if len(fields) == 2 and Path(fields[1]).name in {"postgres", "postmaster"}:
        postgres.append(line)
assert not postgres, postgres
listed = command(["git", "worktree", "list", "--porcelain", "-z"]).stdout.decode()
trees = []
common = command(["git", "rev-parse", "--git-common-dir"]).stdout.decode().strip()
common = (ROOT / common).resolve()
for field in listed.split("\0"):
    if field.startswith("worktree "):
        path = Path(field[len("worktree "):]).resolve()
        if path != ROOT and path.is_relative_to(ROOT / "target"):
            cd = command(["git", "rev-parse", "--git-common-dir"], cwd=path).stdout.decode().strip()
            assert (path / cd).resolve() == common, path
            trees.append(path)
places = [ROOT / "target/pg-tests"] + [t / "target/pg-tests" for t in trees]
clusters = {}
unexpected = []
for place in places:
    if not place.exists():
        continue
    for path in sorted(place.iterdir()):
        if not path.is_dir():
            continue
        if not path.name.startswith("run-"):
            if (path / "data/PG_VERSION").exists():
                unexpected.append(str(path.relative_to(ROOT)))
            continue
        key = str(path.relative_to(ROOT))
        row = tree_bank(path)
        if "retired.json" not in row["receipts"]:
            cited = command(["git", "grep", "-l", "-F", "--", path.name], accepted=(0, 1))
            row["tracked_citations"] = cited.stdout.decode().splitlines()
        clusters[key] = row
assert not unexpected, unexpected
log = (OUT / ("clusters_dry.log" if phase == "freeze" else "clusters_after.log")).read_text()
verdict = re.search(r"^retirable: (\d+); kept: (\d+)$", log, re.M)
assert verdict and sum(map(int, verdict.groups())) == len(clusters)
assert int(verdict[1]) == 0, "nonempty retirement set needs a separate eligibility audit"
table = {}
for line in log.splitlines():
    parts = line.split()
    if len(parts) >= 6 and (parts[0].startswith("run-") or parts[0].startswith("target/")):
        try:
            count, size = int(parts[3]), int(parts[4])
        except ValueError:
            continue
        name = parts[0] if parts[0].startswith("target/") else "target/pg-tests/" + parts[0]
        table[name] = (count, size)
assert set(table) == set(clusters)
assert all(table[name] == (row["files"], row["bytes"]) for name, row in clusters.items())
prior = json.loads((ROOT / "target/cleanup_2026-10-23/frozen.json").read_text())
pins = []
for expected in prior["preserved_pins"]:
    actual = {"path": expected["path"], **digest(ROOT / expected["path"])}
    assert actual == expected, actual
    pins.append(actual)
fifo = prior["fifo"]
fs = (ROOT / fifo["path"]).lstat()
assert stat.S_ISFIFO(fs.st_mode)
assert (stat.S_IMODE(fs.st_mode), fs.st_dev, fs.st_ino) == (fifo["mode"], fifo["device"], fifo["inode"])
assert all(row.get("tracked_citations") for row in clusters.values() if "retired.json" not in row["receipts"])
report = {"owner": "PEER-COLLAB.4.3.2.2.2.3.33",
          "base_commit": command(["git", "rev-parse", "HEAD"]).stdout.decode().strip(),
          "frozen_at": datetime.now(timezone.utc).isoformat(), "repository_device": DEV,
          "worktrees": [str(t.relative_to(ROOT)) for t in trees], "clusters": clusters,
          "eligible": [], "preserved_pins": pins, "fifo": fifo,
          "prior_independent_dataset_qualification_reference": prior["prior_independent_dataset_qualification_reference"],
          "native_visibility_positive": own.stdout.decode(), "postgres_processes": postgres,
          "unexpected_unmodelled_cluster_directories": unexpected,
          "producer": digest(Path(__file__))}
(OUT / (phase + ".json")).write_text(json.dumps(report, indent=2) + "\n")
print(phase.upper(), len(clusters), "clusters;", len(pins), "pins exact; FIFO metadata only; no retirable paths.")
