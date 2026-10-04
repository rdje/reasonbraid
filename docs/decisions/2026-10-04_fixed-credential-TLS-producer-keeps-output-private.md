---
answers:
  - How does the actual TLS fixture carry a protected key without a header file?
  - Which held inputs and actual child evidence precede response admission?
  - Does local credential transport authorize production spend?
---
# Fixed credential TLS producer keeps output private

- **Type:** `implementation + actual native synthetic TLS qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.2.3.2.2.2`, REPAIR-0712.
- **Status:** one actual protected synthetic TLS POST qualifies locally; adverse
  native cases and host provider-attempt accounting remain separate owners.

## Fixed fixture and held input contract

`scripts/harness_provider_fixture.py` exposes only a trusted host fixture
primitive. The endpoint is exactly `https://provider.example.invalid/v1/responses`;
public curl connect-to maps that original TLS name to an explicitly supplied
loopback port. No guest selects a destination, model, runtime or credential.
Only a synthetic-prefixed held key is admitted. This prefix is a local guard,
not cryptographic evidence about a credential's origin. The diagnostic creates
its own UUID synthetic key and never discovers operator credentials.

FixtureRuntime opens the distinct provider-curl role and binds it to its own
consumed actual version/backend query: installed curl8.22.0/OpenSSL3.6.4, checked
held/named metadata before and after. A raw Executable or caller receipt cannot
substitute for that object. Installed binaries/libraries are necessary read-only
OS/toolchain inputs; no installation, foreign-repository write, source or build
inspection is used. This preserves the trusted operator/toolchain premise.

Typed request validation precedes synthetic key creation. The checked key lease
refuses exact known-key reflection before request persistence. Private body and
CA files are owner-only regular files, held read-only/no-follow/CLOEXEC on the
repository volume. HeldBytes binds the directory, held/named identity, metadata,
complete exact bytes and bounded extent, checking before and after consumption.
Full pread checks leave the shared cursor untouched; rewind precedes curl's
Darwin /dev/fd opens. Named same-byte replacement still refuses. No new header
file is created; API-key source and fixture TLS private key stay private.

## Actual monitored child and private response

Fixed32 arguments use config stdin for Authorization, data-binary for the held
body descriptor and cacert for the held CA descriptor. Only those two explicit
file descriptors are inherited; the anonymous CredentialStdin becomes stdin.
The API key is absent from argv/env/response receipt/repr/digest. The earlier
actual stdin consumer independently qualified key-file FD exclusion through
this unchanged Popen inheritance contract; this TLS run observes the fixed
arguments and compares Authorization privately at the server, without claiming
an inspection of curl's internal descriptor table.

-q disables default config; private minimal HOME/TMP/LANG/PATH, no proxy, HTTPS
only, no retries or followed redirects, HTTP1.1 and strict TLS1.3 minimum/maximum
are fixed. Curl work timeout3s/connect timeout2s; sampled host CPU2s/current
footprint128MiB with a six-second work deadline bounded by the lease deadline.
Sampling runs every20ms; combined output is capped at16384B.
This diagnostic's combined cap is smaller than the private filter's1MiB grammar
limit: it qualifies this fixed response, not1MiB production streaming. There is
no hard cap, peak memory, escaped descendant or whole-tree accounting claim.

Wrapper keeps the lease/source/files/runtime owned through child cleanup and
checks them again before AcceptedStream. Only the actual private engine's
stdout/stderr/process result enters the response filter. Complete cleanup,
status200/TLS verification0/redirect0/type/strict SSE/reflection admission precede
return of original private response bytes. Refusal exposes one coarse fixed
error, no raw diagnostic or retry. A CleanupPending exception transfers the
actual owned handle to the trusted caller; it never becomes accepted data.

The repeatable diagnostic wraps every monitored child, including certificate
and runtime queries, so pending direct reaping is consumed while input scopes
remain held. Cleanup may outlast the work deadline, waits while actual direct
reaping is pending, defers interruption, and grants no hard cleanup deadline or
success. Unknown group confirmation refuses even if the leader was reaped.
Pure controls exercise this ownership; actual native positive has no pending
cleanup. The next leaf owns the actual adverse response/lifecycle matrix.

Custom synthetic CA is a **fixture-only override**, not the profile's requested
system trust qualification or a production transport path. External provider
calls, provider ID/usage semantics, spend/reservation/journal authority, guest
launch and node opt-in remain unqualified. In particular, successful Authorization
comparison at the fixture does not authorize a real provider call.

## Reproduction and measured evidence

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_fixture.py
```

No arguments, operator credential, public HTTP destination or VM are needed.
One fresh native run generates private TLS material, queries the held provider
runtime, then performs one exact169B POST over TLSv1.3 with one exact synthetic
Authorization header. Three public children total (generation/query/TLS), one
fixture HTTP POST, zero external provider calls/VM starts. All children/groups/
pipes/descriptors and server threads consumed, handler errors0/stderr0; source
key/body/certificate unchanged and no header file. Six-event2024B response is
byte-exact, actual combined output2068B, public receipt contains counts and false
ID/usage/auth/transport/launch fields only.

Eleven new controls and89 affected controls pass, zero skips. Ten modules cover
fixture/TLS/runtime/stdin/response/credential/profile/monitor/store/broker.
First broader invocation used module-qualified imports without the repository's
flat helper roots: Ran48 with five loader errors, retained in the initial log.
Corrected explicit scripts and scripts/tests roots produce89/OK. First commit
hook reports a generic-api-key match on resource-unit prose at line55, with no
credential there; rewrite that sentence, retain redacted finding and pass the
unchanged staged secret scan without an allowlist. Private current
readback verifies held sources/stdin EOF/closed descriptors with zero additional
child or HTTP starts, plus15 exact type/cleanup/request predicate refusals.

Final native work: `target/harness-gateway-probes/provider-fixture/37efd86b21c446bfaba2fd458d77e7ad`.
Immutable native-receipt.json: 5591 B/SHA `98b9f4f31334c57899b845aec9d9d9801e750030f23892736425a8663e4151ef`.
Public certificate: 1135 B/SHA `1ccdc614fb3dcab1447fd8b4b7aeaee9b62084ba60f6748a3666f3c8ce6edda4`.
Config reference SHA `d46c2dc53e0659b4b77afe06122e03b3b49c6aa5698c705eeadc45381f986788`; request169B, no public request/response/key
hash. Private key bytes and their hashes are never printed.
Final affected log `target/peer_harness_provider_fixture_affected_controls_final_v3.log`
SHA `52d6a1ce30816b5e8ab5f6b635e536e88ef50036d836f932379842d07b11e3f3`.
Native final JSON/stderr0/final_proof.json share target/peer_harness_provider_fixture
prefix; work/current-proof.json verifies current predicates and exact source
SHAs. Prior positive and private evidence retained without being silently replaced.

Next `.4.3.2.2.2.2.3.2.2.3` qualifies actual reflected/status/type/size/trust/
redirect/cancel/deadline/identity failures with consumed cleanup; host attempt
ID/usage/spend authority remains `.4.3.2.2.2.3` before production dispatch.
