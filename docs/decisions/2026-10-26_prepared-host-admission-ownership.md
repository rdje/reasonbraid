---
answers:
  - What does Node prepare_host_turn check before holding an original parent locally?
  - Can concurrent or repeated physical operations create duplicate host allowance?
  - Can a copied scope or caller-selected reservation fabricate PreparedHostTurn ownership?
  - What happens to partial scope writes, cancellation and dropping a prepared owner?
  - Does prepared node admission enable the actual trusted producer or ordinary worker?
---
# Prepared host admission ownership

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.2; REASONBRAID-REPAIR-0798.

R0797 supplies the checked same-connection cached reader. e8885f/df07bb/cdc81a/
a54a55 recover original scope insertion, own-tenant epoch/cache evaluation,
Node readiness and LocalBudget. The trusted issuer needs original physical
binding, fresh admission and one legitimate local root hold together; public
scope data or a caller dictionary cannot create that ownership.

Node::prepare_host_turn takes an existing prepared attempt, finite host limits,
deadline and the trusted caller's Arc LocalBudget. Its state read guard requires
Schedulable and remains held through preparation. A Journal IMMEDIATE transaction
samples local time after locking, reads the original command/tenant/operation,
uses checked metadata/epoch/server-clock decoding, and requires a current cached
allow that is neither stale nor future-dated. The existing canonical scope SQL
is now a private borrowed-connection writer, preserving public scope API begin/
commit, original metadata/parent/subset/window and exact duration rules.

The issuer additionally requires all four original parent amounts exact finite
signed integers and a finite node-local ceiling. It reserves the original parent
against local headroom, independently of smaller inner maxima. Scope insertion
rolls back on refusal. Existing host scope or any non-prepared attempt on the
physical operation refuses another preparation; old low-level scope data cannot
be adopted as a fresh owner. Concurrent preparations serialize to one scope and
one debit. No new schema or historical backfill is required.

PreparedHostTurn has private fields, no public constructor/Clone/serde and a
redacted Debug. It retains original Node/scope/parent and that exact Arc local
ledger. Its getters return read-only data, not authority. It starts no producer,
adapter, guest, call hold or outer Dispatch. Preparation is as-of, with actual
fresh per-call boundary checks/producer identity still required in.3, and owned
cleanup/terminal settlement in.4. No ordinary worker/rb-node opt-in occurs.

Dropping a returned owner or cancellation after local reservation does not
infer unused work/refund. On an explicit commit error, this path has dispatched
nothing and returns no token, so its known never-dispatched local hold releases.
This branch is source/type checked, not an exercised commit-fault/cancellation
control. Lost-owner/restart, actual producer custody and later native fault/
central/old-binary qualification remain3.3.4/full CI38.3 before live activation.

Focused cargo test -p reasonbraid-node --test worker_delivery
prepared_host_admission --locked:4a227e actual0/full,1pass/0fail/9filtered,
1m15s compile/0.20s test. No Rust changed after launch. Native process/log/result
retained target/prepared_host_admission_2026-10-26/run-1. It uses actual Node
readiness via loopback HTTP stub and isolated SQLite; no provider/PG/VM starts.
Positive competing prepares select one owner/full root, retain original physical
binding and prepared attempt, refuse a second prepared attempt's same operation,
produce no outgoing event and retain the charge after owner drop. Fourteen
refusal cases cover offline, missing decision, stale/future cache, changed/
missing/negative own-tenant epoch, unbounded parent/local ceiling, local cap,
past deadline, excessive scope, existing low-level scope and prior dispatch;
all retain original attempt/history, no new partial scope/debit or event.

010460 identifies the existing duration-only STORAGE-LOCALITY exception at the
old monolithic scope file. Move the exact same reason to host_budget/scope.rs
with the unchanged precision expression; no scanner weakening, new filesystem
exception or broad policy change. Journal clock docs now distinguish generic
caller timestamps from this private node-admission snapshot. The book documents
preparation versus actual dispatch authority and original root ownership.
README objective/layout/commands, Rust8/Python7/SDK1/server source8/7/journal10
and macro statuses unchanged; no fresh Rustdoc/full suite/strict lint run or
generic lesson promoted. Actual trusted producer integration follows after
clean commit; native/live gates and historical P1 remain owned.
