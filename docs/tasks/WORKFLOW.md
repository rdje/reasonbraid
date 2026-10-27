# WORKFLOW: Reduce delivery overhead while preserving quality

## Metadata

- Tree ID: `WORKFLOW`
- Status: `active`
- Roadmap lane: engineering delivery and continuous documentation
- Created: `2026-10-27`
- Owner: repo-local workflow

## Goal

Implement the director's 2026-10-27 approval: capture facts once, keep the book
truthful, and select proportionate checks without losing evidence or continuity.
The existing PEER-COLLAB implementation is committed at `f0d844f3`; return to its
frontier after this work. No product qualification or roadmap exit changes here.

## Task Tree

- ID: `WORKFLOW.1`
  Status: `done`
  Goal: Make the owning task leaf the single durable change record; derive the
    book's recent changes from it, route current qualification to its existing
    authority, and remove mandatory duplicate logs.
  Acceptance: Recorded behavior, actual checks, limits, next action and any prose
    owner survive a fresh session; generated views detect drift; false existing
    behavior claims are corrected immediately. Legacy evidence remains intact.
  Verification: See the single attached change record below.
  Commit: `REASONBRAID-FLOW-0001` (derive hash from Git subject).

- ID: `WORKFLOW.2`
  Status: `pending`
  Goal: Implement a fast pre-commit schedule, affected checker self-tests and
    safe same-input Python-control reuse with timings; keep full checkpoint gates.
  Acceptance: Staged safety and affected runtime controls remain enforced;
    undeclared inputs fail conservatively; stale/failed receipts cannot pass;
    full mode still runs all checks and history scans before push.
  Verification: pending
  Commit: pending

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `WORKFLOW.2` | `pending` | Align enforcement with the approved lighter process |

## Change record — WORKFLOW.1

- Change record: 2026-10-27 | REASONBRAID-FLOW-0001 | One durable change record and a generated book view
- Behavior: Each coherent slice records behavior, actual checks and limits once
  in its owning leaf. The normal book-page generator derives recent changes
  directly from those records, including every pending prose owner. Routine
  slices stop repeating evidence in three live logs and a new decision file.
  Existing book claims stay accurate immediately; at most five slices may await
  extended prose, which must finish before qualification or push.
- Limits: Legacy evidence remains intact. This slice changes documentation
  capture and projection; fast gate scheduling and check reuse belong to
  WORKFLOW.2. No product capability or qualification changes, and no measured
  throughput improvement claimed.
- Documentation: current
- [x] **ROOT CAUSE** — `cat COMMIT.md` required repeated slice entries across
  CHANGELOG/DEV_NOTES/LIVE_STATUS; `cat scripts/check_doctrines.sh` showed every
  registered check invoked unconditionally. These are process requirements,
  with gate scheduling owned by WORKFLOW.2, not a product defect diagnosis.
- [x] **ADDRESSED** — `python3 -B -m unittest discover -s scripts/tests -p
  test_change_views.py -v`: rc=0, six tests pass. Both task-leaf forms and attached
  evidence render once; malformed/missing/duplicate records refuse; pending
  prose requires a live owner and remains visible outside the recent window.
- [x] **NO REGRESSION** — the same six-test run exercises actual local write,
  drift refusal, bounded prose debt and `--complete` rejection of open prose.
  Native receipt/output: `target/workflow_2026-10-27/change-views-1/` (rc=0).
  `scripts/build_book_pages.py --check`: rc=0, derived pages, openings and anchors
  pass. `make book`: rc=0, HTML written. `git diff --check`: rc=0.
  First normal commit hook refused only LEDGER-RUNWAY: 660 bytes remaining
  against an 872-byte next-entry requirement. Removed this slice's unnecessary
  duplicate changelog entry under the newly approved policy; original history
  remains intact. All other first-hook checks passed, including script controls.
- [x] **LOCKSTEP** — COMMIT/bootstrap/memory/toolbox/acceptance and task guide
  now describe the single record; affected book prose and derived views match.
  The LIVE_STATUS.md qualification table remains unchanged.

## Decisions

- The change record lives in the owning leaf, which already carries acceptance
  evidence. Do not introduce a second per-slice record or migrate old history.
- Existing user-visible claims must be truthful in the same commit; extended
  explanation/examples may have an explicit pending documentation owner.
- Focused runtime checks remain necessary for IPC, authorization, budget,
  persistence and cleanup changes. Formatting alone proves no behavior.
- Full local CI before push, remote receipt consumption, normal hooks, defect
  ownership, repository-local storage and commit-per-coherent-leaf remain binding.
- Measure actual gate costs; no speedup has been established yet.

## Blockers

- None.

## Verification Log

Recorded once in each leaf's change record and acceptance bullets.

## Commit Log

- `WORKFLOW.1`: `REASONBRAID-FLOW-0001` (derive hash from Git subject).
- `WORKFLOW.2`: pending
