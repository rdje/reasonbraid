---
answers:
  - Can an initiator's concurrent calls across authorized tenants exceed its global cap?
  - Why does one enrollment tenant not make tenant-only open serialization sufficient?
  - How is the actual global actor-cap baseline replayed and verified?
---
# A global actor cap escapes across call tenants

- Date: 2026-10-05
- Work unit: REASONBRAID-REPAIR-0731
- Owner: `PEER-COLLAB.4.3.2.2.2.3.14.4.1`
- Status: qualified production defect; immediate P1 repair `.14.4.2` follows a clean commit.
- Base: `73faae41511797d9808ef8158e91d9151d7f8f71` (R0730)
- Requirements: ROADMAP10.5/10.7, ADR015, the book's recruitment cap and complete-open contract.

## Actual result

An enrolled A human can hold a legitimate B ThreadInvite grant issued through
`reasonbraid_server::create_grant`, the published trusted Rust service. B's own
human issues it under B's actual active enrollment boundary, narrowly naming
B's real thread. Actual HTTP opens in A and B use that same A principal. This
qualifies trusted issuance followed by the development HTTP surface; it does
not establish an untrusted HTTP grant-issuance path or live deployment behavior.

Start with three actual open calls for one stable actor: two in A and one in B.
Hold call INSERTs behind a fixture advisory lock. PostgreSQL observes distinct
HTTP backends64174/64207 at actual recruitment_calls INSERTs; both requests stay
held. Holder64172 blocks both, with the second also queued behind the first.
Release the fixture and consume both HTTP jobs before outcome assertions.
Both return200 and each advertises to its one own-tenant subscriber. The stored
result is five global open calls/five offers/five allowed invitations, zero
denied invitations and zero storm refusals. Required last-slot behavior is one
200 and one429, at most four global open calls. The desired assertion fails
exactly on `[200, 200]` versus `[200, 429]`.

Sequential cross-tenant opens pass: three A calls and one B call consume four
allowances. A fifth B attempt returns429 storm_control, commits its second
allowed B invitation and one refusal, and creates no second B call or offer.
Both B admissions name the actual trusted B grant. Distinct actors retain
separate allowances: after A's actor has four calls across A/B, B's own actor
opens another B call200. These are actual controls, not inferred reachability.

The full profiles suite consumes101:181 passes, exactly one desired failure,
zero ignored/filtered/compiler warnings,112.36s runtime after20m10s build. The
179 previously ordinary controls all pass. This is a qualified negative, not
a green production or CI claim. No budget, money, privacy or live attack impact
is inferred from the fan-out count.

## Root cause and relevant history

`crates/reasonbraid-server/src/api/recruitment_open.rs` calls tenant-only
`serialize_opens` before reading the two caps. Its initiator count is
`open_calls_by(conn, None, Some(initiator))`, which omits the tenant predicate.
`crates/reasonbraid-core/src/authority.rs` derives a stable actor from the typed
principal's canonical description; changing the target tenant does not change
that actor. The lock's scope is narrower than the counted set, so A/B requests
can both read three before either inserts.

The relevant history was audited at the actual introductions. PHASE3-0016
`dce634d504cb465301b2f5970bca6b720bdb691d` introduced global initiator4 and tenant8
counts. R0429 `7a7b8f90d19c757ae00eb361871447ee3ace684b` introduced the per-tenant
transaction advisory lock and justified actor coverage through one enrollment
tenant. The [historical decision](docs/decisions/2026-09-23_each-call-transition-is-one-transaction-and-a-late-join-is-refused.md)
is retained with a dated correction. One enrollment tenant does not restrict
which tenants may issue legitimate grants or host that principal's calls.
R0730 preserves the count meaning and explicitly leaves this coordination gap
separate. It does not introduce the global count or tenant-only lock.

## Evidence capture and limits

Master: `target/peer_recruitment_actor_cap_proof.json`. Attempt2 freezes334
declared compiler inputs before execution, including the reviewed core actor
contract. This is a scoped declared bank, not a complete transitive-core claim.
All334 inputs and seven historical replay producers match before interpretation.
Full logs are copied and pinned before reading outcome witnesses:

| Raw capture | Bytes | SHA-256 |
| --- | --- | --- |
| `target/peer_recruitment_actor_cap_pg_2_saved.log` | 67948 | `2190a47a8f97cae638abe9510f08ca4ccbe7e8a867ccf38442385970d766737c` |
| `target/peer_recruitment_actor_cap_command_2_saved.log` | 67687 | `eb0ad0648a50d0033c806d1fddcf0ac463aef1af7e61b3d0c2ea699c46564f23` |

Job28923 is fully consumed. Native runner79481/PG79493/cargo79505/compiler79537,
their observed children and Cargo process group have no residue;64099 refuses
with61 and no postmaster.pid remains. Stopped evidence is protected under
`target/pg-tests/run-lyygow29`; absence is recorded in
`target/peer_recruitment_actor_cap_absence_2.json`. The native test PID was not
individually observed; no invented PID or role is published. Group absence and
the supervised runner's stopped receipt supply that teardown boundary.

Preflight found that the first draft's second wait predicate could select the
first waiter again. Attempt1 was deliberately interrupted, consumed130 and
archived before correction, without test-outcome qualification. Its333 declared
inputs remain exact; core actor contract was additionally pinned against HEAD
after native start, before interpretation. The corrected second observation
excludes the first PID. Full418B/109B interrupted logs remain pinned in the
master; native runner61378/PG61391/cargo61407/compiler61427 are absent,63988
refuses61/no postmaster.pid; `target/pg-tests/run-2qnewzak` stays protected.

A bounded diagnostic sample collects for one second, then symbol processing
exceeds20s. Owned sampler40442 is killed/reaped(-9); native PID/PPID/group census
is empty and no report exists. The full127B diagnostic log is pinned. Compiler
and descendant observations do not establish a stack, file or whole-delay
cause. Existing P2 `.16` retains diagnosis ownership; no security or cache
workaround is introduced.

## Durability and next repair

The generated producer diff is now untracked. Reconstruct the original
three-test fixture from authored R0732 source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_actor_cap_recipe.py target/FRESH-actor-cap/actor.patch
```

The recipe removes later refusal helpers/readbacks and the later independent
concurrency control, restores the original wait predicate and preserved
hand-written order-independent result assertions, and appends the original
registration to R0730 profiles. Trusted grant issuance and all three original
controls survive. With the archive absent it reproduces all 12,319 bytes,
SHA-256 `994c3cde5a9e4369a564eb61d1c812f0cb1c1c13a7da11ed3a9e11d3bc6f7058`,
without context-space normalization. Six standalone operations check complete
source extents and bytes, including module deletion/recreation. The ignored
receipt records revisions, full source/diff fingerprints and native mechanics.
No patch blob or production mutation is used. This new source-only result does
not repeat Rust/PostgreSQL qualification; a fresh native replay needs separately
owned historical build/schema provisioning.

The original worktree's temporary Rust was reversed only after complete raw
capture and native absence proof. All332 original R0730 inputs were exactly
restored and the temporary module removed. Other historical producers retained
their own qualifications. Source-only retrieval instructions are in
`docs/tasks/artifacts/peer-collab/README.md`.

Immediate P1 `.14.4.2` owns global actor serialization in addition to tenant
serialization. Preserve complete authority guards before either lock, a
consistent order, tenant8/global actor4 counts, fresh post-wait authorization,
atomic applicable admission/refusal records, and canonical commit uncertainty.
Promote these controls to the ordinary green suite, qualify unrelated actors
and existing same-tenant cap behavior, run strict lint/library/focused PG and
keep the book/live records aligned. No automatic retry or scope widening.

Actual rendered book/pages generation/check, links/paths/fmt/runway consume0;
full logs are pinned in the master. Commit hooks still precede the clean evidence handoff.
Standing categories and G6/G7/G8 do not advance.

## Resolution update — 2026-10-06

The [actor-first repair](docs/decisions/2026-10-05_call-opens-serialize-the-global-actor-before-the-tenant.md)
retains complete authority guards, then takes canonical global actor and target
tenant transaction locks. The actual repaired race returns200/429/global4;
distinct actors in distinct tenants both reach held INSERTs and succeed200/200.
All183 profiles plus86 freshly executed adjacent controls pass,269 total.
Strict lint consumes0; library293 pass/four declared default ignores with zero
failures/filters/warnings. Clean repair commit follows final documentation gates. The original baseline, named base and immutable12319B replay above
remain historical evidence, with no rewritten outcomes.
