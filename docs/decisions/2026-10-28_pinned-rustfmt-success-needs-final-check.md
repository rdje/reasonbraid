---
answers:
  - Why can the pinned rustfmt return success but fail its own next check?
  - How is the serial launch test formatting discrepancy reproduced?
  - Which owner mitigates and follows the formatter finding?
---
# Pinned rustfmt success still needs the final check

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.2.2.5.2.2; R0955 local mitigation.
Post-feature recheck: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.2.2.6.1, R0988, completed.
Unresolved upstream follow-up: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.2.2.6.5, priority P2,
deferred until a proposed toolchain update or candidate upstream fix evaluation.

## Observed boundary

The repository-pinned native rustfmt reports
`rustfmt 1.9.0-stable (88d9e12ae1 2026-08-18)`, with rustc1.98.0.
Formatting the new nested serial-launch test exited0. The normal commit hook's
unchanged formatting check refused that output; no commit was accepted.
An isolated copy with the same binary and edition reproduces format0/check1,
then format0/check0, then an unchanged third pass/check0. The smaller input
below retains that result; removing the surrounding loop did not reproduce it.
This measures a non-fixed-point output for this input, not an internal formatter
algorithm diagnosis or a claim about other versions or every Rust input.

## Retained formatting input

This is parser input for rustfmt, not a compiling program or Node fixture. Its
unresolved names deliberately carry no original Node/child authority. Copy only
the following Rust block into a new repository-local target directory as
`probe.rs`, then run `rustfmt --edition 2021 <relative-path>` and
`rustfmt --edition 2021 --check <relative-path>`. Preserve each actual exit code;
repeat the format/check pair to observe convergence with the pinned binary.
No source/toolchain upgrade, off-volume workspace or external repository write
is needed.

```rust
async fn main() {
    for case in ["missing", "mismatch", "zero", "closed"] {
        let worker =
            if case == "missing" {
                // Returning from launch consumed this actual fixed main's causal
                // preface and published strict preparation on original data pipes.
                let worker = launched.unwrap();
                assert!(worker.environment().is_some());
                assert!(worker.receive_ready().is_err());
                assert!(worker.grant_execution().await.is_err());
                assert!(worker.execution_grant_attempted());
                assert!(!worker.execution_grant_published());
                let error = worker.reserve_producer_input().await.unwrap_err();
                assert!(std::ptr::eq(error.worker(), &worker));
                assert!(matches!(
                    error,
                    reasonbraid_node::GuestProducerReserveError::BeforeReserve(..)
                ));
                drop(error);
                worker
            } else {
                let (error, worker) = launched.unwrap_err().into_parts();
                if case == "closed" {
                    assert_eq!(error.kind(), std::io::ErrorKind::Other);
                    assert!(matches!(
                        error.get_ref().and_then(|cause| cause.downcast_ref::<reasonbraid_node::HostBudgetError>()),
                        Some(reasonbraid_node::HostBudgetError::Refused(
                            "host budget scope is closed"
                        ))
                    ));
                } else {
                    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
                }
                if case == "mismatch" {
                    assert!(worker.environment().is_none());
                }
                assert!(!worker.execution_grant_attempted());
                worker
            };
    }
}

```

## Local correction and limits

R0955 gives the typed error downcast a separate local binding before its
assertion. The assertion still checks the same original closed-scope cause.
Final cargo formatting check is mandatory under COMMIT.md; a successful editing
command alone never replaces it. No automatic repeated-format loop or hook
waiver is introduced. Actual check/receipt evidence lives once in R0955's task
record; native full-file and reduced reproductions remain under
`target/serial_original_launch_2026-10-28/format-*`.

The project input is mitigated, not the external formatter implementation.
The follow-up owns rechecking this retained counterexample during the later
qualified toolchain gate. It grants no authority to modify another repository
or silently change the pinned toolchain, and does not interrupt feature work.

## Post-feature recheck on 2026-10-29

R0988 re-extracts the exact retained parser block with rustc1.98.0 and
rustfmt1.9.0-stable, both build88d9e12ae/2026-08-18. The first format exits0 but
its immediate check exits1. A second format/check pair exits0/0; the third exits
0/0 without changing bytes. The final project cargo formatting check exits0.
Original and each formatted snapshot plus native command receipts are retained
at `target/pinned_rustfmt_recheck_2026-10-29/check-1/`; detailed evidence lives
once in R0988's owning record.

This completes the scheduled post-feature recheck, not an upstream repair.
The mitigated project input and mandatory final check remain. Deferred6.5 above
owns candidate-version evaluation and closure of the external counterexample;
no automatic format-until-green loop, pin change or external write is authorized
by this result. The parser probe is never compiled and grants no Node/child
capability. The result applies to this input and binary, not all Rust programs.
