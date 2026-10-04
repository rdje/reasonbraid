---
answers:
  - Why does OS curl negotiating TLS 1.3 fail to prove a TLS minimum?
  - Which installed public provider runtime passed trust and lower-version controls?
  - Does the local certificate fixture qualify production system trust?
---
# Curl TLS negotiation does not prove a minimum

- **Type:** `runtime finding + repair + actual public TLS qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.2.3.1`, REPAIR-0709.
- **Status:** no-key installed public provider-curl TLS contract qualifies locally;
  protected credential transport and real system-trust positive remain separate.

## Measured runtime gap and corrected attribution

New `scripts/probe_harness_provider_tls.py` initially uses the held OS curl8.7.1
role from prior runtime queries, with required TLS1.3 minimum and maximum.
First native CLI fails before TLS: this installed version rejects compact
`--proxy=` (exit2/stdout0/exact98B public diagnostic). Use documented separate
option values and wildcard noproxy with a clean private environment; combined
8192B monitored stdout/stderr retention already bounds the response, so remove
the redundant max-filesize argument to stay within32 arguments. No secret/HTTP
in this first failure; generation and curl children/groups are consumed.

Corrected CLI still returns feature-unavailable exit4 before HTTP, across all
five fixture cases. Positive judge refuses. Initial commentary attributed this
to default SecureTransport prematurely. Public --version and the controlled
matrix correct that attribution: **unselected OS curl uses LibreSSL3.3.6**;
SecureTransport is listed in parentheses. Explicit openssl MultiSSL selection
keeps LibreSSL selected; an invalid selection falls back to SecureTransport.
Neither a library label nor advertised curl version proves minimum enforcement.

Eight-case public backend/flag matrix on the same binary/fixture shows:

| Backend intent | Minimum1.3 | Maximum1.3 | Actual result |
| --- | --- | --- | --- |
| openssl/LibreSSL | yes | yes | exit4/HTTP0 |
| openssl/LibreSSL | yes | absent | exit4/HTTP0 |
| openssl/LibreSSL | absent | yes | exit0/POST1/TLSv1.3 |
| openssl/LibreSSL | absent | absent | exit0/POST1/TLSv1.3 |
| secure-transport | each of the four combinations | each combination | exit35/HTTP0 |

Separate actual TLS1.2-only contrast with OS curl, minimum removed but maximum
still1.3, succeeds with one POST and **TLSv1.2**. A maximum is not a minimum.
Dropping the unsupported required flag would weaken the contract; do not do it.
The exact internal library/build cause is not inspected or inferred. Native
public behavior suffices to refuse this OS curl role for required minimum1.3.
Prior OS public version/help query qualification remains historically accurate;
it never certified provider TLS transport. The existing synthetic broker is not
promoted or rewired by this leaf.

Public primary contracts: [curl manual](https://curl.se/docs/manpage.html) for
minimum/maximum flags, connect-to retaining original TLS hostname, backend labels
and selection; [TLS library comparison](https://curl.se/docs/ssl-compared.html).
Installed public manual was also read. Latest docs do not override measured
behavior of the installed versions. No toolchain implementation/build is read.

## Distinct held provider runtime and actual fixture

An already-installed operator-trusted PATH curl8.22.0 arm64 with OpenSSL3.6.4
is available. New fixed `Executable("provider-curl")` role holds that resolved
public binary metadata/name/ACL exactly like existing runtime roles. It uses
operator PATH lookup for curl; the earlier `Executable("curl")` still selects
OS curl via os.defpath and keeps8.7.1 query contract unchanged. Exact8.22.0/
OpenSSL3.6.4 public version plus physical controls are required by this diagnostic;
PATH discovery or a self-reported version alone is not transport qualification.
Unsupported or changed runtime needs new qualification, not automatic fallback.

Installed binaries, linked OS/toolchain libraries and system trust inputs are
necessary **read-only external dependencies**. No installation, toolchain cache,
foreign repository, submodule pin/source/build or global settings are modified.
Project data, private HOME/TMP, generated material and logs stay on repo volume;
paths are runtime-derived. The new runtime is not integrated into production yet.

Fixed fixture name provider.example.invalid/443/Responses route maps only to its
owned127.0.0.1 ephemeral TLS server through public connect-to. Matching synthetic
certificate/private key generated through bounded public OpenSSL CLI; files are
pre-created private0600 in a bound private UUID directory and bounded on readback.
No API key is opened or transmitted. Fixed116B JSON request, HTTP1.1/HTTPS, retry0,
no redirect flag, no proxy/config inheritance. No guest-chosen URL/arguments.
Fixture CA override is explicitly test-only, never operator system-trust policy.

| Case | curl exit | HTTP status | Fixture HTTP | Observation |
| --- | --- | --- | --- | --- |
| explicit fixture CA/matching hostname | 0 | 200 | POST1 | TLSv1.3/exact body/no Authorization |
| system trust/synthetic self-signed CA | 60 | 000 | 0 | untrusted CA refused; verify result18 |
| explicit CA/wrong hostname | 60 | 000 | 0 | name refused; verify result1 |
| explicit CA/TLS1.2-only server | 35 | 000 | 0 | required minimum refused before HTTP |
| explicit CA/302 response | 0 | 302 | POST1 | redirect count0; no destination follow |
| OS curl/required minimum contrast | 4 | 000 | 0 | unsupported minimum refused |

Server observes TLSv1.3 on both allowed fixture POSTs; these **two synthetic
HTTP requests are not external provider calls**. All cases use unchanged strict
minimum+maximum1.3 flags. System-trust positive for a real provider remains
unqualified; local explicit CA success cannot establish it. Authorization,
credential reflection and live spend are not tested here. Next `.3.2` owns them.

Each trusted public command uses sampled direct-process guards: CPU2s, current
footprint128MiB, wall deadline6s,20ms interval, combined retained output8192B;
curl also has3s max/2s connection timeout. Observed current footprint is not peak
or hard memory enforcement; hard/tree counters remain false/unknown. Metadata
is bounded terminal status/verification/redirect fields, and exact response body
must match. Unknown/partial output, cleanup, resource identity or handler errors
refuse qualification. Final CPU/group signals/reaping/pipes consumed before return.

## Fixture disconnect repair and retained evidence

First modern native run qualifies but retained fourth.stderr4120B contains two
ConnectionResetError tracebacks when certificate/name-refused clients close
before HTTP. Handler request-line read let an expected disconnect escape into
default socketserver logging. Catch only reset/broken-pipe/SSL-EOF/timeout at that
connection boundary and count them. Unexpected handler failures are counted
coarsely and make qualification false; they are not silently hidden. Final
native counts two expected pre-HTTP disconnects, zero unknown handler errors,
zero stderr, all server/handler threads consumed. This repairs fixture output,
not provider credentials or server-side trust policy.

**Eleven new/59 affected controls pass, zero skips:** ten TLS controls plus one
new distinct runtime-role control. Negative predicates cover missing cases,
wrong backend/version/guard identities, unsupported-feature masquerading as a
trust/handshake refusal, wrong TLS/body/host/Authorization, partial output,
unknown metrics/cleanup/handler error, redirect follow and terminal metadata;
existing runtime/monitor/credential/profile/input/private ACL controls pass.
Final log SHA45c5ee430f05092b62973b84dfa36f88ffd789d8bf04abd7c01bf0df0fec799c.
Final native independently witnesses all **nine public children** reaped/pipes
closed: OS version, provider version, certificate generation, OS minimum contrast,
five provider fixture attempts. Eight monitored receipts include final CPU and
confirmed group signals; OS version uses existing bounded owned query cleanup.
Book/map/generated-page/path/ledger/diff checks pass; no Rust changed.

Private final work
`target/harness-gateway-probes/provider-tls/d6b0ae3824904895a271c0d1bfc6319a`:
immutable native-receipt11233B/SHA
014f605fe546f1c765043486a6c67a9f50c73428f3149b4ce9673d9560705df8;
public certificate1135B/SHA
f7c03fb4c2b7923d9a958f1a4ef5920a3691311d9e40e1c5f88311ecabcd49fb.
Private TLS key passes bounded private readback, with no key bytes/hash emitted.
Current-proof-v2.json applies final guard predicates to immutable native evidence,
verifies request/certificate/private material and exact final log. All jobs done.
Matrix/lower-version contrast work6ab5c84f4824464490a771a3ec85b41a preserves its
original certificate/native receipt/backend-matrix/lower-version-contrast files.

Target prefix `target/peer_harness_provider_tls_`: controls_first/second/third/
fourth.log; native_first/second/third/fourth/final/final_v2.json; native fourth
stderr failure/final_v2.stderr0; failure_first.json/backend_first.json/
backend_matrix.json/lower_version_contrast.json; affected_controls_final.log58,
final_v2.log59 and final_v3.log59 (final predicates); final_proof.json/
final_proof_v2.json. Earlier failures remain diagnostic, never promoted positives.

Run the fixed diagnostic, which has no URL/profile/key argument:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_tls.py
```

It creates owned private fixture material and emits only typed public contract
observations. Success still says system-trust-positive/production-transport/
launch false, credential reads0/external provider0/VM0. Production endpoint/auth
parent remains active, G6/G7 and live categories unchanged.


## Commit support: derived changelog rotation

Ledger check finds630B headroom below p90 next entry1018B at unchanged96000B
threshold. Owned before mutation, standing seventy-third rotation retires16/
keeps120 to85546B/headroom10454B against derived10180B target(10×1018).
Frozen HEAD ba2b52ef81f73b30775739894f42ce64c9d9ca56 predecessor94849B/
1139 lines/135 records, blob2fd151877682ad4e7f78863f5ef8fc2217627e3a/SHA
75b33d5da38a668712c94a06c82916fbdc20ac2266c89fa9b36203f0d2dccb36.
Independent Git show/cat-file agree byte-for-byte. All119 retained predecessor
record bodies match with blank separators excluded,16 retired body hashes
retained, only fresh R0709 record added. New notice names frozen predecessor
and preserves the earlier seventy-second chain. No threshold change or dirty-
tree pivot. TLS target prefix additionally retains changelog_rotation_plan.txt,
changelog_rotation_apply.log/changelog_rotation_proof.json. Ledger now passes.
