---
answers:
  - Does the plan and status detector reject a current PEER-COLLAB frontier reference?
---
# Plan/status detection misses the current tree

- **Type:** reproduced pure-detector defect; public CLI repair pending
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
