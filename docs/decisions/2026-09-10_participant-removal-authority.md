---
answers:
  - Which authority target does participant removal require?
  - Does tenant-target authorization let removal cross tenant boundaries?
  - Does correcting participant removal also qualify CLI delegation or revocation ordering?
---
# Authorize participant removal against its administrative tenant

- Owner: `SIGNOFF-REPAIR.11.4.3.1.2.8`; REPAIR-0050.
- Evidence: docs/tasks/artifacts/signoff_review/participant-removal-authority.md.

Participant removal retains its existing TenantAdmin action. That action requires
a Tenant target and tenant-wide grant coverage; changing the caller's target is
the bounded correction. Do not weaken the evaluator or invent an implicit
administrative permission for a thread-only grant.

The domain executor still selects and locks the aggregate by tenant and thread ID.
Successful removal records a tenant-target allowance and a thread removal event.
Authority refusal preserves domain effects while recording the denial; a domain
lookup refusal rolls the provisional admission back. The existing idempotency
contract preserves committed denials instead of reinterpreting them after a fix
or authority change; fresh intent uses a new key.

The historical source audit binds the evaluator restriction to d7406e05 and the
older caller mapping/target to d7b76733/35f395d9. Original focused evaluator and
command tests did not cover this invitation lifecycle, so retain their scoped
results and annotate the later compatibility repair in the original task.

At REPAIR-0050, CLI delegated existing-thread verbs still constructed thread-only
scope. The subsequent removal-specific companion correction and real CLI controls
are .2.10; see docs/decisions/2026-09-10_cli-removal-delegation.md. The server's
original direct-request evidence alone does not establish caller compatibility. Broader
consent/depth and authority/revocation ordering remain .3.4/.3.3.4.4. The development
principal-header trust model and the production evaluator are unchanged.

## Explicit retirement consequence — owner accepted 2026-10-06

Ordinary participant-removal commands retain fresh TenantAdmin authorization
and the historical replay contract above. The owner separately accepted a
restricted server consequence of a committed role retirement: only removal of
that retired role in its own tenant, bound to the original allowed admission
and applied effect, retaining original actor and explicit cause. This defines
no implicit permission for an ordinary thread-only grant or retired caller.
Implementation and negative/recovery qualification remain pending in
`PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.2`; preserve legacy keys/results verbatim.
Contract: `docs/decisions/2026-10-06_retirement-cleanup-needs-an-explicit-authority-contract.md`.

## R0743 implementation — 2026-10-06

The owned `.20.4.2.2.2` repair implements the accepted private causal mode. It
loads and rechecks strict original allowed TenantAdmin/applied role-retire
evidence, exact tenant/role/time/reason and retained source-grant actor binding;
uses shared thread preparation/apply; records original attribution and explicit
`retirement_cause`; reserves `retirement-cleanup:{role}:{record}:{thread}`; and
retains real request receipts/counts on incomplete post-commit cleanup. Legacy
keys/results remain unchanged. Fresh ordinary commands retain their admission.

Pre-upgrade public keys can already occupy the new namespace. A conflicting
hash or noncausal replay now fails explicitly as incomplete cleanup, preserving
that historical row; it cannot be silently skipped or credited as a new removal.
This newly identified defect is owned and repaired within R0743. Native focused
PG142 pass/0fail/0ignore/0filter, strict server all-target lint0 with -D warnings,
library293 pass/four unchanged default ignores and fmt0 qualify the bounded mode.
Original14 retirement controls plus20 new controls pass; immutable R0741 history
remains unchanged. Qualification and limits:
`docs/decisions/2026-10-06_retirement-cleanup-is-a-restricted-committed-consequence.md`.
