---
answers:
  - How can composition consume private outputs larger than publisher admission?
  - How is the original base archive preserved without reencoding its fields?
---
# Prepared inputs verify complete private passes

- **Type:** `implementation + qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.2`, REPAIR-0700.
- **Status:** bounded private input and unchanged raw-base preparation qualified
  locally; generated contents, composite/disk and physical guest remain owned.

## Held prepared-source contract

`scripts/harness_guest_sources.py` adds PreparedSource for serial trusted
composition. Require a private held Directory, fixed explicit `(size,SHA-256)`
pin, positive size at most1GiB, bounded deadline within60s and cancellation
callback. This is the existing prepared-file ceiling, distinct from unchanged
publisher admission256MiB. Refuse malformed pins/contracts before opening.

Open read-only, nonblocking, close-on-exec and without following a final symlink.
Validate same-volume owner, private permission class, absent extended ACL,
single-link regular file and exact size. Complete initial64KiB-chunk hashing,
exact EOF and metadata/cursor checks precede admission. Rewind once after that
initial verification; then keep one consumed pass with a separate digest/count.
Every read is bounded, checked before and after, and tied to the held file's
identity/size/mtime/ctime and expected cursor. Complete consumed size/hash/EOF
verification is explicit. Partial or refused state cannot be silently reset;
reopen a separately verified descriptor for another pass. Context exit and
constructor failure close the descriptor.

Only the descriptor supplies bytes; later path lookup cannot replace this input.
Counters/digests retain initial and consumed scope, maximum requested read,
prepared-file ceiling and false image/launch flags. Cooperative checks do not
make blocking IO, scheduling delay, peak memory or whole-tree work hard-bounded;
caller retains the qualified outer monitored trusted-worker requirement.

## Preserve the qualified base byte for byte

`preserve_base` accepts a fresh fixed prepared input matching the qualified base
compressed pin10161578 B/SHA-256
`5b9de8ff7b4f3055f6cf940e1ff869790415cf81b7ea1e399ee60448bc1a2c4d`.
Reserve exactly28517208 B before decoded output. Decode one bounded gzip member
with32MiB expansion ceiling and64KiB output chunks, writing its unchanged raw
bytes. Require complete framing, exact decoded count and full decoded SHA-256
`b368ae53584c36a8f7a069c5a669d2699290c04652c76d85f02ac7cf32fce097`,
then the complete consumed compressed pin, before private output completion.

No newc Plan or field reencoding is used. Exact byte identity preserves the
[qualified raw source](2026-10-04_base-initramfs-is-a-bounded-measured-newc-source.md),
including archive minor355 and trailer nlink0. Decoder or pin/cancel refusal
retains the exclusively created incomplete output and reservation. The output
receipt grants no artifact/image/launch authority; full final composition and
actual guest behavior still require their own checks.

## Actual native measurement

The diagnostic uses qualified ISO-member input
`target/harness-gateway-probes/iso-stream/4fc3ccd558bc4c7fb52a31f4c4885bba/`
and the current qualified Codex prefix producer
`target/harness-gateway-probes/codex-prefix/722524de7d5b428db4188a1b14d5cde7/`.
Rejudge the prior prefix receipt and bind its named private work before starting.
Prepared Codex401687156 B/full SHA
`a31f709b627d494a2415dd58d95c5a2a729fcf99ec829ae4dd46d2a0892c341e`
passes both initial and complete consumed hashing without widening publisher
admission. Raw base28517208 B passes the same two hashes in the worker and parent.
Compressed-source initial/consumed pins and one-member decoded digest agree.
No host archive extraction, symlink resolution, public query, VM or provider call.

One trusted worker uses10 CPU seconds/current footprint128MiB/30s deadline,
25s inner deadline/16KiB diagnostics. Actual CPU1.766833958 s, largest sampled
current footprint19857912 B,102 samples; complete pipes/final metrics/group
signals/direct reaping confirm. Peak/tree/physical-volume limits remain unknown,
hard caps false. Parent metadata/private rehash CPU/memory is unmeasured.
Work: `target/harness-gateway-probes/guest-sources/0322f839b0d84225aaaa060835e86b34/`.
Its0600 `base.cpio` is reserved exact raw length and independently reverified.
Producer lifecycle is retained before dependent readback, and readback refusals
have a final receipt. Current judge and fresh parent raw full readback requalify
the unchanged producer without a second worker.

## Verification and next work

**15 new/54 affected tests pass, zero skips.** Initial11 controls pass; two
additional source controls prove corrupt framing and final consumed-pin refusal
retain incomplete output, and two diagnostic controls falsify typed source/
producer/framing/storage/parent/lifecycle/resource claims. Source controls also
cover initial/consumed hashes, bounded reads, invalid contracts before open,
constructor cleanup, private modes/symlink/hardlink/nonregular inputs, changed
bytes/cursor, incomplete/cancelled/forged passes, exact raw copy, used/wrong base,
decoded-digest refusal and cancellation after a known65536-byte prefix.
Existing private-output/gzip/base/prefix controls remain covered. Native first
run passes, book/gates pass, no jobs remain.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_sources.py \
  target/harness-gateway-probes/iso-stream/<iso-work-id> \
  target/harness-gateway-probes/codex-prefix/<prefix-work-id>
```

Focused unittest modules: `test_harness_guest_sources`,
`test_probe_harness_guest_sources`, `test_harness_prepared_storage`,
`test_harness_gzip_stream`, `test_probe_harness_initramfs_contract`,
`test_probe_harness_codex_to_newc`, through `scripts/project_env.py`.
Full log SHA-256
`ec46966d32037dbea1ee533e6d677ea6a75bfd84b7850c1794653f9b1e65870b`.
Evidence: `target/peer_harness_guest_sources_controls_first.log`,
`native_first.json`, `native_first.stderr`, `affected_controls_final.log`,
`final_proof.json`, with the same target prefix.

Next `.3.3.4.3` binds trusted generated content and channel/runtime paths; `.4`
owns complete bounded composite/kernel/drivers/private disk and refusal/readback.
Actual physical-directory and virtual-mount checks remain `.1.3.3`; no launch or
production/provider qualification follows from these file passes.
