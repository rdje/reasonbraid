#!/usr/bin/env python3
"""SCRIPT-CONTROLS — a commit that changes a script runs the Python controls that exercise it (`SIGNOFF-REPAIR.11.84.1`).

The Python controls under `scripts/tests/` ran before a push and on no commit, so
`REPAIR-0605` broke `scripts/check_task_acceptance.sh` for its own test suite and
sixty commits went by before a checkpoint ran the suite (`SIGNOFF-REPAIR.11.84`).
That commit staged the checker, and `test_task_acceptance.py` names it.

- **Which modules a commit asks** is derived from the modules, never kept by
  hand: a module's subjects are the `name.sh` and `name.py` tokens in its source,
  and the scripts it imports (`import run_pg_tests` where `scripts/run_pg_tests.py`
  exists). A commit asks every module one of whose subjects it stages under
  `scripts/`, and every module it stages itself.
- **The modules are read from the index**, as the commit carries them; they RUN
  from the working tree, like every other check the hook runs.
- **A commit that stages no script asks nothing** and costs nothing.

Usage:
    python3 -B scripts/check_script_controls.py              # the staged commit
    python3 -B scripts/check_script_controls.py --map        # every module's subjects
    python3 -B scripts/check_script_controls.py --self-test

Exit status: 0 when every asked module passes (or none is asked); 1 when one fails.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TESTS = "scripts/tests"
FILE_TOKEN = re.compile(r"\b([A-Za-z0-9_-]+\.(?:sh|py))\b")
IMPORT = re.compile(r"^\s*(?:import|from)\s+([A-Za-z_][A-Za-z0-9_]*)", re.MULTILINE)
TIMEOUT_S = 600


def subjects(source: str, script_names: set[str]) -> set[str]:
    """The script file names a module exercises: named as files, or imported."""
    named = set(FILE_TOKEN.findall(source))
    imported = {f"{name}.py" for name in IMPORT.findall(source) if f"{name}.py" in script_names}
    return named | imported


def asked(modules: dict[str, str], staged: list[str], script_names: set[str]) -> list[str]:
    """The modules (`test_*.py` file names) a commit staging `staged` must run."""
    staged_scripts = {Path(path).name for path in staged if path.startswith("scripts/")}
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
    return {Path(p).name for p in git("ls-files", "scripts").split()
            if p.endswith((".py", ".sh"))}


def run_module(module: str) -> tuple[bool, str]:
    command = ["python3", "-B", "scripts/project_env.py", "python3", "-B", "-m", "unittest",
               "discover", "-s", TESTS, "-p", module]
    try:
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True,
                                timeout=TIMEOUT_S)
    except subprocess.TimeoutExpired:
        return False, f"timed out after {TIMEOUT_S} s"
    return result.returncode == 0, (result.stdout + result.stderr)


def check() -> int:
    staged = [p for p in git("diff", "--cached", "--name-only", "--no-renames").split() if p]
    modules = asked(index_modules(), staged, script_names())
    if not modules:
        print("SCRIPT-CONTROLS: OK — this commit stages no script a Python control exercises")
        return 0
    failed = []
    for module in modules:
        ok, output = run_module(module)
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
    names = {"check_x.sh", "run_y.py", "helper.py"}
    modules = {
        "test_x.py": 'CHECKER = ROOT / "scripts/check_x.sh"\n',
        "test_y.py": "import json\nimport run_y as runner\n",
        "test_z.py": 'for name in ("helper.py",):\n    pass\n',
        "test_none.py": "import os\nimport json\n",
    }

    def expect(case: str, staged: list[str], want: list[str]) -> None:
        got = asked(modules, staged, names)
        if got != want:
            failures.append(f"{case}: asked {got}, expected {want}")

    expect("a module naming a staged script as a path", ["scripts/check_x.sh"], ["test_x.py"])
    expect("a module importing a staged script", ["scripts/run_y.py"], ["test_y.py"])
    expect("a module naming a staged script by its bare file name", ["scripts/helper.py"],
           ["test_z.py"])
    expect("a staged module asks itself", [f"{TESTS}/test_none.py"], ["test_none.py"])
    expect("a docs-only commit asks nothing", ["docs/book/src/cli.md"], [])
    expect("an unrelated script asks nothing", ["scripts/other.sh"], [])
    expect("a script of the same name outside scripts/ asks nothing", ["crates/x/check_x.sh"], [])
    if subjects("import json\nimport os\n", names):
        failures.append("a standard-library import is not a subject")
    if failures:
        for failure in failures:
            print(f"SELF-TEST FAILED: {failure}", file=sys.stderr)
        return 1
    print("self-test: 8 cases pass (a path, an import, a bare file name, the module itself, "
          "docs only, an unrelated script, a same-named file elsewhere, a stdlib import)")
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--map", action="store_true", help="print every module's subjects")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if args.map:
        names = script_names()
        for module, source in sorted(index_modules().items()):
            print(f"{module}: {', '.join(sorted(subjects(source, names) & names)) or '(none)'}")
        return 0
    return check()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
