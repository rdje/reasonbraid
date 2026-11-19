---
answers:
  - Why did rotation crash on a ledger with only one dated entry?
  - Can a status page with zero dated records still pass its check?
  - How does rotation refuse when no safe historical cut exists?
---
# Small ledgers refuse unsafe rotation

- Owner: `PEER-COLLAB.4.3.2.2.2.3.21.2`.
- Work unit: `REASONBRAID-REPAIR-0736`.
- Status: qualified bounded rotation repair.
- Base: `9ff1a01019ed2430cfda1c43da74cacbc455fab9`.

## Root cause and measured baseline

The rotation planner retains the newest dated entry. Its loop retires older
entries while n is below entry_count minus one. With zero or one entry, the
loop never executes, n remains zero, and entries[entry_count] raises IndexError.
This is a degenerate plan boundary, separate from permanent-status preservation.

Before production mutation, the ordinary controls ran against the named
unchanged script:13 tests,10 IndexError subcase errors and no assertion failures.
Four public zero/one plan/apply cases and six three-ledger primitive cases error;
the eleven pre-existing controls pass. Complete baseline output and two frozen
source identities were saved before detailed interpretation.

## Resulting behavior

The planner now refuses before indexing when fewer than two dated records exist.
Both public plan and apply translate this into exit1 without writing:

```text
LEDGER-ROTATION: REFUSED: rotation requires at least two dated records to preserve the newest entry
```

Direct apply has the same guarded refusal. A valid small Current status page
with sufficient headroom still passes check; it does not need dated history to
be a useful current page. A rotation cannot remove its only/newest dated entry
just to make room. Multi-record retirement, thresholds, derived runway, ordinal
chain and permanent-section comparison keep their existing contracts.

## Qualification and limits

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover -s scripts/tests -p test_rotate_changelog.py
python3 -B scripts/rotate_changelog.py --self-test
python3 -B scripts/check_script_controls.py
```

All13 controls and44 self-controls pass; staged SCRIPT-CONTROLS derives and
passes the one relevant test module. Zero/one cases refuse at public plan,
public apply and direct apply without changing any input bytes; each of the
three ledger primitives raises the precise ValueError. Valid small status
checks and normal multi-record rotation/complete reconstruction pass.

Source/test identities match before full captures. Isolated test files stay
on the repository volume; unit history is mocked, and no other Git repository
is created or modified. This does not qualify a real new Git rotation or prove
the truth of progress values. The whole5279B standing section is unchanged;
G6/G7/G8 and Rust/provider qualification are unchanged.

Master: `target/peer_ledger_small_proof.json`. Original complete baseline:
`target/peer_ledger_small_baseline_saved.log`.
Its9945B SHA-256 is `da77b0bc3ab13873581ff9a62633bb2334a8aa5fba7a8cdd665ee3a38bcf1f56`.

The snapshot guard is qualified by R0735, and this record closes its remaining
small-record boundary. The next separate P1 owner is public foreign TenantAdmin
reachability `.20.1`; no privileged effect is inferred from this workflow repair.

## Follow-up — final target refusal, November19

R1453 (`PEER-COLLAB.4.4.6.4.3.4.3.4.5.4.3.1.1`) also refuses a multi-record
rotation when the actual rendered result misses its derived runway target.
The source remains unchanged. That task record owns the focused checks; exact
preview/cut selection follows separately. The R0736 boundary results remain
historical.

R1454 (`PEER-COLLAB.4.4.6.4.3.4.3.4.5.4.3.1.2`) completes exact preview and
cut selection using the rendered new notice. Both public entries refuse when
no cut can meet the derived target while preserving the newest record; the
source, old-notice and permanent-section guards remain enforced.
