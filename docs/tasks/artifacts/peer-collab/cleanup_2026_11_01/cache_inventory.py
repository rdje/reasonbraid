"""Read-only inventories; no individual compiler component is deleted."""
from pathlib import Path
from collections import Counter
from datetime import datetime, timezone
import json
import os
import stat
import subprocess

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / "target/cleanup_2026-11-01"
frozen = json.loads((OUT / "freeze.json").read_text())
assert not (OUT / 'bin_log_census.json').exists(), 'retain prior custody'
roots = [ROOT] + [ROOT / p for p in frozen["worktrees"]]
report = {"captured_at": datetime.now(timezone.utc).isoformat(), "cache_roots": {},
          "top_level_artifacts": {}, "disposition": "all retained; no manual cache/log deletion"}
for root in roots:
    for relative in ("target/release", "target/debug/incremental", "target/debug/deps"):
        base = root / relative
        label = str(base.relative_to(ROOT))
        if not base.exists():
            report["cache_roots"][label] = {"exists": False, "files": {}}
            continue
        assert not base.is_symlink() and base.resolve().is_relative_to(ROOT), base
        assert base.stat().st_dev == frozen["repository_device"], base
        files = {}
        pending = [base]
        while pending:
            directory = pending.pop()
            with os.scandir(directory) as children:
                for child in children:
                    if child.is_dir(follow_symlinks=False):
                        pending.append(Path(child.path))
                    elif child.name.endswith((".bin", ".log")):
                        st = child.stat(follow_symlinks=False)
                        assert stat.S_ISREG(st.st_mode) and st.st_dev == frozen["repository_device"], child.path
                        files[str(Path(child.path).relative_to(ROOT))] = {
                            "bytes": st.st_size, "device": st.st_dev,
                            "inode": st.st_ino, "links": st.st_nlink,
                        }
        rg = subprocess.run(["rg", "--files", "--hidden", "--no-ignore", "-0",
                             "-g", "*.bin", "-g", "*.log", label],
                            cwd=ROOT, capture_output=True)
        assert rg.returncode in (0, 1), (label, rg.returncode, rg.stderr)
        names = {p.decode() for p in rg.stdout.split(b"\0") if p}
        assert names == set(files), (label, names ^ set(files))
        report["cache_roots"][label] = {
            "exists": True, "rg_and_scandir_populations_equal": True,
            "counts": dict(Counter(Path(p).suffix for p in files)),
            "bytes": sum(v["bytes"] for v in files.values()),
            "component_names": dict(Counter(Path(p).name for p in files)), "files": files,
        }
    for directory in (root, root / "target"):
        if not directory.exists():
            continue
        logs = {}
        for p in directory.iterdir():
            if p.suffix in (".log", ".bin"):
                st = p.lstat()
                if stat.S_ISREG(st.st_mode):
                    logs[str(p.relative_to(ROOT))] = {"bytes": st.st_size,
                                                     "device": st.st_dev, "inode": st.st_ino}
        report["top_level_artifacts"][str(directory.relative_to(ROOT))] = logs
(OUT / "bin_log_census.json").write_text(json.dumps(report, indent=2) + "\n")
for name, row in report["cache_roots"].items():
    print(name, row.get("counts", {}), row.get("bytes", 0), "bytes; retained")
print("Top-level log/bin artifacts retained:", sum(len(v) for v in report["top_level_artifacts"].values()))
