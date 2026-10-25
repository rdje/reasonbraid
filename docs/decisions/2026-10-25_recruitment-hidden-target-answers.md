---
answers:
  - How does a response to an unoffered foreign call compare with an absent id?
  - Do offered foreign declines still receive their original refusal?
  - Do caller identity errors depend on the target call's existence?
  - Are recruitment hidden-target answers natively qualified?
---
# Recruitment hidden-target answers

Response owner: PEER-COLLAB.4.3.2.2.2.3.10.1; REASONBRAID-REPAIR-0765.
Close/inspection implementation owners:10.3/10.4; later native qualification10.2.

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
