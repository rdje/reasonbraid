---
answers:
  - Which fixed source metadata and overlays may the protected guest plan compose?
  - Does a successful placement plan authorize an artifact or a guest launch?
---
# Guest placement binds metadata before output

- **Type:** `implementation + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.2`, REPAIR-0698.
- **Status:** fixed conditional metadata policy qualified; complete artifacts,
  physical guest transitions and launch remain owned and unqualified.

## Generated-set follow-up (REPAIR-0701)

The original eight-entry metadata result below is historical. Dependency review
found the required `probe/http-bridge.sh` omitted; no composite image was built.
Current policy adds that fixed0700/root/time0/1–65536B file, making nine entries.
The [program record](2026-10-04_generated-guest-content-includes-its-http-bridge.md)
binds its content and records9new/40 controls/current metadata qualification.
Source pins/45 overlays stay unchanged; physical/image/launch remain false.

## Bound source metadata

`scripts/harness_guest_placement.py` accepts only the fixed protected profile and
six ordered typed layer datasets. Validate bounded paths, integer fields, body
SHA-256, topology and known hardlink groups before canonical serialization.
Maximum8192 entries,4096-byte rows and2 MiB per dataset; bound each serialized row
and total rather than constructing a complete unchecked buffer. Canonical hashes
include every Entry field and regular body digest. Nonregular tar bodies retain
the empty digest; symlink targets remain literal Entry fields. The base common-row
hash differs from its original raw-field dataset hash; both have separate scopes.

| Layer | Entries | Canonical common-row SHA-256 |
| --- | ---: | --- |
| Base |307|`8a8ba94bc0b934f36afb58e1755edfc86ef34370372c8fb06d34d732b3d87dd6`|
| Minirootfs |515|`73ef1dfb2473be8bb4f6ff7ba9171d094ddfc84c3b3781e99e9ba5184ab195c1`|
| e2fsprogs |12|`5600eb35c70427eb0852f2ec70ca52a5923ad1ec32b684aef0a18fbc22d8cd98`|
| e2fsprogs-libs |8|`cf6fc5da7d2f62d2ca1229d33322b87c9169ea54a6370f74607342341e25c95a`|
| libcom_err |4|`66d308719ba62a2427e034d2d9e5bd27026140cb124a162733881341264cf612`|
| Codex |54|`aabc40fc7a25c24b4e9499b9483cd9253f11e6eaee91ce03ce1ac6964af59712`|

These are metadata pins, not substitutes for held full-source pins or streamed
body verification. The diagnostic reloads protected producer receipts/dataset
hashes from the same three private work directories as the
[measured census](2026-10-04_guest-layers-have-three-directory-type-transitions.md).
No host archive extraction, link resolution, child, VM or provider call occurs;
parent CPU/memory is unmeasured.

## Exact conditional overlay and generated namespace

The allowlist is the exact45 measured ordered source overlaps in the census:
28 directory repeats,13 regular-file repeats, one symlink repeat and three
symlink-to-directory transitions. Later source metadata wins only for that fixed
set. Refuse unexpected overlays, unreplaced non-directory ancestors or generated
namespace collisions. Preserve passwd/group/fstab source precedence and all
bound ownership, modes and body hashes.

The actual minirootfs already supplies `opt`: directory0755, UID/GID0,
mtime1789666341000000000 ns, no body/target. Bind that exact row and permit the
explicit generated directory metadata replacement (0755/root/time0).
`opt/codex` and `probe` must be absent in the measured source ledger. Generated
entries, exactly ordered, root-owned, time0 and without link targets:

| Entry | Kind | Mode | Body-size rule |
| --- | --- | --- | --- |
| opt | directory |0755|0|
| opt/codex | directory |0700|0|
| probe | directory |0700|0|
| probe/input.txt | file |0400|1–65536|
| probe/private-relative | file |0400|1–1024|
| probe/run.sh | file |0700|1–65536|
| probe/additional-controls.sh | file |0700|1–65536|
| init | file |0700|1–65536|

Composition order is unchanged raw base, root, three APK payloads, generated
parents, prefixed Codex, then generated controls. Base has no emitted Plan:
preserve its qualified decoded bytes, including original archive identity and
trailer fields. Codex preserves source UID/GID1001 and nanosecond Entry metadata;
its plan explicitly floors51 fractional timestamps and rebases its names under
`opt/codex`. Parents precede those entries. Literal symlinks and known hardlink
rebasing remain covered separately by synthetic controls.

Only the absent lexical link `etc/mtab`→`../proc/mounts` is admitted as the fixed
virtual mount exception. Actual mount availability and `bin`/`sbin`/`lib` physical
directory replacement remain false until the owned actual guest regression
`PEER-COLLAB.4.3.2.2.2.1.3.3`. Metadata selection does not establish kernel behavior.
Generated content, full sources, artifacts, image and launch qualification remain
false. The builder must separately bind trusted content and complete source bytes.

## Native metadata qualification and refusals

`scripts/probe_harness_guest_placement.py` loads actual retained source rows but
uses **one-byte generated regular-file size fixtures, without any content**.
This checks namespace/metadata geometry only. Its complete receipt has900 source
entries/855 paths/45 source overlaps, eight generated entries and these plan
extents (each includes its own trailer): root8727472, APK484628/600372/67972,
parents476, prefixed Codex401687156, fixture controls788 B. These are plans,
not created archives. Zero prepared outputs, VM children and provider calls.

First synthetic run failed two positive cases because positional Entry fixture
arguments swapped size and mtime; fixed using named fields, production contract
unchanged. First native run correctly refused an overly broad absent-parent rule.
Root cause: the census contained the actual root `opt` directory; the draft
mistakenly required both Codex parents absent. Bind its exact measured row and
retain `opt/codex` absence, with an explicit negative control. Initial retained
refusals are not promoted. During implementation, also fix prevalidation-before-
serialization and catch deeply nested row JSON as a typed refusal; both falsified.

Final **14 new/46 affected tests pass, zero skips**. Controls mutate metadata/
body pins, profile/order/shapes, unknown overlays, ancestor kinds, namespace/
parent state, virtual links, generated order/ownership/types/size, pre-serialization
bounds and nested JSON; frozen Entries remain independent of caller mutation.
Synthetic controls patch pins only for synthetic fixtures; production pins remain
fixed. Native placement exits0/stderr empty; the original complete census remains
byte-for-byte JSON-value equal after the helper refactor. Book/gates pass.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_placement.py \
  target/harness-gateway-probes/initramfs-contract/<base-work-id> \
  target/harness-gateway-probes/tar-stream/<tar-work-id> \
  target/harness-gateway-probes/apk-stream/<apk-work-id>
```

Focused suite: unittest modules `test_harness_guest_placement`,
`test_probe_harness_guest_layers`, `test_harness_newc_stream`,
`test_harness_guest_paths`, `test_probe_harness_initramfs_contract`, driven through
`scripts/project_env.py` with output retained. Full log SHA-256
`01bfe39b5dcbfeaaf9b2ed48fd1d1d9d20300b81836e5450cff050164fe62b69`.
Evidence: `target/peer_harness_guest_placement_controls_first.log`,
`native_first.stderr`, `native_final.json`, `native_final.stderr`,
`affected_controls_final.log`, `inventory_reverified.json`, and `reverified.json`,
with the same target prefix. No jobs remain; complete artifacts/disk is next.
