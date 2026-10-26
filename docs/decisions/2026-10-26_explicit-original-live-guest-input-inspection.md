---
answers:
  - How can broker code inspect original inputs while the guest writes its disk?
  - Does live input inspection relax the initial or post-run disk guard?
  - Does accepting live disk timestamps establish VM execution or inference authority?
---
# Explicit original live guest input inspection

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.2.1; REASONBRAID-REPAIR-0837.
Context: clean322e66a9/R0836 hooksc3b6d0/posted92a3 before activation37efcc.
Tool8a4118 identifies existing Images.check's full two-snapshot timestamp
comparison, correct for its initial/post-run use. Future live FIFO inspection
requires explicit mutable disk semantics. No prior live API defect is claimed.
Roadmap11/17.4/book and original session/images contracts reviewed before code.

Decision: share unchanged immutable source/root/path/owner/ACL metadata helper.
New Images.check_live validates those originals and two held private regular disk
handles at the fixed logical size and same live device/inode. Disk contents and
timestamps may change between snapshots during execution; those timestamps are
not a live identity predicate. Initial/post-run Images.check retains its original
algorithm, including prelaunch snapshot and post-run full-handle comparison.
Session.check_inference_inputs uses live only once original execution is consumed;
before then it retains the initial pin. Source/expiry/cleanup semantics otherwise
remain unchanged. This observes inputs, not peak/hard resource bounds, actual VM
launch, guest origin, Node admission, inference usage or task outcome authority.

Verification: python3 -B -m unittest discover -s scripts/tests -p
test_harness_guest_live_inputs.py, actual2a80f8 exit=0/full, four tests0.062s.
Raw/result target/guest_live_inputs_2026-10-26/run-1. Actual small protected
profile/images/files with synthetic pins/runtime and injected original producer
qualify mutated disk live inspection while initial check refuses. Actual utime
between two metadata snapshots makes unchanged post-run check refuse and explicit
live same-file mode pass. Equal-size foreign descriptor/resize and identical-byte
immutable boot source replacement still refuse. Host output data usage/outcome
remain None, closed original refuses inspection. No actual VM/native host cap/
FIFO/provider/Node grant/full CI qualification inferred. Existing default/
execution/pending cleanup algorithms unchanged; normal SCRIPT-CONTROLS applies.

Consequences: original FIFO descriptor/frame/read-close owner2.2 can use explicit
live inspection without weakening initial/post-run policy; actual per-call Node
broker/producer/grants and guest execution/native qualification remain pending.
Book/live/task/INDEX/pointer aligned, no normal README command/default route/
public wire/schema/SDK/macro qualification change. No general lesson promoted.

Final pages907132/book9a4cde/cached APId40f2b/diffa73c48 exit=0; historical
API cache only, fresh reference/full bank later. Source unchanged after focused
check; derived book pages staged with source before next clean selection.
