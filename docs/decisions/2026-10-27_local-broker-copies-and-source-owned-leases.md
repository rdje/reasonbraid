---
answers:
  - Can source inputs survive closure of the broker's local descriptors?
  - What permits closing broker-local Call and Inputs copies?
  - Does local broker close release original source or Node loans?
---
# Local broker copies and source-owned leases

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.4.4.3.1; REASONBRAID-REPAIR-0892.

## Context

Fixed-main integration encounters a distinction the earlier local-close prose
did not make. `HostGuestWorker.cancel_guest()` explicitly permits source loans
to remain active while guest control closes. EOF and terminal notices therefore
cannot establish source cleanup. The Python Call/Inputs, however, own local
file descriptors; SCM_RIGHTS gives the source actual independent descriptors.

The focused control in `scripts/tests/test_harness_guest_source_leases.py`
transfers all eight actual source rights to an isolated receiver before threads.
That receiver opens real protected profile/work/body/CA objects and matches them
against its received capsule. All eight original broker descriptors then close
through normal Call/Inputs cleanup. With the source still alive, the same
received rights and matched inputs remain valid and exact body/CA readbacks pass.
An equal-byte rewrite after local close refuses the original source version.
Checks, native results and limits are recorded once in the owning leaf.

## Decision

Broker-local Call/Inputs copies may close after their actual local I/O has joined
and their original VM child cleanup has finished. This releases no source-owned
descriptor, original Node/process loan, usage fact or budget charge. It requires
neither a source-cleanup inference from EOF nor another cleanup-release protocol.
The local close operations do not delete files; staged files/names must remain
unchanged until their actual consumers finish. Local close never authorizes
artifact deletion, another query, a new deadline or a reconstructed grant.

The actual source capsule and source-side protected input scopes stay held
through their producer cleanup. Original Rust `GuestProducerInput<'turn>` and
`GuestSourceCall<'turn>` retain the original worker/pending loans; source process
finish keeps its exact child until wait succeeds. Guest exclusive finish remains
after those loans end. No transport status substitutes for any of those owners.

This narrows only the conservative *broker-local descriptor* precondition in
the R0850/R0870 exchange records and R0887–R0891 library descriptions. Their
requirements for actual source/VM cleanup and Node custody remain in force for
the owners that hold those resources. Retaining local copies longer remains
valid, including the earlier source-child-wait fixtures.

## Consequences and limits

The fixed coordinator can close its local descriptors after joined local work
without waiting for a source reap it does not own or inventing an EOF release
capability. Source/process/accounting cleanup remains with its original owners.
The book and API docstrings distinguish these lifetimes explicitly.

The controls establish descriptor/input independence on the selected native
runtime, using simulated guest runtime/images and a controlled source. They
perform no key access, runtime query, provider dispatch or VM execution and prove
no original Node creator/admission, source reap from data, or end-to-end native
qualification. Native4.4 and later full CI/fresh API38.3/remote38.4 retain their
existing owners. Fixed-main activation is separate work.
