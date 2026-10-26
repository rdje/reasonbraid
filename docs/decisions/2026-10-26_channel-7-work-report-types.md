---
answers:
  - What is the prepared channel-7 failure receipt shape?
  - Does WorkReportV7 change the active channel-6 or SDK1 vocabulary?
  - How do channel-7 reports handle legacy ignored fields and unknown usage?
  - Is the new failure receipt delivered and settled centrally yet?
---
# Channel-7 work-report types

Owner: PEER-COLLAB.4.3.2.2.2.3.6.2.3.2.1; REASONBRAID-REPAIR-0771.

ADR036 assigns a new message to a new channel version. R0771 prepares that
vocabulary in a separate core module instead of extending WorkReport's current
channel6 variants or changing SDK1's reason-only adapter failure. The active
server and Rust node remain6, with server window5/6. Server activation, frozen6
schemas/current7 publication and accounting are the next child, followed by
atomic terminal-failure journaling/emission and the later native batch.

WorkReportV7 has work_result, work_dead_lettered and work_failed. The failure
requires physical command_id, durable attempt_id and reason; usage is optional.
It represents definitive failed_known after dispatch or proven lookup failure,
not outcome_unknown or unused pre-dispatch allowance. It contains no answer or
reservation/cost/confidence authority. No failure message is read by the active
server merely because a Rust type exists.

WorkResultV7 keeps the existing domain inputs but omits legacy work_kind and
reservation_id. WorkUsageV7 contains only input/output tokens and wall-clock
seconds, omitting cost/confidence. Unknown fields are refused. Missing/null and
non-whole counts keep the current unknown-count behavior. Whole-count schema
constraints describe valid writers; the conservative reader still interprets
malformed counts as unknown. Conversions to existing internal WorkResult/
WorkUsage do not add measurements or change arithmetic. Explicit measured zero
remains distinct from unknown; a reason-only failure does not imply zero usage
or the operator's explicit zero-charge adjudication.

Selected core controls cover required/strict failure fields, v6 rejecting the
new kind while retaining its four compatibility fields, v7 refusing those fields,
unchanged success content/replacement/usage inputs, and absent/partial/non-whole
usage against a finite hold. Focused check4fb53f returns0: four passed, zero failed/ignored,86 filtered;
compile5m07s, selected execution0.00s. These are in-process
representation/arithmetic checks, not database, transport, version-window,
provider, billing, schema-publication or failure-delivery qualification. Those
remain6.2.3.2.2/.2.3/6.2.4/38.3. No macro qualification status is changed.

R0772 follows this contract-only stage with server7/frozen6 activation and
known-failure settlement. The Rust node's atomic failure emission remains next.
See docs/decisions/2026-10-26_server-7-known-failure-settlement.md for current
implementation and its pending runtime qualification.
