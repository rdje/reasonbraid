---
answers:
  - Why does the fixed QEMU diagnostic inherit two descriptors for its private disk?
  - How are VM logs, sampled resource guards and inherited inputs bounded?
  - Does a cancelled paused QEMU with exit0 qualify complete guest execution?
---
# QEMU disk fdsets need both access modes

- **Type:** `finding + repair + diagnostic runner qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.3.1`, REPAIR-0703.
- **Status:** fixed paused diagnostic FD startup/cancellation qualified; actual
  full prepared-artifact guest/Codex regression remains `.1.3.3.2`.

## Measured public fdset refusal and repair

The first bounded paused QEMU11.1.1/HVF child refused its private disk:
`Failed to find file descriptor with matching flags=0x0`. Only a read-write disk
FD had been added to fdset1. Retained130B stderr, exit1/direct reaped/confirmed
group cleanup prove startup refusal; immutable input pins still match.

The [published QEMU invocation contract](https://www.qemu.org/docs/master/system/invocation.html)
describes fdset access through pre-opened descriptors and illustrates both
read-only and read-write descriptors for a single image. The native refusal
establishes this installed tool's requested read-only access mode. Repair the
fixed diagnostic by opening both modes on the fresh private disk, binding their
full metadata stamps/same inode, and adding both to fdset1. This is public CLI
contract use, not source inspection. Master documentation is a reference, not a
claim that QEMU11.1.1 equals master or that every future version is qualified.

Second native paused startup with **five image FDs** stays until its planned
cancellation, with no diagnostics and unchanged source pins. QEMU exits0
**gracefully after cancellation**. Original judge incorrectly required a negative
exit status. Correct it to accept0/TERM/KILL status only with `outcome=cancelled`,
confirmed signals and reaping. Exit0 alone never promotes success or final CPU.
Rejudge that same retained native run; no repeated VM for predicate changes.

## Distinct fixed diagnostic policy

`scripts/harness_guest_vm.py` owns one trusted fixed QEMU11.1.1/HVF profile:
1CPU, configured2GiB guest RAM, no NIC/share/monitor/agent/semihosting, named
`reasonbraid.inference` pipe channel. Native `-S` control pauses startup; actual
unpaused guest instructions and physical path behavior remain the next leaf.
Runtime version is checked through a bounded public query using the installed
Executable snapshot. OS/toolchain binaries/libraries are necessary read-only
external inputs; local working directory/HOME/TMP derive from this repository.

Preparation-only worker public wrappers keep their existing admission/signatures,
CPU30s maximum/current512MiB maximum/16KiB diagnostics. Only a private owned-child
engine seam accepts the fixed VM admission and explicit descriptor tuple. VM
policy is separately fixed: sampled direct CPU30s/current3GiB/wall45s/20ms interval,
combined console64KiB. This3GiB host-process guard is not configured guest RAM,
peak memory, whole-tree accounting, hard OS enforcement or production admission.
No arbitrary public runner argument, resource override or fallback profile exists.

The loop retains at most its declared combined pipe bytes and observes one
witness byte on overflow without retaining it; logs are exclusively created in
private storage. Cancellation/guard/refusal keeps bounded partial diagnostics.
The owned leader stays unreaped through group signal attempts; unknown cleanup
propagates the actual CleanupPending handle. Save the lifecycle receipt before
independent input rehash, so a readback failure cannot erase the consumed child.
Cancelled final CPU remains explicitly unknown rather than inferred from exit.

## Held inputs and separate mutable disk

Images requires the current complete-artifact qualification and exact private
source work binding. Open full-pinned kernel, initramfs and drivers read-only;
source metadata remains immutable. Reserve/finish a **new** sparse1GiB
`vm-disk.raw` in a separate diagnostic directory, open read-write/read-only disk
FDs, verify all initial zero bytes/full SHA and bind both descriptor identities.
The qualified source artifact disk is never passed to QEMU or modified.

Only those five image descriptors are passed in addition to ordinary stdio;
source/work directory descriptors and the Executable snapshot stay host-only.
Kernel/initrd use inherited `/dev/fd/<n>` and disk/driver use public fdsets.
Both channel names are fixed owned0600 single-link FIFO nodes with absent
extended ACL, same-volume/UID and no symlink. Recheck them before spawn.
Post-child full `pread` hashing of held immutable FDs ignores the consumer's
cursor but requires private metadata/size/byte pins. Disk may change only in its
already-reserved logical length; child read/written-byte counts stay unknown.
No path reopening substitutes for the held immutable descriptor proof.

## Native paused measurement and controls

Successful retained paused control:2.002222708s until cancellation, observed
CPU0.029294166s, sampled current maximum33,948,392B/91 samples, max sample gap
0.026256209s. Configured guest RAM2GiB remains distinct from this direct current
footprint. Exit0/reaped/signals true, stdout/stderr0; no final CPU sample or
complete pipe observation is claimed for that cancellation.
All three held input byte proofs and fresh disk1GiB/allocated blocks0 match;
stronger current qualification adds explicit input pins/qualification digest and
fresh full parent rehash without a third VM. Peak/tree/physical volume and parent
accounting remain unknown. Two native QEMU children total (one refused, one
paused/cancelled), zero providers; actual guest/Codex remains unqualified.

**Nine new/65 affected controls pass, zero skips.** Exercise distinct strict VM
admission and unchanged preparation refusals, explicit inherited file/absent
directory FD, invalid inheritance before child, combined output ceiling and
retained prefix, cancellation/reaping/unknown counters, FIFO type/mode/missing
refusal, held pread/cursor/pin/cancel, immutable sources/separate mutable disk/
closed FDs, fixed no-NIC/fdset/RAM/CPU arguments, and paused judge graceful0 plus
false-success/readback/lifecycle refusals. Metric fixture is explicit; native
paused evidence is separate. First broader invocation misspelled the monitored-
file module; retain its ModuleNotFoundError before corrected run. Book/gates pass,
all jobs consumed; production/launch never promoted.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_vm.py \
  target/harness-gateway-probes/guest-composite/<qualified-artifact-work-id>
```

Focused modules: `test_harness_guest_vm`, `test_harness_monitored_worker`,
`test_harness_monitored_file`, `test_harness_owned_child`,
`test_harness_process_metrics`, `test_harness_guest_sources`,
`test_harness_guest_composite` through project_env.py. Full log SHA-256
`a22866fa112302c529aa4c7198688c7c6305af2b4fb8f68580fc4fa03fd0928d`.
Evidence: `target/peer_harness_guest_vm_native_first.json`, `native_second.json`,
`native_final.json`, `affected_controls_first.log`, `affected_controls_final.log`,
`final_proof.json`, with same target prefix.
First refused work: `target/harness-gateway-probes/guest-vm-startup/7ab8f7a2222145f1a6e08c352484a51c`.
Qualified paused work: `target/harness-gateway-probes/guest-vm-startup/79af1fa9393a484c80cbb6efda161ac0`.
Its original receipt remains immutable; `qualification-v2.json` SHA-256
`a8cf0f746da5d6b54ffdcfeb8658d5416ce0da5dd51be489dac25030f8909a8e`
binds artifact qualification SHA
`ba4a2b6fdb3778a715370320d33a8f9a97309923a090da32f3d46ad2dad372ba`.
Next: unpaused complete-artifact guest regression with protected physical
prerequisites, actual canary positive control and synthetic named-channel Codex.


## REPAIR-0704 follow-up: actual boot transport supersedes paused assumptions

The five-FD receipt above qualifies only its original paused policy. Actual
unpaused boot with kernel/initrd `/dev/fd/N` silently reaches the CPU guard.
Public OS cursor census and same-byte regular-name contrast establish the repair:
current VM keeps full held pins/private named-inode checks, opens kernel/initrd
through regular names, and inherits only3 driver/disk FDs. The current paused
helper does not accept the old transport receipt as current policy. Disk fdset
access-mode/guard findings remain valid; full eight-physical/synthetic Codex
regression now qualifies separately. Details and exact scope:
[Prepared guest boot needs independent file opens](2026-10-04_prepared-guest-boot-needs-independent-file-opens.md).
