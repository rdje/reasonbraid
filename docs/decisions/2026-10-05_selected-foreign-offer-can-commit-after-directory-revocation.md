---
answers:
  - Can either public directory direction be revoked before an earlier selected foreign offer commits?
  - What do the actual foreign-row pause and writer-first controls establish?
  - Which inputs, producer and teardown qualify the direction-order baseline?
---
# A selected foreign offer can commit after public directory revocation

- Owner: `PEER-COLLAB.4.3.2.2.2.3.14.2.2`.
- Date: 2026-10-05.
- Status: immutable public direction-order baseline qualified; complete open repair remains P1 `.14.3`.
- Work unit: `REASONBRAID-REPAIR-0727`.
- Production base: `e5177a11ff044f3270de1fd690ed6185a35aae40` (R0726).
- Contract: ROADMAP §§4,6.6,10.5/10.7; ADR-015/026; canonical tenant authority transaction order.

## Actual public effects

Two publicly enrolled tenants each publish one matching subscriber. Their real
administrators publicly propose and accept both finite directory-visibility
directions. Recruitment consent is false; this measurement concerns advertising,
not joining or importing. Client/server setup completes before creating expiry
windows or taking fixture holds. Every direction remains unexpired through the
final database-clock observation.

A temporary BEFORE INSERT trigger pauses only the actual foreign role's offer.
Its condition uses the exported `AgentRoleId`'s canonical display. It therefore
witnesses selection of that foreign subscriber after the directory predicate,
regardless of whether a local row came first. It uses a test-owned one-key
advisory lock, not a production pause hook. PostgreSQL's blocker graph observes
the actual open query, backend and BEGIN. A task merely remaining unfinished
is insufficient evidence of this pause.

While the selected foreign offer remains held, the relevant real administrator
calls `POST /v1/federation-agreements/revoke`. Each public writer finishes200,
returns `{"revoked":1}`, and commits its selected direction as `revoked` with
one coupled allowed `tenant_admin` admission/applied administrative effect.
No committed call or offer yet exists; open's separate allowed invitation
admission is already visible. Releasing the fixture then commits open200,
one call, one local offer and the selected foreign offer.

| Revoked direction | Fixture / open backend | Actual BEGIN UTC | Database clock while held UTC | Actual public writer / later open |
| --- | --- | --- | --- | --- |
| Call tenant's direction | 71188 / 71210 | 10:24:40.297496 | 10:24:40.326309 | revoke200/changed1 completes; open200/local1/foreign1 |
| Counterpart's direction | 71235 / 71287 | 10:24:41.398443 | 10:24:41.427719 | revoke200/changed1 completes; open200/local1/foreign1 |

All times above are on 2026-10-05. The observer finds no writer waiting on the
held open; the HTTP writer has finished before release. It does not observe a
writer backend ID, and none is invented. The source/admission/effect observations
are sequential queries in a stable held phase, not one claimed atomic observer
snapshot. Both tenant epochs remain0: these direction verbs do not bump them.
Both jobs, the fixture transaction and trigger/function cleanup are consumed
before desired ordering assertions. Exactly those two assertions fail.

Three positives pass. Revoking either direction before open correctly preserves
its local offer and excludes the foreign one. Finite live consent with the same
selected-foreign-row pause yields both offers without a revocation effect.
The full actual profiles run is consumed101:127 passes, exactly two desired-wait
failures, zero ignored, measured or filtered tests;118.92s harness time after
36.07s build. All124 existing controls pass. No delivery or foreign seat follows
from these recorded offers.

## Why and where

`api::open_recruitment_call` commits a standalone guarded invitation admission,
then starts a separate serialized call/offers transaction. That transaction
retains neither tenant's authority guard. `recruitment::offer_to_subscribers`
reads bilateral directory consent through its statement snapshot, and the
selected foreign offer is written later in that same statement. Public direction
writers take an exclusive guard only for their own tenant. They therefore
complete while this earlier selected offer is still waiting to commit.

This qualifies public direction ordering separately from `.14.2.1`'s stale
BEGIN-time expiry and `.14.1`'s invitation-source revocation. P1 `.14.3` owns the
complete bounded sorted guard set before advisory/domain access, borrowed fresh
admission/thread/audience reads, post-wait directory time and atomic effects.
Routing growth must receive an explicit scope refusal/retry, never silently
lose recipients or upgrade guards. Source review also schedules principal-role
tenant routing and retirement recheck here: public Rust grant issuance does not
bind subject identity tenant, whereas role retirement revokes grants only in
its own tenant. Actual cross-tenant reachability/race remains unqualified.
Global initiator-cap reachability/coordination remains separate P1 `.14.4`.
This commit corrects measurement/documentation, not production.

Subsequent qualification: R0728 `.14.3.1` establishes trusted public-service
cross-tenant role reachability and both retirement-order failures; see
`docs/decisions/2026-10-05_open-can-commit-after-its-foreign-role-is-retired.md`. Complete open repair is
`.14.3.2`; the historical source-only limit above describes this record's run.

## Durable inputs and checks

The generated producer diff is now untracked. Reconstruct its original fixture
and registration from authored R0730 source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_direction_recipe.py target/FRESH-open-direction/direction.patch
```

The recipe restores original trigger names, query-prefix assertion, trace label
and the two held earlier-open admission counts. Writer-first retains its zero
admission assertion. All five tests and the canonical AgentRoleId fixture remain.
Cold generation with the archive absent reproduces raw 17,048-byte and published
17,046-byte diffs against R0726, including the original two blank context space
normalizations. Six standalone Git operations verify both complete source
populations and bytes, including support-module deletion/recreation. Source
revisions, fingerprints and native mechanics remain in the ignored receipt.
No patch blob or production mutation is used. This new source-only result does
not repeat Rust/PostgreSQL qualification; a fresh native replay needs separately
owned historical build/schema provisioning.

All370 original actual input pins match after the consumed run. Restoring
profiles and removing the support module returns all369 original pins exactly,
including45 book pages before the owned chapter update. No persistent Rust,
migration, wire or ordinary-suite assertion changes.

All324 qualified post-fixture R0724 compiler inputs match. Its final
`python3 -B scripts/project_env.py cargo clippy --locked -p reasonbraid-server
--all-targets -- -D warnings`, job32621 consumed0/39m12s, and293 native library
passes with four declared default ignores remain applicable. The correct bank
is `fixture_integration.rust_inputs`, not its superseded pre-fixture bank.
Complete outer36295-byte and command36034-byte logs are copied and byte/hash
verified before interpretation. Job29836 is consumed101; retained evidence
cluster `target/pg-tests/run-el_z1_mz` is stopped/command101. Independent native
inventory finds exact PG14582/cargo14607/profiles20772 absent and61372 refuses61.

The first build, job43901 consumed101, failed before any test: the temporary
producer used two nonexistent `reasonbraid_core::RoleId` aliases. The actual
exports are verified in `crates/reasonbraid-core/src/lib.rs` and
`crates/reasonbraid-core/src/id.rs`; only those two uses and their comment
change to `AgentRoleId` before the new freeze/reconstruction and second run.
Complete2069-byte outer/1808-byte command logs and all370 first input pins are
preserved. Exact PG73168/cargo73183/compiler73210 are absent,60970 refuses61;
stopped compile-evidence cluster `target/pg-tests/run-z7gf8m7t` is retained.
That failure is not runtime qualification and the faulty producer is not published.

Final ledger runway requires the35th LIVE_STATUS rotation. The public tool
returns0:76 pre-rotation records split into68 kept and8 retired,54952→46505 bytes.
Every kept body is exact; every retired body and the previous chain footer match
the R0726 Git predecessor, with all54952 pre-rotation bytes reconstructed. All16
standing rows remain exact. The55000-byte threshold is unchanged;8495 bytes of
headroom exceed the derived8050-byte target. Exact body/chain evidence is
`target/peer_recruitment_open_direction_live_rotation_1.json`.

Compiler/process point observations do not establish a whole-span cause.
Bounded sample wrapper13746 is consumed0: collection completes, symbol processing
exceeds12s, sampler group77301 is killed/reaped, no report exists and native
sample/atos inventory is empty. Existing P2 `.16` owns this diagnostic limit;
the prior native-trust setup owner `.8` remains separate. Exact logs, pins,
observations, producer checks and both teardown receipts are named in
`target/peer_recruitment_open_direction_proof.json`. Book/current records qualify
the gap; standing categories and G6/G7/G8 remain unchanged.
