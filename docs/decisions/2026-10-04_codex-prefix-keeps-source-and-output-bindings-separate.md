---
answers:
  - How does prefixed Codex output verify its original source names and bodies?
  - What actual private prefixed archive has been independently read back?
---
# Codex prefix keeps source and output bindings separate

- **Type:** `implementation + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.1`, REPAIR-0699.
- **Status:** actual fixed prefixed archive qualified; composite/generated content,
  private disk, physical guest transitions and launch remain owned.

## Two source passes and one transformed representation

Add optional `entry_prefix` and `expected_dataset_digest` to
`scripts/harness_tar_to_newc.py`; default conversion receipts/API remain unchanged.
Prefix admission is exactly `opt/codex`, requires an explicit lowercase64-hex
metadata pin, and refuses malformed options before scanning. Complete first-pass
source framing/full source pin and canonical metadata/body-digest scan precede
output reservation. A mismatched required metadata pin creates no output.

Transform names/root-dot and known hardlink targets while preserving UID/GID,
modes, sizes, source nanosecond timestamps and literal symlink targets. Plan
validates transformed topology/path bounds and explicit time precision before
creation. During the second pass, compare the reader with **original** source
Entries and the emitter with **transformed** Entries. Hash streamed bodies against
original expected hashes. Full source EOF, framing and held pin verification
precede the newc trailer. Any late refusal retains an incomplete private prefix.
Independent field/body inspection consumes the transformed Snapshot.

Actual source is the fixed public Codex0.160.0 distribution:150934664 B,
SHA-256 `7f0fe42ff22ecfa3a47bc4a34f5b22c4218b431a4ec0aba51c7d98299f07900c`.
Required original metadata/body dataset SHA-256
`aabc40fc7a25c24b4e9499b9483cd9253f11e6eaee91ce03ce1ac6964af59712`.
Actual54 entries are ten directories/44 files with UID/GID1001; no symlink or
hardlink exists in this distribution. Synthetic controls cover those kinds.
Exactly51 fractional timestamps require the explicit seconds-floor representation.

## Independently bound actual output

Before starting the worker, derive transformed rows and geometry from the prior
pinned public tar reference in
`target/harness-gateway-probes/tar-stream/973f6068f384474eac0b82663a7e4d76/1-reference/`.
Header/name/body/alignment arithmetic independently derives the exact401687156 B
extent, without using a Plan extent as the readback oracle. Regular bodies total
401678403 B. Transformed original-time dataset SHA-256
`4bffaea8fc4bf23755b4508a4b8f3287457d69a2562cccaa4a3c07cf53c247fa`;
represented whole-second dataset SHA-256
`c2a3054d5a8b65358a3380a5f289b6dd828f0209dd0278f3a5eb301fb4f06a53`.

Private output `converted.cpio` is401687156 B with full SHA-256
`a31f709b627d494a2415dd58d95c5a2a729fcf99ec829ae4dd46d2a0892c341e`.
Producer and independently reconstructed parent Snapshots agree on every newc
field, body hash, time choice, alignment and exact EOF. Parent full held-FD rehash
also agrees. The public OS reader lists all54 prefixed names and numeric metadata,
then streams the206-byte `opt/codex/codex-package.json` body. Its expected SHA is
`f1ce2ea0cc378677228cdf5555aa951902fb1c3ea966c0a85ccdaf1e1486ec3f`.
No host extraction or symlink lookup occurs.

Public version is bsdtar3.5.3/libarchive3.7.4/zlib1.2.12; four ordinary commands
(version, all names, all numeric metadata, one body) each have5s/16KiB limits.
They are consumed but CPU/memory unmetered. Worker uses the previously calibrated
monitored direct-process scope:30 CPU seconds/current footprint256MiB/45s deadline,
40s inner deadline/16KiB diagnostics. Actual CPU2.676956916 s, largest sampled
current footprint19628560 B,124 samples. Group signals, final sampling, complete
pipes and direct reaping confirm; peak/tree/hard guarantees remain unknown/false.
Private output is exclusively0600, reserved before bytes; no refund on refusal.

Work: `target/harness-gateway-probes/codex-prefix/722524de7d5b428db4188a1b14d5cde7/`.
Producer lifecycle is retained before dependent reads; public/private refusal is
recorded in the final receipt rather than stranding a completed child. Stronger
current judge requalifies this unchanged producer and full private output;
no second conversion worker is necessary. Image/launch remain false throughout.

## Verification and next work

**Seven new/62 affected tests pass, zero skips**. Default tar and selected APK
conversion remain covered. New controls require the metadata pin before output,
refuse malformed/missing prefix pins, preserve roots/IDs/time/bodies/literal links/
known hardlinks, reject expanded path bounds and verify second-pass original
metadata binding. Probe controls independently derive geometry and falsify source,
representation, readback, storage, public and typed lifecycle/resource claims.

Initial second-pass fixture changed regular-file ownership without its hardlink,
so Plan correctly refused inconsistent link metadata before the intended second
pass. Change directory ownership in that fixture to reach the intended check;
retained failure log records the cause, production policy unchanged. The native
conversion succeeds on its first run. Book/gates pass; all jobs consumed.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_codex_to_newc.py \
  target/harness-gateway-probes/tar-stream/<tar-work-id>/1-reference
```

Focused unittest modules: `test_harness_tar_to_newc`,
`test_probe_harness_codex_to_newc`, `test_harness_apk_to_newc`,
`test_probe_harness_apk_to_newc`, `test_harness_newc_stream`,
`test_harness_guest_placement`, `test_probe_harness_guest_layers`, through
`scripts/project_env.py`. Full run SHA-256
`ab0f3a82545191c1e23d9037aadec73dcaea381f6e3e50681f93f55078c07645`.
Evidence: `target/peer_harness_codex_prefix_expectations.json`,
`controls_first.log`, `native_first.json`, `native_first.stderr`,
`native_reverified.json`, `affected_controls_final.log`, `final_proof.json`,
with the same target prefix.

Next `.3.3.4.2` owns held private prepared inputs/base preservation. Publisher
asset ceiling256MiB remains distinct from prepared-file ceiling1GiB; the401MB
output was inspected/hashed through its private FD without widening publisher
admission. Trusted generated contents and complete composite/disk follow, then
actual physical-directory/mount checks at `.1.3.3` before any launch promotion.

## Required live-ledger rotation

Precheck showed LIVE_STATUS runway898 B below its measured p90 requirement1109 B.
The orchestrated check command returned its later diff-check status instead of
preserving that refusal; the first commit hook correctly refused LEDGER-RUNWAY.
Await the complete failed hook before any staged/brief mutation, then own and
apply the existing derived rotation; no doctrine or threshold is weakened.

Thirty-third rotation retires14 full predecessor-retrieved records and keeps55,
with43894 B/current11106 B headroom against the derived11090 B target. Exact
predecessor7dcd8bb90c1a91567e83b755cf5e0fcf4cfd3c52:LIVE_STATUS.md has53702 B,
600 lines/68 dated records, blob f9e9bdf72d22a4efcac45a28e3b4c60599174b0d,
SHA-2565c7f2dbbbcf5a262cbb2c2f21ea177347f8b169bb7e9e89b8e75b85269067e59.
Independent Git show/cat-file identity and every retired full record agree;
all retained full records remain equal. Rotation check passes; categories unchanged.
Evidence: target/peer_harness_codex_prefix_live_status_rotation.log and
live_status_rotation_reverified.json with same prefix, plus original refused
commit.log and corrected commit_final.log. Subsequent independent checks are
separate invocations with their own exit status rather than chained status masking.
