---
answers:
  - Does the plan and status detector reject a current PEER-COLLAB frontier reference?
---
# Plan/status detection misses the current tree

- **Type:** reproduced public-CLI defect and qualified workflow repair
- **Date:** 2026-10-23
- **Observed at:** c898f6e8 during DOC-0290's documentation check
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.32, P1 immediately after .30

The actual breaches() function in scripts/check_plan_states_targets.py reports
`Current work resumes at SIGNOFF-REPAIR.11.44`, but returns an empty list for
`Current work resumes at PEER-COLLAB.4.3.2.2.2.3.30`. Both refer to real trees
and moving work. A version0.4.1 control remains admitted. The complete inputs,
results and method are retained in
target/status_framing_doc0290/plan_root_coverage_probe.json.

The LEAF expression enumerates SIGNOFF-REPAIR, PARTICIPATION and PHASE prefixes.
Its no-frontier-copy purpose applies to current peer work too, so the literal
root list omits an active family. This qualifies the pure detector gap; no new
public staged-CLI verdict or exhaustive census of missed roots is claimed yet.
The owning repair must reproduce the public CLI using isolated staged inputs,
derive membership from a canonical root source, and retain the current version,
section and path controls.

The earlier .11.44 ruling deliberately retained stable historical references
such as the original RB-SEED census. That is a separate distinction from a
moving frontier, and must be recovered and adjudicated before changing policy
or matching. This finding does not authorize erasing valid historical citations,
weakening the gate, or unfreezing the roadmap. No product behavior changes in
this discovery checkpoint. .32 precedes overview .31 and replay confirmation.

A source-level replay of the measured distinction is:

```python
from scripts.check_plan_states_targets import breaches
assert breaches("ROADMAP.md", "Current work resumes at SIGNOFF-REPAIR.11.44")
assert not breaches("ROADMAP.md", "Current work resumes at PEER-COLLAB.4.3.2.2.2.3.30")
assert not breaches("ROADMAP.md", "Roadmap v0.4.1 is the execution baseline.")
```

Run from the repository with Python -B on the observed source. Later repairs
must make the peer example refuse; the code above documents the old defect,
not a permanent expectation for the fixed detector.

## R0755 — staged registry membership, without a history exemption

At clean48633dc3, the exact original7592-byte source (SHA256
`a10659956cdb71725de94c711fe315983b5ac56befb1afc70f45a5f0c7c3032a`)
was preserved. The public CLI with a separate repository-local Git index
returned0 for the peer frontier,1 for the equivalent older-tree frontier and0
for the version control. Complete commands, inputs and outputs are in
target/plan_status_r0755/public_original.json; the real index remained exact.

An independent registry census found18 registered roots. Six were absent from
the original root branches: BOOK, BOOTSTRAP, PEER-COLLAB, PROGRAM, RB-SEED and
SHOWCASE. Across the two frozen plans and current-status section, the only
full registered leaf citation was the original RB-SEED.2 census in the first
status row. This is a scoped census, not a whole-repository absence claim.

The prior SIGNOFF-REPAIR.11.44 census explicitly retained that first row as a
standing true fact; it did not create a historical-root exemption. Preserve
the fact and its retrievable source through docs/tasks/RB-SEED.md, whose .2
owns the original census, while retaining leaf-level citations in dated
records. This keeps the no-leaf rule syntactic: classifying a sentence as
historical would admit a moving frontier written with the same words. All14
qualification values, the G6/G7/G8 rows and prior dated entries stay exact.

The detector now reads registered prefixes from the staged Active Task Trees
section using check_tree_closure.index_rows, the canonical registry row reader.
No new prefix is hardcoded. It refuses an absent/empty registry, duplicate
registrations or a tree/file mismatch; versions, section numbers, root-only
names, tree-file paths and dated leaf history remain legal. Relative-leaf
matching and the status section's line offsets/boundary are retained.
The book documents that contract and removes its remaining pre-closure tense.

Focused public-CLI controls use alternate indexes in the existing project,
never another Git repository, with fixture cleanup and a real-index byte
invariant. They cover every registered root on all three surfaces, old refused
and admitted examples, a synthetic new root present only in the staged
registry, unusable registries, history scope, heading refusal and staged
document precedence. Their exact original-source counterfactual is retained
alongside the successful repaired run. The leaf carries consumed results and
book checks; target/plan_status_r0755/ keeps full raw custody. No Rust or
production behavior changes, phase promotion or roadmap unfreeze follows.
