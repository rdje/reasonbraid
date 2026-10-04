# Failed results do not prove zero token use

- **Type:** `decision` + defect ownership
- **Date:** `2026-10-04`
- **Status:** `active` — local repair verified; central failure settlement is next
- **Owner / source:** `PEER-COLLAB.4.3.2.2.2.3.6.1`, REPAIR-0718;
  current SDK1, supervisor and budget source contracts

## The fact / decision

A definitive failed result is not proof of zero resource consumption. SDK1's
`AttemptEvent::FailedKnown` and lookup `AttemptResult::FailedKnown` contain a
reason, not measured usage. Retain the failure verdict and its journal evidence;
charge unmeasured metered tokens conservatively at the reservation.

## Why

Both failure arms in `crates/reasonbraid-node/src/supervisor.rs` settle with
`BudgetDimensions::attempt_usage(None, None, elapsed)` without applying
`unknown_charged_at`. LocalBudget subtracts the hold, then adds those dimensions,
leaving previously metered token consumption at zero. The old
`a_known_failure_charges_no_tokens` control explicitly required this behavior.

Failure can follow emitted output: the supervisor's own output bound returns
FailedKnown, Codex returns it for a nonzero exit code or oversized event, and
Claude returns it for an error result. These are failure facts, not independent
zero-billing evidence. This finding measures repository settlement behavior;
no live provider billing, monetary price or charge has been observed.

`ROADMAP.md` §14.6 requires releasing only amounts not potentially consumed;
ADR-013 preserves unknown-or-measured accounting. The SDK/wire version and retry
rules do not need to change to repair the local charge.

## Verification and remaining ownership

Three controls run the actual supervisor and SQLite journal with a 5,000-token
hold: direct failure after output, lost response followed by proven failed
lookup, and locally enforced output overflow. They require failure to stay a
failure, unknown usage to remain unknown, one dispatch, measured elapsed time,
and rejection of further token borrowing. The unchanged-code baseline consumed
rc101: 0 passed/3 failed/0 ignored/6 filtered, every case charged `(0,0)` against
expected `(5000,5000)`. Its original inputs match the retained baseline pins.
The 2448-byte log has SHA256
`6c3a88fd81fc8c4ed41b83481ca7a2c3959e5324c9c9af737635504aee20f0da`.
Three failed private SQLite fixtures remain retained under `target/journal-tests/`.

The repair shares `dispatched_charge` between completion and both failed-result
paths, passing no usage receipt for failures. A separate pre-dispatch refusal
control proves its unused hold is released. The core arithmetic behavior
is unchanged; its false failure/no-charge rustdoc is corrected. Strict
`cargo clippy -p reasonbraid-node -p reasonbraid-core --all-targets --locked
-- -D warnings` consumed0 in6m58s. Formatting/book/pages/path checks pass.
`cargo test -p reasonbraid-node -p reasonbraid-core --locked --no-fail-fast`
consumed0:248 passed/0 failed across26 result blocks. All10 budget controls pass,
including the three failed-charge regressions, pre-dispatch release, measured
completion and ambiguous hold retention. Bounds8/fake8, worker delivery/retry,
identity and schema validation pass. Final source/book/contract/Cargo pins match
`target/peer_harness_failed_charge_compile_inputs.json` after runtime completion.

Five entries are default-ignored: the manual schema writer, illustrative fixture
doctest, identity publication child entry, and two paid live-provider controls.
The child entry is exercised by the active crash-boundary controller, which
passes; the writer/example are not qualification claims. Paid live controls are
unrun and owned by `.4.3.4`, requiring separate real credential/spend authority.

The final24441-byte test log's SHA256 is
`f169db9e243548f929ceda2edb0020c154623e2f26eef110a559c2adb5175053`;
strict394-byte lint log's SHA256 is
`0b4c2ebc38006419ef31649b2f61bce50661a16b0071583a02a87b5eb13f3e90`.
Original19234-byte baseline test source is reconstructed by removing only the
later pre-dispatch control from the final module, then verified against the hash
captured before mutation: `44909c716938bfac19b6eddee8013e1ef5070eeacb7cb10676c9e5fe6a005499`.
Its retained copy and three failed fixtures/eight regular files are pinned in
the final proof under `target/peer_harness_failed_charge_`; raw diagnostics are
not checked into Git. No SDK1 wire change, provider pricing or billing claim.

Compiler startup took19m00s; the three tests themselves ran in0.08s after a native
startup wait. A consumed read-only Rust process sample locates84 samples in
`dlopen`/segment mapping/`fcntl`. It does not establish the exact kernel cause;
no build restart or security-policy bypass was used. The 87397-byte sample's
SHA256 is `d3db1db7e4a06d1d0ae56a25b808d08391e0481b321716bf95607945582450b2`.
Both baseline and sample command outcomes were consumed before source mutation.

Central ordinary failure delivery/settlement is separately owned at
`PEER-COLLAB.4.3.2.2.2.3.6.2`, next before host response admission. An authorized
operator's explicit zero-charge adjudication is a distinct decision; this
repair does not infer that decision from a reason-only adapter event.
