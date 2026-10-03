---
answers:
  - How does a killed identity publication recover a coherent certificate and key?
  - When may the identity pending record be retired?
  - Does a malformed enrollment response replace the existing identity?
  - What does offline identity recovery validate without starting a provider?
---
# Identity recovery is an ordered redo record

- **Type:** `decision`
- **Date:** `2026-10-03`
- **Status:** `active` — local implementation experiment, not final architecture
  sign-off or release/security qualification.
- **Owner / source:** `PEER-COLLAB.4.2.2.2`, REPAIR-0680; implements the
  `docs/adr/037-local-workload-identity-recovery.md` proposal.

Enrollment and rotation validate a bounded, matching P-256 identity before any
publication. Under a nonblocking advisory lock on the held directory, they
write and sync a private complete `.rb-identity-pending` record before either
DER replacement. Both final names are synced before the record is removed.
The record contains the version-1 header, exact bounded lengths and both DER
values; extra bytes, unsupported versions and malformed material refuse.

The cooperating reader first recovers a valid pending record, then loads
private owner-controlled files and checks that the key matches the certificate.
A corrupt or unsafe record refuses without selecting an older pair. It stays
on disk for investigation; subsequent enrollment also refuses to overwrite it.
The original DER filenames remain the previous reader's interface.

`rb-node --recover-identity --journal target/nodes/alice/node.db` performs this
recovery and validation offline. It creates no journal, provider or connection;
it does not validate CA trust, expiry, revocation or the server's node binding.
Before previous-binary rollback, stop every process using the node directory,
complete this preparation with the newer binary, then start the previous one.
The previous-binary leg is owned by `.4.2.2.3` and is not qualified here.

Local macOS focused evidence: 49 library controls pass (including termination
at six production publication boundaries), 12 public CLI controls pass, and
strict all-targets node lint, formatting and the book pass. The ignored child
helper is invoked explicitly by the controlling termination test. Its hooks
are private to the test executable, not shipped runtime flags. The broader node
suite is still running at this commit; its result must be consumed before the
next leaf. The owning tree records commands and logs.

This qualifies process interruption on the local host. Linux execution follows
at the batch's remote gate; power loss, network filesystems, concurrent earlier
readers and hostile-same-user confinement remain outside this evidence. A
failed rotation persistence still warns and installs the new identity in memory;
startup recovers valid intent or refuses, and an error before intent can leave
the previous identity. Securing legacy files does not undo an earlier disclosure.
