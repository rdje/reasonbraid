---
answers:
  - Which exact bytes does the measured APK datahash cover?
  - How are gzip member offsets distinguished from source read-ahead?
  - What independently verifies complete compressed-member hashes?
---
# APK datahash binds the complete compressed member

- **Type:** `implementation + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.1`, REPAIR-0694.
- **Status:** exact bounded member framing and actual datahash binding qualified.

## Consumed bytes and complete member proof

DOC-0273 measures signature/control/data gzip sections and declared datahash,
but its original framing receipt cannot identify compressed member boundaries.
Do not infer those from source reads: one bounded source read can include later
members, and output limits leave compressed bytes unconsumed. Extend the owned
RFC1952 reader with additive consumed-byte and per-member digest receipts.

`scripts/harness_gzip_stream.py` hashes only bytes actually consumed by its
bounded header parser, raw deflate decoder and trailer parser. Each CRC/ISIZE-
validated member records a half-open compressed start/end, length, SHA-256 of
the complete header/deflate/trailer and SHA-256 of its expanded bytes. Existing
header/body/CRC fields remain. Global `compressed_read_bytes` is read-ahead;
`compressed_consumed_bytes` is the known consumed prefix. Both equal the exact
caller-supplied extent only on complete stream EOF. No whole member body is
buffered and no unbounded decoder flush is used.

The [public Python zlib API](https://docs.python.org/3/library/zlib.html)
distinguishes unused data after deflate EOF from input left by an output bound.
Use those public attributes to count consumed deflate bytes. Hash header and
trailer bytes separately through bounded takes. Completed earlier members stay
recorded after a later CRC/truncation failure, but the global receipt is poisoned;
it cannot qualify an APK or ready output. Member digests are consistency data,
not signatures or source identity. The trusted caller still verifies held source
size/SHA-256/stamps after full EOF, with an outer monitored resource boundary.

## Independent actual qualification

`scripts/probe_harness_apk_framing.py` holds the three ISO-derived pinned APKs
and runs three finite monitored trusted workers. For each package:

1. The raw census streams bounded tar entries and metadata into a reserved
   private 2 MiB JSONL file using the extended reader, then verifies whole pin EOF.
2. A separate source pass uses the public zlib gzip decoder (`wbits=31`), which
   handles gzip framing itself. Its member offsets, compressed/expanded lengths
   and both SHA-256 values must equal the independent raw-deflate/header reader.
   Bounded input/output, three members, 16 MiB total expansion and deadline apply;
   no archive/payload extraction. The whole source pin verifies again.
3. Another held-source pass hashes contiguous compressed slices and the complete
   input pin. The parent separately rehashes private entry datasets; a later
   independent verification reads protected producer receipts and fresh source
   slices. All previously qualified entry/body/section facts remain identical.

The [published APK v2 format](https://raw.githubusercontent.com/alpinelinux/apk-tools/master/doc/apk-v2.5.scd)
defines the datahash as SHA-256 of the data part. The following measurements
establish the exact byte interpretation for these three fixed packages:

| Package | Signature compressed range | Control compressed range | Data compressed range / bytes | Declared and measured data SHA-256 |
| --- | --- | --- | --- | --- |
| e2fsprogs |[0,720)|[720,1350)|[1350,184461) /183111|bcdde0313f991b135861b2cb3d58bda6bf928eeafbacf0468c571443949f9543|
| e2fsprogs-libs |[0,718)|[718,1323)|[1323,216701) /215378|f64e4b7376b9653123f9a108a9e7ee67b50740d8775a1a45d74d750f763e190d|
| libcom_err |[0,720)|[720,1283)|[1283,6577) /5294|ea474ae9b855bd6a4a2d52f295dd457cf50c3b02b32fe982b49b52b41f05729a|

The compressed data member includes its gzip header and trailer. Its decoded
SHA-256 differs in all three inputs; those decoded lengths remain
512000/614400/81920 B from DOC-0273. A synthetic header-change control keeps the
expanded digest unchanged and changes the compressed digest. Do not generalize
this conditional pinned-package qualification into RSA signature verification.

## Verification, durability and remaining scope

Four new gzip and four new probe controls plus affected public contract/tar/newc/
conversion controls pass **73 tests, zero skips**. Controls exercise short and
long reads, read-ahead, empty members, optional headers, bounded output, late CRC,
independent public refusal, admission/cancel and forged typed boundaries/hashes/
storage/cleanup. The judge ignores a supplied summary boolean. Stronger fixed-pin
and 16 MiB checks exposed stale synthetic positive fixture fields; corrected
them, retained failed log, and re-derived unchanged actual evidence without a
redundant native rerun.

Native CPU observations are 0.066708958/0.066371125/0.062789875 s; maximum sampled
current footprints 18,956,768/18,809,360/16,007,672 B, five samples per worker.
Each selects CPU 10 s/current footprint 128 MiB/deadline 30 s and 16 KiB diagnostics,
with inner 25 s decode/pin checks. All three exit 0, final CPU observed, confirmed
owned groups, leaders reaped and stderr empty. These values are direct-process
samples, not peak/tree totals, hard limits or benchmarks. Parent rehash scope is
separate. Native Python is 3.14.7; the published API page is currently 3.14.8.

Retained reports: `target/peer_harness_apk_framing_native_first.json` (original
producer), `native_final.json` (same consumed producer/current strict judge),
`native_reverified.json`, `affected_controls_final.log` and
`controls_before_fixture_pin_repair.log`, each with the same target prefix.
Private evidence:
`target/harness-gateway-probes/apk-framing/d2b3f28d221a4f4c94d46fc70fe0909f/`.
Book builds and doctrine gates pass. Exact pins/ISO authority remain in the
REPAIR-0693 record; signatures are inert and unverified. No VM/provider starts,
image/launch flags remain false. The next leaf qualifies strict measured APK
PAX/body checksums, guest-only selected data and section boundaries; actual
newc conversion and complete private image/guest qualification follow.
