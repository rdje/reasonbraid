# WORKFLOW: Reduce delivery overhead while preserving quality

## Metadata

- Tree ID: `WORKFLOW`
- Status: `done`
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
  Status: `done`
  Goal: Implement a fast pre-commit schedule, affected checker self-tests and
    safe same-input Python-control reuse with timings; keep full checkpoint gates.
    Own and repair the inherited SQLite-trigger statement-boundary failure
    exposed by the first normal hook, before completing this same slice.
  Acceptance: Staged safety and affected runtime controls remain enforced;
    undeclared inputs fail conservatively; stale/failed receipts cannot pass;
    full mode still runs all checks and history scans before push.
  Verification: See the single attached change record below.
  Commit: `REASONBRAID-FLOW-0002` (derive hash from Git subject).

- ID: `WORKFLOW.3`
  Status: `done`
  Owner: REASONBRAID-FLOW-0003 after clean `0ecad38f`.
  Goal: Set normal source publication to batches of about 500 commits,
    as requested on December 2. Keep pre-push qualification and
    post-push verification in the normal workflow.
  Acceptance: Current policy and the book agree on 500 commits.
    Verify the published baseline and local count, and route the actual
    push through the separately owned history and full CI work.
  Verification: See the single attached change record below.
  Commit: `REASONBRAID-FLOW-0003` (derive hash from Git subject).

- ID: `WORKFLOW.4`
  Status: `done` — FLOW0004 GitHub About description verified
  Owner: REASONBRAID-FLOW-0004 after clean `990195bc`.
  Goal: fill the Description field on the public `rdje/reasonbraid`
    repository with a short, accurate statement of the product and its
    deterministic Rust governance. Use the README and roadmap as the claims
    baseline and put the same project description in the mdBook.
  Acceptance: verify the exact saved About description and preserve the
    repository's visibility, website, topics and default branch. Record the
    remote read-back and return to the PEER-COLLAB frontier after commit.
  Commit: `REASONBRAID-FLOW-0004` (derive hash from Git subject).

## Current Frontier

Complete. The current engineering resume pointer returns to PEER-COLLAB.
Publication history work stays with GENERATED-ARTIFACTS.

## Change record — WORKFLOW.4

- Change record: 2026-12-03 | REASONBRAID-FLOW-0004 | Set the GitHub About description
- Behavior: the public ReasonBraid repository introduces durable deliberation and governance for humans and AI agents, with identity, authorization, budgets and publication rules enforced by Rust.
- Limits: scoped to the GitHub repository's About Description field and matching mdBook wording.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The director requests the GitHub About description. `gh repo view rdje/reasonbraid` confirms the local origin's public repository, an empty description and administrative permission. The README and roadmap support the selected claims.
- [x] **ADDRESSED / FOCUSED CHECK** — `gh repo edit rdje/reasonbraid --description` with the mdBook's project summary exits 0. A fresh `gh repo view rdje/reasonbraid --json description` read returns the exact 155-character text.
- [x] **NO REGRESSION** — Compare the before and after GitHub reads for repository identity, URL, visibility, default branch, website and topics. Each checked field matches its baseline.
- [x] **LOCKSTEP** — Insert the verified GitHub description at the top of the mdBook's About chapter. Keep the resume pointer on the outstanding idle Codex pairing.
- Commit: REASONBRAID-FLOW-0004 (leaf WORKFLOW.4).

## Change record — WORKFLOW.3

- Change record: 2026-12-02 | REASONBRAID-FLOW-0003 | Set the normal push cadence to 500 commits
- Behavior: Normal source publication now uses batches of about 500 commits. The director authorizes a push when the project can pass its publication checks.
- Limits: This change sets policy. Source publication still requires history review, a clean full local checkpoint and subsequent remote CI verification.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The director requests 500 in place of about 300. `git ls-remote --exit-code origin refs/heads/main` confirms remote `521c9c30`. After the completed read-receipt slice, `git rev-list --left-right --count origin/main...HEAD` reports zero behind and 506 ahead.
- [x] **ADDRESSED** — Update the normal cadence and the return to it after a remote repair. The current book and CI runbook show 500. Label the earlier CI cadence as historical.
- [x] **NO REGRESSION** — Targeted text checks confirm the live cadence and the unchanged complete local, normal hook and remote-result checks. The frontier and staged diff checks pass. No branch or remote change is part of this policy slice.
- [x] **LOCKSTEP** — Keep the requested cleanup under the generated-artifact tree. Reopen `GENERATED-ARTIFACTS.4.1.4.4` for the now-due unpublished history review. Verify the exact clean publication candidate under the existing checkpoint and remote owners.
- Commit: REASONBRAID-FLOW-0003 (leaf WORKFLOW.3).

## Change record — WORKFLOW.2

- Change record: 2026-10-27 | REASONBRAID-FLOW-0002 | Conservative fast hooks and exact-input control reuse
- Behavior: The normal hook selects fast mode while default/CI gates remain
  full. Current invariants, ownership, acceptance, book truth and staged secrets
  remain per commit. Unchanged instruments' controls and secret history move to
  the full checkpoint. Instrument/shared/unknown scripts, hooks and seams trigger
  the full control bank. Known product-harness edits defer unchanged instrument
  controls only while the bank names no harness module/prefix/self-test; their
  affected Python controls stay fresh. Any such dependency restores the full
  fallback for every harness edit. Groups report elapsed seconds and deferred work.
  Reviewed deterministic change-view/task-acceptance banks can reuse successful
  same-unit receipts only for matching project inputs, command, HEAD, runtime
  and environment, with before/after checks and staged-blob validation. Newly
  closed deepest leaves must stage their own record and generated book view.
- Limits: Unknown/native/VM/network/product qualification controls run fresh.
  The selector uses a reviewed product namespace, not a general dependency graph;
  other scripts/shared seams and new instrument references retain full fallback.
  Full local CI before push and remote result consumption remain required; no
  push/full checkpoint is claimed here. One reuse timing pair is a local sample,
  not a whole-workflow speedup or general benchmark. Product qualification and
  roadmap exits are unchanged; the discipline row's mechanism description updates.
- Documentation: current
- [x] **ROOT CAUSE** — the previous normal hooks invoked every unchanged
  instrument control and repeated secret history. WORKFLOW.1's actual hook
  output retained that behavior. `scripts/check_script_controls.py` selected
  affected modules but offered no successful-evidence reuse; its native failure
  custody remains binding. This unit changes scheduling, not test outcomes.
- [x] **ADDRESSED** — focused controls: `test_workflow_gate.py` driver/scope
  cases rc=0 (two tests), plus its actual secret-slot case rc=0 (one test).
  `test_change_views.py` rc=0 (seven tests), including real isolated Git indexes
  refusing absent own records, stale staged views and unstaged record edits.
  Receipts: `target/workflow_2026-10-27/gate-controls-2/` and
  `target/workflow_2026-10-27/secret-schedule-1/`.
- [x] **NO REGRESSION** — `test_control_receipts.py`: rc=0, seven tests after
  final receipt validation; changed/restored inputs, HEAD/environment, index
  mismatch, corrupt/failed/incomplete receipts, symlink stores, fresh mode and
  mutation during check/lookup refuse appropriately. `test_script_controls_failure.py`:
  rc=0, seven tests preserve first full output/native status/timeout and never
  rerun to replace a failure. Receipts: `target/workflow_2026-10-27/receipt-controls-3/`
  and `target/workflow_2026-10-27/receipt-controls-2/`. Actual evidence-aware CLI
  `--run test_task_acceptance.py`: rc=0, fifteen tests pass in 5.822s; total fresh
  invocation 6.497s, same-input reuse 0.230s, confirmed hit. This pair was run
  alongside another focused bank, not under benchmark conditions. Native logs/
  metadata: `target/workflow_2026-10-27/actual-reuse-2/`. First gate-control attempt
  failed because the fixture's registry regex also read the usage text; narrowed
  fixture parsing to the actual registry and retained the first failure at
  `target/workflow_2026-10-27/gate-controls-1/`; no production driver failure.
  The first normal hook then failed in `test_migration_expand.py`: the lexer
  splits the existing `0008_host_budget_closures.sql` trigger before its END,
  which the corpus control rejects. First native output/status: rc=1 at
  `target/workflow_2026-10-27/commit-2/output.log`; module and checker archives
  `target/script-controls-failures/failure-rqaidtvy` and `failure-4aiaguuf`.
  This slice owns correcting statement boundaries, with SQLite as an independent
  boundary witness; no migration edits or weakening of contraction checks.
  Native SQLite 3.53.4 executed four statements where the old lexer emitted six
  (`migration-boundary-1/result.json`). Corrected lexer: six focused migration
  tests pass, including native execution, CASE/literal boundaries, waiver scope,
  PostgreSQL trigger separation and the actual corpus; receipt
  `target/workflow_2026-10-27/migration-controls-1/` (rc=0). Its own 26 self-test
  cases and live migration guard pass. Initial added self-test fixture used
  0006 below the server baseline, yielding `got []`; corrected that fixture's
  filename to 0122 before its 26-case pass. The first normal hook's 129s
  instrument-bank measurement motivated the known harness namespace boundary;
  tracked script references were inspected (`instrument-dependencies-1/`).
  Final namespace/driver/secret-slot controls: three tests pass, rc=0 at
  `target/workflow_2026-10-27/namespace-controls-2/`. They exercise an actual
  harness-only staged edit deferring unchanged controls, an offered harness
  self-test restoring the bank, a new instrument dependency restoring it, and
  shared/unknown script changes retaining the fallback.
- [x] **LOCKSTEP** — policy/bootstrap/memory/toolbox, CI schedule and affected
  book prose describe the implemented modes, conservative fallback and reuse
  limits; the generated review comes from these records. The resume pointer
  returns to the existing source feature frontier after this commit.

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
- `WORKFLOW.2`: `REASONBRAID-FLOW-0002` (derive hash from Git subject).
- `WORKFLOW.3`: `REASONBRAID-FLOW-0003` (derive hash from Git subject).
