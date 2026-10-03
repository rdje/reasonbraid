---
answers:
  - Which tar header and metadata subset is accepted for guest preparation?
  - How are streamed entry bodies, paths, links and truncation bounded?
  - What independently verifies every actual pinned tar entry and body?
---
# Tar entries and bodies are bounded provisional data

- **Type:** `implementation + qualification`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.2.2`, REPAIR-0690.
- **Status:** strict measured tar subset qualified locally; newc/images due.

## Independent byte reader

`scripts/harness_tar_stream.py` parses the published512B header layout directly,
without tarfile/TarInfo. It validates unsigned header checksum, ASCII strings and
numeric octal fields, recognized older GNU/POSIX markers, reserved fields, and
exact allowed entry types. Shared repaired guest paths handle name/root/link
validation; no host lookup/extraction or package script execution occurs. The
[GNU published format contract](https://www.gnu.org/software/tar/manual/html_node/Standard.html)
provides the byte layout and archive framing; independent public writer fixtures
and actual per-entry reference comparisons verify interpretation.

Accept simple older GNU headers with unused extension fields zero, POSIX USTAR
including prefix names, regular files, directories, symlinks, and backward links
to already-admitted regular files with matching inode metadata. Preserve modes,
numeric uid/gid, sizes, timestamps and literal symlink targets. Hardlink target
names normalize relative to archive root. For link consistency require identical
mode/uid/gid/mtime; chained/forward/self/nonregular or inconsistent links refuse.
No file body is replicated or host link is created by this reader.

A bounded local PAX x header may supply exactly one mtime record. Length framing,
nonnegative decimal seconds through32-bit epoch range and at most9fraction digits
are validated; exact integer nanoseconds are preserved, avoiding float rounding.
Unknown PAX effects, globals, GNU longname/longlink/sparse, V7, special/device/
contiguous types, base-256 numerics, nonzero device numbers/unused reserved fields,
unsafe text and unknown semantics refuse. This deliberately supports the measured
publisher subset, not every public tar dialect or timestamp range.

Root dot is admitted only as a directory; file trailing slashes refuse. Duplicate
normalized entry names and non-directory ancestors refuse in both orders. A
later symlink/file cannot hide already-admitted descendants. Entry names stay
safe guest-relative; absolute/parent-relative symlink targets remain literal
payload after lexical guest-root validation, never transformed to host paths.
A newc emitter owns faithful link/inode/time representation next.

## Finite and provisional interface

A trusted caller owns source identity and its bounded-read/EOF contract. API
ceilings are512MiB archive bytes,256MiB per body,8192logical entries,
16384admitted header attempts and16KiB per local metadata body. Each source/body
read is at most64KiB; read-all is refused. Header/body/metadata admission and
padding extents are checked before corresponding parsing/streaming. Entry and
parent indexes are finite; only512B headers, bounded metadata and ordinary chunks
are materialized, never a whole regular file or expanded archive body.

At the header cap one512B lookahead can distinguish the tar end marker from an
extra nonzero header. Admitted header_count stays within its ceiling; separate
nonzero_header_blocks_observed includes that refusal witness. It never parses or
admits the extra header. All source bytes, including framing/padding/witness,
count toward the archive ceiling. At the exact byte ceiling, unproved EOF
refuses conservatively without reading beyond it; consumers reserve headroom.

next_entry requires the prior body's bounded consumption. read_body returns
finite chunks, including short reads. Body padding, two zero end blocks and all
trailing zero/aligned padding are checked; truncation, nonzero padding or trailing
archive content refuse. Orphan/repeated metadata refuses. Any IO/decode/metadata/
call-order failure permanently poisons the reader. Earlier entries/body bytes
stay provisional until validated archive EOF; a late framing/gzip failure must
retain incomplete evidence and prevent Ready publication. Cooperative deadline/
cancel surround source operations, known input bytes count before after-call
checks. This is not a hard realtime/source-blocking or process-tree bound;
outer explicit monitored guards remain mandatory for preparation.

## Per-entry actual native comparison

`scripts/probe_harness_tar_stream.py` runs two fixed readers per publisher:
independent byte parser and [Python's public streaming tarfile API](https://docs.python.org/3/library/tarfile.html).
The reference uses public metadata, exact PAX text through Decimal, and bounded
extractfile.read for regular payloads: this reads archive bodies, not host
extraction. Each worker verifies its retained publisher input through a held
pinned descriptor, rechecks it, and streams each file body into SHA256.

Private PreparedFiles reserves one4MiB dataset before exclusive creation. Each
entry appends canonical JSON fields for normalized name, kind, mode, uid, gid,
size, exact mtime_ns, literal/normalized target and body SHA. No regular body is
saved. Parent verification rehashes the completed dataset through a held private
input; separate bounded private reads compare the actual dataset bytes and count
lines, rather than accepting equal aggregate sums/digests alone.

Final native Darwin27.0/arm64 measurements:

| Input | Entries | File-body bytes | Dataset bytes | Bounded CPU observed | Max current footprint observed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Alpine3.24.2 minirootfs | 515 | 8,655,157 | 111,592 | 0.109329958s | 18,498,040B |
| Codex0.160.0 aarch64-musl | 54 | 401,678,403 | 12,625 | 0.752001916s | 18,137,592B |

Both per-entry datasets exactly match their independent references byte for byte,
including all fields and body hashes. Dataset SHA256 identities:
Alpine `73ef1dfb2473be8bb4f6ff7ba9171d094ddfc84c3b3781e99e9ba5184ab195c1`;
Codex `aabc40fc7a25c24b4e9499b9483cd9253f11e6eaee91ce03ce1ac6964af59712`.
Actual raw headers515/108, verified decoded counts8,949,760/401,776,640B; gzip
extent/CRC completes for each bounded/reference pass. The largest bounded worker
elapsed0.771816375s,36samples, max observed gap0.022059416s. Reference Codex
observes CPU0.777100875s/footprint19,579,360B, maximum footprint across four.

All four native children use explicitly selected monitored/direct-process guards:
CPU30s,current footprint256MiB,deadline45s,combined retained output16KiB;
inner byte parser35s/gzip40s. Each exits0, final CPU observed, direct child reaped,
group signals confirmed, stderr empty. Counts include startup/hashing; current
sampling is no lifetime peak/tree accounting/hard ceiling or general performance
promise. Parent bounded dataset validation is separate from child CPU accounting.
Installed Python/public OS libraries are necessary read-only inputs. No upstream
implementation/submodule inspected, no VM/provider/key/node or foreign repo write.

## Falsification and durable evidence

Fourteen new controls and retained guest-path/census/gzip/prepared/private/profile/
monitored/metric/owned controls pass84 tests, zero fail/skip. Public USTAR/GNU/PAX
fixtures independently verify metadata/body preservation, POSIX prefix names,
exact nanosecond time and guest links/hardlinks. Header checksum/primitive/numeric/
reserved/unknown effects, every relevant truncation boundary, body/end/trailing
padding, slash-root/unsafe names and links, duplicate/ancestor conflicts in both
orders, forward/chained/inconsistent links, independent file/header/metadata/
entry/archive ceilings, cancellation/IO/short reads, invalid/read-all/call-order
and permanent incomplete-state refusals are covered. Header-cap control traps
parsing of the lookahead and separately verifies admission versus observation.

One hand-written PAX fixture misstated its own byte length; an independent length
measurement establishes30B before correction. Failed logs stay retained. Strict
native-judge mutations reject boolean counts, unconfirmed consumed state, missing
private dataset verification and per-entry digest disagreement; summary flags
never substitute for measured receipts. A byte-header type admission refinement
adds no behavior change for already-measured bytes, and final controls re-derive
the native judge after it.

Evidence:
`target/peer_harness_tar_stream_affected_controls_final.log`;
`target/peer_harness_tar_stream_native_final.json`, stderr0;
private producer
`target/harness-gateway-probes/tar-stream/973f6068f384474eac0b82663a7e4d76/receipt.json`
and its four retained entries.jsonl datasets. Separate held private-store reads
re-derive producer/report equality, strict judge and exact per-entry dataset bytes.
Earlier native/control attempts remain retained. This is the measured local
reader subset only: newc, prepared images, guest regression, production provider/
spend/adapter/actions/budget/live and other hosts remain explicitly owned due.
