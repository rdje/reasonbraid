---
answers:
  - Does a refused malformed node report consume work or free its capacity?
  - Why does a typed result refused by the domain still count as consumed?
  - What is the unfinished idempotency claim representation?
  - Can malformed events block a later dead letter?
  - Which native SQL controls qualify the consumption correction?
---
# Consumed requires a finalized physical result

Owner: PEER-COLLAB.4.3.2.2.2.3.6.2.3.2.3.1.1; REASONBRAID-REPAIR-0777.

The event handler records receipt before typed work-report application. Migration
0105's view read any raw work_result naming the node/command as consumed after
acknowledgement. Thus a malformed report refused before claim/settlement could
still consume the command's delivery rung. The isolated native baseline actually
reproduces consumed for missing-content bytes; it does not claim an executed
HTTP baseline, real agent, final-source capacity route or billing result.

Migration0130 derives consumption from the existing finalized physical result
ledger, scoped by tenant and the exact <node_id>:<command_id> key, together
with the matching own-node work_result event. A final key without a node event
does not assert an agent responded. A typed result
that is then refused by the domain has a stored semantic outcome and remains
consumed. A malformed shape has no claim and remains transport_received; an
actual corrected typed report can subsequently finalize. No second delivery
state is stored. The explicit column list preserves the existing view order and
keeps private0128/0129 metadata excluded, avoiding a star-expansion replacement
failure. Quarantine, revocation, expiry, offer and acknowledgement precedence
stay unchanged. Historical final physical outcomes need no inferred backfill.

An additional concrete predicate defect was found while following the ledger:
response_result is SQL NOT NULL, and claim_in_tx inserts JSON null as the
unfinished placeholder. IS NOT NULL therefore counts it as finalized. R0770's
retry-resolved read and R0775's legacy finalized-replay guard are corrected to
exclude JSON null, matching the view. The native SQL probe falsifies the old
predicate and verifies exclusion. No live persisted unfinished slot is asserted.

The dead-letter terminal guard also reads finalized own physical results rather
than raw node event bytes. Malformed events and unfinished claims cannot block
quarantine; finalized results, including domain refusals, retain protection.
The guarded transaction sets the tenant RLS claim before this newly protected
ledger read. Raw event receipt durability, report parser, result hash, terminal
charging and wire/version vocabulary stay intact.

One isolated public Cluster/run_command probe uses synthetic tables/rows plus
the actual0105/0128/0129/0130 SQL and the actual dead-letter UPDATE extracted
from api.rs. The final production SQL passes21 labelled assertions in6e13bc, actual0, with
receipt and exact SQL/log retained under
target/consumption_guard_2026-10-26/run-3. Earlier20-case f92701/run-2 returned0
before the own-event/final-key negative control was added; it retains that scope.
The probe qualifies malformed baseline/correction, JSON-null exclusion,
domain-refusal consumption, node/tenant separation, acknowledgement/terminal
precedence, unchanged raw receipts/view columns, binding-default semantics and
dead-letter protection, including the final-key-without-event negative control.
Its owned cluster was verified stopped/removed. This is
an isolated SQL boundary check, not full migration-history, RLS, HTTP, presence
or server runtime qualification. All final product SQL inputs were used; the
later RLS claim addition changes only Rust call ordering and is source-reviewed.

The first probe driver failed joining merged stderr None and overescaped its
connection-check header. Its native SQL status/output was not saved; no pass is
claimed. Outer1/stopped cluster and unknown receipt remain under run-1 and
target/pg-tests/run-005vtg0a. The same bounded probe was corrected and retried;
no product/gate was changed to obtain its result.

The existing unreadable-report HTTP control now acknowledges real offered work
and checks held state/capacity/no physical claim before a frozen6 correction
checks consumed/capacity/settlement. Three synthetic ladder/capacity/node-scope
fixtures explicitly seed finalized physical outcomes, so raw malformed fixtures
cannot stand in for completed work. Their native execution and affected
collections were deferred at R0777.

R1202 repairs the remaining positive replay-capacity fixture that omitted that
final outcome. It first observes raw-event capacity retained and the third row
unoffered, then supplies the explicit synthetic final-outcome fixture before
observing the freed slot. The bounded arm starts with independent unacknowledged
offer state, since the preceding uncapped arm already offered every row. The
named owned `node_channel` suite now passes; its actual evidence and limits live
in PEER-COLLAB.4.4.13.2.2.2.2.2.3.1.2.2.1. This is a synthetic ladder/capacity
control, not an actual producer result. Broader PG/demo/full checkpoint and
remote qualification remain under the publication owner; no provider, release
or macro qualification is promoted.
