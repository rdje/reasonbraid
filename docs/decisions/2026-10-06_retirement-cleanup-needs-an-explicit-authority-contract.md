---
answers:
  - Why can a self-retiring administrator leave invitations and seats unsettled?
  - Does a historical retirement admission currently authorize later cleanup?
  - Which retirement cleanup policy needs an owner decision before repair?
---
# Retirement cleanup needs an explicit authority contract

- **Type:** source-bound contract review and proposal
- **Status:** Option A accepted by the owner on 2026-10-06; implemented and qualified by R0743
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.20.4.2.1`; implementation `.20.4.2.2` (P1)
- **Work unit:** `REASONBRAID-REPAIR-0742`
- **Date:** 2026-10-06
- **Named source:** `b856f5ecb25eff5b1a29f90b070f65d4aa1e3f3a`

## The decision identified at R0742

The accepted retirement contract requires open-thread invitations and seats to
be removed, through the shared thread command path and authored by the retiring
administrator. It also permanently removes that role's authority and refuses
it as a principal. The accepted ordinary participant-removal contract requires
fresh TenantAdmin authorization; a historical allowance is not a new grant.
ROADMAP §4.5 says revocation preserves historical proofs but prevents future
actions. These requirements do not specify a restricted authority mechanism
for cleanup after the administrative commit.

There is a concrete conflict when the administrator retires itself: its grant
is revoked by the first commit, before the current cleanup commands ask for
fresh admission. R0741 observes retirement200/removes0, two denied keys and
unchanged invitation/seat. A different eligible Human's retry409 also leaves
both unchanged. Choosing how that cleanup obtains authority changes the
meaning of an action after revocation; it is not a lock-order or hash-only fix.

## Exact current source and falsifier

The following reads bind this review to the named source:

- `crates/reasonbraid-server/src/authority/role_admin.rs` admits TenantAdmin,
  writes `role_retirements`, revokes the role's tenant-bound grants and records
  the applied effect in one guarded administrative commit. An already-retired
  retry has a new admission/no-op effect; it does not replace the original row.
- `migrations/0125_role_retirements.sql` binds that immutable retirement to its
  tenant/role and original authorization record. `migrations/0058_administrative_effects.sql`
  separately records the applied outcome. Permission to ask and actual
  application are distinct facts; an allowance alone is insufficient.
- `api::retire_role` calls `settle_retired_threads` only after that commit.
  Settlement constructs fresh TenantAdmin requests for the original caller;
  `run_thread_command` uses its ordinary claim/authorize/prepare/apply path.
  The reviewed path accepts no retirement-cause authorization mode.
- `threads::prepare_thread_command` applies an ordinary participant removal
  only to an open, tenant-bound thread with an invited/accepted participant,
  records the actor and locks the projection through the shared write path.
- `agg::claim_in_tx` binds a key to the request hash. `api::request_hash` includes
  the principal, whereas the legacy settlement key binds role/thread. A new
  actor cannot reinterpret that committed denial under the same key.

The competing interpretation is that the old retirement admission already
permits the existing removal commands. The actual self-retirement denial,
current fresh-admission constructor and accepted participant-removal record
refute that interpretation for the current path. The retirement row is a
usable causal anchor for a *new, explicitly defined* internal mode; its foreign
keys do not establish that such a mode already exists.

Canonical constraints:
`docs/decisions/2026-10-02_gone-is-a-retired-role-declared-by-its-tenant.md`
(decisions 3, 5 and 7),
`docs/decisions/2026-09-10_participant-removal-authority.md`, and ROADMAP
§§4.2–4.5/9.2. The historical runtime evidence and immutable producer remain in
`docs/decisions/2026-10-06_retirement-settlement-re-admits-a-retired-administrator.md`.
No new runtime result is claimed here.

## Option A — a restricted consequence of committed retirement (recommended)

Define the removal as completion of the admitted retirement operation. The
server finishes it from the permanent retirement proof even if the original
administrator later loses authority or retires itself. The retired role still
cannot submit or obtain admission for any new action.

The proposed implementation contract is bounded:

1. An internal, typed cleanup intent must load the original retirement in its
   tenant, its allowed TenantAdmin admission and its matching **applied**
   role-retire effect. A no-op, denied admission or arbitrary historical proof
   cannot create that intent. Recover the original audit actor from that proof.
2. It permits only removing **that retired role**, from **that tenant's open
   threads** where it remains invited/accepted. It grants no other operation,
   recipient, tenant, grant or provider authority. Validate the causal binding
   inside each guarded thread transaction, through the shared domain/write path.
3. Each event must distinguish its retirement cause and original actor from a
   new caller admission. Never fabricate a fresh allowed record for a retired
   actor. Recovery requests retain their own real admission/no-op effect.
4. Use a new internal intent/key namespace bound to the original retirement
   record and thread, independent of the retrying administrator. Preserve every
   legacy key, hash, result and event verbatim. Previously denied legacy keys
   remain denials; the new causal intent can finish still-pending participation.
   Qualify namespace isolation from externally supplied command keys.
5. Keep the administrative commit and per-thread commits separate. A later
   failure leaves retirement permanent. An eligible administrator can trigger
   recovery; a storage failure must preserve the real retirement receipt and
   report incomplete cleanup accurately. Closed/already-settled threads remain
   governed by ordinary domain checks. Define pass/removal/replay counts explicitly.

This option changes the foreign baseline's *future* expectation: B's retirement
may finish during causal cleanup, and cleanup can finish afterward, because it
is no longer a fresh action admitted to B's retired role. The immutable original
failure and its source remain unchanged. New matched controls must prove causal
limits and absence of fresh retired-principal admissions. Ordinary fresh
commands still require complete caller guards/liveness; the wider command census
remains owned by `.20.9`, with no global repair claim from this proposal.

## Option B — every removal remains a fresh administrator action

Retain fresh TenantAdmin admission for each removal, with complete principal
coordination and fresh retirement checks. Earlier admitted commands hold that
coordination through commit; queued commands from retired callers are refused.
A different eligible administrator can make fresh recovery intents under new
keys, without rewriting historical denied results.

This means self-retirement or later caller revocation can leave cleanup pending;
completion then requires another eligible administrator. The response/book must
state that result and the contract must narrow the accepted promise of automatic
settlement. It cannot claim the self-retirement completion assertion is repaired
merely because the initial retirement is durable.

## Implementation gate and continuity

At R0742, the owner choice blocked production repair. The owner accepted A on
2026-10-06 (see below). This accepts the restricted consequence contract without
turning a historical authorization record into current permission. The original
review implemented neither option; implementation remains separately owned.

After the choice: qualify the selected behavior with ordinary matched and
negative controls, including actual invitations/seats, live/fresh/queued/earlier
foreign callers, self-retirement, legacy denied-key recovery, original attribution,
wrong/missing/denied cause, cross-tenant refusal, duplicate delivery and uncertain
post-commit error/receipt behavior. Preserve the original immutable producer,
run focused adjacent PostgreSQL/strict/library/formatting checks, and synchronize
book/live/canonical records before the implementation commit.

Review custody: `target/peer_admin_settlement_contract_proof.json` names and
hashes the explicit source/contract inputs copied from the named commit. This is
source-bound design evidence, not complete compiler identity or executable
qualification. The committed sources, records and R0741 producer make the review
retrievable from a fresh session. No production source changes in R0742.

## Owner acceptance — 2026-10-06

The director replied **"Let's follow your recommendation"** to the committed
R0742 proposal, accepting **Option A**. `REASONBRAID-DOC-0281`, owned by
`PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.1`, records this before production changes.
The decision blocker is resolved. Implementation and runtime qualification are
`.20.4.2.2.2`; acceptance does not claim the original failures are already fixed.

Cleanup completes the committed retirement as a server obligation, not a new
action of the retired caller. Its evidence must bind the original allowed
TenantAdmin admission, applied retirement effect, tenant, retired role and
original actor. It permits only that role's removal from its own tenant's open
threads through the shared domain/write path. Preserve historical keys/results;
use an isolated internal causal intent for recovery. Public caller admission
and new commands remain governed by the existing fresh authority rules.

The per-thread commit and initial administrative commit remain separate.
Incomplete cleanup must be reported with the real retirement receipt; no
rollback or completed-cleanup claim follows from an uncertain later write.
The foreign race controls now qualify completion of a committed consequence
and absence of fresh retired-principal admissions, not a new action by a
retired administrator. Original R0741 producer/results remain immutable.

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
