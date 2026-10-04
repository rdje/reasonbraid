---
answers:
  - Do credentialed trust and lower-TLS failures reach HTTP?
  - Does active cancellation happen after actual POST arrival?
  - Can identical-byte source replacement reuse a held dispatch identity?
---
# Credential TLS lifecycle consumes failed attempts

- **Type:** `actual native synthetic trust + lifecycle + identity qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.2`, REPAIR-0714.
- **Status:** fixed synthetic protected TLS boundary complete; host provider ID/
  usage/aggregate spend/journal authority and real operator execution remain due.

## Physical TLS refusal and arrival-confirmed stopping

The repeatable `scripts/probe_harness_provider_lifecycle.py` creates its own
protected provider intent, typed168B request and synthetic UUID API key. All
certificate generation and the held provider-curl8.22.0/OpenSSL3.6.4 query precede
key creation. Read-only public OpenSSL req generates three private material
sets: main trusted fixture, distinct untrusted CA, and wrong-name certificate.
No package install, foreign write, provider/model choice or operator key discovery.

Use the unchanged fixed loopback route/held body+CA descriptors/anonymous key
stdin/actual monitored transport/private SSE admission. The shared fixture now
accepts only fixed TLS1.3 or TLS1.2-only modes, a checked private material directory,
and fresh exact paired arrival/release Events. Invalid modes/material/events
refuse before TLS/server creation. Response case selection remains closed and
unchanged. Arrival is signalled after one actual exact body/Authorization POST;
response waits for release, bounded1s. Unknown hold timeout refuses qualification.

| Case | Actual HTTP | Actual monitored outcome | Data admitted |
| --- | --- | --- | --- |
| trusted CA/name/TLS1.3 | one exact168B POST | completed0/2024B response+44B metadata | exact six events |
| untrusted CA | zero requests | child_failed60/28B metadata +342B private diagnostic | none |
| trusted wrong-name certificate | zero requests | child_failed60/27B metadata +370B private diagnostic | none |
| TLS1.2-only server/minimum1.3 | zero requests | child_failed35/27B metadata +88B private diagnostic | none |
| active cancel after POST arrival/response held | one exact POST | cancelled/-15/zero stdout+diagnostic | none |
| lease deadline after POST arrival/response held | one exact POST | deadline/-15/zero stdout+diagnostic | none |

Negative provider child diagnostics remain private memory; CLI stderr is0.
They are neither printed nor hashed. Trust/name cases each count one expected
pre-HTTP peer disconnect; TLS lower-version and active cases have0. A separate
post-HTTP disconnect counter handles known write disconnects without pretending
that they happened before HTTP; current six cases report0. Unknown handler
errors0, all server threads consumed. No followed redirect/retry is introduced.

Cancellation controller waits for actual arrival before setting the exact lease/
monitor cancel Event. The request remains held until dispatch has stopped; finally
release the fixture and consume controller/server threads before closing inputs.
Deadline case uses actual150ms lease expiry, not a fake clock, and also proves
matching POST arrival/held response before release. Both stop with no admitted
response bytes, incomplete output and confirmed group signals/direct reaping.
They do not claim complete provider work, final accounting or an erased key.

Sampled CPU2s/current footprint128MiB/20ms/combined output16384B are unchanged.
Ordinary lease5s/wrapper maximum6s and curl3s/connect2s remain finite guards.
Actual cleanup may outlast work deadlines; no hard cap/peak/tree/cleanup deadline
or hostile-descendant guarantee. Production/system trust positive remains
unqualified: all positive connections use an explicit synthetic fixture CA.

## Seven physical no-child refusals and retained identities

After the actual six children, run seven dispatch admission refusals with real
held objects, with no server or transport child started:

- invalid Boolean port;
- cancellation set after lease/pipe preparation but before dispatch;
- actual expired lease before dispatch;
- identical-byte named body replacement;
- identical-byte named CA replacement;
- identical-byte named key replacement;
- identical-byte named profile replacement.

Each reports exact integer child_starts0/actual_engine_results0 and coarse error.
Replacement checks compare original held and new named device/inode identities
and full private bytes. All four pairs are distinct retained objects with equal
bytes, same repository volume/private modes, no operator-object overwrite or
ambiguous deletion. Later cases open fresh snapshots of earlier replacements,
so one stale object cannot mask the case being tested. Original and replacement
files are retained. Fresh readback admits the newly selected current objects
explicitly; it does not rehabilitate the earlier held identity.

All ten public children (three material generations, one runtime query, six
credential TLS children), owned groups/pipes/held descriptors and server/controller
threads are consumed. Three local fixture HTTP POSTs are explicit, zero external
provider calls/VM starts. Current source key/body/CA bytes unchanged despite
identity replacement; no new header file or raw diagnostic output. No key/hash/
provider ID/usage/spend/journal/production/node/launch authority is emitted.

## Verification and continuation

Seven new/103 affected Python controls pass, zero skips. Twelve modules cover
lifecycle/adverse responses/positive producer/TLS/runtime/stdin/response/credential/
profile/monitor/store/broker. Typed counters/booleans, actual arrival/hold ordering,
resource/cleanup unknowns, trust/name/lower HTTP absence and zero-child identity
changes refuse on mutation. Current private readback checks all four retained
pairs, exact request/CA/key equality/stdin+EOF/closed descriptors;22 predicate
mutations refuse and additional child/HTTP starts0.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_lifecycle.py
```

Native work: `target/harness-gateway-probes/provider-lifecycle/f8abcba490a744118caf3b04b0754d9b`.
Immutable native-receipt.json: 17467 B/SHA `2a6f9dad1807041eff152df12d77dc14b382071612963924d06be05a16084b47`.
Public main certificate: 1135 B/SHA `576112e1cde84ce6d101f7083a5b6edeb90962707c08e342d101a0cbcae9c1cb`.
Config reference SHA `2257f4b25064331ebba62c5892e13ed4fa4b30e433d37a6b608d91ddc0e7899c`; request168B/no public request/key/response hash.
Affected log `target/peer_harness_provider_lifecycle_affected_controls_final.log`
SHA `b0006f0aba4e578df8841cfae3249d34d8bb2f87db2e8b7074770ef3db3a9199`.
Native_first JSON/stderr0/final_proof.json share target/peer_harness_provider_lifecycle
prefix; work/current-proof.json records source pins, retained pair and predicate
readback. No actual child result is manufactured from guest console text.

Input/configuration/credential/local TLS fixture parents close with these measured
limits. This completes their explicit actual-fixture acceptance, not a production
call or spend grant. Next `.4.3.2.2.2.3` makes actual host provider ID/usage/admitted
aggregate spend and journal authoritative for an exact attempt; missing/failed/
cancelled/ambiguous attempts remain conservatively charged and never blindly
retried. Real operator credential and permission remain explicit live prerequisites.
