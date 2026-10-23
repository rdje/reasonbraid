answers: Why were promoted decision questions absent from the Knowledge Map? Which answers metadata does the map render? How does the map choose its curated subsystem source?

# Decision questions belong in the Knowledge Map

- **Type:** defect repair
- **Date:** 2026-10-23
- **Owner:** DEV-TOOLING.5.2, REASONBRAID-TOOLING-0006
- **Status:** active

The promotion gate accepts decision records gaining an `answers:` field, but the
map's decision loop emitted only filenames. A staged rustdoc/xtask question
therefore passed promotion while leaving the map byte-identical. Decision
questions now appear beside their links, using the same staged-source reader as
promoted knowledge notes. Decision and knowledge record entries remain derived from the index.

The baseline population is437 indexed top-level records:377 decisions and60
knowledge notes, excluding templates and indexes. Decisions contain30 inline
fields,230 front-matter lists with839 one-line questions,27 older prose answers
sections and90 records without answers. The knowledge notes have60 inline
fields. Pinned Git blobs, byte sizes and hashes retain the complete baseline.

The metadata reader accepts nonempty inline fields and contiguous indented
question lists. More deeply indented continuation lines join the preceding
question with a space. A blank line ends a list; a blank line immediately after
an empty field starts a prose section. Missing metadata and prose-only sections
retain filename links. This keeps historical essays out of the orientation map.
The reader consumes each complete source, including large bodies, so stopping
metadata extraction does not cause an early-pipe SIGPIPE under pipefail.

Seven public controls use alternate indexes and virtual staged blobs in this
repository; they preserve the real index and create no other Git repository.
The unchanged test source produces the original exit1/five failures/two passes,
then repaired exit0/seven passes. It covers inline/list fields, continuations,
staged versus working content, missing/prose fields, omitted sources, a large
body and literal shell-looking/backslash text even with Bash echo escapes enabled. Successful fixtures are removed; failures
retain their index, owner receipt and raw streams. The existing seven shell self-checks pass
separately. Bash syntax passes; no Rust or wire behavior changes.

An independent reader binds both actual exits/full raw identities and identical
test definitions, and refuses four copied result faults. Repaired raw1336B SHA256
`ed16e73c5628ae87e54194254667357fbd8fec58d3b444906354356b62d19f2e`.
Final custody: `target/dev_tooling/decision_answers/final_controls/`; initial
source/results remain separately retained in its parent. Final staged-map population and
field coverage are recorded in the owning task before its commit; copied
controls and repeated invocations are separate populations.

## TOOLING-0007 curated source follows the index

DEV-TOOLING.5.3 closes the independently observed curated-input gap. The
subsystem section used a working-file existence check and sed, so unstaged text
could enter a generated commit. Its inclusion and bytes now come from the Git
index, preserving the existing comment stripping and propagating read failures.
A staged source needs no physical working file; an unindexed working source is
omitted. Curated text and decision/knowledge records now share staged ownership.

The public suite adds three cases without changing the prior seven methods.
On identical final tests, the original generator returns suite exit1/three
failures/seven passes; the repaired command returns exit0/ten passes. The cases
cover staged override/comment stripping, a virtual source without a physical
file using this same Git directory, and omission despite a working source.
Alternate indexes, owned worktree scratch and fixture receipts stay within this
repository; the real index remains byte-exact. No other Git repository is created.

Independent verification binds both raw exits, unchanged paired test source and
all ten names; four copied outcome faults refuse. Full1839B repaired raw SHA256
`be05d89c21915245c94fc3376a90b2b469e37b4b1a822b2d685eabbff96fb109`.
Bash syntax and existing seven shell self-checks pass separately. Actual staged
curated/record output validation and book/live/task closure precede commit.
Custody: `target/dev_tooling/curated_index/`. No Rust/schema/wire change.
