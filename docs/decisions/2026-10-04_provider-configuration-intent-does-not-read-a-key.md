---
answers:
  - What does a protected provider profile validate before any secret is read?
  - How do same-byte profile replacement and abbreviated numeric hosts refuse?
  - Does TLS configuration intent qualify transport or production launch?
---
# Provider configuration intent does not read a key

- **Type:** `implementation + native protected snapshot qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.2.2.1`, REPAIR-0707.
- **Status:** protected host-only endpoint/model/credential-reference snapshot
  qualifies; just-in-time credential lease next, actual TLS transport thereafter.

## Protected configuration before dispatch

New `scripts/harness_provider_profile.py` reads an operator-selected repository-
relative private configuration file, at most4096B, through a held read-only
no-follow descriptor. Validate owner/mode/native ACL/single link/regular type/
same volume before bytes; bind full size/read/metadata and SHA of configuration.
Strict JSON rejects duplicates, unknown fields, nonfinite/malformed/type changes.
The snapshot keeps profile/credential-parent/attempt-directory identities held
and checks their names from the current repository root. Equal bytes at a newly
replaced profile inode do not substitute for the admitted held object. Missing,
changed or unsafe state refuses without editing operator objects.

Exact schema: version1, fixed guest profile ID, canonical endpoint, bounded
operator-selected model, credential path+version, separate attempts and explicit
`tls={minimum:1.3,trust:system}` with string1.3. These are **intent**, not measured
TLS negotiation, CA trust, credential validity, spend approval or launch authority.
The selected model is a bounded ASCII identifier; the agent does not choose an
actual provider/model or create real operator configuration in this leaf.

Endpoint accepts only literal lowercase canonical `https://`, ASCII DNS labels,
optional exact443 port and `/v1/responses`, with no userinfo/query/fragment/
controls/trailing dots/alternate route/Unicode hostname. Final DNS label begins
alphabetically; valid dotted IP literals and abbreviated decimal/hex forms refuse.
This is a URL grammar policy, not DNS resolution or a public-address guarantee:
an operator-selected DNS name can resolve to an address the grammar does not know.
Connection/trust qualification and fixed operator routing remain future transport
work. No guest request can supply this host-only profile through the broker API.

Credential path/version is a reference, never inline secret bytes. Reference and
profile file must lie outside the attempts tree; private credential-parent and
attempt directories must already exist. The key file may be absent in this
**no-read** stage: opening it would violate the stage and belongs to the next
just-in-time lease. Receipt exposes only configuration SHA/credential version,
TLS/trust intent and zero reads/calls/VM starts with transport/production/launch
false. It does not emit endpoint/model/path/body or raw OS/parse diagnostics.
CLI failure emits only `protected provider profile refused`.

## Tools-first numeric host correction

First grammar checked DNS labels and used canonical ip_address exclusion.
Pure native census shows `127.1` and `0x7f.1` were accepted despite the public OS
inet_aton API expanding both to127.0.0.1. The canonical address parser does not
recognize these abbreviated forms, so that exclusion was insufficient. Own the
finding before repair; require an alphabetic initial final DNS label. Native
current census also refuses0x7f.0x1/canonical127.0.0.1. Normal ASCII/IDNA-encoded
DNS labels remain possible; Unicode names require an explicitly qualified future
normalization profile. No DNS lookup, connection, provider or key read occurs in
these address experiments, and no claim about an unobserved curl sequence is made.

## Native snapshot and controls

Actual private fixture profile481B/SHA
d037f6473031942858859deaf13311a4ce32e8ca8c989b844bc3b85636ff2c67
qualifies with credential file **absent**, reads0/calls0/VM0. Rename the synthetic
profile and create the exact same bytes at its old name: different inode confirmed,
held snapshot refuses. Preserve both originals/replacement bytes; held FD closes.
A fresh independent snapshot may admit that current same-byte private object as a
new configuration, without retrospectively repairing the old held snapshot.
CLI positive receipt equals original intent receipt; missing path returns1 with
fixed redacted stderr/no stdout. All profile/native/CLI jobs and FDs consumed.
This is no-key configuration evidence, not real credential/transport testing.

**Eight new/30 affected controls pass, zero skips.** Exact absent-key snapshot,
canonical DNS/HTTPS/route/port/abbreviated numeric address, strict JSON/type/TLS/
reference/version/unknown fields, disjoint relative paths, private mode/symlink/
hardlink/missing parent, same-byte name/content changes, replaced credential parent
and every failure FD closed. Existing input/profile/private-store controls pass,
including their native ACL fixture. Final log SHA
0a2d4e7fb7e3748798255a237dfbce680055583cd86a498695b709a67247acc6.
Book/map/generated-page/path/ledger/diff checks pass; no Rust changed.

## Example and retained evidence

An operator-owned example, using fixture destination/model values:

```json
{
  "version": 1,
  "profile": "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1",
  "endpoint": "https://provider.example.invalid/v1/responses",
  "model": "operator-model-fixture",
  "credential": {"path": "target/operator-provider/secrets/api-key.json", "version": "key-v1"},
  "attempts": "target/operator-provider/attempts",
  "tls": {"minimum": "1.3", "trust": "system"}
}
```

Private profile/secrets/attempt directories must be operator-prepared; the
validator never creates or chmods them. Example invocation:

```bash
python3 -B scripts/project_env.py python3 -B scripts/harness_provider_profile.py \
  target/operator-provider/provider.json
```

This emits protected-provider-configuration-intent, never readiness. Actual
system trust store/toolchain will be required read-only external inputs for the
future TLS transport; no project build/output depends on an off-volume cache.
All fixture/configuration/temp/log data live on the repository volume.

Target prefix `target/peer_harness_provider_profile_`: controls_first.log,
affected_controls_final.log, numeric_host_first.json, native_first.json,
final_proof.json. Private work:
`target/harness-gateway-probes/provider-profile/71bd937ade8540848e7d02bee44f6405`.
Immutable native-receipt.json SHA
93a2311709845e315da2d64bf2b10d2a0a8be2d68097667db8c8449363bc0085;
current-proof.json retains fresh profile/CLI/name/pin checks. Key file is absent.
Next `.4.3.2.2.2.2.2.2` resolves protected versioned credential bytes just in time
with held identity/redacted lifecycle; `.4.3.2.2.2.2.3` qualifies actual TLS/trust/
redirect/reflection transport fixtures. No real provider/key/spend or production/
node launch is enabled; G6/G7/live categories unchanged.


## Commit support: derived DEV_NOTES rotation

Ledger gate reports934B headroom below1127B p90 next entry. Owned before mutation,
standing twenty-eighth DEV_NOTES rotation retires18/keeps97 to64292B,11708B
headroom against derived11270B target; threshold stays76000B. Frozen predecessor
fa832aa9f5dd5091d55c229213a53b9c50757ff2:74109B/114 records,
blob cce212bebcdc3e1fcf0875f03dc7daf11335f54a/SHA
ef6e1c36f10215104a762da372946b85e71ff0da52206b12f3cb4b9b668e586f.
Independent Git show/cat-file agrees; all96 kept predecessor record bodies match,
18 retired body hashes retained, only fresh R0707 record added. History retrieval
notice preserves the earlier chain. Ledger gate now passes; no dirty-tree pivot.
Target prefix additionally retains dev_notes_rotation_plan.json (plain plan text),
dev_notes_rotation_apply.log and dev_notes_rotation_proof.json.
