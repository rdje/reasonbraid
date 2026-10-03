---
answers:
  - What archive semantics do the three actual Alpine APK inputs require?
  - Which package checksums have been verified before strict conversion?
  - Does an APK format census qualify signatures or an assembled guest image?
---
# APK sections and checksums are format requirements

- **Type:** `finding + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.1`, DOC-0273.
- **Status:** actual pinned public-format census complete; strict codec due.

## Published contract and authority

The [published APK v2 manual](https://raw.githubusercontent.com/alpinelinux/apk-tools/master/doc/apk-v2.5.scd)
defines three concatenated gzip sections making one tar archive: signature,
control and data. It defines local PAX file checksums and a `.PKGINFO` datahash.
The [package metadata manual](https://raw.githubusercontent.com/alpinelinux/apk-tools/master/doc/apk-package.5.scd)
defines package identity and script metadata. Read the public format, not package
or upstream implementation. Treat all scripts and signatures as inert data.

Use the three private ISO-derived package outputs qualified by REPAIR-0693,
with its exact byte sizes/SHA-256 pins. The enclosing publisher ISO was acquired
through HTTPS with its recorded SHA-256. This evidence does not establish RSA
signature verification, secure boot or independent publisher authentication.
Per-file SHA-1 checks below are local consistency checks, not authentication.

The existing strict tar subset accepts local `mtime` only. These actual packages
require additional semantics; broaden it only in the owned codec child after
bounded source framing, section boundaries and representation are explicit.
No generic metadata tolerance or implicit checksum omission is adopted.

## Actual measured inputs

`scripts/probe_harness_apk_contract.py` takes one repository-relative private ISO
output directory. Each of three monitored trusted Python workers holds the pinned
package descriptor. A raw-header/public-header pass and a separate public streaming
tarfile pass each decode to complete gzip/tar EOF and verify full compressed
size/hash/stamps. Ordinary bodies are read in at most 64 KiB chunks and hashed;
only bounded `.PKGINFO`/PAX bodies enter memory. Neither pass extracts onto the
host or invokes package hooks. Python's public header reader is the raw census
oracle; this probe is not an independent strict tar implementation.

The two private per-entry metadata/body-SHA-256 JSONL files per package match
byte for byte, then their independent hashes match the producer receipts. Reserve
two 2 MiB files before writes. Expanded input is capped 16 MiB, three gzip members,
8192 headers, 16 KiB metadata and 32 PAX keys. Failure leaves provisional evidence.

| Package | Logical entries / raw headers | File / symlink / directory | All entry bodies (B) | Decoded tar (B) | Data entries | Data file SHA-1 matches |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| e2fsprogs |14 /28|6 /6 /2|484,461|516,608|12|4 /4|
| e2fsprogs-libs |10 /20|5 /3 /2|600,416|619,008|8|3 /3|
| libcom_err |6 /12|3 /1 /2|68,459|86,528|4|1 /1|

All body counts include the signature and control entry. Decoded tar counts
include header/metadata/padding/tail bytes. They are different quantities.
All 68 raw headers use POSIX `ustar` marker/version `7573746172003030`; every
logical entry has a local PAX header. No binary numeric header or hardlink is
observed. Maximum PAX body 90 B; keywords exactly `APK-TOOLS.checksum.SHA1`,
`atime`, `ctime`. Every measured `atime` and `ctime` value is zero. Strict
conversion must explicitly qualify the chosen treatment of those fields.

Each package has one inert signature named
`.SIGN.RSA.alpine-devel@lists.alpinelinux.org-616ae350.rsa.pub`, one `.PKGINFO`
and one data section. No hook entry is observed. Selected identities are the
expected package name, `1.47.4-r0` and `aarch64`. Uncompressed section lengths
are 2048 B signature, 2560 B control, then 512000/614400/81920 B data respectively.
Header/body extents are contained in their measured uncompressed section.
Compressed member offsets/digests are not yet qualified by this census.

| Package | Matching per-entry dataset SHA-256 |
| --- | --- |
| e2fsprogs |6f3e8c5111b938f21ff0191225904307b191b5d10a04cd45c25341f5dbf4649f|
| e2fsprogs-libs |130f7597f16db0a390e7105ffd99fd2e682895f5a46b1908dc7e8cb8c5310651|
| libcom_err |f476aae0787dde49f2b99eed184c7b8658603ad6cbbce20c6b4cb2c06141e968|

`.PKGINFO` declares three 64-hex datahash values. Their syntax is checked, but
their binding to the exact compressed data member is still unverified. Own that
framing/hash qualification before selected-payload conversion. Do not equate
the eight matching body SHA-1 fields with datahash or RSA verification.

## Verification and limits

Each native worker selects CPU 10 s/current-footprint 128 MiB/deadline 30 s, 16 KiB
combined diagnostic output and an inner 25 s decode deadline. Observed CPU is
0.069794083/0.066371625/0.064779666s, maximum sampled current footprint
20,021,776/19,939,856/19,251,704B, five samples per child. All three exit 0,
final CPU observed, owned groups confirmed, leaders reaped and stderr empty.
These are direct-process sampled values, not peak/tree totals or hard caps;
parent private-file comparison is outside child CPU accounting.

Re-derive from protected producer receipts, all three private dataset pairs and
their hashes in `target/peer_harness_apk_contract_native_reverified.json`.
Final native report is `target/peer_harness_apk_contract_native_final.json`;
private evidence is under
`target/harness-gateway-probes/apk-contract/f52213f55cf94f338874f82282c256c4/`.
An earlier successful census remains retained separately; the final run adds
bounded observed PAX time values. Typed section/storage/cap judge checks added
after the run requalify its unchanged producer evidence.

Six new controls exercise independent synthetic raw/public rows, bad file
checksum, CRC/truncation/fourth member/expansion refusal, bounded duplicate/
malformed PAX, selected metadata bounds and forged typed receipt/counters.
Fourteen public-contract controls plus thirteen gzip controls pass 27 total,
zero skips. Logs: `target/peer_harness_apk_contract_affected_controls_final.log`
and `target/peer_harness_apk_contract_gzip_controls_final.log`. Book builds.

This is a format census only. Strict parser, signature, image and launch flags
remain false; zero VM children/provider calls. The next leaf owns measured
framing/datahash and selected payload conversion. Complete image assembly,
private guest regression and credential/budget/adapter qualification follow.


## Follow-up: exact member binding qualified

REPAIR-0694 qualifies bounded compressed-member ranges/hashes and verifies all
three declared datahash values against the complete compressed data member using
public gzip decoding and separate fresh held-source slices. This supersedes the
census's datahash-binding limitation; RSA signatures and strict selected-payload
conversion remain unqualified. Details:
`docs/decisions/2026-10-04_apk-datahash-binds-the-complete-compressed-member.md`.


## Follow-up: link checksum coverage

REPAIR-0695 finds that the strict codec's first actual run refuses symlink checksum
fields, which this census had not quantified by nonregular kind. A separate held
public pass verifies ten literal-target fields and the repaired strict subset
verifies all18 body-or-link checksums while its selected rows match the original
public data. Regular-file coverage above remains accurate. Details:
`docs/decisions/2026-10-04_apk-selected-data-verifies-body-and-link-checksums.md`.
