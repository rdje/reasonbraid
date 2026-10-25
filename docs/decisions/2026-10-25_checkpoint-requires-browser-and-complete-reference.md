---
answers:
  - Does the current local checkpoint require the same browser and reference as CI?
  - When did the checkpoint's two wiring gaps originate?
  - What does the checkpoint currency baseline execute?
  - What must change before the next full local CI and push?
---
# The checkpoint requires the browser and complete reference

- Owner: `PEER-COLLAB.4.3.2.2.2.3.38`.
- Baseline: `.38.1`, REASONBRAID-DOC-0312.
- Named original: `b7709ada7db55dbe2cfc2b7aa017c1772c056716`.
- Custody: `target/checkpoint_currency_2026-10-25/`.
- State: two unmet command-wiring requirements qualified; repair remains `.38.2`.

The actual public checkpoint list ends with `08-book: make book`. That alias
renders standalone narrative and API build instructions. Current CI instead
runs cargo xtask docs and retains the complete book/API artifact. The actual
Make dry-run for docs maps to that same combined task. The two commands have
deliberately different contracts; replacing the local requirement with a plain
book build does not exercise the current documentation gate.

The public `04-pg-demo` step directly invokes bash scripts/run_pg_tests.sh
with --demo. The current CI PG body wraps that command in ci_browser.py with
the required pinned browser and a 5,400-second runtime budget. The console's
browser contract explicitly reports unqualified early returns without
R3_BROWSER_BIN. The baseline's ambient override is absent. This qualifies a
missing required launcher, not a count of skipped tests in a historical run.

Focused history separates the origins. The checkpoint driver has one introducing
commit, 7d5a3bb5c75d92b469a58cbe0b6435db1b05ee8b on October 2, 2026, and its
current bytes are identical to that version. The required browser invocation
already appears in that revision's CI workflow. The complete-reference CI change
arrives in 03e12dfd40754a172caad7b47603577ef59db7db on October 24; its parent
does not contain cargo xtask docs. Full focused histories and both workflow
versions are retained. No whole-repository history audit is claimed.

The tracked baseline.py freezes twelve relevant source/config/contract files,
checks them against the named original and saves exact copies. It executes only
the public --list, parsed actual workflow through the installed read-only Ruby
YAML reader, and two Make dry-runs. All four inspection commands consume exit 0.
Neither a checkpoint step nor a compiler, PG collection or browser executes.
Checkpoint/PG child-directory identities stay unchanged.

Of nine named wiring requirements, seven existing checks pass: workspace-bin
preparation, explicit demo, database-variable removal for workspace checks,
ordinary Python discovery, doctrines, dependency checking and history scanning.
The complete reference and required PG browser assertions fail as intended.
They are two unmet wiring requirements, not two failed native application tests.

A counterfactual plan using the required browser wrapper and make docs satisfies
all nine checks; it is not an implementation result. Three copied plan faults
individually drop reference, launcher or demo requirements and are detected.
Duplicate, missing and malformed public-list copies also refuse. The code and
original output stay unchanged. This supplies re-derivation, falsification and
tracked source/command/history custody for the bounded baseline.

Repair .38.2 must preserve the eight public step identifiers, clean-revision
binding, stop-first-failure behavior, logs/actual child statuses and explicit
dirty/resumed qualifications. It must require the PG browser launcher and
complete-reference build, update the command documentation and add ordinary
controls that exercise the actual configured commands. The fast standalone
book and pre-Cargo environment entry points remain separate supported workflows;
no cargo xtask check migration is requested by this repair.

Only after the committed repair does .38.3 consume full current local CI on a
clean revision. The due push and consumed remote jobs/artifacts belong to .38.4;
local results are not Linux/upload evidence. Profile20.7 follows. All fourteen
macro statuses remain unchanged; there is no new runtime, provider or release
qualification in this baseline.

The source work begins from a clean completed cleanup commit with all owned
jobs finished. A separately launched DiskWatch app holds only a read-only root
directory handle in the native observation. The conservative handoff checker
still refuses that external watch. No session handoff or green verdict is
claimed, no app is signaled, and no other repository is modified. P2 .39 owns
qualification of that ownership/continuity question; it does not block this
lightweight source inspection in the same task-tree.

Producer and replay limits:
docs/tasks/artifacts/peer-collab/checkpoint_2026_10_25/README.md.
