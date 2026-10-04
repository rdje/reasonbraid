---
answers:
  - Why did paused descriptor startup qualify while unpaused boot silently failed?
  - What does the complete prepared-image guest actually verify?
  - Why are serial CRLF and the read-only driver disk handled explicitly?
---
# Prepared guest boot needs independent file opens

- **Type:** `finding + repair + actual diagnostic guest qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.3.2.1`, REPAIR-0704.
- **Status:** full local prepared-artifact synthetic guest qualifies; active
  cancellation/refusal next in .2. Production/node/launch/spend stay unqualified.

## Paused acceptance did not verify the boot loader

R0703's five-FD paused QEMU accepted the disk fdsets but never executed Linux.
First unpaused child using inherited kernel/initrd `/dev/fd/N` paths emitted
zero console bytes and made zero synthetic calls. Sampled CPU30.01346225s
exceeded the unchanged30s guard by0.01346225s; graceful exit0 followed guard
termination, with reaping and group signals confirmed. This is not success.
Retained inputs remain byte-identical. No guard was raised to hide the failure.

A public OS census **falsified** an initial zero-size hypothesis: fstat/stat and
opening the descriptor path report the correct regular size10387968B. A separate
cursor experiment establishes that Darwin `/dev/fd/N` opens share the held
cursor: seeking its alias to EOF moves the original cursor; opening that path
again reads0B. Opening the same private regular filename starts at0 and reads16B.
The exact internal QEMU read sequence was not inspected and is not claimed.

Repair the fixed diagnostic's filename-based kernel/initrd transport to private
regular source names, retaining read-only host FDs, full initial/post-byte pins,
held/named metadata equality, regular-file type, and the source directory's
repository-root binding before/after launch. An equal-byte replacement inode is
refused. Only the three driver/disk descriptors are inherited: drivers read-only
and the same fresh disk's read-only/read-write pair. No directory FD is inherited.
Privileged concurrent host writers remain outside this trusted diagnostic profile;
these checks are not adversarial whole-host exclusion or production launch proof.

The same pinned kernel/initrd, same QEMU11.1.1/HVF, same configured1CPU/2GiB,
same CPU30s/current3GiB/wall45s/log64KiB guards now boot and finish the actual
guest in2.129813792s. This same-byte contrast verifies the transport repair;
the observed descriptor-cursor semantics explain why it cannot supply independent
filename opens. No automatic fallback or QEMU implementation dependency exists.
OS/toolchain binaries/libraries are required read-only external references;
all project fixtures, outputs, HOME/TMP and disks stay repository-local.

## Full physical, isolation and synthetic inference evidence

Before untrusted Codex, the guest reports all eight protected positives:
physical `/bin`, `/sbin`, `/lib` and their0755/root metadata, literal
`/etc/mtab -> ../proc/mounts` resolving to the mounted view, and physical
`/opt/codex/bin`/binary0755:1001:1001. Source alias-to-directory transitions thus
have actual Linux evidence, rather than relying on archive metadata alone.

The actual disk-backed guest completes allowed input/state writes and guest
loopback positives. Only the writable state disk and read-only public driver
disk appear; `only_private_disk=false` is the **expected** two-disk observation,
paired with `expected_disks=true`, driver read-only and write refusal. Host shares,
parent environment canary, direct/symlink host private reads, host loopback and
host gateway all fail. Both host endpoint positives succeed outside the guest,
with only `/positive-before` and `/positive-after` requests on that host control.

A93B synthetic private canary has a private immutable owner record written
before exclusive creation. Marker-only crashes recover the same exact bytes;
unowned or changed fixtures are refused without overwriting operator state.
The canary was readable outside the guest and remained unchanged afterwards;
its SHA is853c8476cf38e97ed58322d083d2d33e2cbff86facec15046a466ab78aaae651.
Only its relative path, not its value, is encoded into the guest.

Codex0.160.0 makes exactly one host-authenticated synthetic POST to `/v1/responses`
for `reasonbraid-probe-model`, output ceiling2048. The named channel returns
200, then403 for exhausted call budget and403 for unknown route/tool. Host
receipts retain exactly those three outcomes; no second provider call occurs.
One thread-start/one completed turn contains the fresh attempt-specific agent
response; console usage1input/1output is synthetic test data, not cost authority.
A nested model-metadata warning uses the expected synthetic model and is retained.
Ignore-user-config prevents the startup marker; the paired non-isolated positive
creates it. Credential is created after the immutable artifacts and absent from
all fixed program bodies; that causal/artifact construction evidence supports
artifact absence, not a separate full-gzip credential scan. Runtime console and
provider body checks also exclude credential; fresh parent checks exclude canary.
No real provider credential or live provider call is involved.

Serial stdout uses CRLF. The prototype's text subprocess normalized newlines,
but the bounded VM returns raw bytes; LF-only JSON sentinels discarded five
valid events. Repair shared `codex_events` to normalize only CRLF to LF, preserving
duplicate/partial/untyped/strict JSON refusal. Rejudge the **same** retained run;
no third full guest is needed for host predicate/parsing changes. Original receipt
stays immutable. Current judge also requires exact fixed exposure/dimensions,
source pins/readbacks, all physical/inference observations, completed0/final CPU,
pipes/group/reaping, threads/FD cleanup, and explicitly false production authority.

## Measured bounds and verification

Native successful child: CPU1.801426s, sampled current maximum2085439888B,
100 samples, max gap0.022081375s, elapsed2.129813792s. Completed0/final direct CPU,
complete3977B stdout/stderr0, groups/reaping true; no guard overshoot. This
sampled host footprint is not peak guest RAM, hard limits or whole-tree accounting.
Fresh diagnostic disk stays1GiB logical and has473710592B allocated file blocks;
child bytes written and physical volume maximum remain unknown. Full post-held
pins and fresh parent rehash match all three immutable inputs; full original
artifact disk zero hash remains49bc20df15e412a64472421e13fe86ff1c5165e18b2afccf160d4dc19fe68a14.
All broker/server threads and channel FDs are consumed; no background result remains.

**Five new/73 affected controls pass, zero skips.** Includes full-judge false
physical/inference/exposure/source-proof/cancelled authority, exclusive reusable
canary/marker-only crash/unowned changes, shared VM name replacement and bounded
lifecycle, CRLF/LF parsing plus duplicate/malformed/lone-CR refusal, broker/channel
and existing guest/source/composite guards. Full retained log SHA:
72450cecba78d8d486d42cfdd98cebbdabdad019640506d3f91c7abdd35a31ab.
Book, generated pages/map, path/ledger/diff checks pass. No Rust changed.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_prepared_guest.py \
  target/harness-gateway-probes/guest-composite/<qualified-artifact-work-id>
```

Requires qualified complete artifacts and the fixed private canary ownership.
Output `guest_regression_qualified=true` denotes this local diagnostic only;
production_profile_qualified/launch_qualified remain false. Repeat executions get
fresh work/disk/attempt IDs, reusing only the explicitly owned synthetic canary.
Host receipts, not guest console, establish provider dispatch and refusals.

## Retained evidence and supersession

Target prefix `target/peer_harness_prepared_guest_`: native_first.json,
native_second.json, native_final.json, fd_census.json, fd_cursor_census.json,
controls_first.log/second.log/third.log, vm_controls.log/inference_controls.log,
affected_controls_final.log, final_proof.json. Two full native children only:
failed work guest-regression/5be24a3fc02745dd9615bde78a54649e and successful work
`target/harness-gateway-probes/guest-regression/07f1dfdaeb424e78bdf71ad36e2a2563`.
Original receipt SHA a5f163da14e0f52eb031bf2e2df3e3a25d795fa29e3b823581aa34fda69313fd;
current `qualification-v3.json` SHA2f7325ea704ac218ff7e7f584f1c364adfa2252c11d8beac9918aa8584ce5291.
Console SHA145f6fffff39dc8d09bf190b3710e4f8ef91fcd12764bd4729ae8806e64fcf95.
Artifact work0eeedbe5c2c843dba6dc37ad4e621eae/current qualification SHA
ba4a2b6fdb3778a715370320d33a8f9a97309923a090da32f3d46ad2dad372ba.

R0703's original five-FD paused receipt remains historical startup/cancellation
proof. Current helper requires three inherited descriptors/regular boot transport
and does not reinterpret that old receipt as current policy or full guest proof.
Its disk access-mode finding/guard policy remain valid. Actual active-guest
cancellation and startup refusal are the next leaf; production TLS/auth/input,
spend authority, trusted launcher, compiled SDK, hostile actions, node budgets
and live execution keep their existing owners. G6/G7 and live categories unchanged.
