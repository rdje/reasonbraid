# Generated artifacts stay out of Git

Authority: director instruction, 2026-11-18. This project-owned policy supersedes
earlier instructions to commit regeneratable outputs, including proof archives,
snapshots, generated code and derived indexes. Previous tracking, small size,
compression, encoding and renaming do not exempt an output.

Keep authored sources, generators, build/test recipes, dependency declarations,
hand-authored inputs and canonical documentation. Keep needed local outputs in
ignored repository-derived storage on the repository's volume. Never store
project-owned outputs in another repository or an off-volume temporary/cache root.

Declare output destinations in `.gitignore`. The normal commit hook and CI check
the complete index, including forced additions, with
`python3 -B .githooks/check_generated_artifacts.py`. Review the staged diff before
every commit. A passing checker covers its declared destinations and recognizable
output formats; authors still classify outputs by their producers and consumers.
The default `.reasonbraid-cli/` worktree store is local state and is excluded in
full, including listener records and saved wake profile references.

The pre-push hook checks the outgoing commit range for generated path/blob
pairs, including additions later removed from the tip. It uses the proposed
revision's matching checkout ignore rules and the same recognizable output
formats. The one authorized inherited range on December 4 is pinned to its
observed origin base and audited contents. Normal checks apply to every later
commit in that push and to subsequent pushes.

When tracking is discovered, own and schedule the repair immediately: remove
tracking while retaining needed local bytes, fix the producer and consumer
workflow, preserve authored work and unique source inputs, and verify regeneration.
Record concise outcomes and commands instead of committing bulk proof output.
Disclose unavailable historical replay; never manufacture replacement evidence.

Inspect unpublished history before publishing: deletion at the tip leaves old
blobs in history. Coordinate any already-published history rewrite explicitly.
Own any initial schema, proof/source snapshot and history repairs in
`docs/TASK_TREE.md`; do not publish until remediation and history review close.
The rule applies now; a repair schedule records incomplete remediation, not an exemption.

Expected-result inputs can mix authored outcome judgments with derived test-name
catalogs, summaries and native fingerprints. Preserve the judgments and test
sources; regenerate the catalogs. Reader-input status alone does not make a
generated file authored. The reviewed ten-file disposition and producer/consumer
owners are in
`docs/decisions/2026-11-19_expected-result-oracles-and-derived-populations.md`
under GENERATED-ARTIFACTS.3.2.4. Plain-replay, both duplicate-replay catalogs,
both prune catalogs, adjudication, adjacent, the original window and both
prune-window repair catalogs are now untracked/ignored after checked producer/
consumer migration. All ten reviewed catalog outputs are removed. No catalog is
relabelled or renamed to retain generated membership in Git.

The remaining-format census distinguishes authored judgments from mechanical
snapshots. Keep the authored advertised-policy, book-surface and tenant-data
verdicts, operator mappings and release dispositions in `.doctrine/`; their
reasons and evidence bindings are inputs to the censuses, not census output.
The dated roadmap TSV likewise preserves individual manual review judgments,
not a regenerated current qualification claim. Keep the deterministic adapter/
core scenarios, benchmark ground truth/prompts, dependency declarations including
`Cargo.lock`, and the authored API landing/ownership tag.

The checkpoint command snapshot is now untracked/ignored after `.3.2.5.2`
migrates its tests and retained verifier to `scripts/checkpoint_original_source.py`.
The provider checks the full unit-plus-leaf subject and complete authored source
identity, then parses the eight literal commands without executing old Python.
Missing or ambiguous source refuses; a bare work-unit name is not globally unique.

Both registry read-reach/shared-write baseline TSVs are now untracked/ignored
through `GENERATED-ARTIFACTS.3.2.5.3`. Their default drift gates reconstruct the
fixed adjudicated read sources (R1486 plus two explicitly reviewed R1487
authored Rust/SQL blobs) and R1119 write epoch using six pinned current
detectors. Complete base and effective source identities are checked; the
prospective blobs allow source and adjudication to commit together without
reading the candidate index or worktree. They never take the candidate as its
own baseline. Full
history is required; historical Python and TSV blobs are not producer inputs.
Missing/ambiguous/changed source and exact-set drift refuse, including a
same-count changed row. Explicit local comparison arguments remain controlled
programmatic seams; the CLI always requires the fixed source.

Regenerate rows with the canonical launcher and
`scripts/registry_baseline_source.py read` (or `write`); keep any saved stdout
under ignored `target/`. Every authored comment/judgment from the old TSVs
remains canonical prose in `docs/registry_baseline_adjudications.md`. Dated
historical counts are not new replay evidence. All three mechanical outputs
identified by the bounded remaining-format census are now removed. Earlier
source epochs and unpublished artifact blobs remain owned by `.4.1`/`.4` before
publication; published history rewriting requires explicit coordination. File-termination
exceptions apply only to authored input contracts, never generated outputs.

Derived documentation keeps its existing local paths for reader and mdBook
compatibility, but those paths are ignored and untracked:

```bash
knowledge-map/scripts/gen_knowledge_map.sh > KNOWLEDGE_MAP.md
python3 -B scripts/project_env.py python3 -B scripts/build_book_pages.py
make book
```

The hook, doctrine driver and book build regenerate views from their authored
sources. Only those sources are staged. A fresh checkout needs no committed view.
Source-only enforcement does not establish runtime or release qualification.

Other repositories remain read-only. Adoption in this project does not update
other agents or establish retroactive enforcement in earlier sessions.
