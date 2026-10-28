---
answers:
  - How will raw FD/frame compatibility survive safe native socket receipt?
  - How will borrowed reads avoid consuming the next frame?
  - Who owns an isolated raw read through cancellation and uncertain cleanup?
---
# Original raw isolated-read contract

Owner: PEER-COLLAB.4.3.2.2.2.4.4.6.4.2.1; REASONBRAID-REPAIR-0930.
Status: R0934 selects fixed isolation in the original raw Node controller;
R0935 selects the R0932 attempt in shared Python preparation/watchers and all
three old raw mains. Focused native Node and current Python consumer controls
pass. R0936 completes selected supported-profile original raw/native4.3, closing
P1 owner6.4 together with managed6.2–6.3. R0937–R0938 add selected original
outer fixture proof; successful serial integration and broader qualification
remain before opt-in. This is not all-host or full-suite verification.

## Compatibility and scope

Keep public `prepare_control`, one-shot `take_worker_fd`, preparation/readiness
fields and old raw CLI/stdio wire shapes. Pair creation remains process-free.
A raw read may launch a fixed private Python helper; this new local process and
installed-interpreter dependency must be documented. Managed directional-pipe
families keep their current direct pipe I/O and causal clocks.

Wrap an actual borrow of the original raw endpoint, retaining that endpoint and
its creator/call custody. Do not replace a used public endpoint/pair, accept a
caller FD number/program/role selector or turn labels into a new Node permission.
Internal resource borrowing is not a constructor for an admitted call or cleanup
proof. Python's existing borrowed-channel helpers remain data-only; the original
Node holder remains the only owner of its call, limits and subsequent admission.

Select bounded read attempts instead of a continuously reading proxy. Each
attempt reads at most the requested maximum and returns no bytes until its
actual helper is consumed. Thus a borrowed exact read never prefetches the next
frame, and closing a caller's socket after return cannot strand an idle proxy.
A minimum extent permits an exact prefix/body read within one attempt rather
than spawning a process for every trickled byte. Watchers can request a header
or remaining frame minimum within their existing maximum; unarmed readers need
only one byte. These are byte bounds, not commands or spending authority.

## Fixed private roles and framing

The helper is one fixed `-I -B -S` entrypoint with no CLI arguments:

| Slot | Original parent-created role | Helper use |
| --- | --- | --- |
| stdin0 | Borrow of the original anonymous Unix stream | Only native raw receive, in the helper's quiescent sole actor |
| stdout1 | Private result pipe write end | One bounded result frame, never console output |
| stderr2 | Private request/cancel pipe read end | Fixed request and bounded byte extents; later EOF cancels |

No source bridge, SDK input, credential, profile, executable choice, timestamp or
remote deadline enters that request. The parent privately creates distinct
request/result pipes; matching FIFO metadata alone proves no independence or
parent identity. Quiescent fixed-stdio checking precedes adoption/resources.

The request uses `RB-RAW-READ-1` plus newline and two big-endian u32 byte bounds,
`minimum` and `maximum`, with
`1 <= minimum <= maximum <= MAX_FRAME_BYTES+5`. An exact borrowed read uses equal
bounds; a watcher may require header/body progress within its existing maximum. The request writer remains
held; EOF is cancellation, and extra bytes refuse. No public wire field changes.

The result uses `RB-RAW-RESULT-1` plus newline, a fixed status and bounded payload
length. Data/EOF payloads cannot exceed the requested maximum. A data result
must satisfy the minimum; EOF may carry a shorter partial extent, which the
exact-read caller still refuses. Refusal/native-error results contain bounded
ordered diagnostic data, never peer bytes or a claimed cleanup receipt.
The implementation must define and test a complete error encoding that retains
all observed native first causes within the helper's bounded FD/resource limit;
unknown/oversized/malformed results fail closed, never truncate into success.
The parent drains the bounded private response before waiting, avoiding result
pipe backpressure deadlock, and checks EOF, status and actual child exit.

## Native receive boundary

The helper has one main thread, no runtime/SDK/watcher and no other FD-mutating
actor during receipt. Block async signal delivery across each receive/ownership
window. Reuse the complete actual-import ledger only at that boundary: reserve
inspection capacity, own every imported FD before interpreting ancillary labels,
refuse any rights/control data and drain every actual import once before any
byte result can be published. CMSG labels/truncation alone cannot supply ownership.
The helper never execs or starts another process after receipt. A helper-only
finite FD limit bounds this path without changing the parent's resource limits.
The exact cap/error-size derivation belongs with the foundation's tested codec.

Queued byte-only data after half/full peer exit remains a required positive
compatibility case. Role checks must not require the peer to remain live after
it has already sent valid bytes; anonymous local shape authenticates no origin.
Actual I/O/cleanup errors remain visible, not normalized from an exit label.

A concurrent Node/worker must never census its global FD table, receive ancillary
rights or mark imported FDs after a race with exec. Parent I/O is only private
pipes and safe socket writes/polling. Copying a received FD number from helper
error data gives the parent no descriptor to close or cleanup authority.

## Original attempt, borrow and cleanup

Before moving any stdio, retain the actual held interpreter, fixed source,
repository-local private work/environment, original read borrow, request/result
owners and launch builder. Installed toolchains are necessary read-only external
inputs; helper storage/HOME/TMP/caches derive from the runtime repository root.
Python can hold `Executable('worker-python')` without a compatibility query;
Node can hold the existing `WorkerProgram` role. No model/runtime query runs.
Recheck original held/named resources around launch and successful consumption.

A synchronous borrowed read retains its original channel through the attempt.
Duplicated sockets share file-status flags. The helper marks its raw stdio role
nonblocking; parent attempt ownership must hold/check the original mode and
restore it only after the helper is consumed, never underneath a live receiver.
Per-descriptor inheritance flags and shared blocking mode are separate concerns.
A watcher needs its own noninheritable read borrow before its thread starts:
announcer failure may close the writer's socket, but must not close/reuse the
FD registered by the reader. Typed managed pipes retain their existing join
boundary. Reader close joins before releasing its borrow or any pending attempt.

Each actual child has one exclusive wait owner. On deadline/cancellation/error,
end the private request direction, then consume cleanup of that exact unreaped
helper. Reuse the established owned-child/reaper premises where applicable:
no PID reuse, signal after reap, second wait after ownership loss, guessed child
or detached reaper. Keep pending child/work/source/pipe/read custody and original
initial/retry/signal/wait/close causes until recovery consumes it. A watcher must
retain a pending read owner/error instead of reducing it to a reason string.
A successfully reaped child is never signaled or waited again. Cleanup can
outlive the I/O cut; its completion does not renew that cut or prove task usage.

Normal data, EOF or ordinary refusal returns only after helper consumption.
If cleanup remains pending or reaped-but-unconfirmed, no data is published as a
successful read; the actual owner remains recoverable. Recheck the caller's
original absolute I/O cut after consumption. Helper startup/cleanup never starts
a fresh preparation, grant or work lifetime. Raw fixture `run_worker` must capture
its local start before its first offer read, not after isolated preparation.

This is fixed infrastructure I/O, not a new VM/provider request, hard process-tree
bound or general hostile-host-code sandbox. Original call/turn facts and holds
stay conservative until their own resolvers consume the real worker outcome.

## Implementation and verification owners

1. Unselected fixed helper/codec and native complete-import/refusal/FD-limit/error
   controls under4.2.2.1; original Python attempt/read-borrow/pending ownership
   under4.2.2.2. No parent routing or Root qualification from this foundation.
2. Original Node raw receiver integration4.2.3: retain the original endpoint and
   raw API, select isolation before any raw receive, exact builder/child/first
   causes, byte-only positive and rights refusal with no imports into Node.
3. Atomic shared Python raw preparation/watchers/mains integration4.2.4. Keep
   managed pipes direct, preserve byte extents/old raw wire, own reader/helper
   cleanup and remove unsafe native fallback. Existing byte-primitive diagnostics
   must explicitly become isolated test-only kernel baselines when production
   readers change; they may not silently claim current-reader association.
4. Native original raw positive/rights/exec/peer-exit/cleanup qualification4.3,
   including actual caller/child/turn and conservative holds. Full CI/Linux/
   remote/outer-result qualification remains separately owned before opt-in.

The design is checked against the current raw APIs, borrowed `read_offer`,
shared readers, fixed source/interpreter holding and original reaper code.
Owning evidence and limits: docs/tasks/PEER-COLLAB.md, R0930; native defect evidence
is recorded once under R0929. No implementation pass follows from this record.

## Fixed helper and codec implementation

R0931 adds `scripts/harness_raw_read_helper.py` and
`scripts/harness_raw_read_protocol.py` with fixed argument-free roles, request
cancellation/extra-input refusal, helper-only FD cap and complete quiescent
import ownership. The private statuses distinguish data, partial EOF, refusal,
error and explicitly incomplete failure evidence. Incomplete encoding contains
no data and is never a complete error/cleanup claim. The parent must still parse
the exact bounded frame, consume its actual child and apply its original cut;
R0934 selects the original Node parent; R0935 selects shared Python routing.

The helper's fixed FD cap is128 (or the lower inherited hard limit), with an
inspection reserve required. The private failure codec allows320 distinct
ordered cause/context/group records, each at most256 encoded bytes; the payload
bound is `2 + 320 * 257 = 82242` bytes. These are normative implementation bounds,
not measured memory/CPU or hard process-tree guarantees. Unsupported error
encoding produces an incomplete failure instead of truncated success. The
foundation controls exercise native receipt/drain/FD pressure and labeled
mark/close/encoding failures, not original Node/worker integration.

Observed Darwin socket mode permission bits change when EOF data drains while
its device/inode/type remain; the observer retains socket identity/type and full
pipe-mode checks. FD pressure can make actual recvmsg fail before importing;
that actual native errno remains an error, never an assumed delivery count.
Measurements/full logs/limits live once in docs/tasks/PEER-COLLAB.md, R0931.


## Unselected Python original-attempt implementation

R0932 adds `scripts/harness_raw_read_attempt.py`. `RawReadBorrow` duplicates an
actual anonymous socket before a watcher may start, keeping its reader FD
independent of writer close. It permits one read attempt at a time; external
cleanup retries refuse while the reader is executing and serialize after it has
stopped. Production watcher join/entrypoint routing remains unimplemented.

The attempt holds the current installed Python executable, original fixed helper
entrypoint metadata, private same-volume work and both directional pipe pairs
before the fixed launch. No runtime query or caller command/FD/role selector is
added. Its builder supplies only the fixed helper and the original stdio roles.
It drains bounded output before exclusive original-child wait, validates frame
and actual exit, rechecks held/named resources and restores the original shared
socket mode only after confirmed child consumption. The caller's absolute cut
is checked after cleanup; successful late cleanup never makes late bytes usable.

`RawReadCleanupPending` retains the original attempt, exact child, borrow and
still-held resources plus historical initial/retry causes. Cleanup never retries
the read. Lost wait/reaped uncertainty and ambiguous close remain explicit,
without repeated signal/wait/close. A mode-restoration failure after confirmed
reaping retains custody for restoration retry without another child wait. Helper
failure records remain private diagnostic data, not reconstructed native errors
or parent cleanup authority. Focused actual-helper/reader/cleanup evidence and
labeled injection limits live once under R0932 in docs/tasks/PEER-COLLAB.md.


## Original Rust attempt and controller implementation

R0933 first adds `control/raw_read.rs` and its private wire grammar in test
scope. R0934 selects the module/fixed source in the original Node controller. Existing source/interpreter/private-work and directional-pipe
guards are reused. The exact attempt owns borrow, source, interpreter, work,
request/result pairs and builder before stdio movement, then actual child before
builder release. It drains bounded output before wait, checks held resources,
frame/status/actual exit, restores shared mode after consumption and applies the
original caller cut. It never receives socket data or inventories parent FDs.

Cleanup closes the original request direction and exclusively waits for the
actual direct helper, including after the I/O cut, without PID signals. Failed
wait retains original owner/resources/causes and forbids another wait; an already
attempted read never replays. Standard Rust owned-FD drop is no native close or
cleanup receipt; callers must retain the explicit errored owner through recovery.
R0934's selected actual public raw API controls now pass byte-only live/half/
full-peer-exit and rights refusal with zero Node imports/exec survivors. This is
supported-profile receiver evidence; R0936 reconciles raw/native4.3 below. The focused labeled wait-loss test consumes its exact helper
first, then controls retained state; it does not claim native ECHILD.

The Rust failure grammar requires every field and matches Python's ASCII-escaped
record limit, including DEL and Unicode/surrogate-pair expansion. A DEL falsifier
reproduced the initial mismatch before repair; acceptance of data never follows
from incomplete or malformed diagnostics. Evidence and limits live once in
R0933's owning task record, not an original call/Root safety claim.


R0934's `RawControl` stores each attempt before launch, serializes shared-mode
writers with reads, and propagates original stop into the attempt's receive/wait
checks. Only private pipes are read in the parent; the bare UnixStream reader
trait is removed. Managed controls retain their direct pipe route. Pair creation
remains process-free and the worker FD transfers once with unchanged wire data.

`HostCallControl::finish_control_cleanup` consumes original cleanup while keeping
the same controller/call on pending failure. Readiness cannot replay. Native
NotConnected failures remain visible through explicit recovery, separately from
actual helper/sender consumption and unchanged full root holds. Standard Drop
is not a cleanup or spending receipt. Successful serial integration and full gates remain
required; the current Node pass is not opt-in.

## Shared Python reader integration

R0935's `ControlReader` selects the original raw borrow before a watcher thread
starts; exact typed directional pipes retain direct I/O. Preparation and both
watchers poll readiness without receiving or peeking before starting a bounded
helper. Idle time can exceed the private helper guard under the original cut.
The fixture captures its origin before its first offer read. Anonymous local
stream validation allows queued data after full peer exit, without treating
shape or a live peer name as authentication.

Watchers capture the eligible original slot and first-ready frame cut before
helper startup, so later arming cannot legitimize queued unarmed input. Native
read/start/join/cleanup failures remain actual retained causes, separate from
typed expected cancellation/expiry. The reader joins once before consuming any
pending helper and releasing its borrow. Failed join/helper cleanup returns an
explicit owner; fixed mains retain it through cleanup-only recovery. Lost wait,
unknown start and ambiguous close cannot become a successful read or receipt.
No hard cleanup time or hostile-tree guarantee follows.

Current four-consumer actual rights/exec checks show refusal without imports or
exec survivors in the parent. Separate old recv/read probes are now explicitly
isolated test-only kernel baselines, with no current production association.
R0936 adds original raw mains/call/turn qualification under4.3; these consumers
do not establish outer results, refunds, Linux/full CI or opt-in. Evidence and
labeled fault limits live once in R0935's task record.

## Selected native raw qualification

R0936 reconsumes the original public Node byte/rights/exec/half/full-peer-exit
collection against selected routing. It also runs all three unchanged old raw
mains with actual native preparation inputs: Ready then parent EOF exits0;
rights during preparation refuse before Ready; rights after Ready refuse without
work. The test driver owns each exact direct main and uses isolated reply reads.
Original public guest frame constructors retain original turn/preparation data;
the standalone CLI probe is distinct from the managed launcher's origin path.
Original Node holds stay full, without facts, terminal results or provider/guest
gateway contact. Native NotConnected first causes remain visible and original
explicit cleanup consumes remaining custody.

Combined with R0931–R0935's bounded grammar, exact next-byte/cut, native
current-consumer rights/exec and pending ownership controls, this closes selected
raw6.4 and legacy6. R0937–R0938 add selected original outer fixture proof;
successful serial integration, Linux/other runtimes and broad verification remain
separate. No copied diagnostic, lifecycle exit or
readiness label supplies a cleanup, spending or refund receipt. Evidence lives
once under R0936 in docs/tasks/PEER-COLLAB.md.
