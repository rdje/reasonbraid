# <TREE-ID>: <Task Title>

## Metadata

- Tree ID: `<TREE-ID>`
- Status: `proposed`
- Roadmap lane: `<roadmap lane name>`
- Created: `YYYY-MM-DD`
- Owner: repo-local workflow

## Goal

State the exact outcome this top-level task must deliver.

## Non-Goals

- State what this task deliberately does not solve.

## Acceptance Criteria

- The behavior, documentation, or infrastructure outcome is implemented.
- Focused validation passes.
- Broader validation runs when the blast radius warrants it.
- Live docs and roadmap status are updated where project state changed.
- Each completed leaf is committed through `COMMIT.md`.

## Task Tree

- ID: `<TREE-ID>`
  Status: `active`
  Goal: `<top-level goal>`
  Children: `<TREE-ID>.1`

- ID: `<TREE-ID>.1`
  Status: `pending`
  Goal: `<first executable leaf>`
  Acceptance: `<what proves this leaf is done>`
  Verification: `pending`
  Commit: `pending`

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `<TREE-ID>.1` | `pending` | `<reason>` |

## Decisions

- `YYYY-MM-DD`: `<decision and rationale>`

## Open Questions

- `<question, owner, and why it does or does not block the frontier>`

## Blockers

- None.

## Acceptance Checklist (required for any leaf that lands a CODE change)

For author signoff, tick the three boxes below and put each actual command and
result **inside that box's own bullet**. A tick is a claim; consume the real
output and exit status before recording it. This obligation remains stronger
than the mechanical shape checks.

`TASK-ACCEPTANCE` (`scripts/check_task_acceptance.sh`) selects the deepest leaf
this staged code change closes, including its own and attached sections. It
requires the configured question families as eligible bullet lead-ins and a
recognized tool signature somewhere in that leaf's sections. Core question
lead-ins accept plain bullets as well as ticked boxes; unticked boxes do not
answer. Path-conditional evidence separately requires a matching citation in a
ticked box. The gate does not bind a signature to every question or prove that
any cited command ran or its output is true.

- [ ] **ROOT CAUSE (WHY + WHERE)** — <the command you ran + its real output, naming the mechanism and the location>
- [ ] **ADDRESSED (verified)** — <measured before → after on the symptom>
- [ ] **NO REGRESSION** — <the suite/gate you re-ran + its result>
- [ ] **FIX** — <the minimal change made> *(not separately hard-gated; ADDRESSED supplies the required fix family)*
- [ ] **LOCKSTEP** — <docs / contracts / index updated, or N/A + reason> *(not separately required by this gate)*

⚠️ If none of the built-in evidence signatures fit your defect class, do **not** fake one and do
**not** quietly drop the box: declare your own tool's signature in `.doctrine/evidence_tokens.txt`
(see `.doctrine/README.md`). If you find yourself wanting to waive the gate instead, write the
waiver **and name the leaf that owns fixing the gate** — that is the `WAIVER-ROUTING` doctrine, and
an author hitting a gate's boundary is the highest-signal defect report the gate can receive.

## Verification Log

See each leaf's change record and acceptance evidence; do not duplicate it here.

## Change record — <TREE-ID>.1

Put this attached section under the actual leaf ID when completing a slice.
The fields below and its checked acceptance bullets are the single record,
rendered by `scripts/build_book_pages.py` into the book's recent changes. Use
plain prose and inline paths; links must be valid on the rendered book page.

- Change record: YYYY-MM-DD | PROJECT-AREA-0001 | Concrete resulting behavior
- Behavior: What changed, why, and the affected contract or interface.
- Limits: What the actual evidence does and does not establish; any later owner.
- Documentation: current

For extended prose still to write, replace `current` with `pending <LEAF-ID>`;
the named leaf must be pending/active and owns finishing the examples/narrative.
Use the leaf's existing acceptance bullets for actual commands and native results,
not a second verification paragraph. Never mark checks passed before they run.

## Commit Log

| Leaf | Commit subject or reference | Notes |
| --- | --- | --- |
| `<TREE-ID>.1` | `pending` | `pending` |

## Changelog

- `YYYY-MM-DD`: Created task tree.
