# Close locks the call before its authority admission

Date: 2026-10-05

Owner: `PEER-COLLAB.4.3.2.2.2.3.9.2.1`

Work unit: `REASONBRAID-REPAIR-0723`

Historical baseline: the original behavior and inputs below remain preserved.
The complete guard-before-row repair is qualified in R0724 with179 actual PG
passes, final strict lint0 and293 library passes/four declared default ignores. Current
contract and qualification limits are in
`docs/decisions/2026-10-05_recruitment-transitions-retain-complete-authority-scopes.md`.

## Contract and actual baseline

The canonical authority transaction requires complete predeclared tenant guards
before domain locks, held through protected local writes. Current close instead
locks the call row on one transaction, then awaits standalone guarded admissions
on the connection pool. Response currently takes the call row without a tenant
guard. A response-only guard repair would introduce the opposite acquisition
order; this record does not claim to have demonstrated that future cycle.

Production stayed exact to `be63ef180567d175963e7bd7ea1e00cb43ac2ecb` and all
367 frozen baseline inputs matched after the actual PostgreSQL run. Two public
profiles controls construct servers, clients and enrolled fixtures before locks.
The holder uses the exact production canonical transaction source to acquire
the call tenant's Exclusive guard. It touches no call row.

Public close then waits at the admission's actual guard query. A separate
`FOR SHARE NOWAIT` call-row probe returns PostgreSQL `55P03`, proving another
transaction already owns the row. The subsequent public response waits on
close's outer row-owning backend. Neither unfinished HTTP tasks nor elapsed
sleep supply the ordering verdict.

| Case | Holder | Admission waiter | Response waiter / outer blocker | Probe | Committed outcome after release |
| --- | --- | --- | --- | --- | --- |
| minimum refusal | 44693 | 44692, guard `FOR SHARE` | 44696 / 44694, call `FOR SHARE` | `55P03` | close409, call open, no panel; response200 and one response row; admissions6→8 |
| panel success | 45220 | 45216, guard `FOR SHARE` | 45409 / 45404, call `FOR SHARE` | `55P03` | close200 with its original joiner, one panel; late response409 and no new response; admissions6→8 |

Both holder and HTTP jobs are consumed before the desired guard-before-row
assertion. The run returns101: **107 passes, two desired-order failures, zero
ignored or filtered**, 70.17s runtime. Both failures are precisely the NOWAIT
assertion. The success/minimum and admission assertions passed first. Compilation
reported22m06; the separate four-second native sample has3567 loader
mapSegments/fcntl hits and3567 main-thread join hits. This gives no exact pending
file, kernel reason or whole-span cause.

## Decision and consequences

Keep complete close/response ordering in `.3.9.2.2`: guards before call locks,
complete respondent/origin-node routing scopes with guarded binding rechecks,
connection-bound admission/card mint/writes, and preserved minimum-refusal
admissions. Do not ship an intermediate response-only repair. Eight guards is
the canonical hard bound, while call participant limits do not cap distinct
imported-origin scopes; its explicit handling must preserve ranking rather than
silently omit candidates or expose an incidental500.

The book now distinguishes atomic call writes from separate admissions. The
open-call path shares the source-level admission separation, and its advertisement
tests directory expiry using cached BEGIN time after the opens advisory wait.
P1 `.3.14` owns actual qualification and verified repair after `.3.9.2.2`, before
hidden-target `.3.10` and live peer use. Those public effects remain unqualified.

## Re-derive, falsify, preserve

The actual PostgreSQL wait graph and NOWAIT probe separate guard-before-row from
row-before-guard; both successful and refused close exercise the same order.
The holder cannot account for the call lock because it touches only the guard
anchor. Existing107 controls remain green. No runtime deadlock, unauthorized
overlap, disclosure, live execution or blanket recruitment repair is claimed.

R0723 originally tracked both historical R0722 and close baseline producers.
Its public patch checks/application returned0 and reconstructed the frozen
source hashes without a historical database rerun. The close generated diff is
now untracked. Recover it from authored R0724 source and explicit reversals of
its later observer changes:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_close_guard_recipe.py target/FRESH-close-guard/close.patch
```

The recipe reads no patch blob, reconstructs all 9,926 original bytes and checks
six standalone Git operations with exact before/after profiles bytes. The
adjacent receipt retains source revisions, complete fingerprints and commands.
This new source-only result does not repeat Rust compilation or PostgreSQL
qualification. A fresh native replay needs separately owned historical
build/schema provisioning; the original runtime results above remain historical.
The R0722 producer retains its separate migration owner.

Full raw logs, effects, patch/hash checks and receipts remain machine-local
under `target/peer_recruitment_close_guard_proof.json`. Cluster
`target/pg-tests/run-y4wof0ib` is retained stopped; native PG22691 is absent and
loopback63619 refuses independently. Sampler5755, baseline12635 and supplemental
inventory95436 are consumed. Temporary test source was restored exact; all
crates/migrations/Cargo diffs are empty and321 R0721 qualified source hashes
match. That restored source reuses R0721's strict server all-target lint,
293 library passes/four declared default ignores and125 actual PG qualification;
none was rerun or presented as a new green negative result here.
