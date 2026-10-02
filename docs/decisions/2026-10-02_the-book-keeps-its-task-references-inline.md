# The book keeps its task references in the chapter bodies; a newcomer's path carries none (`BOOK.8`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `BOOK.8`
- **Work unit:** `REASONBRAID-DOC-0245`
- **Date:** 2026-10-02

## The decision

The references to this project's own work tracking that sit inside chapter
bodies, such as *"the tenant's charter (`SIGNOFF-REPAIR.11.4.7.2.1.5.4.1`)"*,
stay where they are. A newcomer meets none of them. The *Start here* part holds
none, and every chapter opens with an *In short* that holds none, which
`BOOK-PAGES` enforces. The detail starts after one heading, and the references
are in the detail.

## Measured

`python3 -B scripts/census_book_shape.py --parts`, at `65d11c92` with this
leaf's census change. A *tag* is a parenthesis holding nothing but references,
roadmap sections and connective words, so it could leave its sentence without
rewording it. *Other* counts a reference the sentence is built around, such as
*"`SIGNOFF-REPAIR.16` split the two"*, or one inside code.

| part | words | refs | refs per 1,000 words | tags | other |
| --- | --- | --- | --- | --- | --- |
| Start here | 1,609 | 0 | 0.0 | 0 | 0 |
| Using ReasonBraid | 36,385 | 145 | 4.0 | 75 | 70 |
| Governing a site | 32,184 | 113 | 3.5 | 50 | 63 |
| Running it | 22,197 | 118 | 5.3 | 65 | 53 |
| Reference | 5,064 | 9 | 1.8 | 3 | 6 |
| The project | 16,282 | 245 | 15.0 | 87 | 158 |
| Annexes | 30,159 | 217 | 7.2 | 72 | 145 |

A second route gave the same split: an ad hoc classifier over prose only, written
before the census mode, found 193 tags and 191 others in the four product parts.
The census finds 193 and 192; the one between them is a reference inside a code block.

## The three options, priced

- **Keep them inline.** A reader of a chapter's detail meets 1.8 to 5.3 references
  per thousand words in the product parts. Nothing is lost.
- **Gather each section's into a closing *Where this comes from* line.** Only the
  tags move mechanically: 193 in the four product parts. The other 192 are part
  of their sentences, so each would be rewritten by hand, and those sentences
  state rules. A gathered line also no longer says which sentence a leaf backs,
  so an auditor checking one claim gets a list of candidates.
- **Move the trail to the annexes.** The split is the same, and the evidence ends
  up a link further from its claim.

In *The project* (15.0 per thousand words) and the annexes (7.2) the references
are the content: a repair record, a qualification table, a fixture's history.
That is where the trail is meant to be, and where `BOOK.6` already moved the
technical histories.

## Why this is decided here, not asked

The director's requests concern the reader's path: build up for newcomers, and
do not bore experts. Both are now met by structure that `BOOK.5` and `BOOK.6`
built and two gates hold: a *Start here* part with no reference, and a plain
*In short* on every chapter, with the detail one heading below. What remains is
a trade between a few references per thousand words in the detail and the
traceability the director uses to audit. Keeping them changes nothing, so it is
the reversible choice. It is reported to the director with these numbers, and
reopened if they want the other trade.

## How to apply

- New chapter text keeps citing its leaf inline, as before, and never in an
  *In short*: `BOOK-PAGES` refuses that.
- Re-measure with `--parts` before reopening this; a part whose density climbs
  is the signal.

## answers:

- **Why keep task ids in a book meant for newcomers?** A newcomer's path (the
  *Start here* part and every *In short*) carries none. The ids are in the detail,
  where they tie each rule to its evidence, and half of them are part of the
  sentence stating the rule.
