# BOOK: a book that builds up, with a glossary, annexes and an index, in lockstep with the roadmap and the code

## Metadata

- Tree ID: `BOOK`
- Status: `active` — `BOOK.13` closed on 2026-12-12. `BOOK.11` remains pending.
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

- Status: `done` — taken 2026-10-02, one page per child, largest first; closed with `.6.5` (`REASONBRAID-DOC-0242`).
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

- Status: `done` — `REASONBRAID-DOC-0242`; taken and closed 2026-10-02.
- [x] **MEASURED** — `census_book_shape.py`: 28 chapters with no *In short* (`short` "-"): the introduction, the showcase and 26 more. The introduction also held three sections about the project rather than the product: the working name, the development loop and how to read the changelog's history.
- [x] **FIX** — the 26 *In shorts* were drafted by three read-only agents, each sentence backed by a verbatim quote from its chapter. All 149 quotes were found in their chapters by a script, and every draft was read against its chapter. Two were narrowed: site authority covers *the adapter and region registries*, not an *adapter allowlist and regions*; and the adapter boundary says what a harness is. The showcase's was written from its page. Each went in through `scripts/move_book_sections.py` with an empty move list, so its conservation check ran on every page. ⚠️ Found by reading the result, and fixed: in 25 chapters the old opening ran on under the new *In short*, so 12 of them carried roadmap section numbers inside it, and an expert had to read the summary to reach the detail. Each old opening now has a heading of its own. Six paragraphs that only restated the new summary are removed, and their two phrases that added something are folded into it (the showcase's *"the book describes the system; the showcase lets you use it"*, recruitment's *ask the network without knowing who is online*). The introduction's three plain paragraphs are now its *In short*. Its working-name, lockstep and history sections go to a new *About this project* (`about.md`, first in *The project*). The development loop goes to Annex A after *Repository-local development and verification*, as *The development loop*. For that, the mover gains `after`, which inserts into an existing page and refuses an insertion that would renumber one of that page's anchors: 15 self-test cases, and 7 hand mutants of the new code, all killed (one survived the first test set; two cases were added for it). `BOOK-PAGES` gains the opening check: every chapter `SUMMARY.md` lists, except the derived pages and the glossary (40 pages), opens with an *In short* that has no work-tracking reference, no roadmap section number and no code. It has 5 new self-test cases, and positive controls on the real book (a `§14` planted in `budget.md`, a renamed heading in `mcp.md`, each refused by name). `census_book_coverage.py` sets `about.md` aside as a fifth project page, and no longer copies the binary count it derives: its notes said *ten* while it printed 11.
- [x] **ADDRESSED (verified)** — `census_book_shape.py`: `short` 0 on every page that has one, and none missing but the derived pages and the glossary. All 26 drafted *In shorts* on disk equal their verified drafts, whitespace aside. The book's work-tracking references are 851 at `HEAD` and 851 after, so none was added or lost. The opening check passes on the 40 pages.
- [x] **NO REGRESSION** — `cargo test -p reasonbraid-server --lib -- published_proof the_published_protocol_page book_examples` → *"4 passed"*; `cargo test -p reasonbraid-cli --lib -- book_examples` → *"1 passed"* (the tests that read `protocol.md`, `node-channel.md` and `cli-bootstrap-state.md`); `site_operator_cli`'s section *Deployment permissions* is unchanged. `check_glossary.py` OK; `build_book_pages.py --check` OK, 1.70–1.82 s (was 1.35–1.40); `--renderer` → *"605 headings, 0"*; `check_book_links.sh` rc=0; `make book` exit 0; `census_surface_judgement.py --check` rc=0; `check_roadmap_departures.py` OK; the self-tests of the mover, the page builder, the shape census and the coverage census pass. ⚠️ Corrected by `BOOK.9`: `make book` and the renderer ran BEFORE the 25 headings were added, and were not run again before the commit. `BOOK-PAGES`, which computes the same anchors, did run at the commit. The renderer, re-run at `REASONBRAID-DOC-0243` over everything this leaf wrote, gives *"629 headings, 0"*.
- [x] **LOCKSTEP** — 28 chapters and `about.md`, `SUMMARY.md`, the derived `contents.md` and `book-index.md`, `annex-building.md`; `scripts/move_book_sections.py`, `scripts/build_book_pages.py`, `scripts/census_book_coverage.py`, `scripts/check_doctrines.project.sh`, `DOCTRINE_ENFORCEMENT.md`; `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`. `BOOK.9` owns what the drafting agents found the chapters saying against themselves.

### BOOK.7 — One spelling for each word

- Status: `done` — `REASONBRAID-DOC-0244`; opened 2026-10-02 by `BOOK.3`'s census, taken and closed the same day.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): not blocking; a reader-facing inconsistency, owned and scheduled after `BOOK.6`, when the chapters are being rewritten anyway.
- Owns: the book spells *enrollment* 117 times and *enrolment* 50 (the code and its routes say `enroll`), and *journaled* 14 times and *journalled* 3; one spelling each, US English as the code is, quoted text and wire names left as they are, and a check that refuses the other spelling in new text.
- [x] **MEASURED** — in the chapters, the derived pages aside, at `REASONBRAID-DOC-0243`: *enrollment* 130 and *enrolment* 51, *enroll* 31 and *enrol* 3, *enrolls* 5 and *enrols* 5, *journaled* 14 and *journalled* 3. (`BOOK.3`'s 117 and 50 were counted before the annexes; the 178 a first recount gave here included the derived index, and is not the chapters' figure.) Every British form was in the book's own prose: none was in code, and the one in quotation marks, *"re-enrol"* in `errors.md`, is the book's own phrase. The code is not one spelling either: its identifiers and routes are US (`enroll`, `NodeEnrollRequest`), and some of its messages say *enrolment*, for example *"missing field `key_secret`, which a version-5 enrolment requires"*. The book quotes no such message, so no quoted text changes.
- [x] **FIX** — a new tool, `scripts/check_book_spelling.py`. It finds the other spelling in prose only, leaving fenced code, inline code (including a span that wraps a line), link targets and HTML comments alone. `--fix` respells in place, keeping the case, and refuses to change a heading, since that would move its anchor; no heading needed it. It has 5 self-test cases. `--fix` respelled 60 words on 20 pages, and the glossary's alternate-spellings comment for *Enrollment* drops the two British forms by hand. The new `BOOK-SPELLING` gate (0.05 s) runs the check. `TOOLBOX.md` gains the tool and, found while writing it, the two features `BOOK.6.5` and `BOOK.9` added to `move_book_sections.py` and `build_book_pages.py` without saying so there.
- [x] **ADDRESSED (verified)** — recounted the same way after the fix: *enrolment* 51 → 0, *enrol* 3 → 0, *enrols* 5 → 0, *journalled* 3 → 0; *enrollment* +50, *enroll* +2, *enrolls* +5, *journaled* +3. That is the 60 words, plus the comment's two. A planted *enrolment* in `budget.md` is refused by line.
- [x] **NO REGRESSION** — `check_book_spelling.py` OK on 41 pages; `build_book_pages.py --check` OK, its derived pages unchanged; `check_glossary.py` OK; `check_book_links.sh` rc=0; `make book` exit 0; `--renderer` → *"629 headings, 0"* after the last book edit; `cargo test -p reasonbraid-server --lib -- book_capability_table the_documented_export_grant the_documented_import_grant published_proof the_published_protocol_page book_examples` → *"7 passed"*; `cargo test -p reasonbraid-cli --lib -- book_examples` → *"1 passed"*.
- [x] **LOCKSTEP** — 21 book pages (20 respelled, and the glossary); `scripts/check_book_spelling.py`, `scripts/check_doctrines.project.sh`, `DOCTRINE_ENFORCEMENT.md`, `TOOLBOX.md`; `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

### BOOK.8 — The task references inside chapter bodies

- Status: `done` — `REASONBRAID-DOC-0245`; opened 2026-10-02 by `BOOK.6.2`, taken and closed the same day.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): not blocking; a reading question with a traceability cost either way, decided after `BOOK.6`.
- Owns: 845 work-tracking references sit inside chapter sentences (`census_book_shape.py`), mostly provenance tags such as *"the tenant's charter (`SIGNOFF-REPAIR.11.4.7.2.1.5.4.1`)"*. They are how the director and an auditor trace a rule to its evidence, and they are noise to a newcomer. The options: keep them inline; gather each section's into a closing *Where this comes from* line; or move the trail to the annexes with a link. Measure what each would cost and what it would lose, then decide, and if the choice is the director's, ask with the measurements.
- [x] **MEASURED** — `python3 -B scripts/census_book_shape.py --parts`, a mode new in this leaf, with self-test cases for its tag classification (14 pass). By part: *Start here* 0 references; *Using ReasonBraid* 145 (4.0 per thousand words: 75 tags, 70 other); *Governing a site* 113 (3.5: 50, 63); *Running it* 118 (5.3: 65, 53); *Reference* 9 (1.8: 3, 6); *The project* 245 (15.0: 87, 158); *Annexes* 217 (7.2: 72, 145). A *tag* is a parenthesis holding nothing but references, so it could leave its sentence without rewording it. A second route agreed: an ad hoc prose-only classifier, run first, found 193 tags and 191 others in the four product parts, where the census finds 193 and 192; the one between them is inside a code block.
- [x] **DECIDED** — keep them inline (`docs/decisions/2026-10-02_the-book-keeps-its-task-references-inline.md`). The newcomer's path already carries none: *Start here* has none, and every *In short* has none, which `BOOK-PAGES` holds. Gathering per section moves only the 193 tags; the other 192 would each be rewritten by hand, and they are sentences stating rules. A gathered line also no longer says which sentence a leaf backs. Moving the trail to the annexes has the same split, and puts the evidence a link away. Why this is not the director's to choose: their requests were about the reader's path, which is met and held by gates, and keeping the references is the reversible choice. It is reported to them with the numbers. `docs/decisions/2026-10-02_the-book-builds-up.md`'s *answers* line, which said the references *move to the annexes*, now says what was done.
- [x] **NO REGRESSION** — `census_book_shape.py --self-test` → *"14 cases pass"*; its page table unchanged (851 references); `build_book_pages.py --check` OK; `check_glossary.py` OK; `check_book_spelling.py` OK.
- [x] **LOCKSTEP** — `scripts/census_book_shape.py`, `TOOLBOX.md`; `docs/decisions/2026-10-02_the-book-keeps-its-task-references-inline.md`, `docs/decisions/2026-10-02_the-book-builds-up.md`, `docs/decisions/INDEX.md`, the knowledge map; `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

### BOOK.9 — What the chapters say against themselves

- Status: `done` — `REASONBRAID-DOC-0243`; opened 2026-10-02 by `BOOK.6.5`, whose drafting agents read 27 chapters whole and reported ten places where a chapter contradicts itself or the code; taken and closed the same day.
- ⚖️ Bar (`REASONBRAID-DOC-0162`): a statement in the book that the code contradicts is a false claim, a blocking class, so this is taken next, before `BOOK.7`.
- Owns the nine that were checked against the page on 2026-10-02 (line numbers at `REASONBRAID-DOC-0242`):
  1. `evaluation-harness.md:40` *"Every route here admits any **enrolled principal** and nothing more"*, against `:48` *"Every write is a site act"* and `:324`, which says the server *"does not check who the caller is beyond enrolment"*.
  2. `evaluation-harness.md:278` says such scores *"are refused with `400`"*; the example at `:283` says `# 403, audited`.
  3. `policy-lifecycle.md:89` *"The grant requirement begins at publication, not here"*, against `:367`, where an approver cites a grant covering `policy_proposal_approve`.
  4. `policy-lifecycle.md:78`: every route binds the result to the caller's own tenant, against `:139` *"The impact map is the one site-level read"*.
  5. `site-authority.md`: a paragraph splits the capability table, so the `charter_register` and `resolver_register` rows render as loose text, not rows.
  6. `site-authority.md:153` *"403 for all seven operations"*; the HTTP table above it lists eleven routes.
  7. `site-authority.md:411` lists nine site actions; the capability table lists fourteen (`host_place`, `evaluation_record`, `gate_evaluate`, `charter_register` and `resolver_register` are missing).
  8. `governance-charter.md` writes tenant ids as `tnt_…` three times; the code mints `ten_` (`crates/reasonbraid-core/src/id.rs:352`).
  9. `adapter-boundary.md:392` *"Deadline and budget enforcement are the caller's"*, against `:158` *Two bounds on every attempt*, where the supervisor enforces the deadline (`:180` says *the caller's* was the state before that repair).
- Not taken: `roadmap.md` says *"None is built yet"* beside a table of partial pieces. That is consistent: the sentence is about the five requirements, none of which is met, and the table says what exists toward each.
- Each one is decided against the code, which is the truth unless a decision record says otherwise, and the page is corrected in the same commit. Where the class is mechanical, a check is considered: a table split by a paragraph, or an id prefix the code does not mint.
- [x] **REPRODUCED** — each of the nine read on its page and against the code on 2026-10-02. (1) `site_authority/evaluation.rs` takes `evaluation_record` or `gate_evaluate` on every write; only the reads are on enrolment. (2) `tests/evaluation.rs` asserts 400 with an `audit_id` for a gate that compares no case: `SIGNOFF-REPAIR.16` reverted `.8.2.5.3`'s 403. A sweep for the same claim found six code comments still saying 403 (`api.rs`, `site_authority/policies.rs`, four in `tests/evaluation.rs`), which the agents had not reported. (3) `crates/reasonbraid-server/src/lifecycle.rs:808` (at `d381767e`): an approval needs a held grant covering `policy_proposal_approve`. (4) `POST /v1/policies/resolve` admits any enrolled principal and reads the shared library, and the impact map reads by coordinate alone. (5) A three-case probe book built with mdBook rendered the two rows as text: a row glued to prose with no delimiter after it becomes text, while a header and delimiter under prose, or a table after an HTML comment, still render. (6) The table above the sentence lists eleven routes. (7) `Action` has fourteen variants. (8) `id.rs` mints `ten_`, never `tnt_`. (9) `supervisor.rs` enforces the deadline and `MAX_OUTPUT_BYTES`. Also found on the way: the `rb-site` passage sent readers to *Deployment* for the retention sweep, which `BOOK.6.1` had moved to *Evidence: who may read, cite and assess it*.
- [x] **ROOT CAUSE** — nothing held these sentences to the code. Five were made false by a later repair that did not revisit them, and each chapter names that repair itself (1, 2, 3 and 4, 9). Three are a table, a list and a count that grew in the code and not in the book (5, 6, 7): the two new rows went below a paragraph, and the list and the count were never touched. One, (8), is a prefix the code never minted.
- [x] **FIX** — each sentence now says what the code does: (1) reads on enrolment, writes a site act, and the closing caveat names the grant; (2) the example says 400, and the six comments say 400 with an audit id and why; (3) and (4) *Who may call them* names the approval grant, the shared library and the site-level impact map; (5) the two rows join the table; (6) *every route in the table above*; (7) the passage points to the capability table instead of copying it; (8) `ten_`; (9) the adapter enforces neither bound, the supervisor enforces the deadline and the output limit, and the reservation enforces the budget. Two guards were added. `BOOK-PAGES` now refuses a glued row: the rule is the one the probe measured. Its first run caught a false positive, a list item in `cli.md` wrapped at a pipe, so a row must now start and end with `|`. The check has one self-test case covering five shapes, and on `HEAD`'s page it refuses `site-authority.md:68`. The test `site_authority::book_capability_table` holds the table to the `Action` variants, which it takes from the `clap::ValueEnum` derive. On `HEAD`'s page it fails, naming `charter_register` and `resolver_register`. No check is added for id prefixes. A census of the book against every prefix the code mints found `tnt_` the only stranger: `asn_` is minted, and `mark_` is no id. Three sites on one page do not justify a fuzzy matcher as a gate.
- [x] **ADDRESSED (verified)** — `grep -rn "403 since\|— 403,\|as 403\|403 with an audit" crates` → one line, `tests/evaluation.rs:270`, the history note that says the 403 was wrong; the book's only stale 403 was the harness example (a sweep of every `403` in the book). `build_book_pages.py --check` OK with both new checks, on 40 chapters.
- [x] **NO REGRESSION** — `cargo test -p reasonbraid-server --lib -- book_capability_table the_documented_export_grant the_documented_import_grant published_proof the_published_protocol_page book_examples` → *"7 passed"*; `bash scripts/run_pg_tests.sh evaluation site_operator_cli` → *"3 passed"*, *"6 passed"* (the suite whose 400 assertions the chapter now states); `run_pg_tests.sh policy` → *"38 passed"* (its ghost-authority refusal asserts 400 with an `audit_id`, the corrected comments' claim); `cargo fmt --all --check` rc=0; `check_glossary.py` OK; `build_book_pages.py --self-test` → *"27 cases pass"*; `check_book_links.sh` rc=0; `make book` exit 0; `--renderer` → *"629 headings, 0"*, run after the last book edit.
- [x] **LOCKSTEP** — `docs/book/src/evaluation-harness.md`, `policy-lifecycle.md`, `site-authority.md`, `governance-charter.md`, `adapter-boundary.md`, the derived `contents.md` and `book-index.md`; `crates/reasonbraid-server/src/site_authority/mod.rs` (the test), `site_authority/policies.rs`, `api.rs`, `tests/evaluation.rs` (comments); `scripts/build_book_pages.py`, `scripts/check_doctrines.project.sh`, `DOCTRINE_ENFORCEMENT.md`; `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

- ID: `BOOK.10`
  Status: `done` — define agent, peer and worker in the glossary and index.
  Owner: REASONBRAID-DOC-1859, after clean `86da8a7b`.
  Scope: clarify the relationship between a running harness session, the
    enrolled role it can use and the local mailbox connection worker. Explain
    the separate Node Worker usage already documented in the book. This is the
    director's December 5 documentation request during a DBIQNP discussion.
  Acceptance: render the three glossary definitions, index entries and a
    concrete example of a connected peer with an idle agent. Link the existing
    peer directory and worker supervision chapters. Resume the queued UTC
    migration after this documentation commit.

- ID: `BOOK.11`
  Status: `pending` — preserve recency across same-day work-unit prefixes.
  Owner: engineering, after the current publication and queued peer reminders.
  Priority: P3 book change-annex accuracy.
  Reproduction: the December 5 `make book` builds the new glossary entries and
    collects `BOOK.10` at position 25, beyond the recent page's first 20.
    The page starts at `REASONBRAID-REPAIR-1858` and ends at
    `REASONBRAID-REPAIR-1839`. All twenty slots go to same-day repairs because
    `scripts/build_change_views.py` sorts equal dates lexically by the full
    work-unit ID. An earlier `REPAIR` sorts ahead of a later `DOC`.
  Impact: a finished book change can be absent from the recent list on the day
    it lands. Its canonical task record and the updated book chapters remain.
  Acceptance: establish a reliable intra-day order for close events, retain
    compatible ordering for date-only historical records and show the latest
    completed changes across prefixes. Verify the cutoff with a mixed-prefix
    fixture and keep pending-documentation records visible.

- ID: `BOOK.12`
  Status: `done` — documented and rendered the ReasonBraid process topology.
  Owner: engineering, director's 2026-12-11 diagram and lockstep request.
  Reproduction: the deployment diagram ends at a peer session and omits
    models, DSH, host coordination and optional service processes.
  Acceptance: render a readable map of the shared service, enrolled peers,
    native harness and model boundary, managed node, and host coordinator.
    Explain optional processes, local state and rollout limits alongside
    the diagram. Verify the served HTML, SVG and in-book links. Resume
    `PEER-COLLAB.6.6.1.3.3.2.2.2.2` after the documentation commit.

- ID: `BOOK.13`
  Status: `done` — rendered operator, recovery and release processes on the deployment map.
  Owner: engineering, REASONBRAID-DOC-2279 after clean `cb475c363`.
  Reproduction: the process map describes peer-facing runtime services. Its
    own binary table lists the publication, site, journal and release tools
    without drawing their connections. Run `make help` and compare the
    advertised four binaries with the manifest selection from the release ledger.
  Impact: the reader cannot see which operator tools connect to the shared
    stores. Release help describes only the original local and LAN profiles.
  Acceptance: draw each deployment tool, depict its stores, and identify
    build-host processes. Make release help follow manifest scope. Render
    and check the map, links, label geometry and complete binary inventory.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `BOOK.11` | `pending` | Repair the same-day change-annex ordering after publication and peer reminders. |
| 1c | `BOOK.13` | `done` | Every workspace binary appears on the map and in the deployment table. Release help describes the signed manifest. |
| 1b | `BOOK.12` | `done` | The deployment chapter shows the runtime connections and rollout limits. |
| 1a | `BOOK.10` | `done` | The three definitions and the idle Pi example are indexed. |
| — | `BOOK.8` | `done` | ✅ DOC-0245 — the inline task references stay inline: the newcomer's path carries none, and moving them would rewrite 192 rule sentences. The tree is complete. |
| 1a | `BOOK.7` | `done` | ✅ DOC-0244 — one spelling each (*enrollment*, *journaled*), 60 words on 20 pages, held by `BOOK-SPELLING`. |
| 1a | `BOOK.9` | `done` | ✅ DOC-0243 — nine self-contradictions decided against the code; a glued-row check and a capability-table test. |
| 1a | `BOOK.6.5` | `done` | ✅ DOC-0242 — every chapter opens with a plain *In short*, and `BOOK-PAGES` holds them to it; the introduction's project sections to *About this project* and Annex A. |
| 1a | `BOOK.6.4` | `done` | ✅ DOC-0240 — ten node-channel mechanics to Annex E; the tested examples kept. |
| 1a | `BOOK.6.3` | `done` | ✅ DOC-0239 — the review's records to Annex D; its limits stay, three of them newly in the *Deferred* table. A first attempt that took the limits too was refused by `QUALIFICATION-CURRENCY` and reverted. |
| 1a | `BOOK.6.2` | `done` | ✅ DOC-0238 — `authority.md`'s enforcement internals to Annex C by a tracked, self-checking mover; the opening target corrected to `short`. |
| 1a | `BOOK.6.1` | `done` | ✅ DOC-0237 — `deployment.md` separated into the operator chapter, an evidence-rules chapter and two annexes, 2,463 lines conserved; a false *four binaries* corrected. |
| 1a | `BOOK.5` | `done` | ✅ DOC-0236 — six parts in reading order, a *Core ideas* chapter, a reading guide in the introduction. |
| 1a | `BOOK.4` | `done` | ✅ DOC-0235 — a derived *Contents* page and *Index*, the `BOOK-PAGES` gate, every anchored link checked. |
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

## Change record — BOOK.10

- Change record: 2026-12-05 | REASONBRAID-DOC-1859 | Define agent, peer and worker in the book
- Behavior: the glossary and derived index distinguish the agent session, enrolled peer and mailbox worker. The harness reference shows how an idle Pi session can have a connected peer. The glossary also identifies the Node Worker usage.
- Limits: documentation only. The example uses existing mailbox subscription and display behavior.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The glossary defined Agent role but lacked separate Agent, Peer and Worker entries. The index derives entries from the glossary. The December 5 conversation exposed confusion between peer presence and agent state.
- [x] **ADDRESSED** — Add all three definitions and a concrete Pi mailbox example. Link the existing directory, supervision and Worker chapters. Remove duplicate pending labels from the task index for the already completed `BOOK.2.1`, `BOOK.7` and `BOOK.8`.
- [x] **FOCUSED CHECK** — `python3 -B scripts/check_glossary.py` passed with 82 sorted, linked and used terms. An in-memory invocation of the canonical book index generator found exactly one row for each of Agent, Peer and Worker, with links to the correct definition and harness chapter.
- [x] **NO REGRESSION** — `python3 -B scripts/project_env.py make book` passed. The rendered index and harness example link to all three rendered glossary headings. The existing same-day ordering in the separate change annex omits this record and is owned by `BOOK.11`.
- [x] **LOCKSTEP** — The harness example follows the currently documented peer directory, worker supervision and Pi display. It makes no claim about managed agent provisioning.
- Commit: REASONBRAID-DOC-1859 (leaf BOOK.10).

## Change record — BOOK.12

- Change record: 2026-12-11 | REASONBRAID-DOC-2260 | Map ReasonBraid processes, peers, harnesses and models
- Behavior: The deployment chapter maps the shared service, client entry points, optional node and evidence workers, per-role listener, five harnesses, model boundary and macOS workload coordination. The text traces a peer message and a host grant and identifies the state stores and operator binaries. The introduction and harness references link to the map.
- Limits: The map describes the checkout and configured routes. Fleet-wide unattended wake, default watcher activation and autonomous coordination remain pending. The optional upstream MCP listen gateway remains a design contract.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The previous process map reduced the topology to a Kimi-centric mailbox flow and omitted the model boundary, DSH, host coordination and optional processes. The release runbook described four profile binaries as the entire workspace build.
- [x] **ADDRESSED** — Replaced the authored SVG and adjoining explanation. Mapped the two actual per-role `rb` listener processes from `listener_supervisor.rs`, the server and MCP database connections from their binary entry points, the node journal and child adapter, and the macOS host services from the coordinator and launchd entry points. Clarified the four profile binaries in `deploy/README.md`.
- [x] **FOCUSED CHECK** — `python3 -B scripts/project_env.py make book` and a subsequent `mdbook build docs/book` exited 0. The HTML embeds the copied SVG and links to the full-size file. The two inbound chapter links and all referenced rendered fragments resolve. `xmllint --noout docs/book/src/reasonbraid-processes.svg` and `scripts/check_book_links.sh` passed. Chrome displayed the diagram and verified that each box label fits after shortening two labels.
- [x] **LOCKSTEP** — Compared the process and storage connections against the current entry points. `python3 -B scripts/census_release_binaries.py --release-flags` confirmed the shipped selection. Resume late notice custody and recurring coordination under `PEER-COLLAB.6.6.1.3.3.2.2.2.2`.
- Commit: REASONBRAID-DOC-2260 (leaf BOOK.12).

## Change record — BOOK.13

- Change record: 2026-12-12 | REASONBRAID-DOC-2279 | Complete the ReasonBraid process map and align release help
- Behavior: The deployment diagram traces the local service runner and both evidence workers, and maps the site, publication, journal, release, benchmark and developer tools to their roles and stores. The release help describes the actual signed manifest.
- Limits: The map describes implemented paths and retains the native integration and fleet rollout limits in the deployment chapter.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — Runtime connections were drawn, but several binaries were only in the chapter's table. Make help still showed the former four-binary release scope. The four binaries remain the base local and LAN profile selection.
- [x] **ADDRESSED** — Show the additional command processes, complete the binary table and align the help text with the ledger-driven release target.
- [x] **FOCUSED CHECK** — `make help` printed `build workspace binaries and verify the signed release manifest`. `python3 -B scripts/census_release_binaries.py --check` exited 0. An XML and table comparison reported all 12 binaries in both surfaces. Chrome first listed five overlong labels. The corrected render reported `all labels fit` and the complete screenshot was inspected.
- [x] **NO REGRESSION** — `scripts/check_book_links.sh`, `mdbook build docs/book` and `cmp docs/book/src/reasonbraid-processes.svg docs/book/book/reasonbraid-processes.svg` exited 0. The links from the introduction, deployment chapter and harness reference all resolve.
- [x] **LOCKSTEP** — The diagram, explanation, binary reference and Make help reflect the code and release ledger.
- Commit: REASONBRAID-DOC-2279 (leaf BOOK.13).
