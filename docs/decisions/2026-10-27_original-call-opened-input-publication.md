---
answers:
  - How does the source sender retain the original call through handle publication?
  - Can a second sender wrapper export the same original call again?
  - Which source versions and locks protect opened-input export?
  - What if final receiver bridge shutdown interrupts before ownership reaches the caller?
---
# Original-call opened-input publication

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.2.2.2; REASONBRAID-REPAIR-0859.
Context: clean2bc18259/R0858 supplies startup-only receipt. Original source sender2
is now implemented as a library; actual producer source comparison3 and original
Node-created bridge/fresh hold/Dispatch/positive integration remain pending.

GuestInputSender accepts the exact GuestBrokerCall and a borrowed dedicated
anonymous stream, never caller-selected FDs/scope/sequence/deadline/credential.
Reject the original parent control and its descriptor alias before changing flags
or attempting an export. Shape/possession alone authenticate no launcher/peer;
fixed bridge origin remains a later integration contract. Constructor returns
before publication. It starts no query/key read/process/thread/VM/provider.

publish claims both its wrapper attempt and the original call's new sole export
flag before validation/I/O. Another wrapper/bridge cannot reset that call flag.
Hold the original call lock through the entire attempt. Check original guest
session before taking the outer Inputs lock, then retain that outer lock across
local source checks and actual send; no guest Session lock is nested inside it.
Check guest preparation again after releasing the outer lock, still under Call.
Original close claims use those same resource locks. Root Event cancellation
remains independently visible while waiting; no new flag or lifetime replaces it.

Fixed descriptors are original call work/body/copied CA, provider profile/file
folder/credential folder/attempts/root. Each regular-file pin must equal its
original held metadata_stamp, including identity/extent/mtime/ctime, rather than
recapturing a changed version. Local guards check exact associations, original
named sources/private/read-only/ACL state and actual pins before/after writes.
All I/O shares min(original root cut, initial send time+5s); no retry renews it.
Only the first successful nonblocking sendmsg write carries SCM_RIGHTS. Transient
before-write InterruptedError/WouldBlock retain that fixed cut and pending rights;
remaining bytes use ordinary send without repeating rights. A zero write or any
error poisons the dedicated bridge, retaining its physical descriptor and every
original source. Explicit close also only shuts down that borrowed bridge. Peer
receipt, producer admission, cleanup/usage/outcome/refund never follow from send.
Caller retains original Call/Inputs and received leases through actual cleanup.

Focused command through project_env: python3 -B -m unittest discover -s
 scripts/tests -p test_harness_guest_input_sender.py. c2f983/99722f exit=0/full,
6tests2.129s; target/guest_input_capsule_2026-10-27/sender-1 contains raw log and
native receipt. Actual original FIFO data becomes canonical private request/CA;
real anonymous rights are received and compared by kernel dev/ino for all8 roles.
Injected before-write interruptions plus one-byte native first write demonstrate
one actual rights transfer then ordinary remainder. A second wrapper refuses;
actual original control and duplicated alias refuse without poisoning the parent.

Other controls: equal-byte CA pathname replacement, original Event cancellation,
wrong flags and closed Call refuse before bytes/rights. Actual partial rights
then cancellation preserves every original FD while startup receiver drains its
8 leases. Real kernel backpressure expires at the unchanged original cut with
only test filler/no rights received. A single helper close thread enters during
actual send and original Call closure waits for ownership to end; join it before
startup receipt and verify received leases still reference valid sources after
local Call close. This demonstrates lock/lease lifetime only, not permission to
release original resources before a live producer or full concurrency semantics.
No key opens; synthetic small guest runtime/assets qualify no actual VM/runtime.
Initial six-control bank passed. Before signoff, sender/receiver custody review
identified a P1 finalization window: receiver cleared raw custody and returned
through a finally shutdown outside the adoption exception catch. A shutdown
KeyboardInterrupt could strand the completed capsule before reaching its caller.
Actual transferred rights plus injected interruption reproduce with the same
command and -k interrupted_receiver_bridge:2031c9 exit=1/full,1test fails because
fstat still succeeds. The failed control explicitly drains leaked FDs too.

Fix within this slice: keep raw custody until actual return, perform final
shutdown inside the adoption catch, clear any failed capsule's descriptor tuple
before draining, and preserve any shutdown-cleanup error alongside the original.
No physical borrowed-socket close or source permission is inferred. Full focused
sender bank now418b55/77eb8b exit=0/full,7tests2.904s including unchanged failing
case; raw/result target/guest_input_capsule_2026-10-27/shutdown-baseline-1 and
sender-final-1. All rights/source/thread scopes drain; no broad manual checks or
repeated unchanged collections. Normal hooks apply.

Book/canonical/INDEX/live/tree/pointer lockstep; current macro snapshot and README
objective/layout/standard commands unchanged, no product wire/SDK/schema change.
Scoped source/once/lock facts promoted, no general lesson. Source comparison3
must run before FixtureWorkerSession reads credentials/starts runtime queries;
its current constructor does both, so constructing it already is too late to
claim refusal before those actions. That boundary is owned by the next leaf.
Actual Node/VM/process-tree4.4/full CI/fresh API38.3/remote38.4 remain separate.
