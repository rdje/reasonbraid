---
answers:
  - Do reflected credentials refuse through an actual TLS child?
  - What happens to partial, redirected and oversized provider responses?
  - Which cleanup and source facts qualify the adverse response matrix?
---
# Actual TLS response refusals keep reflection private

- **Type:** `actual native synthetic adverse response qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.1`, REPAIR-0713.
- **Status:** positive plus nine actual adverse TLS responses qualify locally;
  trust/cancel/deadline/identity lifecycle remains child .3.2.

## Fixed actual producer, not fabricated cleanup evidence

Extend the existing private fixture server with a fixed response_case selector.
Unknown/non-string selectors refuse before opening TLS or a server. No arbitrary
provider endpoint or guest-supplied response program is added. The repeatable
`scripts/probe_harness_provider_adverse_responses.py` generates its own private
TLS material and synthetic UUID API key, validates input before key creation,
checks key reflection before private request persistence, and uses the unchanged
held body/CA/runtime/anonymous stdin/fixed32-argument actual transport.

One positive and nine adverse children each make exactly one matching171B POST
with one privately compared Authorization header over TLSv1.3. No key in input,
argv/env/error/receipt/digest; no header or raw response file. Actual monitor
output/evidence is captured privately before admission, with exact fixed body
and terminal status/trust/redirect/type metadata compared for complete cases.
The actual engine result enters AcceptedStream directly. A refusal must be the
fixed coarse error with no accepted data; no retry or follow occurs.

| Fixed case | Actual child output | Admission |
| --- | --- | --- |
| positive | exact six-event2024B +44B metadata | accepted exact original response |
| raw key in JSON value | exact136B combined | coarse refusal |
| Unicode-escaped key in value | exact343B combined | coarse refusal |
| Unicode-escaped key in field name | exact345B combined | coarse refusal |
| HTTP500 | exact2068B combined | coarse refusal |
| HTTP302 with forbidden follow target | exact2068B/one original POST/no follow | coarse refusal |
| application/json content type | exact2067B combined | coarse refusal |
| duplicate JSON type field | exact107B combined | coarse refusal |
| SSE missing final blank delimiter | exact2067B combined | coarse refusal |
| body16448B above diagnostic cap | retained16384B/observed16385B/partial | output_limit/coarse refusal |

Sizes in the reflection rows are the actual generated key length in this run;
they are counts, not key fingerprints or general response-size constants.
Normal complete cases exit0 with complete pipes/final CPU/consumed group and
leader. Oversize stops at the existing combined output guard, exits-15, reports
output_complete false; it is never promoted to completed response or full final
accounting. Both group signals and direct reaping are confirmed. Every case has
one credential HTTP child and one POST, handler errors0/disconnects0/stderr0.

Sampled CPU2s/current footprint128MiB/20ms, per-call lease deadline5s (wrapper
maximum6s) and combined output16384B remain finite guards. Curl work/connect
limits3s/2s, strict TLS1.3, no proxy/retry/follow, private HOME/TMP and exactly two
held file descriptors are unchanged. No hard cap, peak/tree accounting or
memory erasure is claimed. Fixture CA remains distinct from system trust.

## Ownership, typed judgment and private readback

All12 actual public children (generation/query/ten HTTP children), groups/pipes/
held FDs and ten server lifecycles are consumed. Private body/CA checks are exact
and cursor-independent before and after; source key/body/certificate unchanged.
The diagnostic keeps all scopes during pending cleanup, defers interruption and
waits for actual direct reaping without a hard cleanup deadline. This run has no
pending or unknown cleanup; actual trust/cancel/deadline/identity cases follow.

Public rows retain only fixed case labels, primitive counts/observations and
actual resource/cleanup receipt, never raw reflected stdout/stderr/SSE/key/hash.
The known reflected responses are held only in trusted memory and discarded
from the observation collection after classification. Python memory zeroization
is not asserted. Parsed provider IDs/usage and guest console remain data; the
matrix is not a source of spend, dispatch or accounting authority.

Qualification checks exact Boolean/count types, full case set, one child/POST,
request/Authorization/TLS identity, exact private byte match and complete cleanup.
Complete cases tie observed/retained totals to planned bounded body plus fixed
metadata. Oversize requires actual guard/partial/counter/resource evidence with
no hard/peak/tree success. Missing/extra/retried/followed/accepted adverse or
unknown cleanup/resource claims refuse. These predicates validate trusted host
observations, not authenticate an arbitrary guest dictionary.

Seven new controls and96 affected controls pass, zero skips; final focused seven
also pass after reusing the shared synthetic test credential. Eleven modules
cover response matrix/positive producer/TLS/runtime/stdin/response/credential/
profile/monitor/store/broker. Private current proof verifies current source
identities/complete request/CA/key equality/stdin exact+EOF/FD closure, with zero
additional child/HTTP starts and25 predicate mutations refusing.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_adverse_responses.py
```

No operator key, public HTTP destination or VM is accessed. External provider0/
VM0 and production/auth/launch false; local fixture posts10 are explicit.
Raw diagnostic data remains private, even in a failed case.

Native work: `target/harness-gateway-probes/provider-adverse-responses/969e19148609405298bf5696e78a36bc`.
Immutable native-receipt.json: 20610 B/SHA `0b6118ec2e05d0075d47c7663e06109350308c4a08e40658023fb1d10653b7d0`.
Public certificate: 1135 B/SHA `24bd4527ba1f90378b9d7857c371f62164c8a433f05c6c6c90afcf7fe5d52848`.
Config reference SHA `eac862a02dbf1889363fea02d468d5dd4a8a6e568850ea1a55000d6f93bcfa81`; request171B/no public body/key hash.
Affected log `target/peer_harness_provider_adverse_responses_affected_controls_final.log`
SHA `16210773b16750c8aca87f0e8cb881e5085117c599d0e9a1aef9cf6640fdf84e`.
Native_first JSON/stderr0/final_proof.json share the target/peer_harness_provider_adverse_responses
prefix; work/current-proof.json stores current predicate and source-module pins.

Next `.4.3.2.2.2.2.3.2.2.3.2` owns actual trust/lower-version/cancel/deadline/
identity and owned cleanup controls. Host ID/usage/aggregate spend/journal remains
`.4.3.2.2.2.3`; this matrix does not enable production dispatch or node selection.
