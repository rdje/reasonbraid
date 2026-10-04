---
answers:
  - What format and fields does the pinned publisher base initramfs actually contain?
  - Which independent public-reader checks qualify its bounded census?
---
# Base initramfs is a bounded measured newc source

- **Type:** `qualification + diagnostic repair`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.1`, DOC-0275.
- **Status:** actual source-format census qualified locally; complete assembly due.

## Contract and measured source

The [published Linux format](https://docs.kernel.org/driver-api/early-userspace/buffer-format.html)
permits concatenated compressed/uncompressed cpio archives with zero padding.
Newc fields have110-byte headers, hexadecimal numeric fields, NUL names and
four-byte alignment. CRC-format checksum is an unsigned byte sum, not CRC32.
A trailer resets the hard-link tuple table. These are format contracts; they do
not decide which overlapping guest paths a composed image should retain.

Own `scripts/probe_harness_initramfs_contract.py` and controls before creation.
Use the already protected ISO-derived `base-initramfs.gz` pin:
10,161,578 B / SHA-256
`5b9de8ff7b4f3055f6cf940e1ff869790415cf81b7ea1e399ee60448bc1a2c4d`.
The held descriptor's complete size/hash/stamps settle after each pass. No
submodule implementation, host extraction, hook, VM or provider is involved.

Bound exact gzip framing/expansion, newc fields/names/entries/body chunks and
private metadata output. Limits:128 MiB decoded,8191 data entries,4096-byte
name field,1024-byte guest symlink target,64 KiB reads,2 MiB metadata reservation.
Literal names/targets stay guest data. Validate magic/numeric fields, terminators,
alignment, CRC byte sums when present, kind/body constraints, duplicate names,
truncation and zero tail. Observe link groups; do not reconstruct or install them.

Actual source has one gzip member and **307 entries**:86 directories,206 regular
files and15 symlinks. Every magic is070701; all numeric UID/GID values are0,
no extra trailing name NULs, no hard-link group, no special file. All entries
carry archive identity `(major, minor) = (0,355)` with referenced device fields0.
These identity fields are retained observations, not newc-output defaults.
The trailer starts at28,517,084, has namesize11/body0/nlink0, and ends at decoded
EOF28,517,208 with no trailing zero bytes. Its zero nlink differs from the new
encoder's own trailer; the published marker body is zero and its raw bytes remain
part of the qualified source. Composition policy will preserve this source
without silently rewriting its identity or trailer fields.

Encoded bodies total28,467,533 B:28,467,315 regular bytes plus218 literal link
bytes. Decoded SHA-256:
`b368ae53584c36a8f7a069c5a669d2699290c04652c76d85f02ac7cf32fce097`.
Private307-row metadata/body-digest dataset134,293 B / SHA-256:
`26ffc581de3444e9fe1d749b500a446a59636fcd46cbe9996ef4d595d2ef33aa`.
A separate public zlib gzip-wrapper pass streams the same full decoded length/
hash and member count. Parent private-row readback independently re-derives every
record's geometry, summary counts/groups/body extents and trailer/EOF geometry.

## Public-reader coverage and scopes

A guarded public bsdtar3.5.3/libarchive3.7.4 listing agrees on all307 normalized
names in order. Two regular-file samples are selected deterministically as the
largest bounded positive-body files with nlink1. They stream into private files,
are independently rehashed through held pins, and agree on exact extents/digests:

| Sample | Bytes | SHA-256 |
| --- | ---: | --- |
| usr/lib/libcrypto.so.3 |4533144|260d17c5fb9632a033c30d35752ade78c758de34f9d6089cfd07de4902c365b8|
| usr/lib/modules/6.18.52-0-virt/kernel/fs/ext4/ext4.ko |1585631|3ed71fb50e2fd585697a30e501c20ac8f92383a58b96139f6775a9ff4b8940f1|

This is full private field/body census, full independent gzip decoded-byte proof,
all public names and **two independently read public bodies**. It does not claim
independent public verification of every per-entry mode/owner/body digest or a
ready guest image. Placement/overlap choices remain owned by `.3.3.3`.

The raw worker selects CPU10 s/current footprint128 MiB/deadline30 s,16 KiB
diagnostics and inner25 s checks. Final observed CPU0.260758666 s/current sampled
maximum19,530,232 B,14 samples. Three streamed public reader children select
CPU30 s/current128 MiB/deadline20 s; CPU0.038115958/0.037815375/0.037400041 s,
current maximum2,048,288/2,048,288/1,999,136 B, three samples each. Listing reserves
2 MiB, each sample16 MiB, total34 MiB public logical reservation. All four guarded
children exit0/reaped/confirmed groups/final CPU observed/stderr empty. One
separate5 s/16 KiB version query is consumed with unmeasured CPU/memory. These are
sampled direct-process counters, not hard, peak, tree or whole-parent accounting.
Child input read bytes remain unknown; held input identity is separately checked.

## Owned diagnostic failures and controls

First worker used a relative script path under its private cwd, exited2/reaped.
Repair to derive its executable script path from the runtime repository root.
Next raw worker completed, but parent requested4 MiB through the existing2 MiB
private-file reader ceiling. Use the shared ceiling and retain producer/lifecycle
before dependent readback; finite dependent refusals now retain a final receipt.
No shared storage ceiling is weakened.

The next run proves both sampled body hashes but exits1 because `--no-recursion`
followed the first filename and bsdtar treated it as another archive pathname.
Judge correctly refuses despite matching bytes. Move every option before the
first pathname and add an exact argument-order/kind/bounds control. All failed
children are consumed; failed prefixes/diagnostics remain retained. No failed
run is reported as qualification.

Eleven new controls and retained gzip/newc/ISO-stream/two-pass conversion controls
pass **55 tests, zero skips**. They falsify corrupt byte sums, paths/links/kinds,
extra NUL/padding/tail/truncation, bounds, cancellation, public gzip corruption/
ceiling/deadline, summary/row geometry and typed forged source/framing/storage/
public/lifecycle fields. Current stronger judge requalifies the unchanged final
native producer; protected producer/dataset/listing/sample hashes re-derived.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_initramfs_contract.py \
  target/harness-gateway-probes/iso-stream/<iso-work-id>
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p 'test_probe_harness_initramfs_contract.py'
```

Final evidence: `target/peer_harness_initramfs_contract_native_after_arguments.json`,
`native_final.json`, `native_reverified.json`, `affected_controls_final.log` with
that same target prefix; protected
`target/harness-gateway-probes/initramfs-contract/4ea1f34306714bf48e1606755232d40b/`.
Original `receipt.json` and worker `stdout` remain unchanged; private
`current-qualification.json` adds independently re-derived summary verification.
Refused roots9a35e7a2ebe34f9188d610aacb586618,
f7519541b50845f89b30f5474a2959cd and67fb8e6eea744ea3b1e53dde9fcd27df
remain under the same private base. Book/doctrine gates pass. Next: bounded gzip
encoder, explicit measured placement/overlaps, then complete artifacts/disk.
