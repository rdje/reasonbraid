---
answers:
  - How does APK conversion bind private newc output to both complete source passes?
  - What independent evidence qualifies the three selected APK archive outputs?
---
# Selected APK conversion settles both source passes

- **Type:** `implementation + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.3`, REPAIR-0696.
- **Status:** three actual selected-payload newc conversions qualified locally;
  complete protected images and guest launch remain due.

## Binding and representation

Extend the qualified two-pass tar converter with an optional fixed `apk_package`
selector. The default tar API, limits and receipts remain unchanged. Validate the
selector before scanning or output creation; admit only the three already pinned
filesystem packages. Each APK pass uses the strict measured APK reader, three
bounded gzip members and16 MiB expanded ceiling. Each held source verifies its
whole size, SHA-256 and descriptor stamps after complete EOF. Preserve per-pass
APK, tar and gzip receipts, including section/datahash checks and separate eight
regular-body/ten literal-link checksum results across the three packages.

Only selected data entries enter the finite newc plan. Signature and PKGINFO
bytes are fully consumed without becoming guest files. Compare second-pass entry
metadata and streamed body digests against the first-pass snapshot. Reserve the
exact output extent before its first byte. Verify second-pass complete APK and
whole-source identity before writing the archive trailer. Cancellation, changed
body, invalid package datahash/checksum or failed final pin leaves bounded
partial evidence; completion is never manufactured from that prefix.

Use explicit `exact-seconds` timestamp precision for these integer-time sources.
Preserve numeric mode/ownership and literal guest links. No host link resolution,
archive extraction or package hook execution occurs. The trusted caller qualifies
source identity; the strict codec itself does not authenticate RSA signatures.

## Independent actual readback

The native probe reads the prior qualified public selected metadata/digest JSONL
through held private descriptors. Its independent geometry sums published110-byte
headers, NUL-terminated names, literal symlink bytes, regular body lengths and
four-byte alignment, plus the derived124-byte trailer. It does not ask the
encoder plan for expected output size. Compare a fresh private byte-field newc
inspection against this public snapshot, not just the worker's own snapshot;
separately rehash each entire held output FD.

Seven fixed public OS queries comprise one reader version and names/metadata for
each archive. The measured bsdtar3.5.3/libarchive3.7.4 agrees on every entry name,
mode, numeric UID/GID, represented size and literal target. Listing uses explicit
`--no-recursion`; no host extraction or complete-body subprocess capture occurs.
Each ordinary query has5 s/16 KiB output bounds and consumed lifecycle; their
CPU/memory scope is separate and unmeasured.

| Package | Entries | Regular body B | Exact newc B | Complete newc SHA-256 |
| --- | ---: | ---: | ---: | --- |
| e2fsprogs |12|482946|484628|411b8898d37db148d1e4587f876bf9fd050fc71721ff56e3747778213d593de2|
| e2fsprogs-libs |8|599168|600372|accfed00fcefc5a3431e1c10612583b4c0c30368ce648b00ea01f2e82900eb47|
| libcom_err |4|67320|67972|02ec7bdf12e8c93260a7bd0d574c328bad6e732eb705b6e6d4e10ffe3ec6c999|

Both original and represented datasets equal the public selected digests recorded
in [the strict selection qualification](2026-10-04_apk-selected-data-verifies-body-and-link-checksums.md).
All24 entries/18 checksum fields settle in each pass; no timestamps are floored.
Three workers select CPU10 s/current footprint128 MiB/deadline30 s,16 KiB
diagnostics and inner25 s checks. Observed direct CPU seconds are0.079942,
0.079887416 and0.074350791; maximum sampled current footprint18,612,752,
18,629,112 and18,760,184 B with6/5/5 samples. All exit0, reaped, groups confirmed,
final CPU observed and stderr empty. These are direct sampled values, not hard,
peak or process-tree limits. Parent comparison/rehash has separate scope.

## Controls and retained evidence

Seven new converter and four new probe controls plus the qualified gzip/public
contract/framing/tar/newc/conversion/strict APK controls pass **98 tests, zero
skips**. Refusals cover invalid selector before IO, datahash/link mismatch before
output, second-pass body or final pin failure withholding trailer, cancellation
retaining partial output, public-row type/path/time/digest bounds, independent
size geometry and forged pin/checksum/readback/reservation/public/cleanup fields.
All native jobs are consumed. Stronger judge checks requalify the unchanged
completed producer rather than starting unnecessary native work.

Exact focused control invocation (retained complete output in the cited log):

```bash
python3 -B scripts/project_env.py python3 -B - <<'CONTROLS' > target/peer_harness_apk_to_newc_affected_controls_final.log 2>&1
import unittest
suite = unittest.TestSuite()
loader = unittest.TestLoader()
for pattern in ('test_harness_gzip_stream.py', 'test_probe_harness_*contract.py',
                'test_probe_harness_apk_framing.py', 'test_harness_tar_stream.py',
                'test_harness_newc_stream.py', 'test_harness_tar_to_newc.py',
                'test_harness_apk_stream.py', 'test_probe_harness_apk_stream.py',
                'test_harness_apk_to_newc.py', 'test_probe_harness_apk_to_newc.py'):
    suite.addTests(loader.discover('scripts/tests', pattern=pattern))
result = unittest.TextTestRunner(verbosity=1).run(suite)
raise SystemExit(not result.wasSuccessful())
CONTROLS
```

Actual reproduction, using qualified source and selected-reference receipts:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_apk_to_newc.py \
  target/harness-gateway-probes/iso-stream/<iso-work-id> \
  target/harness-gateway-probes/apk-stream/<selected-work-id>
```

Evidence: `target/peer_harness_apk_to_newc_native_first.json`, `native_final.json`,
`native_reverified.json` and `affected_controls_final.log` with that same prefix;
private `target/harness-gateway-probes/apk-to-newc/4bda362cfa47486e925165312711e063/`.
Protected root/child producers, output hashes and public-snapshot readback were
independently re-derived. Book and doctrine gates pass. This closes APK conversion,
not complete images, launch, signatures, provider inference or security gates.
Next: qualify bounded complete pinned image and sparse-disk assembly.
