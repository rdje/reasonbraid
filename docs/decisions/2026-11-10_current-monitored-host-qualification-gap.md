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

P1 owner: `PEER-COLLAB.4.4.6.3.2.4.2.2.2.2.1`, R1342. The director explicitly
confirmed trying now on2026-11-10. Fresh native RAM/load admission was sufficient
for the bounded serial attempt; competing builds were observed, so no idle-host
or peak-memory claim is made. The quiet window was released immediately after
measurements completed. No other repository or OS installation change occurred.

## Resolution on the exact current host

Actual public counters and all eight fixed monitored cases pass on27.2.1 before
production admission changes. The candidate runner permits only that actual
profile inside the existing diagnostic and retains actual children/private work/
empty cache lookup through cleanup; the production predicate and calibrated set
are unchanged before/after the run. All nine children are reaped with closed
pipes. Exact27.2.1 is added only afterward, with focused old/new/unknown-profile
controls. Native evidence and the initial failed calibration/startup root cause
are recorded once under R1342 in `docs/tasks/PEER-COLLAB.md`.

The initial failure came from parent diagnostic imports preceding the short
worker workload. Fixed worker dispatch now precedes those imports. The same
0.2s CPU guard,0.15s deadline/cancel, footprint/output limits, observed outcomes,
marker and SIGKILL acceptance remain; no threshold is widened to get a pass.

## Consequences

R1341 can close its implemented/focused-controls leaf while actual native TLS
qualification remains pending under `.4.4.6.3.2.4.2.2.2.2.2`. Successful
calibration admits only that exact host and counter/monitored scope; it does
not qualify unrun VM/provider/Node workloads. R1343 subsequently runs the unchanged
full mailbox TLS diagnostic under the actual qualified guard: complete input/
raw request/full response and all three child/input/fixture cleanup scopes pass.
That fixed synthetic transport evidence is recorded once in its own leaf; it
does not close original source/Node/VM/paid qualification. Source worker/factory/grant, composed/full/remote
verification and four historical causal owners remain separate. No copied
profile label or diagnostic DATA creates current permission or an original owner.
