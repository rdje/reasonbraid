---
answers:
  - What actual overlapping paths does the fixed guest layer sequence contain?
  - Why do three base symlinks require an explicit directory overlay policy?
---
# Guest layers have three directory type transitions

- **Type:** `finding + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.1`, DOC-0276.
- **Status:** actual private metadata census complete; conditional placement policy
  and physical guest regression remain owned, no image/launch promotion.

## Qualified inputs and ordered measurement

Own `scripts/probe_harness_guest_layers.py` and controls before creation. Read six
already qualified held private metadata/body-digest datasets,263,495 B total.
Recheck protected producer qualification and exact dataset SHA-256 before parsing;
base rows independently re-derive published fields/geometry/trailer summary.
Tar/APK rows have exact typed Entry fields/digests and bounded ASCII paths;
finite newc plans revalidate topology/hardlinks/metadata. Limits:2 MiB per dataset,
4096-byte tar row,8192 entries per tar plan; fixed six-layer order. These are
metadata-only parent operations with unmeasured parent CPU/memory, zero child
or provider starts, no archive body extraction or host symlink lookup.

Order: publisher base, minirootfs, e2fsprogs, e2fsprogs-libs, libcom_err, then
Codex under `opt/codex`. The exact protected inputs are:

- Base current qualification/rows:
  `target/harness-gateway-probes/initramfs-contract/4ea1f34306714bf48e1606755232d40b/`;
  [DOC-0275](2026-10-04_base-initramfs-is-a-bounded-measured-newc-source.md).
- Independent public tar reference rows0/1:
  `target/harness-gateway-probes/tar-stream/973f6068f384474eac0b82663a7e4d76/`;
  [REPAIR-0690](2026-10-03_tar-entries-and-bodies-are-bounded-provisional-data.md).
- Three selected APK rows0/1/2:
  `target/harness-gateway-probes/apk-stream/a51947241df640549ab57790cb5fe183/`;
  [REPAIR-0695](2026-10-04_apk-selected-data-verifies-body-and-link-checksums.md).

The inventory retains source work/dataset digests in its receipt. New file/link
body semantics stay distinct: comparisons concern regular file-body hashes or
literal symlink targets, never comparing an empty tar symlink body with newc's
literal-target body as if it were a content change.

| Layer | Entries | Directory/file/symlink | UID | GID | Fractional times |
| --- | ---: | --- | --- | --- | ---: |
| Base |307|86/206/15|0|0|0|
| Minirootfs |515|97/83/335|0|0,42|0|
| e2fsprogs |12|2/4/6|0|0|0|
| e2fsprogs-libs |8|2/3/3|0|0|0|
| libcom_err |4|2/1/1|0|0|0|
| Prefixed Codex |54|10/44/0|1001|1001|51|

Total900 entries,855 unique normalized paths before generated controls/parents.
There are45 ordered overlaps:28 directory→directory,13 file→file, one
symlink→symlink and **three symlink→directory**. No entry in this ordered lexical
ledger encounters an unreplaced nondirectory ancestor. This is a metadata
inventory, not a simulation or proof of the kernel's extraction behavior.

Ten overlapping regular files have identical bodies; `etc/passwd`, `etc/group`
and `etc/fstab` have different qualified source bodies. All13 have different
metadata. The one repeated link `usr/lib/libz.so.1` keeps its literal target,
with changed metadata. None of these observations authorize arbitrary future
path replacements; the next policy must bind their exact measured set.

## Owned finding: merged base versus minirootfs directories

Root cause is verified from qualified source rows: base `bin`→`usr/bin`,
`sbin`→`usr/sbin` and `lib`→`usr/lib` are symlinks. The minirootfs supplies
actual directories at those exact paths. Plain last-row selection conceals this
kind change. Reproduce with the inventory command below and inspect its three
`symlink->directory` overlaps. Impact: treating them as ordinary directory
metadata writes would leave composition dependent on unqualified replacement
and alias behavior. No host paths were followed; no defective image was built.

Own the explicit conditional overlay/allowlist in `.3.3.3.2`, followed by actual
guest kind/target checks at `PEER-COLLAB.4.3.2.2.2.1.3.3` before production
image/launch promotion. The published archive grammar alone does not supply that
physical-filesystem proof. Original no-NIC guest evidence is scoped boot/channel/
inference evidence, not a measurement of these three physical node kinds.
The next policy also owns changed passwd/group/fstab and exact metadata precedence.

Final literal-link count356. Only `etc/mtab` has a lexical target absent from the
archive inventory: `../proc/mounts`. This is the planned virtual proc mount,
not an archive file to fabricate. Bind that exception to the fixed guest proc
mount and verify it during the same actual regression. Other targets are present
in the lexical ledger; this does not claim recursive resolution of every chain.

## Codex prefix and generated namespace

All54 Codex entries are ten directories/44 regular files; no source hardlinks or
symlinks. Prefixing changes the existing finite plan's encoded extent from
401,686,620 to401,687,156 B (+536 B) without changing body digests, UID/GID1001
or source nanosecond metadata. Metadata plans require explicit seconds-floor
representation for51 timestamps. These are plan results, not encoded output.
The fixed `opt`/`opt/codex` generated parent entries are not included in that
extent; next policy binds them and checks namespace/mode precedence. Synthetic
controls separately test root-dot handling, rebased hardlink targets and preserved
literal guest-absolute links without claiming those kinds exist in actual Codex.

The existing `init` is the base regular file30369 B. No `probe` namespace exists
in the qualified layers; generated init/control content and parent entries are
reserved future scope, not reported as built by this inventory.

## Verification and continuity

Six new controls and retained newc/guest-path/base-census controls pass **32 tests,
zero skips**. They falsify dataset pin/types/digests/duplicate/nondirectory
ancestors, distinguish transition versus file/link comparisons, validate fixed
order and prefix ownership/time/link effects, and keep generated namespace/image
flags false. Initial exploratory snippet requested an incorrect APK receipt key
`selection`; the tracked probe uses the actual qualified `stream` schema.
No source was modified or failed artifact promoted. Final invocation exits0,
stderr empty; initial/final core inventory counts/overlaps agree. Book/gates pass.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_layers.py \
  target/harness-gateway-probes/initramfs-contract/<base-work-id> \
  target/harness-gateway-probes/tar-stream/<tar-work-id> \
  target/harness-gateway-probes/apk-stream/<apk-work-id>
```

Evidence: `target/peer_harness_guest_layers_inventory_first.json`,
`inventory_final.json`, `inventory_final.stderr` and `affected_controls_final.log`
with the same prefix. No background jobs remain. This closes the measured census,
while placement policy, physical regression, composite artifacts and production
remain owned and unqualified.
