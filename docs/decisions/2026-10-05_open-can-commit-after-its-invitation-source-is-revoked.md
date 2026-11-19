---
answers:
  - Can an admitted recruitment open commit after its invitation source is revoked?
  - Do grant and parent-boundary revocation wait for the held call INSERT?
  - What does writer-first refusal prove, and what remains to repair?
---
# An open can commit after its invitation source is revoked

- Owner: `PEER-COLLAB.4.3.2.2.2.3.14.1`.
- Date: 2026-10-05.
- Status: actual immutable baseline qualified; complete repair owned by `.14.3`, after directory baseline `.14.2`.
- Work unit: `REASONBRAID-REPAIR-0725`.
- Production base: `8f4d4c8cfa8343f36f14ec16bde4b3582431aeb4` (R0724).
- Contract: ROADMAP §§4,10.5/10.7; ADR-015/026; the canonical tenant authority transaction order.

## The public observation

A publicly enrolled person creates a real thread, and a locally enrolled role
publishes a matching profile. The open uses the ordinary `POST /v1/calls`.
A test-owned trigger holds its recruitment-call INSERT on an advisory lock;
PostgreSQL's blocking graph witnesses the actual open backend and transaction
start. While that INSERT is held, the invitation admission is already committed
and the tenant has zero call and offer rows.

The same enrolled administrator then uses the public grant or boundary revocation
route. Either writer completes while the open remains held: its source is revoked,
the tenant epoch advances 0→1, and it records an applied administrative effect.
Release then lets the earlier open return200 and commit one call and one local
offer. Both HTTP jobs and the fixture holder are consumed before the desired-order
assertion. This proves the split transaction's order; it does not invent an
unauthorized concurrent overlap or claim a foreign advertisement was observed.

| Public writer | Fixture blocker | Open backend / BEGIN UTC | Committed admission while held | Source / epoch while held | Effects after release |
| --- | --- | --- | --- | --- | --- |
| Parent boundary revoke | 12967 | 12968 / 2026-10-05T08:01:10.670897Z | allowed1 / denied0 | revoked / 0→1 | call1 / local offer1, open200 / writer200 |
| Invitation grant revoke | 12974 | 12976 / 2026-10-05T08:01:11.168604Z | allowed1 / denied0 | revoked / 0→1 | call1 / local offer1, open200 / writer200 |

Both writer-first controls pass: revoke first, then open returns403 unauthorized,
records one denied invitation admission and leaves no call or offer. The live
positive passes with one allowed admission, one call and one local offer.
The whole actual profiles run returns101:127 passed, exactly two desired-order
failures, zero ignored or filtered tests,78.39s runtime after14m01s build.
All124 existing controls pass; the three new positives pass. The failed assertion
requires the later writer to wait for the earlier admitted open transaction.

## Why and where

`api::open_recruitment_call` completes `authority::authorize_guarded` on its own
transaction. It then pool-reads the thread projection and initiating-grant
audience before beginning the serialized call/offers transaction. The standalone
admission's guard has ended before the held INSERT. The public revocation routes
retain the tenant's exclusive guard, admission, source mutation, epoch and effect
through their own commit. The open has no common retained guard at its effect.

Complete open integration remains P1 under `.14.3`: canonical complete bounded
scopes before advisory/domain reads, borrowed fresh admission/thread/audience and
atomic call/offer effects, without guard upgrades or automatic uncertain retry.
Network directory expiry and direction-order measurements remain `.14.2`;
this local baseline qualifies neither. The source-level directory clock gap is
still unqualified. The prior response/close repair remains qualified and unchanged.

## Durability and unchanged-product verification

The generated temporary-test diff is now untracked. Reconstruct its support
module and profiles declaration from the authored R0730 fixture source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_admission_recipe.py target/FRESH-open-admission/admission.patch
```

The source recipe reverses the later label/qualification additions and derives
the exact original five-test experiment against R0724. With the stored patch
absent, it reproduces raw 12,333 bytes and published 12,331 bytes (two blank
context spaces removed), and all six standalone Git operations return zero.
Each complete source population and byte identity matches, including deletion
of the new support file on reverse and its recreation on reapply. The local
receipt records revisions, full fingerprints and native mechanics. No patch
blob, Git index or production mutation is used. This is new source-only
verification, with no repeated Rust compilation or PostgreSQL qualification;
a fresh native replay needs separate historical build/schema provisioning.

The original historical profiles bytes match the base Git object. All370 actual baseline inputs match after the run; restoration
returns all369 original compiler/runtime inputs exactly and removes the temporary
module. At final documentation closure, the two intentionally changed book
chapters/index differ from that broader bank; all324 qualified compiler inputs
remain exact. Neither changed page is embedded by the Rust code. Known-failing desired assertions are absent from the ordinary suite.

The complete outer and command logs were copied and byte/hash verified before
interpretation. The command log supplied build/harness progress while the outer
redirected relay was buffered; absence from that relay was no runtime verdict.
Native point observations do not attribute the compiler's whole elapsed span.
Unchanged R0724 strict all-target server lint and293 native library passes with
four declared default ignores are reused on the exact restored source bank;
this baseline introduces no production Rust, migration or wire change.

PG job39189 is consumed101. The published receipt for
`target/pg-tests/run-w5u8e_qh` says stopped/command101; its evidence cluster is
retained. Independent native inventory finds exact PostgreSQL94953 absent and
loopback57012 refuses61. Full logs, frozen hashes, producer checks and parsed
observations remain in `target/peer_recruitment_open_admission_proof.json` and
its named saved logs. Book/current docs/frontier reflect the measured gap;
standing progress categories and G6/G7/G8 do not change.
