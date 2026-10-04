---
answers:
  - How can a failed lifecycle test stop its stub without signalling a stale PID?
  - Why does the lifetime guard hold both ends of a private FIFO?
  - Does the test guard qualify adapter or production process containment?
---
# Test lifetime pipes own failure cleanup

- **Type:** `test machinery + actual native qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.5.1`, REPAIR-0716.
- **Status:** native pipe and three actual Rust closure/Drop controls qualified; full offline suite passes.

## Why an independent endpoint is needed

REPAIR-0715 exposes external numeric-PID signals in lifecycle controls after
cancellation. Their existing abandonment stubs busy-loop forever. Removing a
fallback without independent cleanup could strand a failing test's process.
No actual signal to a foreign process is observed. Adoption and removal remain
owned by `.4.3.2.2.2.3.5.2`; introducing this guard alone does not repair those
legacy paths.

The opt-in `guard-abandon:` prompt carries a runtime-derived private FIFO path.
The test holds a read/write endpoint. The stub opens its read end before emitting
its PID and then blocks in its own shell builtin `read`, without a helper child.
Closing the test's endpoint gives EOF and the stub emits `guard:eof` then exits.
There is no time-based natural success that could mask failed cancellation.
Recorded PIDs are for read-only observation, never the guard's signal target.

The helper in `crates/reasonbraid-adapter/tests/conformance/lifetime.rs` uses
core's existing Fixture guard through a test-only dev feature. It checks the
runtime repository target and private family directory are real directories on
the repository volume, mode0700/owner, and not another Git repository. An
exclusively created fixture contains a mode0600 single-link FIFO created through
installed public `mkfifo`. A held descriptor is compared to the named inode and
closes before Fixture cleanup. Successful fixtures remove themselves; panic
fixtures retain their diagnostics. Static stub OnceLock creation remains
write-before-spawn; no existing script is rewritten while executing.

This assumes the trusted test environment; it is not a claim against privileged
host namespace mutation. No new package, core visibility change, production
adapter behavior or SDK version change. The shared core feature is enabled
through adapter dev-dependencies, matching the node's established pattern.

## Actual native qualification

Linux documents read/write FIFO open behavior, while POSIX leaves it undefined.
The local Darwin behavior is measured separately. This mechanism is qualified
for those test profiles; an actual Linux test result remains the remote gate's
job. [Linux fifo(7)](https://man7.org/linux/man-pages/man7/fifo.7.html).

The bounded native probe first runs an actual blocking RDWR/CLOEXEC FIFO open
and close. A second actual shell opens read FD3, publishes a ready marker, and
waits. The controller closes the held endpoint only after that marker. The shell
reports EOF and exits0. FIFO device/inode/mode/link count stay unchanged; both
monitored children/groups, descriptor and controller are consumed. Shell
operations use builtins; lifetime peak, process-tree metering and hard realtime
limits remain unqualified. No provider or VM starts.

Private receipt:
`target/harness-gateway-probes/lifetime-pipe/2b0d510ea6474b3392b50ac0b6438659/native-receipt.json`,
2479 bytes, SHA256 `9363ac0af0b1a95576eca3c3ae237c2a45c1379040fe94a13b0dd354e1bac4b5`.
The actual probe and coarse output/stderr are retained under
`target/peer_harness_lifetime_native_probe.py` and
`target/peer_harness_lifetime_native_v3.json`/`.stderr`; final stderr is empty.

Two prototype invocation failures are retained rather than hidden: the first
omitted the flat scripts import path and failed before a child or fixture; v2
used nonexistent store.atomic_json only after both children and EOF assertions
succeeded. The corrected probe uses public Directory.create_file. First strict
lint also failed E0432 because adapter tests lacked core's test-support feature;
its complete950B log remains `target/peer_harness_lifetime_clippy_first.log`,
SHA256 `ea7d9b06c21ee2a4e93ca54a5adfdf3e636a917221d1b245244cddc021a3d787`.
These are invocation/compile repairs, not permission to weaken lifecycle checks.

## Rust qualification and follow-up

Three new offline controls observe the stub live with the endpoint held, close
or drop the endpoint while the adapter handle remains live, then require the
EOF event, stream end and actual reaping.
All three controls pass in the consumed actual native-observation suite:93
passed/zero failed/zero ignored across eleven result blocks, including14 Claude
and22 Codex tests. Successful lifetime fixtures are removed; the mode0700
family directory is empty. Legacy shared-operation cleanup still emits No such
process and remains unfixed here.

Commands:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-adapter --locked --no-fail-fast
python3 -B scripts/project_env.py cargo clippy -p reasonbraid-adapter --all-targets --locked -- -D warnings
python3 -B scripts/project_env.py cargo fmt --all -- --check
```

All consumed rc0; full tests use native process-observation permission without
weakened assertions. Final8542B test log
`target/peer_harness_lifetime_adapter_tests_final.log`, SHA256
`2449e7fc10afb270dff8ba51843d2e5b2078cc85ed9b9ce597d28fc13a695b76`.
Strict lint289B log `target/peer_harness_lifetime_clippy_final.log`, SHA256
`4ee49d0de05047c454eeb6e0954f2e3a7f1e9637bd5775063de7d7fc65f630c6`.
Final book render/derived-page checks pass. Two book-embedding targets rebuilt against final prose and pass10 tests,
rc0; log `target/peer_harness_lifetime_book_bindings_final.log`, SHA256
`fa1434298850b8cbbda43a26f1d11e525f33dbb12f0538be1f76fb798c915baf`.
Full-suite compilation inputs and final source/log pins are retained separately
in `target/peer_harness_lifetime_compile_inputs.json` and
`target/peer_harness_lifetime_final_proof.json`.

The development-note ledger check found only722B of runway against a derived
1256B p90 entry. Its owned lossless29th rotation retires32 records through the
Git predecessor, keeps74 and leaves63214B before the short rotation note. The
unchanged threshold and final runway check pass. The active task index also
removes obsolete future clauses for already-completed TLS/images; exact history
remains in the task tree and canonical records.

After qualification, adopt this guard in both abandoned-handle tests and the
shared-operation test, remove all three external PID signal blocks, preserve
actual independent cancellation and verify failure cleanup. Then resume actual
host response ID/usage/completed admission `.4.3.2.2.2.3.2` and its accounting
owners. No production spend authorization, guest accounting authority or G6/G7
promotion follows from this test helper.
