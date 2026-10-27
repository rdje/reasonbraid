---
answers:
  - Can a zero ancillary buffer or ordinary recv prevent unexpected descriptor imports here?
  - Why does original broker reply need a dedicated pipe rather than the source rights socket?
  - How is the native unexpected-rights finding reproduced and owned?
  - Does a successful native rights probe qualify the reply transport as safe?
---
# Reply rights native probe and original pipe plan

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.1; REASONBRAID-REPAIR-0882.
Parent34497f34/R0881 implements a private socket response candidate, with no
running broker reply reader or VM integration. This decision supersedes that
candidate socket route for the future multithreaded broker. Keep source SCM_RIGHTS
adoption before any threads; use a separate original Node-created anonymous pipe
for reply data. No socket response reader has been implemented or activated.

Before adding receipt, native diagnostics tested whether refusing ancillary
space safely prevents descriptor adoption. It does not on this selected runtime.
A socketpair transfers two known actual socket descriptors with one controlled
byte. Baseline and after-send tables are unchanged; after receiving, two new
inheritable descriptors refer to those exact sockets. Ordinary recv reports only
the byte. recvmsg with zero ancillary space reports no ancillary and flags0.
Providing an empty control-message-sized buffer reports truncation but still
leaves hidden duplicates; a full control buffer reports both duplicates normally.
The same observations reproduce in a fresh -I -B -S child, ruling out ordinary
site customization. This measures selected runtime behavior; it does not assign
the fault to uninspected kernel/CPython internals or claim Linux behaves likewise.

Initial actual receipts:
- 0e90ca exit=0, reply-rights-diagnostic-1: zero-buffer recvmsg,2 new actual FDs,
  no ancillary/flags. That short-lived diagnostic process exits and its FDs close.
- e5764b exit=0, reply-rights-diagnostic-2: ordinary recv/zero-buffer/empty control
  space/full control space matrix, exact sent identities; explicitly drains all
  newly observed owned duplicates. Empty-control-space warning retained.
- 9d8f47 exit=0, reply-rights-diagnostic-3: isolated child, before-send/after-send/
  after-receive and actual inheritability; existing descriptors unchanged.
Raw/native logs are retained under target/guest_response_2026-10-27/.
No live broker, key, runtime query, provider or VM participates in these probes.

The tracked reproducible tool is scripts/probe_guest_reply_fd_transfer.py:

    python3 -B scripts/project_env.py python3 -B scripts/probe_guest_reply_fd_transfer.py

It runs a fresh isolated no-site child with its own128-FD limit and bounded census,
three actual socket receive variants and a pipe negative control. Only controlled
actual duplicates with the expected original identities are drained; reported
rights must match newly owned descriptors. Original descriptors must remain
unchanged. Child is consumed by a five-second subprocess timeout boundary, no
background process or output workspace survives. All project outputs, if captured,
use repository-relative locations. This is an observer, not a safety gate: probe
exit0 means observations were collected, never that ordinary recv is safe.

Focused command through project_env: python3 -B -m unittest discover -s
scripts/tests -p test_probe_guest_reply_fd_transfer.py -v,0daebd exit=0/full:
1test0.047s. Raw/native rights-probe-1. Actual reported runtime: darwin,
Python3.14.7, uname release27.0.0, arm64 (not a replacement VM profile label).
For recv and recvmsg-zero, after-send newFDs0, after-receive2, inheritable2,
reported rights0. Full recvmsg reports2. Pipe read delivers the controlled byte
with0 new descriptors. All originals unchanged and received duplicates drained.
The test checks controlled ownership/disposition without declaring either plain
socket mode safe. These repeated legs establish observation, falsifier variants
and durable executable reproduction; no positive Node/VM/native gate is promoted.

A running broker has the original parent/VM threads. Darwin exposes no verified
atomic noninheritability control for this unexpected-rights path here. Marking
received rights after the syscall is insufficient for that concurrency boundary;
zero space/ordinary reads silently lose the handles, and no later FD-table sweep
can safely identify ownership among concurrent threads. Do not implement that
reader or invent a successful no-rights proof from protocol shape. A fixed source
publisher currently sends only plain bytes, but that is not a robust mechanism
to reject unexpected descriptor messages at the receipt boundary.

Owned repair: original Node allocates an anonymous reply pipe before broker launch,
retaining actual read/write endpoints with original source bridge/child/root
custody. Define fixed argument-free stdio2 reply roles alongside original control0
and input-rights1; diagnostics for those private families must follow the explicit
new role. No caller FD/path/command or renewed lifetime enters. A pipe read cannot
carry SCM_RIGHTS, demonstrated by the separate control. Then bind actual pipe
ends in broker/source, replace candidate socket publication, and implement bounded
exact-original Call metadata/body/EOF receipt. Preserve sanitized Node counts,
original time/Event, all cleanup causes and held physical owners. Product/public
SDK/wire/schema remain unchanged; no actual VM opt-in follows from allocation.

The exact repair leaves3.2.3.2/3/4 are pending P1 before multithreaded receipt.
Native4.4 additionally owns unexpected-rights/inheritance qualification across
affected original IPC boundaries before trusted launcher/adapter opt-in, alongside
existing clock-origin and current-profile gates. Original startup-only source
rights adoption remains its existing supported boundary. Other private control
channels retain their original trusted fixed peers; no broader safety claim is
made or inferred without native qualification. Existing socket candidate is
measured only under its stated controlled-peer scope and is not the broker route.

Canonical platform observation/design and executable probe promoted; no unsupported
universal OS policy. Book/live/task/frontier/index/pointer synchronized. README
objectives/layout/standard commands, public product contracts/macros unchanged.
Full CI/fresh API38.3/remote38.4 stay later; no broad manual unchanged suite.
