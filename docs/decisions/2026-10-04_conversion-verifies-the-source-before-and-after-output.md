---
answers:
  - How does pinned tar conversion bind every streamed body to its metadata?
  - What changes when fractional tar timestamps become newc seconds?
  - What does actual archive conversion prove before guest image preparation?
---
# Conversion verifies the source before and after output

- **Type:** `implementation + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.2.3.2`, REPAIR-0692.
- **Status:** two actual pinned conversions qualified locally; image assembly due.

## Source identity and two passes

The old diagnostic materializes expanded archives and changes ownership/time/link
metadata. The bounded gzip, independent tar reader and newc emitter now have their
own qualification, but the emitter alone does not know that its bodies match a
verified source. `scripts/harness_tar_to_newc.py` connects these contracts under
one cooperative absolute deadline/cancellation function and an outer explicitly
monitored trusted direct worker. This is a serial host preparation operation;
callers hold the asset and private output directory throughout it.

A PinnedAsset verifies the finite compressed size/SHA-256 before consumption and
keeps its read-only no-follow descriptor. The first streaming pass verifies all
gzip framing, tar metadata/bodies, padding and complete EOF. Each source read is
at most64KiB and contributes to a fresh compressed-byte count/hash; metadata
stamps and the consumed pin must still match at pass completion. Retain at most
8192 immutable entry records and regular-body SHA-256 values, not ordinary bodies.
The canonical source dataset is sorted compact JSONL of entry fields plus its
regular-body digest (empty digest for other types), as in REPAIR-0690.

Only after that pass does a complete newc plan validate source path topology,
known backward regular hardlinks, numeric metadata, selected time precision and
output geometry. Invalid framing, precision or extent refuses before file creation.
The converter reserves exactly the planned encoded extent within the selected
maximum1GiB file allowance and PreparedFiles total/slot envelope. These are logical
reservations; observed file blocks and unknown filesystem metadata remain separate.

The second pass rewinds the same held source descriptor. Every entry must equal
the first snapshot in order, and each streamed body's count/hash must match its
snapshot. Gzip/tar EOF and the complete compressed pin/stamp are checked again.
Only then is the newc completion trailer emitted. A changed/incomplete/cancelled
second pass retains the private partial file without a completion trailer; no
charge/reservation is refunded. A storage-complete file that fails later inspection
is retained too; durable file completion does not certify conversion or image
readiness. PreparedFiles fsyncs the file/directory and closes its FD on exit.

This establishes consumed source identity at the held-descriptor checkpoints,
not a detached publisher signature, secure boot or immunity to arbitrary trusted
host-owner mutation after return. Source directory/operator/profile qualification
and its lifetimes remain caller responsibilities. No host archive extraction,
upstream/submodule implementation, foreign repository write, package execution,
guest, provider or node opt-in occurs in this conversion.

## Representation and independent private readback

Numeric uid/gid, permission bits, regular bodies, supported links and directories
are preserved. The [published Linux newc format](https://docs.kernel.org/driver-api/early-userspace/buffer-format.html)
has seconds precision, not tar's fractional PAX times. Actual conversion selects
seconds-floor explicitly: no automatic fallback. Alpine changes0 timestamps;
Codex changes51 of54 entries. The source dataset retains original nanoseconds;
the represented dataset uses the selected whole seconds. Kernel timestamp
retention still depends on CONFIG_INITRAMFS_PRESERVE_MTIME and remains unqualified.

After storage completion, the independent inspector opens a held private600
single-link regular FD beneath the held private directory, checks exact length,
and decodes published110-byte fields directly. It does not reuse encoder Plan
records or headers. Check every name/NUL,4-byte zero alignment, type/mode/uid/gid,
whole seconds, body extent/hash, literal symlink, inode/link group, trailer and
exact EOF. Source graph independently supplies known group counts and targets;
regular bodies are hashed in at most64KiB chunks. Directory nlink2 is the chosen
archive representation, not an assertion about eventual guest child-link counts.
The whole encoded-file SHA and represented-entry dataset SHA are re-derived.
Descriptor stamps/private validation before and after catch changes even when
rewritten bytes are identical. No whole output file enters memory.

Only the combined conversion receipt has source_identity_qualified=true. The
primitive emitter retains its own false source flag; readback/representation/
conversion all retain image_qualified=false and launch_qualified=false. Source
qualification belongs to this verified conversion, not a real-node launch.

## Actual native results and independent reference

Before conversion, bounded REPAIR-0690 public tarfile reference JSONL independently
derives expected original/whole-second entry dataset hashes, encoded geometry,
body counts and fixed reader samples. It is not a reference made from newc output.

| Pinned distribution | Entries | Regular body bytes | Encoded newc bytes | Floored times |
| --- | ---: | ---: | ---: | ---: |
| Alpine3.24.2 arm64 minirootfs |515|8,655,157|8,727,472|0|
| Codex0.160.0 arm64-musl package |54|401,678,403|401,686,620|51|

Alpine original/represented dataset SHA:
`73ef1dfb2473be8bb4f6ff7ba9171d094ddfc84c3b3781e99e9ba5184ab195c1`.
Codex original:
`aabc40fc7a25c24b4e9499b9483cd9253f11e6eaee91ce03ce1ac6964af59712`;
represented:
`446c7087f1bddfb8418f10d7d837f4ea5f3d5e4e68a2d8f8b5b96c78a0378e03`.
Private output hashes:
Alpine `b22f05ab4d52ef266333e2b01f04a3b5fd6dd95985c1b07b59d7cc2616fce5c2`;
Codex `5b27f270f4c8a5df396fe732af1b6de65046131f206b34553cb0177385dc75f3`.
The parent independently streams/re-hashes both completed private output FDs,
checks stamps/extent, and re-derives private producer/report equality.

`scripts/probe_harness_tar_to_newc.py` runs two fixed actual conversion workers
on measured Darwin27.0 arm64. CPU guard30s, current-footprint guard256MiB,
outer deadline45s, combined retained stdout/stderr16KiB, inner deadline40s.
Alpine observed CPU0.262233s/current-footprint max18,579,960B, elapsed0.272388s,
14 samples/max gap0.021053s. Codex CPU2.56379275s/18,792,976B, elapsed3.737750s,
177 samples/max gap0.025351s. Both exit0, output complete/stderr0, final CPU
observed, group signals confirmed and direct leaders reaped. These are sampled
direct-worker observations, not lifetime peaks, process-tree totals, hard caps,
benchmarks or guarantees of later guest workloads.

Seven separate fixed public OS commands are consumed: one reader version and,
for each output, nonrecursive selected-name list, numeric metadata list and a
small known regular body to stdout. OS bsdtar3.5.3/libarchive3.7.4 recognises both
files. Samples confirm Alpine regular Busybox, numeric root metadata and literal
absolute/relative symlinks; Codex numeric1001 ownership,248,966,648B CLI size and
package metadata. Selected7B/206B stdout bodies hash-match the independent source.
The [public BSD tar interface](https://man.freebsd.org/cgi/man.cgi?query=tar&sektion=1&format=html)
documents nonrecursive directory selection and stdout body output. No host file
extraction occurs. These commands have separate5s/16KiB owned lifecycle bounds;
their CPU/memory and the parent's rehash are outside the conversion worker's
direct counters. OS executable/libraries and installed Python are necessary
trusted read-only external inputs, never writes/dependencies on another Git repo.

## Refusal controls and corrected diagnostics

Fifteen new controls plus affected harness/census controls pass144 tests, zero
fail/skip. Exercise pinned changed source, bad CRC, invalid explicit precision,
too-small output before creation; second-pass body/metadata/order/extra-entry/
pin mismatch and cancellation with partial retention/no trailer; private mode/
symlink refusal; published-field/body/padding/trailer/extent corruption and late
same-byte stamp change; large streamed body/read ceilings. Typed native judge
mutations reject fabricated summaries, boolean counts, lost source/EOF/dataset
binding, unknown cleanup/CPU/tree/footprint and missing public-reader evidence.

The first native public sample selector recursively includes directory children,
so its strict judge correctly refuses. Derive literal link length rather than
guessing13B as12B; add documented --no-recursion and a regression control. The
second native captures/readback all pass but its judge wrongly compares the
allowed1GiB plan ceiling to the exact admitted file extent. Check these distinct
quantities separately, add judge mutation controls and requalify unchanged
completed producer evidence/output hashes. Retain both failed reports/captures.
The sandbox initially refuses13 existing synthetic-loopback cases at bind; rerun
the same136 harness controls with execution authority → all pass, plus8 census.
That environment refusal is preserved and never counted as a code pass.

Evidence:
`target/peer_harness_tar_to_newc_{controls_final.log,affected_controls_approved.log,census_controls_final.log}`;
`target/peer_harness_tar_to_newc_reference_expectations.json`;
`target/peer_harness_tar_to_newc_native_{first.json,final.json,qualified.json}`;
private final producer/output/captures beneath
`target/harness-gateway-probes/tar-to-newc/f93d58d261fb4596bdd2d17ed2df731d/`,
including `receipt-requalified.json`. Both native outer stderr files are0B.
No job remains unconsumed. Image/kernel/driver/disk assembly and actual prepared
guest regression are the next owned leaves; production authority/spend/lifecycle/
adapter/hostile actions remain outstanding and overall status/gates unchanged.
