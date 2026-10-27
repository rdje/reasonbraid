---
answers:
  - Which original channel can a staged guest call publish on?
  - Can partial guest-call publication retry or renew its root deadline?
  - Does successful guest-call metadata sending prove Node acceptance or dispatch?
---
# Original bounded guest call publication

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.2.3; REASONBRAID-REPAIR-0847.

Context: cleand8879c02/R0846 owns original staged call/body/CA. Scope split before
code: optional original borrowed channel binding, one original Call attempt,
bounded send/source/cancel/partial failure. Serial parent/reply3, explicit Node4,
body/hold3/producer4/unknown5/execution4/native4.4 remain pending. Current
roadmap14/17.4/adapter gates unchanged; preparation loop sends no call automatically.

Decision: GuestBrokerInputs optionally borrows original control_channel at
preparation, validates existing private anonymous stream shape/flags before source
opens, stores exact object without adding a cleanup callback above Session.
Existing protocol2 run_preparation passes its original channel; worker owns
watcher join/channel closure. Standalone data inputs remain compatible but cannot
publish without a binding. Socket shape or caller data is not Node authentication.

GuestBrokerCall.publish takes no caller socket/FD. Claim attempted state in that
original noncopy Call before validation/I/O and never reset. Retain call state
lock/descriptors through send. Derive send deadline once as min(original root
cut, now+5s); original source/work/cancel/channel private/nonblocking guards
bracket encoding, each partial write and final completion. Failure closes only
the bound control; inputs and staged body/CA remain caller-owned through cleanup.
Success leaves channel/input scopes open. No thread, key, runtime query, VM,
provider child, Node hold/marker/facts, usage, outcome, refund or retry produced.
Send success proves no Node receipt/acceptance or actual producer association.
Data offer encoding can repeat; it cannot clear the original send-attempt flag.

Focused python3 -B -m unittest discover -s scripts/tests -p
 test_harness_guest_broker_publish.py final52c5dd exit=0/full,5tests1.884s.
Raw/result target/guest_broker_publish_2026-10-27/final-1. Initial9f831e passes;
final follows unused-import removal only. Actual bound sockets/original FIFO/
private small body/CA inputs with synthetic runtime/artifact pins cover exact
frame/no input closure, second attempt and unbound refusal, same-byte copy
replacement/nonblocking downgrade before bytes, actual4-byte partial header
then original Event cancellation/EOF with call FDs retained, and actual full
send-buffer backpressure until original root cut expires. No native VM/provider/
Node/TLS/source/issuer or full-bank qualification; ordinary SCRIPT-CONTROLS covers
affected input/worker/call modules. Current v1/Node entrypoint is unchanged and
current protocol2 wait loop never invokes publish. Serial/Node/execution gates
remain separate. No source changes after final focused control.

Book/live/task/INDEX/pointer synchronized; public wire/SDK/schema/macros/README
commands stable. Native4.4/full CI/fresh API38.3 later. No general lesson; scoped
original-channel/once/cut and data-only-send decision promoted here.

Final pages26f0a6/book56124d/historical API cache6b316d/diff2b87ed exit=0.
No fresh API/full bank or source changes after final focused publication control.

Blocking commit finding: first hook7ef8a2 exit1 masks first SCRIPT-CONTROLS
failure behind a passing diagnostic rerun. Immediate P1 trigger owned/repaired
inside this slice: first checker/module native bytes/status retained, slot runs
once. Polarity controls80e02a and actual staged--gate3a36ad pass, no test/timeout
weakening. Original discarded cause remains unknown under existing P1.
See docs/decisions/2026-10-27_first-script-control-failure-retention.md.
