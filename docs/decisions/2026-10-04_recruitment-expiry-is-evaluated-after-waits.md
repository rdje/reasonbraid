# Recruitment expiry is evaluated after preceding waits

Date: 2026-10-04

Owner: `PEER-COLLAB.4.3.2.2.2.3.7`

Work unit: `REASONBRAID-REPAIR-0721`

Qualified: 2026-10-05

## Contract and source finding

ADR-026 requires explicit consent in both directions. Card import requires
both accepted recruitment directions to be unexpired; an offered foreign role's
join is only a recorded request carrying its exported card, with no local
identity or automatic panel seat.

`federation::has_effective_recruitment_agreement_in_tx` is the shared read on a
caller-owned transaction. The superseded direction predicates used PostgreSQL `now()`,
which is the transaction-start instant. The guarded import begins before
acquiring its importing/origin tenant guards; the remote join begins before
acquiring the call's shared row lock. Expiry during either preceding wait can
therefore disagree with that cached instant. The public baselines below qualify the runtime effect.

## Public reproduction and evidence ownership

Six independent controls in `tests/cards.rs` and `tests/profiles.rs` exercise
both directions separately and a live pair for each caller. Fixtures establish
the pair and request through public HTTP. Servers and clients are constructed
before the fixture lock. A shared bounded `pg_blocking_pids` observer identifies
the request's actual blocked backend and its transaction-start timestamp.

Only after witnessing the database wait does a test change one fixture row's
expiry to the database clock plus 200 milliseconds. A separate database-clock
poll proves BEGIN < expiry < observed clock while the request remains blocked.
After releasing the lock, controls inspect actual imported identities/provenance
or stored responses before asserting the desired HTTP status. The raw expiry
write is test instrumentation, not a product authority path.

Original production helper, test patch and 367 frozen input hashes are retained
in `target/peer_recruitment_time_proof.json` and adjacent proof files. Both baseline jobs were consumed before changing production: cards10pass/
2desiredfail and profiles105pass/2desiredfail, rc101, zero ignored or filtered.
Each live-pair positive passed. All four expiry controls returned200: imports
created one role and one provenance row; remote joins stored one join_request
while creating no local identity. Exact blocker/BEGIN/expiry/after timestamps
and effects are in the retained command logs. All367 baseline inputs matched,
and the production helper was exact HEAD. The failed clusters remain stopped;
PG57293/57254 independently absent, ports57513/57505 refused.

An independent identity-checked PostgreSQL16 read-only transaction confirms
that now() remains fixed while statement_timestamp advances across separate
statements after a wait; the transaction rolled back. The first probe stopped
before BEGIN after assuming a nonexistent receipt key; the corrected probe
matches the actual owned process's data directory and owner token. No public
HTTP qualification is replaced by this clock contract probe.

## Decision and qualification

Both transaction-helper expiry predicates now use statement_timestamp(),
one fresh instant for their bilateral read after preceding caller waits;
caller contracts, agreement status/tenant binding and wire vocabulary stay
covered by the existing public suites. No blanket federation redesign, live
provider dispatch, external-deployment qualification or signature capability is
claimed. The shipped portable card has four digest/compatibility/allowlist/
capability rungs; signed bundles remain a separate target.

## Final qualification

First repaired actual PostgreSQL suites passed all125 controls: cards12,
profiles107 and federation6, with no failures, ignores or filters. Full server
library tests passed293 with four declared default ignores: three schema
writers and the environment probe driven by its parent control. Strict server
all-target Clippy passed with --locked -- -D warnings. All367 inputs matched.

The two new positive controls were then strengthened to public finite future
expiry, with an actual non-NULL bilateral-row precondition; negative proposal
payloads stayed unchanged. The final run again passed cards12/profiles107/
federation6, all125, with zero ignores or filters. Final strict server lint,
formatting and book/page checks passed. All367 final frozen inputs matched;
only Rustdoc, the two positive fixtures, their shared precondition and snapshot
book wording changed after the library run. Exact non-doc production equality
and unchanged schema/library inputs justify reusing its293-pass result.

Both successful clusters were stopped and removed; native PG26658/91964 were
independently absent and ports58671/60575 refused. Every required job was
consumed. The master proof pins per-suite exact command logs, input banks,
clock contract and native process samples; no live provider dispatch occurred.

DEV_NOTES thirtieth rotation retired24/kept55 entries at the unchanged76000-byte
threshold. Each retired full body equals committed HEAD; reconstruction proves
the exact74781-byte pre-rotation ledger. The current entry and all54 retained
historical entries remain available.

## Snapshot wording correction owned here

The helper and import chapter say the transaction read and its writes share
one snapshot. That overstates MVCC isolation: the canonical guarded runner
explicitly uses READ COMMITTED; the general begin wrapper uses default BEGIN.
[PostgreSQL16's isolation contract](https://www.postgresql.org/docs/16/transaction-iso.html#XACT-READ-COMMITTED)
provides a statement snapshot and permits successive reads to see newer commits.
The bilateral rows share the helper statement's snapshot; dependent writes
commit atomically in the caller transaction. The import's two tenant guards
order authority direction changes. The remote join has its separate call-row
lock, and this clock repair does not add tenant guards to that caller.

Correction landed after the first frozen jobs were consumed. The final
production executable bytes are identical to that qualified repair after
removing Rustdoc lines. No transaction-isolation or executable query change
was needed for this wording correction.

## Executable revocation follow-up

The snapshot clarification exposes a separate boundary to qualify: the remote
join holds a shared call-row lock, reads the agreement and then awaits card
minting and response storage without declaring tenant guards. Direction writers
hold their own tenant's Exclusive guard. Whether a public revocation can finish
before a request authorized by the old agreement stores its card is runtime
unqualified. No effect or repair is claimed from source alone.

Owned and scheduled P1 `PEER-COLLAB.4.3.2.2.2.3.9`, immediately after this clock
leaf's clean commit and before late receipts. Its actual post-read wait/public
revocation controls must establish the order and effect, then fix with canonical
complete guards if confirmed. Current frozen clock gates and scope stay intact;
no dirty pivot, new wire version, local grant or external-deployment claim.

## Hidden-call response follow-up

Source review finds a separate contrast: the core returns not_found for a
missing call before respondent-tenant resolution; a known foreign unoffered
call reaches unauthorized. The source/book claim an unoffered role cannot learn
existence by probing ids. Runtime HTTP status/body contrast and applicable MCP
reachability must be qualified, not inferred as a demonstrated disclosure.

Owned P1 `PEER-COLLAB.4.3.2.2.2.3.10`, after revocation .3.9 and before late
receipts/live peer use. Reproduce with the same actual foreign role against a
known unoffered call and same-shaped absent id; verify response effects and
visible local/offered controls, then repair hidden-target equivalence if
confirmed. No dirty pivot or production effect claimed here.

The recruitment chapter now states the known-foreign refusal and the pending
hidden-target equivalence qualification, replacing its unsupported no-oracle
guarantee. This is a documentation limitation, not a measured disclosure claim.
