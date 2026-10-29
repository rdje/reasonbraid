---
answers:
  - How do fixed Python reply roles bind stdio2 without a caller FD constructor?
  - What prevents a signal from stranding the adopted reply-pipe duplicate?
  - Does closing a reply role close original stdio2 or retry an ambiguous FD?
  - Do pipe shape and access role prove original Node permission?
---
# Typed fixed-stdio reply-pipe owners

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.3.1; REASONBRAID-REPAIR-0885.
Parent3cc04636/R0884 retains original guest builder. Dependency-first foundation
before Node fixed-role switch2.2.2: actual Python typed role ownership here,
then original endpoint transfer/entrypoint/backend wiring. No entrypoint used
these owners at this foundation's landing. R0886 later selects both fixed mains;
R0939 qualifies actual original binding/teardown in the selected native scope.

GuestReplyReader.from_stdio() / GuestReplyWriter.from_stdio() accept no arguments.
Their ordinary constructors, copies, serialization, subclassing and instance
mutation refuse. One process-wide slot attempt is claimed before startup/role
checks; failed adoption and close never reset it. Factory requires the main
Python thread and no other active Python threads, before watchers/query/exec.
Only fixed fd2 is inspected. It must be an actual FIFO owned by current euid,
with the exact reader-only or writer-only access role. No caller FD/path/command,
labels, new deadline, grant or result dictionary is accepted.

The factory retains stdio's physical ownership of2 and owns only a duplicate.
It masks blockable signals through duplicate creation, tracking and flag setup,
sets both original slot and duplicate noninheritable/nonblocking, captures original
pipe metadata and checks the duplicate role/flags/pin before restoring the mask.
Every allocated duplicate is tracked before signals can return. Adoption and
mask-restoration causes are preserved; failure drains the owned duplicate, and
cleanup failure groups original objects rather than replacing the first cause.
The original slot stays caller-owned; no detach or double-close of sys.stderr's
FileIO is introduced. Metadata pin excludes activity timestamps.

Local check inspects the held actual FD/type/uid/pin/role/flags, not liveness or
Node creator proof. Closing claims _fd=-1 before native close; an ambiguous error
is retained and neither close nor check can retry that number. Original2 remains
held and usable by its physical owner. For a future source pipe, EOF requires
all original writer copies to close, including stdio at process exit; this
foundation does not invent a socket shutdown/receipt/cleanup proof for a pipe.
No body read/write or original Event/cut binding API is activated yet; later
actual broker/source composition must retain those original owners.

These roles are trusted-host local ownership, not isolation from adversarial
Python in the same process. Shape/access checks alone authenticate no Node.
R0882's actual hidden-descriptor socket findings still prohibit socket reply
receipt in a running broker. Original Node pipe allocation and launch custody
already exist; coordinated transfer will bind actual ends into fixed roles.
Runtime inheritance and complete process ownership still require native4.4.

Focused command through project_env: python3 -B -m unittest discover -s
scripts/tests -p test_harness_guest_reply_pipe.py -v,683833/27a846 exit=0/full:
4tests1.132s. Raw/native target/guest_reply_pipe_2026-10-27/python-role-1.
Nine actual isolated -I -B -S children consumed/reaped; actual stdio pipes/socket,
no Node, key, provider/runtime query or VM. Reader/writer use actual bytes through
the owned duplicate and show original2 remains usable after duplicate close.
Actual access/FIFO/uid/flags, restored masks, constructor/copy/mutation/retry
refusal pass. Wrong role/socket and other-thread attempts import no duplicate and
cannot reset. Injected interruption after duplicate tracking or mask restoration
drains the duplicate and preserves the exact original object/mask. Native released
close error with fd-number reuse preserves original error and replacement owner;
no retry closes the reused descriptor. No universal platform/atomic creation or
actual Node-pipe/VM execution qualification is inferred.

Scoped typed-role/adoption/close facts promoted; no extra general policy.
Canonical+INDEX/book/core live docs/tree/frontier/index/pointer synchronized.
README objective/layout/standard commands, public product wire/SDK/schema/macros
unchanged. Actual Node endpoint transfer/Python binding and exact Call receipt/
exchange/inference/VM join now have selected native qualification, reconciled by
R0939. Fresh role controls retain the foundation's scope; no authority is inferred
from pipe shape/access. Successful serial integration is implemented and selected
native qualification closes through R0988; other hosts and full CI/fresh API38.3/
remote38.4 remain separate. R0989 reconciles the completed original response/VM
owner; no broad manual unchanged suite or expanded role guarantee follows.
