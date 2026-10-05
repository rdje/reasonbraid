---
answers:
  - How do concurrent recruitment opens enforce the global actor cap across tenants?
  - What lock order preserves both the global initiator and tenant fan-out limits?
  - Can distinct actors open calls concurrently in different tenants?
---
# Call opens serialize the global actor before the tenant

- Date: 2026-10-05
- Work unit: REASONBRAID-REPAIR-0732
- Owner: `PEER-COLLAB.4.3.2.2.2.3.14.4.2`
- Status: qualified repair; clean per-leaf commit follows final documentation gates.
- Qualification crosses into 2026-10-06 in Europe/Paris; raw timestamps use UTC.
- Base: `7c226621dd1af3cc74f029453327e17095e52826` (R0731).
- Requirements: ROADMAP10.5/10.7/6.6/8.3, ADR015/026; recruitment cap and complete-open contract.

## Context

The [qualified baseline](docs/decisions/2026-10-05_global-actor-cap-escapes-across-call-tenants.md)
shows one enrolled human, legitimately authorized through the public trusted
grant service in two tenants, opening two calls concurrently from three global
open calls. Both return200, leaving five under the existing initiator cap of
four. PostgreSQL observes both requests at held call INSERTs. Sequential
cross-tenant allowance and distinct-actor positives pass. The tenant-only lock
protects a narrower set than the global actor count; one enrollment tenant does
not restrict where a principal can receive grants or host calls.

## Decision

`crates/reasonbraid-server/src/recruitment.rs::serialize_opens` takes two
transaction-scoped advisory locks in one consistent order: canonical global
actor first, target tenant second. The actor has separate class0x5EC6; the
existing tenant class0x5EC5 is retained. Each request takes one key of each
class. A hash collision can cause additional waiting, without weakening the
counted limits. Opens by different actors in different tenants need neither
of each other's keys. A common actor coordinates across tenants; a common
tenant coordinates across actors. Taking actor then tenant consistently avoids
an inverted lock-order cycle between opens; this is not a claim that every
possible database deadlock is eliminated.

The private core in `crates/reasonbraid-server/src/api/recruitment_open.rs`
derives the same stable actor handle previously used for counting and passes
it to serialization. Complete sorted Shared target/principal/current partner
guards still precede either advisory lock. Fresh principal binding, retirement,
invitation, own RLS/projection/audience and scope checks follow the waits.
Both contexts and both locks remain inside the canonical remaining15s wall
budget with5s lock and10s statement ceilings. Commit uncertainty is preserved.

Counts remain target tenant8 and global stable actor4, over status=open. No
schema, count predicate, cap value, public export or automatic retry changes.
Applicable invitation admission and a cap refusal still commit together on the
final connection; storage errors and post-write uncovered routing still escape
to the whole transaction owner. The refusal records the requesting principal,
control name, numeric limit and canonical target thread, as before.

For example, if Alice has two open calls in A and one in B, an A request that
already holds her actor lock can consume her fourth slot. A concurrent B
request waits on that actor lock before counting; after A commits it observes
four and answers429 storm_control with one stored refusal. Bob opening in a
separate tenant has a different actor/tenant pair and can reach his INSERT
while Alice's INSERT is held. Two actors in the same tenant still share the
tenant lock and cannot both consume its last slot.

## Qualification

The actual profiles suite passes183/183, with zero failures, ignores, filters
or compiler warnings and98.19s runtime. All179 prior ordinary controls pass.
Ordinary profiles retain the three baseline
controls and add one distinct-actor/distinct-tenant held-INSERT control. The
same-actor control now requires the first backend at INSERT and the second
at the first request's advisory lock, then200/429 and exact call/offer/
admission/refusal counts. Sequential and concurrent refusals check actual
principal/control/limit/target fields. Fixture holders and HTTP tasks are
released and consumed before desired assertions.

The same-actor witness starts with A(3,2,2,2,0,0) and B(3,1,1,1,0,0).
Holder66301 blocks first backend66305 at the actual call INSERT; second66500
waits at pg_advisory_xact_lock, blocked only by first66305. Both requests remain
held. After release and consumption, first200/one offer and second429 leave
A(4,3,3,3,0,0) and B(4,1,1,2,0,1): four global calls/four offers/five allowed
invitations/zero denials/one refusal. Stored refusal fields pass their assertions.
In the unrelated-actor case, holder66512 blocks actual INSERT backends66516 and
66700; the second is also softly queued behind the first at the fixture hold.
Both requests remain held, then succeed200/200, each with one own call/offer/
allowed invitation and no denial/refusal. Their coordination keys do not block
one another before INSERT. Sequential grant selection and separate allowances
also pass.

Full profile command log is copied/pinned before interpretation:
`target/peer_recruitment_actor_cap_repair_profiles_saved.log`,68140B,
SHA-256 `2eee9790b771df62d184a1ca1772c09eebc88207780dacf4a6173b03e492dd4c`.
All337 frozen inputs and eight historical producers match at that boundary.
Native profile PID51093 was directly observed under Cargo99975. The full
supervised run consumes0:183 profiles plus86 freshly executed adjacent controls
(cards12, federation6, mcp_write7, retirement8, authority22,
authority_transaction16, authority_issuance14, rls1),269 passes total with zero
failures, ignores, filters or compiler warnings. This is fresh qualification,
without source-identical reuse from the earlier R0730 run.

Full outer output80618B is copied/pinned before interpretation as
`target/peer_recruitment_actor_cap_repair_pg_1_saved.log`, SHA-256
`a34d8b1c88375e97b01b95f6dc310bd448d91d82a628fad5fc3a2a87e3535cf2`.
All337 frozen inputs and eight prior producers match. Supervised success stops
and removes `target/pg-tests/run-26_qkvfq`. Observed native identities,
descendants and groups have no residue;53945 refuses with61, the cluster and
postmaster.pid are absent. `target/peer_recruitment_actor_cap_repair_absence.json`
records the scoped proof. Other suite PIDs were not individually observed;
the public runner's consumed per-command group cleanup supplies that boundary.
The separately running lint check was excluded from this scoped PG absence proof.

Evidence master: `target/peer_recruitment_actor_cap_repair_proof.json`.
The final run freezes337 declared inputs before execution:333 original scoped
inputs plus the ordinary fixture and three environment/supervision producers.
This is a declared bank, not a complete transitive-core dependency claim.
All eight historical replay producers remain immutable. Profiles and eight
adjacent PostgreSQL suites run under the public supervised repository-local
runner. Full raw capture, input verification, native teardown, strict all-target
server lint, library verification, formatting and rendered book checks precede
signoff. Strict all-target server lint consumes0. The first session became unavailable
after its finished-success log; the identical frozen command was repeated and
its exit0 consumed, without inventing the first exit receipt. Both full logs
are retained. Focused server library verification consumes0:293 pass, four
declared default ignores, zero failures/filters/compiler warnings,44.40s runtime
after8m10s build. Ignores are three manual schema writers (read, node channel,
command) and the environment-driven Git probe. Completion first appeared in a
progress tail; the complete log was then pinned and all337/eight inputs verified
before detailed interpretation, without a before-first-look archival claim.
`target/peer_recruitment_actor_cap_repair_library_saved.log` is the full retained
library output24611B has SHA-256
`c4732dd17dfdad60c134cf11eb12eeaa216b0c70ac6d4d2b1a29cc6217f9c9ec`.
Final book/pages/check/paths/links/runway and staged pointer checks consume0.
Staged admission census consumes0:140 routes/73 mutating, every full row exact
HEAD, open remains guarded transaction. Shared-write/read/fixture census
checks consume0 without baseline changes. Doctrine commit and native handoff follow.

## Consequences

The ordinary regression suite watches global cross-tenant coordination,
typed refusal durability and unrelated-actor independence. The immutable R0731
patch and named base preserve the actual negative; this repair does not rewrite
that producer or its history. Closing-principal retirement remains the next
separate P1 owner, `PEER-COLLAB.4.3.2.2.2.3.18`. Legacy stored identifier aliases
remain P2 `PEER-COLLAB.4.3.2.2.2.3.14.5` before live rollout.

Standing category cells and G6/G7/G8 do not advance from this focused repair.

## Documentation closure — 2026-10-06

The live records, qualification review, recruitment book, baseline resolution
and artifact producer notes retain the historical negative and state the
current qualification. CHANGELOG rotation75 retires14 entries/keeps117;
all retired bodies match the named Git predecessor and reconstruction matches
the exact96056B pre-cut file. The initial default-owner invocation was restored
and rerun with this repair's leaf before publication. A premature runway check
read pre-cut bytes; sequential post-rotation verification passes. Thresholds
are unchanged. Final gates and their receipts are retained in the evidence master.
