---
answers:
  - Why does original input custody require opened handles instead of label/hash agreement?
  - Where can descriptor rights be safely adopted on the selected native platform?
  - How will original broker inputs reach protected producer startup without Node FD inheritance races?
---
# Original opened-input capsule plan

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1; REASONBRAID-REPAIR-0856. Status: library complete at R0860;
this plan predates code. Receiver/sender/actual protected-input comparison are
implemented; original Node bridge and fixed producer integration remain pending.

Context: clean6082784b/R0855 permits control while original provider calls borrow
the turn. Existing HostControlReady has counts only. Actual FixtureWorkerSession
opens/holds protected body/CA/profile/directories, but equal labels/counts/hash do
not prove those are the original broker call's opened objects. Preserve original
scope/call/root, fresh Node reservation/Dispatch and actual cleanup separately.

Native evidence: read-only public SDK header derived with xcrun --show-sdk-path
(25df8e) declares SCM_RIGHTS and MSG_CTRUNC, not MSG_CMSG_CLOEXEC. Runtime probe
92718d uses Python3.14.7 socket.send_fds/recv_fds on an anonymous pair: original
README descriptor noninheritable, received descriptor inheritable and same dev/
inode; runtime exposes no MSG_CMSG_CLOEXEC. Raw native observation:
 target/guest_input_capsule_2026-10-27/native-1/result.json. This is the observed
runtime, not a universal platform claim. The selected OS SDK is necessary read-
only dependency evidence; no external Git write or off-volume project store.
The tracked native receiver control in R0858 preserves this observation; later
Node bridge/native execution qualification remains separate.

Decision: capsule library first, Node bridge/actual producer integration later.
Duplicate actual source handles using SCM_RIGHTS over one dedicated anonymous
private stream. These are receiver-owned source leases of the same opened
objects, not cloned turn/control/child authority. Send from exact original
GuestBrokerCall only, under original call and outer provider resource locks;
never nest the guest Session lock inside that outer lock. Source/work/time guards
precede and follow the bounded one-shot send. No key read/query/VM/provider.

Fixed role order: call work directory, canonical request body, copied CA,
provider profile file, profile directory, credential directory, attempts directory,
repository root. Use bounded original source pins: directory identity/owner/mode
(excluding mutable directory times); regular-file identity/extent/timestamps plus
permission/owner checks. File pins must match original held stamps, not a newly
reopened path. Receiver compares actual received file objects with actual
protected producer session objects and original expected request labels before
readiness. Pins/hash/counts alone remain data, not source or spending authority.

Receiver FD adoption is a single-threaded startup phase before watcher threads,
runtime queries or exec. Mark every received descriptor noninheritable before
leaving that phase, drain/close all received handles on every refusal, reject
truncated/foreign/missing/extra rights and malformed/foreign pins. Bound one
frame under original receive time; do not repeat/resynchronize. Adopted source
handles remain outer to actual producer session cleanup. Scope/sequence/pins can
be inspected as data after work time; no cleanup/usage/outcome/refund follows.

Later bridge: Node creates the private broker→producer pair before broker launch
and retains the exact other endpoint until original producer preparation. Rust
Node does not receive rights in its multithreaded process. Pass dedicated ends
through a fixed stdio slot and fixed source mode, no arbitrary fd/command API.
If Python borrows stdio1 as a socket, detach the socket wrapper on all exits so
the existing stdout FileIO owner is not double-closed; mark the slot noninheritable
before spawning anything. No uncontrolled descriptor duplicate or plaintext stdout
protocol. Fixed producer receives/adopts rights before creating its parent watcher
or runtime children, then compares its actual held session objects before ready.
Node still uses its original pending call and fresh marker before provider bytes.
Bridge wiring/typed origin and actual positive Node/provider/VM qualification are
separate tasks; no JSON success flag can replace them.

Public API reference: [Python socket FD passing](https://docs.python.org/3.14/library/socket.html#socket.recv_fds)
and [recvmsg](https://docs.python.org/3.14/library/socket.html#socket.socket.recvmsg).
The public API supplies ancillary rights and truncation flags; exception cleanup
and explicit adoption still need the owning startup phase. No latest patch/native
qualification is inferred from documentation for the3.14 series.

Implementation completion: R0858 bounded startup receipt, R0859 original sender
and final-shutdown custody fix, R0860 actual producer input comparison before
queries/key, with focused evidence and limits in their indexed records. Capsule
helpers perform no key/query; a successful explicitly bound Session control reads
one local synthetic key after matching and uses injected runtime results. No
fixed worker default or original Node bridge/hold/Dispatch is enabled by these.
