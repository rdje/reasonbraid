---
answers:
  - How do the encoder's chosen chunk size and private Writer's actual API cap differ?
  - Does the observed 65827-byte compressor result exceed private storage capacity?
  - Which focused control count verifies the writer-cap correction?
---
# Encoder chunk policy is smaller than storage cap

- **Type:** `claim correction + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.5`, DOC-0277.
- **Status:** false explanation corrected; implementation unchanged.

REPAIR-0697's record, DEV_NOTES and book said that the65,827-byte compressor
result exceeded a64 KiB Writer limit and would refuse if passed directly to it.
That statement was false. Reading the shared storage's actual published project
interface establishes `harness_prepared_storage.MAX_CHUNK = 256 * 1024`.
The gzip encoder imports its own `CHUNK = 64 * 1024` from the gzip stream module
and splits output at that chosen size. The explanation conflated a narrower
producer policy with the shared storage API's larger ceiling. Its code actually
satisfies the chosen policy; no bound or implementation is changed by this fix.

Own the defect and finite native private boundary diagnostic before writes.
The actual Writer accepts65,827 B and exactly262,144 B in successive writes;
held private readback rehashes their derived total **327,971 B**,
SHA-256 `290e90d37860fe9bd550a19afc7f41c42a5f269e4eac1c813c6f1144e10dfb02`. A declared262,145-byte reservation still refuses
one262,145-byte chunk before any byte is written. The retained failed file is
empty with `retained-incomplete` state; the cap is a chunk cap, not that file's
reservation. The initial diagnostic mistyped the combined length as328,971;
correct the assertion by deriving `MAX_CHUNK + 65827`, preserve the same successful
writes and independently re-read them. A fresh negative confirmation is retained.
No child, VM or provider is started.

Correct the three active prose claims and the historical leaf's causal wording.
The accurate relationship is:

| Quantity | Bytes | Scope |
| --- | ---: | --- |
| Encoder chosen private-write chunk |65536|policy implemented by its split loop|
| Observed compressor result |65827|actual native gzip run; split by that loop|
| Encoder returned-block software ceiling |131072|checked after zlib returns|
| Shared private Writer chunk ceiling |262144|accepted exact boundary; next byte refuses|

The observed compressor block fits shared storage capacity. It is split to obey
the encoder's narrower policy. Existing actual gzip output/hash/source checkpoint/
readback and monitored resource evidence remain valid; image/launch/provider/
security-gate categories stay unchanged. No new implementation or product feature
is claimed. Next: resume explicit placement policy with owned type transitions.

Evidence: `target/peer_harness_writer_cap_native.json`, protected
`target/harness-gateway-probes/writer-cap/193b53f12cda45e9b05ea68fe80addad/receipt.json` and its positive/negative private files. Focused existing
prepared-storage controls and book/path/ledger checks pass; all jobs consumed.

## Captured focused count correction (DOC-0278)

The completed focused run passes **8 tests**, not12. DOC-0277's commit message
and closing task/changelog incorrectly claimed12 by inferring a count from prior
mixed suites before reading this run's summary. The commit finished before an
attempted interruption; no processes were signalled. DOC-0278 owns and corrects
this unsupported historical count, preserving the exact run rather than
manufacturing extra tests or relabelling its scope.

Exact invocation:

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p 'test_harness_prepared_storage.py' \
  > target/peer_harness_writer_cap_controls.log 2>&1
```

Retained summary: `Ran 8 tests in 0.028s`, then `OK`, rc=0. Complete log SHA-256
`c57e833f026773c218c965cc8726b7bfb3b9b889adb427cb6bf285f303c799de`.
Re-read and parse the captured summary to verify count/status. The code, native
Writer boundary evidence, existing gzip50-test qualification and live progress
categories remain unchanged. Current corrected count supersedes the earlier12
claim; there is no second focused run or new implementation in this correction.
