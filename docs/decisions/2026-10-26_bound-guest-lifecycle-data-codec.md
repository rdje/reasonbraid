---
answers:
  - How does original Node guest preparation encode its private offer?
  - What readiness data matches an original guest scope?
  - Does parsing guest readiness prove worker origin or authorize execution?
---
# Bound guest lifecycle data codec

Owner: PEER-COLLAB.4.3.2.2.2.4.3.3.3.1; REASONBRAID-REPAIR-0833.
Context: cleanfd23b6bf/R0832 hooks5652d3/postb2da37 before activation997269.
Python producer23b2e4 and current Rust prepared/private lifecycle contracts
5a137a/6f781a, roadmap11/17.4/book reviewed before code. Split actual fixed
process lane: lifecycle codec first, exact child/transport/cleanup owner second.

Decision: original PreparedHostGuest.preparation_frame() encodes protocol1,
prepare_guest, original scope_id and exact operator runtime_profile/artifacts/
port/lifetime_ms as one4-byte big-endian length plus bounded JSON payload1..4096.
No caller-supplied identity or command/endpoint/receipt fields. Source/program/
original remaining-wall checks surround encoding; copied frame is data only,
not a grant or proof of actual transmission/consumption. This method writes no
channel and creates no child or ledger fact.

parse_readiness() accepts a JSON payload (without length prefix), checks the
same original preparation before/after, and requires exact protocol1/kind
guest_ready/original scope. Unknown/missing/duplicate/malformed/nonfinite/type/
size/foreign/selector data refuses coarsely. GuestControlReady has immutable
private fields/static Debug/read-only scope label. It is deserializable data,
not proof that the original worker/channel produced it, a readiness consumption
capability or permission to execute/settle. Future fixed process owner must bind
actual original receive/once/lifecycle/time and fresh Node gates separately.

Verification: cargo test -p reasonbraid-node --test worker_delivery
bound_guest_preparation_retains_original --locked, actualc80861 exit=0/full,
one selected control0.02s, compile1m13s, zero warnings. Raw/result under
target/guest_lifecycle_codec_2026-10-26/run-1. Actual Node/SQLite/local/stub
control covers exact original frame/schema/label, fixed producer payload and
private Debug, missing/duplicate/unknown/foreign/type/overflow/invalid UTF8/
extra JSON/oversize/selector refusal. Original scope/parent/clock/fresh borrow,
no extra fact/debit/event/terminal, drop unknown/no safe redelivery preserved.
Format1c44ff/diff25174f exit=0; no source edits after check launch. Python
producer/parser contracts23b2e4/f1fe7e carry, no cross-process qualification from
this data layer. No actual worker/VM/model/provider/usage/full CI claim.
Final pagesc3ceee/book62d831 exit=0; historical cached API restored separately,
fresh Rustdoc/full bank later.

Consequences: original fixed child/transport/cleanup custody3.3.3.2 follows;
no started child is introduced without its full matching finish/drop owner.
Book/live/task/INDEX/pointer synchronized, no normal README command/default
route/SDK/wire/schema/macro qualification change. No general lesson promoted.
