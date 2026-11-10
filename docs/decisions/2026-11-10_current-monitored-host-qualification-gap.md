---
answers:
  - Why does the full mailbox TLS diagnostic refuse on this host?
  - Does calibrated macOS 27.0.1 support cover macOS 27.2.1?
  - What must pass before admitting the current monitored host?
---
# Current monitored host requires exact qualification

## Context

R1341's actual fixed full mailbox TLS probe exits1 at monitored admission,
before material child creation. Read-only installed Python/platform observation
reports `darwin-27.2.1-arm64`; `host_profile()` is None and the production set
contains exactly `darwin-27.0-arm64` and `darwin-27.0.1-arm64`.
Evidence: `target/mailbox-native-transport_2026-11-10/native.log`, its receipt
and `host-admission.json`. No OS-update date or historical incident cause is
inferred. Earlier qualified results retain their recorded host/workload scope.

## Decision

The refusal is correct. Keep production admission closed until current native
public CPU/timebase/rusage/footprint/start identity and the eight existing
monitored outcome/cleanup cases pass. Candidate admission may be scoped only to
the exact actual host inside that diagnostic, as in the earlier policy:
`2026-10-26_monitored-host-patch-qualification-gap.md` and
`2026-10-26_exact-macos-patch-monitored-calibration.md`.

P1 owner: `PEER-COLLAB.4.4.6.3.2.4.2.2.2.2.1`, before another monitored-native
success claim or dependent activation. The director's session directive23
requires an explicitly confirmed quiet window for calibration. A proposed
2026-11-10 14:10–14:20 Paris window (13:10–13:20 UTC), at least8GiB available
RAM and no competing builds/VMs/benchmarks, is awaiting confirmation. Recheck
actual host/headroom before starting and release the window when measurements
finish. No other repository or OS installation change is authorized.

## Consequences

R1341 can close its implemented/focused-controls leaf while actual native TLS
qualification remains pending under `.4.4.6.3.2.4.2.2.2.2.2`. Successful
calibration can admit only that exact host and counter/monitored scope; it does
not qualify unrun VM/provider/Node workloads. Actual full mailbox TLS then needs
its own original native run. Source worker/factory/grant, composed/full/remote
verification and four historical causal owners remain separate. No copied
profile label or diagnostic DATA creates current permission or an original owner.
