---
answers:
  - How does Node collect completion only from its own granted fixed worker?
  - Can macOS reject read-timeout setup even when completion bytes remain queued?
  - Are missing nullable counts, unknown dimensions or decoded frames accounting proof?
  - Does collecting a late original completion renew spending admission?
---
# Original Node completion decoder

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.4.2.1; REASONBRAID-REPAIR-0817.

Clean3d3afc3d/86b9c2 precedes ownership3d13cb. The original seven-field Python
completion protocol, marker/grant custody and direct-child/source contracts
remain unchanged. Decoder/stopped data is split from durable fact resolution.2.

Native root before source: e0edfc exit0 Python settimeout accepts a closed peer,
but that uses a different mechanism and does not test native SO_RCVTIMEO.
Corrected b7d9fb exit=0 uses the public16B timeval/setsockopt: macOS rejects
SO_RCVTIMEO with errno22 after peer closure both empty and with queued bytes;
nonblocking read still returns queued-completion. Existing readiness timeout
behavior stays unchanged. Reusing that helper for completion would discard a
valid queued packet after the fixed worker exits. New completion read sets
local nonblocking mode and uses an absolute deadline with <=5ms polling, without
post-close timeout options. This is best effort, not a hard realtime guarantee.

HostFixtureWorker.receive_completion claims one attempt, requires its own
readiness/grant/committed marker and original child/channel, and checks held
source/work/interpreter before and after reading. It accepts no replacement
channel, result, usage or identity. EOF/partial/malformed/timeout/reuse closes
control, retaining conservative original custody. Collection may outlive
admission: receiving already-produced facts starts no work or policy renewal.
The same owner still needs finish/Drop to consume its exact direct child.

One four-byte prefix bounds JSON to1..4096B under a positive absolute<=5s.
Strict wire parsing requires all seven fields: protocol1/kind completed, original
scope/call, calls1, explicit nullable input/output counts0..i64MAX. Unknown and
duplicate fields, missing nullable fields, booleans/floats/negative/overflow/
opaque counts, foreign identity and another kind/version refuse. Required
nullable values use strict wire Value fields before exact conversion; omitted
Option fields are not silently admitted as unknown. Zero and explicit null
remain independent. No provider ID/body/key/text, guessed byte/time measurement
or public completion setter/constructor/serde/clone is added.

HostFixtureCompletion getters expose read-only sanitized data; a frame is not
standalone authority or a durable fact. StoppedHostFixture retains original
completion/attempted state through direct cleanup alongside original hold/
marker. No journal/event/root debit/refund/local settlement is written here.
Durable original completed/unknown/unused resolution remains sibling.2, then
closed-turn terminal/local.4.3. Native issuer/actual positive producer/async-cancel/
cap/old-journal proof3.3.4/38.3 still precedes activation; input bounds are not
proved by request bytes or a completion token count.

7904ae exit=0/full: cargo test -p reasonbraid-node --lib fixture_completion
--locked;3pass/0fail/0ignored/53filtered,31.39s compile/0.02s tests, zero warnings.
No code changed after launch. Native process/check/result remain under
target/host_fixture_completion_2026-10-26/run-1. Actual Unix pairs prove queued
complete frames after peer closure, independent null/zero/max counts, required/
strict schema, identity/count/duplicate/opaque refusal, zero/oversized/partial/
EOF framing and absolute/far/expired deadline handling. Peer data is synthetic;
no actual worker/producer/channel-origin, provider/model/VM/server/PG/full CI/
fresh Rustdoc is qualified by these decoder units. Runtime owner checks are
source-implemented and type-compiled; actual lifecycle faults remain native.

Book/live/tree/INDEX align; README objective/layout/commands, Rust8/Python7/
SDK1/server8/7/journal10/macros unchanged. No generic lesson or live route
promoted. Daily artifact cleanup .40 is scheduled at this clean boundary,
roughly24h after2026-10-25T16:23:10Z, before durable fact implementation.

Pagesada3c5/bookfb98cd/cached API4006c1 exit=0, sequential; no fresh Rustdoc.

Commit hookca3ed5 exits1 on a staged scan finding. Redacted reportb75fc7/
ee6b1a and line inspection4888af locate only count/refusal-plan prose in the
task tree. Same meaning reworded; no credential, allowlist, code, policy or
runtime-check change.
