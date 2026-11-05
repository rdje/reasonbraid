#!/usr/bin/env python3
"""Rehearse rolling back to the previous release, as a release check (`PHASE-8.6.6.5`).

`scripts/rehearse_rollback.py` answers whether one pair of binaries rolls back.
This makes it a check on a release: it builds `rb-server` and `rb-node` at the
previous release in a temporary worktree, builds the current ones, runs the three
rehearsals, and judges them by what ROADMAP §17.6 and the runbook promise.

- **The restore path must hold, always**: the previous server starts on the
  pre-upgrade dump and reads what was written before it.
- **Rollback by binary must hold** for the server and for the node when the
  previous release has the rollback window (`reasonbraid_core::schema_window`,
  from `PHASE-8.6.6.4`) and no contraction (`NNNN_contract_…`) has landed in
  that half's migrations since. Otherwise binary rollback is not promised, and
  its result is reported but not required: the runbook already says that rolling
  back across a contraction, or to a release before the window, is a restore.

The previous release is the commit the last push replaced: in CI the push's
`before`, locally `origin/main` by default.

Usage (through the project's environment):
    python3 -B scripts/project_env.py python3 -B scripts/rehearse_release.py [--previous REV]
    python3 -B scripts/rehearse_release.py --self-test

Exit status: 0 when every required rehearsal held; 1 when one did not; 2 on a
harness error. Each run reserves a private directory under
`target/rehearse-release/`; its uniquely named sibling JSON receipt remains
compatible with the CI artifact glob. Earlier outputs/worktrees are untouched.
Git must support `worktree add --relative-paths`. Failed setup/builds retain the
new worktree for diagnosis; completed rehearsals remove only their own worktree.
"""

from __future__ import annotations

import argparse
import base64
import json
import shutil
import tempfile
import subprocess
import sys
import traceback
from pathlib import Path

from project_env import local_directory

ROOT = Path(__file__).resolve().parents[1]
WINDOW = "crates/reasonbraid-core/src/schema_window.rs"
MIGRATIONS = {"server": "migrations", "node": "crates/reasonbraid-node/migrations"}


def git(*args: str, cwd: Path = ROOT) -> str:
    return subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, check=True).stdout


def requirements(has_window: bool, contracted: dict[str, list[str]]) -> dict[str, str]:
    """Which rehearsals must hold, and why, for a previous release with or
    without the window and the contractions landed since, per half."""
    required = {"restore": "the runbook's restore path is always promised"}
    for half in ("server", "node"):
        if not has_window:
            required[half] = "informational: the previous release predates the rollback window"
        elif contracted[half]:
            required[half] = f"informational: contraction(s) since — {', '.join(contracted[half])}"
        else:
            required[half] = "required: the previous release has the window, and only expansions landed"
    return required


def build(cwd: Path, packages: list[tuple[str, str]]) -> None:
    command = ["python3", "-B", "scripts/project_env.py", "cargo", "build", "--locked"]
    for package, binary in packages:
        command += ["-p", package, "--bin", binary]
    offline = subprocess.run(command[:6] + ["--offline"] + command[6:], cwd=cwd, capture_output=True, text=True)
    if offline.returncode != 0:
        # The previous release may lock a crate the local cache lacks; CI has the
        # network, and a local run can seed the cache first.
        subprocess.run(command, cwd=cwd, check=True, capture_output=True, text=True)


def rehearse(mode: list[str], new: Path, old: Path) -> dict:
    done = subprocess.run(
        ["python3", "-B", "scripts/project_env.py", "python3", "-B", "scripts/rehearse_rollback.py",
         *mode, "--new", str(new), "--old", str(old)],
        cwd=ROOT, capture_output=True, text=True)
    text = done.stdout
    start = text.find("{\n")
    report = json.loads(text[start:text.rfind("}") + 1]) if start >= 0 else {"raw": text[-1500:]}
    return {"exit": done.returncode, "verdict": report.get("verdict"), "report": report}


def failure_receipt(error: BaseException, *, previous: str, current: str,
                    run_dir: Path, stage: str) -> dict:
    def relative(value: object) -> str:
        return str(value).replace(str(ROOT) + "/", "").replace(str(ROOT), ".")

    def output(value: str | bytes | None) -> dict | None:
        if value is None:
            return None
        if isinstance(value, bytes):
            return {"encoding": "base64", "data": base64.b64encode(value).decode("ascii")}
        return {"encoding": "text", "data": value}

    native = isinstance(error, subprocess.CalledProcessError)
    command = error.cmd if native else None
    if isinstance(command, (list, tuple)):
        command = [relative(argument) for argument in command]
    elif command is not None:
        command = relative(command)
    return {
        "previous": previous, "current": current,
        "run_directory": str(run_dir.relative_to(ROOT)),
        "state": "setup_failed", "stage": stage, "held": False,
        "error": {
            "type": type(error).__name__, "message": relative(error),
            "traceback": relative("".join(traceback.format_exception(error))),
            "command": command, "exit": error.returncode if native else None,
            "stdout": output(error.stdout) if native else None,
            "stderr": output(error.stderr) if native else None,
        },
    }


def self_test() -> int:
    failed = 0

    def expect(label, got, want):
        nonlocal failed
        if got != want:
            failed += 1
            print(f"self-test FAILED: {label}: got {got!r}, want {want!r}", file=sys.stderr)

    before = requirements(False, {"server": [], "node": []})
    expect("before the window, only the restore is required",
           [k for k, v in before.items() if not v.startswith("informational")], ["restore"])
    after = requirements(True, {"server": [], "node": []})
    expect("with the window and only expansions, all three are required",
           [k for k, v in after.items() if not v.startswith("informational")], ["restore", "server", "node"])
    contracted = requirements(True, {"server": ["0130_contract_drop_x.sql"], "node": []})
    expect("a server contraction makes the server's binary rollback informational",
           contracted["server"].startswith("informational: contraction"), True)
    expect("and leaves the node's required", contracted["node"].startswith("required"), True)
    if failed:
        return 1
    print("self-test: 4 cases pass")
    return 0


def main(argv: list[str]) -> int:
    if argv == ["--self-test"]:
        return self_test()
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--previous", default="origin/main")
    args = parser.parse_args(argv)
    previous = git("rev-parse", "--verify", f"{args.previous}^{{commit}}").strip()
    current = git("rev-parse", "HEAD").strip()
    contracted = {half: [Path(f).name for f in git("diff", "--name-only", previous, "HEAD", "--", path).split()
                         if "_contract_" in Path(f).name]
                  for half, path in MIGRATIONS.items()}
    home = local_directory(ROOT, "target/rehearse-release")
    # Reserve one namespace for this run before creating any worktree or output.
    # Repeating a previous revision must not replace its earlier evidence.
    run_dir = Path(tempfile.mkdtemp(prefix=f"{previous[:8]}-{current[:8]}-", dir=home))
    worktree = run_dir / "previous-release"
    out = home / f"{run_dir.name}.json"
    print(f"rehearse-release: run {run_dir.relative_to(ROOT)}", flush=True)
    stage = "create_previous_worktree"
    try:
        git("worktree", "add", "--relative-paths", "--detach", str(worktree), previous)
        stage = "inspect_previous_release"
        has_window = (worktree / WINDOW).exists()
        need = requirements(has_window, contracted)
        packages = [("reasonbraid-server", "rb-server"), ("reasonbraid-node", "rb-node")]
        stage = "build_current"
        build(ROOT, packages)
        stage = "build_previous"
        build(worktree, packages)
        stage = "hold_previous_binaries"
        holding = run_dir / "binaries"
        holding.mkdir()
        for name in ("rb-server", "rb-node"):
            shutil.copy2(worktree / "target" / "debug" / name, holding / f"{name}-previous")
        new_server, new_node = ROOT / "target/debug/rb-server", ROOT / "target/debug/rb-node"
        old_server, old_node = holding / "rb-server-previous", holding / "rb-node-previous"
        results = {}
        for half, mode, new, old in (
                ("restore", ["--via-restore"], new_server, old_server),
                ("server", [], new_server, old_server),
                ("node", ["--node"], new_node, old_node)):
            stage = "rehearse_" + half
            results[half] = rehearse(mode, new, old)
    except BaseException as error:
        # No cleanup of incomplete work: retain the exact inputs and diagnostics.
        try:
            with out.open("x") as stream:
                json.dump(failure_receipt(error, previous=previous, current=current,
                                         run_dir=run_dir, stage=stage), stream, indent=1)
            print(f"rehearse-release: failure receipt {out.relative_to(ROOT)}", file=sys.stderr)
        except OSError as receipt_error:
            print(f"rehearse-release: failure receipt unavailable: {receipt_error}", file=sys.stderr)
        print(f"rehearse-release: incomplete run retained at {run_dir.relative_to(ROOT)}",
              file=sys.stderr)
        raise
    cleanup = subprocess.run(["git", "worktree", "remove", "--force", str(worktree)],
                             cwd=ROOT, capture_output=True, text=True)
    failures = [half for half, why in need.items()
                if not why.startswith("informational") and results[half]["exit"] != 0]
    receipt = {
        "previous": previous, "current": current, "previous_has_window": has_window,
        "contractions_since": contracted,
        "rehearsals": {half: {"required": need[half], "exit": r["exit"], "verdict": r["verdict"]}
                       for half, r in results.items()},
        "held": not failures and cleanup.returncode == 0,
        "worktree_cleanup_exit": cleanup.returncode,
    }
    with out.open("x") as stream:
        stream.write(json.dumps({**receipt, "run_directory": str(run_dir.relative_to(ROOT)),
                                 "reports": {h: r["report"] for h, r in results.items()}}, indent=1))
    print(json.dumps(receipt, indent=1))
    print(f"rehearse-release: receipt {out.relative_to(ROOT)}")
    if cleanup.returncode != 0:
        print(f"rehearse-release: owned worktree cleanup failed ({cleanup.returncode}); "
              f"retained at {worktree.relative_to(ROOT)}\n{cleanup.stdout}{cleanup.stderr}",
              file=sys.stderr)
        return 2
    if failures:
        print(f"rehearse-release: a required rehearsal did not hold: {', '.join(failures)}", file=sys.stderr)
        return 1
    return 0


def entrypoint(argv: list[str]) -> int:
    try:
        return main(argv)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        if isinstance(error, subprocess.CalledProcessError):
            for output in (error.stdout, error.stderr):
                if output:
                    print(output.decode(errors="replace") if isinstance(output, bytes) else output,
                          file=sys.stderr)
        print(f"rehearse-release: harness error: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(entrypoint(sys.argv[1:]))
