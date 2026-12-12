# Agent bootstrap (read this first — whatever AI / harness you are: Claude Code, Codex, Gemini, Cursor, Aider, a custom runner, …)

Read `GENERATED_ARTIFACTS.md`: generated artifacts stay out of Git (director,
2026-11-18). This supersedes older staged-view, snapshot and proof instructions.

This repository is built on a **portable discipline spine**: durable memory, task-tree
tracking, a strict commit workflow, and mechanical doctrine enforcement. The spine is
enforced at the **git level** (hooks + CI), so it holds regardless of which agent or
human is working. Follow it exactly.



1. Read `README.md` — project objective, layout, standard commands.
2. Read `MEMORY_ARCHITECTURE.md` — the durable 4-layer memory model (**MANDATORY**;
   defines how nothing important is lost across sessions, machines, or harness switches).
3. Read `TOOLBOX.md` — the tools-first doctrine. For ANY unknown / failure / surprising
   result: use or build a diagnostic tool FIRST; never guess a root cause.
4. Read `DOCTRINE_ENFORCEMENT.md` — how every mechanizable doctrine is enforced, and the
   task-acceptance checklist a change MUST pass.
5. Read `docs/CLAIM_VERIFICATION.md` — a published number is checked by re-derive,
   falsify, and durability (three different questions), not by repeating the same pass.
6. Resume from `MEMORY.md` (the bounded layer-A resume pointer) → the active task-tree's
   frontier under `docs/tasks/`.

## The non-negotiables

- **Product work has priority** (director rule24,2026-11-20). Implement features,
  fix defects and verify normal entry points. Governance, administration,
  standalone artifacts, classification and historical cleanup are secondary
  unless explicitly requested as deliverables or needed for current product
  work. Keep deferred work deferred until a concrete blocker or explicit
  reprioritization; address only the blocking portion, then return to product
  work. Existing task ownership, commit integrity and publication gates remain.
- **Nothing changes without a task-tree first.** Every code change is owned by a
  task-tree leaf under `docs/tasks/` (index: `docs/TASK_TREE.md`) BEFORE the change is
  made. Track every activity, task, slice, and lane so the project survives a lost session.
- **Record each completed change once in its owning task leaf**, with behavior,
  checks, limits and any documentation owner (`COMMIT.md`). The book's recent
  changes are derived from these records. Cross-cutting facts/decisions go under
  `docs/decisions/`; link evidence instead of copying it. Use absolute dates.
- **Commit per `COMMIT.md`** after each completed leaf, with the work-unit id in the
  subject. Complete its checks, normal commit and brief cleanup; verify Git is
  clean before starting another task, lane or slice. Reconcile your own unfinished
  work before attributing differing file views to another writer. A code change
  must pass the `TOOLBOX.md` / `DOCTRINE_ENFORCEMENT.md` acceptance
  checklist (root cause + addressed + no regression) in its task leaf. A published
  measurement follows `docs/CLAIM_VERIFICATION.md` (re-derive · falsify · durability).
- **Activate the hooks once per clone:** `git config core.hooksPath .githooks`. The
  pre-commit hook runs `scripts/check_doctrines.sh --fast`; CI/checkpoints use its
  default full mode. `COMMIT.md` defines the schedule, conservative affected
  instrument controls and reviewed same-input reuse. These are git-level and
  harness-agnostic.
- **Keep the roadmap, the code, and the docs (README + mdBook) aligned** — locked
  together, no drift, for past, present, and future changes.
- **Watch every wait with uncertain completion.** Before yielding for an event
  that may never arrive, arm an independent watchdog with an observable
  completion condition, a deadline, and an authorized recovery action. Record
  once whether the event or the timer released the wait. Disarm the timer when
  the event wins. If the timer wins, recheck current state before recovering
  and record the result or specific hold. Keep an unresolved watchdog in the
  active task's resume record.
- **No background job at a handoff point.** Before you end a session (`/exit`, a pause, a
  handover), run `bash scripts/check_no_background_jobs.sh` and make it print `handoff: OK`:
  a job that outlives its session rewrites tracked files under the next one, with its log
  gone. Kill stragglers AND their children — a parent's death does not propagate.
- **A commit message ends with its own last line** — no agent/tool attribution trailers
  (`COMMIT.md`); the `commit-msg` hook refuses them.

> One rule above all: **information that exists only in the live conversation is not yet
> saved — route it to a layer and commit it before the turn ends.**

## First time in a fresh clone

Run `scripts/bootstrap.sh` once. It sets the project name, installs the git hooks, and
seeds the first task-tree from `ROADMAP.md`. Then drop your real roadmap into `ROADMAP.md`
and grow the project from there.
