---
answers:
  - Which node channel versions does the server implementation now serve?
  - How does a known-failure receipt settle its server-owned reservation?
  - Does a late failure prevent another authorized attempt from answering?
  - Are channel6 extensions, enrolment and legacy reports preserved?
  - Does the Rust node already emit durable channel7 failure receipts?
  - What qualifies the current channel7 schema and runtime behavior?
---
# Server7 known-failure settlement

Owner: PEER-COLLAB.4.3.2.2.2.3.6.2.3.2.2; REASONBRAID-REPAIR-0772.

The server implementation moves to channel7 with6 served. New vocabulary is
WorkReportV7: work_failed plus strict success/usage types without the four
legacy ignored fields. Channel6 keeps WorkReport and its old reads. One kind
classifier carries request version into both tenant resolution and application;
7 validates recognized report shapes even without a resolvable target. Channel6
still records an unknown work_failed kind as an ordinary event, with no failure
settlement. No work-report fields are interpreted from extensions.

Before changing current publication,16 current6 message/payload schema files
were copied to schema/node-channel/6. They remain frozen. Version5 files remain
historical;5 is outside7/6's window. Both served versions preserve extension
validation, handshake serves, explicit enrolment and no dev secret. Unversioned
enrolment means retired5 and gets protocol_incompatible before token mutation.
Supported replacements delete any lost machine's legacy key. The unreachable
version5 secret writer is removed, not revived behind an unused branch.

The failure handler requires an authenticated, current fenced node and loads
only that node's physical command in the guarded tenant, with the same row lock
as result/retry administration. Only server-issued thread work has an accounting
effect. Physical command payload selects the immutable reservation; attempt_id,
reason and usage are part of the failure request hash, not hold-selection
credentials. The existing physical result idempotency slot serializes failure,
redelivery and contradictory success. Conservative terminal settlement reuses
existing arithmetic: one dispatched call, measured counts as supplied, unknown
metered counts at the held amount. The terminal work is quarantined, preserving
an earlier quarantine reason/time if one exists. The accepted physical receipt,
settlement and terminal fact commit together on the existing event transaction;
SQL failure rolls the transaction back. The report contributes no answer and
requires no new thread-contribution admission to account for a past attempt.

A known failure does not claim the logical-answer slot added in R0770. This is
deliberate: an older physical failure arriving after a risky retry was authorized
must not preempt that retry's valid answer. Each physical attempt still settles
only its own allowance. Another report cannot rewrite its settled usage. A
reason-only adapter failure is not a zero-use measurement or the operator's
explicit zero-charge adjudication. Unused pre-dispatch release remains separate.

The core-only ignored writer generates the current7 work report and item schemas
without compiling the server runtime. The current enrolment description is
aligned with explicit6/7 and retired5; its native schema equality remains later.
The item's false always-false flag description is corrected to ordinary false /
explicit administrator true with a fresh command/hold. Frozen6 keeps its exact
old bytes, with only this named description correction excluded from the new
structural comparison. No retry permission or field changed with that correction.
Historical6-versus5 schema checks now read frozen6 rather than current7.

The independent Python node follows published7's unchanged success shape and
passes its nine bounded-decision self-controls and the independence check's six
controls. The Rust node remains6 until atomic failure journaling/emission6.2.4;
old missing receipts still retain offered allowance. Server-first upgrade is
required. An older server lacks failure settlement and logical retry protection;
protocol readability is not operational rollback qualification.

Current authored HTTP controls cover malformed/missing-target and forged-id
reports,6 no-effect /7 settlement, unknown-token floors, measured elapsed time,
physical replay, contradictory success and no contribution. Window/enrolment
controls now exercise frozen6/current7, legacy secret removal and retired5
refusal. Raw success fixtures omit removed7 fields; explicit6 controls retain
all four compatibility fields and foreign-reservation refusal/ignore boundaries.
These runtime controls are unexecuted. Final syntax/format aa43e8 returns0;
core schema writer cf609e returns0 (38.17s, one selected writer,90 filtered),
and Python self-controls2b3c57 return0 (node9/checker6). Generated
work schemas are actual outputs, not a full server type/PG/version/frozen-node/
provider/billing/release pass. Native closure remains6.2.3.2.3/6.2.4/38.3.
G6/G7/G8 and all macro qualification statuses remain unchanged.

A separate owned source-derived risk6.2.3.2.3.1 checks whether an acknowledged
malformed work_result can read consumed because the view joins the raw stored
event before typed application validation. No actual capacity/dispatch effect is
claimed; it is scheduled before the later protocol milestone, not left unowned.
