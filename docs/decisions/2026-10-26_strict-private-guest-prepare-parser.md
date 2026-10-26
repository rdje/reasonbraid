---
answers:
  - What does the private guest preparation parser accept?
  - Who owns the guest preparation frame channel and deadline?
  - Does parsing a guest preparation offer launch or authorize work?
---
# Strict private guest preparation parser

Owner: PEER-COLLAB.4.3.2.2.2.4.3.3.1; REASONBRAID-REPAIR-0829.
Context: clean6b07738b/R0828, normal hooksc838f0/post8a0982 precede
activation3439a6. HostGuestConfig and existing fixture frame/JSON/path contracts
4e836e/03b756, roadmap11/17.4 and adapter-boundary reviewed before code.

Decision: scripts/harness_guest_worker.py is a real parser/frame library with
no placeholder main. Exact fields protocol1, kind prepare_guest, original scope
label, runtime_profile, artifacts, port and lifetime_ms return frozen slotted
GuestPrepareOffer with static private repr. Port1..65535 and lifetime1..30000
require exact integers (not Boolean/float); paths are canonical and distinct.
Unknown/missing/duplicate/malformed/nonfinite/oversize values refuse coarsely.
Canonical strict_json/relative_path/IDENTIFIER/MAX_FRAME_BYTES and original
fixture _read are reused; existing fixture code and its callers are unchanged.
Imports alone do not create a session, thread, worker or VM.

read_offer borrows caller's anonymous connected Unix stream, makes it noninherit
and nonblocking, reads one4-byte-length-prefixed frame1..4096 under the supplied
finite absolute monotonic cut <=5s away, then rechecks expiry after parsing.
Partial/EOF/size/closed/wrong-channel/invalid-cut inputs refuse. No new execution
cut is derived from lifetime data. Caller retains channel closure on all errors
and its sole later lifecycle reader; following bytes remain for that reader.
Data labels/channel shape do not authenticate original Node, source or spending.

Verification: python3 -B -m unittest discover -s scripts/tests -p
test_harness_guest_worker.py, actualf1fe7e exit=0/full, six tests0.022s.
Raw output/result target/guest_prepare_parser_2026-10-26/run-1. Actual anonymous
pairs qualify channel flags/custody/next-byte retention, partial EOF/bad extents
and silent expiry. Strict data controls reject selectors, duplicate/malformed/
nonfinite/recursive JSON, bad types/ranges/paths while preserving valid bounds,
original labels, immutable data and private repr. No actual process/VM/issuer/
source authentication/ready/dispatch/usage or full-CI qualification inferred.

Consequences: actual library file enables fixed held entrypoint source guard
2.2.1, then original consuming protected preparation2.2.2. Bootstrap readiness/
parent/process, per-call Node broker and actual native qualification remain
separate pending leaves. Book/live/task/pointer/index aligned; no README command,
SDK/schema/wire/default route or macro qualification change. No general lesson.

Final pages8eff23/booke09b6d/cached API5bb00d exit=0 sequentially;
no fresh Rustdoc/full bank, original focused parser result unchanged.
