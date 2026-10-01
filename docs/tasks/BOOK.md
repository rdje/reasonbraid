# BOOK: a book that builds up, with a glossary, annexes and an index, in lockstep with the roadmap and the code

## Metadata

- Tree ID: `BOOK`
- Status: `active`
- Roadmap lane: none — the director's requirement on the documentation surface, off the frozen v0.4.1 roadmap. It changes how the book is organised and read; it adds no product surface.
- Created: `2026-10-02`
- Owner: repo-local workflow

## Goal

The director, 2026-10-02, in three messages:

- *"please keep the roadmap, the codebase and the mdbook in sync, lockstep."*
- *"Make sure the book as a glossary, annexes and an index too. annexes will be for stuff too technical you can't reasonably put in normal chapter."*
- *"The book's content should build up the material incrementally not to scare off students or newbies while at the same time not be boring for experts."*

The book is the director's only view of the project, so its order and its
reach are part of the product: a newcomer reads from the start and is never
asked to know what a later chapter explains; an expert finds the precise
material without wading through the introduction; a word the book uses has one
definition, in the glossary; a page can be found from the index; and what is
too technical for a chapter has an annex that the chapter points to.

## Non-Goals

- Rewriting what the book says the code does. Every move keeps the claim it
  moves and the test that holds it to the code; a correction found on the way
  is a finding owned by its own leaf.
- Editing `ROADMAP.md`'s targets. v0.4.1 is frozen
  (`docs/decisions/2026-09-05_roadmap-v0.4.1-frozen.md`); lockstep with it means
  the book records every place the build differs from it.

## Leaves

### BOOK.1 — The census, and the shape the book takes

- Status: `pending` — opened 2026-10-02 by the director's three messages.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): not a corrective finding; the director's request, taken before `PHASE-8.6.5.2` at the director's priority.
- Owns: the book measured before it is reshaped: each page's size, its audience (who it is written for, judged against its first screen), how much of it is repair history, measurement or internals rather than what the product does, which gates pin a page's path, a marker or a quoted line (so a move does not silently break them), and whether a glossary, annexes or an index exist. Then the decision: the parts and their order, the chapter shape (an *In short* a newcomer can read, then the detail), what goes to an annex, how the glossary is kept, and how the index is derived rather than kept by hand. A decision record and the children it implies.

### BOOK.2 — Lockstep: the book records where the build differs from the frozen roadmap

- Status: `pending` — opened 2026-10-02 by the director's first message.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): a false-claim risk (class 3) if a divergence is unrecorded; small, so taken first after the census.
- Owns: the divergences this project's recent work created, each recorded where the book says the build differs from the plan: the command protocol at `reasonbraid/0.5` and the channel at 6 where `ROADMAP.md` §9.1 shows `reasonbraid/0.4`; ADR-036's strict core with an extension slot where §9.5 asks for tolerant readers. Then a census of the book for any other divergence it states nowhere.

### BOOK.3 — The glossary

- Status: `pending`.
- Owns: `docs/book/src/glossary.md`, every term the book uses in a sense of its own defined once, in plain language, with a link to where the book explains it; and a check that keeps it whole.

### BOOK.4 — The index

- Status: `pending`.
- Owns: an index page derived by an instrument from the glossary's terms and the book's pages and headings, with a check that the committed page is what the instrument derives now.

### BOOK.5 — The parts and the reading order

- Status: `pending`.
- Owns: `SUMMARY.md` in parts, ordered so each part needs only the ones before it; an opening that takes a newcomer from nothing to a first working example; each chapter opening with an *In short*.

### BOOK.6 — The annexes

- Status: `pending`.
- Owns: material too technical for a chapter moved to annexes the chapter links to, page by page, largest first, each move keeping its claims and the tests that hold them.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `BOOK.1` | `pending` | ⭐ NEXT: the census and the shape, before anything moves. Then `BOOK.2` (lockstep), `BOOK.3` (glossary), `BOOK.4` (index), `BOOK.5` (parts), `BOOK.6` (annexes). |

## Decisions

- `2026-10-02`: the director's three requests open this tree; it is worked before `PHASE-8.6.5.2`, the director's latest priority. The engine-first rule of 2026-09-29 (`docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`) is about client and chat work; the book is the director's window on the engine and is not deferred by it.

## Open Questions

- None yet; `BOOK.1` names any it finds.

## Blockers

- None.
