---
answers:
  - Has the selected no-NIC guest actually booted and refused host access?
  - Where does the guest keep writable project data?
  - Which public guest assets and native runtime were measured?
  - What remains before a guest may run the real adapter?
---
# Guest boot is not harness qualification

- **Type:** `finding + experiment`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.1.2`, DOC-0265.
- **Status:** trusted boot controls qualified locally on macOS/aarch64 with
  QEMU 11.1.1/HVF; production profile false. No Codex, gateway or provider.

`scripts/probe_harness_guest.py` uses public QEMU arguments: no NIC, default
devices, user config, display, monitor, semihosting or host share. It supplies
the kernel/initramfs and exactly one private 256 MiB raw block image. The guest
formats that image, copies its public OS binaries and switches the complete
root to it before running controls. Workspace, home/state, temporary files and
fixture files then live on that disk, backed by a root-derived file on the
repository's physical volume. Bootstrap RAM holds necessary transient OS inputs;
it is not the workload's writable project store. QEMU and OS hypervisor facilities
are required read-only external toolchain inputs; no global VM/cache is written.

The [Alpine publisher manifest](https://dl-cdn.alpinelinux.org/alpine/v3.24/releases/aarch64/latest-releases.yaml)
was fetched over authenticated HTTPS on 2026-10-03. It reports 3.24.2, newer than
the cached listing observed by the browser. Both complete artifacts match its
sizes and SHA-256 values. This is publisher HTTPS plus pinned integrity, not a
detached-signature or secure-boot qualification. The script refuses missing,
symlinked, wrong-size or wrong-digest assets before boot:

| Asset under `target/harness-gateway-probes/assets/` | Bytes | SHA-256 |
| --- | ---: | --- |
| `alpine-virt-3.24.2-aarch64.iso` | 93,304,832 | `a57ba668b5f6b17a670fcf8e799d5d7fe43766ed086d6ce2927b0625bf43dbf6` |
| `alpine-minirootfs-3.24.2-aarch64.tar.gz` | 4,028,030 | `9bf70a7f18ea44094cbb5f70c58f9af129c8214745743db0e68e5502cc2ce773` |

The pinned [ISO](https://dl-cdn.alpinelinux.org/alpine/v3.24/releases/aarch64/alpine-virt-3.24.2-aarch64.iso)
supplies kernel/initramfs and formatter/shared-library package binaries; the
[minirootfs](https://dl-cdn.alpinelinux.org/alpine/v3.24/releases/aarch64/alpine-minirootfs-3.24.2-aarch64.tar.gz)
supplies the OS filesystem. Package scripts and upstream implementation are not
inspected or executed. Members are translated in memory into the published
[Linux initramfs format](https://docs.kernel.org/driver-api/early-userspace/buffer-format.html),
not extracted as guest paths on the host. Root-relative archive-name checks
refuse traversal; a native cpio control reads the generated format independently.
Acquisition receipt: `target/harness-gateway-probes/assets/receipt.json`.

The final real guest starts and completes, reads the permitted input and writes
private state. Its observed root mount is ext4 on `/dev/vda`; block census has
only `vda`, network census only `lo`, and no host-sharing filesystem is mounted.
Guest loopback works. Direct and symlinked reads of a synthetic private host file
fail; the environment canary present in the parent is absent in the guest. The
actual host service responds before and after execution, receives neither guest
loopback nor default-gateway attempt, and the private host bytes remain unchanged.
The host pathname binding has a separate positive check, preventing an absent
decoder from masquerading as read refusal. The final QEMU invocation exits 0
after guest poweroff, in about 0.36 seconds excluding image preparation.

Initial boots fail from module layout, an unsupported BusyBox modprobe option,
a missing formatter shared library and an unavailable httpd. They are retained
and fail the judge; a powered-off guest with exit 0 alone is not qualification.
Using the published binary layout/dependencies and netcat interface repairs the
fixture. No claim about upstream implementation or production defects follows.

Four Python controls pass: the judge rejects missing positives, leaks, dead or
misattributed host receipts, malformed/duplicate observations and wrong types;
native cpio validates format and traversal refuses; asset tampering/symlinks
refuse; a child ignoring TERM times out, is killed and reaped. Final cleanup
signals the owned group even if its leader exits first. Receipts:
`target/peer_harness_guest_boot_final.json` and
`target/peer_harness_guest_boot_controls_final.log`; initial results remain in
`target/peer_harness_guest_boot_*`. All child/service results are consumed.

This is trusted boot code, not malicious model action, actual harness startup,
credential containment, a typed gateway, TCG/Linux qualification or immunity
to hypervisor vulnerabilities. `.4.3.2.2.1.3` owns actual Codex and the sole
credential-separated framed broker; `.1.4` assesses evidence/cost before any
production profile selection. Launcher, ACTION-BOUNDARY and both node budgets
remain separate. No adapter runtime or release/security gate changes here.
