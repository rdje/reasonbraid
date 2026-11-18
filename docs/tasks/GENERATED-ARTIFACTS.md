# GENERATED-ARTIFACTS: Source-only version control

## Metadata

- Tree ID: `GENERATED-ARTIFACTS`
- Status: `active`
- Roadmap lane: ROADMAP §19 verification and §24 contributor workflow
- Created: `2026-11-18`
- Owner: repo-local engineering; director instruction 2026-11-18

## Goal

Keep authored sources, recipes, required source inputs and canonical documentation
in Git. Generate outputs only in ignored repository-derived storage on this
repository's volume. The director's rule supersedes older snapshot/proof rules.

## Task Tree

- ID: `GENERATED-ARTIFACTS.1`
  Status: `done`
  Goal: adopt the canonical policy, remove tracked derived documentation views,
    repair their producers and commit checks, and enforce declared artifact
    destinations against the complete index including forced additions.
  Acceptance: regenerate local views from staged sources; missing or forced-added
    outputs cannot enter Git; authored documentation remains reviewable; focused
    producer and gate controls pass through normal hooks.
  Diagnosis: clean ced826da/main, 174 commits ahead of upstream, 2,710 tracked
    paths. Pre-commit explicitly regenerates and stages KNOWLEDGE_MAP.md;
    build_change_views.check_staged requires a staged derived recent-changes
    page. build_book_pages derives contents/index. These contradict the new rule.

- ID: `GENERATED-ARTIFACTS.2`
  Status: `pending`
  Goal: migrate generated JSON Schema goldens/catalogues and all compile-time,
    runtime, documentation and independent-client consumers to source-driven
    generation; retain required historical wire inputs and verify cold rebuild.
  Priority: P1 before product work or publication.
  Diagnosis: threads.rs write_command_schemas, node_channel.rs
    write_node_channel_schemas and core envelope/work writers regenerate tracked
    schemas; include_str consumers prevent simply deleting their local copies.

- ID: `GENERATED-ARTIFACTS.3`
  Status: `pending`
  Goal: classify tracked proof archives, captures, result JSON, patches and source
    fingerprint snapshots by producer and consumers; remove output tracking,
    preserve authored generators and unique inputs, and repair retrieval recipes.
  Priority: P1 immediately after schema migration; before product work/publication.
  Limits: docs/tasks/artifacts contains authored scripts and canonical narrative
    records too. Directory names or extensions alone do not authorize deletion.

- ID: `GENERATED-ARTIFACTS.4`
  Status: `pending`
  Goal: inspect every unpublished commit for artifact blobs before publication;
    prepare a source-only history plan and coordinate any published rewrite
    explicitly with the director. Never rewrite shared history without authority.
  Priority: publication hold; current source publication remains blocked here.

- ID: `GENERATED-ARTIFACTS.5`
  Status: `pending`
  Goal: perform the due daily safe artifact cleanup, overwrite the cleanup record,
    and check README/claim/containment donor revisions as read-only inputs.
  Priority: this session after the active source-only workflow repair.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `GENERATED-ARTIFACTS.5` | `pending` | Finish the overdue startup cleanup and read-only policy review before schema work. |
| 2 | `GENERATED-ARTIFACTS.2` | `pending` | Preserve schema consumers while removing generated goldens. |
| 3 | `GENERATED-ARTIFACTS.3` | `pending` | Producer-based classification preserves authored work. |
| 4 | `GENERATED-ARTIFACTS.4` | `pending` | Required before any publication. |
| 5 | `GENERATED-ARTIFACTS.1` | `done` | Local views are untracked and regenerated; declared index safety enforced. |

## Decisions

- 2026-11-18: clean-tree priority change from PEER-COLLAB to the director's new
  global artifact rule. Resume its saved rotation-preview leaf after these repairs.
- 2026-11-18: other repositories and submodules remain read-only; no claim of
  retroactive enforcement. No other running agent has been instructed by this session.

## Blockers

- None for the initial view migration. Published history rewriting requires an
  explicit coordinated decision after the concrete history inspection.

## Change record — GENERATED-ARTIFACTS.1

- Change record: 2026-11-18 | REASONBRAID-POLICY-0001 | Keep derived documentation views out of Git
- Behavior: Adopt the director's source-only policy. Untrack the four derived documentation views while retaining ignored local outputs; normal hooks/CI regenerate them before checking, and Make/xtask book builds prepare them before rendering. Complete-index enforcement rejects ignored outputs, known view/build/cache paths and recognized derived Markdown even when forced-added. Staged task records remain mandatory; generated views must be untracked.
- Limits: Initial declared-destination/view migration only. Generated schemas, proof/source snapshots and unpublished/published artifact history still need their separately owned repairs before publication. No product/runtime qualification or historical replay claim. The full pre-push checkpoint is deferred to GENERATED-ARTIFACTS.4 after remediation; mandatory normal commit checks remain active.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — `git ls-files` at ced826da includes KNOWLEDGE_MAP.md and three derived book pages; `.githooks/pre-commit` stages the map, and `build_change_views.check_staged` demands a committed derived view. The new real-Git controls demonstrate rejection of forced additions and unchanged indexed outputs.
- [x] **ROOT CAUSE (WHY + WHERE)** — `rg -n` over the hook and book producers pins explicit `git add` and `git show :<output>` requirements. Cold derivation also read the previous generated Index when writing Contents; removing the previous outputs changed that projection. Derivation now builds Index first and passes its fresh text to Contents.
- [x] **FIX / ADDRESSED** — remove tracking, declare ignored destinations, regenerate views at build/gate entry, require only staged authored records, and run `.githooks/check_generated_artifacts.py` in the shared project gate. The real complete-index check returns0 after view untracking; local files remain regeneratable. The guard's scope and remaining repair owners are explicit in GENERATED_ARTIFACTS.md.
- [x] **NO REGRESSION** — `python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_generated_artifacts.py`:5pass; `--run test_change_views.py`:8pass including cold/repeat identity and staged-record preservation. `build_book_pages.py --self-test`:27 cases pass. Focused `cargo test -p reasonbraid-xtask -j 1 --test commands --test api_reference_commands -- --test-threads=1`:9pass, including producer-before-render, child failure/status/streams and publication controls. `cargo fmt --all -- --check`:0. `make book`:0. RAM admission vm_stat shows344835 free16KiB pages before the small Cargo-j1 check; no other material job was started.
- [x] **LOCKSTEP** — source policy/bootstrap/COMMIT.md, documentation routing, generator contracts, task index, MEMORY.md and the book's contributor contract updated. Existing PEER-COLLAB rotation-preview ownership remains pending, with its clean-tree priority change recorded here. No push or external-repository write.
- [x] **COMMIT-INTEGRITY FOLLOW-UP** — first normal hook returns1 on three routing checks: the new registry prose accidentally spells a path, its new row needs a clause adjudication, and the changed map clause needs its adjudication updated. Reword the path-like shorthand and update both authored clause readings; no instrument rule is weakened. Raw initial log stays ignored at target/source-only-policy_2026-11-18/commit.log. Focused routing self-test42pass/check0/README check0 after repair. Retry returns1 only because the actual gate-driver control fixture lacks the new preparation dependency; update that fixture to assert preparation precedes checks and failure stops them. Focused test_workflow_gate.py3pass; second failure log retained at target/source-only-policy_2026-11-18/commit-retry.log. Normal final retry required. Due cleanup/policy review5 precedes the schema migration; no other tree is activated while dirty.
- Commit: REASONBRAID-POLICY-0001 (leaf GENERATED-ARTIFACTS.1).
