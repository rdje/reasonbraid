# Actual verification runner bytecode counterexample

Owned discovery: `PEER-COLLAB.4.4.6.2.3.3.2.2.3.2.1` (R1320).
P1 repair: `PEER-COLLAB.4.4.14.1`, before further Python qualification or push.

Run from the repository before the repair:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/verification_bytecode_2026_11_10/probe.py
```

The procedure creates a fresh private fixture beneath
`target/verification-bytecode_2026-11-10`, compiles a passing synthetic unittest
into timestamp-valid bytecode, then replaces it with an equally sized failing
test and restores its original mtime. It invokes the **actual**
`scripts/project_env.py` and `scripts/run_python_tests.py` twice. No production
test, helper, hook, receipt or source is poisoned. Both child processes are
consumed; old/new source, bytecode, complete stdout/stderr, statuses, source
hashes and the installed Python version remain with the capture.

The seed now names its adjacent `__pycache__` file explicitly and records that
relative bytecode path. This matters after isolation: `py_compile`'s default
output follows the compiling parent's cache prefix. R1321's after-captures
`capture-m_wtntw8` and `capture-efw0w380` therefore did not establish an adjacent
stale-cache test after the parent gained a prefix. They remain retained with
that limit. R1320's before-captures preceded the parent-prefix change. The
corrected current capture `capture-6ot_53mw` seeds the adjacent cache explicitly;
both canonical and explicit-prefix cases still detect the current failure.

Before repair, canonical `-B` reports one test/OK/status0 for the cached passing
test, despite current `assertEqual(1, 2)` source. Adding an exclusive empty
`-X pycache_prefix` makes the same runner execute the current test and emit its
immediate failure plus FAILED/status1. The producer expects those two statuses
and itself exits0; the second failure is the positive detection control.
It does not establish a wrong historical receipt or runtime cause.

After canonical lookup repair, run the current detection expectation:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/verification_bytecode_2026_11_10/probe.py --expect-repaired
```

Both actual children must now report the current failure/status1, with immediate
diagnostics; the producer records `expected_repaired` and exits0. Its default
retains the original before-repair expectation and must refuse the repaired
canonical outcome. The native regression bank separately checks a valid passing
test and the actual commit hook's stale-helper case.

The first native capture is
`target/verification-bytecode_2026-11-10/capture-h9gztq4f`. Subsequent captures
also record actual runner/environment source hashes and Python version. This is
a retained before/after producer. Original captures and expectations stay
explicit rather than silently relabeling an old result as current qualification.
