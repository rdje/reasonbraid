---
answers:
  - Which dependent protected-source owners also needed claim-before-close?
  - Can credential pipe construction retry a writer whose descriptor was already released?
  - How does image cleanup preserve sibling resources and multiple close failures?
---
# Dependent source close custody and error draining

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.2.1; REASONBRAID-REPAIR-0857. Priority: P1
source integrity before capsule implementation.

Context: cleanf1437884/R0856 fixes HeldBytes/Directory. Relevant dependency
inspection (scoped rg os.close(self.) in owned scripts,2f72b9) identifies the same
ordering in CredentialLease, CredentialStdin, PinnedAsset, PreparedSource,
Executable and Images disk slots. CredentialStdin construction also explicitly
closes its local writer before clearing the finally cleanup integer. This is a
named dependency repair, not a claim that every repository closer was audited.

Reproduction: actual small private files/fd slots in the concrete close classes,
with no runtime/VM constructor qualification. Native close releases the owned
fd, another private file immediately reuses that number, then EIO is reported.
Repeated/context close invalidates the unrelated fd. Baseline2d313f native1/full:
six owner subcase errors plus one credential-stdin constructor error. The ctor
uses a synthetic CredentialLease header, actual pipe and released-writer reuse;
no key read/query/provider/VM. Raw/result:
 target/source_descriptor_family_2026-10-27/baseline-1.

Decision: each named owner claims fd=-1 before native close; credential owner
closed state and cached value are consumed first. Constructor claims the writer
before explicit close so its finally block cannot retry that integer. Images
claims both disk slots once and drains each plus its existing source ExitStack
even when a close reports failure. One failure propagates unchanged; multiple
failures are preserved in a BaseExceptionGroup, including original exception
objects. No raw-fd retry, reopen, copied owner or cleanup/budget inference.
Original __exit__ pending-child cleanup prelude/order remains unchanged.

Focused python3 -B -m unittest discover -s scripts/tests -p
 test_harness_descriptor_family_close.py: initial corrected d1094f exit0/full,
2tests0.012s. Added multiple-error control d51d12 native1/full,2pass/1error:
initial drain implementation retained only the first disk failure. Preserve
all errors; unchanged finalb92be0 exit0/full,3tests0.010s. It preserves unrelated
file bytes across all six concrete owners, drains image siblings/stack after the
first reported error, never retries ctor writer, and preserves both disk EIO
objects plus the stack failure. Raw/results in
 target/source_descriptor_family_2026-10-27/final-1, group-baseline-1 and final-2.

Relevant existing lifetime bank: python3 -B -m unittest discover -s scripts/tests
 -p test_harness_guest_cleanup.py a2c713 exit0/full,4tests0.017s; raw/result
 target/source_descriptor_family_2026-10-27/cleanup-1. Actual small image files/
descriptors with injected original reaper prove resources stay held through
interrupted pending cleanup, original query-pending owner is consumed once,
reaped uncertainty does not retry a child, and ordinary original error remains.
This bank ran after close-order changes; later aggregation changes only the
multiple-close-error branch, not pending cleanup ordering. No repeated unchanged
collection or actual VM/native qualification. All scoped resources drain.

Book/live/task/INDEX/pointer sync; README commands/product wire/SDK/schema/macros
unchanged. Scoped fd/exception ownership fact promoted, no general lesson.
Capsule implementation2 remains next under the recorded native plan. Actual
Node bridge/fresh hold/producer/VM/native4.4 and full CI/fresh API38.3 remain
separate. Resource-consumed markers still prove no native cleanup, usage,
process-tree termination or budget release.
