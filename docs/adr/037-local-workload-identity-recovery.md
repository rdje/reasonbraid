# ADR-037 — Local workload identity recovery without replacing the DER contract

- **Status:** `proposed` — engineering repair selected for the bounded
  `PEER-COLLAB.4.2.2.2` experiment; recovery is not built or qualified yet.
- **Date:** `2026-10-03`
- **Leaf:** `PEER-COLLAB.4.2.2.1`
- **Requirements:** `ROADMAP.md` §16.2 (rotation), §17.4 (durable reconnect),
  §17.6 (expand/migrate/contract), §17.7 (kill points), §21 (migration and ADR).
- **Accountable final architecture sign-off:** Richard DJE, per
  `docs/decisions/2026-09-06_accountable-owners.md`. This proposal records an
  implementation experiment, not that sign-off or a release/security gate.

## Context

Enrollment and rotation store `cert.der` and `key.der` beside the journal.
`REPAIR-0679` protects each replacement, but publishes them by two renames.
The previous reader loads those files independently, parses only the private
key and attempts a signed handshake even when the stored certificate and key
do not match. An interrupted publication can therefore strand a node until
operator recovery. Reader privacy also needs qualification: protected writes
do not establish that an existing legacy file is safe to load.

The wire window in ADR-036 is separate from this local storage contract. This
repair changes neither channel version 6 nor its certificate proof. The
published release rollback rehearsal currently measures the SQLite journal
window, with one already coherent synthetic pair. It does not kill identity
publication or recover a torn pair (`scripts/rehearse_rollback.py --node`).

## Options

1. **Rename both files.** Small, but the confirmed interruption remains.
2. **Atomic authoritative bundle or generation pointer.** One selection can
   choose a coherent pair, but the previous reader does not know it. Retaining
   the DER files as secondary exports still requires rollback preparation.
3. **A durable redo record around the existing DER files.** A bounded private
   record holds the complete new pair until both final files are durable.
   The new reader completes an interrupted update before reading either file.
   The previous reader continues to use the original filenames after offline
   preparation. This is the selected experiment.
4. **Put identity in SQLite.** A transaction would hold the pair, but rotation's
   synchronous callback and startup-before-journal identity loading would need
   a wider lifecycle change. It still needs the legacy export for rollback.

## Evidence

`python3 -B scripts/project_env.py python3 -B scripts/probe_identity_pair.py`
against the `6939d38a` binary produced
`target/identity-pair-probe/1fdd9d9a-bac3-4a3d-b536-775233d19eb4/report.json`:
both coherent synthetic pairs verify, the interrupted pair does not, and the
real node reader attempts `/v1/nodes/handshake` with it. The publisher is a
**constructed reproduction of the two native renames**, killed after the
certificate rename; it is not production-writer fault injection. The
verification signs with the stored private key and checks against the stored
certificate's public key. No provider runs or live credential is used.

Two tracked Python controls re-derive the positive/negative signature legs and
require positive transport evidence rather than treating any failure as a
loaded identity (`scripts/tests/test_identity_pair_probe.py`). A native macOS
directory-descriptor probe also established that independent opens contend
under an exclusive advisory lock and acquire after release
(`target/peer_identity_directory_lock_probe.json`). Linux and implementation
kill points still need the next experiment; no power-loss or network-filesystem
qualification is claimed.

## Choice

Keep `cert.der` and `key.der`. Add the private, bounded, versioned redo record
`.rb-identity-pending` and serialize cooperating readers/writers on the held
directory descriptor. The new reader recovers that record before loading the
DER pair. Supply an offline recovery command for preparing previous-binary
rollback. These are requirements for the experiment, not shipped behavior.

### Record and publication

The record contains only an eight-byte magic/version (`RBID` followed by the
big-endian version 1), two big-endian `u32` lengths, certificate DER and private
key DER. Each component is nonempty and at most 65,536 bytes. The reader checks
the total bound before allocation, exact lengths, supported version and no
trailing bytes. This is a local format, not a new channel vocabulary.

Under the directory lock, the writer:

1. Establishes the private directory/file profile and recovers any previous
   valid pending record; an unsafe, unsupported or corrupt record refuses.
2. Creates and syncs an exclusive private staged record, renames it to the
   fixed pending name and syncs the directory. No final file changes before
   this durable intent.
3. Creates and syncs both private DER replacements from that complete record,
   preflights both destinations and replaces the two final names.
4. Syncs the directory before unlinking the pending record, then syncs again.
   Successful return means the pair is complete and the record retired.

| Interruption | Required restart result |
| --- | --- |
| Before the pending name becomes durable | Existing coherent pair remains; on first enrollment, no identity yet |
| Pending record durable, before either final rename | Recover the complete new pair |
| Between final renames or before their directory sync | Recover the complete new pair |
| Both finals durable, before record retirement | Idempotently recover the same new pair |
| After record retirement | Read the complete final pair |

An error after publication may mean a complete pending record exists; it never
means retry the enrollment request or hide a storage error. Rotation retains
its existing warning/volatile-identity behavior. A subsequent reader must
recover or refuse; it may not silently fall back to older DER files when a
pending record is present. Exclusively created orphan staging files carry no
authority and are not interpreted as pending records.

### Privacy, reading and concurrency

Reuse REPAIR-0679's held, owner-controlled directory, descriptor-relative
operations, private creation and macOS ACL refusal. Read regular, effective-user
owned files without following symlinks, with no group/other permission bits
and no macOS extended ACL. Bound reads even if a file grows. Reject malformed
DER and a certificate/private-key mismatch before a network request; this is
pair coherence, not CA trust, expiry or enrollment authorization.

Use a nonblocking exclusive directory-descriptor advisory lock. Contention or
unsupported locking refuses rather than blocking the asynchronous node on an
unbounded wait. A local macOS/Linux filesystem with the required lock and sync
semantics is the experimental profile. No network-filesystem guarantee or
hostile-same-user confinement is inferred. Earlier binaries do not take the
lock, so concurrent use with them is outside the profile. The public
[Linux](https://man7.org/linux/man-pages/man2/flock.2.html) and
[Darwin](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/flock.2.html)
contracts specify advisory locking; it does not force other readers to cooperate.

## Consequences

No journal migration or wire-version bump is needed. Existing private coherent
DER pairs require no format conversion. Loading unsafe legacy files becomes
an explicit refusal: the operator must secure or replace the files in an
owner-controlled directory; the node does not silently edit operator ACLs.
Protecting old files cannot undo an earlier key disclosure.

A corrupt pending record cannot be ignored or overwritten by routine startup
or enrollment. Preserve it for investigation and use the operator's restore or
re-enrollment procedure. Bounded parsing and matching keys do not authenticate
bytes modified by the same operating-system user.

## Rollback / revisit trigger

Stop every process using this node directory. Run the newer binary's offline
identity-recovery command to complete any pending record and validate the final
pair **before** starting the previous binary. Its exact CLI is supplied by
`.4.2.2.2`, then qualified by `.4.2.2.3`. The current journal rollback window
also still applies. If recovery refuses, roll forward with a repair, or restore
a coherent identity backup; starting the old reader is not recovery.

The previous reader remains supported for the release rollback window with
that preparation. Nothing is contracted here. Revisit if the experiment cannot
establish each interruption invariant, if operators need concurrent earlier
readers, or if the node must support a filesystem without directory locking
and durable rename. An atomic bundle would then need a separately qualified
migration and previous-reader export.
