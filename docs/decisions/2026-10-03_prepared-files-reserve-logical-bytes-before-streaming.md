---
answers:
  - How are large prepared files streamed privately with bounded output?
  - What do logical-byte reservations and sparse disk lengths actually constrain?
  - How are late Git markers, inherited ACLs and partial writes handled?
---
# Prepared files reserve logical bytes before streaming

- **Type:** `implementation + defect repair`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.1`, REPAIR-0687.
- **Status:** private streaming output primitive qualified; archive/image builder due.

## Scope and before-marker defect

The diagnostic image builders read whole public archive/package bodies. Their
replacement needs large output streams; the small private-file API deliberately
remains capped at 2 MiB. No boot image, VM, provider, real credential or node
adapter is created/qualified by this leaf. All fixtures are private and local.
Installed Python/public OS libraries are necessary read-only external inputs.

While establishing streaming output, find a private-store boundary checked only
at directory opening: a nested .git marker introduced later is missed by the
held directory's check. The before witness opens a private directory, introduces
a synthetic invalid marker, then the old small-file API still writes synthetic
bytes. It creates no other Git repository and amends none. Evidence:
`target/peer_harness_prepared_storage_git_boundary_before.json`.
The defect could bypass the conservative read-only marker guard after opening.

Own the repair before any diagnostic/code change. The shared Directory now
rechecks the marker through its held descriptor at every check, reused before
creation, traversal, reads and streaming writes. The actual project root's Git
marker remains permitted; every marker beneath it is conservatively refused.
A regression rejects a later marker before small-file bytes or new child-dir
creation, and the large-file control rejects it between chunks. These are
point-in-time checks, not protection against concurrent authorized host writers
installing a marker between check and syscall; trusted private operation remains
the scope. No actual foreign-repository write is attempted for falsification.

## Streaming file boundary and accounting

`scripts/harness_prepared_storage.py` owns a serial trusted producer's output
set. An already-held private Directory checks owner/device/mode/native ACL and
Git boundary. Each exclusive new file reserves its maximum logical length and
a file slot before creation; failed/existing-name attempts retain reservations.
There are no refunds, replacements, cleanup unlinks or implicit permission
repairs for existing objects. This constrains admitted new outputs, not every
pre-existing file in the working directory or unrelated filesystem activity.

Accepted ceilings are up to16 admitted file slots, 1 GiB per file, 2 GiB total
reserved logical length and 256 KiB per write chunk. These are declared API
bounds, not memory/physical-volume measurements. Constructor, file/count/total
reservation, chunk and final-length checks precede their corresponding IO.
A new file is exclusive, descriptor-chmodded600 and validated before its first
byte/truncate, including native ACL. Existing operator files remain unchanged.
Owner/device/private/link checks and size/time/cursor stamps are rechecked before
chunks and finish. The trusted caller never exposes names to guest content.

The writer handles partial OS writes incrementally. Known_written_bytes counts
successful returned writes, while interrupted logical length/block totals stay
unknown. Exceptions retain empty/partial evidence, close the file descriptor and
mark incomplete/unconfirmed creation; they do not erase operator objects or
report a finished output. Completion validates, syncs file and held parent,
records actual logical length and file blocks, then closes the descriptor.
Held-parent replacement sends bytes only to the original directory and its
name-binding check returns false. Other concurrent/privileged host writes remain
outside this protection; metadata checks are not an atomic host-owner lock.

An empty file can reserve/truncate a bounded sparse logical disk. Sparse length
is not bytes actually written: known_written_bytes remains0 while logical size
can be1MiB in the control. Writes after sparse allocation refuse. Completed
allocated_file_blocks_bytes is st_blocks ×512, separately re-derived from the
native stat result. [Python's public stat contract](https://docs.python.org/3/library/os.html#os.stat_result.st_blocks)
provides that block unit; directory/filesystem metadata and physical-volume
ceiling remain unknown. Sparse length and filesystem free space do not constitute
reserved physical capacity or a whole-volume budget guarantee.

The file-like writer supports bounded gzip chunks/flush/tell; no whole-body
allocation is introduced here. Streaming archive parsing, CPU/time/cancel and
monitored preparation must come from the next owners, not be inferred from this
output primitive. A file reservation is not a VM lease or node authority.

## Native falsification and affected controls

Eight new output controls and one new private-store late-marker control pass
alongside retained consumers:51 tests, zero fail/skip on this Darwin host.
`target/peer_harness_prepared_storage_controls_final.log`. Coverage includes
streamed/gzip bytes, exact private mode/sync/descriptor release, independent file
count versus aggregate reservation refusals before open, per-chunk/file refusal
before write, existing-object inode/content preservation, no failed reservation
refund, invalid names/limits, bounded sparse truncation before IO, replaced
parent, external link/mode/content/cursor changes, retained partial OS writes and
late marker refusal. Profile/runtime/metric/monitored/cleanup regressions pass.

The native inherited-ACL control adds inheritance between parent admission and
exclusive creation. The new file remains size0/mode600; independent ls-le sees
the inherited ACL still present. No data is written and no ACL is silently
stripped. This native case explicitly skips on non-Darwin; it is not Linux
qualification. Synthetic native ACL grant is on a test-only current-owner
fixture, never a real key or operator object.

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_prepared_storage.py
```

Book/derived pages build and doctrine checks pass, no Rust/node behavior,
security/release gate or overall category changes. All subprocess controls are
consumed, no in-flight result remains. Earlier per-suite logs remain retained.
Next `.4.3.2.2.2.1.3.2.2` implements the bounded archive codec, then `.1.3.2.3`
assembles the actual pinned images under explicit monitored guards and unavailable
hard-bound refusal; `.1.3.3` qualifies real guest/cancel/retention. Production false.
