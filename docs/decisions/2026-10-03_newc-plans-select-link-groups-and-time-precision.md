---
answers:
  - How does bounded newc encoding preserve guest links without whole file bodies?
  - How is timestamp precision chosen before encoding?
  - What does native public-reader recognition prove and leave unqualified?
---
# Newc plans select link groups and time precision

- **Type:** `implementation + qualification`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.2.3.1`, REPAIR-0691.
- **Status:** bounded representation primitive qualified; actual conversion due.

## Published format and finite plan

The old diagnostic encoder materializes an entire cpio body and sets all files
uid/gid/time to zero and nlink to one. Protected preparation instead needs a
finite metadata plan with preserved fields and streaming bodies. Own primitive
and synthetic public-reader proof before actual pinned conversion or image build.
`scripts/harness_newc_stream.py` implements only published070701 newc format;
no upstream implementation/submodule is read, archive extracted onto the host,
package script/guest/VM/provider/key/node started, or foreign repository amended.

The [Linux public initramfs format](https://docs.kernel.org/driver-api/early-userspace/buffer-format.html)
specifies110B headers,13hexadecimal fields, filename NUL and4B alignment, mode/
ownership/time/size, inode groups and trailer. For nondirectories with multiple
links the device/inode tuple identifies a shared inode; data may occur on any
member. The trailer clears link-group state when archives are concatenated.
Newc time is seconds, and actual kernel mtime retention depends on its config;
no guest timestamp behavior is certified by a host codec proof.

Plan validates at most8192 entries before output. Shared guest name/target rules,
finite modes/uint32 ownership/seconds, per-file tar body up to256MiB, supported
file/directory/symlink/hardlink kinds and complete output geometry are checked.
Reject duplicates, reserved TRAILER!!! filename, non-directory ancestors in
both orders, unknown kinds, malformed primitives, non-file tar bodies and
inconsistent/forward/nonregular hardlinks. Ordinary guest names are canonical;
relative root dot is directory-only. Actual guest filesystem constraints beyond
representation/path ceilings still belong to image/guest qualification.

Assign unique inode numbers to ordinary entries and the target inode to known
regular hardlinks. Full-plan link counts are known before the first header.
The first regular member carries streamed data; aliases carry zero data with
matching mode/uid/gid/time and link count. Symlink data is its literal validated
guest target, never a host path. Directory link field is2; this is representation,
not measurement of a guest directory's eventual child-link count.

Timestamp policy is mandatory before bytes: exact-seconds refuses any fraction;
seconds-floor explicitly truncates nonnegative nanoseconds and reports how many
planned timestamps were affected. No automatic fallback or implicit metadata
loss. Exact integer seconds remain within32-bit range. The actual Codex metadata
includes fractions; its later conversion must select and record this format
precision deliberately. Neither policy promises kernel preservation.

## Private streaming and incomplete state

Emitter requires a new empty held private PreparedFiles.Writer with enough
reserved logical capacity. Plan bounds total encoded bytes through1GiB including
all headers, path/target bytes,4B padding and trailer; each regular-body chunk
is at most64KiB and cannot pass its planned file extent. No regular body/archive
is materialized. Metadata plan is finite and trusted; the caller still establishes
source identity/completion and body-to-entry digest binding in the next leaf.

Order is strict: finish a body's declared size before the next header; complete
all entries before trailer. Cancellation/deadline surround writes; errors and
incomplete/call-order/size failures permanently poison representation. Prepared
output retains empty/partial evidence and closes its descriptor on propagated
failure. encoded_bytes_complete_chunks counts completed encoder writes;
encoded_bytes_known_written reads successful OS-byte accounting from its private
writer, including partial writes inside a failed chunk. The control writes2B
then errors: known bytes2, complete chunks0, incomplete file retained/closed.
No refund or invented successful stream occurs.

Representation completion is not source qualification, fsync success or image
readiness: storage completion and source/image/guest proofs remain separate.
Receipts keep source_identity_qualified/image_qualified/launch_qualified false.
Ceilings apply this admitted output, not filesystem metadata, physical-volume
capacity, lifetime memory/CPU or unrelated data. Cooperative timing is not hard
realtime or process-tree accounting; actual conversion uses outer explicit
monitored guards next.

## Independent native public-reader fixture

`scripts/probe_harness_newc_stream.py` emits four fixed synthetic entries into a
private600 file: directory root,21B regular payload, known hardlink and guest-
absolute symlink. Fixture620B, allocated file blocks4096B, reserved maximum4096B.
Four fixed public commands run from private repository-local directories with
at most16KiB combined pipes,5s deadlines and owned group signals before reaping:
version, names, numeric verbose metadata, and regular body to stdout.
The [public BSD tar interface](https://man.freebsd.org/cgi/man.cgi?query=tar&sektion=1&format=html)
reads cpio, lists it and permits body output to stdout; no file extraction onto
the host occurs. OS executable/libraries/Python are necessary trusted read-only
external inputs, not another repository's implementation/build interface.

Actual reader is OS bsdtar3.5.3/libarchive3.7.4 (zlib1.2.12,lzma5.4.3,bz21.0.8).
The first guessed libarchive version made the judge refuse despite all format
markers passing; fix from the observed public version output, retain first
receipt. Native numeric listing confirms root mode0750/nlink2/uid12/gid34;
file and alias mode0640/nlink2 and matching ownership, alias link to file;
symlink0777/nlink1,target /file. Names exactly match the four-entry plan and
regular body bytes/hash match the fixed synthetic input. All commands finish
and direct results are consumed; final stderr0. This is native local public
recognition, not Linux kernel extraction or prepared guest qualification.

## Falsification, corrections and durability

Nine new and retained tar/path/census/gzip/prepared/private/profile/runtime/
monitored/metric/owned controls pass101 tests, zero fail/skip. Independently
inspected published field positions/body/name NUL/alignment catch the initial
trailer bug: TRAILER!!! is10B plus NUL, namesize11; aligned trailer124B. Remove
the wrong hard-coded10 and derive the field from encoded name. Tools measure
this length before correction; failed controls and
`target/peer_harness_newc_stream_trailer_length.json` are retained. A native
independent reader then verifies the corrected format rather than echoing it.

Controls cover unsigned primitives/bounds, group inode/link fields, literal
symlinks, exact versus explicit floored time, duplicate/topology/unknown targets,
exact encoded reservation and empty trailer, incomplete/oversized bodies,
wrong output, cancellation/expiry, real partial write and permanent poisoned
state. Strict native-judge mutations reject missing markers, boolean counts,
unknown reader, wrong payload hash, null/partial encoded extents and fabricated
image/source/summary qualification.

Retained SSD evidence:
`target/peer_harness_newc_stream_affected_controls_final.log`;
`target/peer_harness_newc_stream_native_final.json`, stderr0;
private producer
`target/harness-gateway-probes/newc-stream/da87f98fc78a497ebd6da824656984dd/receipt.json`
and fixture/public stdout captures. Separate held private-store read re-derives
producer/report equality and final strict judge. Actual pinned tar-to-newc
conversion has its own next leaf; no actual archive/image/VM/provider or other-
host production certification follows from a synthetic representation proof.
