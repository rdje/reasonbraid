---
answers:
  - How does the strict APK codec select guest data without executing package metadata?
  - What do the actual APK symlink checksum fields cover?
  - Which measured APK metadata can be represented by the guest archive plan?
---
# APK selected data verifies body and link checksums

- **Type:** `implementation + finding + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.2`, REPAIR-0695.
- **Status:** strict measured selected-data stream qualified; actual newc conversion
  completed by [REPAIR-0696](2026-10-04_selected-apk-conversion-settles-both-source-passes.md), images/launch due.

## Explicit measured policy

The public census and exact compressed-member proof qualify three fixed pinned
Alpine APK inputs, not a generic package extractor. Implement the measured subset
in `scripts/harness_apk_stream.py`; preserve the original mtime-only tar policy.
Shared strict tar seams admit a narrowed header/metadata policy, observe body
chunks, settle checksums before the next entry and expose an entry's starting
header span. Default behavior still refuses APK metadata; no tarfile dependency
enters the strict byte-format parser. Move already-qualified bounded PAX and
PKGINFO parsing helpers from the diagnostic into the codec, with census re-exports
preserving its public API and controls.

Every entry requires a local PAX header and POSIX ustar dialect. Admit only zero
`atime`/`ctime` plus the measured lowercase40-hex SHA-1 field. Preserve tar mtime,
mode, numeric UID/GID and literal guest link target. The explicit time policy is
`measured-zero-not-represented`: newc has no atime/ctime fields, and nonzero values
refuse. Unknown PAX effects, global metadata, binary numerics, special files,
hardlinks, invalid guest paths/topology, oversized headers/bodies and unconsumed
partial bodies refuse. Do not resolve any link on the host.

The container requires exactly the measured inert RSA signature followed by one
bounded `.PKGINFO`, then guest data. Signature/control are fully consumed but
never returned as selected entries or executed. Wrong name/order, hooks, repeated
control, wrong package/version/architecture or absent/mismatched datahash refuse.
Allowed package names are the three qualified filesystem packages, version
`1.47.4-r0`, architecture `aarch64`; source identity still belongs to the trusted
held-pinned caller, not the codec alone.

All entry spans include their local metadata, header, declared body and padding.
After complete tar/gzip EOF, they must fit their exact uncompressed signature/
control/data sections; first two sections contain exactly their one entry and no
unaccounted bytes. The data section includes validated aligned zero tar tail.
The declared datahash must equal the complete third compressed member SHA-256
qualified by REPAIR-0694. Selected entries/bodies remain provisional until all of
these checks settle. Limits: three gzip members,16 MiB archive expansion,256
entries/512 headers,16 KiB metadata and2 MiB per body; IO chunks at most64 KiB.

## Finding: symlink checksums cover literal targets

The first actual run refuses all three packages on a checksum attached to a
nonregular entry. DOC-0273 had explicitly verified eight regular-file fields;
its coverage did not quantify checksum semantics for symlinks. Own the gap in
this leaf before repair. All three failed workers are consumed and their partial
evidence remains retained; no completed stream or guest image was promoted.

A separate held-pinned public streaming tar pass measures ten symlinks:
six in e2fsprogs, three in e2fsprogs-libs, one in libcom_err. Every checksum
equals SHA-1 of the literal ASCII link target, while each tar body size is zero.
Examples: `sbin/fsck.ext2` → `e2fsck`, `sbin/mkfs.ext2` → `mke2fs`, and
`usr/lib/libcom_err.so.2` → `libcom_err.so.2.1`. Hash the literal target;
never follow the referent or hash the empty tar body. This is a measurement of
the fixed pinned packages, not inferred signature authentication.

Repair the strict policy to require and verify a checksum on both regular files
and symlinks. Regular checksum streams body bytes; symlink checksum streams the
already bounded literal target. Directory or other unmeasured checksum kinds
refuse. Report separate regular-body and symlink-target counters. Settle each
once before admitting another entry. Synthetic controls falsify referent-body
and empty-body interpretations while preserving guest-absolute valid targets.

Evidence: `target/peer_harness_apk_stream_checksum_kinds_before.json`, refused
`native_first.json` and private
`target/harness-gateway-probes/apk-stream/d642de1122a940b399e5819f5868af10/`.
The canonical public census remains accurate about regular-file coverage; this
record closes the additional symlink coverage gap rather than rewriting history.

## Actual selected-data qualification

Three monitored strict workers consume the same held pinned packages. Their
private selected metadata/body-SHA-256 JSONL files match byte for byte with
the selected data rows from the prior independent raw/public census pair.
Rehash both protected producer output and datasets independently; complete
source pin size/hash/stamps verify after EOF before private completion.

| Package | Selected entries | Regular bodies (B) | Body checksums | Link checksums | Dataset bytes / SHA-256 |
| --- | ---: | ---: | ---: | ---: | --- |
| e2fsprogs |12|482946|4|6|2454 /5600eb35c70427eb0852f2ec70ca52a5923ad1ec32b684aef0a18fbc22d8cd98|
| e2fsprogs-libs |8|599168|3|3|1695 /cf6fc5da7d2f62d2ca1229d33322b87c9169ea54a6370f74607342341e25c95a|
| libcom_err |4|67320|1|1|836 /66d308719ba62a2427e034d2d9e5bd27026140cb124a162733881341264cf612|

Signature/PKGINFO bodies are excluded from these sums, unlike DOC-0273's all-entry
body quantity. All24 selected entries and18 checksum fields verify. One2 MiB
private dataset reservation per worker; this is metadata/digests, not payload RAM.

Native CPU observations:0.089403625/0.08870625/0.087451875 s; maximum sampled
current footprint18,711,056/18,711,056/18,579,984 B, seven samples each. Each
selects CPU10 s/current footprint128 MiB/deadline30 s,16 KiB diagnostics and
inner25 s checks. All three exit0/reaped/confirmed groups/final CPU observed,
stderr empty. These are sampled direct-process values, not peak/tree/hard caps;
parent reference comparison has separate scope. All jobs are consumed.

Eleven new codec and three new probe controls plus retained gzip/public contract/
framing/tar/newc/conversion controls pass **87 tests, zero skips**. Controls cover
metadata, identities/hooks, missing/wrong checksums, target versus referent hashes,
CRC/truncation/fourth member, shifted section boundary with still-valid tar and
datahash, paths/kinds, admission/cancel and typed forged counter/storage/cleanup
receipts. After stronger receipt checks, requalify unchanged native producer;
no unnecessary third actual run. Book and doctrine gates pass.

Final evidence: `target/peer_harness_apk_stream_native_after_links.json`,
`native_final.json`, `native_reverified.json`, `affected_controls_final.log`
(same target prefix); private
`target/harness-gateway-probes/apk-stream/a51947241df640549ab57790cb5fe183/`.
Primitive source-identity/signature/image/launch flags remain false; the trusted
probe separately proves the source pin. No hooks, host extraction, VM or provider.
Follow-up: [REPAIR-0696](2026-10-04_selected-apk-conversion-settles-both-source-passes.md)
completes the actual two-pass selected payload/private newc readback. Complete
protected image/disk assembly and guest regression remain due.
