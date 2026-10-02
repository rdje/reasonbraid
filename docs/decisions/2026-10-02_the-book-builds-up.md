# The book builds up: parts in reading order, a plain opening for every chapter, technical annexes, a glossary and a derived index (`BOOK.1`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `BOOK.1`
- **Work unit:** `REASONBRAID-DOC-0231`
- **Date:** 2026-10-02

## Context

The director, 2026-10-02: the book must build up *"incrementally not to scare
off students or newbies while at the same time not be boring for experts"*, have
*"a glossary, annexes and an index"*, annexes being *"for stuff too technical you
can't reasonably put in normal chapter"*, and *"of course … a TOC too"*, and stay
in lockstep with the roadmap and the code. The book is the director's only window on the project.

## What the book is today

Measured on 2026-10-02 at `0846bc79` by `python3 -B scripts/census_book_shape.py`
(new in this leaf; it re-derives every figure below):

- **32 pages, 138,812 words**, in one flat list. Four pages hold 54% of it:
  `deployment.md` 25,020 words, `authority.md` 19,542,
  `qualification-review.md` 17,636, `node-channel.md` 13,214.
- **No glossary, no annexes, no index**, and no table of contents in the book
  itself: the sidebar mdBook draws from `SUMMARY.md` is the only one, and it is
  absent from the single-page print view.
- **The order is the order of building, not of reading.** The second page is the
  corrective review's repair record (356 references to this project's own task
  tracking, 20.2 per thousand words), then blockers, the roadmap, the node
  journal and the wire protocol, all before any page that says what a thread or
  a role is. *Try it live*, the friendliest page, is the 29th.
- **845 work-tracking references** (task-leaf ids such as `PHASE-8.6.4` and work
  units such as `REPAIR-0644`), 6.1 per thousand words: traceability for the
  project, noise for a newcomer. 13 of the 32 pages carry one in their first 300
  words. Many first screens open on roadmap section numbers and phase labels
  (*"Phase 0 ships a command-line surface"*, *"The Phase 1 deployment package
  (`.1.7.2`)"*); a few already open in plain words (the introduction, *Try it
  live*, recruitment, agent profiles, the published protocol).
- **What a move must carry.** Nine pages are read by code at compile time
  (`include_str!`: the published protocol 6 times, site authority 6, the node
  channel 3, six others once), and the surface ledger quotes eleven lines from
  eight pages (`.doctrine/book_surface_verdicts.tsv`), so moving text between
  pages is checked: a test or `SURFACE-JUDGEMENT` refuses a careless move.
  Reordering `SUMMARY.md` moves no text and breaks nothing.

## Decision

1. **Six parts, each needing only the ones before it** (mdBook part titles in
   `SUMMARY.md`):
   - **Start here** — what ReasonBraid is, in plain words; *Try it live* as the
     first thing to do; a new *Core ideas* chapter that introduces each idea
     the rest of the book uses (tenant, human and agent, role, thread, node,
     the control plane, authority, budget, evidence) in a paragraph each,
     linked to its chapter.
   - **Using ReasonBraid** — threads and how they decide (workflow profiles,
     decision rules, moderation, recruitment), agent profiles and cards,
     budgets, evidence, the CLI and the web console.
   - **Governing a site** — authority, site authority, the governance charter,
     the policy lifecycle, the publication store, the evaluation harness.
   - **Running it** — deployment, the two-host demonstration, the node, its
     journal and channel, the adapter boundary, the MCP surface and gateway.
   - **Reference** — the published protocol, errors and reason codes, the
     deliberation benchmark.
   - **The project** — the roadmap and progress, the current qualification,
     blockers.
   A **Contents** page opens the book; the **Annexes**, the **Glossary** and the
   **Index** close it.
2. **Every chapter opens with *In short***: a plain-language paragraph a
   newcomer can read with no term the book has not introduced, no task-leaf id
   and no roadmap section number; then how it works; then the detail. The
   measurable target is `census_book_shape.py`'s `short` column at 0 for every
   chapter: the *In short* itself carries no work-tracking reference. ⚠️ Corrected
   2026-10-02 by `BOOK.6.2`: the first target was the `first` column (no reference
   in the first 300 words), a proxy that can only be met by stripping provenance
   tags out of rule sentences or by padding the opening; what the director asked
   for is a plain opening, which `short` measures exactly. Whether the inline
   task references in chapter bodies stay, is `BOOK.8`'s question.
3. **An annex takes what is too technical for a chapter**: repair histories (the
   *Corrected* and *it used to* narratives), measurements and calibrations,
   byte-level and SQL internals, and the trail of task references. The chapter
   keeps what the product does, how to use it, its rules and refusals, and its
   examples, and points to the annex for the rest. Annexes are lettered and
   grouped by part. Nothing a test reads is dropped: a moved claim keeps its
   test, and a test that reads a page follows the text to its new file.
4. **The glossary is one page**, `glossary.md`: each term the book uses in a
   sense of its own, once, alphabetical, defined in plain words, linking to the
   chapter that explains it. A check keeps it whole: sorted, no duplicate, each
   term used somewhere else in the book.
5. **The index is derived, never kept by hand**: an instrument reads the
   glossary's terms and finds every page and nearest heading that uses each,
   and writes the index page; a gate refuses a committed index that differs
   from what the instrument derives now. A hand-kept index would drift on the
   next commit, which is this project's oldest documentation failure.
6. **The table of contents is derived too**: the same instrument writes a
   *Contents* page from `SUMMARY.md`, each part with its chapters and
   sub-chapters and each chapter's one-line purpose (the first sentence of its
   *In short*), and the same gate refuses it stale. The sidebar stays; the page
   is the contents a reader sees in the book and in its print view.
7. **Lockstep with the frozen roadmap** stays this project's rule: `ROADMAP.md`
   v0.4.1 is not edited, and every place the build differs from it is recorded
   in the qualification review (`BOOK.2` records the protocol's).

## The children

In this order: `BOOK.2` the roadmap divergences recorded; `BOOK.3` the
glossary; `BOOK.4` the derived contents and index; `BOOK.5` the parts and the reading order,
with *Core ideas*; `BOOK.6` the annexes and each chapter's *In short*, largest
page first, one page per child.

## answers:

- **Why not drop the task references from the book altogether?** They are how
  the director and an auditor trace a claim to its evidence. They move to the
  annexes, where the trail is kept whole, instead of sitting in a newcomer's
  first screen. ⚠️ What was done (`BOOK.8`, 2026-10-02): the technical
  histories moved to the annexes with `BOOK.6`, and the newcomer's first screen,
  the *In short*, carries none. The references left in chapter bodies stay
  there, priced in
  `2026-10-02_the-book-keeps-its-task-references-inline.md`.
- **Why derive the index from the glossary rather than mark terms in the text?**
  One source: a term is either defined, and then indexed, or it is not a term.
  Inline markers would be a second list to keep in step with the first.
