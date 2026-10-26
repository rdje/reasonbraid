---
answers:
  - How does Rust match staged guest-call metadata to host maxima?
  - Does parsing GuestCallOffer authenticate its worker or reserve spending?
  - Can larger host maxima enlarge the fixed producer input schema?
---
# Host policy matched guest call decoding

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.2; REASONBRAID-REPAIR-0841.

Context: fca0744e/R0840 strict Python staged-call metadata and a00d7587/R0839
host policy are data foundations. Original channel/once broker lifecycle2.3,
Node/body/hold3, Dispatch/producer/completion4, uncertainty5, guest execution4
and native4.4 remain pending. Roadmap14/17.4 and current adapter contract gate
actual trusted launch/opt-in. No silent execution on current protocol1 child.

Decision: HostGuestCallPolicy.parse_call_offer compares bounded protocol2
payload to expected scope/sequence labels and this policy's request/output caps.
Private serde wire struct denies unknown/duplicate/missing fields; typed fields
refuse Boolean/floating/negative integers. Match protocol2/kindguest_call, valid
scope1..256ASCII identifier, positive sequence<=i64MAX, canonical work path,
request1..2MiB, output1..2048 and lowercase64hex digest. Fixed schema bounds match
current Python InputLimits; larger policy maxima do not enlarge them. The wire
struct is private; returned immutable GuestCallOffer has readonly getters,
Clone data and static Debug, no public serde construction bypass.

Expected labels/hash remain data, not source/once/original-turn/hold authority.
No channel, source/work/body/key/process, admission/Dispatch, usage/outcome or
accounting action occurs. Original file/producer identity and fresh Node gates
must still bind this data; no current VM/provider/production route is enabled.

Focused cargo test -p reasonbraid-node --lib guest_call_offer_matches_host_policy
 --locked actualf5c447 exit=0/full,1selectedtest/0fail,39.77s compile/no warnings.
Raw/result target/guest_call_decoder_2026-10-26/run-1. Published protocol2 literal
is independent of private Rust wire struct; controls cover expected scope/
sequence mismatch, smaller host bounds, missing/duplicate/unknown selector/
malformed/type/range/path/digest refusal and actual upper boundary acceptance/
rejection. This is schema/policy validation only, not cross-process Python/Rust
or Node/VM/native qualification. No broader bank; normal hooks remain active.
Cargo fmt81e656/e30a6d exit=0 consumed before selected compile.

Book/live/task/INDEX/pointer synchronized; unchanged public wire/SDK/schema/
commands/macros and current protocol1. Native4.4/full CI/fresh API38.3 later.
No general lesson; scoped decision is promoted here.

Final pagesb3cbdd/bookf697aa/historical API cache3f54be/diff3d0b17 exit=0.
No fresh API/full bank or source changes after final selected check.
