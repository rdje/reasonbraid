---
answers:
  - How are public gzip package streams bounded before guest image assembly?
  - When do provisional gzip chunks become a verified complete stream?
  - What did the actual pinned gzip and independent reference controls measure?
---
# Gzip chunks remain provisional until framing validates

- **Type:** `implementation + qualification`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.2.1`, REPAIR-0688.
- **Status:** bounded gzip reader locally qualified; tar/newc and assembly due.

## Contract and scope

Earlier diagnostic builders materialize compressed/expanded package bodies.
The protected preparation replacement first needs a bounded framing reader;
private output reservations alone cannot bound metadata or decompression.
`scripts/harness_gzip_stream.py` exposes serial read(size), size0–65,536, with
no read-all or flush-all path. The trusted caller supplies a source honoring
bounded reads and an exact independently verified compressed extent. Held
publisher descriptors/metadata checks establish that extent in the native probe.
The reader never peeks beyond it: a wrong smaller extent is not proof of the
whole underlying file, and an arbitrary malicious source can violate its own
read contract before the reader refuses. This is not an untrusted Python API.

Caller-selected ceilings are positive compressed extent up to256MiB, expanded
bytes up to1GiB, per-member header10–8192B, and1–64 members. Source requests and
successful decoded chunks each stay at most64KiB. Header fields accumulate only
a bounded checksum/length; filenames/comments are not interpreted or retained.
Member receipts stay bounded by the member ceiling. Each raw deflate call uses
a positive max_length within remaining output capacity. When capacity is
exhausted without proved EOF, refusal is conservative: no extra expanded witness
byte is decoded. An exact-bound stream can therefore refuse if its final framing
needs additional progress; callers reserve headroom instead of assuming success.

[RFC1952](https://www.rfc-editor.org/rfc/rfc1952) defines concatenated members,
optional fields, the low16bits of header CRC32 and payload CRC32/ISIZE trailer.
The reader checks magic, method and reserved flags, bounded optional extra/name/
comment/header CRC, raw deflate EOF, payload CRC and modulo-size trailer. It
accepts concatenated members including empty ones, and refuses trailing garbage,
zero padding, unsupported framing or truncation. [Python's public zlib API](https://docs.python.org/3/library/zlib.html#zlib.Decompress.decompress)
provides positive output limits, unconsumed_tail, unused_data and eof; the reader
uses these instead of an unbounded decompress/flush. No upstream implementation
or submodule is inspected, no archive is extracted onto the host.

Chunks already returned are provisional. A later checksum or trailer failure
poisons the reader permanently; confirmed members are separate from successfully
decoded bytes and only draining to validated exact-extent EOF yields complete.
Prepared-output consumers must retain incomplete evidence and never publish
it as a Ready image. Cooperative deadline/cancel checks surround reads/decoding;
completed reads/decodes enter known accounting before an after-call cancellation
check. Source errors, stalled/truncated deflate and unknown decoding refuse.
Blocking IO, C calls, scheduling and total CPU require the outer monitored
trusted-worker guard; no hard-time/process-tree promise follows from this reader.

## Actual pinned public streams

`scripts/probe_harness_gzip_stream.py` admits only two retained publisher inputs
and two fixed readers: bounded framing and independent public stdlib gzip.
Each of four serial native children verifies its asset size/SHA through a held
private-directory descriptor, streams64KiB chunks into SHA256 without saving an
expanded body, then rechecks metadata. The reference reader measures these
already-pinned actual headers, not general untrusted stdlib-header safety.
Installed Python and public OS metric libraries are necessary read-only inputs.

Explicit outer guards select monitored/trusted-direct-process only, CPU30s,
current footprint256MiB, deadline45s and retained combined output16KiB; inner
bounded-reader deadline40s/expanded512MiB. These are selected thresholds, not
hard ceilings. Native Darwin27.0/arm64 final results:

| Publisher gzip | Compressed bytes | Decoded bytes | Member header | Bounded CPU observed | Max footprint observed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Alpine3.24.2 minirootfs | 4,028,030 | 8,949,760 | 10B | 0.062161166s | 15,385,104B |
| Codex0.160.0 aarch64-musl package | 150,934,664 | 401,776,640 | 55B | 0.728184333s | 15,925,752B |

Both are single members with validated CRC/ISIZE;62/2304 bounded source calls.
Each matches its independent reference count and SHA256 exactly. Decoded hashes:
Alpine `1886356f5ecb94414310225351b1ea4917218dc323d689c2921f28737bd09a28`;
Codex `b5fdd6f8f8277d5847368ebc055e75af731273d17a5e1a8827f187e785f428ae`.
These are raw decoded archive streams, including tar headers/padding, not the
sum of member file bodies. The previous diagnostic's401,678,403B file-body sum
is a different quantity; no tar-content validation is inferred here.

The bounded larger worker elapsed0.732939417s with35samples; largest observed
gap0.022037375s. The independent larger worker observes CPU0.695195708s and
footprint16,450,040B, the maximum across all four. These include startup and
asset hashing. Sampling is not a lifetime peak, tree accounting or a general
performance promise. All four exit0, final CPU observed, direct children reaped,
group signals confirmed, stderr empty. No VM/provider/key/node is involved;
launch_qualified remains false.

## Re-derive, falsify and durability

Thirteen new controls plus twenty retained monitored/metric/owned-child controls
pass:33 tests, zero fail/skip. Framing coverage independently distinguishes magic/
method/reserved flags, all optional fields/header CRC, payload CRC/size, every
fixture truncation offset, concat/empty members, trailing padding, short sources/
extent and oversized-return refusal, header/member/expansion limits, invalid
admission/read-all refusal, source errors, deadline and cancellation before/after
IO/decode. Multi-chunk incompressible output matches independent stdlib gzip;
short valid reads expose corrected fixture assumptions. Late CRC refusal preserves
provisional bytes without permitting completion. After-call cancellation retains
known reads/decoded count, with no refund. Typed native-judge mutations reject
missing evidence, boolean counts, checksum/count disagreement, unconfirmed child
cleanup and fabricated qualification summaries.

Evidence retained on the repository volume:
`target/peer_harness_gzip_stream_affected_controls_final.log`;
`target/peer_harness_gzip_stream_native_final.json`, stderr size0;
private producer
`target/harness-gateway-probes/gzip-stream/8cf5e12b35894fb1a5687706516cecc8/receipt.json`.
A separate held private-store read re-derives equal parsed producer/report data
and the final strict judge after implementation changes. Earlier failed controls
and first native receipts remain evidence; no partial artifact is erased.
The native receipt is not Linux/Intel/other-OS qualification. Tar paths/links/
metadata, newc emission, actual prepared images and guest regression retain their
next leaves. Provider credentials/spend, adapter/actions and live tests remain due.
