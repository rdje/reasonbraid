---
answers:
  - Can a refused control frame still import an inheritable descriptor?
  - Why must active data controls use a different mechanism from startup source adoption?
  - What replaces the fixed source families' data-only control sockets?
  - How will original control custody and cancellation survive the transport repair?
---
# Original data control pipe plan

- Date: 2026-10-27
- Owner: PEER-COLLAB.4.3.2.2.2.4.4.4.3.1; REASONBRAID-REPAIR-0901.
- Status: accepted and implemented for the two fixed source families. R0905
  attaches the private creator and typed consumers to original Node/fixed launch
  custody; the focused original native exchange passes. R0906 qualifies original
  inherited-descriptor refusals and source-clock arms through that routing. Boundary
  reconciliation is complete at R0907 for the selected source families/profile;
  remaining native/outer/full verification and adapter opt-in stay separately owned.

## Context

R0882 measured hidden rights in plain socket reads. R0901 now invokes the actual
preparation reader and both original watcher implementations with one controlled
file descriptor. Each selected native case imports it without a returned handle,
and the descriptor survives normal exec. Refusing unarmed input does not close
it. The attached task record owns the measurements, commands and exact limits.
These isolated readers do not qualify a complete original Node launch.

R0900's startup ownership window requires quiescence before watchers, runtimes
and exec. Active control readers do not meet that premise. Marking a reported
subset, increasing ancillary space, or sweeping a concurrent descriptor table
does not repair this boundary. Fixed peer trust supplies origin but does not
make unexpected ancillary input impossible at the receive mechanism.

## Decision

Replace the two fixed source families' bidirectional data-control socket with
two original Node-created anonymous pipes, one in each direction. Preserve the
dedicated source-rights socket and reply pipe. Bind the new directions through
the existing fixed startup slot0, before any watcher, runtime or exec:

| Boundary | Role |
| --- | --- |
| Original socket0 | One fixed startup transfer of exactly two pipe ends; retire before active control |
| First transferred pipe | Child read only, original Node write only |
| Second transferred pipe | Child write only, original Node read only |
| Original socket1 | Existing source-rights bridge |
| Original pipe2 | Existing fixed reply reader/writer role |

The original Rust owner allocates and holds all endpoints before transfer. It
publishes only its actual two child ends, in fixed role order with a literal
bootstrap preface, under the original startup cut. A new argument-free typed
Python factory binds only original slot0, before threads. R0900's quiescent
native-delta window claims every actual import; exact complete reported rights,
preface and directional pipe checks select the two roles. Unknown, excess,
truncated, later or mismatched imports refuse and drain. No reported integer
alone becomes close authority. Original stdio inventory remains slots0/1/2.

After successful adoption, retire the bootstrap socket's directions before any
active reader starts. Keep its physical stdio owner; neither parent nor child
uses it for later data. Node and worker then read/write only their original
pipe ends. Preserve all native/mark/shutdown/close errors, including failed
bootstrap or spawn, with original builder/child/root custody. A peer supplies
no descriptor number, command, path or selectable role. Legacy internal worker
families retain their explicit scope; their remaining shared socket receive
hazard is owned at PEER-COLLAB.4.3.2.2.2.4.4.6 for managed-launch compatibility,
migration and original native qualification before trusted adapter opt-in.

R0902's Python factory requires complete prefix/rights plus clean peer EOF,
then explicit successful SHUT_WR. Clean EOF already ends receipt; an additional
SHUT_RD can return ENOTCONN on the selected native runtime. SHUT_RDWR can fail
there while leaving writes possible. The factory does not suppress that error
or infer write retirement from it. Failed adoption still drains every actual
import and preserves all attempted retirement errors. The shared quiescent
receive implementation lives in scripts/harness_startup_rights.py; the source
capsule retains its exact eight-role adoption contract.

R0903's Rust creator releases the published child pipe-end copies but keeps its
original bootstrap socket physically held after write shutdown. The selected
native factory requires that original peer during startup shape checks and
explicit write retirement. A full peer close before adoption can invalidate
both checks. Node never receives on that held socket; active transport reads
use only its actual pipe. Standard owned-FD drop supplies no close-status or
child-cleanup fact. R0905 compiles this constructor for Unix product code and
attaches it only through the original source-family owners. The same locked
rustix1.1.4 net API supplies the startup send; Node still never receives there.

This binding requires no extra child slot or custom post-fork remapping. Rust's
[CommandExt documentation](https://doc.rust-lang.org/std/os/unix/process/trait.CommandExt.html#tymethod.pre_exec)
requires constrained async-signal-safe operations in pre_exec, after stdio
changes. An extra mapping would create an additional launch proof obligation;
the existing supported quiescent receipt boundary supplies a direct original
ownership mechanism instead. This is a design choice, not a claim of a measured
standard-library launch defect. Bootstrap receipt and retirement still require
their own focused/native controls before integration.

R1216 adds macOS mark-only close-on-exec hygiene at the shared fixed spawn. It
adds no remapping or role and leaves this receive boundary unchanged. The native
launch proof and historical-canary requalification are separately owned in
`docs/decisions/2026-11-05_macos-fixed-exec-descriptor-hygiene.md`.

Use nonblocking bounded I/O under original cuts and cancellation. A pipe cannot
use socket shutdown to wake a borrowed reader. Closing control must stop new
operations and release only the original write owner once, so the peer sees
EOF; shared local readers retain their descriptor until their operations join.
Do not close a numeric read FD from another thread while it may be in use.
Preserve source-clock ordering, complete frame checks, exact original
scope/call/custody, one-shot publication and all cleanup errors. Transport shape
confers no Node authority, dispatch permission or usage/settlement fact.

## Consequences and acceptance

Pipe reads carry bytes and cannot receive SCM_RIGHTS. Existing native reply-pipe
observations support that mechanism; they do not qualify the new control wiring.
Foundation controls must exercise actual directional roles, close-on-exec,
bytes, deadlines, backpressure, cancellation/EOF and original ownership. Then
integration must rerun the actual original Node/VM/source/TLS exchange and
initial inheritance/refusal controls. Rust-side receive paths move to the same
original pipes; Python-only observations must not be relabeled as Node proof.

Local pipe metadata proves access roles and held identities, not that two ends
belong to independent original channels. On the selected Darwin runtime,
opposite ends of one pipe have different fstat identities; the controlled loop
write/read demonstrates the limitation. The original Rust constructor must
create two pipes itself and publish only those original child ends; focused
cross-direction tests and actual wiring own that association. Never replace
this original custody with caller-supplied pipes or a differing-pin predicate.
R0902's attached record owns the local-shape findings. R0903 supplies the
constructor check, and R0905/R0906 separately qualify original routing and
selected native inheritance/source-clock integration.

Owners: foundation4.4.4.3.2, integration4.4.4.3.3, lane reconciliation4.4.4.4.
R0907 closes the scoped source-family lane after matching these actual
mechanisms to their separate local and original native evidence. This does not
close remaining native faults, guest/VM clock origins or original outer proof,
and does not enable the trusted adapter. Public SDK, protocol JSON and root accounting
contracts remain unchanged; this is private host-launch wiring. Current native
observations do not establish Linux behavior or full verification.
