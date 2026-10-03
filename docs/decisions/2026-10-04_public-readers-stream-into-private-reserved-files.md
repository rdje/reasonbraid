---
answers:
  - How are large public ISO members copied without whole-body stdout capture?
  - What is measured when a public reader inherits a pinned input descriptor?
  - How do streamed-file refusals retain partial evidence and owned cleanup?
---
# Public readers stream into private reserved files

- **Type:** `implementation + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.1`, REPAIR-0693.
- **Status:** bounded public ISO member streaming qualified locally; assembly due.

## Two output contracts, one owned lifecycle

The old guest prototype captures an entire public ISO member through subprocess
stdout. The new private reservation and monitored worker are qualified, but their
ordinary combined16KiB in-memory output contract cannot carry a kernel or driver
image. Own a streamed-file sibling before image preparation, keeping the original
command API/receipt unchanged. This is trusted fixed host preparation, not an
untrusted/model-selected command or a credentialed provider runner.

`scripts/harness_monitored_worker.py` factors the existing control loop into one
private runner. monitored_command retains bounded in-memory stdout/stderr.
monitored_file_command requires a held PinnedAsset stdin and a new empty held
PreparedFiles.Writer in exactly the supplied private working directory. Selected
monitored strength/direct-process scope, finite limits, supported calibrated
Darwin27.0 arm64 host, metric API, ownership observer, source/sink identity and
directory binding all admit before child creation. Hard/tree requirements still
refuse. The serial caller owns these handles and the reservation before launch.

The reader inherits the pinned read-only input descriptor as stdin; it receives
no host archive pathname. A fixed public reader command selects an exact member
with archive source dash and writes its bytes to stdout. The parent drains
stdout directly into private reserved storage in at most64KiB chunks; stderr
retains its independent1–16KiB diagnostic ceiling. Read at most remaining+1
before refusing an oversized chunk, preserving the observed witness separately
from known stored bytes. No binary stdout bytearray, host archive extraction,
package script, submodule/upstream implementation or foreign repository write.

Successful partial OS writes remain known even when a subsequent write fails.
Receipt stdout_known_written_bytes reads the Writer's actual accounting, not
the number of complete pipe chunks. output_retained_bytes includes disk bytes
and diagnostic memory, while output_observed_bytes includes refused witnesses.
The control performs a real2B write then fails in a7B chunk: observed7, stored2,
outcome output_io_unknown. No implicit refund, truncated completion or Ready image.
The caller propagates any failed stream result through its PreparedFiles context
to mark retained-incomplete and close the output FD; a storage-complete file alone
does not settle stream/format/semantic qualification.

The same sampled direct-child CPU/current-footprint guards, cancellation/deadline,
unreaped PID/start token and final owned TERM/KILL-before-reap sequence cover both
output modes. Unknown metrics/identity/cleanup refuse. CleanupPending still retains
the actual unreaped handle if it cannot be consumed. Source/output stamps are
checked after reader cleanup; changed identity cannot report successful input
verification. The source pin checkpoint is not a publisher signature or a count
of child input reads: input_child_read_bytes is deliberately null. No lifetime
peak/tree resource totals or hard scheduler/OS caps are invented. Trusted host
owner mutation after checkpoints remains outside this conditional local proof.

## Fixed public ISO members

`scripts/probe_harness_iso_stream.py` uses OS bsdtar3.5.3/libarchive3.7.4 with the
existing Alpine3.24.2 arm64 virt ISO pin (93,304,832B/SHA recorded in shared assets).
The [public BSD tar interface](https://man.freebsd.org/cgi/man.cgi?query=tar&sektion=1&format=html)
supports archive stdin, numeric selected-member listing and regular body output
to stdout. OS executable/libraries/Python are necessary trusted read-only inputs;
all output, cwd/HOME/TMP and evidence derive from this repository's SSD root.
Public tool version is a separate5s/16KiB query, not metered as a streamed reader.

One bounded numeric listing supplies exact regular member names/declared sizes;
reject unknown/missing/duplicate/nonregular/zero/oversized rows. Six fixed readers
then stream selected bytes, verify listed extents, hash with finite64KiB reads/
deadlines/private descriptor stamps, and independently re-verify held output FDs.
Kernel and driver hashes also match separately retained output from the qualified
DOC-0266 public guest run. No package/library implementation is inspected.

| ISO member | Streamed bytes | SHA-256 |
| --- | ---: | --- |
| boot/vmlinuz-virt |10,387,968|e45e1f6083d1ed45db6647b422e32b6ae6dc54de7b8190b7b97744fb293412e3|
| boot/initramfs-virt |10,161,578|5b9de8ff7b4f3055f6cf940e1ff869790415cf81b7ea1e399ee60448bc1a2c4d|
| boot/modloop-virt |17,743,872|32a189d5e4ae4417cf65bfcc91d2cc8ffdf5957fbbc1f055b037861c595b7328|
| apks/aarch64/e2fsprogs-1.47.4-r0.apk |184,461|52fd401e79ce6b0ff7648733ba4de3135083cd0132543534e72106e7ea767a00|
| apks/aarch64/e2fsprogs-libs-1.47.4-r0.apk |216,701|52124971ae397d599aadd79263fcd68fc9e271922ccf8185b124f35fe24c60c8|
| apks/aarch64/libcom_err-1.47.4-r0.apk |6,577|a75b5955ff57046e33fc2842cfe466dc77d8e68305d5c86c6646b38a069490a2|

Reserve32MiB each kernel/base-initramfs/drivers,1MiB per package and16KiB listing:
103,825,408 logical bytes/seven output slots. Reserve first; fixed source-selected
actual lengths are smaller. Files remain600 beneath700 directories on the SSD.
Physical file blocks and filesystem metadata are not this logical reservation.

Nine actual monitored reader results are consumed: listing, six member copies,
native oversized kernel output and cancellation after a stored prefix. One
additional ordinary version query is consumed. Each reader selects CPU30s,
current-footprint128MiB, deadline20s, interval0.02s and diagnostic16KiB. Six copy
CPU observations range0.005492–0.008987s, maximum sampled current footprint
2,261,304B with2–3 samples; all completed copies have final CPU observed and
exit0. These sparse direct-reader observations are not peak memory, benchmarks,
whole-tree usage or hard limits. Very fast readers can expose only post-exit
zero current footprint; zero is an observed current value, not an invented peak.
Parent pin/hash/private checks and the version query have separate scope.

Native128B stdout ceiling observes129B/stores0; cancellation observes/stores
65,536B before stopping. Both outcomes retain incomplete files, exit by TERM,
confirm group signals and reap the held direct leader. Final CPU settlement of
these interrupted results remains false. No VM, provider or node starts. Every
file-reader receipt keeps artifact/image/launch flags false: this proves a
bounded byte-copy interface, not the semantics of an initramfs or signed APK.

## Interruption defect found and repaired before commit

Code review finds that an observation BaseException and uncertain cleanup skips
an outside-finally CleanupPending check. The controlled real-child reproduction
raises KeyboardInterrupt and returns no handle to the caller (rc130); the test
keeps an external handle and consumes it safely. Log/own before repair. Defer
observation/cleanup/pipe-close exceptions until the direct child is consumed or
CleanupPending returns its actual handle with the original interruption as cause.
A caller owns that handle and any unclosed pipes; no interruption is reported
as a successful run. Successful cleanup propagates the original interruption.

The owned helper has a related defect: unconditional finally.wait can run after
an interrupted TERM/grace without executing the final KILL attempt. A held real
child records term,reap before the fix, versus term,kill,reap after it. Move the
final KILL attempt ahead of the only wait even after ordinary interruption, then
propagate the original exception. Unknown signal confirmation still refuses;
this is neither escaped-descendant containment nor an absolute asynchronous
process-death guarantee. Thirteen new controls include observation/cleanup/pipe
interrupts, retained pending handles, successful interrupt propagation and actual
signal/wait ordering. All externally held test children/pipes are consumed.
Evidence: target/peer_harness_iso_stream_interrupt_before.log (rc130),
target/peer_harness_iso_stream_signal_order_before.log (one expected failure),
target/peer_harness_iso_stream_controls_final.log (10 tests OK), owned helper
regression6 tests OK, and final native guard/ISO regressions after the repair.
No production child loss was observed; this owned defect is fixed before commit.

## Controls, retained proof and next work

Thirteen new tests plus affected controls pass157 tests, zero fail/skip:146 harness
controls (including existing synthetic-loopback execution authority),8 tar census
and3 ISO probe. Cover real held stdin/private streamed bytes, source/sink/strength/changed-source/precancellation/
nonempty pre-child refusal; independent stdout/stderr witness bounds; real partial
IO; cancellation of a TERM-ignoring child with KILL/reap; missing metrics/late
source identity; strict published-list subsets/extents and typed native judge
mutations. The original eight monitored-command controls and eight actual native guarded
scenarios pass after the shared refactor, all direct results consumed;
the earlier two actual tar-to-newc proof receipts still pass their strict judge.

Retained evidence: `target/peer_harness_iso_stream_*` controls/native reports;
final `target/peer_harness_iso_stream_native_after_interrupt_final.json`, stderr0;
private producer beneath
`target/harness-gateway-probes/iso-stream/de139c510df64fcebd3626ba967d516f/`
for the first run; final producer is
`target/harness-gateway-probes/iso-stream/4fc3ccd558bc4c7fb52a31f4c4885bba/`. Separate protected reads
re-derive final producer equality, six private output pins and retained qualified
kernel/driver references. The legacy first inspected channel attempt was not
qualified; final reference explicitly uses
`target/harness-gateway-probes/guest-channel/fa63b7faf3c44c3e85496d1aff9973f8/`
and checks its qualified receipt. No failed attempt is promoted by matching bytes.

APK member/format census and bounded handling are the next owned prerequisite;
complete kernel/initramfs/distributions/driver/private-disk assembly and actual
prepared guest regression follow. Archive signatures have not been independently
verified; trust remains the complete published ISO HTTPS/hash pin. Production
authority, credentials, spend settlement, lifecycle/adapter and hostile actions
remain due. Overall status/security gates do not change from this local copy proof.
