#!/usr/bin/env python3
"""Run `cargo mutants` against LIVE PostgreSQL suites in one disposable cluster.

`cargo mutants` builds and tests each mutant itself, so a suite that needs a
database has to find one in its environment. This starts the cluster the way
`scripts/run_pg_tests.py` does, runs `cargo mutants` as that cluster's one
command, and removes the cluster when the run reaches a verdict. Run it in a
mutation worktree, never in place in the main tree: `--in-place` rewrites the
source while it runs.

Usage (from the repository root, through the project's environment):

    python3 -B scripts/project_env.py python3 -B scripts/run_mutants_live.py \\
        [--package NAME] [--copy] <out-dir> <diff-file> \\
        [cargo-mutants args ...] [-- <cargo test args ...>]
    python3 -B scripts/run_mutants_live.py --self-test

`--package` defaults to `reasonbraid-server`, which owns the live suites.
Everything before a `--` goes to `cargo mutants`; everything after it, to the
tests. `--copy` mutates a copy of the source under an on-volume scratch
directory instead of the tree in place.

Example (`PHASE-8.6.4.4`):

    python3 -B scripts/project_env.py python3 -B scripts/run_mutants_live.py \\
        target/p8_6_4_4/mutants target/p8_6_4_4/diff.patch \\
        --cargo-arg=--lib --cargo-arg=--test=node_channel

Exit status is `cargo mutants`': 0 every viable mutant caught, 2 one missed, 3 a
timeout, 4 the unmutated baseline failed. The cluster is removed on 0 and 2,
when the run reached a verdict, and retained otherwise as the evidence.
"""

from __future__ import annotations

import os
import signal
import sys

DEFAULT_PACKAGE = "reasonbraid-server"
# `cargo mutants`' exit statuses that mean the run reached a verdict, so the
# cluster holds nothing a diagnosis needs.
VERDICT_EXITS = (0, 2)


class UsageError(ValueError):
    """The arguments do not name a run."""


def parse(argv: list[str]) -> dict:
    """Split `argv` into this script's options, `cargo mutants`' arguments and
    the tests' arguments. With no `--`, every argument after the two paths is
    `cargo mutants`'.
    """
    if "--" in argv:
        split = argv.index("--")
        own, test_args = argv[:split], argv[split + 1:]
    else:
        own, test_args = list(argv), []
    package, copy, rest = DEFAULT_PACKAGE, False, []
    index = 0
    while index < len(own):
        argument = own[index]
        if argument == "--package":
            if index + 1 >= len(own):
                raise UsageError("--package needs a crate name")
            package = own[index + 1]
            index += 2
            continue
        if argument == "--copy":
            copy = True
        else:
            rest.append(argument)
        index += 1
    if len(rest) < 2:
        raise UsageError("expected <out-dir> <diff-file>")
    out, diff, mutant_args = rest[0], rest[1], rest[2:]
    return {
        "package": package, "copy": copy, "out": out, "diff": diff,
        "mutant_args": mutant_args, "test_args": test_args,
    }


def mutants_command(run: dict) -> list[str]:
    """The `cargo mutants` invocation for a parsed run."""
    placement = ["--gitignore", "true"] if run["copy"] else ["--in-place"]
    return (["cargo", "mutants"] + placement
            + ["--no-shuffle", "-o", run["out"], "-p", run["package"], "--in-diff", run["diff"]]
            + run["mutant_args"] + ["--"] + run["test_args"])


def self_test() -> int:
    cases = [
        ("arguments split at --",
         ["out", "d.patch", "--cargo-arg=--lib", "--", "--test-threads=1"],
         ["cargo", "mutants", "--in-place", "--no-shuffle", "-o", "out", "-p", DEFAULT_PACKAGE,
          "--in-diff", "d.patch", "--cargo-arg=--lib", "--", "--test-threads=1"]),
        # The defect the untracked copy carried: with no `--`, its arguments
        # for `cargo mutants` were handed to the tests instead.
        ("no -- keeps every argument for cargo mutants",
         ["out", "d.patch", "--cargo-arg=--lib", "--cargo-arg=--test=node_channel"],
         ["cargo", "mutants", "--in-place", "--no-shuffle", "-o", "out", "-p", DEFAULT_PACKAGE,
          "--in-diff", "d.patch", "--cargo-arg=--lib", "--cargo-arg=--test=node_channel", "--"]),
        ("a trailing -- passes nothing to the tests",
         ["out", "d.patch", "--cargo-arg=--lib", "--"],
         ["cargo", "mutants", "--in-place", "--no-shuffle", "-o", "out", "-p", DEFAULT_PACKAGE,
          "--in-diff", "d.patch", "--cargo-arg=--lib", "--"]),
        ("the package is an argument",
         ["--package", "reasonbraid-cli", "out", "d.patch"],
         ["cargo", "mutants", "--in-place", "--no-shuffle", "-o", "out", "-p", "reasonbraid-cli",
          "--in-diff", "d.patch", "--"]),
        ("--copy mutates a copy, not the tree",
         ["out", "d.patch", "--copy"],
         ["cargo", "mutants", "--gitignore", "true", "--no-shuffle", "-o", "out", "-p",
          DEFAULT_PACKAGE, "--in-diff", "d.patch", "--"]),
    ]
    refusals = [
        ("no paths", []),
        ("one path", ["out"]),
        ("--package without a name", ["out", "d.patch", "--package"]),
        ("the paths after -- are not ours", ["--", "out", "d.patch"]),
    ]
    failed = 0
    for label, argv, expected in cases:
        try:
            got = mutants_command(parse(argv))
        except UsageError as error:
            got = f"refused: {error}"
        if got != expected:
            failed += 1
            print(f"self-test FAILED: {label}: {got}", file=sys.stderr)
    for label, argv in refusals:
        try:
            parse(argv)
        except UsageError:
            continue
        failed += 1
        print(f"self-test FAILED: {label}: accepted", file=sys.stderr)
    if failed:
        return 1
    print(f"self-test: {len(cases) + len(refusals)} cases pass "
          f"({len(cases)} commands built, {len(refusals)} refused)")
    return 0


def interrupted(signum, _frame):
    raise KeyboardInterrupt(f"signal {signum}")


def main(argv: list[str]) -> int:
    if argv[:1] == ["--self-test"]:
        return self_test()
    try:
        run = parse(argv)
    except UsageError as error:
        print(f"run_mutants_live: {error}\n{__doc__}", file=sys.stderr)
        return 1
    # Imported here so the self-test needs neither PostgreSQL nor the toolchain.
    import run_pg_tests
    from project_env import ROOT, project_environment, toolchain_directory

    os.umask(0o077)
    ambient = dict(os.environ)
    env = project_environment(ROOT, ambient, toolchain_directory(ROOT, ambient))
    cluster = run_pg_tests.Cluster(ROOT, run_pg_tests.pg_tools(ambient), env, 0)
    if run["copy"]:
        scratch = ROOT / "target" / "mutants-work"
        scratch.mkdir(parents=True, exist_ok=True)
        cluster.env["TMPDIR"] = str(scratch)
    code = 1
    for sig in run_pg_tests.TERMINAL_SIGNALS:
        signal.signal(sig, interrupted)
    try:
        cluster.start()
        command = mutants_command(run)
        print("mutants-live: " + " ".join(command), flush=True)
        code = cluster.run_test_command(command)
    finally:
        cluster.finish(code in VERDICT_EXITS)
    print(f"mutants-live: exit {code}")
    return code


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
