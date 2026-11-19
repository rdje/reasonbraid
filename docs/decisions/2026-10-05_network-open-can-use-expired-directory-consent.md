---
answers:
  - Can a network open offer to a foreign subscriber after directory consent expires during serialization?
  - What do the actual BEGIN and database-clock observations establish?
  - Which positive controls and source checks qualify this baseline?
---
# A network open can use directory consent that expired during serialization

- Owner: `PEER-COLLAB.4.3.2.2.2.3.14.2.1`.
- Date: 2026-10-05.
- Status: immutable clock baseline qualified; complete repair remains P1 `.14.3`, after the separately qualified public direction-order baseline `.14.2.2`.
- Work unit: `REASONBRAID-REPAIR-0726`.
- Production base: `6fa009b58df4b80da38051a7baf6f060bcdf5916` (R0725).
- Contract: ROADMAP §§4,6.6,10.5/10.7; ADR-015/026; canonical tenant authority transaction order.

## Actual public effects

Two publicly enrolled tenants each publish one matching subscriber. Their real
administrators propose and accept both finite directory-visibility directions
through the public API. Recruitment consent is false: this measurement concerns
advertisement, not joining or importing a card. Client and server initialization
complete before expiry manipulation or any fixture hold.

The fixture acquires the exact two-key advisory lock used by `serialize_opens`.
It starts ordinary `POST /v1/calls` with network scope. PostgreSQL's blocking
graph witnesses the actual open backend, query and transaction start. While open
remains blocked and no call exists, a clock-only SQL fixture changes one expiry
to a finite instant after that witnessed BEGIN. An independent database-clock
query passes the expiry before release. Both fixture and HTTP jobs are consumed
before asserting the desired foreign-offer exclusion.

| Expiring direction | Fixture / open backend | Actual BEGIN UTC | Finite expiry UTC | Database clock before release UTC | Actual effects after release |
| --- | --- | --- | --- | --- | --- |
| Call tenant's direction | 50310 / 50595 | 09:00:20.815172 | 09:00:21.020619 | 09:00:21.027647 | open200, call1, local offer1, foreign offer1 |
| Counterpart's direction | 50807 / 51125 | 09:00:21.349647 | 09:00:21.555101 | 09:00:21.562668 | open200, call1, local offer1, foreign offer1 |

All times above are on 2026-10-05. Either expired direction still permits the
foreign offer. Each desired assertion requires zero foreign offers and fails
with actual one; the local offer remains. This is an observed expired-consent
effect, not a public revocation observation: only lifetime metadata bypasses
the public writers, and that exception is explicit in the tracked producer.

Four positives pass. Finite live consent after the same witnessed wait offers
to both subscribers. Consent already expired before open, in either direction,
offers only locally. Tenant scope keeps its local offer with both foreign
directions expired. The whole actual profiles run returns101:128 passes, exactly
two desired-clock failures, zero ignored, measured or filtered tests;77.81s
harness time after22m59s build. All124 existing controls pass.

## Why and where

`api::open_recruitment_call` starts its call/offers transaction before waiting
on the tenant's opens advisory lock. `recruitment::offer_to_subscribers` tests
both directory expiries against PostgreSQL `now()`, which retains that
transaction's BEGIN time. The offer statement's expiry decision therefore uses
the earlier instant despite executing after the observed database clock passed
the expiry. Both directional cases distinguish that stale time from consent
already expired at BEGIN; the live positive exercises finite expiries, not a
NULL-expiry alternative.

The source and actual producer qualify this clock gap. Public direction
revocation after selection of a foreign offer remains `.14.2.2`; the prior
invitation-source ordering gap is qualified by `.14.1`. P1 `.14.3` owns their
complete bounded guard integration, fresh post-wait directory time and atomic
call/offer effects. This baseline repairs the measurement and documentation;
it does not claim production is repaired, a foreign role receives a seat, or
recruitment/card import is authorized by directory consent.

## Durable inputs and unchanged-product checks

The generated clock diff is now untracked. Recover its original six controls
from authored R0730 fixture source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_clock_recipe.py target/FRESH-open-clock/clock.patch
```

The source recipe reverses only the introduction, three helper visibility
declarations and trace label. It preserves all clock predicates and the explicit
lifetime-only SQL exception. Against the authored R0725 profiles base it derives
raw 13,090 bytes and published 13,088 bytes, removing the same two blank context
spaces. Cold generation with the archive absent matches all original patch
bytes. Six standalone Git operations verify complete source extents and bytes,
including support-module deletion/recreation. The ignored receipt records
revisions, full source/diff fingerprints and native mechanics. No stored patch
blob or production mutation is used. This new source-only verification does not
repeat Rust/PostgreSQL qualification; a fresh native replay needs separately
owned historical build/schema provisioning.

All370 actual baseline inputs match after the consumed run. Restoring the original
profiles file and removing the temporary support module returns all369 original
pins exactly. The broader bank includes book pages: the subsequent owned recruitment
chapter edit is a documentation delta, distinct from executable drift.
All324 qualified post-fixture R0724 compiler inputs match, so its final strict
all-target server lint and293 library passes with four declared default ignores
remain applicable. An initial assertion selected the superseded pre-fixture bank;
its sole routing.rs difference was the already-qualified four-line correction.
The correct qualified bank matches before any dependent action. No persistent
Rust, migration, wire or ordinary-suite assertion changes.

Complete outer24969-byte and command24708-byte logs were copied and byte/hash
verified before interpretation. PG job66278 is consumed101; the public receipt
for `target/pg-tests/run-4ss3xh_8` says stopped/command101. The evidence cluster
is retained. Independent native inventory finds exact PostgreSQL60572, cargo60821
and compiler61638 absent; loopback58580 refuses61. Full hashes, actual observation
lines, producer checks and saved logs are named in
`target/peer_recruitment_open_clock_proof.json`.

Compiler point observations establish waiting, not a whole-span cause. Optional
sampler14804 is consumed0: collection completed, symbol processing exceeded its
12s subprocess deadline, and no report exists. The child is killed/reaped and
the native sample/atos inventory is empty. The unresolved native diagnostic
limit remains owned P2 `.16`; it does not weaken PG qualification. Book/current
records reflect the clock gap and remaining repair, with standing categories
and G6/G7/G8 unchanged.

The subsequent direction-order record is
`docs/decisions/2026-10-05_selected-foreign-offer-can-commit-after-directory-revocation.md`:
127 actual PG passes/two desired-wait failures qualify either public writer
completing before a held selected foreign offer commits. It does not alter this
historical clock baseline or claim the pending `.14.3` production repair.
