---
answers:
  - How does the opened-input receiver safely adopt native descriptor rights?
  - What source handles and version pins does the capsule carry?
  - Does receiving a capsule authorize provider work or establish its sender's origin?
---
# Startup-only opened-input capsule receiver

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.2.2.1; REASONBRAID-REPAIR-0858.
Context: clean1cfc80c9/R0857; implementation receiver1 under the recorded original
opened-input capsule plan. Sender2, actual source comparison3 and original Node
bridge/fresh hold/producer integration remain separate; this closes no parent.

The library harness_guest_input_capsule uses a borrowed dedicated anonymous
stream, with one attempt claimed before receive checks/I/O. A finite caller cut
is capped once at five seconds; byte/header/payload waits never renew it. All
exits shut down the one-frame bridge; physical close remains with its caller.
A fixed stdio socket wrapper must later be detached by that caller. Socket shape
and possession alone authenticate neither creator nor peer.

Protocol2 guest_input_capsule has exact scope_id/positive I64 sequence/pins fields,
a four-byte big-endian length and 1–4096-byte strict JSON. Fixed rights order:
work directory, canonical request body, copied CA, provider profile, profile
folder, credential folder, attempts folder, repository root. No key file/right,
material bytes, native fd number or budget fact in the frame. File bounds:
request2MiB; CA/profile4096. Pins include dev/ino/mode/uid and, for regular files,
extent/mtime_ns/ctime_ns. Mutable directory extent/times are deliberately absent.
Actual FD kind/read-only/CLOEXEC/euid/mode/ACL/single-link/same-volume checks and
current root identity must match; namespace/producer associations remain3.

Adoption requires the main Python thread and no other live Python thread, before
any runtime query or exec. The fixed startup route must preserve that phase;
this is not a security boundary against arbitrary in-process/native host code.
Each nonblocking recvmsg blocks maskable asynchronous signals only across raw
receipt, collecting all SCM_RIGHTS integers and marking them noninheritable.
Original signal mask is always restored; selectors wait outside that mask.
Use MSG_CMSG_CLOEXEC where exposed, plus explicit noninheritability. Harvest all
rights before refusing truncation, unexpected control types, partial native ints,
missing/extra rights, later rights, malformed frame/pins or expiry. Failed adoption
drains every collected FD and preserves cleanup failures with the original error.

OpenedInputCapsule owns received source leases only, has no public fd-list
constructor and cannot be copied/serialized/reinitialized/subclassed. Its static
repr reveals no labels/content. check validates actual current pins without
renewing time. Explicit/context close claims all integers first, drains every
close, preserves one error unchanged or multiple original errors in a group, and
never retries an ambiguously released integer. Keep this owner outer to actual
producer cleanup. Labels remain data after close. No transport/query/key/VM,
Node admission, Dispatch, cleanup/usage/refund or source-origin fact is created.

Focused command: python3 -B -m unittest discover -s scripts/tests -p
 test_harness_guest_input_capsule.py through project_env. Firstc19c41 native1/full:
6tests,2errors; malformed/duplicate JSON produced the shared broker's ValueError
subclass instead of private-store Refused. Normalize at the new codec boundary,
without changing the shared parser. Actual descriptor cleanup already drained
those refusals. Final249141 native0/full:6tests0.081s. Raw logs/results:
 target/guest_input_capsule_2026-10-27/receiver-1 and receiver-2.

The unchanged adverse cases include actual anonymous SCM_RIGHTS transfer, same
kernel dev/inode as sender, all eight CLOEXEC flags, exact roles/short root cut,
missing/few/extra/truncated rights, malformed/duplicate JSON, extra field/bool/
foreign pins/root/wrong type, later actual rights and EOF. Injected metadata
classifies foreign/truncated/partial-int control; injected KeyboardInterrupt
inside real marking proves mask restoration/all-rights drain. Actual source
rewrite with equal bytes refuses on its original version; unrelated directory
activity is allowed. Actual released-close EIO plus foreign fd reuse is preserved
across repeated close; multiple EIOs drain siblings and retain original errors.
One short test helper thread is joined after proving startup refusal. No children.
Native darwin probe reports no MSG_CMSG_CLOEXEC and all8 received handles initially
inheritable, then marked noninheritable; this is the measured runtime, not all OSes.

Canonical/INDEX/book/live/tree/pointer sync; focused bank only plus normal hooks.
README objectives/layout/standard commands, product wire/SDK/schema and macro
snapshot unchanged. Scoped native/ownership facts promoted, no general lesson.
Later actual Node/VM/process-tree qualification4.4, complete CI/fresh API38.3 and
remote38.4 remain owned. Historical API cache is not a fresh API qualification.

Book pages4c9ce6 and book2d3ae8 exit0; historical cache3a32ed exit0. First normal
commit hookf2787b/923b79 exit1: TASK-ACCEPTANCE alone rejected native0 as missing
recognized tool-output signature. Add actual invocation and exit=0/exit=1 to the
leaf; no test/code change or repeated focused collection. Normal hooks retry.
