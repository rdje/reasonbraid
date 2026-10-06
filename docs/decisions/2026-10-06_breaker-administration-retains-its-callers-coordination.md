---
answers:
  - How do breaker arm and reset retain a foreign administrator's lifetime?
  - Does same-tenant breaker administration keep the Exclusive guard?
  - Which breaker refusals carry an authorization receipt?
  - Does principal routing extend the breaker operation deadline?
---
# Breaker administration retains its caller's coordination

- **Type:** bounded implementation and native qualification
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.20.5.3`
- **Work unit:** `REASONBRAID-REPAIR-0746`
- **Date:** 2026-10-06
- **Original source:** `51016f57762adedc9ae50a50828c9fd685f27b0f`
- **Original qualified defect:** `docs/decisions/2026-10-06_revocation-and-breakers-need-their-foreign-administrators-lifetime.md`

## Complete writer coordination

R0744 qualifies queued and admitted-action retirement races for both public
breaker verbs. The early HTTP router refuses a role already retired when its
request arrives, but that read precedes handler waits. The original writer holds
only target A; the role's trusted A grant can survive its retirement in B.

R0746 applies the R0738/R0745 minimal principal-routing pattern to the shared
arm/reset writer. A Role caller discovers only identity/retirement tenant IDs
under target Shared. The final transaction acquires sorted complete scopes:
target Exclusive, each distinct foreign principal scope Shared. Coincident
scopes retain Exclusive. Human callers acquire the original direct Exclusive
guard, without an intervening Shared discovery context.

Under those retained guards, the writer rereads the route, rejects a changed
enrollment or uncovered scope, checks role retirement, then samples database
time and performs the original TenantAdmin admission. Guards remain through
breaker row selection, mutation, final effect and commit. Routing and the final
write share one 15-second operation budget, including pool acquisition and
commit acknowledgement. Remaining lock/statement limits stay within 5/10 seconds
and the remaining total. No automatic retry or authority upgrade is introduced.

## Outcomes and compatibility

Private `BreakerError` carries a retired caller, changed routing or the canonical
transaction error. Retirement returns the existing 403 unauthorized response;
changed routing returns 409 invalid_transition with inspect-before-retry wording.
Both abort before admission, without a fabricated authorization receipt or effect.
Storage, deadline and commit-outcome-unconfirmed mappings remain canonical; a
lost commit acknowledgement is not evidence of rollback or permission to retry.

The original body from post-guard database time through admission, selection,
arm/reset helpers and final effect is byte-exact: 7482 bytes, SHA256
`0b44885fb0b299304cbc3b89d611f9406dddbb96671e2b915184b670d44403e2`.
Admitted outcomes retain their real authorization receipt and established wire
bodies. Neither verb advances the revocation epoch or invents a caller reason.

- Arm of an absent latch, changed threshold or tripped latch records `applied`.
- Repeating the same threshold on an untripped latch records `no_op` and changes
  no row column. The original `armed_at` is preserved on updates.
- An empty threshold returns 400 invalid_command and records a refused effect;
  a named dimension at zero remains valid.
- Reset of a tripped latch applies. An untripped latch returns 409 with `no_op`;
  an absent latch returns the same wire answer with refused/invalid_transition.
- Ordinary authority denial commits its denied admission without an effect.

The target stays Exclusive because absence-sensitive classification cannot be
covered by a breaker row lock, and reservation transactions evaluate the latch
under target Shared. Principal coordination adds the caller's lifetime fence.
It does not change the reservation/trip path or introduce another effect kind.

## Matched ordinary controls

Eight breaker controls from immutable R0744 are promoted into
`crates/reasonbraid-server/tests/support/admin_breaker_retirement.rs`. Public
Human-owned A/B enrollment and the trusted finite A TenantAdmin grant to B's
actual role establish the premise. B retirement uses the public HTTP route;
the selected A source is observed separately from B's local grant.

The canonical target holder reports its own backend, and scoped triggers hold
only A's named breaker effect INSERT. Actual PostgreSQL blocker edges and
independent committed during/after snapshots distinguish queued retirement-first
from earlier admitted-action order. HTTP jobs, holders and triggers are consumed
before assertions. Fresh/queued refusals require no receipt, admission, effect,
target change or A epoch increment. Earlier actions require an actual B Exclusive
wait, unfinished/invisible B retirement while A is held, then linked applied A
evidence and successful B retirement after release.

Two additional controls exercise same-tenant arm/reset final Exclusive waits
behind Shared holders, and a foreign caller's empty/zero/repeated thresholds and
both idle-reset audit outcomes. Actual receipt IDs select admissions/effects;
record ordering is not treated as request ordering. Existing ordinary controls
retain rollback/evidence failure, target privacy, source expiry/revocation,
threshold/rearm/reset/epoch and transaction uncertainty coverage.

## Verification and custody

Frozen candidate v1 contains 366 explicit own source/build/test/schema/runner
inputs. All 365 originals come from named 51016f57 and remain exact in their bank;
all 13 immutable historical producers remain exact. Final re-verification binds
the repaired bank and current inputs before raw interpretation. This custody
does not claim complete transitive compiler/toolchain identity.

Required PostgreSQL 14316 consumes 0: **192 passed**, zero failed/ignored/filtered.
Eight suites: administrative_effects46, retirement34, authority22, authority_transaction16, command_api46, command_ordering7, mcp_write7, budget14. All 46 administrative-effect tests pass, including
the ten new breaker controls. Independent named-start/ok counts agree with each
summary. Full 419777-byte outer and all eight command logs are pinned and their
complete replays agree byte-for-byte. All summaries and bounded matched-control
readbacks are inspected; no full-reading claim covers every large debug dump.

Strict all-target Clippy 50293 consumes 0 with -D warnings; complete 393B raw is
read/pinned,46m38s includes build-lock waits. All 29 observed strict IDs/group52725
are absent. Required-access library 65037 consumes 0:293 passed/zero failed/four
unchanged default ignores/zero filters/45.31s runtime. Complete24557B/305lines
raw is read/pinned,28m08s includes lock waits. Independent 293+4 named lines agree;
all 19 original failed names now pass. Frozen formatting88705 consumes 0.

The first library 26852 consumes 101:274 passed/19 failed/four unchanged ignores.
Its full 32396B raw is preserved/read; every failure is PermissionDenied/errno1
at an ephemeral localhost fixture bind. Reviewed fixture source and independent
restricted-denial/required-access-success bind controls root the access
prerequisite. Identical frozen source and command pass with required fixture
access; no source/compiler/test-option change or hidden failing test. Four
observed first-run IDs/group are absent. Two observed second-run IDs/group25370
are absent; its executable was not sampled, so consumed exit/Cargo child reaping
and final handoff provide remaining custody.

Own saved running receipts bind postgres96642's exact data argv, ancestry and
workspace/port. The successful public runner removes its cluster and final
receipt. Independent closure covers 31 observed owned IDs/17 groups;
59828 refuses 61, workspace/postmaster.pid absent. This is observed custody,
not a complete sampled process-population claim. Full source/raw/receipts/native
master: `target/peer_admin_breaker_repair_proof.json`.

The optional one-second compiler sample completes collection but not symbol
processing. Its verified group is stopped; actual96075 consumes 143, both observed
IDs/group are absent, no report exists and full diagnostic is pinned. This
identifies no stack, blocked file or whole-delay cause. Existing P2 `.16` owns
native delays; no required verifier was cancelled. Generic transaction controls
cover deferred commit failure and commit uncertainty; no breaker-specific
lost-ack injection is claimed.

The original R0744 failed observations and exact 23594-byte producer remain
historical. R0745 revocation qualification is unchanged. Other administrative
families and ordinary command writers retain their separate owners; no blanket
privileged-writer or arbitrary-routing-mutation guarantee follows here.
