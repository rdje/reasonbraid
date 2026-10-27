# Recent changes and documentation

## In short

Recent implementation changes, their actual checks and their remaining
limits appear here directly from the work records. Extended explanation
may follow in a named documentation task; existing behavior descriptions
must already be accurate. Product qualification is reported separately in
[Roadmap and progress](roadmap.md) and the
[qualification review](qualification-review.md).

<!-- derived by scripts/build_change_views.py; edit the owning task leaf -->

The most recent twenty records and every pending documentation record are
shown. Earlier records remain in their named task trees and Git history.

## 2026-10-27 — One durable change record and a generated book view

`REASONBRAID-FLOW-0001` · `WORKFLOW.1` · source: `docs/tasks/WORKFLOW.md`

Each coherent slice records behavior, actual checks and limits once in its owning leaf. The normal book-page generator derives recent changes directly from those records, including every pending prose owner. Routine slices stop repeating evidence in three live logs and a new decision file. Existing book claims stay accurate immediately; at most five slices may await extended prose, which must finish before qualification or push.

**Limits:** Legacy evidence remains intact. This slice changes documentation capture and projection; fast gate scheduling and check reuse belong to WORKFLOW.2. No product capability or qualification changes, and no measured throughput improvement claimed.

**Documentation:** current

- [x] **ROOT CAUSE** — `cat COMMIT.md` required repeated slice entries across CHANGELOG/DEV_NOTES/LIVE_STATUS; `cat scripts/check_doctrines.sh` showed every registered check invoked unconditionally. These are process requirements, with gate scheduling owned by WORKFLOW.2, not a product defect diagnosis.
- [x] **ADDRESSED** — `python3 -B -m unittest discover -s scripts/tests -p test_change_views.py -v`: rc=0, six tests pass. Both task-leaf forms and attached evidence render once; malformed/missing/duplicate records refuse; pending prose requires a live owner and remains visible outside the recent window.
- [x] **NO REGRESSION** — the same six-test run exercises actual local write, drift refusal, bounded prose debt and `--complete` rejection of open prose. Native receipt/output: `target/workflow_2026-10-27/change-views-1/` (rc=0). `scripts/build_book_pages.py --check`: rc=0, derived pages, openings and anchors pass. `make book`: rc=0, HTML written. `git diff --check`: rc=0. First normal commit hook refused only LEDGER-RUNWAY: 660 bytes remaining against an 872-byte next-entry requirement. Removed this slice's unnecessary duplicate changelog entry under the newly approved policy; original history remains intact. All other first-hook checks passed, including script controls.
- [x] **LOCKSTEP** — COMMIT/bootstrap/memory/toolbox/acceptance and task guide now describe the single record; affected book prose and derived views match. The LIVE_STATUS.md qualification table remains unchanged.
