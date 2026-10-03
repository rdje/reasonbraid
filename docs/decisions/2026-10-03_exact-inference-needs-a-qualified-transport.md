---
answers:
  - Is an exact native inference endpoint qualified by the installed public contracts?
  - May the launcher rely on a handwritten macOS sandbox profile?
  - What stronger isolation experiment owns the remaining gateway work?
  - Does selecting a virtual machine qualify a production harness?
---
# Exact inference needs a qualified transport

- **Type:** `finding + experiment`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.1.1`, DOC-0264.
- **Status:** public contract census complete; guest experiment selected, not run
  or production-qualified. Real-node opt-in remains unavailable.

DOC-0263 actually reached a second localhost service through the native domain
rule. The installed Codex 0.160.0 public schema generator succeeds and exposes
domain permissions and HTTP/SOCKS listener ports. Those listener settings are
not destination-port permissions. The generated interface does not supply the
`SandboxStateMeta` contract mentioned by sandbox helper help. The installed
public interface and measured proxy therefore do not establish the required
exact endpoint; do not invent helper-state JSON or inspect implementation to
construct an undocumented contract. Evidence lives in
`target/harness-gateway-probes/public-contracts/receipt.json`.
The [public schema interface](https://learn.chatgpt.com/docs/app-server) is tied
to the installed binary; the [permissions reference](https://learn.chatgpt.com/docs/permissions)
separates command proxying from model traffic and strips ports from domain rules.

The installed macOS `sandbox-exec` man page calls it deprecated. Apple's
[DTS guidance on custom sandbox profiles](https://developer.apple.com/forums/thread/661939)
states that SBPL is unsupported for third-party products. A handwritten profile
is therefore not the selected production foundation. This is a contract finding,
not a claim that every macOS isolation mechanism is impossible.

The local runtime census finds QEMU 11.1.1, with aarch64 `virt`, `pipe` character
devices and both `hvf` and `tcg` accelerators. No container or VM manager is found
by the scoped PATH/application-name inventory. ARM help first failed without a
machine; the corrected public help exits 0. No virtual machine has started.
Receipts: `target/harness-gateway-probes/runtime-inventory.json` and
`target/harness-gateway-probes/public-contracts/qemu-receipt.json`.

Select a bounded guest experiment using only published QEMU interfaces. Its
[invocation contract](https://www.qemu.org/docs/master/system/invocation.html)
provides `-nic none`, `-nodefaults`, disabled monitor/semihosting and a two-FIFO
pipe backend. Use the [aarch64 virt machine](https://www.qemu.org/docs/master/system/arm/virt.html)
with an authenticated publisher kernel/root image, no host filesystem share,
guest agent or passed credential. Writable guest files, temporary state and
logs must be backed by private files on this repository's volume. Installed
QEMU and OS hypervisor facilities are necessary read-only external toolchain
inputs; no system installation, global VM store or other repository is amended.

One private virtio-serial channel is the proposed inference transport. The host
broker, outside the guest, owns the fixed upstream and its credential. It accepts
bounded typed requests, fixes method/path/model, refuses redirects and arbitrary
destinations, and enforces calls, bytes and deadline. A guest-local HTTP bridge
may expose the published Responses interface to Codex; guest loopback is not a
host service. Guest bytes never select a host command or pathname. Malformed or
exhausted requests must refuse before upstream dispatch. These are requirements
for `.4.3.2.2.1.3`, not existing implementation claims.

The parent is decomposed into safe leaves: `.1.2` qualifies guest boot, permitted
input/private disk and denied host access; `.1.3` qualifies the broker and actual
Codex with synthetic credentials/responses; `.1.4` assesses evidence and cost
before selecting a production profile. Malicious model-directed actions remain
`.4.3.2.3`; launcher and both budget gates remain separate. Qualification of this
experiment cannot prove immunity to hypervisor vulnerabilities. No provider
credential, live API, runtime adapter code or release/security gate changes here.
