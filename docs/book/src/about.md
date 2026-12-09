# About this project

## In short

Durable deliberation and governance for humans and AI agents. A deterministic
Rust engine enforces identity, authorization, budgets, and publication rules.

ReasonBraid is a working name: it is not yet legally cleared. The project is
public and stays public. This book is kept in step with the code, so a change
to behavior the book already describes updates its chapter in the same commit.
The project's older history is kept in Git, and the last section says how to
reach it.

## The working name and this book

**Working name.** `ReasonBraid` is not yet legally cleared, and ADR-001 records
that open naming gate. Repository visibility is authorized independently of it:
this project is public and must remain public (the director's 2026-09-09
correction). Wire type names stay product-neutral where practical, so a rename
stays mechanical. A public repository cannot provide a confidential embargo —
`SECURITY.md` describes how to report something sensitively.

This book is the public documentation surface. It stays in lockstep with the
code: when a slice changes user-visible behavior this book already covers, the
same commit updates the chapter (`COMMIT.md`).

Every task, lane or slice ends with its required checks and normal commit before
the next unit starts. The message brief is cleared and Git must be clean at that
boundary. Incomplete work and verification stay with the active owner; a planned
next-action pointer does not authorize starting the next unit early.

Each open task tree keeps a frontier with its next step. Work selection
rechecks the frontier against completed prerequisites and the roadmap's
priorities. A held item records what would reopen it and who can clear it.
An independent ready item can advance while a held item waits.

The [recent changes](recent-changes.md) page derives each slice's behavior,
actual checks and remaining limits directly from its owning task record. This
keeps information available immediately without repeating it in several logs.
Longer explanations and examples may follow in a named documentation task, with
at most five completed slices awaiting that prose. Existing behavior descriptions
are corrected immediately; pending prose must finish before qualification or push.

Build locally with `make book` (requires `mdbook`).

## Keeping verification evidence

Generated files stay on the repository's volume. Daily cleanup uses published
guards to qualify project-owned disposable outputs. Cited diagnostics, pinned
workers and active inputs stay protected. Separately authorized compiler-output
retirement can remove a frozen, validated set of single-link files from debug/deps;
shared hardlinks and the incremental cache remain. The cleanup record
(`docs/ARTIFACT_CLEANUP.md`) holds the latest date, disposition and evidence pointer.

A guarded sweep can remove nothing when every candidate is protected. Recording
that inspected outcome still advances the daily record. A `.bin` or `.log`
extension alone does not justify deleting a cache or retained diagnostic.
The build annex explains the current compiler-retirement procedure and results.

Cite retained PostgreSQL fixtures using their complete `run-<id>` directory name.
The retirement guard checks that exact name in tracked files; a shortened suffix
alone does not protect the fixture. The daily review checks shortened citations
in its proposed retirement set and repairs them before any guarded removal.

## Reading historical changes

New implementation records live in their owning task leaves and the generated
recent-changes page. `CHANGELOG.md` carries milestone/release digests; it no
longer needs an entry for every slice. Its older entries rotate into reachable
Git history under the existing README policy. The digest's own **"Historical
entries and exact retrieval"** footer is the authoritative pointer, and it states
how many rotations there have been: each one names the commit and blob holding
the ledger immediately before it, so following that chain reaches every dated
record back to the original 130.

Rotation labels keep the original word spellings through `ninety-ninth` and use
numeric ordinals from `100th` onward (`101st`, `102nd`, `103rd`, `111th`). A later
notice continues the exact previous ordinal. `--bootstrap` starts only a ledger
without a rotation footer; it refuses an existing, damaged or ambiguous chain.
Malformed labels refuse before writing rather than resetting the count.

Read the footer rather than anything copied here — a second copy of a fact the
footer already carries is stale the next time the file rotates. ⚠️ **This
paragraph is its own example, twice.** It once copied the newest commit id and
went stale between the first rotation and the fourth; it then copied the ROTATION
COUNT, said "four" while the footer said nineteen, and was corrected by
`SIGNOFF-REPAIR.11.14.3.2` only because that leaf happened to read both. The
count is gone rather than updated: `SIGNOFF-REPAIR.11.16` owns the general
question of numbers restated where nothing derives them.

```bash
sed -n '/^## Historical entries/,$p' CHANGELOG.md
```

`git log --follow -- CHANGELOG.md` finds earlier versions. Preserve reachable Git
history during handoff; a shallow checkout may need the authored objects before
retrieval. A missing object is a failed retrieval. Historical success statements
concern their recorded revisions; [current qualification](qualification-review.md)
remains the current view.

For a checked read of the immediate predecessor, run:

```bash
python3 -B scripts/project_env.py python3 -B scripts/read_ledger_history.py --ledger changelog
```

Use `dev-notes` or `live-status` for the other canonical ledgers. The command
reads the current footer's existing authored blob address and checks its full
SHA-256, byte size, newline count and dated-entry count before emitting the
original bytes to standard output. Missing objects, ambiguous notices or changed
facts refuse with a nonzero status and no partial snapshot. It accepts the legacy
commit-based notice without needing that commit to resolve; it never executes
the notice as a shell command. The authored blob must still be available.

Current notices and new rotations name the authored blob directly, with Git
replacement objects disabled. For example, the changelog's current predecessor is:

```bash
git --no-replace-objects cat-file blob cf4455d1a459b912dc47d44cc947717fb5c03957 # CHANGELOG.md
```

The checked reader also verifies the recorded facts; the direct Git command only
retrieves the bytes. Current owner metadata is corrected from each rotation's
actual task and introducing commit. Existing records, rotation ordinals and
predecessor identities are preserved. Retrieval and this notice migration are
preparation for history remediation, not evidence that a filtered history keeps
the complete chain or that old runtime checks have been replayed.

Historical source selection also uses the complete work-unit and leaf identity.
Two actual commits share `REASONBRAID-DOC-0311`: the original checkpoint source
belongs to `PEER-COLLAB.4.3.2.2.2.3.37.2`, while the synthetic transport accounting
record belongs to `PEER-COLLAB.4.3.2.2.2.3.4`. Both remain distinct. A bare-unit
lookup refuses that ambiguity; the named checkpoint reader additionally verifies
the complete authored source before extracting its eight literal commands.

The ledger custody audit verified all 3,993 distinct historical ledger
blobs at its audited revision, including their Git content identities. All 196 recorded legacy
commit/path references and declared ledger blob identities are available in
the audited history. The modern predecessor declarations match their complete
sources. Earlier changelog notices use a manual list; live status begins with
a special whole-file seal. Those formats require their existing blob addresses
and recorded facts rather than the current reader's modern notice grammar.
Direct retrieval is `git --no-replace-objects cat-file blob BLOB`.

The audit found an ordinal discontinuity: the compact changelog's first label
said 30th after a manual 32nd notice. Its 63 compact transitions plus 32 verified
manual transitions make 95 in total. The current label is corrected to 95th;
its exact predecessor keeps its historical 91st label, corresponding to the
94th actual transition. The new note explains the original reset and preserves
the old labels in Git. The next ordinal is 96. Ledger records, rotation owner
and predecessor identities are intact; no new retirement took place.
History filtering has not run.
Candidate acceptance must preserve every authored ledger blob unchanged before
any post-filter chain or publication claim.
