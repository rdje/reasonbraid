"""Read-only citation review of the public guard's bounded dry retirement set."""
from pathlib import Path
import json
import re
import subprocess

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / "target/cleanup_2026-11-01"
report_path = OUT / "aliases.json"
assert not report_path.exists(), "preserve prior observation"
raw = (OUT / "clusters_dry.log").read_text()
rows = {}
for line in raw.splitlines():
    parts = line.split()
    if len(parts) >= 7 and (parts[0].startswith("run-") or parts[0].startswith("target/")):
        rows[parts[0]] = {"state": parts[1], "files": int(parts[3]), "bytes": int(parts[4])}
kept = {m[1] for m in re.finditer(r"^KEEP ([^:]+):", raw, re.M)}
counts = re.search(r"^retirable: (\d+); kept: (\d+)$", raw, re.M)
assert counts and int(counts[1]) == len(rows.keys() - kept) and int(counts[2]) == len(kept)
assert kept <= rows.keys()
report = {}
for label in sorted(rows.keys() - kept):
    name = Path(label).name
    assert name.startswith("run-")
    exact = subprocess.run(["git", "grep", "-l", "-F", "--", name], cwd=ROOT,
                           capture_output=True, text=True)
    assert exact.returncode == 1, (name, exact.returncode, exact.stderr)
    suffix = subprocess.run(["git", "grep", "-l", "-F", "--", name[4:]], cwd=ROOT,
                            capture_output=True, text=True)
    assert suffix.returncode in (0, 1), (name, suffix.stderr)
    path = label if label.startswith("target/") else "target/pg-tests/" + label
    report[path] = {**rows[label], "suffix_citations": suffix.stdout.splitlines()}
report_path.write_text(json.dumps(report, indent=2) + "\n")
print(json.dumps({"candidates": len(report), "suffix_cited": {
    p: r["suffix_citations"] for p, r in report.items() if r["suffix_citations"]
}}, indent=2))
