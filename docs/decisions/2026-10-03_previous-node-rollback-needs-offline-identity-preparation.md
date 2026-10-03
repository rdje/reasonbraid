---
answers:
  - What must an operator do before starting the previous node reader?
  - Is journal rollback evidence also interrupted identity recovery evidence?
  - Does a corrupt pending record permit fallback to an older coherent pair?
  - Why must a synthetic rollback identity be private independently of umask?
---
# Previous node rollback needs offline identity preparation

- **Type:** `decision`
- **Date:** `2026-10-03`
- **Status:** `active` — bounded local implementation qualification, not final
  architecture sign-off or release/security gate promotion.
- **Owner / source:** `PEER-COLLAB.4.2.2.3`, REPAIR-0681; supplements the
  ADR-037 proposal and the ordered-redo implementation record.

Stop every reader/writer of a node directory. Use the newer verified binary's
`--recover-identity --journal <path>` and require exit 0 before starting an
earlier reader. Unsupported or corrupt intent must stay preserved; an earlier
reader's ability to load old DER files is not permission to bypass recovery.
The journal migration window remains a separate rollback requirement.

`scripts/rehearse_identity_rollback.py` constructs the published version-1
framing independently with synthetic matching P-256 pairs. On the local macOS
repository volume, the new `2e04f9bc` executable and retained `6939d38a` reader
pass 13 checks: pending-before-finals, certificate-only and complete-finals
states recover the expected pair, retire intent and sign/verify; normal startup
and offline preparation reach the actual handshake transport boundary.
Offline preparation is repeatable and creates no journal. Unsupported/truncated
intent preserves both intent and the older pair; unsafe modes, redirected keys
and a mixed legacy pair refuse without changing them.

Receipt: `target/peer_identity_rollback_after.json`; retained evidence:
`target/identity-rollback-rehearsal/33ff9f0e-20ae-4cf2-81cc-2976a47a3cfd`.
Previous SHA-256: `1ea573807afa5011441ca350ed455a749d0c8b48ef569dcb4de9c116b2b34d46`;
new SHA-256: `259d6b3bc5988799fae9ccfb50dbea880cd783d1a4e33474c5591215ccea6897`.
These are constructed reader states, separate from REPAIR-0680's six production
writer terminations. Self-signed identities do not establish server enrollment,
CA trust or certificate validity; no provider runs.

The release journal rehearsal had a distinct fixture defect: its documented
direct invocation under `umask 000` created an unsafe directory/files and stopped
at identity loading, while the verdict described journal-stage failure.
The standard project wrapper's `umask 077` masked this dependence. The fixture
now creates a private directory, sets all synthetic material to `0600`, holds
its unanswered loopback endpoint through both readers, and distinguishes
identity refusal from journal refusal. Exact handshake transport evidence also
counts when this host times out rather than immediately refusing a bound
non-listening socket. The repaired direct invocation passes with both readers
past journal (`target/peer_identity_rollback_fixture_final.json`).

Three Python controls independently discriminate a falsely successful reader,
private coherent fixture creation under a child's permissive umask, and stage
classification. Seventeen rehearsal self-tests pass. The broader node suite
pending at REPAIR-0680 was consumed afterward: 139 passed, 0 failed, 3 documented
skips (`target/peer_identity_pair_all.log`). This dated result supplements that
commit's pending record; it does not rewrite its historical verification.

Linux execution follows at the next remote gate. Power loss, network filesystems,
hostile-same-user confinement and concurrent earlier readers remain unqualified.
The operator runbook and node/deployment book pages state the same preparation
and evidence limits.
