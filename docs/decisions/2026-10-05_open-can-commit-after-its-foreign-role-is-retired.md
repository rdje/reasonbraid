---
answers:
  - Can a role use an invitation grant from another tenant to open a real call?
  - Does public retirement fence an earlier or queued open using that surviving grant?
  - Why must the complete open guard set include its role principal's identity tenant?
---
# Open can commit after its foreign role is retired

- Owner: `PEER-COLLAB.4.3.2.2.2.3.14.3.1`, REPAIR-0728.
- Base: `29a42f2851ba6a1bc4e9ea42df3d0455f8195663` (R0727).
- Status: qualified immutable baseline; production repair remains P1 `.14.3.2`.

## Supported interface and limits

The published trusted Rust `reasonbraid_server::create_grant` service accepts
a finite A-tenant `ThreadInvite` grant whose subject is a real B-tenant role.
The fixture uses A's actual active parent boundary and human issuer, and a
selector naming A's real thread. It enrolls both worlds through public HTTP,
including A's local subscriber and B's role/node/profile. There is no policy
INSERT or UPDATE SQL and no foreign directory agreement in these controls.

Grant issuance validates the actual own-tenant parent and existing structural
and time bounds. It does not bind the subject's identity tenant. This trusted
library service does not authenticate the issuer; this result makes no claim
that an untrusted HTTP caller can issue such a grant. Ordinary enrollment still
creates identities locally. A subsequent ordinary `POST /v1/calls` presenting
B's role successfully selects the explicit A grant and opens A's real thread.

All grant windows are finite and chosen after native server/client setup.
Database observations show them live before, during and after the effect.
This qualifies retirement ordering, not expiry or network advertisement.

## Actual controls

The complete native profiles run has **126 passes, exactly two desired failures,
zero ignored and zero filtered tests**, in87.97s after16m39s compilation.
All124 existing controls and both new positive controls pass. The two failed
assertions are the required writer wait and post-wait retired-role refusal:

| Order | HTTP / observed effect | Desired result |
| --- | --- | --- |
| Live B role, A open held at call INSERT, then released | open200, selected A invitation source, call1/local offer1 | passes |
| B retirement completes before a fresh HTTP request | open403, no invitation admission or domain effect; A grant still active | passes |
| Earlier admitted A open held at call INSERT, then B retires | retirement200 completes while held; release commits open200/call1/local offer1 | writer must wait — fails |
| A open passes middleware, queues at first-sorted A guard, then B retires | retirement200 completes before release; open subsequently admits A grant and commits200/call1/local offer1 | fresh retirement refusal — fails |

The test explicitly verifies A precedes B in the canonical full-key order
before acquiring its queued fixture guard. It therefore also orders B retirement
before a future complete A/B guard acquisition can finish. The existing open
waits on its standalone A admission guard; it never rechecks B retirement.

Exact PostgreSQL witnesses from the saved full log:

| Control | Fixture / open backend | Open BEGIN (UTC) | Held-phase database clock (UTC) |
| --- | --- | --- | --- |
| Earlier open at call INSERT | 41076 / 41072 | 2026-10-05 11:30:28.175055 | 2026-10-05 11:30:28.197221 |
| Queued open at A Shared guard | 41187 / 41186 | 2026-10-05 11:30:28.972372 | 2026-10-05 11:30:28.998387 |
| Live held open | 41225 / 41224 | 2026-10-05 11:30:29.304027 | 2026-10-05 11:30:29.312388 |

The observer uses actual `pg_blocking_pids` and records the waiting SQL.
For both retirement controls the writer is finished while open is held, returns
200, and the writer-wait observer returns `Ok(None)`. No writer backend is
invented from an unfinished HTTP task. Held-phase snapshots are sequential
queries over the stable held phase, not an atomic observer transaction.

In both orders B retirement stores one retirement, revokes its one B grant and
one node certificate, and advances B's epoch0→1. Its coupled administrative
record has allowed `tenant_admin` admission and applied `role_retire` effect.
A's grant remains active and A's epoch stays0. Earlier-open admission is already
allowed while held; queued admission is absent while held and allowed after
release. Both final admissions name the actual A grant/boundary and B's actor
handle. No call or offer is committed while held; both appear after release.
Every holder and HTTP task is consumed, and the temporary trigger removed,
before desired assertions, including observer-error paths.

## Root cause and repair ownership

`api::open_recruitment_call` relies on early `refuse_retired_principal`
middleware. It separately commits A's invitation admission, then starts the
serialized call/offers transaction. `authorize_in_tx` does not itself check
role retirement. `authority::role_admin` retires under B's Exclusive guard and
revokes grants only in B. The selected A grant survives, and open retains no
B identity guard or fresh retirement check through its final effect.

P1 `.14.3.2` owns the complete open integration: minimal principal routing and
recheck, complete sorted strongest bounded guard set before advisory/domain
locks, fresh retirement/admission/thread/audience/directory reads after earlier
waits, and atomic admissions/effects. Invitation-source, directory-time and
directory-writer baselines remain the separate already qualified inputs.
Global initiator-cap reachability/coordination remains P1 `.14.4`.

Dependency review also found source-only closing-principal scope omission in
`api/recruitment_transitions.rs`: `close_call_core` covers the call and local
joiner execution scopes, while `admit_close` has no retirement recheck.
P1 `.3.18` owns its separate qualification and repair after `.14`/`.14.4`, before
profile `.3.15`. No actual close-retirement race is qualified here, and MCP has
no close tool. This baseline does not expand production or the roadmap.

## Durable producer, restoration and verification

The generated producer diff is now untracked. Recover its original fixture
from authored R0730 source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_open_retirement_recipe.py target/FRESH-open-retirement/retirement.patch
```

Seven guarded reversals recover the original module loader, private issuance
helper, grant identity, labels and held-phase invitation assertion. Trusted
create_grant issuance and all four original controls remain. With the archive
absent, the recipe reproduces raw 20,059-byte/published 20,057-byte diffs against
R0727, including the two original blank context space normalizations. Six
standalone Git operations verify both complete source populations and bytes,
including support-module deletion/recreation. Source revisions, fingerprints
and native mechanics remain in the ignored receipt. No patch blob or production
mutation is used. This new source-only result does not repeat Rust/PostgreSQL
qualification; a fresh native replay needs separate historical build/schema
provisioning. Other producers retain their independent migration owners.

Complete outer33233-byte and command32972-byte logs were copied and byte/hash
verified before interpretation. All370 actual pins match after consumption.
Restoring profiles and removing the temporary module returns all369 original
pins, including45 book pages before the owned chapter update. All324 qualified
post-fixture R0724 compiler inputs match: final strict all-target server lint
job32621 consumed0/39m12s and293 native library passes/four declared default
ignores remain applicable. The correct bank is `fixture_integration.rust_inputs`
in `target/peer_recruitment_guards_proof.json`, not its superseded earlier bank.
No persistent Rust, migration, wire or ordinary-suite assertion changes.

Native PG job24280 is consumed101. Retained evidence
`target/pg-tests/run-sy62di6o` is stopped/command101; exact PG25465/cargo25744/
compiler26733/profiles12772 are absent and62868 refuses61. Full local evidence
is `target/peer_recruitment_open_role_retirement_proof.json` and its immutable
attempt logs/receipts. Those outputs are machine-local; this producer and the
task/decision records survive clone or session loss.

Compiler point observations and a full70-row native open-file inventory do not
identify a blocking file or whole-span cause. Optional sampler wrapper72447
consumed0: one-second collection completes, symbol processing exceeds12s even
with documented `-mayDie`, sampler14888 is killed/reaped, no usable report, and
its group plus native sample/atos inventory are empty. The repeated diagnostic
limit remains P2 `.3.16`; no current stack or trust-setup attribution is made.

Re-derive: full actual PostgreSQL controls and source/record observations.
Falsify: two desired assertions fail on unchanged production, while the live
and fresh-request controls and all existing controls pass. Durability: named
base, authored source recipe and canonical qualification limits.
Focused formatting, rendered-book/pages, links, document paths, ledger runway
and doctrine checks accompany the per-leaf commit. Standing14 areas/16 raw
table rows and G6/G7/G8 limits are unchanged; no full-CI or push claim.
