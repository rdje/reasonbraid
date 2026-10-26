---
answers:
  - Which private provider completion identity and token facts are admitted?
  - Can a guest dictionary or a different credential lease forge completion facts?
  - How do missing counts, zero and reasoning breakdowns map to host usage?
  - Does a completed provider response certify an agent turn or spending authority?
  - Which producer and durable accounting work remains after the prepared contract?
---
# Prepared host completion facts

Owner: PEER-COLLAB.4.3.2.2.2.3.2.1; REASONBRAID-REPAIR-0778.

R0778 adds scripts/harness_provider_receipt.py after the existing private SSE
filter. AcceptedStream retains the exact originating CredentialLease and checks
it on request. CompletedResponse accepts only that exact stream type and lease,
checking the held request/profile/credential/cancel/deadline before and after
semantic admission. Different leases with identical bytes are not equivalent.
The returned immutable snapshot retains the original ValidatedRequest object
association. Guest dictionaries, closed/swapped/cancelled leases cannot replace
that local host contract. This is trusted in-process association, not cryptographic
producer authentication or a sandbox against adversarial code in the host process.

Completion requires one final response.completed with a nested response object,
status completed, bounded ASCII identifier and no contradictory error/incomplete
details. Earlier response.created/in_progress ids must agree. Any failed,
incomplete, cancelled or error event, duplicate terminal or event after completion
refuses. The local256-byte identifier policy makes no fixed resp_ prefix claim.
The [official streaming reference](https://developers.openai.com/api/reference/resources/responses/streaming-events)
was fetched2026-10-26 through OpenAI Docs; its completion event carries the response
id/status, with failed/incomplete events distinct. Unknown unconsumed provider
fields remain private data, not added execution or accounting authority.

Input/output token dimensions preserve exact nonnegative signed64-representable
integers independently. Missing/null/wrong-type/Boolean/negative/overflow counts
stay unknown. No coercion, clamp, inferred zero, cost/confidence or reservation
input is admitted. total_tokens and cached/reasoning details do not reconstruct
absent dimensions or get added to totals. Official [output-count guidance](https://developers.openai.com/api/docs/guides/token-counting#understand-output-token-counts),
fetched2026-10-26, establishes that Responses output_tokens includes generated
output beyond visible text. This Responses mapping takes that total directly;
Rust SDK1 CLI normalization and channel7 types are unchanged.

The immutable snapshot exposes private provider id and copied whole dimensions
to host code, with a redacted repr/observation receipt containing no id, body,
credential or hash. It grants no dispatch, budget, transport, authorization,
production or launch authority. Completed provider response is not a verdict that
an agent turn/goal is finished; no provider tool event is executed. Reconstructing
facts never replenishes allowance or authorizes a retry.

One selected Python module0fb7b9 returns0:6 tests/0 failures in0.115s. Cases
cover private immutable/copy behavior/request identity, forged dictionaries,
identical-byte swapped and closed leases, missing/invalid/partial/zero/boundary
counts with no reasoning double-addition, terminal contradictions, bounded opaque
ids and cancellation during parse. Child evidence is synthetic;0 HTTP/TLS/VM/
runtime children or live provider calls are started. The normal required script
controls still run on commit. No broad native suite or Rust compile is claimed.

The current fixed synthetic TLS producer returns AcceptedStream as before.
Actual producer receipt/attempt attribution follows3.2.2; its later native
qualification3.2.3 retains central6/native-trust8/38.3 prerequisites before live
admission. Durable admitted aggregate spending/ledger is3.3, actual integration3.4.
A semantic parser alone cannot authenticate a guest accounting claim or qualify
live provider billing. Macro statuses and G6/G7/G8 evidence remain unchanged.
