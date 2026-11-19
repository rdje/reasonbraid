---
answers:
  - Why did a lossless ledger rotation remove the current status table?
  - How must LIVE_STATUS keep its permanent snapshot when adding dated records?
  - Which checks refuse a misplaced or missing current status section?
---
# Live status is permanent rotation content

- Owner: `PEER-COLLAB.4.3.2.2.2.3.21.1`.
- Work unit: `REASONBRAID-REPAIR-0735`.
- Status: qualified local guard repair; status truth still requires its own evidence.
- Predecessor: `62ac1f2a1c3edf50d2ed3afca2d7a7ac567a6230`.

## Reproduced defect and immediate restoration

R0734's first public `--ledger live-status --apply` returned0 and retired17
records. Its54901B precurrent file contained all16 standing table rows; the
39033B result contained none. The permanent `## Current status` section had
moved below dated entries into the retired suffix. The tool validated retired
headings against Git, so complete historical reconstruction still passed while
the current status contract failed. Independent row comparison caught this
before commit. R0734 restored the source, moved its complete5279B standing
section byte-exact above every dated entry, and repeated derived rotation.
Both complete original/relocated54901B reconstructions passed; final44312B,
17 retired/59 kept and16 leading rows exact. No threshold was raised.

Original source: `62ac1f2a1c3edf50d2ed3afca2d7a7ac567a6230:scripts/rotate_changelog.py`,
37046B/SHA-256 `59c1434fa72a88bf9189cdbaf02f6218bb5ed6efbef778a8e5fd8dd3ab32d527`.
Original immutable object/reconstruction identities are retained in
`docs/decisions/2026-10-06_close-retains-its-principals-retirement-coordination.md`.

## Repaired contract

LIVE_STATUS requires exactly one Current status section, containing one status
table with its delimiter and area data, before every dated record and rotation
notice. Check, plan and apply refuse a missing, duplicated or misplaced section;
check also refuses a missing file. Apply validates the proposed output and
compares the complete section, including prose and rows, before writing. The
refusal identifies `LEDGER-STATUS`, leaves the file unchanged and does not
consult growth history for malformed source. Add new dated records after the
permanent section. The existing size thresholds, derived p90 runway, predecessor
identity, ordinal chain and other ledgers' contracts are unchanged.

The guard validates placement/presence/preservation. It does not infer that an
area's status is true, certify Git history availability, or replace independent
whole-record/predecessor reconstruction for a real rotation.

## Qualification and falsification

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover -s scripts/tests -p test_rotate_changelog.py
python3 -B scripts/rotate_changelog.py --self-test
python3 -B scripts/check_script_controls.py
python3 -B scripts/rotate_changelog.py --ledger live-status --check
```

All11 focused controls and42 self-controls pass. Staged SCRIPT-CONTROLS derives
and passes the single new test module. Controls use the real full standing
section, isolated project-volume files and mocked history inputs; no other Git
repository is created or changed. Valid rotation preserves every row and the
whole leading section, and reconstructs the complete original fixture. A
candidate that loses the last area row while keeping a valid table refuses on
whole-section inequality before any write. Normal other-ledger plans pass.

The exact54901B misplaced source and39033B table-losing output each refuse in
all three public arms: six exit1 results with unchanged bytes and no history
lookup. Against the previous source, the malformed-layout control produces four
expected failures/zero errors, while the valid rotation control passes. These
are local controlled API qualifications; history inputs in the unit rotation are
mocked, not evidence of a new real Git rotation.

Master: `target/peer_ledger_guard_proof.json`. Full original-control output:
`target/peer_ledger_guard_original_controls_2.log`,4980B/SHA-256
`2f37374ef134be01768848cea9d419e1d75c969b7d6b1656cd71c10191c302a2`.
R0734 raw captures remain protected under their original owner.

Initial failures remain explicit: a shortened old notice made the positive
fixture cross its test threshold on replacement; the fixture now uses a full
notice. The first falsification helper reused mutated input and hit a separate
old single-record IndexError. Each arm now restores its independent original
input. Small zero/one-record plan/apply refusal is owned by `.21.2`, next before
`.20.1`; this repair does not claim that boundary is already fixed. No Rust,
provider, VM, Internet or phase-gate qualification is added.

## Follow-up — small-record boundary closed

R0736 (`PEER-COLLAB.4.3.2.2.2.3.21.2`) qualifies explicit zero/one-record
plan/apply refusals/no writes after a ten-error baseline; all13 controls and44
self-controls pass. Details:
`docs/decisions/2026-10-06_small-ledgers-refuse-unsafe-rotation.md`.
The R0735 measurements above remain historical evidence of the snapshot repair.

## Follow-up — source and target refusals, November19

R1453 (`PEER-COLLAB.4.4.6.4.3.4.3.4.5.4.3.1.1`) adds complete retired-body
and old-notice/newline preservation, final rendered runway refusal and explicit apply
ownership. Legacy tail boundaries are scoped to the actual notice; an edited
retained prefix remains valid. Its canonical task record
holds the actual focused outcomes and limits; the original R0735/R0736 results
above remain historical. Exact preview/cut selection is the next child task.

R1454 (`PEER-COLLAB.4.4.6.4.3.4.3.4.5.4.3.1.2`) closes that child: preview
and apply share the checked rendered candidate and require the same explicit
owner. Its canonical task record owns the focused checks and retained example;
current usage is in the book's build annex.
