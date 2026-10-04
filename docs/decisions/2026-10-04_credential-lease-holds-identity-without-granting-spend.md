---
answers:
  - When does a protected credential become readable for a validated request?
  - How are key replacement, cancellation and secret diagnostics refused?
  - Does a credential lease authorize spend or prove memory zeroization?
---
# Credential lease holds identity without granting spend

- **Type:** `implementation + native synthetic credential qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.2.2.2`, REPAIR-0708.
- **Status:** bounded protected lease and redacted stdin handoff qualify locally;
  actual TLS and dispatch authorization remain separate owners.

## Input before key access

New `scripts/harness_provider_credentials.py` binds a ValidatedRequest to the
exact held QualifiedProviderProfile object and its configuration SHA. Before
opening any key, validate the strict broker frame, fixed POST/Responses route,
operator model, bounded nested input, 2MiB request and 2048 output-token ceiling.
Read-only encoded property and an internal request digest bind admitted bytes;
recheck canonical input and profile identity before credential use. The digest
is internal request identity, never an emitted credential/config fingerprint.

CredentialLease first checks finite monotonic deadline, positive remainder at
most45s, and absent or exact threading.Event cancellation signal. Pre-cancel,
invalid signal, expired/nonfinite/bool deadline, malformed frame, wrong model,
nested remote input and raw unvalidated request refuse before key-file open.
Valid input **does not grant spend or dispatch permission**. The trusted caller
must enforce reservation and revocation at the actual dispatch boundary owned
by `.4.3.2.2.2.3` and `.4.3.2.2.2.4`; no boolean authorization substitute exists.
This host primitive is not wired into the guest or production launcher.

## Bounded private identity and redacted handoff

Open only the profile's versioned key name relative to its held private parent,
read-only/no-follow/nonblocking/close-on-exec. Validate owner, exact0600 mode,
regular type, single link, native ACL and same volume before bytes. One bounded
pread reads at most1025B; actual envelope must be1..1024B with exact extent.
Strict JSON rejects duplicates, unknown fields, nonfinite/type/version changes.
Exact schema is `{version,kind,value}`, kind `api-key`, version matching profile,
value8..512 safe ASCII letters/digits/underscore/dot/plus/equals/slash/hyphen.
Quotes, whitespace/newlines and unsafe or excessive bytes refuse. The explicit
kind describes operator intent; it does not cryptographically distinguish an
API key from a token someone deliberately relabels. Known subscription-login
shapes refuse, and no login, environment or auth.json discovery takes place.

Held and named key metadata must still match the original object, along with
profile and credential-parent identities. Same-byte replacement at a new inode,
content or parent/profile change, deadline and cancellation refuse before the
next handoff. No operator file is modified. Credential appearing in admitted
request bytes also refuses after resolution and before handoff.

`curl_stdin()` returns a private Authorization header configuration for the
trusted host transport's stdin. The value never enters argv, environment,
public receipt, repr, emitted fingerprint or fixed failure diagnostic. This
method necessarily returns secret bytes to its trusted caller: it is not an
isolation boundary against arbitrary host Python code. The future transport
owns bounded child execution and consumes cleanup before releasing the lease.
Receipt reports cumulative lifecycle checks, not current validity or authority.
Close drops the reference and closes the FD; Python copies can remain in memory,
so `memory_zeroization=false` is explicit. Authorization/transport/launch remain
false and calls0 in this primitive, including after a successful handoff.

Operator-owned credential envelope example, with an obvious synthetic value:

```json
{"version":"key-v1","kind":"api-key","value":"synthetic-key-for-example"}
```

The version and relative path must match the protected profile documented in
[Provider configuration intent does not read a key](2026-10-04_provider-configuration-intent-does-not-read-a-key.md).
Directories and file are operator-prepared; no creation or chmod is performed
by the lease. No public CLI prints a credential. All project-owned fixtures,
temporary work and retained diagnostics stay on the repository volume.

## Native evidence and controls

Native private work
`target/harness-gateway-probes/provider-credentials/bbb0b0d71cb54a458a78cbe5a56c1f37`
validates input before synthetic key creation; pre-cancel refuses with key absent.
Profile SHA b0261e0f4919c8078c3ca2c7ebba7a02cc2ba8910a0a6fa613ed7e454b714cbf
contains a credential reference, no secret. Read-only lease pread preserves a
held cursor moved to EOF. One fixed trusted host stdin-consumer child observes
exact header syntax and no credential in environment, exits and is reaped.
It is not curl, HTTP, a VM or a guest-containment experiment. No real key is read.

Rename the key and recreate identical bytes at the old name: held lease refuses.
Both original/replacement private files stay unchanged and FD closes. Fresh
independent readback admits the new object as a new lease, checks exact stdin
bytes privately, unchanged private files, redacted observations and closed FD.
Immutable native-receipt SHA
4fd23b54b66f4ef892d4bc65fb294889d94c202437d9ad8287a266a53ef7e2e0.
No credential value or credential fingerprint is in these diagnostic records.

**Nine new/39 affected controls pass, zero skips.** Controls exercise before-open
input/model/cancel/deadline refusals; strict key/version/kind/envelope/size/safe
bytes; read-only FD; equal-byte key and parent/profile replacement; admitted byte
mutation; active cancellation/deadline/reflection; missing/unsafe/error cleanup
and redacted repr/receipt/failures. Existing profile/input/runtime/private-store
controls pass, including native ACL checks. Final affected log SHA
deecb8e05152f79f9ce71d35e383dcffb04fe3874be1a2729abcb5a882ae58e4.
All jobs/FDs consumed; Python focused controls, book/generated-page/map/path/
ledger/diff checks pass. No Rust changed.

Target prefix `target/peer_harness_provider_credentials_`: controls_first.log,
affected_controls_final.log, native_first.json, final_proof.json; native work
retains native-receipt.json/current-proof.json and private fixture files.
Configuration/lease parent closes locally; actual TLS/trust/redirect/reflection
`.4.3.2.2.2.2.3` follows. No provider request, live spend, node or production
launch is enabled. G6/G7 and live progress categories are unchanged.
