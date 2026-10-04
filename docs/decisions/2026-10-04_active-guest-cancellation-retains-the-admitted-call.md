---
answers:
  - How is active guest cancellation distinguished from a paused VM?
  - What remains charged after the admitted synthetic provider request is cancelled?
  - Which startup failures refuse before a VM child and what partial evidence remains?
---
# Active guest cancellation retains the admitted call

- **Type:** `implementation + native lifecycle qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.3.2.2`, REPAIR-0705.
- **Status:** local prepared-guest diagnostic lifecycle qualified; production
  endpoint/auth/input boundary next. No production/node/launch/spend authority.

## Fixed finite provider gate and causal cancellation

Extend the synthetic provider fixture with an optional typed ProviderGate.
After recording the actual request/body/auth observations, the server signals
arrival and withholds its response until release. Its fixed10s wait is finite;
expiry gives503 and cannot qualify. Context cleanup releases the gate and closes
and joins server/handler threads. Existing ungated fixture behavior is unchanged.
No arbitrary runtime, resource, shell or destination override is introduced.

Prepared guest probe accepts only `complete` or `cancel-at-provider` mode,
validated before any output. In cancellation mode an owned observer waits for
actual provider arrival, records whether a response was released, then sets the
shared broker/VM cancellation signal. It consumes stop without cancelling if
no arrival occurs. Release happens after the VM lifecycle and full source
readback return, or in finally on failure; all observer/broker/server threads
and FIFO/image FDs are consumed before a qualified receipt. No timer guesses
whether Linux or Codex has actually started.

Native unpaused guest reports all eight physical prerequisites plus allowed
input/state/disk/loopback, expected disks/read-only driver, named channel and
Codex version/help/bridge positives. Host/private/environment/network negatives
match the successful guest, with living paired host positives and unchanged
owned canary. The synthetic server records **one actual authenticated POST**,
with fixed model/output ceiling and no credential/canary in body. Response was
not released before cancellation, gate did not expire. Thus this is active
inference cancellation, rather than R0703's paused-startup control.

The host broker retains calls_used1 and exactly one refusal receipt:
`attempts_used=1, outcome=refused, reason=cancelled or deadline`. Its transport
cleanup returns through the existing confirmed kill-and-reap path before that
receipt; `upstream cleanup unconfirmed` cannot satisfy the judge. Channel has
zero response exchanges and stops cancelled. No retry or completed response
occurs. This is conservative **call charging**, not provider monetary/token
usage authority; production aggregate spend remains separately owned.

Guest has no completed/Codex-completion/failed-bootstrap sentinel or JSON turn
completion. `guest_regression_qualified=false` is required, not a failure of
this cancellation test. Cancelled final CPU and pipe completeness remain false;
observed samples do not turn exit0 into successful execution or final accounting.

## Native startup refusal scope

Using the installed held QEMU executable and the actual qualified prepared
artifacts, exercise three fixed cases: missing channel FIFO, channel mode0644,
and pre-set cancellation. Missing/mode failures occur during argument/channel
checks before public version query; cancellation refuses bounded version-query
admission before its child starts. All refuse **before a VM child**, with zero
provider calls. They are native admission checks, not claims that guest code ran.
No VM console/lifecycle file is created; restore only the synthetic fixture FIFO
mode, never operator state. All image FDs close and full input bytes reverify;
fresh refused disk stays1GiB logical/allocated blocks0. Current aggregate judge
requires this exact refusal set, the same artifact work/pins as the cancelled
guest, zero children/calls, closed FDs and no VM lifecycle receipt.

## Measurement and controls

One actual cancelled VM: elapsed1.842639333s, CPU observed1.708766583s, sampled
current maximum1985562904B/84 samples/max gap0.022065375s. Same fixed CPU30s/
current3GiB/wall45s/64KiB policy, configured1CPU/2GiB. Graceful cancelled exit0,
confirmed groups and direct reaping,2848B retained partial console/stderr0.
Final CPU/output completeness false; peak/hard/tree accounting unknown/false.
Fresh disk1GiB logical/371834880B allocated blocks; child written bytes and
physical volume limit unknown. Source inputs/full original zero disk match
fresh parent proofs. All threads/channel/image FDs and verification jobs consumed.
OS/toolchain dependencies are required read-only external inputs; project-owned
data, private work/disks/fixtures/logs/HOME/TMP remain on the repository volume.

**Five new/78 affected Python controls pass, zero skips.** Actual delayed
loopback transfer cancellation retains charge and consumes transport; typed gate
refusal; observer arrival/stop ordering; false completed/paused/charge/evidence/
cleanup/authority judges; aggregate source/artifact/refusal binding. Existing
complete guest, ungated inference, VM/broker/source/composite guards pass.
First direct-API control accidentally passed RBINF1 channel framing to strict
Broker.handle JSON; it correctly refused before provider arrival. Retain both
failed logs; correct only the known fixture header for direct API and rerun.
Native guest evidence was unaffected. Final log SHA
acdb86eb81a8cd4e85dcbbb9c488e7657361f3bea17dade17e89876d9b8b1e6c.
Book/map/generated-page/path/ledger/diff checks pass. No Rust changed.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_lifecycle.py \
  target/harness-gateway-probes/guest-composite/<qualified-artifact-work-id>
```

Output `lifecycle_qualified=true` means these native pre-child refusals and active
synthetic cancellation passed. It leaves production/launch false and completed
guest false for the cancellation. Successful completed guest remains the separate
R0704 receipt; the two outcomes are never combined into a false successful run.

## Retained exact evidence and next boundary

Prefix `target/peer_harness_guest_lifecycle_`: native_first.json/stderr0,
native_final.json, controls_first.log (failed), prepared_controls.log,
affected_controls_first.log (failed), affected_controls_final.log, final_proof.json.
Refusal work `target/harness-gateway-probes/guest-lifecycle/8c338dac4d8e430ebac8e71335d9789f`;
active cancellation `target/harness-gateway-probes/guest-regression/0c82a059d13045098a8b0d1d7a6d2cc4`.
Original lifecycle-qualification.json remains immutable; stronger current judge
reuses this run in lifecycle-qualification-v2.json. Both SHA:
ec35d586c64ee89138f361613f34661aab172e986e7b20e88475c4c2dd752a62.
Console SHA4df66e55f0566c08bf664e0276a989aebe0db7cc9352d5eb0e2834a4e48e8ddb.
Fresh full kernel/drivers/initramfs pins match R0702/R0704; original source disk
zero SHA49bc20df15e412a64472421e13fe86ff1c5165e18b2afccf160d4dc19fe68a14.
No repeated native guest for predicate/source-proof refinements.

Protected storage/profile/public binaries, bounded preparation/complete artifact
and actual completed/refused/cancelled local diagnostic parent now close. This
never makes a credential-bearing production launcher or compiled SDK adapter.
Next owner `.4.3.2.2.2.2` qualifies fixed TLS endpoint/model, host-only credential
reference and typed provider input. Aggregate spend/lifecycle/SDK/actions/node/
live leaves retain owners; G6/G7/live categories unchanged. Live credentials
and real provider spend are never invented from synthetic evidence.
