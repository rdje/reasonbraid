---
answers:
  - How does the fixed trusted producer return private completed provider facts?
  - Can a caller replace its engine receipt or provider response with a dictionary?
  - Does semantic refusal retry a provider request or hide pending cleanup?
  - Is the original fixed dispatch interface preserved?
  - What still separates completion wiring from native/live spending authority?
---
# Fixed producer completion path

Owner: PEER-COLLAB.4.3.2.2.2.3.2.2; REASONBRAID-REPAIR-0779.

harness_provider_fixture.dispatch_completed is an opt-in wrapper around the
existing fixed dispatch. It takes the same held host inputs, invokes dispatch
once and constructs CompletedResponse from that returned AcceptedStream and
exact originating lease. The return is completion facts plus the original
actual host engine evidence. No caller process/response dictionary is accepted
as an argument. The dispatch's existing exact stdin/lease/runtime/request/CA/
work/route checks remain the source of trust, and no alternate destination,
model, runtime, credential source or production path is enabled.

The original dispatch and existing native probes keep their API/return shape.
The wrapper does not parse a guest console, mint spending permission or convert
child resource observations into provider token counts. Completion id/counts
come only from the admitted private stream; changing the returned process
observation cannot change the immutable completion facts.

A completed transport is not necessarily valid completion semantics. A terminal
contradiction or incomplete semantic stream is refused after the one dispatch,
with no retry. Partial/unknown cleanup is refused by the existing stream filter.
CleanupPending propagates unchanged with its original owned child/receipt;
caller cleanup custody is preserved. Cancellation after dispatch but before
semantic admission also refuses without contacting the provider again. No
allowance is replenished or zero-charge verdict is inferred on any refusal.

One focused Python module573bb7 returns0:5 tests/0 failures in0.083s. It uses
synthetic engine output/evidence and the existing protected input fixture, not
actual transport children. Controls cover exact returned evidence identity and
request/stdin/FD origin, private immutable token facts, caller dictionary/wrong
source refusal before engine start, incomplete/conflicting stream refusal after
one call, partial evidence, unchanged pending cleanup and cancellation between
transport/admission. The normal required SCRIPT-CONTROLS still run on commit.
No broad/native suite, VM, HTTP/TLS child or real credential/provider is invoked.

This is implementation/wiring qualification. Prior actual fixed TLS/lifecycle
results remain bound to their original scope; they do not qualify these changed
sources. Native receipt/attempt attribution3.2.3 and central6/native-trust8/38.3
remain before actual live admission. Durable authorized aggregate spend/journal
is3.3 and integration3.4. Completion facts remain private data with false
accounting/authorization/transport/launch authority flags; SDK1, channel7,
macro statuses and release/provider-billing claims are unchanged.
