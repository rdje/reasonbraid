# Offered work retains its central allowance

- **Type:** `decision` + central accounting repair
- **Date:** `2026-10-04`
- **Status:** `qualified` — durable offer retention repaired; authoritative
  failure settlement and atomic journaling remain separately owned
- **Owner / source:** `PEER-COLLAB.4.3.2.2.2.3.6.2.2`, REPAIR-0720;
  parent `9793f151a741860f02f548a1fc76432e9a639c17`

## The exposure boundary

REPAIR-0719 qualified an actual worker/SQLite/server/PostgreSQL gap: a synthetic
ordinary failure consumes a dispatch, but emits no contribution or usage result.
Its terminal dead letter does not mark an unknown outcome. At a supplied ledger
clock after expiry, the active unmeasured reservation no longer counted and the
entire ceiling could be lent again. The baseline and its limits remain in
`docs/decisions/2026-10-04_ordinary-failure-outlives-central-accounting.md`.

The server now marks a budget reservation `potentially_consumed_at` before it
returns work through the common handshake/poll replay producer. A response may
reach a node and cause a dispatch even if every later receipt is lost. The mark
is conservative exposure, not evidence of dispatch, measured tokens, or an
unknown provider outcome. Older served nodes need no new message to benefit.

The inbox offer and reservation exposure commit together. Re-offering preserves
both first instants. A replacement reservation is marked on its own first offer
even when possible-duplicate administration has retained the command's older
`offered_at`. The producer never creates a new reservation or renews its expiry.

Admission, spend breakers and admin usage share `budget::holding!`: active rows
count while unexpired, or after expiry with either `outcome_unknown_at` or
`potentially_consumed_at`. Settled usage and explicit release retain their
existing behavior. Exposure alone neither releases allowance nor invents usage.
The thread budget inspection includes the new timestamp only when present.

## Guard and row-lock order

Replay first resolves only node/inbox and card-import local/origin tenant
routing metadata; it declares actual namespaces rather than inferring that an
origin equals the executing node's owner. Each cursor
prefix declares its complete tenant set to the canonical transaction runner,
using Exclusive guards before any row locks. The producer checks every declared
scope, rechecks prefix binding, and locks affected ceilings in stable ID order,
then inbox cursors and bound reservation IDs in stable order. It samples database
`clock_timestamp()` after those waits, rechecks node binding, evaluates the wake
gate, and selects the eligible tail. Only that tail is exposed and offered.

This order preserves the existing Shared-guard writers. Possible-duplicate
administration locks inbox before ceiling; a bare ceiling-first offer would
invert its order. Exclusive guards serialize those writers before either row
lock class. Direct budget admission shares the ceiling lock and direct
settlement/release shares the reservation lock. No lease is acquired while
holding these guards and no external work occurs in the callback.

The runner's eight-tenant cap and existing lock/statement/total ceilings are
unchanged. Replay returns a cursor prefix rather than filtering out a ninth
scope and returning a later row that an ACK would skip. A fully evaluated empty
prefix may be passed internally; a wake hold stops delivery. Limits apply to
each guarded prefix, not a newly claimed hard bound for an entire multi-prefix
HTTP request. A commit error remains explicitly unconfirmed in the error chain:
no commands return and no automatic retry infers rollback.

Budgeted contribute/revise work is withheld when its reference is missing from
the ledger, terminal, expired, or bound to a different tenant/thread/ceiling.
Generic commands and budget-denied/null-reservation work retain their delivery
contract. Record/grant tenant mismatches are refused by minimal foreign-ID
binding probes; foreign policy is not decoded. An unknown/missing legacy grant
retains the prior behavior. Valid current authority, credential and role-execution
predicates remain required. Channel6/previous5 and SDK1 stay unchanged.

## Upgrade evidence and its limits

Migration `0127` adds the nullable marker. It backfills only active reservations
named by bound contribute/revise inbox rows with an existing `offered_at`, using
the earliest such instant, bounded below by the current reservation's creation. Expired and quarantined active offers are protected;
terminal, unoffered, generic and foreign references are not changed. All existing
reservation and inbox fields remain intact. Reapplying migrations is idempotent.

The command-wide offer timestamp survives possible-duplicate reservation
replacement. Backfill therefore conservatively protects that current reference;
it does not claim that the reference itself reached the node at that old instant.
Likewise, `0078` deliberately recorded no inferred historical offers: a legacy
NULL is not proof of never having been offered. This migration does not fabricate
missing evidence. Known exposure may reveal allowance already lent before
upgrade; retaining possible consumption can expose an overcommit rather than
silently erase it.

## Qualification

Seven actual disposable PostgreSQL suites qualify 137 distinct passes:
`node_work` 28, `node_channel` 60, `budget` 14, `migration_upgrade` 13,
`node_result_ordering` 7, `cards` 9 and `federation` 6. None failed, were ignored,
or were filtered. The final worker rerun passed all 28 after the named test-row
repair; six other suites retain qualification against unchanged shared
production/migration inputs. The three earlier passing suites also retain their
qualification after only the unrelated upgrade fixture changed.

Eleven new permanent controls cover offer/no-receipt retention, never-offered
expiry, replay idempotency, closed/foreign holds and generic/denied work,
observed ceiling/guard waits with post-wait expiry, offer-before-admission
ordering, eight-tenant cursor prefixes, the actual failed worker,
inspection/breaker agreement, authority binding and upgrade/backfill fidelity.
The imported execution control uses a raw bound import fixture with distinct
local/origin/node-owner namespaces; it qualifies routing and expiry, rather
than claiming an entire portable-card import workflow. The existing challenge control
now proves the original invitation settled and withheld, a distinct usable
revision reservation delivered, and the revision folded.

Strict all-target Clippy with `--locked -- -D warnings` passes for Core and
Server (reported 20m10s and 5m38s). Focused Core budget tests pass 7, with 79
other tests deliberately filtered. Full Server library tests pass 293, with
four declared ignores: three explicit schema writers and a Git environment
probe exercised by its parent control. Formatting, book/pages, documentation
paths and live-ledger checks return 0; mandatory commit hooks enforce completion.

The first lint retry returned 101 for `type_complexity` in the worker control's
six-field SQL result. A local named row type fixes it without changing the
query or assertions. The first library run returned 101 (292 passes, one
failure, four declared ignores) because the corrected expiry rustdoc changed
its generated schema description. The public schema writer returned 0; it
changed exactly `/$defs/ReservationReference/properties/expires_at/description`
in `work-item.schema.json`. All structural constraints and 14 frozen version-5
schemas are unchanged. This corrects an already-false ledger-lapse explanation;
reference bytes, dispatch validation and channel vocabulary are unchanged.
The exact final bank includes 336 source/book inputs plus 30 published schemas;
all 366 hashes match.

Earlier failed attempts remain pinned, not counted as qualification:

- The first PG compilation returned 101 before any test because the guarded
  callback captured a borrowed node ID requiring a static lifetime. The helper
  now owns its ID. Its cluster was stopped and its endpoint closed.
- The first runtime run passed channel 60 and worker 27, but failed the old
  challenge replay count. The stronger control above fixes that expectation;
  eligibility was not relaxed. The remaining five suites did not run.
- The next run passed work 28/channel 60/budget 14, then failed one of 13 upgrade
  controls because its legacy ceiling omitted required `policy_version`.
  Correcting that fixture against schema 0005 left production/migration inputs
  unchanged. The four-suite continuation then passed upgrade 13, result ordering
  7, cards 9 and federation 6, including the public view's expiry check,
  preserved identity/columns, old-field fidelity and migration idempotence.
- The first lint compilation was intentionally interrupted for the authority
  binding repair, returning 255. No Cargo/compiler residue remained.

All exact logs and per-attempt input banks remain in
`target/peer_central_exposure_final_proof.json`. Successful clusters are removed
by their supervisor. Independent native checks observed absent PostgreSQL PIDs
52531 and 69421, and refused connections to ports 54718 and 56416. Exact command
logs were recovered from retained outer output; the first three continuation
logs also match hashes recorded before removal. Retained failed clusters are
not point-in-time ledgers because later controls clear their tables. No
verification, PostgreSQL or diagnostic job remains.

The public `role_execution` view retains its identity and columns but evaluates
expiry at the current statement, after preceding transaction waits. Its actual
open-transaction upgrade probe observes old resolution after expiry before
127, and refusal after 127. A separate native compiler sample records 760
main-thread hits in procedural-macro dlopen/mapSegments/fcntl. It identifies the
sampled wait location; the kernel cause and full elapsed-span attribution
remain unproven.

No live provider, deployed database, price or billing accuracy is qualified.

A separate native test sample consumed rc0 and corrects the apparent startup
inference: the harness was running. All601 sampled test-thread hits were in
`TestServer::start → ApiState → Fetcher::from_config → reqwest build →
rustls_native_certs → Security` trust waiting. The native certificate worker
showed directory enumeration in597 of601 samples. No scanned directory, exact
kernel cause or full elapsed-span attribution is established. The89864-byte
sample is pinned in the current proof. Setup-cost qualification and repair are
owned by `.3.8`, after central receipt/journal work and before host admission,
preserving production TLS verification; this is distinct from the earlier
procedural-macro loading sample.

## Registry-read re-adjudication

The commit gate noticed that extracting replay renamed three census readers.
The canonical 2026-09-19 policy-registry verdict and its 2026-09-25 replay
adjudication still apply: `agent_profiles` and `profile_versions` derive their
tenant through `agent_roles`; `node_certificates` derives it through `nodes`.
The wake/profile read is keyed by the authenticated caller's own node/role,
and the certificate read checks that same node. Complete Exclusive tenant
guards and the rechecked node/role owner binding now precede both reads.

The generated comparison proves 31 tables before and after, with no table,
derivation or predicate-marker changes. Only those three `replay` reader labels
become `replay_prefix_in_tx`; every other baseline row is identical. There is
no additional shared policy-library reader or expanded disclosure scope.
The named five-document restating corpus was inspected; the historical dated
counts retain their qualifications and no current population correction is
needed. The baseline is refreshed after that adjudication, rather than treating
a constant count as proof of an unchanged surface. Census/check/self-test logs
and the comparison are retained in the final proof. The closing acceptance
evidence uses the required ticked boxes; no doctrine gate is bypassed.

## Remaining owned work

Protection is durable retention, not ordinary failure settlement. Late receipts
after in-place reservation replacement still require the runtime qualification
owned by `.6.2.3.1`, then compatible authoritative failure reporting/settlement
under `.6.2.3.2`, and atomic node receipt journaling/delivery under `.6.2.4`.
Existing explicit operator zero-charge/full-hold adjudication remains distinct
from a reason-only ordinary SDK failure.

A separate source-derived risk is owned by `.3.7`, scheduled next after this
leaf: the recruitment helper used by guarded card import/remote join still
compares expiry with transaction-start `now()`. Its runtime effect is not yet
qualified. This leaf qualifies the delivery view's statement-time evaluation;
it does not claim to repair those separate caller boundaries.
