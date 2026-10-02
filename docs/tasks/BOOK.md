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
- *"of course the book shall contain a TOC too."*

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

- Status: `done` — `REASONBRAID-DOC-0231`; opened 2026-10-02 by the director's three messages, closed the same day.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): not a corrective finding; the director's request, taken before `PHASE-8.6.5.2` at the director's priority.
- Owns (the director's fourth message, the same day, added the TOC): the book measured before it is reshaped: each page's size, its audience (who it is written for, judged against its first screen), how much of it is repair history, measurement or internals rather than what the product does, which gates pin a page's path, a marker or a quoted line (so a move does not silently break them), and whether a glossary, annexes or an index exist. Then the decision: the parts and their order, the chapter shape (an *In short* a newcomer can read, then the detail), what goes to an annex, how the glossary is kept, and how the index is derived rather than kept by hand. A decision record and the children it implies.
- [x] **REPRODUCE / ISSUE** — `docs/book/src/SUMMARY.md`: one flat list of 32 pages, no glossary, annex or index; the corrective review second, *Try it live* 29th.
- [x] **ROOT CAUSE (WHY + WHERE)** — the book grew in the order things were built, each page added where its leaf closed, and nothing measured it as something to read; the new instrument is the measure. `scripts/census_book_shape.py`: per page, words, work-tracking references (task-leaf ids and work units), their density, those on the first screen (300 words), warning marks, the share in code blocks, and the tracked files outside the book that name the page.
- [x] **FIX** — the instrument, and `docs/decisions/2026-10-02_the-book-builds-up.md`: six parts in reading order (Start here, Using ReasonBraid, Governing a site, Running it, Reference, The project), then Annexes, Glossary, Index; every chapter opening with a plain *In short*; annexes for histories, measurements, internals and the task trail; one glossary page kept by a check; a *Contents* page derived from `SUMMARY.md` and an index derived from the glossary, by one instrument, held by a gate; the frozen roadmap's divergences recorded in the qualification review.
- [x] **ADDRESSED (verified)** — `python3 -B scripts/census_book_shape.py` → *"32 pages, 138812 words, 845 work-tracking references (6.1 per thousand words)"*; the four largest pages 54.3% of the words; 13 pages with a reference in their first 300 words; the corrective review at 356 references, 20.2 per thousand words (re-derived from `--json`, `target/cleanup_2026-10-02/book_shape.json`). `include_str!` of book pages in the crates: 9 pages; surface-ledger quotes: 11 lines from 8 pages. ⚠️ The record's draft said 14 pages and twelve quotes, counted while reading; the commands said 13 and 11 before the commit.
- [x] **FALSIFIED** — the self-test caught the instrument's first version: a `SUMMARY.md` link with an anchor (`sub/b.md#x`) was skipped, *"self-test FAILED: summary order: ['a.md', 'c.md']"*; fixed, `--self-test` → *"11 cases pass"*, among them that a section number, a version string and a bare decimal are not references. The real `SUMMARY.md` carries no anchors, so the census is unchanged.
- [x] **NO REGRESSION** — no product code and no book page changed; `bash scripts/check_doctrines.sh` → *"all doctrines green"*, `SELF-TEST` running the new self-test.
- [x] **LOCKSTEP** — the decision record and its index row, `TOOLBOX.md`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`. No book change: the book's reshaping is the children's.
- promotion: the instrument is the promotion.

### BOOK.2 — Lockstep: the book records where the build differs from the frozen roadmap

- Status: `done` — `REASONBRAID-DOC-0232`; opened 2026-10-02 by the director's first message, closed the same day; its guard `BOOK.2.1` closed by DOC-0241.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): a false-claim risk (class 3) if a divergence is unrecorded; small, so taken first after the census.
- Owns: the divergences this project's recent work created, each recorded where the book says the build differs from the plan: the command protocol at `reasonbraid/0.5` and the channel at 6 where `ROADMAP.md` §9.1 shows `reasonbraid/0.4`; ADR-036's strict core with an extension slot where §9.5 asks for tolerant readers. Then a census of the book for any other divergence it states nowhere.
- [x] **THE CENSUS** — a pattern search of `docs/decisions` and `docs/adr` for amending language found one record (the owner-only Internet gate). A delegated read of every ADR (001–036) against the roadmap sections each cites, and of the decision records that decline, narrow or depart, found ten departures, six borderline cases and one in-place amendment of the frozen plan. Re-derived here before publishing, not taken on trust: all 16 roadmap lines quoted were read at their line numbers (`sed -n <n>p ROADMAP.md`, each matching), the build-side quotes spot-checked in ADR-006, ADR-009, ADR-031 and five records, the reason-code sets re-run (`scripts/census_reason_codes.py --json` → `emitted_unregistered` 14, `registered_unemitted` 9), and each record's work unit taken from the commit that added it (`git log --diff-filter=A`): DOC-0029, DOC-0126, REPAIR-0394, REPAIR-0398, REPAIR-0395, REPAIR-0439 and DOC-0086 for the reason codes, where the read had said REPAIR-0347. `git grep` over the qualification review for ADR-036, *tolerant*, `§16.12` and *owner-only* as an amendment found none recorded.
- [x] **FIX** — `docs/book/src/qualification-review.md` gains *Where the build departs from the plan on purpose*: thirteen rows, each quoting the plan, saying what the product does instead in plain words, and naming the decision; three of the six borderline cases are deliberate and included (one decision per thread, charter registration as a site act, the release signing its manifest), the other three are deferrals the roadmap promise census already owns (the MCP SDK transport, site-to-site store-and-forward) or part of the first row (no negotiation step); a note says the plan was amended in place once (§10.2's `held`, REPAIR-0439). Two rows first linked pages that do not say what the row says: `evidence.md` never said where bytes are stored, so it now says so in one sentence (they are in `snapshot_objects`, `bytes BYTEA`, `migrations/0028`), and the one-decision row now states its fact without a link.
- [x] **NO REGRESSION** — docs only: `bash scripts/check_book_links.sh` rc=0; `make book` → `book exit=0`, the anchor `where-the-build-departs-from-the-plan-on-purpose` present in the rendered page; `bash scripts/check_doctrines.sh` → *"all doctrines green"*.
- [x] **LOCKSTEP** — `docs/book/src/qualification-review.md`, `docs/book/src/evidence.md`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md` (rotated in this commit by `python3 -B scripts/rotate_changelog.py --apply`, which `LEDGER-RUNWAY` asked for: 52 bytes of headroom against an 870-byte p90 entry; 13 records retired to Git history), `LIVE_STATUS.md`.
- promotion: `BOOK.2.1` keeps the table complete mechanically.

#### BOOK.2.1 — A departure cannot be decided without the book recording it

- Status: `done` — `REASONBRAID-DOC-0241`; opened 2026-10-02 by `BOOK.2`, closed the same day.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): not blocking (the table is complete today); a guard so it stays so.
- Owns: a marker a decision record or ADR carries when it departs from `ROADMAP.md` (a `Departs from` line naming the section), put on the thirteen recorded today; and a check that refuses a marked record the qualification review's table does not name, and a row naming a record that carries no marker.
- [x] **REPRODUCE / ISSUE** — the table `BOOK.2` wrote had no tie to its records: a decision departing from the plan tomorrow would leave it incomplete without anything noticing, which is how the thirteen went unrecorded until a delegated read of every ADR found them.
- [x] **ROOT CAUSE (WHY + WHERE)** — nothing in a record said it departs, so no instrument could ask the table about it.
- [x] **FIX** — a header line, `- **Departs from:** \`ROADMAP.md\` §N — recorded in the book's …`, right after the title of each of the sixteen records the thirteen rows name (six ADRs, ten decision records); `scripts/check_roadmap_departures.py`, registered as `ROADMAP-DEPARTURES` (project slot, 0.03 s over three runs): a marked record no row names, a named record without the line, and a marked section that no row naming the record quotes are refused, each by name.
- [x] **ADDRESSED (verified)** — before the markers → *"16 problem(s)"*, one per named record; after → *"ROADMAP-DEPARTURES: OK — 13 departures, each decided by a record that says so"*.
- [x] **FALSIFIED** — `--self-test` → *"6 cases pass"*, each asserting its reason (one fixture first tripped two rules, a renamed row also unnaming a marked record, and was narrowed to add a name rather than swap one). On the real tree: a `Departs from: \`ROADMAP.md\` §2.7` line planted in ADR-001 → `mutant rc=1`, *"adr/001 departs from `ROADMAP.md` §2.7 and the table names it in no row"*; the file restored, `cmp` equal (`target/book21/`).
- [x] **NO REGRESSION** — `bash scripts/check_doctrines.sh` → *"all doctrines green"*, the Knowledge Map unchanged by the header lines.
- [x] **LOCKSTEP** — the sixteen records, `scripts/check_doctrines.project.sh`, `DOCTRINE_ENFORCEMENT.md`, `TOOLBOX.md`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`. No book change: the table is `BOOK.2`'s.
- promotion: the gate is the promotion.

### BOOK.3 — The glossary

- Status: `done` — `REASONBRAID-DOC-0234`; taken and closed 2026-10-02.
- Owns: `docs/book/src/glossary.md`, every term the book uses in a sense of its own defined once, in plain language, with a link to where the book explains it; and a check that keeps it whole.
- [x] **REPRODUCE / ISSUE** — `ls docs/book/src/glossary.md` → no such file. A delegated read of the book for 71 terms, every quote it returned taken as data to write from, not as fact: eleven core terms are used and never defined (agent role, contribution, node, participant, principal, tenant, thread, site, host, work item, MCP, whose expansion appears nowhere), and the book spells one word two ways, *enrollment* 117 times and *enrolment* 50, and *journaled* 14 times and *journalled* 3.
- [x] **ROOT CAUSE (WHY + WHERE)** — each chapter introduced its words where its leaf needed them, and nothing collected them; the spelling drift is the same cause across two writing conventions.
- [x] **FIX** — `docs/book/src/glossary.md`: 77 terms, a letter heading per initial, each `### Term` a plain definition linking to the heading that explains it, with other spellings in an `also` comment; the eleven undefined terms defined here (the *Core ideas* chapter, `BOOK.5`, will explain them in prose). `scripts/check_glossary.py`, registered as `GLOSSARY` (project slot, 0.22 s over three runs): letter, order, one definition per term (a qualified spelling counts as the same term), a link to a page that explains it, every anchor a heading that exists there, and the term used on some other page. Its anchors come from `scripts/build_book_pages.py`, shipped here for that reason (it derives the contents and index pages in `BOOK.4`), whose `--renderer` mode compares every computed anchor with the ids mdBook wrote: *"415 headings, 0 anchors the renderer did not write"*, after one fix: emphasis stripping had taken the underscores out of `` `max_delegation_depth` ``. The glossary is the last entry of `SUMMARY.md`.
- [x] **ADDRESSED (verified)** — `python3 -B scripts/check_glossary.py` → *"GLOSSARY: OK — 77 terms, sorted, each linked and used"*. Its first runs caught the delegated read's own error, an anchor `…signoff-repair114721555` with one `5` too many, which the book itself had copied twice: a census of all 171 anchored links in the book found 3 pointing at no heading, `authority.md:440` and `recruitment.md:90` already in the book (each landed a reader at the top of the page; the link checker strips anchors, so nothing could see them) and the glossary's draft. All three fixed; the census to keep it so is `BOOK.4`'s.
- [x] **FALSIFIED** — `--self-test` → *"12 cases pass"*, each asserting the reason as well as the count, since two of the first cases passed for the wrong reason (a fixture tripping a second rule; a "defined twice" case reported as "out of order"); fixed. On the real page: two entries swapped → `mutant rc=1`, *"`Ballot` is out of alphabetical order"*; the page restored, `cmp` equal (`target/book3/`).
- [x] **NO REGRESSION** — `bash scripts/check_book_links.sh` rc=0; `make book` → `book exit=0`; `bash scripts/check_doctrines.sh` → *"all doctrines green"*, `SELF-TEST` running both new self-tests.
- [x] **LOCKSTEP** — `docs/book/src/glossary.md`, `docs/book/src/SUMMARY.md`, `docs/book/src/authority.md` and `docs/book/src/recruitment.md` (the two anchors), `scripts/check_doctrines.project.sh`, `DOCTRINE_ENFORCEMENT.md`, `TOOLBOX.md`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
- promotion: the gate is the promotion.

### BOOK.4 — The contents and the index, both derived

- Status: `done` — `REASONBRAID-DOC-0235`; taken and closed 2026-10-02.
- Owns: one instrument that derives two pages, a *Contents* page from `SUMMARY.md` (parts, chapters, sub-chapters, each chapter's one-line purpose) opening the book, and an index page from the glossary's terms and the book's pages and headings closing it; a gate refusing either when the committed page is not what the instrument derives now. And, found by `BOOK.3`: every anchored link in the book checked against the headings of its target, since the link checker strips anchors and three pointed at nothing.
- [x] **REPRODUCE / ISSUE** — the book had no contents page (the sidebar only, absent from the print view) and no index; `BOOK.3` found three anchored links to no heading that no check could see.
- [x] **FIX** — `scripts/build_book_pages.py` writes `docs/book/src/contents.md` (every chapter `SUMMARY.md` lists, in its order and nesting, each with its opening sentence, the *In short* section's once chapters have one, cut at a word with `…` past 240 characters) and `docs/book/src/book-index.md` (each glossary term, its definition first, then each chapter using it, linked to the first section it is used under; a heading that names the term counts, fenced code does not, and a page's own title is named once). `--check`, registered as `BOOK-PAGES` (project slot, 1.35–1.40 s over three runs), refuses a committed page that differs from what is derived now and any anchored link whose target has no such heading. `SUMMARY.md`: *Contents* an unnumbered prefix chapter, *Glossary* and *Index* unnumbered suffix chapters, so no chapter's number moves. The contents page says what is true today, *"in the order the sidebar lists it"*; it says the parts build on each other only once `BOOK.5` makes them.
- [x] **ADDRESSED (verified)** — `--check` → *"BOOK-PAGES: OK — book-index.md, contents.md match what is derived now; every anchored link names a heading"*; `--renderer` after `make book` → *"535 headings, 0 anchors the renderer did not write"*, the three new pages included; every one of the 77 index entries links at least one chapter besides its definition (`grep -c 'definition](glossary.md#[a-z0-9-]*)$'` → 0).
- [x] **FALSIFIED** — `--self-test` → *"19 cases pass"* (anchors, duplicate headings, prefix and suffix chapters, the In short rule, cutting at a word, a heading naming the term, a page's own title, a link to nowhere). On the real book: *Try it live*'s first sentence edited and a link to `protocol.md#no-such-heading` planted in *Moderating a thread* → `mutant rc=1`, *"derived page(s) out of date: contents.md"* and *"moderation.md:102 links to protocol.md#no-such-heading, which is no heading"*; both pages restored, `cmp` equal (`target/book4/`). ⚠️ And one hole closed before it shipped: once the index existed, `GLOSSARY`'s *used on some other page* counted it, and the index names every term, so the rule would have passed whatever the book said; the derived pages are excluded (`check_glossary.py`, `DERIVED`).
- [x] **NO REGRESSION** — `python3 -B scripts/check_glossary.py` → OK, 77 terms over 32 pages read; `bash scripts/check_book_links.sh` rc=0; `make book` → `book exit=0`; `bash scripts/check_doctrines.sh` → *"all doctrines green"*.
- [x] **LOCKSTEP** — `docs/book/src/contents.md`, `docs/book/src/book-index.md`, `docs/book/src/SUMMARY.md`, `docs/book/src/glossary.md` (it names the index), `scripts/check_doctrines.project.sh`, `DOCTRINE_ENFORCEMENT.md`, `TOOLBOX.md`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
- promotion: the gate is the promotion.

### BOOK.5 — The parts and the reading order

- Status: `done` — `REASONBRAID-DOC-0236`; taken and closed 2026-10-02.
- Owns: `SUMMARY.md` in parts, ordered so each part needs only the ones before it; an opening that takes a newcomer from nothing to a first working example; each chapter opening with an *In short*.
- [x] **REPRODUCE / ISSUE** — `SUMMARY.md` at `da975f19`: one flat list ordered by building; the repair review second, *Try it live* 29th; no chapter introduced the words the others use (`BOOK.3` found eleven core terms defined nowhere).
- [x] **FIX** — `SUMMARY.md` in the six parts `BOOK.1` decided (*Start here*, *Using ReasonBraid*, *Governing a site*, *Running it*, *Reference*, *The project*), *Contents* before them and *Glossary* and *Index* after, every page kept (the sorted page lists before and after differ by *Core ideas* alone). `docs/book/src/core-ideas.md`, new: one question walked through the system (thread, contribution, principal and role, tenant, invitation and recruitment, node, adapter, journal, lease, decision rule, and the four kinds of rule the control plane enforces), each idea linked to its chapter and every bold term defined in the glossary; each claim checked against its chapter, two tightened before the commit (*never rewritten* became *keeps every contribution in its history, a revision included*; *each admitted request* became *each admitted command*). The introduction gains *How to read this book*, the parts in a sentence each. The *Contents* page says the parts build on each other only when the outline has parts, and both it and the introduction say *arranged so that each builds on the ones before it*, the goal, rather than claim a newcomer needs nothing else while the chapters' openings are still `BOOK.6`'s.
- [x] **ADDRESSED (verified)** — the rendered sidebar carries the six part titles (`class="part-title"` × 6 in `docs/book/book/toc.html`); `census_book_shape.py` → *"36 pages, 150800 words, 848 work-tracking references (5.6 per thousand words)"*, the *Start here* pages at 0 references on their first screen (introduction, *Core ideas*, *Try it live*). The `In short` rule moved to `BOOK.6`, chapter by chapter, where each opening is rewritten with the annex it points to.
- [x] **NO REGRESSION** — `build_book_pages.py --self-test` → *"21 cases pass"* (two new: no parts, no claim; parts named and said to build up); `--check` OK; `--renderer` → *"551 headings, 0"*; `check_glossary.py` OK; `check_book_links.sh` rc=0; `make book` → `book exit=0`; `bash scripts/check_doctrines.sh` → *"all doctrines green"*.
- [x] **LOCKSTEP** — `docs/book/src/SUMMARY.md`, `docs/book/src/core-ideas.md`, `docs/book/src/introduction.md`, `docs/book/src/contents.md` and `docs/book/src/book-index.md` (derived), `scripts/build_book_pages.py`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
- promotion: declined — `BOOK-PAGES` holds the contents page to the outline.

### BOOK.6 — The annexes, and each chapter's *In short*

- Status: `active` — taken 2026-10-02, one page per child, largest first.
- Owns: material too technical for a chapter moved to annexes the chapter links to, page by page, largest first, each move keeping its claims and the tests that hold them; and each chapter opening with an *In short* a newcomer can read (no task reference, no roadmap section number: `census_book_shape.py`'s `short` column at 0; the `first` column was the first target and was a proxy, corrected by `BOOK.6.2`). The introduction's working-name, dev-loop and changelog-history sections go to *The project* or an annex in its turn.

#### BOOK.6.1 — `deployment.md`: four documents in one, separated

- Status: `done` — `REASONBRAID-DOC-0237`; taken and closed 2026-10-02.
- Census (`target/book4/deployment_map.txt`, every heading with its words): 25,020 words in four kinds of material appended where their leaves closed, so the nesting lies: 995 lines of evidence rules (who may read, cite and assess; references and resolvers) sit under *Browser verification bounds its workers and origins*, and 748 lines of acquisition internals under *Observability, SLOs, and the runbook*. What pins the page: four surface-ledger quotes (`.doctrine/book_surface_verdicts.tsv`), one visibility exception (`.doctrine/visibility_exceptions.txt`), nine links from other chapters.
- Owns: the operator's material stays (binaries, releases and verification, the two profiles, packaging, honest boundaries, backup and restore, observability, the boot checks), opening with an *In short*; the contributor and test-infrastructure sections become *Annex A — Building and verifying ReasonBraid*; the evidence rules become a chapter after *Evidence snapshots*; the acquisition internals become *Annex B — How evidence is acquired*. Every line moved exactly once, every link that crossed a page rewritten, every pin following its text.
- [x] **FIX** — a mover (`target/book6/split_deployment.kept.py`) cut the page at heading lines only, by a plan that must partition it exactly (it refuses a gap, an overlap or a range not starting at a heading), re-levelled the headings of each moved range so no section hangs under a stranger, never touching a `#` inside fenced code, and rewrote every link whose target changed page from a map of each old heading to its new page and anchor (seven other pages carried such links). New: `docs/book/src/annex-building.md`, `docs/book/src/evidence-rules.md`, `docs/book/src/annex-acquisition.md`, each opening with an *In short*; `deployment.md` gains its own. `SUMMARY.md`: the evidence chapter after *Evidence snapshots*, and a new *Annexes* part. Pins: the visibility exception follows the embargo sentence to Annex A, and the surface ledger's `reasonbraid-browse` quote to Annex B. ⚠️ A false claim found and corrected: the chapter's lead said the package is *"four self-contained binaries"* while the table under it lists eleven (the count of the first package); it now says what is true without a number.
- [x] **ADDRESSED (verified)** — conservation by a second route: the original page's 2,463 non-blank lines against the four pages' moved lines, heading levels and link targets normalised and the inserted openings removed by the mover's own literals → *"2463 | 2463, only in original: 0, only in new: 0"*. ⚠️ The check's first version dropped a fixed twelve lines per new page and reported three headings lost; the openings are ten and eleven lines, so the check, not the move, was wrong, and the second version reads their length from the mover. `census_book_shape.py`: `deployment.md` 25,020 → 4,225 words, and every one of the four pages at 0 references on its first screen.
- [x] **NO REGRESSION** — `check_glossary.py` OK; `build_book_pages.py --check` OK (every anchored link names a heading); `--renderer` → *"559 headings, 0"*; `check_book_links.sh`, `census_surface_judgement.py --check` and `check_visibility_policy.sh` rc=0 (the latter two refused until the new pages were tracked, since both read tracked files); `make book` → `book exit=0`; `bash scripts/check_doctrines.sh` → *"all doctrines green"*.
- [x] **LOCKSTEP** — the four pages, `SUMMARY.md`, the seven pages whose links moved (`authority.md`, `cli.md`, `errors.md`, `evidence.md`, `glossary.md`, `qualification-review.md`, and the derived `book-index.md` with `contents.md`), `.doctrine/visibility_exceptions.txt`, `.doctrine/book_surface_verdicts.tsv`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

#### BOOK.6.2 — `authority.md`: the rules stay, their enforcement goes to Annex C

- Status: `done` — `REASONBRAID-DOC-0238`; taken and closed 2026-10-02.
- [x] **REPRODUCE / ISSUE** — `authority.md`, 19,542 words, mapped heading by heading (`target/book6/authority_map.txt`): the rules a reader needs (boundaries and grants, the administrative verbs, revocation, spend breakers, node tokens and certificates, inbox administration, delegation, federation and card import) beside eight sections on how the server enforces them inside its transactions (the effect record, command ordering, the transaction foundation, issuance services, guard lifetime, the enrollment transactions, profile-write serialisation, evaluation provenance).
- [x] **ROOT CAUSE (WHY + WHERE)** — as `deployment.md`'s: each repair appended its section where it closed. And a second, in this tree's own target: `BOOK.1` measured *no reference in the first 300 words* (`first`), and `authority.md`'s first rule section carries two provenance tags inside its sentences, which only stripping provenance or padding the opening could hide. The director asked for a plain opening; `short`, references inside the *In short* itself, measures exactly that.
- [x] **FIX** — `scripts/move_book_sections.py`, new and tracked, since three pages remain: a JSON plan names each section by its anchor, a section moves with its subtree, headings re-level outside code only, every link that crossed a page is rewritten, and the conservation check runs before any write and refuses on a lost or doubled line. The plan (`target/book6/authority_plan.json`) moved the eight sections to `docs/book/src/annex-authority.md`, *Annex C — How authority is enforced*, with an *In short*, and gave `authority.md` its own; `SUMMARY.md` lists Annex C. The glossary's *Tenant* entry, which the move would have pointed at the enrollment transactions in the annex, now points to *Core ideas*. `scripts/census_book_shape.py` gains the `short` column; the decision record's target is corrected to it, the correction stated in place; `BOOK.8` owns the inline references.
- [x] **ADDRESSED (verified)** — the move passed its own conservation check (it writes nothing otherwise); `authority.md` 19,542 → 13,758 words, its `short` 0, as for every rewritten opening (`core-ideas`, `deployment`, `evidence-rules`, Annexes A, B, C).
- [x] **FALSIFIED** — `move_book_sections.py --self-test` → *"8 cases pass"*: a subtree moves with fenced `#` lines untouched, a local link that crossed a page is rewritten while another page's own anchors are not, a shift re-levels headings only, and the three refusals (an unknown anchor, a line claimed twice, a heading rising to a page title). `census_book_shape.py --self-test` → *"12 cases pass"*, the `short` column's three (plain, absent, carrying a reference) among them.
- [x] **NO REGRESSION** — `check_glossary.py` OK; `build_book_pages.py --check` OK; `--renderer` → *"562 headings, 0"*; `check_book_links.sh` rc=0; `census_surface_judgement.py --check` rc=0; `make book` → `book exit=0`; `bash scripts/check_doctrines.sh` → *"all doctrines green"*.
- [x] **LOCKSTEP** — `docs/book/src/authority.md`, `docs/book/src/annex-authority.md`, `docs/book/src/SUMMARY.md`, the pages whose links moved (`cli.md`, `glossary.md`, `node-channel.md`, `profiles.md`, and the derived `book-index.md` and `contents.md`), `docs/decisions/2026-10-02_the-book-builds-up.md`, `TOOLBOX.md`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md` (rotated in this commit by `python3 -B scripts/rotate_changelog.py --ledger live-status --apply`, which `LEDGER-RUNWAY` asked for: 313 bytes of headroom against an 870-byte p90 entry).

#### BOOK.6.3 — `qualification-review.md`: the limits stay on the page, the records go to Annex D

- Status: `done` — `REASONBRAID-DOC-0239`; taken and closed 2026-10-02.
- Map: 17,636 words, 356 references; *Other findings under repair* (the area table, 6,714 words with its child) holds each area's limits, and three sections are records rather than limits: *The census records, reconciled clause by clause* (4,039 words, 90 references), *Two things the census found before re-deriving anything* (2,401) and *Proposed semantic introspection* (1,607). Two gates read the page: `QUALIFICATION-CURRENCY` (every deferred leaf's limit stated in a row on this page) and `TREE-CLOSURE` rule 2 (every deferred leaf named here).
- [x] **FIX** — `scripts/move_book_sections.py` with `target/book6/review_plan.json`: the three record sections to `docs/book/src/annex-review.md`, *Annex D — The corrective review's records*, with an *In short*; the chapter gains its own, saying what the claimed deployment is (a development one or a trusted local network; Internet exposure not claimed); its old lead, the review's own history, gets a heading, *About the review*, so it no longer reads as part of the plain opening. ⚠️ **The first attempt moved the area table too, and was reverted**: `QUALIFICATION-CURRENCY` refused it, *"25 deferred leaf/leaves whose limit docs/book/src/qualification-review.md never states"*, because the area table's rows are where those limits are stated, and a limit is what this page owes its reader, not technical history. The files were this session's own uncommitted output and were restored from `HEAD`. The second move still took three limits stated only inside the reconciliation records (`.4.4.11`, `.9.3.3.2.1`, `.9.3.3.4.1`); each is now a row of the chapter's *Deferred* table, its text from the record and its trigger from its owning leaf.
- [x] **ADDRESSED (verified)** — the move passed its conservation check; `check_qualification_currency.py --check` → *"OK — no open limitation outlived its owners"*; `check_tree_closure.py --check` OK; `census_book_shape.py`: the chapter 17,636 → 10,541 words, `short` 0.
- [x] **NO REGRESSION** — `check_glossary.py` OK; `build_book_pages.py --check` OK; `--renderer` → *"565 headings, 0"*; `check_book_links.sh` rc=0; `census_surface_judgement.py --check` rc=0; `make book` → `book exit=0`; `bash scripts/check_doctrines.sh` → *"all doctrines green"*.
- [x] **LOCKSTEP** — `docs/book/src/qualification-review.md`, `docs/book/src/annex-review.md`, `docs/book/src/SUMMARY.md`, the derived `book-index.md` and `contents.md`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

#### BOOK.6.4 — `node-channel.md`: the protocol and its guarantees stay, ten mechanics go to Annex E

- Status: `done` — `REASONBRAID-DOC-0240`; taken and closed 2026-10-02.
- Map: 13,214 words; a test reads the page (`node_channel::book_examples`, every JSON example carrying `channel_version` must parse as a current message), and its examples sit in *Authentication*, *Presence*, *Ambiguous attempts*, *Delivery state*, the rejected-result section and *Cached decisions*, all kept.
- [x] **FIX** — `scripts/move_book_sections.py` with `target/book6/channel_plan.json`: ten sections with no tested example, each a mechanic behind a guarantee (input the store cannot hold, what stops the work loop, the offered instant, the two journal-ordering sections, and the five revocation, replacement, replayed-proof and rotation subsections of *Inbox hardening*), to `docs/book/src/annex-channel.md`, *Annex E — The node channel in depth*, with an *In short*; the chapter gains its own. A first draft of it said the server *"never loses or duplicates work"*; what the chapter establishes is narrower, that work waits while a node is away and a duplicated delivery has one effect, and that is what it says.
- [x] **ADDRESSED (verified)** — the move passed its conservation check; the chapter 13,214 → 10,159 words, `short` 0; `cargo test -p reasonbraid-server --lib book_examples` → *"1 passed"*.
- [x] **NO REGRESSION** — `check_glossary.py` OK; `build_book_pages.py --check` OK; `--renderer` → *"569 headings, 0"*; `check_book_links.sh` rc=0; `census_surface_judgement.py --check` rc=0; `make book` → `book exit=0`; `bash scripts/check_doctrines.sh` → *"all doctrines green"*.
- [x] **LOCKSTEP** — `docs/book/src/node-channel.md`, `docs/book/src/annex-channel.md`, `docs/book/src/SUMMARY.md`, the derived `book-index.md` and `contents.md`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

#### BOOK.6.5 — Every other chapter's *In short*, and the introduction's project sections

- Status: `pending`.

### BOOK.7 — One spelling for each word

- Status: `pending` — opened 2026-10-02 by `BOOK.3`'s census.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): not blocking; a reader-facing inconsistency, owned and scheduled after `BOOK.6`, when the chapters are being rewritten anyway.
- Owns: the book spells *enrollment* 117 times and *enrolment* 50 (the code and its routes say `enroll`), and *journaled* 14 times and *journalled* 3; one spelling each, US English as the code is, quoted text and wire names left as they are, and a check that refuses the other spelling in new text.

### BOOK.8 — The task references inside chapter bodies

- Status: `pending` — opened 2026-10-02 by `BOOK.6.2`.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): not blocking; a reading question with a traceability cost either way, decided after `BOOK.6`.
- Owns: 845 work-tracking references sit inside chapter sentences (`census_book_shape.py`), mostly provenance tags such as *"the tenant's charter (`SIGNOFF-REPAIR.11.4.7.2.1.5.4.1`)"*. They are how the director and an auditor trace a rule to its evidence, and they are noise to a newcomer. The options: keep them inline; gather each section's into a closing *Where this comes from* line; or move the trail to the annexes with a link. Measure what each would cost and what it would lose, then decide, and if the choice is the director's, ask with the measurements.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `BOOK.6.5` | `pending` | ⭐ NEXT: every other chapter's *In short* (`census_book_shape.py`'s `short` column), and the introduction's project sections to *The project*. Then `BOOK.7` (one spelling), `BOOK.8` (inline references). |
| 1a | `BOOK.6.4` | `done` | ✅ DOC-0240 — ten node-channel mechanics to Annex E; the tested examples kept. |
| 1a | `BOOK.6.3` | `done` | ✅ DOC-0239 — the review's records to Annex D; its limits stay, three of them newly in the *Deferred* table. A first attempt that took the limits too was refused by `QUALIFICATION-CURRENCY` and reverted. |
| 1a | `BOOK.8` | `pending` | the inline task references: keep, gather per section, or move to the annexes, measured first. |
| 1a | `BOOK.6.2` | `done` | ✅ DOC-0238 — `authority.md`'s enforcement internals to Annex C by a tracked, self-checking mover; the opening target corrected to `short`. |
| 1a | `BOOK.6.1` | `done` | ✅ DOC-0237 — `deployment.md` separated into the operator chapter, an evidence-rules chapter and two annexes, 2,463 lines conserved; a false *four binaries* corrected. |
| 1a | `BOOK.5` | `done` | ✅ DOC-0236 — six parts in reading order, a *Core ideas* chapter, a reading guide in the introduction. |
| 1a | `BOOK.4` | `done` | ✅ DOC-0235 — a derived *Contents* page and *Index*, the `BOOK-PAGES` gate, every anchored link checked. |
| 1a | `BOOK.7` | `pending` | one spelling of *enrollment* and *journaled*, after `BOOK.6`. |
| 1a | `BOOK.3` | `done` | ✅ DOC-0234 — a 77-term glossary and the `GLOSSARY` gate; three broken anchors fixed, two of them old. |
| 1a | `BOOK.2.1` | `done` | ✅ DOC-0241 — `Departs from` lines on the sixteen deciding records and `ROADMAP-DEPARTURES` holding the table to them. |
| 1a | `BOOK.2` | `done` | ✅ DOC-0232 — thirteen deliberate departures from the frozen roadmap recorded in the qualification review, each re-derived; one in-place amendment noted. |
| 1a | `BOOK.1` | `done` | ✅ DOC-0231 — the book measured (32 pages, 138,812 words, no glossary, annex or index, 845 task references) and its shape decided: six parts in reading order, a plain *In short* per chapter, technical annexes, a glossary, a derived index. |

## Decisions

- `2026-10-02`: the director's three requests open this tree; it is worked before `PHASE-8.6.5.2`, the director's latest priority. The engine-first rule of 2026-09-29 (`docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`) is about client and chat work; the book is the director's window on the engine and is not deferred by it.

## Open Questions

- None yet; `BOOK.1` names any it finds.

## Blockers

- None.
