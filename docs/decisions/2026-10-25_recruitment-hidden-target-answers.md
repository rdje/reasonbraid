---
answers:
  - How does a response to an unoffered foreign call compare with an absent id?
  - Do offered foreign declines still receive their original refusal?
  - Do caller identity errors depend on the target call's existence?
  - Are recruitment hidden-target answers natively qualified?
  - Does call inspection retain its caller's lifetime?
  - Are inspection storage failures disguised as hidden targets?
---
# Recruitment hidden-target answers

Implementation owners: PEER-COLLAB.4.3.2.2.2.3.10.1/R0765,10.3/R0766,
10.4/R0767. Native qualification10.2/20.9.1/38.3 remains pending.

Qualification follow-through2026-10-30: R1064/.10.5 removes the obsolete
unscoped call/fetch helpers left after guarded inspection replaced their last
caller. The default-feature server/messages target now compiles without warnings,
a compile-only check. Actual hidden-target/permission/lifetime/fault scenarios
remain pending under the original native owners. Command, evidence and scope
are recorded once in .10.5; the dated sections below retain their earlier stage.

The response core previously returned absent404 before role enrollment/liveness,
but known unoffered foreign calls reached unauthorized403 after candidate and
response-kind checks. This was a source-level response contrast; no native
information disclosure was claimed from that review alone.

The core now resolves caller enrollment and a preliminary retirement refusal
independently of target routing. On the retained guarded connection it checks
local membership or a durable offer before candidate, response-kind or fresh
caller-specific refusals. An unoffered foreign call receives the same404
not_found message template as an absent call, echoing only the submitted id.
An offered foreign non-join retains403; offered join consent/window/eligibility
and local visible errors keep their existing behavior. Complete existing response
scopes, call-row locking, fresh retirement and admitted response/card writes
remain. The preliminary identity read does not replace the fresh guarded check.
HTTP and MCP share this core; MCP admitted-call quota remains independent.

The existing public federation-request control now asserts hidden/absent join
and decline response templates and zero rows for the unoffered role. Those
assertions are authored but unexecuted; cargo fmt -p reasonbraid-server -- --check
passes as syntax/format smoke only. Type/native HTTP/MCP, caller lifetime,
visibility and no-write qualification remains10.2/38.3 for the later batch.
Close and inspection still have separate source response contrasts, owned by
10.3/10.4 before live peer use. No all-surface, timing-based, provider or Internet
nondisclosure qualification follows. Rustdoc remains a labelled prior snapshot.

## Close visibility — R0766

Owner: PEER-COLLAB.4.3.2.2.2.3.10.3.

Close previously returned a non-open call's state before authorizing the closer,
while known open unauthorized callers got403 and absent calls404. It now checks
visibility before exposing state: a named initiator, current local member or a
role with a durable offer can see the call; a foreign tenant administrator can
establish visibility through the actual close admission. Visibility selects the denial shape, not close permission. Actual admission
precedes state for every caller. A local unprivileged joiner receives403 for
open or closed calls; previously a closed call exposed409 before authorization.
Eligible closers keep closed409; invitation/panel/minimum/guard semantics remain.

Unknown/foreign callers without visibility or close authority receive the
absent404 template for open and closed targets. Preliminary role retirement is
independent of target routing; fresh hidden-caller binding/lifetime refusals are
concealed. A hidden denial can commit its ordinary denied admission, without a
panel/status effect. Authorized already-closed refusals retain no committed
admissions: tentative admissions roll back with the outer refusal. An ordinary
denial can commit its admission regardless of call state. Close authority is
evaluated once.

The existing public close scenario gains foreign open/closed/absent template
and no-panel assertions, while retaining its local joiner403 and revoked
initiator403 controls. These assertions are authored but unexecuted. The fast
syntax/format check passes; type/native visibility/admission/lifetime controls
remain10.2/38.3 for the later batch. Inspection10.4 is still pending; no wider
nondisclosure qualification is promoted.

The close reader of recruitment_offers checks only EXISTS for the guarded call
and the acting role. Offers derive tenant ownership through recruitment_calls;
that call is already bound to the retained Exclusive target scope. The lookup
selects403 versus hidden404 for a denied close; it grants neither close authority
nor access to call state. The registry-read baseline records close_call_core as
this additional bounded reader, with the table population unchanged.

## Guarded inspection — R0767

Owner: PEER-COLLAB.4.3.2.2.2.3.10.4; lifetime implementation consolidated from20.9.1.

Inspection previously returned absent404 or known unauthorized403 and used
is_ok on owner authorization, masking store faults. Permission committed on a
separate transaction before independent pool body queries, retaining no foreign
caller lifetime after the HTTP middleware.

The handler now rejects unenrolled/early retired callers independently of target
lookup, discovers minimal call/caller routing and retains all Shared scopes.
The call is locked/read only in its declared tenant. Fresh binding, retirement
and enrollment checks precede the ordinary owner probe and body queries, all on
one borrowed connection. The existing named-initiator or actual tenant-admin
permission and successful JSON body remain. Hidden/absent404 use the same
submitted-id template; non-initiator fresh caller refusals are concealed, while
real guard/store faults propagate. The owner probe retains its audit and denial
metric; denied hidden probes can commit, but body/read failures roll back.
No frozen-read exception, new grant, SDK signature or schema is introduced.
Principal routing and the guarded read share one existing fifteen-second budget;
preliminary enrollment/call-ID lookups precede it. READ COMMITTED does not become
a transaction-wide snapshot.

The existing public close/inspection scenario now asserts hidden/absent GETs
for open and closed calls while retaining the legitimate inspection-body checks.
Those native assertions are authored but unexecuted. Syntax/format smoke passes;
type/native HTTP, caller-first/retirement-first, audit/body-failure and permission
controls remain10.2/20.9.1/38.3 for the later batch. Rustdoc remains the labelled
prior snapshot. No broad or timing-based nondisclosure qualification is claimed.
