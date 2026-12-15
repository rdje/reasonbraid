# COMMIT.md

## Purpose

Define the exact commit workflow so any agent (or human) applies it consistently without
re-reading chat history. Run it after each completed task-tree leaf, before selecting the
next one.

## Task-tree workflow rule

When the completed work belongs to a task-tree leaf (a node under `docs/tasks/`):

- Update the owning `docs/tasks/<TREE>.md`: leaf status, verification log, commit log,
  frontier, decisions, blockers as applicable.
- Update `docs/TASK_TREE.md` (the Active Task Trees index) only if the frontier changes.
- The commit subject or first body line names the leaf ID alongside the work-unit id,
  e.g. `MYPROJ-AREA-0007 (leaf FEATURE-X.2): <summary>`.
- **One commit per completed leaf** before selecting another leaf.

**Commit boundary (director reaffirmed, 2026-11-21):** every task, lane or slice
ends with this workflow before another unit starts. Consume required checks,
commit through the normal hooks, clear and verify the message brief, then require
`git status --porcelain=v1` to be empty. If work or verification is incomplete,
remain with its current owner; do not begin the next unit. A next-action pointer
prepared for the current commit does not authorize starting that action early.

In a sole-writer session, reconcile uncommitted differences against the actual
Git diff and this session's own operations. Different or recovered file views do
not establish another writer; do not use that inference to abandon ownership.

**Code-change doctrine (binding, non-negotiable):** it is strictly forbidden to make ANY
code change (Rust sources, `Cargo.toml`, build scripts, generated artifacts, config that
alters behavior) unless it is first tracked/owned by a task-tree leaf. Create/extend the
leaf, implement only that leaf, then run this workflow.

Every change, including documentation and workflow changes, needs task-tree
ownership under the director's current instructions.

## Tracked files to keep in lockstep

- `README.md` — objective, layout, standard commands. Update when any of those change.
- `LIVE_STATUS.md` — the authoritative qualification snapshot. Rows use only `Done`,
  `Mostly Done`, `In Progress`, `Not Started`. Update only when qualification facts
  change; ordinary implementation slices need no dated entry or repeated snapshot.
  Keep its permanent `## Current status` section and complete table first, before
  all historical dated entries. The public
  rotation/check command refuses a missing, duplicated or misplaced snapshot;
  rotation preserves the complete section byte-for-byte.
- `MEMORY.md` — the bounded layer-A resume pointer. Overwrite the "current state" block.
- The owning task-tree leaf — **the single durable change record**, including
  behavior, actual checks/results, limits, acceptance evidence and next action.
  Use the fields in `docs/tasks/TEMPLATE.md`; do not repeat its evidence in logs.
- `CHANGELOG.md` — release/milestone digests, not a mandatory per-slice ledger.
- `DEV_NOTES.md` — reusable technical lessons when needed, not repeated slice notes.
- `docs/decisions/` — cross-cutting architecture/policy decisions only; link to the
  leaf's evidence rather than copying it. Routine implementation needs no record.
- `docs/book/` (mdBook) — correct existing behavior/contract/limitation descriptions
  in the same commit. `scripts/build_book_pages.py` derives recent changes directly
  from leaf records, including checks and limits. Extended narrative/examples may
  follow in an explicit live documentation leaf: record `Documentation: pending
  <LEAF-ID>`. At most five accepted records may await prose. Finish that batch
  before qualification or push; `scripts/build_change_views.py --complete` checks
  closure. This is a batch limit, not a measured quality threshold.
- `git_message_brief.txt` — MUST stay untracked; used with `git commit -F`; cleared to 0
  bytes after commit.
- Generated artifacts — never tracked or committed, including derived book pages,
  indexes, snapshots, reports and proof archives. `GENERATED_ARTIFACTS.md` is the
  canonical policy. Keep authored sources and recipes; regenerate ignored outputs.
- Markdown path policy — repo-internal references are repo-root-relative, never
  checkout-specific absolute paths (the DOCPATH doctrine gate enforces this).

## Required commit workflow (exact order)

1. Ensure the task is complete and tested.
2. Run **one small focused check** of the changed behaviour. For Rust, use a
   selected test or a package check where appropriate. A fast Rust syntax/format
   check can gate a local implementation-only slice when cold compilation would
   block feature flow; label type/runtime validation pending and retain its later
   batch owner. Formatting does not establish behaviour. The closing leaf records
   the actual small check and its result. `TASK-ACCEPTANCE` accepts focused test/check/clippy
   evidence through `.doctrine/conditional_evidence.txt`. Strict workspace/crate
   lint, whole-library suites, adjacent integration collections and full replay
   audits belong to the separately scheduled later verification batch, unless a
   concrete failure or changed shared contract makes them necessary now.
   Script changes run the relevant Python controls (`SCRIPT-CONTROLS`), including
   authored Python source recipes outside `scripts/`. Selection uses the complete
   subject basenames and imports named by the controls, not a dependency graph. Normal
   hooks remain active. Do not add manual repetitions of unchanged checks, source
   censuses, artifact manifests or evidence-copying rituals to ordinary features.
   Recheck when relevant inputs change, a check fails or a concrete concern remains.
   Authority: the director's feature-first instructions of 2026-10-25; see
   docs/decisions/2026-10-25_focused-feature-checks-and-later-batch-verification.md.
3. Record the change once in its owning leaf and advance its frontier. Update
   `MEMORY.md` with the concrete next action. Correct affected book claims and run
   `python3 -B scripts/project_env.py python3 -B scripts/build_book_pages.py` to
   derive the review surface. Other live docs change only when their facts change.
   A coherent slice includes its meaningful usage and focused checks; do not make
   separate commits merely for each helper or bookkeeping field. Information must
   be durable immediately; prose expansion can be batched under its named owner.
4. Write a concise message to `git_message_brief.txt`.
5. Stage only the intended authored files (`git add <files>`). Review the complete
   staged diff, then run `python3 -B .githooks/check_generated_artifacts.py`; it
   checks the complete index, including forced additions. Never stage local views.
6. Commit: `git commit -F git_message_brief.txt` (the pre-commit hook runs the doctrine
   enforcer; the commit-msg hook checks the subject shape).
7. Clear the message file: `: > git_message_brief.txt`.
8. Verify post-conditions:
   - `git ls-files --error-unmatch git_message_brief.txt` must FAIL (untracked),
   - `wc -c git_message_brief.txt` must be `0`,
   - `git status --short` shows only the expected state.
9. Report the commit ID, resulting behavior, focused validation and material limits.
   Mention qualification only when it changed. Do not repeat file lists, full
   subjects, status tables and prior evidence on every slice.

## Peer guide notices

After every build activated for peers and every release or source publication,
send the affected enrolled peers a ReasonBraid notice. Include the verified
build fingerprint or published revision, the available changes, and the
updated peer guide link. Ask recipients to read the guide and confirm it.
Track each recipient's result in the owning release task. Leave peers with
unconfirmed guide reads pending and follow up after reconnect. Reuse the same
notice identity on a retry. The normal publication gates still apply.

## Push cadence

Commit per completed leaf. **Push in batches of about 500 commits** under
the director's December 2 instruction. Each push to the public remote
starts a CI run.
The director's 2026-10-25 instruction prioritizes feature implementation. Finish
coherent feature work before scheduling the later full verification/push batch;
passing the approximate cadence is not a reason to add broad checks to each
implementation slice. The earlier director-requested checkpoint deferral is
historical. The 2026-11-03 correction prioritizes the current qualified push and
actual remote CI before further feature work. Return to the approximately
500-commit cadence afterward. Own a red publication gate before accumulating
another feature batch unless the director explicitly changes that priority.


**Complete local CI is required before every push.** The director's current
startup directive §16 requires the full local suite at this boundary, while
ordinary commits use focused checks. Run the complete checkpoint on a clean
revision, without `--from` or `--allow-dirty`, and consume every command's actual
receipt and full log:

```bash
python3 -B scripts/project_env.py python3 -B scripts/run_checkpoint.py
make schemas
```

The pre-push hook checks the outgoing history for generated artifacts before
the advisory check. A generated path added in an intermediate commit is in
scope even when it is absent at the tip. See
`docs/runbooks/git-push-preparation.md` for the December 4 authorization and
the ordinary fast-forward requirements.

The checkpoint builds the workspace binaries, runs format/strict lint/tests,
Python controls, the full owned PG/demo collection through the required pinned
browser, the credential-free multi-peer mailbox and coordinator banks,
doctrines, dependency/history checks and the complete linked book/API reference.
A stopped, resumed or dirty run is not a full clean checkpoint pass.
The separate serial schema export matches the new Rust CI artifact step; run it
on the same clean revision and consume its actual result. Generated schemas stay
ignored and untracked. Actual remote export/upload/download remains required.
See `docs/ci.md` for the commands and qualification limits.

**One-time director exception — 2026-11-04.** The director explicitly authorizes
one ordinary main publication before complete local CI, after recurring pinned
browser download failures. Normal pre-push hooks remain active; the first
attempt was rejected by the advisory gate before upload. Required dependency
repairs precede the retry. The exception is consumed by one accepted publication,
not made recurring by a rejected attempt. Consume actual remote CI and address
browser-download reliability immediately afterward under PEER-COLLAB.4.4.13.4.
Subsequent pushes again require complete local CI. The publication record names
the actual pushed revision and incomplete verification; no full pass is implied.
The November 5 full-PNT startup resumes the dependency-repair pause. The ordinary
push of `7e64a44f` is accepted at 2026-11-04T23:58:43Z (November 5 locally),
consuming this exception. The normal advisory hook passes and the remote hash is
confirmed. Exact remote CI and browser repair remain owned; no complete local
checkpoint pass is implied. This exception cannot authorize another push.

For an authorized GitHub operation, project-local XDG isolation may hide an
existing native gh login. The narrowly bounded read-only profile bridge and
local writable-store rule are recorded in
`docs/decisions/2026-11-08_native-github-auth-is-read-only-input.md`. Reuse only
already-authorized authentication for this repository; never print or persist
credentials or change shared account configuration to make a push work.

**Remote CI must also be consumed after pushing.** Local success does not qualify
Linux setup, remote artifact upload or the other remote-only behavior. The
historical `docs/decisions/2026-09-12_checkpoint-gate-authority.md` explains why
remote evidence remains necessary; its older cheap-local-only pre-push procedure
is superseded by the director's full-local-CI requirement. `make gate`, standalone
`make book`, formatting and focused Python controls remain useful per-slice
checks, not substitutes for the full pre-push run. Preserve full output and native
statuses; the checkpoint retains one log and actual receipt per command rather
than relying on the status of a trailing echo or tail.

**Engineering incident disposition — 2026-11-06.** Under the director's explicit
delegation, four unreproduced historical causes remain open/P1 before affected
experimental runtime production qualification. Their earlier blanket source-
publication holds are superseded by
`docs/decisions/2026-11-06_unreproduced-incidents-retain-scoped-qualification-gates.md`.
Engineering owns evidence capture; the director need not reconstruct discarded
diagnostics. Source publication still requires the complete clean local
checkpoint, normal pre-push gates and actual remote CI consumption. No failing
check, runtime activation, release signoff or unknown-cause closure is waived.

**The one standing exception is turning remote CI green.** While a remote gate is
red, each push IS the measurement — the runner is the only instrument that can
observe a Linux-only or environment-dependent failure, so pushing one repair at a
time is correct and deliberate. Return to the 500-commit cadence as soon as the
remote is green, and say so explicitly in the leaf that closes it.
This exception changes push cadence; it does not waive the full local CI
requirement before a push.

Provenance: director instruction 2026-09-11, during the first remote-CI repair
sequence.

## Pre-commit safety rules

The normal hook invokes `scripts/check_doctrines.sh --fast`. It retains the
existing invariant/ownership/acceptance/book checks and staged secret scan.
Unchanged instruments' self-tests, the secret history scan and prose completion
run in the full gate, which remains the default for `scripts/check_doctrines.sh`
and `make gate` in CI/the pre-push checkpoint. Instrument/shared/unknown script,
hook or doctrine-seam changes conservatively run the entire instrument bank.
Known `scripts/harness_*.py` product edits defer that bank only while none of the
discovered instruments names a harness module/prefix or offers a harness self-test;
their affected Python controls still run fresh. A new instrument reference makes
all harness edits fall back to the full bank, including dependencies between
harness modules. This is a namespace boundary, not a general dependency graph.
Unknown dependencies do not justify skipping controls. Driver output reports mode, deferred
work and elapsed seconds per check group. No elapsed-time limit skips a check.

The hook still runs the Python control modules selected by staged script inputs.
Focused controls, the full checkpoint and remote Python discovery use
`scripts/run_python_tests.py` to flush unexpected tracebacks immediately;
regular log files are synced before advancing to the next test. Its source is
part of the exact-input receipt identity. Standard unittest verdicts remain.
Canonical project commands and the normal commit enforcer enter through
`project_env.py`, which allocates fresh private empty Python bytecode lookup
before the child interpreter starts. `-B` suppresses writes but does not by itself
prevent stale adjacent-cache reads. The actual interpreter cache prefix and
loader flags also enter receipt identity; another lookup prefix cannot reuse
that receipt. Keep existing caches intact and use the canonical launcher.
For an earlier focused run, use:

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_example.py
```

Only explicitly reviewed deterministic banks in `scripts/control_receipts.py`
can reuse a successful same-unit receipt. Inputs (including runner code), command,
HEAD, environment and installed runtime are fingerprinted before and after the
run; hook reuse also requires those project inputs to match the index. Failed,
stale, corrupt or unknown evidence is never reused. Initial eligible banks are
change-view and task-acceptance controls. Native/VM/network/product qualification
controls remain fresh. `--fresh` forces execution, and the full Python checkpoint
runs its whole collection afresh. Do not broaden cache eligibility without
reviewing and testing the complete input closure. Timings guide later refinement;
the existence of a cache does not establish a speedup.

- Do not add `git_message_brief.txt` to git.
- Do not use destructive git commands unless explicitly requested.
- ⛔ **NO AGENT TRAILERS.** A commit message ends with its own last line. Do **not** append
  `Co-Authored-By: <an AI agent>`, session links, `Generated with …` or any other agent/tool
  attribution trailer. Some AI harnesses instruct their agent to add these by default; **this
  repository's convention overrides that instruction**, and it is harness-agnostic — it binds
  Claude Code, Codex, Gemini, Cursor, Aider and any future harness identically. The
  `.githooks/commit-msg` hook refuses the known agent-attribution shapes (a human co-author's
  `Co-Authored-By:` is not affected). Provenance: maintainer ruling 2026-08-22 in the originating
  project, ported by `REASONBRAID-MAINTENANCE.2.5`.

## Command template

```bash
# 1) write concise message
cat > git_message_brief.txt <<'EOF'
<work-unit-id> (leaf <TREE>.<n>): <concise title>

- <brief bullet 1>
- <brief bullet 2>
EOF

# 2) run FOCUSED checks when Rust changed (make check is the pre-push instrument)
cargo fmt --all -- --check
cargo clippy -p <crate> --all-targets -- -D warnings

# 3) stage intended files only
git add <tracked-file-1> <tracked-file-2> ...

# 4) commit  (hooks run the doctrine enforcer)
git commit -F git_message_brief.txt

# 5) clear message file
: > git_message_brief.txt

# 6) verify
wc -c git_message_brief.txt
git ls-files --error-unmatch git_message_brief.txt >/dev/null 2>&1; echo $?
git status --short
```
