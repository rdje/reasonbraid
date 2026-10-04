---
answers:
  - How are complete protected guest artifacts encoded without loading whole archives?
  - Which byte and resource proofs qualify the actual composite artifacts?
  - Does complete artifact qualification prove physical guest behavior or launch readiness?
---
# Complete guest artifacts have independent byte proofs

- **Type:** `implementation + native artifact qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.4`, REPAIR-0702.
- **Status:** complete fixed synthetic qualification artifacts pass native byte
  proofs; actual guest regression/production/launch remain required and false.

## Fixed held inputs and serial output

`scripts/harness_guest_composite.py` binds the previously qualified raw base,
root, three APK newc outputs, prefixed Codex, kernel and public driver image to
fixed full `(size,SHA-256)` pins. All eight original descriptors undergo complete
initial private64KiB-chunk verification before **any output** is reserved.
Wrong source pins, profile metadata, locations, cancellation and reservation
contracts refuse before creating generated files. No host archive extraction,
mount, upstream implementation read or foreign repository write occurs.

Reconstruct Program from its two bounded literal inputs and fixed templates;
compare Entries/bodies/hashes again so a replaced object attribute cannot grant
arbitrary script authority. Placement's six metadata pins/exact45 overlaps and
planned archive geometry must agree with the fixed encoded-file pins.
Base28,517,208 B remains byte-for-byte unchanged, including minor355/trailer
nlink0; it is never emitted from a newc Plan.

Generated parents and controls use two exact private newc reservations; regular
body size/hash must match the trusted Program before emission. Hash the complete
emitted representation through finite `pread` without moving Writer's cursor.
Reopen both as held prepared inputs and concatenate all eight archives in the
fixed order below. Each consumed size/hash/EOF verifies immediately; the final
checkpoint rechecks every held archive and requires all eight complete passes
before deflate finish/gzip footer. Keep all descriptors through the serial unit.
Then copy fixed kernel/drivers with complete consumed verification before output
finish; create a fresh sparse1GiB private disk with zero bytes actually written.

Linux's [published initramfs buffer grammar](https://docs.kernel.org/driver-api/early-userspace/buffer-format.html)
supports concatenated newc archives and trailers within a compressed stream.
That representation contract does not prove physical type replacement: actual
bin/sbin/lib transitions and virtual proc view remain `.1.3.3`'s required proofs.

All six output files are exclusive0600 in an owned0700 same-volume directory.
Admit a **1,370,323,352 logical-byte envelope** before the serial unit: compressed maximum
256MiB, disk1GiB, exact kernel10,387,968 B/drivers17,743,872 B, and generated
476+13,756 B. Each file's maximum is reserved before its creation; final reserved
total equals the admitted envelope. Actual six-file logical total is1,267,492,832 B, with observed
allocated file blocks196,091,904 B. Physical volume and filesystem metadata
ceilings remain unknown; these counters exclude prior inputs and diagnostic
files. No reservation is refunded or partial output deleted on failure.

## Actual eight-archive composition

Native Program uses34 input bytes and the same60-byte relative canary path as
REPAIR-0701. The canary file is not created by this diagnostic. Full decoded
composition is **440,099,040 B**, SHA-256:
`cee7fc05923c5ee96fffb498aeb3ecae5feab03f01441b143ee367a1b9cb05f6`.

| Archive | Offset | Bytes | Full SHA-256 |
| --- | --- | --- | --- |
| base | 0 | 28517208 | b368ae53584c36a8f7a069c5a669d2699290c04652c76d85f02ac7cf32fce097 |
| root | 28517208 | 8727472 | b22f05ab4d52ef266333e2b01f04a3b5fd6dd95985c1b07b59d7cc2616fce5c2 |
| e2fsprogs.apk | 37244680 | 484628 | 411b8898d37db148d1e4587f876bf9fd050fc71721ff56e3747778213d593de2 |
| e2fsprogs-libs.apk | 37729308 | 600372 | accfed00fcefc5a3431e1c10612583b4c0c30368ce648b00ea01f2e82900eb47 |
| libcom_err.apk | 38329680 | 67972 | 02ec7bdf12e8c93260a7bd0d574c328bad6e732eb705b6e6d4e10ffe3ec6c999 |
| generated-parents | 38397652 | 476 | 0738a3af4fc34cf80a991e05f6acabaa3628eb8d88c0b377a7dad222e4e695df |
| codex | 38398128 | 401687156 | a31f709b627d494a2415dd58d95c5a2a729fcf99ec829ae4dd46d2a0892c341e |
| generated-controls | 440085284 | 13756 | 0bd4a4f565287fd517dc095fe2ab6b22bfe48ba7b58ad2e08caf22abfd5479df |

Actual `initramfs.gz` is **165,604,936 B**, SHA-256:
`70875cda30597181a50e866eb344530ab605ee3ebe2e27a0fb91f7822c51bab4`.
Single-member zlib1.2.12 encoding: level6/raw window-15/memory8, mtime0/OS255,
CRC32 3879755217. Largest input65,536 B and returned block68,793 B. Encoder
splits returned blocks at its own64KiB policy; this is smaller than Writer's
256KiB acceptance ceiling. Returned-block ceiling is128KiB, compressed256MiB;
none of these are process-memory or physical-storage hard guarantees.

## Independent complete readback

Parent `probe_harness_guest_composite.py` inspects both generated newc files
using public110-byte header fields, alignment, trailer, exact metadata and every
body digest from an independently constructed Snapshot. Its expected geometry
uses the published header/name/body/alignment formula, not Emitter records.

A separate bounded **public zlib gzip-wrapper** decoder verifies CRC/framing,
exact EOF/single member and full decoded SHA/CRC. It hashes each full archive
extent independently and compares all eight pins, rejecting extra member/byte,
truncation, corruption, forged extent/order or decoded mismatch. Compressed
PreparedSource receives full initial and consumed verification. Kernel/drivers
are independently rehashed in both passes. Full finite1GiB disk readback proves
all zeros with SHA-256
`49bc20df15e412a64472421e13fe86ff1c5165e18b2afccf160d4dc19fe68a14`,
observed allocated blocks0 and known written bytes0.

The first native producer already passed all original proofs. Final review added
explicit independent CRC equality and generated-emission receipt checks to the
judge. Current readback preserves every original measurement, adds decoded CRC,
and requalifies the **same artifacts without rerunning the worker**. Original
producer/root receipt remains immutable; `current-qualification.json` records
stronger current qualification. Primitive flags stay artifact/image/launch false;
only the aggregate diagnostic reports `artifacts_qualified=true`. It grants no
physical guest, production-program, credential, node or launch qualification.

## Monitored native worker and controls

Worker selects monitored direct-process CPU30s/current footprint128MiB/outer
wall60s, inner55s guards,16KiB diagnostics. Actual observed CPU12.017399666s,
sampled footprint maximum22,577,680 B,554 samples, largest sample gap0.022134917s.
Exit0/direct reaped/confirmed group signals/complete pipes/final CPU all true;
stdout14,872 B, stderr0. Peak/tree counters unknown and hard caps false.
Parent metadata/full independent readback CPU/memory remains unmeasured.

**13 new/79 affected controls pass, zero skips.** Positive fixture independently
decodes all eight archives/generated content/copies/zero disk. Negative controls
cover mutated program/upfront contract/source mismatch, cancellation after first
gzip chunk, late consumed pin/final metadata checkpoint/compressed ceiling with
retained incomplete output and no subsequent copies, public CRC/truncated/extra
member/extent forgery, disk mismatch/cancel, and aggregate typed lifecycle/source/
CRC/emission/readback/resource false promotions. Small fixture pins are explicitly
patched; synthetic census counters exercise the judge, never actual qualification.
Book/doctrine gates pass; every worker/check/readback result is consumed.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_composite.py \
  target/harness-gateway-probes/initramfs-contract/<base-metadata-id> \
  target/harness-gateway-probes/tar-stream/<tar-metadata-id> \
  target/harness-gateway-probes/apk-stream/<apk-metadata-id> \
  target/harness-gateway-probes/iso-stream/<iso-id> \
  target/harness-gateway-probes/tar-to-newc/<root-id> \
  target/harness-gateway-probes/apk-to-newc/<apk-id> \
  target/harness-gateway-probes/guest-sources/<raw-base-id> \
  target/harness-gateway-probes/codex-prefix/<codex-id> \
  target/harness-gateway-probes/program-fixture/private-canary
```

Focused modules: `test_harness_guest_composite`, `test_harness_guest_program`,
`test_harness_guest_placement`, `test_harness_guest_sources`,
`test_harness_newc_stream`, `test_harness_gzip_encoder`, `test_harness_prepared_storage`,
through project_env.py. Full log SHA-256
`3d50b5e24a7a57f6e9bcc503a982188ec6bfef7ff508e0efce76528195b55aad`.
Evidence: `target/peer_harness_guest_composite_native_first.json`, `native_final.json`,
`native_first.stderr`, `controls_first.log`, `controls_second.log`,
`affected_controls_final.log`, `final_proof.json`, with the same target prefix.
Private work: `target/harness-gateway-probes/guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae`.
Original receipt SHA a4157efea97e5a38bd778cfacf5ef0a51ae8277baa23aebb4046cf6e209047ad;
current qualification SHA ba4a2b6fdb3778a715370320d33a8f9a97309923a090da32f3d46ad2dad372ba.
Next `.1.3.3`: actual prepared-image private disk/named-channel Codex/refusal/
cancel/retention regression, including all protected physical prerequisites.
