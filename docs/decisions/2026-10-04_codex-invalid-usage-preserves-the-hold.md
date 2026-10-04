---
answers:
  - Can negative reasoning tokens reduce the charge for completed output?
  - What happens when a Codex token sum exceeds the SDK representation?
  - Does Exact confidence supply an unknown usage dimension?
---
# Codex invalid usage preserves the hold

- **Type:** `defect + repair + public normalizer qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.1`, REPAIR-0715.
- **Status:** repair verified; invalid/overflowing dimensions stay unknown, valid CLI mapping preserved.

## Measured defect and accounting consequence

Targeted recovery of the existing adapter/supervisor/SDK budget contract found
unchecked signed arithmetic in `crates/reasonbraid-adapter/src/codex.rs`.
Four new controls call the actual public `Adapter::normalize_usage`, without
launching Codex or contacting a provider. Against unchanged implementation,
five selected tests report two passed/three failed, exit101:

| Receipt | Actual before repair | Required result |
| --- | --- | --- |
| input/output -1 | input `Some(-1)` | unsupported dimensions unknown |
| input12/output10/reasoning -5 | output `Some(5)` | output unknown, input12 retained |
| input12/output `i64::MAX`/reasoning1 | debug panic at codex.rs:216, add overflow | output unknown, input12 retained |

The first failure in each test stops that test. These are the three observed
baseline failures, not a claim that every malformed table row ran before repair.
The source also defaulted present noninteger/null reasoning to zero via
`unwrap_or(0)`. A smaller positive output from negative reasoning survives the
supervisor's nonnegative conversion and can return part of a token hold without
measurement. Invalid dimensions must instead stay unknown, which the existing
`completed_charge`/`unknown_charged_at` contract charges at their reservation.
A panic interrupts normalization; no release-build execution or live underbilling
was measured here.

## Repair and valid mapping

Accept only whole nonnegative counts representable as i64. Absence of the CLI's
extra `reasoning_output_tokens` leaves the reported output count intact; a
present invalid extra count makes output unknown. Use `checked_add` for the
existing CLI extra-reasoning mapping. Overflow never wraps, panics, clamps or
becomes zero. Input is independent and remains known when output is invalid.
Known dimensions retain Exact confidence; that flag supplies no unknown value.
Money remains unknown because this CLI mapping reports no monetary receipt.

Controls cover negative/wrong-type/float/too-large unsigned counts, invalid
negative/Boolean/float/string/null reasoning, overflowing output, exact maximum
valid addition, maximum counts without extra reasoning, measured zeros and
partial receipts. Existing100 input/10 output/5 extra reasoning still maps to
100/15. SDK_VERSION1 and its types stay unchanged: this repairs unsupported
inputs under the existing unknown-dimension contract. It does not establish a
new real-provider receipt mapping or a production/guest accounting authority.
Responses API output-detail semantics require their own host mapping.

## Retained verification

Baseline command:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-adapter --test codex_adapter normalize_usage --locked
```

Retained `target/peer_harness_usage_normalize_first.log`, SHA `205570c37edf2fc0153c5b1a7ad432d0d98ce9ed9ade458cbfb4c7ff5d2781bf`.
Its compile took25m51s. CPU-flat compiler counters and a consumed public Apple
sample independently locate the wait at procedural-macro `dlopen`/segment
mapping/`__fcntl`; this supports TOOLBOX's validation-queue diagnosis. The test
binary then waits before first CPU execution. No restart, OS policy bypass,
off-volume output or foreign repository write. Sample text/log are retained as
`target/peer_harness_usage_compiler_sample.txt`/`.log`; sample SHA
`e7bb9cf63cf11a23b9303c05e0a550c71253b2caa574be31b172e02489266d02`.

Final identical offline adapter suite with native process-observation permission
is consumed rc0:90 passed/zero failed/zero ignored across eleven result blocks,
including20 Codex tests and all five normalizer controls. Strict adapter lint
(`cargo clippy -p reasonbraid-adapter --all-targets --locked -- -D warnings`),
formatting/book/derived pages/docpaths pass. No live provider dispatch.

The first full run is retained:85 passed/five lifecycle `ps` invocations denied
by the sandbox/zero ignored, rc101. All five normalizer controls already passed.
Keep unchanged assertions and rerun with appropriate native observation access,
not a product-code change or a skipped lifecycle check. The complete10521B
initial log is moved byte-identically on this volume to
`target/peer_harness_usage_adapter_tests_first.log`, SHA
`d11dbfdcd6d7356cb0e66f3cad00f23c75d2c0b7450c83572700fb82a493e843`.
Native rerun compilation34.68s; two adapter tests embed the current book via
`include_str!`, so their current documentation inputs are also exercised.

Final log `target/peer_harness_usage_adapter_tests_final.log`, SHA `fec24ca1bf3b4faac2756dd2cf4064f586b048efc7b087297687df22799c6281`.
Strict lint log `target/peer_harness_usage_clippy_final.log`, SHA `1a2d6874b58abb8e8b9cd281d8ce1925c636d12b284fe345e38f4881f5232d99`.
Formatting/book logs and frozen Rust/book source hashes are retained in
`target/peer_harness_usage_final_proof.json`.

The native passing run also exposes redundant test cleanup: an unconditional
external `kill -9` addresses recorded PIDs after successful cancellation and
prints No such process. Source confirms the path in codex_adapter.rs. No actual
foreign-process signal is demonstrated, but numeric identity after termination
is not owned child lifecycle. `.4.3.2.2.2.3.5` owns its repair next, including
mirrored tests, safe bounded cleanup and preserved termination/reaping controls.

After that repair, host response ID/usage/completed admission remains owned by
`.4.3.2.2.2.3.2`,
then authorized aggregate accounting/journal and actual fixture integration.
Real operator credentials/spend permission and G6/G7 remain outstanding.
