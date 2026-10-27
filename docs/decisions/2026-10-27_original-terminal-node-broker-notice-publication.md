---
answers:
  - How does Node send one terminal notice from the original received guest call?
  - Does a locally published notice prove peer receipt or producer cleanup?
  - How is nonblocking guest notice backpressure bounded without renewing time?
---
# Original terminal Node broker notice publication

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.4.2.3; REASONBRAID-REPAIR-0854.

Context: clean3c69c78a/R0853 retains one original received call. Complete the
scoped original preparation/control API bar with one terminal non-success send.
Actual body/hold3, producer4, retained uncertainty5, VM/reply4 and positive native
integration4.4 remain separate. Roadmap14/17.4 accounting bar is unchanged.

Decision: HostGuestWorker.send_broker_notice accepts only a typed refused/unknown
disposition; all call labels come from its retained original receive. It claims
one attempt before state/encoding/I/O. Original selected broker mode/readiness/
child and source/program/environment/work/root checks are required. No caller
call snapshot/FD/label/deadline can construct another send owner.

The original offer encodes the existing bounded notice frame. Nonblocking send
uses min(original work cut, send start+5s) once, with partial-write/Interrupted/
WouldBlock handling under the unchanged cut. Source/time guards follow full
send. Any refusal closes original control, retains child/root/call and allows
no retry. Success leaves resources for owning cleanup. published_broker_notice
records only a locally completed send; absence after error proves no absence of
bytes, presence proves no peer consumption, producer cleanup, unused/known
usage, task outcome or refund. Parent notice cancellation remains conservative.

Focused cargo test -p reasonbraid-node --lib
 guest_broker_notice_publication_keeps_exact_bytes_and_original_cut --locked,
finalea15df/894b7f exit=0/full,1test0.03s, library compiles30.41s/no warnings.
Raw/result: target/guest_broker_notice_publish_2026-10-27/final-1. Actual socket
pairs cover exact bytes, expiry before any byte, full kernel send buffer/
WouldBlock with original30ms cut and retained anonymous endpoints. No thread,
Node child, VM/provider or actual original notice round trip is started by this
bank. Full5s boundary/positive Node-to-Python integration remain unqualified here.

Initialfd7fee/3bc9bf native101/full: backpressure returned WouldBlock immediately,
while unchanged control required original-cut expiry. Diagnostic10a2aa pins the
cause: reused control::offer::write_until is a blocking SO_SNDTIMEO writer and
does not retry WouldBlock after this new path sets nonblocking. Replace only
new notice helper with explicit bounded nonblocking loop; same test then passes.
No existing shared helper or timeout/assertion weakening. Earlier format native1
was a test byte-literal escape typo, corrected to hex before compilation;
final formatting92eccf/6984e2 exit0. This is a corrected authoring gap in the new
feature, not a claim that an unrelated existing transport defect was reproduced.

Book/live/task/INDEX/pointer synchronize; README standard commands/public product
wire/SDK/schema/macros unchanged. Scoped preparation/control bar closes only at
its library/type/direct-cleanup boundary. Current fixed broker remains
preparation-only with no automatic call/provider/VM. Actual positive original
Node/VM exchange stays execution4/native4.4. Body/hold3 is the next actionable
prerequisite, with actual opened-source identity mandatory, never copied counts/
labels/hash as authority. Full CI/fresh complete API38.3 later. No general lesson;
scoped original notice/source/cut/local-diagnostic boundary promoted here.
