#!/usr/bin/env python3
"""SCRIPT-CONTROLS — a commit that changes a script runs the Python controls that exercise it (`SIGNOFF-REPAIR.11.84.1`).

The Python controls under `scripts/tests/` ran before a push and on no commit, so
`REPAIR-0605` broke `scripts/check_task_acceptance.sh` for its own test suite and
sixty commits went by before a checkpoint ran the suite (`SIGNOFF-REPAIR.11.84`).
That commit staged the checker, and `test_task_acceptance.py` names it.

- **Which modules a commit asks** is derived from the modules, never kept by
  hand: a module's subjects are the `name.sh`, `name.py` and native `name.c` tokens in its source,
  including complete basenames with embedded dots,
  and the scripts it imports (`import run_pg_tests` where `scripts/run_pg_tests.py`
  exists). A commit asks every module one of whose subjects it stages under
  `scripts/` or `.githooks/`, or as a Python source anywhere in this repository,
  and every module it stages itself. Matching remains by complete basename,
  not an inferred transitive dependency graph.
- **The modules are read from the index**, as the commit carries them; they RUN
  from the working tree. Reviewed deterministic banks require matching index
  inputs before same-unit reuse; unknown/native banks run every time.
- **A commit that stages no script asks nothing** and costs nothing.

Usage:
    python3 -B scripts/check_script_controls.py              # the staged commit
    python3 -B scripts/check_script_controls.py --gate       # once, retaining checker-level failures too
    python3 -B scripts/check_script_controls.py --map        # every module's subjects
    python3 -B scripts/check_script_controls.py --self-test
    python3 -B scripts/check_script_controls.py --run test_example.py
    python3 -B scripts/check_script_controls.py --fresh

Exit status: 0 when every asked module passes (or none is asked); 1 when one fails.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import control_receipts

ROOT = Path(__file__).resolve().parents[1]
TESTS = "scripts/tests"
FILE_TOKEN = re.compile(r"\b([A-Za-z0-9_.-]+\.(?:sh|py|c))\b")
IMPORT = re.compile(r"^\s*(?:import|from)\s+([A-Za-z_][A-Za-z0-9_]*)", re.MULTILINE)
TIMEOUT_S = 600


def subjects(source: str, script_names: set[str]) -> set[str]:
    """The script file names a module exercises: named as files, or imported."""
    named = set(FILE_TOKEN.findall(source))
    imported = {f"{name}.py" for name in IMPORT.findall(source) if f"{name}.py" in script_names}
    return named | imported


def asked(modules: dict[str, str], staged: list[str], script_names: set[str]) -> list[str]:
    """The modules (`test_*.py` file names) a commit staging `staged` must run."""
    staged_scripts = {Path(path).name for path in staged
                      if path.startswith(("scripts/", ".githooks/")) or path.endswith(".py")}
    return [
        module for module, source in sorted(modules.items())
        if f"{TESTS}/{module}" in staged or subjects(source, script_names) & staged_scripts
    ]


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True,
                          check=True).stdout


def index_modules() -> dict[str, str]:
    paths = [p for p in git("ls-files", f"{TESTS}/test_*.py").split() if p]
    return {Path(p).name: git("show", f":{p}") for p in paths}


def script_names() -> set[str]:
    # Git's pathspec includes tracked Python recursively, without traversing
    # submodules. Keep existing shell/native helper discovery in its old roots.
    return {Path(p).name for p in git("ls-files", "scripts", ".githooks", "*.py").split()
            if p.endswith((".py", ".sh", ".c"))}


def retain_failure(module: str, command: list[str], output: bytes,
                   returncode: int | None, elapsed: float, *, timed_out: bool) -> Path:
    """Keep the first native failure, without another run or an invented status."""
    directory = ROOT / "target" / "script-controls-failures"
    if not directory.resolve().is_relative_to(ROOT.resolve()):
        raise OSError("script-control evidence must remain inside repository")
    directory.mkdir(parents=True, exist_ok=True)
    if directory.stat().st_dev != ROOT.stat().st_dev:
        raise OSError("script-control evidence must remain on repository volume")
    attempt = Path(tempfile.mkdtemp(prefix="failure-", dir=directory))
    (attempt / "output.log").write_bytes(output)
    (attempt / "result.json").write_text(json.dumps({
        "module": module, "args": command, "returncode": returncode,
        "elapsed_seconds": elapsed, "timed_out": timed_out,
    }) + "\n")
    return attempt.relative_to(ROOT)


def run_module(module: str, *, fresh: bool = False, staged: bool = False) -> tuple[bool, str]:
    command = ["python3", "-B", "scripts/project_env.py", "python3", "-B", "scripts/run_python_tests.py",
               "discover", "-s", TESTS, "-p", module]
    started = time.monotonic()
    try:
        before = control_receipts.fingerprint(ROOT, module, command, staged=staged)
        cached = None if fresh else control_receipts.load(ROOT, before, command)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        return False, f"SCRIPT-CONTROLS: input qualification refused: {error}"
    if cached is not None:
        try:
            if before != control_receipts.fingerprint(ROOT, module, command, staged=staged):
                return False, "SCRIPT-CONTROLS: inputs changed during receipt lookup"
        except (OSError, ValueError, subprocess.CalledProcessError) as error:
            return False, f"SCRIPT-CONTROLS: receipt lookup qualification refused: {error}"
        return True, cached.decode(errors="replace") + "\nSCRIPT-CONTROLS: reused exact-input receipt\n"
    try:
        result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, timeout=TIMEOUT_S)
        output, returncode, timed_out = result.stdout, result.returncode, False
    except subprocess.TimeoutExpired as error:
        output, returncode, timed_out = error.output or b"", None, True
    if returncode == 0 and not timed_out:
        try:
            after = control_receipts.fingerprint(ROOT, module, command, staged=staged)
            if before != after:
                return False, (output.decode(errors="replace") +
                               "\nSCRIPT-CONTROLS: inputs changed during check; result cannot be reused or accepted")
            control_receipts.save(ROOT, before, command, output, time.monotonic() - started)
        except (OSError, ValueError, subprocess.CalledProcessError) as error:
            return False, output.decode(errors="replace") + f"\nSCRIPT-CONTROLS: receipt qualification refused: {error}"
        return True, output.decode(errors="replace")
    elapsed = time.monotonic() - started
    text = output.decode(errors="replace")
    if timed_out:
        text += f"\ntimed out after {TIMEOUT_S} s; native return code unavailable"
    try:
        retained = retain_failure(module, command, output, returncode, elapsed, timed_out=timed_out)
    except OSError as error:
        # A storage failure must not hide the original diagnostic or turn green.
        print(text, file=sys.stderr)
        return False, f"{text}\nSCRIPT-CONTROLS: failure capture refused: {error}"
    return False, f"{text}\nSCRIPT-CONTROLS: first native failure retained at {retained}"


def run_gate(*, fresh: bool = False) -> int:
    """Run the fixed checker once; preserve crashes before module discovery too."""
    command = ["python3", "-B", "scripts/check_script_controls.py"]
    if fresh:
        command.append("--fresh")
    started = time.monotonic()
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if result.returncode == 0:
        print(result.stdout.decode(errors="replace"), end="")
        return 0
    # Preserve the entire checker diagnostic, including module evidence links.
    sys.stderr.buffer.write(result.stdout)
    sys.stderr.buffer.flush()
    try:
        retained = retain_failure("<checker>", command, result.stdout, result.returncode,
                                  time.monotonic() - started, timed_out=False)
    except OSError as error:
        print(f"SCRIPT-CONTROLS: checker failure capture refused: {error}", file=sys.stderr)
    else:
        print(f"SCRIPT-CONTROLS: first checker failure retained at {retained}", file=sys.stderr)
    return 1


def check(*, fresh: bool = False) -> int:
    staged = [p for p in git("diff", "--cached", "--name-only", "--no-renames").split() if p]
    modules = asked(index_modules(), staged, script_names())
    if not modules:
        print("SCRIPT-CONTROLS: OK — this commit stages no script a Python control exercises")
        return 0
    failed = []
    for module in modules:
        started = time.monotonic()
        ok, output = run_module(module, fresh=fresh, staged=True)
        reused = "reused exact-input receipt" in output
        print(f"SCRIPT-CONTROLS: {module}: {'reused' if reused else 'ran'} "
              f"in {time.monotonic() - started:.2f}s")
        if not ok:
            failed.append(module)
            tail = "\n".join(output.strip().splitlines()[-25:])
            print(f"SCRIPT-CONTROLS: {TESTS}/{module} FAILED, asked by the staged scripts:\n"
                  f"{tail}", file=sys.stderr)
    if failed:
        print("  A staged script broke a control that exercises it. Fix the script or the "
              "control in this commit.", file=sys.stderr)
        return 1
    print(f"SCRIPT-CONTROLS: OK — {len(modules)} module(s) asked by the staged scripts pass: "
          + ", ".join(modules))
    return 0


def self_test() -> int:
    failures = []
    names = {"check_x.sh", "run_y.py", "helper.py", "native_probe.c",
             "check_x.project.sh", "run_y.tool.py", "native.probe.c",
             "check_generated_artifacts.py"}
    modules = {
        "test_x.py": 'CHECKER = ROOT / "scripts/check_x.sh"\n',
        "test_y.py": "import json\nimport run_y as runner\n",
        "test_z.py": 'for name in ("helper.py",):\n    pass\n',
        "test_none.py": "import os\nimport json\n",
        "test_native.py": 'Subjects: native_probe.c.\n',
        "test_dotted.py": 'Paths: scripts/check_x.project.sh, run_y.tool.py, native.probe.c.\n',
        "test_hook.py": 'Path: .githooks/check_generated_artifacts.py\n',
        "test_recipe.py": 'import helper\n',
    }

    def expect(case: str, staged: list[str], want: list[str]) -> None:
        got = asked(modules, staged, names)
        if got != want:
            failures.append(f"{case}: asked {got}, expected {want}")

    expect("a module naming a staged script as a path", ["scripts/check_x.sh"], ["test_x.py"])
    expect("a staged hook helper asks its control", [".githooks/check_generated_artifacts.py"],
           ["test_hook.py"])
    expect("a module importing a staged script", ["scripts/run_y.py"], ["test_y.py"])
    expect("a module naming a staged script by its bare file name", ["scripts/helper.py"],
           ["test_recipe.py", "test_z.py"])
    expect("an authored Python recipe outside scripts asks its controls", ["docs/history/helper.py"],
           ["test_recipe.py", "test_z.py"])
    expect("a staged native C input asks its control", ["scripts/tests/native_probe.c"],
           ["test_native.py"])
    for path in ("check_x.project.sh", "run_y.tool.py", "native.probe.c"):
        expect(f"a complete dotted basename {path} asks its control", [f"scripts/{path}"],
               ["test_dotted.py"])
    expect("a dotted basename does not ask a script matching only its suffix",
           ["scripts/project.sh"], [])
    expect("a staged module asks itself", [f"{TESTS}/test_none.py"], ["test_none.py"])
    expect("a docs-only commit asks nothing", ["docs/book/src/cli.md"], [])
    expect("an unrelated script asks nothing", ["scripts/other.sh"], [])
    expect("a shell script outside the existing roots asks nothing", ["crates/x/check_x.sh"], [])
    if subjects("import json\nimport os\n", names):
        failures.append("a standard-library import is not a subject")
    if failures:
        for failure in failures:
            print(f"SELF-TEST FAILED: {failure}", file=sys.stderr)
        return 1
    print("self-test: script/hook selection, imports, native and dotted names pass")
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--map", action="store_true", help="print every module's subjects")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--gate", action="store_true", help="run once and retain first checker failure")
    parser.add_argument("--fresh", action="store_true", help="do not reuse successful receipts")
    parser.add_argument("--run", metavar="MODULE", help="run one control now and retain eligible evidence")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if args.gate:
        return run_gate(fresh=args.fresh)
    if args.run:
        if (not re.fullmatch(r"test_[A-Za-z0-9_]+\.py", args.run)
                or not (ROOT / TESTS / args.run).is_file()):
            parser.error("--run requires an existing test_*.py module under scripts/tests")
        ok, output = run_module(args.run, fresh=True)
        print(output, end="")
        return 0 if ok else 1
    if args.map:
        names = script_names()
        for module, source in sorted(index_modules().items()):
            print(f"{module}: {', '.join(sorted(subjects(source, names) & names)) or '(none)'}")
        return 0
    return check(fresh=args.fresh)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
