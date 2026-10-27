---
answers:
  - What can a non-success guest call notice contain?
  - Does a refused or unknown notice settle call budgets or prove cleanup?
  - Can original call-label comparison inspect notice data after closure?
---
# Bounded guest call notice data

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.1; REASONBRAID-REPAIR-0848.

Context: cleana2f402df/R0847 closes bounded publication and first-failure capture
before this selection. Serial exchange3 splits before code: notice data1,
original persistent reader/serial slot2, composed publication/notice lifetime3.
Actual successful admitted response and execution remain4; explicit Node startup4,
body/hold3/producer4/unknown5/native4.4 retain gates. Roadmap14/17.4 unchanged.

Decision: validated Rust GuestCallOffer.notice_frame takes GuestCallNoticeKind
Refused/Unknown and encodes bounded length-prefixed protocol2 guest_call_notice
with exact scope_id/sequence/disposition. Python harness_guest_notice strictly
parses exact fields/version/kind, existing scope identifier, positive i64-range
sequence and only refused/unknown. Reject malformed/duplicate/unknown/missing/
nonfinite/type/extent/success/usage/authority fields. Frozen labels/private repr.
No successful response body represented; that needs original admitted producer
ownership under4, not a copied dictionary or digest.

GuestBrokerCall.parse_notice compares only immutable original scope/sequence
labels, including after expiry/close. No live source/permit is constructed from
that comparison. No channel receive, serial slot consumption, resource release,
cleanup proof, Node receipt, unused/known/unknown budget fact, usage/refund/retry
or outer outcome follows. These are data notices; original serial receiver and
Node accounting owners remain mandatory. Public cfgunix exports are additive.
Current preparation-only worker/Node entrypoint/wire/SDK remain unchanged.

Focused Python actual436f0b exit=0/full,3tests0.166s, raw/result
 target/guest_notice_codec_2026-10-27/python-1. Strict hostile schema and exact
boundary/immutability controls plus actual original FIFO/private call creation
verify label matches/refusals, no publication state mutation and parsing after
call/parent closure. Synthetic runtime/artifact pins, no key/process/VM/provider.
Selected cargo test -p reasonbraid-node --lib
 guest_call_offer_matches_host_policy --locked actual604de5 exit=0/full,
1test0.15s/compile37.53s/no warnings; raw/result
 target/guest_notice_codec_2026-10-27/rust-1. Both Rust dispositions produce exact
bounded JSON and decode through actual isolated Python child stdin; both exact
children consumed before assertions. Existing strict offer/policy controls in
that selected test still pass. Format05dc50/b21d56 exit=0 consumed before compile.
No Node transport/admission/VM/issuer/process-tree/native or full-bank claim.
Initial atomic patch failed due formatted export line and changed no code;
source readback confirmed state before applying the corrected owned patch.

Book/live/task/INDEX/pointer sync; README commands/public product wire/schema/
SDK/macros stable. Native4.4/full CI/fresh API38.3 later. No general lesson;
scoped data/late-inspection boundary promoted here.

Final pagesd75acd/book17ff40/historical API cacheb47c3f/diff015ecf exit=0.
No fresh API/full CI or source changes after focused codec controls.
