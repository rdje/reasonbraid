---
answers:
  - What tar dialects and metadata do the actual pinned guest distributions use?
  - Why must absolute symlinks be assessed against the guest root?
  - Which tar parser semantics are measured versus still unqualified?
---
# Tar links belong to the guest root

- **Type:** `finding + experiment`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.1`, DOC-0272.
- **Status:** actual format census qualified locally; strict tar parser due.

Later boundary correction: the original relative-name helper aliases slash-only
absolute entries to the relative root. REPAIR-0689 fixes the order and replaces
it with shared pure guest rules; actual pinned census facts remain identical.
See [the repair record](2026-10-03_absolute-entries-refuse-before-root-normalization.md).

## Scope and public contracts

The old diagnostic builders read whole package bodies. Gzip and private streaming
output primitives are now bounded, but neither chooses tar metadata/path/link
semantics. Own a measured census before implementing those semantics. No package
script is executed, implementation/submodule inspected, archive extracted onto
the host, or VM/provider/key/node started by this census. Installed Python/public
OS libraries are necessary read-only external inputs, not amended repositories.

`scripts/probe_harness_tar_contract.py` takes only the two retained fixed publisher
inputs. A held descriptor verifies size/SHA and is rechecked before/after each
pass. One raw-header pass counts on-disk type and magic/version bytes, validates
headers through public TarInfo.frombuf, and skips bodies in bounded chunks. A
second public streaming TarFile pass measures logical names/types/link targets
and PAX keywords. The [GNU published format manual](https://www.gnu.org/software/tar/manual/html_node/Standard.html)
provides512B records, type/magic/version positions, checksum semantics and older
GNU versus POSIX markers. The [Python public tarfile contract](https://docs.python.org/3/library/tarfile.html)
provides frombuf, streaming r| mode and stream=True metadata-cache selection;
no implementation source is read. Failed direct fetches of the standards/manual
are retained in session tool evidence; primary search excerpts/public Python
contracts plus actual format controls supply the necessary format observations.

Each census admits at most8192 raw/logical entries,512MiB decoded input,16KiB
per extension body,32 distinct PAX keywords of at most128B and1024B names/links.
Raw headers and extension bodies alone are materialized; ordinary payloads are
skipped in64KiB chunks. Per-reader gzip caps/CRC/extent remain active. Names are
normalized lexically for census: remove leading ./ and trailing directory /,
reject absolute entry paths, parent components, Git markers, backslashes/control/
non-ASCII names and excessive depth. Duplicate normalized paths, unsupported
special/sparse types and forward/nonregular hardlinks refuse. PAX body framing
is length-checked before keyword census; keyword values are not interpreted by
the raw pass. These are census limits, not a production semantic certification.

## Native findings

Final pinned native Darwin27.0/arm64 results:

| Input | Raw / logical entries | Format marker | Logical kinds | Extensions |
| --- | ---: | --- | --- | --- |
| Alpine3.24.2 minirootfs | 515 / 515 | older GNU, ustar plus two spaces/NUL | 83 regular,335 symlink,97 directory | none |
| Codex0.160.0 aarch64-musl | 108 / 54 | POSIX ustar/NUL/00 | 44 regular,10 directory | 54 local PAX x headers,mtime only,max28B |

Raw magic/version hex values are respectively7573746172202000 and7573746172003030.
No base-256 numeric header is observed in either input. Max name bytes84/62;
max link bytes54/0. No hardlinks, duplicate normalized paths, unsupported special/
sparse objects or entries beneath symlinks are observed. Both raw and logical
passes agree on decoded count/SHA, independently matching REPAIR-0688's public
stdlib gzip reference receipts. Both reach verified gzip extent/CRC completion.

Alpine's raw/file-body counts are8,949,760/8,655,157B; Codex's are
401,776,640/401,678,403B. This verifies the difference between raw tar headers/
padding and payload bodies rather than treating two different quantities as a
measurement discrepancy. Max file bodies4,533,144/248,966,648B; trailing zeros
8,704/5,120B include the two end blocks. Both streams are512B-aligned with no
nonzero content after the end marker. No whole file body is saved/materialized.

## Finding: preserve guest-root links, never resolve host paths

Alpine has335 symlinks:306 have absolute targets,26 contain a parent component;
these categories can overlap and are not a partition. Every target is lexically
within the guest root under the measured assessment. BusyBox applet examples
include usr/bin/yes → /bin/busybox. A universal absolute-target rejection would
remove working guest utilities. A parent component is not alone an escape: a
relative target starts at its containing guest directory.

Own the next parser's rule now: entry names remain safe guest-relative paths;
validated absolute and relative symlink targets remain literal archive payload,
resolved only by the isolated guest. Assessment starts absolute links at guest
root and relative ones at their containing guest directory; parent traversal
above that root, Git-target components, invalid alphabet/length/depth refuse.
No host filesystem lookup, extraction or symlink following is performed. An
absolute target such as /bin/busybox must never be transformed into a host path.
This is a routine parser decision within the no-host-share design, with an
explicit durable finding because copying host-extraction rules would break it.
Forward/unknown hardlink resolution, duplicate overwrites, sparse/special types,
unknown PAX effects and symlink-ancestor entries keep strict refusal ownership.
The strict parser will accept the measured older GNU/POSIX subset and bounded
mtime metadata, and refuse unsupported semantics rather than silently discarding
security-relevant metadata. Newc emission preserves link semantics in its own leaf.

## Verification, durability and limits

Two finite native children each perform the raw/logical passes under explicitly
selected monitored/direct-process guards: CPU30s,footprint256MiB,deadline45s,
combined retained output16KiB. Inner gzip deadline35s/expanded512MiB. Both exit0,
final CPU observed, group signals confirmed, direct children reaped, stderr0.
Alpine observes CPU0.096337666s/footprint18,366,968B/elapsed0.100517209s;
Codex1.407200166s/19,087,888B/1.413838583s,66 samples and max gap0.022066167s.
These include startup/hash/two passes. Current samples are neither lifetime peak,
whole-tree accounting, a hard bound nor a performance promise.

Eight new controls and retained gzip/monitored/metric/owned-child controls pass:
41 tests, zero fail/skip. Independently generated public USTAR/PAX/GNU fixtures
exercise raw versus logical extension counts, link categories and file-body sums.
Checksum/truncation/end-marker/padding, unsupported types, bounded PAX length/
metadata/entry count, safe names/guest-root target checks, duplicate and forward/
nonregular hardlink refusal, symlink-ancestor census, and typed judge mutations
are covered. Judge qualification summaries never substitute for direct facts;
strict_parser_qualified and launch_qualified remain false even on successful census.

Retained SSD evidence:
`target/peer_harness_tar_contract_affected_controls_final.log`;
`target/peer_harness_tar_contract_native_qualified.json`, stderr0;
private producer
`target/harness-gateway-probes/tar-contract/4069dd04707c4e0cb5f4e43ad4bdbb9b/receipt.json`.
A separate held private-store read re-derives producer/report equality and the
strict judge; decoded count/SHA then match prior independently measured reference
receipts. First receipts and prior controls stay retained. No Linux/other-host,
strict parser, newc, prepared-image/guest or production qualification is claimed.
