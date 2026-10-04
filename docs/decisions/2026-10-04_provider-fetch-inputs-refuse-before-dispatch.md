---
answers:
  - Why does the no-NIC guest still need a nested provider input boundary?
  - Which text and local-function Responses shapes are accepted and which retrieval paths refuse?
  - What proves the stricter boundary preserves actual Codex requests without enabling production?
---
# Provider fetch inputs refuse before dispatch

- **Type:** `defect + repair + typed input qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.2.1`, REPAIR-0706.
- **Status:** strict nested input boundary qualified locally; protected production
  endpoint/model/credential reference and actual TLS fixture transport remain next.

## Reproduced root cause and public contract

Synthetic broker safe_body verified route/model/store/stream/tools but accepted
any list as input. Pure native census reproduces acceptance of nested input_image
image_url, input_file file_url and mcp_call items; no credential read, network or
provider call occurs. No-NIC confinement does not by itself prevent a provider
from fetching an input URL after the host forwards a request.

The official [file inputs guide](https://developers.openai.com/api/docs/guides/file-inputs)
supports input_file/file_url; [images guide](https://developers.openai.com/api/docs/guides/images-vision)
shows input_image/image_url. These are provider API input capabilities, not proof
that this synthetic census actually fetched anything. The risk is the previously
accepted request shape. Root cause is the shallow list check, not guest networking
or production opt-in. Existing diagnostic qualifications never authorized
credential-bearing production transport; the gap was already owned by this boundary.

## Exact fixed subset and limits

New `scripts/harness_provider_input.py` validates every nested value before shared
broker encoding/credential reflection check/call charge/transport. It raises fixed
refusal reasons; broker translates them to `typed provider input refused`, without
reflecting paths, data or credentials. Existing route/model/tool reasons stay intact.
Shared FUNCTIONS is one immutable set of the seven measured local function names.
Names declare a local tool surface; validation never executes or authorizes actions.

Iterative structural admission bounds depth32/value nodes16384/collection1024/
UTF-8 text65536B, rejects cycles through the depth guard, surrogates/NUL/nonfinite
values and non-JSON types. The existing2MiB raw/encoded request bound remains.
Input is at most1024 items; a non-empty content list is at most64 parts. Bounded
recursive schema/content visitors run only after this structural admission.

Accepted shapes: message with explicit/implicit message type, one of system/
developer/user/assistant roles, literal string content or input_text/output_text
parts. Output annotations must be absent or empty. Optional bounded id/status
fields use explicit grammar. Function-call history has a known local name,
call_id and string arguments; function output has call_id and **string** output.
These are history data, never host execution requests. Text may contain literal
URLs without becoming input_image/input_file/remote fetch fields.

Stateless reasoning history accepts explicit reasoning id/summary_text list and
bounded opaque encrypted_content. The [reasoning guide](https://developers.openai.com/api/docs/guides/reasoning)
explains the opaque replay field; this validator does not decode its reasoning
semantics. Empty summaries are allowed. Only reasoning.encrypted_content include
is accepted; stored conversation/previous-response references and other item kinds
are refused. This is a measured subset, not all current/future Responses API types.

Function declarations accept only type/name/parameters and optional description/
boolean strict. Schemas accept a finite type/description/properties/required/
boolean additionalProperties/items/scalar enum/anyOf subset; unknown keywords,
$ref/$defs/remote references and duplicate function names refuse. Keys/descriptions
are data. This is bounded shape validation, not general JSON Schema evaluation.
[Function calling](https://developers.openai.com/api/docs/guides/function-calling)
documents local call_id/arguments/output and parameter schema forms used here.
Future CLI/provider shapes require new controls and qualification, not silent passthrough.

Top-level model/string and nonstored streaming booleans are typed; only auto/none
tool choice and boolean parallel choice are accepted. Reasoning effort/summary,
include/cache key and at most32 string client-metadata values have explicit fields
and bounds. Outer broker still fixes exact model and admitted output ceiling;
standalone validation also rejects output bool/zero/above4096. No guest-supplied
endpoint, authorization, background, conversation, previous_response_id or remote
tool configuration can appear as a new accepted field.

## Tools-first repair proof

First census accepts all three dangerous shapes; final census refuses all three,
preserving literal URL text **byte-identically**235B/SHA
489e0e274c06b41898bcc11ba60b6f3c90f80ade1355e0389608eb66d2b31471.
The prior captured Codex0.160.0 request29389B/SHA
7d4e837ec0d5cd32daa75ab277fefcd8f3d7333f4ea13d79f6f69926a308f12b
passes unchanged, including three typed messages/seven actual local schemas/
reasoning include/client metadata. Final pure validation reads no credential and
sends no provider call; it proves shapes and bytes, not live API acceptance.

One fresh actual fixed prepared guest through the stricter shared broker also
qualifies: all8 physical positives, exact one authenticated synthetic POST,
completed turn/200+403+403 and consumed cleanup. Current captured request29389B
SHA54b395b140c710bd08d7daa57af983fc5b57fe1b704bd6785fdf58af6dd9cff0
also validates byte-identically. Final standalone type refinements rejudge both
retained bodies/current guest; no second VM for pure predicate changes.
Elapsed1.994608917s/CPU1.7505025s/current2088667512B/93 samples,
completed0/final CPU/pipes/confirmed groups/reap,3977B stdout/stderr0.
Fixed guard/configuration unchanged; hard/peak/tree/production authority false.
Fresh full held source pins match. No real provider key/call/spend is used.

**Seven new/85 affected Python controls pass, zero skips.** Positive literal text,
function history/reasoning/schema forms; nested file/image/remote/stored references;
unknown schema fields/depth/nodes/UTF-8/collection/numeric/type budgets; broker
refuses before _transfer and calls_used stays0. Existing actual synthetic TLS/
redirect/reflection/cancellation and guest/VM/source/composite controls remain green.
Final complete log SHAe24fdaa818be01a5c9f72b965a891d5c9a9a1400a136b08cda99d6140aae2430.
Book/map/generated-page/path/ledger/diff checks pass. No Rust changed.

## Retained evidence and operational examples

Prefix `target/peer_harness_provider_input_`: census_first.json/census_final.json,
controls_first.log, affected_controls_first.log/final.log, native_first.json/stderr0,
final_proof.json. Fresh actual work:
`target/harness-gateway-probes/guest-regression/5e6e082757b54212b2cf14910949e17b`.
Immutable receipt SHAf52823e8a5a1c34cbeb966651ba7188ed1b916f616ab60c98d96920d49e9ecc8;
console SHA015ad4e5e7299778ba47c1c49f04b5451700168313c5029090fd9362f512fe5d.
Current final proof SHA9ae0c63231d490a64ca314cdc107a8692fcbea50b54f7c96a82672661bfa9f05.
All workers, VM, synthetic servers/broker/threads and FD results consumed.

Allowed message example:
`{"role":"user","content":[{"type":"input_text","text":"Explain https://example.invalid/ as text."}]}`.
Refused content example:
`{"role":"user","content":[{"type":"input_file","file_url":"https://example.invalid/private"}]}`.
These fragments are input items inside the existing fixed broker frame, not a
new request/endpoint interface. Unsupported multimodal types fail explicitly.
Bounded encrypted reasoning is replay data; no stored conversation is fetched.

Only project-local/private fixtures and retained diagnostics are written;
required OS/toolchain dependencies remain read-only external inputs. Production
endpoint/auth/input parent is still active: .2 protects operator-only TLS/model/
credential reference; .3 measures finite TLS/trust/redirect/reflection fixtures.
Authoritative spend/launcher/compiled SDK/actions/node/live leaves retain their
owners. This repair never invents credentials or enables a production/node profile;
G6/G7 and live categories remain unchanged.
