---
answers:
  - How are late results bound to a possible-duplicate retry reservation?
  - Which command id does possible-duplicate replay return?
  - Can two physical retry results contribute twice to one logical work item?
  - Are old overwritten retry bindings reconstructed automatically?
  - Does immutable retry identity change SDK1 or frozen node report fields?
---
# Retry commands keep their own reservations

Owner: PEER-COLLAB.4.3.2.2.2.3.6.2.3.1.1; REASONBRAID-REPAIR-0770.

The source finding is an identity collision: possible-duplicate replay replaced
reservation in the same inbox command's JSON, while settlement read the current
server-owned payload. A delayed result still naming that command could therefore
select the new hold and its physical result slot. Node attempt ids are optional,
and the old reservation_id compatibility field is deliberately ignored. Neither
is a trustworthy missing server-owned dispatch generation. This is a source
finding; no native wrong-charge or duplicate-contribution result is claimed.

The replay now creates a new physical command with a new cursor and reservation,
copying the existing work and admission metadata with the same refreshed decision
time/epoch convention. The original remains quarantined with its original JSON,
hold and delivery history. Its only changed metadata is superseded_by_command_id.
The response keeps its fields but command_id identifies the newly issued command.
Plain replay still returns the submitted id. A superseded parent's plain replay
returns409; possible-duplicate replay refuses it without allocating another hold.
A later risky retry names its own current command, not an older ancestor.

Migration0128 adds two nullable private inbox columns: work_root_command_id and
superseded_by_command_id. NULL root means self, including existing rows. The
already-expanded node_inbox_state view retains its prior columns/order, states
and dependent views: no refreshed star expansion is needed because this metadata
is private. No new table, work payload/report field, protocol or SDK shape is
introduced. There is no fabricated backfill of overwritten historical bindings.

A result locks its physical node/tenant-bound inbox row before its unchanged
physical idempotency claim. A separate work-outcome:<node>:<root> claim has a stable
hash of its server-owned logical identity, excluding attempt content and usage.
The first fresh physical report reaching it owns the logical domain outcome,
including a domain refusal; its marker, physical outcome, authorization/effects
and own settlement commit on the same existing event transaction. Another
physical report stores invalid_transition as its own refusal and settles its own
hold. Re-emitting one physical result still takes the ordinary replay path.
SQL failures still roll the event transaction back. No client-supplied accounting
id selects a reservation, and unknown usage still charges at its reserved bound.

The administrator's terminal-outcome lookup sets the transaction-local RLS claim
for its admitted tenant. It checks both the new logical slot and the old root's
physical slot, preserving known pre-upgrade results. Existing caller scopes,
retirement/binding checks, one operation budget, denied admissions, audit operation
kind/reason and fresh-reservation budget policy remain. An administrative retry
admitted before a concurrent answer can still run the explicitly authorized
provider attempt; the logical outcome gate prevents a second domain answer, not
all possible duplicate provider execution.

Current authored controls cover both old/new receipt orders with an actual fake
worker, original JSON retention, forged ignored accounting id, independent usage
settlement, redelivery, one contribution and superseded-parent refusal. Existing
current administration/replacement assertions now follow fresh command ids and
local operations. These controls are unexecuted; the small cargo fmt syntax/
format smoke does not establish SQL migration, type, runtime, frozen-node or
rollback compatibility. Those remain6.2.3.1.2/38.3 for the later batch. Historical
R0756 qualification retains its original population and does not qualify R0770.

Historical reconciliation6.2.3.1.3 owns pre-upgrade in-place replays. Their old
payloads may have been overwritten, so this prospective repair cannot identify
missing generations without retained independent evidence. Do not infer unknown
historical charges as zero or reassign a late report speculatively. An older
server binary also lacks the new logical-outcome gate even though it can read the
expanded schema; release/rollback qualification must account for this boundary.

The normal timestamp hook blocked the initial INSERT SELECT draft because its
VALUES-only parser no longer found the established decided_at adjudication. The
final write uses explicit VALUES from the locked typed parent and keeps that
existing database-clock judgment; the focused census and final syntax smoke pass.
A minimal VALUES/SELECT diagnostic establishes the parser limit. Later owner
6.2.3.1.4 must extend it or refuse unsupported shapes rather than dropping the
adjudication. No generalized omission count or native timestamp claim is made.
