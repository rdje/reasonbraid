---
answers:
  - What does the Rust original source preparation frame contain?
  - Does encoding a source preparation frame renew the producer lifetime or transfer handles?
---
# Original source preparation frame

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.3.2; REASONBRAID-REPAIR-0868.
Parent cc263180/R0867 retains the whole actual input, fixed source/work and an
absolute preparation cut. This closes preparation3; original controller
allocation and pending/source binding remain with fixed launch4.

PreparedGuestSourceFixture.preparation_frame() accepts no data or deadline.
It checks the actual retained input/source/work/time, derives configuration
again from retained host policy/call and remaining whole milliseconds of that
same absolute cut, then encodes length-prefixed protocol2 prepare_source_fixture.
Its fixture member uses actual pending scope/call and host profile/port/work/life;
its call member uses original validated scope/sequence/work/extent/output/hash.
Check scope/work/first sequence and request/output caps against actual hold;
configuration life stays inside that hold's wall bound. The whole JSON wrapper
is1..4096 bytes, excluding its four-byte big-endian length. Recheck actual owner
and remaining time after encoding. Existing Python source parser stays unchanged.

Encoding copies data only: no I/O send, endpoint movement, pair creation,
profile/key read, child/runtime/VM/provider, Dispatch, usage or cleanup fact.
Repeated encoding does not restart the original clock. An older config or frame
is not authority to launch; later fixed launch must consume original preparation
and compute remaining life again at send. Actual input stays intact until
original control allocation succeeds; no intermediate public half-launch owner
is introduced by this slice. Ordinary fixture mode is unaffected.

Focused command through project_env: cargo test -p reasonbraid-node --lib
 source_fixture_frame_matches_actual_python_decoder -- --nocapture.
c0da7f/4971cc exit=0/full,1passed70filtered0.18s/33.46s compile. Raw/native
result retained target/source_fixture_2026-10-27/frame-1. cargo fmt --all
c5a5ce exit=0. One actual isolated Python decoder child consumes the Rust frame,
checks nested values and legacy refusal, then is reaped. Same control checks
elapsed500ms after original1500ms, foreign scope/work, smaller actual hold caps,
excess life and full-wrapper size refusal. Input is ordinary data to the private
helper; no copied record is promoted to original Node authority.

No broad manual/unchanged suite is repeated: actual original preparation custody
was checked in R0867 and changed source encoding does not open/send/move sources.
Positive original Node ready/call/endpoint/frame/launch is not qualified while the
fixed broker is preparation-only. Native VM/provider/fault stays4.4, full CI/fresh
API38.3 and remote38.4. Protocol data success does not imply those qualifications.

Scoped frame/cut contract promoted; no general lesson. Canonical/INDEX/book/
core live/task/pointer synchronized. Product wire/SDK/schema/macros and README
objectives/layout/standard commands remain unchanged.
