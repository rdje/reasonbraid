#!/usr/bin/env python3
"""Run the full local checkpoint, one receipt per command (`PHASE-8.6.8.1`).

`docs/ci.md` lists the checkpoint commands and says how to drive them: a
script that records a receipt per command and STOPS at the first failure, read by
its receipts, never by a caller's exit status. Until this file every checkpoint
was driven by a throwaway under `target/`, and one of them was reported
"completed (exit code 0)" while its own summary said it had stopped, because the
invocation ended with an `echo`.

- **The tree must be clean.** A checkpoint is evidence about a revision; run on
  uncommitted changes it names none. `--allow-dirty` runs anyway and says so in
  every receipt.
- **Each command gets a log and a receipt** under `target/checkpoint/<run>/`:
  `NN-name.log`, and one line of `receipts.jsonl` with the command, its start
  and end, its elapsed time and its exit status. `summary.json` names the
  revision, whether the tree was clean, and where the run stopped.
- **The first failure stops the run.** A stopped checkpoint is a FAILED one,
  never a partial pass, however many earlier commands were green.
- **`--from NAME` resumes** at a named command, skipping the earlier ones; the
  summary says which were skipped, so a resumed run cannot pass for a full one.

Usage:
    python3 -B scripts/run_checkpoint.py [--from NAME] [--allow-dirty]
    python3 -B scripts/run_checkpoint.py --list
    python3 -B scripts/run_checkpoint.py --self-test

Exit status: 0 when every command ran and passed; 1 when one failed or was
interrupted; 2 when the run could not start.
"""

from __future__ import annotations

import argparse
import json
import os
import signal
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUNS = ROOT / "target" / "checkpoint"


@dataclass(frozen=True)
class Step:
    name: str
    argv: tuple[str, ...]
    # Variables removed from the environment for this command only.
    unset: tuple[str, ...] = ()


# The commands of `docs/ci.md`, in its order. Binaries are built first so
# the extraction test cannot pass by skipping a missing worker.
STEPS: tuple[Step, ...] = (
    Step("01-build", ("python3", "-B", "scripts/project_env.py", "cargo", "build",
                      "--workspace", "--bins", "--locked")),
    Step("02-check", ("make", "check"), unset=("DATABASE_URL",)),
    Step("03-python", ("python3", "-B", "scripts/project_env.py", "python3", "-B",
                       "scripts/run_python_tests.py", "discover", "-s", "scripts/tests", "-p", "test_*.py",
                       "-v")),
    Step("04-pg-demo", ("python3", "-B", "scripts/project_env.py", "python3", "-B",
                       "scripts/ci_browser.py", "--timeout", "5400", "--",
                       "bash", "scripts/run_pg_tests.sh", "--demo")),
    Step("04a-multi-peer-mailbox", ("make", "test-multi-peer")),
    Step("04b-multi-peer-coordinator", ("make", "test-multi-peer-coordinator")),
    Step("05-gate", ("make", "gate")),
    Step("06-deny", ("make", "deny")),
    Step("07-secret-scan", ("make", "secret-scan")),
    Step("08-book", ("make", "docs")),
)


def git(*args: str, cwd: Path) -> str:
    return subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True,
                          check=True).stdout.strip()


def now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def run(steps: tuple[Step, ...], *, cwd: Path, runs: Path, start: str | None,
        allow_dirty: bool) -> int:
    """Run `steps` from `start` (or the first), stopping at the first failure."""
    names = [step.name for step in steps]
    if start is not None and start not in names:
        print(f"checkpoint: no command named {start!r}; the commands are {', '.join(names)}",
              file=sys.stderr)
        return 2
    try:
        revision = git("rev-parse", "HEAD", cwd=cwd)
        dirty = bool(git("status", "--porcelain", "--untracked-files=normal", cwd=cwd))
    except subprocess.CalledProcessError as error:
        print(f"checkpoint: cannot read the revision: {error}", file=sys.stderr)
        return 2
    if dirty and not allow_dirty:
        print("checkpoint: the tree has uncommitted changes, so the evidence would name no "
              "revision; commit them, or pass --allow-dirty", file=sys.stderr)
        return 2

    # The name is made unique by EXCLUSIVE CREATION, not by the clock: two runs
    # in one second named by time alone collided, and the second died with a
    # traceback (found by this file's self-test under a mutant). The time and
    # revision stay in the name for a reader.
    runs.mkdir(parents=True, exist_ok=True)
    stamp = f"{datetime.now(timezone.utc):%Y%m%dT%H%M%SZ}-{revision[:8]}-"
    run_dir = Path(tempfile.mkdtemp(dir=runs, prefix=stamp))
    first = names.index(start) if start is not None else 0
    skipped = names[:first]
    summary = {"revision": revision, "clean_tree": not dirty, "skipped": skipped,
               "started_at": now(), "passed": [], "stopped_at": None, "result": None}

    def write_summary() -> None:
        (run_dir / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")

    write_summary()
    print(f"checkpoint: {run_dir.relative_to(cwd) if run_dir.is_relative_to(cwd) else run_dir}"
          f" at {revision[:8]}" + (" (DIRTY tree)" if dirty else ""))
    for step in steps[first:]:
        log = run_dir / f"{step.name}.log"
        env = {key: value for key, value in os.environ.items() if key not in step.unset}
        started, began = now(), time.monotonic()
        print(f"  {step.name}: running ({' '.join(step.argv)})", flush=True)
        try:
            with log.open("wb") as out:
                rc = subprocess.run(step.argv, cwd=cwd, env=env, stdout=out,
                                    stderr=subprocess.STDOUT).returncode
        except KeyboardInterrupt:
            rc = -signal.SIGINT
        except OSError as error:
            log.write_text(f"checkpoint: could not start the command: {error}\n")
            rc = 127
        receipt = {"step": step.name, "command": list(step.argv), "unset": list(step.unset),
                   "started_at": started, "ended_at": now(),
                   "elapsed_s": round(time.monotonic() - began, 1), "rc": rc,
                   "log": log.name, "revision": revision, "clean_tree": not dirty}
        with (run_dir / "receipts.jsonl").open("a") as receipts:
            receipts.write(json.dumps(receipt) + "\n")
        print(f"  {step.name}: rc={rc} in {receipt['elapsed_s']} s", flush=True)
        if rc != 0:
            summary.update(stopped_at=step.name, result="stopped", ended_at=now())
            write_summary()
            print(f"CHECKPOINT STOPPED at {step.name} (rc={rc}); log: {log}")
            return 1
        summary["passed"].append(step.name)
        write_summary()
    summary.update(result="passed" if not skipped else "passed after resuming",
                   ended_at=now())
    write_summary()
    print("CHECKPOINT PASSED" + (f" (resumed; skipped {', '.join(skipped)})" if skipped else ""))
    return 0


def self_test() -> int:
    """The driver's own controls, on stand-in commands in a scratch repository."""
    failures = []
    scratch = ROOT / "target" / "doctrine_scratch"
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=scratch, prefix="run-checkpoint-selftest.") as tmp:
        repo = Path(tmp) / "repo"
        repo.mkdir()
        for args in (("init", "-q"), ("-c", "user.email=t@t", "-c", "user.name=t",
                                       "commit", "-q", "--allow-empty", "-m", "base")):
            subprocess.run(["git", *args], cwd=repo, check=True, capture_output=True)
        ok = Step("01-ok", ("true",))
        fail = Step("02-fail", ("sh", "-c", "echo boom; exit 3"))
        later = Step("03-later", ("true",))
        env_probe = Step("01-env", ("sh", "-c", 'test -z "${RB_SELFTEST_VAR:-}"'),
                         unset=("RB_SELFTEST_VAR",))

        def quiet(*args, **kwargs) -> int:
            with open(os.devnull, "w") as sink:
                stdout, stderr = sys.stdout, sys.stderr
                sys.stdout = sys.stderr = sink
                try:
                    return run(*args, **kwargs)
                finally:
                    sys.stdout, sys.stderr = stdout, stderr

        def last_run(runs: Path) -> Path:
            return sorted(runs.iterdir())[-1]

        def receipts(run_dir: Path) -> list[dict]:
            path = run_dir / "receipts.jsonl"
            return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

        # (1) a failure stops the run: rc 1, the later command never runs.
        runs = Path(tmp) / "runs1"
        rc = quiet((ok, fail, later), cwd=repo, runs=runs, start=None, allow_dirty=False)
        got = [(r["step"], r["rc"]) for r in receipts(last_run(runs))]
        summary = json.loads((last_run(runs) / "summary.json").read_text())
        if rc != 1 or got != [("01-ok", 0), ("02-fail", 3)] or summary["stopped_at"] != "02-fail":
            failures.append(f"stop at the first failure: rc={rc}, receipts={got}, summary={summary}")
        if "boom" not in (last_run(runs) / "02-fail.log").read_text():
            failures.append("the failing command's output is in its log")

        # (2) every command passing: rc 0, a receipt each, result passed.
        runs = Path(tmp) / "runs2"
        rc = quiet((ok, later), cwd=repo, runs=runs, start=None, allow_dirty=False)
        summary = json.loads((last_run(runs) / "summary.json").read_text())
        if rc != 0 or summary["result"] != "passed" or summary["passed"] != ["01-ok", "03-later"]:
            failures.append(f"a passing run: rc={rc}, summary={summary}")

        # (3) a dirty tree is refused before anything runs, and allowed when asked.
        (repo / "untracked.txt").write_text("x")
        runs = Path(tmp) / "runs3"
        rc = quiet((ok,), cwd=repo, runs=runs, start=None, allow_dirty=False)
        if rc != 2 or runs.exists():
            failures.append(f"a dirty tree is refused: rc={rc}, run written={runs.exists()}")
        rc = quiet((ok,), cwd=repo, runs=runs, start=None, allow_dirty=True)
        if rc != 0 or receipts(last_run(runs))[0]["clean_tree"] is not False:
            failures.append("--allow-dirty runs and marks every receipt dirty")
        (repo / "untracked.txt").unlink()

        # (4) --from resumes at the named command and the summary names the skipped.
        runs = Path(tmp) / "runs4"
        rc = quiet((fail, later), cwd=repo, runs=runs, start="03-later", allow_dirty=False)
        summary = json.loads((last_run(runs) / "summary.json").read_text())
        if rc != 0 or summary["skipped"] != ["02-fail"] or summary["result"] != "passed after resuming":
            failures.append(f"--from resumes and says so: rc={rc}, summary={summary}")
        if quiet((ok,), cwd=repo, runs=runs, start="99-none", allow_dirty=False) != 2:
            failures.append("--from with an unknown name is refused")

        # (5) two runs in the same second each get their own directory.
        runs = Path(tmp) / "runs5"
        first_rc = quiet((ok,), cwd=repo, runs=runs, start=None, allow_dirty=False)
        second_rc = quiet((ok,), cwd=repo, runs=runs, start=None, allow_dirty=False)
        if (first_rc, second_rc) != (0, 0) or len(list(runs.iterdir())) != 2:
            failures.append(f"back-to-back runs collide: rc={first_rc},{second_rc}")

        # (6) a variable a step unsets is absent from that command's environment.
        os.environ["RB_SELFTEST_VAR"] = "set"
        try:
            runs = Path(tmp) / "runs6"
            if quiet((env_probe,), cwd=repo, runs=runs, start=None, allow_dirty=False) != 0:
                failures.append("a step's unset variable reached its command")
        finally:
            del os.environ["RB_SELFTEST_VAR"]

    # (7) the configured step names and order match the documented checkpoint.
    names = [step.name for step in STEPS]
    expected_names = [
        "01-build", "02-check", "03-python", "04-pg-demo",
        "04a-multi-peer-mailbox", "04b-multi-peer-coordinator",
        "05-gate", "06-deny", "07-secret-scan", "08-book",
    ]
    if names != expected_names:
        failures.append(f"the checkpoint steps match the documented order: {names}")

    if failures:
        for failure in failures:
            print(f"SELF-TEST FAILED: {failure}", file=sys.stderr)
        return 1
    print("self-test: 7 cases pass (stop at the first failure, a passing run, a dirty tree "
          "refused and allowed, --from resumes and says so, back-to-back runs apart, a step's "
          "unset variable, the list)")
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--from", dest="start", metavar="NAME",
                        help="resume at this command, skipping the earlier ones")
    parser.add_argument("--allow-dirty", action="store_true",
                        help="run on uncommitted changes; every receipt says so")
    parser.add_argument("--list", action="store_true", help="print the commands and exit")
    parser.add_argument("--self-test", action="store_true", help="run the driver's own controls")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if args.list:
        for step in STEPS:
            unset = f"  (without {', '.join(step.unset)})" if step.unset else ""
            print(f"{step.name}: {' '.join(step.argv)}{unset}")
        return 0
    return run(STEPS, cwd=ROOT, runs=RUNS, start=args.start, allow_dirty=args.allow_dirty)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
