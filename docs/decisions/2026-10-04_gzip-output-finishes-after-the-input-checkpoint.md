---
answers:
  - How does bounded private gzip output withhold completion until source verification?
  - What actual evidence qualifies streaming gzip encoding for the pinned base source?
---
# Gzip output finishes after the input checkpoint

- **Type:** `implementation + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.2`, REPAIR-0697.
- **Status:** primitive and actual pinned-base streaming encode qualified locally;
  placement/composite images and launch remain due.

## Private output and input checkpoint

Implement `scripts/harness_gzip_encoder.py` using the public
[Python streaming compression API](https://docs.python.org/3/library/zlib.html)
and [zlib contract](https://www.zlib.net/manual.html). Fixed raw deflate level6,
window-15/memory8 follows a deterministic ten-byte gzip header with mtime0/OS255.
CRC32/ISIZE footer follows successful final deflate finish. Encoding is streamed;
input is never accumulated as one archive-sized Python object. This fixes wrapper
fields, not byte identity across unqualified zlib versions.

Admit only an empty nonsparse held private Writer with the exact declared maximum
reservation. Caller declares the exact expanded byte count (0 through1 GiB-1),
compressed ceiling20 through256 MiB, finite deadline/cancel and a final verifier.
Input chunks are positive bytes at most64 KiB and cannot exceed the exact count.
The verifier must succeed by returning None after source checks; unexpected
returns or raised failure refuse. It runs after all input and before deflate
finish/footer. Cancellation or expired deadline is checked around compression,
private IO and the checkpoint. Blocking/native operations require the outer
monitored worker; this is not a hard deadline guarantee.

Compressor returned blocks are checked against128 KiB, then split into private
writes of at most64 KiB. A returned object exists before its software size check;
the receipt reports observed returned-block size and separate sampled memory
scope, without claiming a hard allocation/peak limit. Output ceilings are reserved
before its first header byte and are not refunded on refusal. CRC, received-input
hash/count, complete output chunks and OS-known written bytes are separate.
A partial OS write advances the Writer counter even if the encoder's complete
chunk hash/count could not advance. Failed prefixes remain evidence, never complete.
Primitive source-identity/artifact/image/launch flags always remain false; its
trusted caller owns source authority and complete-file readback.

## Actual pinned base source

Use the exact base input and expanded identity qualified by
[DOC-0275](2026-10-04_base-initramfs-is-a-bounded-measured-newc-source.md).
The worker streams its bounded one-member decode into the encoder while
independently counting/hashing supplied bytes. Complete original gzip EOF and
held pin size/hash/stamps plus exact28,517,208 B/qualified expanded digest must
settle before the finish callback returns. One32 MiB private logical reservation
holds `encoded.gz`; this maximum is not its actual file size or physical usage.

Actual output **10,229,904 B**, SHA-256:
`3b797c8e3c548e7712411aeea219cc0950c10ad838011fd583a893bc541adf5c`.
Qualified runtime zlib1.2.12. Largest input chunk65,536 B; largest returned
compressor block65,827 B, larger than the encoder's chosen64 KiB write size.
The shared Writer allows256 KiB; this block fits its API capacity and is split to
satisfy the encoder's narrower policy. [DOC-0277](2026-10-04_encoder-chunk-policy-is-smaller-than-storage-cap.md)
corrects the earlier false Writer-limit explanation. Fixed header/footer and exact complete output
hash reverify through a held output pin. The strict gzip reader and a separate
public zlib gzip-wrapper pass both decode one complete member to28,517,208 B /
SHA-256 `b368ae53584c36a8f7a069c5a669d2699290c04652c76d85f02ac7cf32fce097`.
Parent separately verifies the held output and public decoded digest again.
The source cpio bytes remain identical; there is no path composition or guest run.

One worker selects CPU10 s/current footprint128 MiB/deadline30 s,16 KiB
stdout/stderr and inner25 s checks. Observed direct CPU0.960831916 s, sampled
current maximum19,137,016 B,48 samples; exit0/reaped/confirmed groups/final CPU,
stderr empty. These are direct sampled counters, not hard/peak/tree or parent
accounting. All jobs are consumed, zero VM/provider starts.

## Controls and retained verification

Thirteen encoder controls and one typed probe control plus existing gzip/base/
prepared-file controls pass **50 tests, zero skips**. Public fixture roundtrips
verify fixed header/footer/full hashes and the20-byte empty member. Other controls
cover incompressible splitting, exact final checkpoint order, failed/invalid
verifier withholding footer, incomplete/oversized input, admission types/limits,
cancellation before and during final checkpoint, output reservation overflow,
oversized compressor return and partial OS writes preserving unequal known versus
complete-chunk counters. Typed native receipt mutations refuse source/framing/
CRC/limits/readback/storage/cleanup falsification. Initial fixture expected a
nonexistent storage state `partial`; correct it to the established
`retained-incomplete` state, retaining the failing test log rather than altering
storage semantics. Actual native encode passes on its first run.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_gzip_encoder.py \
  target/harness-gateway-probes/iso-stream/<iso-work-id>
```

Focused controls use `python3 -B scripts/project_env.py python3 -B -` with unittest
discovery patterns `test_harness_gzip_encoder.py`, `test_probe_harness_gzip_encoder.py`,
`test_harness_gzip_stream.py`, `test_probe_harness_initramfs_contract.py` and
`test_harness_prepared_storage.py`; full output retained in the log below.

Evidence: `target/peer_harness_gzip_encoder_native_first.json`, `native_final.json`,
`native_reverified.json`, `affected_controls_final.log` with that same prefix;
protected `target/harness-gateway-probes/gzip-encoding/c841ce82f5e8449c9ed9c2054375323e/`.
Producer/root receipt and private output/public decode independently re-derived;
stronger current CRC/typed member judge qualifies unchanged producer without a
second native run. DEV_NOTES runway gate requires its derived27th rotation:
17 predecessor-retrieved records retired/102 kept, independent predecessor bytes/
SHA and full retired records verified; rotation/check pass, threshold unchanged.
Evidence `target/peer_harness_gzip_encoder_devnotes_rotation.log` and
`devnotes_rotation_reverified.json` with the same target prefix. Book/doctrine
gates pass. Next: explicit measured guest
placement/overlap/link policy, then complete bounded private artifacts/disk.
