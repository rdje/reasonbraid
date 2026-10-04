---
answers:
  - Which bounded provider SSE bytes pass before any guest handoff?
  - How do raw and JSON-escaped key reflections refuse without diagnostics leaking them?
  - Does a parsed response qualify provider usage or actual transport evidence?
---
# Provider response filter is private data admission

- **Type:** `implementation + pure/native private filter qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.2.3.2.2.1`, REPAIR-0711.
- **Status:** bounded response/reflection filter qualifies; actual credential TLS
  producer and host accounting authority remain separate owners.

## Trusted evidence and bounded private bytes

New `scripts/harness_provider_response.py` accepts exact held CredentialLease,
private stdout/stderr and the trusted host caller's child receipt. Recheck bound
key/profile/request/deadline/cancel before and after parsing. Require completed0,
exact integer exit/counts, true reaped/groups/complete-output/final-CPU, monitored
trusted-direct-process, no hard/peak/tree/launch claim, and retained/observed bytes
both exactly equal supplied pipe extent. Unknown/partial/failed cleanup refuses.
Nonempty diagnostic or more than8192B refuses with fixed redacted error.

This checks data fields; **it does not authenticate their producer**. Caller must
supply actual host engine evidence, not a guest dictionary. Pure/native filter
fixture explicitly uses synthetic child evidence and starts0 children. Actual
host producer wiring is `.3.2.2.2`; spend/journal/ID/usage authority remains
`.4.3.2.2.2.3`. No dictionary validation grants spend, dispatch or a real child.

Combined stdout at most1MiB+1024B, nonempty response at most1MiB, terminal
metadata at most1024B. Marker and exact status200/TLS verification0/redirect0/
text-event-stream content type with optional UTF8 charset must match. Unknown
fields, extra/partial/nonterminal metadata, status302, wrong type/trust/refollow
refuse. Raw output stays private until all checks finish; no body/ID/usage/key/
fingerprint in receipt/repr/fixed error. No dispatch/network or file discovery.

## Measured SSE subset and reflection

Strict UTF8, normalize only CRLF for visiting while preserving original body
bytes; lone CR and missing final blank delimiter refuse. At most256 events,
one JSON data line per event, optional prior matching event label, bounded
comments. JSON object type is bounded response.* or error; present sequence
number must be exact nonnegative integer <=2^31-1. Strict JSON rejects duplicate
keys, nonfinite numbers, malformed data and excessive decoder recursion. Shared
structural visitor bounds depth32/nodes16384/list1024/key512B/text65536B,
rejecting NUL/surrogate/invalid values. These are framing/structure/type bounds,
not every Responses payload schema, ID/usage semantics or success determination.

Multiline data, id/retry/unknown SSE fields, empty/comment-only stream, mismatched
or repeated label, [DONE] and unsupported shapes refuse. New CLI/provider shapes
require qualification, rather than silent widening. Decoded events are data;
parsing a function/event does not execute it or authorize a remote action.
Primary public [OpenAI streaming guide](https://developers.openai.com/api/docs/guides/streaming-responses)
confirms Responses uses typed semantic SSE events, including output-text delta,
completion and error. This narrower measured transport grammar is local policy,
not a claim that the complete standard/API has this subset only.

Search exact held key bytes in bounded raw output, then in normalized decoded
JSON including keys and values. This catches ordinary raw and JSON Unicode-escape
reflection before returning original bytes. It is not a proof against arbitrary
covert encodings by a malicious trusted provider/host. No output/key digest is
emitted. AcceptedStream body property is read-only bytes; event property deep-
copies the private snapshot so caller edits do not change stored events/body.
Receipt exposes byte/event counts and false identifiers/usage/auth/transport/
launch qualification. No memory-erasure claim or account charge is invented.

Example admissible measured event and terminal host metadata:

```text
event: response.completed
data: {"type":"response.completed","sequence_number":0}


RB_PROVIDER_META
200
0
0
text/event-stream
```

This illustrates framing only. The event body does not prove completed work or
usage; SDK semantics and trusted provider-attempt accounting follow separately.

## Pure/private native evidence and controls

Existing local response_stream factory, used in prior actual Codex synthetic
turns, contains **six** events and2024B. First task plan said five; read the source
before implementation and correct that planned count, never promote it as fact.
Current native filter fixture preserves all2024 bytes/six events; no new CLI,
HTTP, TLS or VM is run. Synthetic child receipt is explicit. Eight pure refusals
cover raw/escaped value/escaped key/wrong type/redirect/partial metadata/duplicate
JSON/unknown cleanup; fixed errors never echo key. Returned event mutation leaves
stored snapshot unchanged. Actual private key envelope/source and held FD are
checked/closed; fresh independent private readback repeats admission and confirms
source unchanged with no public key bytes/hash. Calls0/actual children0/VM0.

**Nine new/55 affected controls pass, zero skips.** Positive six-event exact body,
data-only/comments/matching labels/CRLF/UTF8 charset; raw/JSON-escaped keys/values/
metadata; status/type/TLS/redirect/framing; integer versus Boolean child evidence/
partial/unreaped/nonzero/unknown cleanup/extent; duplicate/nonfinite/invalid UTF8/
surrogate/depth; malformed/multiline/id/[DONE]/sequence and response/event/text/
diagnostic bounds; key closed/replaced/expired/cancelled during parse. Existing
stdin/credential/profile/input/broker/actual prepared guest control modules pass;
broker controls use only their pre-existing synthetic loopback fixtures.
Final log SHA2c2df173b91c5307c146b11cca29fe9142e698981bfdcc25f6bda26d18f41ef1.
Book/map/generated-page/path/ledger/diff checks pass; no Rust changed, all jobs done.

Private work
`target/harness-gateway-probes/provider-response/228744457790473599a673e7f9d7732c`:
immutable native receipt1276B/SHA
b2a73e3d4ddbdd99377a5da686a12342314ae3ac53c0300ff80854ffc7044d29;
profile SHAffca7f23962d8329e00796cb00c6fb9ddd5da4f5ae53dd204d82182b24c6e4d3
contains reference, no key. Native-receipt/current-proof, response-fixture.sse
and private synthetic files retained; no body/key hash is in public observations.
Target prefix `target/peer_harness_provider_response_`: controls_first.log,
affected_controls_final.log, native_first.json, final_proof.json.
All data/temp/logs on repository volume, paths derive from current root.

Next `.4.3.2.2.2.2.3.2.2.2` supplies actual held request/CA/runtime/credential
stdin and observed TLS output; adverse lifecycle `.3` follows. Production dispatch
still waits for admitted spend/reservation/revocation/journal integration. No real
key/live provider/node/production/launch is enabled; G6/G7/live categories unchanged.
