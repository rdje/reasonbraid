# A remote join can commit after direction revocation returns

Date: 2026-10-05

Owner: `PEER-COLLAB.4.3.2.2.2.3.9.1`

Work unit: `REASONBRAID-REPAIR-0722`

Historical baseline: the original behavior and inputs below remain preserved.
The complete guard-before-row repair is qualified in R0724 with179 actual PG
passes, final strict lint0 and293 library passes/four declared default ignores. Current
contract and qualification limits are in
`docs/decisions/2026-10-05_recruitment-transitions-retain-complete-authority-scopes.md`.

## Contract and interpretation

The canonical tenant-transaction contract requires complete predeclared guards
before accessing authority/domain state, with dependent writes on that guarded
transaction. Shared call-row locks order responses against close; they do not
coordinate direction writers, which hold their own tenant's Exclusive guard.

Overlap alone is not an unauthorized effect. A request that wins coordination
may complete before a revocation; a revocation that wins must make a later
request refuse. This qualification measures whether the current implementation
actually supplies that coordination through the request write. It does not
infer a new local grant, panel seat, live provider execution or disclosure.

## Actual public baseline

Production api.rs/federation_admin.rs/recruitment.rs stayed byte-exact to HEAD
`12b487f03772803912169a89151933d60a7f1c93`. Five temporary public profiles controls
were owned by parent `.3.9` before any test mutation; `.3.9.1` refines that
qualification ownership. Servers and clients were constructed before locks.
Public proposal/acceptance and a network call establish an offered foreign role.

A test-owned SHARE table lock on recruitment_responses blocks the request's
INSERT. pg_blocking_pids identifies its actual backend; pg_stat_activity's
query proves it reached INSERT after the bilateral consent read, eligibility
and card mint. The control then sends public direction revoke and observes
actual writer completion or a wait on that request backend. No elapsed sleep
is used as the ordering verdict. Both HTTP tasks are consumed before asserting.

The actual112-test PostgreSQL run returned101:110 passed/two desired failures,
zero ignored/filtered,69.63 seconds runtime. All107 existing controls passed;
the new live and both writer-first controls passed. Each post-read control
failed the desired writer-wait assertion:

| Direction revoked | Blocked request backend | Observed effect |
| --- | --- | --- |
| call tenant's direction | 92132 | public revoke200/revoked1 and committed status revoked while INSERT held; after release join200 and one join_request carrying remote card, local roles0 |
| respondent tenant's direction | 92156 | public revoke200/revoked1 and committed status revoked while INSERT held; after release join200 and one join_request carrying remote card, local roles0 |

Thus revocation does not currently drain an already admitted remote join.
Writer-first joins403/unauthorized and store no response. The live post-read
control200 stores its ordinary request. The missing coordination is distinct
from the repaired cached-BEGIN expiry predicates and from hidden-call responses.

## Evidence, restoration and verification

All367 frozen inputs matched before and after the baseline. Full exact command
log, original production sources, test patch, both effect lines and input bank
are pinned in target/peer_recruitment_revocation_proof.json. Failed cluster
target/pg-tests/run-vkuzk44s remains stopped: native PG19107 absent, port61884
refused independently. Tool session36334 is consumed101; sampler55212 consumed0.

The temporary failing controls were restored byte-exact to HEAD before this
commit; all Rust/test/schema/migration/Cargo diffs are empty. The published
125-PG/293-library/final strict server lint results of R0721 apply to that
restored source; no new Rust repair or green negative-control verdict is claimed.
The retained patch reconstructs the actual baseline without shipping failing
controls. Formatting and current documentation gates accompany this commit.

Compilation reported15m45. An identity-checked sample of rustc20097/Cargo19386
shows3984 loader mapSegments/fcntl hits and4007 main pthread_join hits. This
locates one current wait, not its exact pending file/kernel cause or the whole
elapsed span. Native process census confirms the actual test binary ran.

## Owned complete repair

P1 `.3.9.2` follows this clean qualification commit. Source recovery shows
close_call locks the call row Exclusive before separate pool authority guards.
Moving response guards before its row lock requires consistent ordering on both
paths; no actual deadlock is qualified here. Origin-bound respondents can use
a third tenant's node, and close ranks origin-bound joiners. Recover complete
routing bindings and the guard-cap/panel contract before implementing.

Required controls include bilateral response-first/writer-first, actual close/
response/queued-writer order and public third-scope binding. Use canonical
predeclared guards, guarded rechecks and borrowed-connection admission/card/
writes; preserve close audit, minimum/panel and HTTP/MCP/local response semantics.
Split additional bounded children if needed. Parent `.3.9` stays active until
confirmed defects are fixed and verified; logging this baseline does not close
its repair obligation.

Hidden-call equivalence `.3.10` and counterpart acceptance time `.3.11` follow
before late receipts/report/journal. Source-only recruitment presence-time
consistency `.3.12` follows native setup `.3.8` before host admission. No live
spend, provider or deployment authority was used.

## Producer durability amendment — 2026-10-05

`REASONBRAID-REPAIR-0723`, leaf `.3.9.2.1`, originally repaired this
measurement's missing tracked-producer leg. Public checks/application against
the original base reproduced the frozen source hash without a PostgreSQL rerun.
The generated diff is now untracked; regenerate it from authored inputs:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_revocation_recipe.py target/FRESH-revocation/revocation.patch
```

R0724 preserves the shared setup, assertions and five tests. Its repair replaced
three original observer sections; those unique hand-written statements are
retained as readable source inputs in `recruitment_revocation_inputs.py`, recovered
from the original test diff. They contain source, not observed result data or
an encoded patch. The recipe composes them with shared R0724 source and derives
the exact 10,467-byte original diff against R0721. No patch blob is read.
Six standalone Git operations and complete before/after source identities pass
with the old archive absent. The receipt preserves revisions, source/input
fingerprints and native mechanics. This source-only reconstruction adds no Rust
compilation or PostgreSQL qualification; a fresh runtime replay still needs
separate ownership and historical build/schema provisioning.
