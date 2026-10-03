---
answers:
  - Does the public Linux Codex distribution run in the isolated guest?
  - Has the private guest transport worked in both directions?
  - May a launcher assume a fixed Linux virtio port number?
  - Does this result qualify inference or provider credentials?
---
# A guest channel binds by name, not enumeration

- **Type:** `finding + experiment`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.1.3.1`, DOC-0266.
- **Status:** public CLI version/help and bounded byte exchange qualified on
  local QEMU 11.1.1/HVF. No inference, typed broker or production qualification.

The [OpenAI publisher release](https://github.com/openai/codex/releases/tag/rust-v0.160.0)
provides `codex-package-aarch64-unknown-linux-musl.tar.gz`. Its downloaded
150,934,664 bytes match the release API's SHA-256:
`7f0fe42ff22ecfa3a47bc4a34f5b22c4218b431a4ec0aba51c7d98299f07900c`.
The complete public distribution is translated in memory into the guest image;
no upstream implementation or package scripts are inspected/executed. Published
binary reuse follows the [CLI interface](https://learn.chatgpt.com/docs/cli),
not a reconstructed build. Release metadata and verification:
`target/harness-gateway-probes/assets/codex-{release,receipt}.json`.

`scripts/probe_harness_guest_channel.py` extends the trusted boot experiment:
configured 2 GiB guest memory and 1 GiB private root disk, plus one read-only
17,743,872-byte kernel-driver image extracted from the hash-verified Alpine ISO.
The public driver image is a block artifact, not a host-directory share. The
actual guest sees exactly `vda`/`vdb`, `vdb` is read-only and a filesystem write
to that asset fails. All writable project data remains on `vda`, backed by the
repository-local image. No NIC, host share, monitor, guest agent or semihosting
is enabled. Installed QEMU/hypervisor facilities remain necessary read-only
external toolchain inputs; assets, FIFOs, state and logs are repository-local.

Public QEMU character-device/device arguments bind one private two-FIFO pipe
to a `virtserialport` named `reasonbraid.inference`. The first run assumes
`vport0p1`: CLI version/help pass but no named channel or reply is observed, so
the receipt refuses qualification. The actual guest enumerates `vport2p1`.
Select exactly the configured name through the observable sysfs interface,
then require its device to be a character device before opening it. Never
create an ordinary file at an assumed device path. The filename is an observed
enumeration, not a portable constant.

With that binding, actual Linux Codex prints `codex-cli 0.160.0`; its `exec
--help` succeeds and advertises the required repo-check flag. Neither command
starts inference or resolves an actual provider credential. The guest sends
one fixed marker, the host receives exactly it and writes a fixed reply, and
the guest reads that reply. This is a bounded byte exchange, not an HTTP relay,
typed request, arbitrary command or general network channel. The host rejects
unexpected or over-256-byte exchanges, cancellation and deadline without a reply.

The final actual run exits 0 without timeout in about 1.83 seconds excluding
image preparation. All 23 required positive/negative observations pass. A
synthetic parent environment marker is absent in the guest; private host-file
direct/symlink reads fail. Guest loopback works; a host service responds before
and after, receives only those two host controls, and the host canary is unchanged.
`target/peer_harness_guest_channel_final.json`; the first refusal and first
named-port success remain separately retained. All child/service/thread results
are consumed and reaped.

Three channel controls pass: real FIFO fragmented positive exchange;
wrong/oversized/cancelled requests receive no reply; the judge requires all
positives, denials, exact character-device binding and attributed host/channel
receipts. The four existing boot controls also pass; the original one-disk
actual guest still qualifies after helper extension. Logs:
`target/peer_harness_guest_channel_controls.log` and
`target/peer_harness_guest_channel_boot_regression.json`.

Version/help is not a completed harness turn. This result contains no provider
request, TLS/authentication, credential-separated broker, malicious model action
or hypervisor escape proof. `.4.3.2.2.1.3.2` owns fixed/bounded typed inference;
`.1.3.3` owns actual synthetic CLI completion and credential attribution. Profile
assessment, launcher, ACTION-BOUNDARY and both node budgets remain required.
No runtime adapter, live qualification or release/security gate changes here.
