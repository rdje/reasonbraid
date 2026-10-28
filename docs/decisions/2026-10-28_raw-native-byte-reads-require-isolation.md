---
answers:
  - Does the actual public raw Node readiness receiver import ancillary descriptors?
  - Can replacing Python recv with a direct read syscall repair raw compatibility?
  - Why does compatible raw control need a separate byte-isolation owner?
---
# Raw native byte reads require isolation

Owner: PEER-COLLAB.4.3.2.2.2.4.4.6.4.1; REASONBRAID-REPAIR-0929.

The actual original public raw Node endpoint/prepare/Ready API imports the
controlled descriptor accompanying valid readiness bytes on the measured Darwin
host. Ordinary exec inherits it; it remains open after the original controller
and exact sender child are consumed. A byte-only control and known-file observer
calibration exclude a fabricated association. Half-close and full sender exit
do not make the raw receive safe. These are actual Rust/API observations, no
longer inference from Python. They establish neither a real worker origin nor
permission to Dispatch, spend, settle or refund.

The shared Python reader diagnostic also measures a direct read syscall under
otherwise unchanged preparation and parent-reader flows. It retains the same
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
4.2.1–4.2.4 before raw qualification4.3. This record selects the direction, not
an implemented or fully verified relay. Original managed pipes and native faults
remain separately qualified by R0927–R0928. No qualified raw use or trusted
opt-in follows while this P1 remains open.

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
`docs/decisions/2026-10-28_raw-isolated-read-contract.md`; original routing remains unimplemented.

R0931 now provides the unselected fixed helper and private codec with focused
native import/refusal/drain checks. R0932 adds the unselected Python original
attempt/caller-cut/flag-restoration/pending foundation. Original Node/Python
routing and raw qualification remain pending; the public raw APIs are
still unsafe. Current implementation boundaries live in the R0930 contract.
