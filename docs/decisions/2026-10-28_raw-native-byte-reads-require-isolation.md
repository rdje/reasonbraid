---
answers:
  - Does the actual public raw Node readiness receiver import ancillary descriptors?
  - Can replacing Python recv with a direct read syscall repair raw compatibility?
  - Why does compatible raw control need a separate byte-isolation owner?
---
# Raw native byte reads require isolation

Owner: PEER-COLLAB.4.3.2.2.2.4.4.6.4.1; REASONBRAID-REPAIR-0929.

Historical R0929 baseline, before R0934: the actual original public raw Node
endpoint/prepare/Ready API imported the
controlled descriptor accompanying valid readiness bytes on the measured Darwin
host. Ordinary exec inherited it; it remained open after the original controller
and exact sender child were consumed. A byte-only control and known-file observer
calibration exclude a fabricated association. Half-close and full sender exit
did not make the raw receive safe. These are actual historical Rust/API observations, no
longer inference from Python. They establish neither a real worker origin nor
permission to Dispatch, spend, settle or refund.

The historical shared Python reader diagnostic also measured a direct read
syscall under otherwise unchanged preparation and parent-reader flows. It retained the same
native import/inheritance mechanism as recv. A read-versus-recv substitution is
not a compatible safety repair. This conclusion is scoped to the measured host;
no Linux, all-version or general OS claim follows.

Raw framing, anonymous shape and flags on original descriptors do not own
unreported kernel imports. Concurrent Node/worker processes cannot safely use a
global FD census, and marking reported FDs later cannot close the exec race.
The existing quiescent startup ledger is a different boundary: one sole actor,
blocked async signal delivery during receive/accounting and complete actual
import ownership before any bytes are trusted. It cannot simply be moved into
active concurrent parent readers.

Chosen compatible direction: a fixed private byte-isolation helper outside
concurrent parents. Its sole actor owns/refuses/drains all actual imports before
publishing bounded byte results, and never execs after receipt. Parent code must
retain the original endpoint and exact held program/source/builder/child, not
replace a used public endpoint or accept a caller cleanup receipt. Borrowed
reads must preserve exact byte extents without prefetching the next frame;
process-free pair creation stays explicit. Every helper must be consumed on
normal return, cancellation, deadline and refusal, with original first causes
and uncertain wait/read custody retained. Internal process/lifecycle changes
must be documented accurately; no data label becomes Node authority.

Detailed protocol/custody review and coherent implementation owners are under
4.2.1–4.2.4 before raw qualification4.3. The current implementation and scoped
qualification status is below; this direction alone supplies no qualification.
Original managed pipes and native faults remain separately qualified by
R0927–R0928. R0937–R0938 add selected original outer fixture proof; trusted
opt-in retains separate successful serial integration and full gates.

The Node diagnostic never adopts guessed numeric imports or drains a live global
FD table. Each exact isolated test process exits after its own original sender
wait; that OS boundary releases unknown imports but is not a production cleanup
receipt. Controlled Python duplicates are drained only after the actual reader
joins. Commands, measured counts, native statuses and full evidence live once
in docs/tasks/PEER-COLLAB.md, R0929. R0927's raw fixture-finish NotConnected cause
and returned original owner remain distinct evidence, not explained away by raw
Ready success after full peer exit here.

R0930 selects bounded read attempts rather than a continuously reading proxy,
with original cursor and actual cleanup before data return. The concrete roles,
private framing and pending ownership contract are in
`docs/decisions/2026-10-28_raw-isolated-read-contract.md` for current routing status.

R0931 provides the fixed helper/codec; R0932 provides the unselected Python
attempt/borrow/pending foundation. R0934 now selects isolation for the original
public raw Node receiver. Actual byte-only live/half/full-peer-exit positives,
rights refusal, zero Node imports/ordinary exec survivors and original conservative
call custody pass on the selected host. The Node probe now asserts that repaired
behavior; the R0929 logs remain historical evidence of its old defect. Native
NotConnected first causes remain visible, never normalized as a cleanup receipt.
R0935 selects the borrowed attempt in shared Python preparation/watchers and
old raw mains. Focused actual current-consumer rights/exec checks refuse without
parent imports or survivors; exact bytes, original cuts and joined pending
custody have focused controls. Old recv/read probes are now isolated test-only
kernel baselines, with no current-reader association. R0936 completes selected
supported-profile raw/native4.3 with the original API collection and all three
actual old raw mains, positive EOF and preparation/active rights refusal. This
closes raw6.4 and legacy6 within that scope. R0937–R0938 add selected original
outer fixture proof; successful serial integration, full qualification, Linux/
other runtimes and opt-in remain pending.
