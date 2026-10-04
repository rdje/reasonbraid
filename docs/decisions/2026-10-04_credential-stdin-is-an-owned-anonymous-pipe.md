---
answers:
  - How is a protected key handed to a monitored child without a header file?
  - Why must pipe setup be nonblocking before the child exists?
  - What did the actual stdin consumer prove about descriptor inheritance?
---
# Credential stdin is an owned anonymous pipe

- **Type:** `implementation + native synthetic stdin qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.2.3.2.1`, REPAIR-0710.
- **Status:** checked anonymous stdin/private monitored lifecycle qualifies;
  credential-bearing TLS fixture integration remains the next owner.

## Checked memory handoff and private child seam

New `scripts/harness_provider_stdin.py` takes an exact held CredentialLease,
rechecks profile/key/input/deadline/cancel via curl_stdin, then writes its bounded
Authorization config into an anonymous pipe, at most1024B. No header file,
credential argv/environment/public receipt/repr/fingerprint is created. Close
the writer before child creation; keep read-only close-on-exec read FD and key
lease until owned child cleanup is consumed. Receipt reports cumulative held/
closed/input-byte observations, never current validity or dispatch permission.
Close closes FD; Python/kernel copies are not claimed erased.

Native public pipe census reports distinct device0/inodes, FIFO/read-only/
close-on-exec and **PIPE_BUF512B**. A maximum512-character key's header exceeds
512B. Atomicity cannot be assumed, and a blocking prefill could wait for a child
not yet created. Use one nonblocking writer, bounded positive-progress writes,
deadline/cancel checks, refuse short/full/error setup and close both endpoints.
This does not promise an atomic write. Anonymous pipe mode is an OS kernel
object, not a named project credential file; regular private files still require
0600/ACL/single-link/device controls. No off-volume persistent data is created.

Private `harness_monitored_worker._run` gains `_stdin_source` only. Existing
public preparation wrappers and fixed VM inheritance policy remain unchanged;
no arbitrary public credential-command API is exposed. Source must be exact
CredentialStdin, cannot coexist with an input asset, cancellation object must
be identical to key lease, and child deadline cannot outlast it. Check pipe
FIFO/device/inode/read-only/close-on-exec and current lease before metrics and
again immediately before Popen. It becomes standard stdin; close_fds and
close-on-exec keep the held key FD out of child. Reaping/groups/pipes continue
through the existing monitored engine, including unknown cleanup refusal.

This seam captures raw child pipes privately. It is **not a response reflection
filter or isolation boundary against arbitrary trusted host code**. Fixed native
consumer emits only booleans; forthcoming TLS wrapper must validate/filter
provider output before exposing it. A caller receiving CleanupPending still
owns that actual child and must consume cleanup before releasing context.
No lease/pipe grants spend, TLS/production/launch authority or memory erasure.

## Actual native consumer and refusals

Repeatable `scripts/probe_harness_provider_stdin.py` compiles its fixed embedded
consumer before key creation, validates request before making a synthetic key,
then runs one native monitored local Python child. It reads the exact safe header
through stdin, observes no credential in environment and no matching key-file
FD inherited. Parent independently checks argv/env/receipt/repr for no key bytes.
Wrong source, child deadline beyond lease, mismatched cancellation and closed
pipe give four native refusals with **zero additional children**. This is a host
stdin fixture, with no HTTP, VM, external provider or real key read.

Native result: completed0/final CPU0.017812958s/current footprint7422432B/
three samples/elapsed0.02331670792773366s/78B complete stdout/stderr0. Config
stdin is76B. Guards CPU1s/current128MiB/wall3s/20ms/output8192B, sampled direct
process only: hard false, peak/whole-tree unknown. Group signals/one child reaped/
pipes/key/read FD closed; no handoff file; private key source unchanged.
Fresh independent private lease/pipe reads exact header plus EOF, closes pipe,
compares unchanged key bytes privately and applies current typed predicate.
No credential value or credential hash is emitted. No zeroization claim.

## Owned diagnostic repairs and controls

First inline native consumer failed its assertion. Pure source compile reproduces
an unescaped quoted-regex newline as unterminated string literal; it is not
successful stdin evidence. Fix to raw embedded source and compile before key/
child work. Retain first failure and repeatable native positive separately.
First broad invocation named nonexistent test_harness_monitored_file_worker,
producing one loader error (Ran41); correct real test_harness_monitored_file,
then55 controls pass before adding native predicate controls.

Pure current-receipt mutation sets header_valid=1 and first predicate accepts it
because Python dict equality equates1 withTrue. Own and repair exact bool/key
schema, guard/counter/closed primitive receipt checks; actual native helper's
true booleans remain separate positive evidence. Current predicate refuses the
forged integer without child/key access.

**Nine new/57 affected controls pass, zero skips**: exact read-only pipe/EOF/no
header file/redacted receipt; maximum-key header/nonblocking setup; monitored
stdin/no argv/env key/reaped groups; wrong/closed/source+asset/deadline/cancel
admission; replaced pipe/closed key/cancel/key-name/expiry; full pipe and launch
error FD closure; uncertainty after real cleanup never qualifies; fixed source
compile and native exact bool/guard/cleanup/refusal predicates. Existing monitor,
streamed-file, credential, profile, private ACL and prepared-guest controls pass.
Final affected log SHA
aa6a4dc22994d57cb06a53277d75cc89a1317c555f11f6d2c97dad50181cab28.
Focused final nine also pass after unused-import cleanup. Book/map/generated-
page/path/ledger/diff checks pass, no Rust changed; all jobs consumed.

Private work
`target/harness-gateway-probes/provider-stdin/efffe7cd21e54be9a70af6b5b3c7517d`:
immutable native receipt2861B/SHA
4c4f5d728dd4bbb681a19c3796252cfc5e35efb241da6bc50fcc97a9dcca25aa;
profile SHA23969b18a3f4c5b7bc496f6963923b418b13d8ff5d0ca55d12359c4606127d56
contains a reference, no secret. Native-receipt/current-proof and private fixture
files retained. Target prefix `target/peer_harness_provider_stdin_`: pipe_census.json,
controls_first/final.log, affected_controls_first.log(failed loader)/final.log55/
final_v2.log57, native_first.stderr/second.json/second.stderr0, compile_first.json,
predicate_first.json, final_proof.json. Earlier failure never promotes readiness.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_provider_stdin.py
```

Fixed diagnostic accepts no command/key/profile/endpoint argument. Success is
stdin-qualified only; authorization/transport/launch false, provider0/VM0.
Next `.4.3.2.2.2.2.3.2.2` integrates the held provider-curl8.22.0/OpenSSL3.6.4
contract with bounded credential TLS/reflection/cancel/size/type/status/trust/
redirect/identity fixtures. Production dispatch still requires actual trusted
spend/reservation/revocation integration; live operator key/permission absent.
G6/G7/live progress categories unchanged.
