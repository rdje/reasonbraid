---
answers:
  - How is broker preparation versioned without enabling protocol1 execution?
  - Which host-selected provider bounds and certificate labels reach broker preparation?
  - Has an actual Rust broker preparation frame been decoded by Python?
---
# Explicit versioned guest broker preparation data

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.1; REASONBRAID-REPAIR-0842.

Context: c17a48a2/R0841 data decoder closes before this clean selection. Broker
lifecycle2.3 is split before code: versioned preparation codec1, protected guest/
provider/CA/request-reader owner2, original readiness/sole-parent/call exchange3,
explicit Node launch/channel/once4. Node body/hold3, protected Dispatch/producer/
completion4, uncertainty5, execution/reply4 and native4.4 remain separate. Current
roadmap14/17.4 and adapter contracts retain their actual qualification gates.

Decision: original PreparedHostGuest.broker_preparation_frame encodes bounded
length-prefixed protocol2 prepare_guest_broker with original scope/current guest
configuration and host-selected provider policy plus canonical fixture CA path.
Provider exact fields profile/certificate/port/lifetime_ms/maximum. Maximum exact
fields calls/input_tokens/output_tokens/wall_clock_seconds/request_bytes/
response_bytes; one call and positive finite i64-range values. CA/profile paths
must differ, provider lifetime <=guest lifetime and call wall maximum. Original
preparation checks bracket encoding; no freshness/authority is stored in data.

Python harness_guest_broker.parse_offer strictly validates exact version/schema/
JSON/paths/types/nested bounds and reuses old guest configuration parsing.
Nested frozen labels have value-free repr. The existing protocol1 launcher/
worker is unchanged and rejects protocol2; this library encodes/sends no grant,
opens no profile/CA/key, reserves no hold and starts no VM/provider. Protected
original inputs/channel/fresh Node gates remain mandatory. Fixture CA is only
operator data here; actual file/certificate/TLS ownership follows in later work.

Focused Python actual88c847 exit=0/full:3tests0.002s, strict positive/nested
immutability/legacy refusal and missing/unknown/duplicate/nonfinite/type/path/
extent/lifetime/maxima adversarial matrix. Raw/result retained
 target/guest_broker_codec_2026-10-26/python-1.
Selected cargo test -p reasonbraid-node --test worker_delivery
 bound_guest_preparation_retains_original --locked actual519a21 exit=0/full,
1test0.16s/compile1m09/no warnings. Raw/result
 target/guest_broker_codec_2026-10-26/rust-1. Actual original Node/stub/SQLite/
local owner encodes a frame, isolated Python decodes exact policy via stdin and
rejects it through legacy parser, exact decoder child consumed before assertions.
Invalid/equal CA paths and provider lifetime beyond guest refuse; original
protocol1 frame remains byte-identical, original root/clock/unknown recovery/
no-event assertions still pass. No actual broker worker/VM/provider/central
issuer/process-tree/native qualification. Formattinga1676d/ac0264 exit=0 consumed
before selected compile. No source changes afterward or broad-bank repetition.

Book/live/task/INDEX/pointer sync; public wire/SDK/schema/macros/README commands
unchanged. Later native4.4/full CI/fresh API38.3 retain owners. No general lesson;
scoped cross-language/versioning decision promoted here.

Final pages3eb5de/book9f10db/historical API cache293307/diff185d41 exit=0.
No fresh rustdoc/full bank or source changes after selected checks.
