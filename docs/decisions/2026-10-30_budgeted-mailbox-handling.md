---
answers:
  - How will an authenticated node handle its role mailbox without borrowing thread authority?
  - When does an automatic reply acknowledge its input message?
  - How will mailbox handling bound spending, replay and automatic reply chains?
  - Which channel version and compatibility steps does mailbox automation require?
---
# Budgeted mailbox handling

- Type: decision
- Status: accepted implementation design; no mailbox automation enabled
- Owner: PEER-COLLAB.4.4.1; REASONBRAID-DOC-0316
- Date: 2026-10-30
- Requirements: ROADMAP10.6–10.7,11.1–11.4,14,17.6–17.7;
  PEER-COLLAB.4.1/.4.4 and PARTICIPATION.2.8/.2.9; ADR-036.

The October3 agent-side decision requires explicit recipient opt-in, current
workload binding, central and local reservation, and one transaction for any
reply, send quota, handling accounting and input acknowledgement. This record
specifies that mechanism. It supersedes that decision's proposed mailbox
channel7 number: the implementation now serves8/7, so this new vocabulary is9.
It does not enable a provider or widen repository authority.

## Current contracts and why a separate path is necessary

| Contract | Current source and consequence |
| --- | --- |
| Role-owned mailbox | migrations/0122_role_messages.sql and messages::Stored/page/acknowledge in crates/reasonbraid-server/src/messages.rs: tenant-bound recipient, ordered by created_at/message_id, whole bodies through65536 UTF-8 bytes, acknowledgement distinct from expiry. A sender may be a person; a recipient is a role. |
| Guarded sending | send_message in crates/reasonbraid-server/src/api.rs: MessageSend admission, recipient/retirement/refusal/reply visibility and sender quota precede insert in one tenant-guard transaction. Calling this HTTP route and then ACK is not atomic handling. |
| Current execution binding | role_execution in migrations/0127_budget_potentially_consumed.sql and dispatch_work_in_tx/fold in api.rs: resolve actual node at evaluation time. Local roles normally resolve to their role id; imported execution may resolve differently or to no node. Do not invent agent_roles.node_id or accept an arbitrary role header. |
| Authenticated lease | verify_cert_proof and verify_fencing_in_tx in crates/reasonbraid-server/src/node_channel.rs: certificate-backed handshake, server-issued fencing token/epoch, locked live-lease check against advancing database time. A pre-check before a waited transaction is insufficient. |
| Thread-specific storage | migrations/0003_node_inbox.sql,0005_budget.sql, core work.rs, Node journal work_items and worker tick: inbox, command and reservation have required thread ids; only contribute/revise are executed. No mailbox body may ride an ignored non-work command or a fabricated thread. |
| Original producer custody | worker/task.rs and guest_adapter/task_work.rs in crates/reasonbraid-node/src: actual original join/private finish, frozen terminal and durable event are separate boundaries. A copied work/result/receipt cannot create an execution owner. |
| Current task capacity | scripts/harness_guest_task_input.py accepts only the fixed contribution envelope, at most32768 encoded bytes and16384 objective bytes; answer projection is at most32768 bytes. This profile cannot represent every valid64 KiB mailbox message or answer. |
| Version and accounting | core work_v8.rs, node channel constants and ADR-036: independent optional measured counts, strict8/7 vocabulary, one-version window. An extension cannot carry work, spend or authority. |

The source map is a design review, not a runtime security verdict. Existing
messages/channel/budget/worker tests provide reusable fixtures; their old passes
do not qualify these proposed changes. The current operator task CLI is
implemented with focused synthetic checks. Mailbox delivery remains absent.

## Prepared input follow-through — R1065

PEER-COLLAB.4.4.2.1 implements core input DATA, not mailbox automation:
MailboxBody and MailboxMessageRef enforce finite exact UTF-8 text/reference
bounds, and MailboxInputMessage validates the closed role-to-role source shape,
expiry ordering and reply target through named parts and serde. Existing tenant
and role identifiers keep their strong types. Invitations/person senders and
unknown configuration/authority fields do not fit the input vocabulary.

The reference wraps an existing opaque role_messages key, not a newly minted ID
family. The current producer writes msg_ plus Uuid.simple(); normalizing that
text through the generic UUID display would change the SQL key. Preserve its
exact spelling. New identifier families still follow the existing id_family
policy. The 1024-byte reference limit bounds this prepared automation shape and
does not change legacy REST storage. Body data inherits the existing 65536-byte
limit. JSON Schema character bounds do not replace runtime UTF-8 byte validation.

Structural validity is not source authentication, current eligibility, budget,
execution or completion proof. Report and finite-limit primitives are added below; handling primitives follow below;
command and encoded-bound data follow below; the present 8/7 channel, profile,
server grant/actions and schema files are unchanged. Focused evidence and limits
are recorded once in the owning leaf; public example is in the messages book.

## Prepared report follow-through — R1066

PEER-COLLAB.4.4.2.2 adds original-attempt report DATA, not a channel endpoint.
The new MailboxCommandId family follows id_family! with the distinct mbc prefix;
existing ProviderAttemptId correlates the original local attempt. Reports name
no tenant, input, root or reservation selector: those bindings come from the
stored original command. The surrounding durable event owns replay identity.

Closed answer, known_failure, nonpublishable and outcome_unknown shapes carry
bounded exact answer data or named reasons, never arbitrary invalid output.
Independent optional whole nonnegative counts preserve zero, unknown and
above-hold values without clamping or default calls. Invalid scalars and unknown
fields refuse. Projected counts are not authenticated measurement or a charge;
an unknown outcome retains complete applicable holds even with reported zeros.

Finite limit and handling primitives are added below. The
command data and encoded bounds follow below; ledger and actual custody integration remain .3–.9. Current 8/7
schemas and decoders are unchanged. Focused evidence/limits live in the owning
leaf, with the prepared report example and reason vocabulary in the messages book.

## Prepared finite-limit follow-through — R1067

PEER-COLLAB.4.4.2.3.1 implements finite DATA and pure boundary checks. Required
four-dimension MailboxResources distinguishes a hard zero ceiling from unknown
usage, with lossless shared BudgetDimensions projection and rejection of any
unmetered dimension on conversion back. Immutable MailboxLimits checks that
root covers attempt, call/wall and concurrency are positive, and expiry follows
issuance. Named parts remain raw construction data until validated.

Caller-supplied issuer-clock applicability is start-inclusive/end-exclusive;
checked next reply depth cannot wrap/reset, and a slot check uses an active count
that the caller must lock/update atomically. Zero maximum reply depth permits
no automatic reply. No helper authenticates a clock/count/root, installs policy,
reserves headroom or releases an unknown hold at expiry. Handling/accounting
primitives/command data/encoded bounds follow below; actual service/
runtime enforcement .3–.9. Current 8/7 is unchanged. Focused evidence/limits are
recorded once in the owning leaf; examples are in the messages book.

## Prepared handling follow-through — R1068

PEER-COLLAB.4.4.2.3.2 implements pure handling transitions and accounting decisions,
not an authenticated ledger. Original private reservation may be exposed or
released; exposure/receipt remains distinct from dispatch and input ACK. Offered
or received commands may close with an answer, named known no-reply or sticky
unknown outcome. Unknown/closed states have no ordinary outgoing transition or
retry. Exact replay is an original fingerprint-matched receipt, not a state flag.

Open/unknown states retain full original holds even with reported zeros. Known
outcomes use shared unknown_charged_at: missing dimensions cost the original
held amount, zero and over-hold observations are preserved. Only certified
private never-exposed cancellation uses direct release. Explicit authorized
adjudication remains separate and must include the new mailbox ledger in .3–.4,
without restarting the original physical command or overwriting its history.

States use closed struct variants, including empty ones. The selected control
caught tagged unit variants accepting extra fields despite enum strictness;
changing their representation preserved JSON and passed the same control.
Reusable parser lesson is in docs/knowledge/a-tagged-unit-variant-needs-a-closed-field-control.md.
Actual checks/limits live once in the owning leaf; the book explains state,
no-reply and charge examples. Command data/encoded bounds follow below; actual
ledger/authority/producer .3–.9 remain pending; current 8/7 is unchanged.

## Prepared command follow-through — R1069

PEER-COLLAB.4.4.2.4.1 composes immutable MailboxCommandData from named parts:
physical command/input, exact root message/depth/finite limits, central hold/
window, positive server policy version, original claim audit and lease epoch.
New MailboxReservationId follows id_family! with distinct mrv prefix. Actual
node identity/fencing remain authenticated server/channel context, avoiding a
fabricated node identifier or credential in work data. Local profile/provider/
path selection remains protected local policy, never payload configuration.

Validation enforces root0=self, inherited reply/different root/permitted next
depth, positive held call/time, attempt coverage and reservation window inside
both source and root windows. Full valid body data remains exact; raw parts
are not cross-part-validated until converted. Structural checks do not establish
source/root existence/inheritance, current authority/policy/lease or actual
central/local held headroom. Those require original guarded ledger/custody.

Encoded bounds/readers follow below; actual transport/profile/service remains
.3–.9. Current 8/7 schemas and decoders are unchanged. Focused evidence/limits
live once in the owning leaf; the messages book gives the full prepared JSON.

## Prepared encoded-bound follow-through — R1070

PEER-COLLAB.4.4.2.4.2 adds bounded command/report from_json_slice readers. They
reject byte excess before serde and return sanitized size/position errors without
participant values or an underlying error chain. Scalar/cross-part validity and
all authority/custody boundaries remain separate. Generic serde does not provide
this pre-decode cap; actual carrier buffers/frames need their own earlier bound.

The compact canonical command allowance is413049 bytes: sixfold maximum body+
three references (411648), plus1401 fixed metadata (keys431, punctuation206,
canonical IDs242, six UTC timestamps198, numeric widths309, longest kind15).
The report allowance and fixed/non-answer components are the gated visible
contract table in docs/book/src/messages.md (Prepared encoded JSON bounds).
R1080 corrects the original prose arithmetic, which was100 bytes high; runtime
source and decoder were already correct. The tracked maximum-report witness
now consumes the published values as well as checking exact-cap/excess behavior,
so another copied-number drift fails. Exact correction evidence/limits live in
PEER-COLLAB.4.4.3.2.2.3.3.2.1; no report limit or runtime behavior changed. Arbitrary
whitespace/alternate spellings consume the finite allowance; future transport
wrappers must add/review their own overhead. No source text is truncated.

This closes the selected pure core contracts only. Actual storage/guarded
accounting/endpoints/policy/journal/producer/profile/9 integration remain .3–.9;
full native/broad/remote/live claims remain separately owned. Current 8/7 schema
publication/decoder and the smaller contribution profile are unchanged. Exact
focused evidence/limits live once in the leaf; the messages book gives the
analytical table, fixtures' scope and reader contract.

## Explicit authority follow-through — R1071

PEER-COLLAB.4.4.3.1 adds MessageHandle/message_handle to the core wire/action
registry and the actual evaluator's tenant-only arm. The shared action coverage
and grant/boundary subset rules keep it independent of TenantAdmin, MessageSend
and thread authority. Handling never implies a send grant. Default enrollment
action arrays remain unchanged; no old/new default boundary or grant is widened.

This is recognized permission vocabulary/evaluation, not a handling endpoint,
policy/allocation install or dispatch. Actual same-tenant role/lease eligibility,
finite central/local headroom and protected recipient opt-in remain later guarded
services. Explicit provisioning must respect real root/boundary/grant authority;
public standalone issuance locks alone do not authenticate an issuer. Exact
focused checks/limits live in the owning leaf, with current book action examples.

## Policy-storage follow-through — R1073

PEER-COLLAB.4.4.3.2.2.1 adds0131 policy versions and current recipient allocation
selection, with no default rows or grants. SQL finite-resource/coverage checks
mirror the prepared four-dimension contract; versions include enabled, total/
attempt/root caps, depth/concurrency and finite window/audit metadata. The storage
counter is positive signed bigint. Versions cannot be updated; allocation identity
is fixed and its version cannot move backwards. New versions never imply a reset
of cross-version charges/unknown holds; actual ledger enforcement remains3.4–3.5.

Composite tenant-role/audit references and exact allocation version reference
hold data scope. The new authorization-record pair index is expand-safe because
record_id was already globally primary. An audit reference is not live issuer
admission or an execution permit. Actual policy provisioning still needs3.7.

Both tables are immediately classified/carried with own-tenant predicates, operator
SELECT/INSERT instructions and34 affected explicit fixture plans across server,
CLI and MCP (one unrelated RLS-only plan unchanged). The existing cleanup helper remains strict. Carried DAG
is identities/audit→versions→allocation, no sequences/self-reference. One selected
owned native control exercises the actual migration/constraints/order/cleanup;
exact evidence/limits live in the leaf, not a full relocation/runtime claim.
Root storage follows below; physical schema, services and authenticated execution remain pending .3–.9;
current8/7/SDK/profile is unchanged. Public contract/examples are in the book.

## Root-storage follow-through — R1074

PEER-COLLAB.4.4.3.2.2.2 adds0132 immutable mailbox_roots. Composite original
message/tenant/founding-recipient, original policy-version and audit keys bind
portable data provenance. Aggregate resources, maximum depth and concurrency
resolve through the immutable founding version; a current allocation advance
cannot enlarge old root limits. No duplicate mutable cap fields are stored.
Finite root issuance/deadline must fit both original source and policy windows;
all UPDATE refuses. No new rows, default policy, permission or runtime activation.

The original message triple index is expand-safe because message_id is already
globally primary. Carry classification/own-tenant selection/operator instructions
and all affected repo-wide checked cleanup plans accompany the migration. Source,
policy and audit precede root in the acyclic carried graph, with no assigned key.
The focused policy-storage cleanup also names its new child; the helper is not
weakened. Exact selected native evidence and limits belong to the task record.

This storage slice supplies root data. The R1089/R1090 guarded services below
derive direct admission and preserve known roots/depth for manual replies into
an existing chain, so ordinary messaging cannot reset automation limits.
R1092 below owns atomic missed pre-root catch-up. Missing
or copied metadata cannot create an original owner or permit. Reservation,
unknown holds, tenant-wide sums and actual relocation/custody remain3.4–.6 before
activation; current8/7/profile/SDK stays unchanged. Book examples show original
version lookup and the distinction from live admission.

## Lineage/admission and site provenance follow-through — R1075

PEER-COLLAB.4.4.3.2.2.3.1 adds0133 immutable message-root lineage and logical
admission identity, with immediate carry/operator/fixture integration. Exact
message/tenant/recipient and original-root keys hold data scope. Root depth is
zero; inherited data requires a reply and positive representable depth, or an
explicit null-depth automation stop for manual descendants beyond the supported
range. A stopped descendant retains its root and cannot admit paid handling.
The guarded services below own real direct ancestry/depth derivation and manual
propagation; R1092 below owns missed pre-root catch-up. The schema alone cannot
prove those premises or prevent a caller from fabricating untrusted history.

Logical handling is unique per tenant/input/recipient, references original
lineage and an initial same-tenant audit, and records a finite time inside source
and root windows with next reply inside the original depth cap. Both record
families refuse UPDATE. Physical policy/reservation/issuing-lease/lifecycle and
once receipts remain later schema; no new rows/grants/runtime activation.

Before DDL, the physical provenance decision is explicit: carried history is not
site dispatch authority. An excluded site-local original binding will reference
its carried command and local node, created only by the guarded original claim,
never import. No carried FK points into excluded node/lease state. Coincident
node ids/epochs after import cannot recreate that binding. Original issuing epoch
is correlation/history; current authenticated lease/token/credential proof is a
separate live gate, including for late original reports. No database row can
reconstruct original host custody or completion proof. This local binding is a
planned requirement in .3.2/4/6, not an implemented guard or qualified transfer.

Exact focused evidence and limits live in the owning leaf. Book examples show
depth stops and lineage versus admission; guarded inheritance/accounting/full
relocation remain3.3–.6 and current8/7/profile/SDK is unchanged.

## Original physical binding follow-through — R1076

PEER-COLLAB.4.4.3.2.2.3.2.1 adds0134 immutable mailbox_commands with one unique
original reservation, exact logical/recipient-policy/audit tenant-scoped keys,
original node/positive issuing epoch as portable history, full finite held
resources/window and exact source-body SHA-256. Structural checks bind source,
root, recipient policy, admission order, depth and complete UTF-8 body. No rows,
grants, aggregate reservation, mutable execution state or runtime activation.

mailbox_local_bindings is excluded site state, a child of carried command and
same-tenant local node. Its original node/epoch and finite binding time must match
command history; all UPDATE refuses. The node/tenant pair index is expand-safe
because node_id was globally primary. No carried FK points into site state and
export does not carry the binding. The future guarded original claim alone
creates it; import/delivery must not reconstruct it from metadata. Current live
lease proof remains separate from the original issuing epoch. No row is actual
host custody or completion proof, and no endpoint uses this schema yet.

Mutable command accounting follows in .3.2.2.2, with no invented historical
backfill. Its absence/invalidity means unknown/ineligible and full original hold
retained. Future3.4/3.5 must sum from all immutable commands with fail-closed
left-joined accounting, never silently omit a missing child or release at expiry.
Actual guarded claim writes command/accounting/local binding atomically. Exact
claim/report fingerprints/receipts and unique logical answer remain .3.3.

Immediate table verdicts, carried-command selector/operator instructions and
repo-wide explicit cleanup accompany the migration. Exact focused native evidence
and limits live in the task record; complete relocation and actual guarded
source/authority/custody/dispatch remain later3.3–.9. Current8/7/profile/SDK stays
unchanged. Book examples explain history versus local binding and missing-state
accounting without claiming live admission.

## Accounting-storage follow-through — R1078

PEER-COLLAB.4.4.3.2.2.3.2.2.2 adds0135 carried command accounting and the
read-only effective-hold view. Strict raw optional usage preserves missing/null
as unknown, explicit zero and overrun, and rejects unknown keys even null.
Known charge overlays measured dimensions onto the immutable original full hold;
unknown keeps its full hold regardless of observations. Missing/invalid child
also counts full held, independent of expiry. No historical rows are guessed.

A pure typed composite-row validator is reused by write guard and effective
view. It checks original command scope, finite/order/window metadata, closed
state shapes, original attempt/reason and exact conservative charge. Ordinary
UPDATE edges match prepared core, original identity/recorded time and first
exposure/receipt are fixed, terminal states closed. Valid historical terminal
INSERT is allowed as carried data, never as a new issuer or dispatch permission.
Explicit adjudication remains a separate authorized history-preserving service.

Immediate carry/verdict/operator table SELECT+INSERT/view SELECT and all affected
repo-wide cleanup plans accompany the migration. Native structural historical
fixtures prove no past/current authority, actual execution or import custody;
exact focused results/limits live in the leaf. Book examples distinguish raw
observations, effective dimensions and live admission. Actual guarded allocation/
root/tenant breaker sums and once settlement/reply/replay remain3.3–.9, and current
thread engine/channel8/7/profile/SDK remain unchanged.

## Claim-storage follow-through — R1079

PEER-COLLAB.4.4.3.2.2.3.3.1 adds0136 immutable claim correlation: existing
generic client RequestId, exact32-byte fingerprint, derived tenant/recipient,
original node/issuing epoch, saved version/audit/time and original offered command
or stable empty result. Offered records match original command scope/window;
request and non-null command are each unique. No rows/grants/endpoint activation.
The actual closed request/hash/context contract and guarded replay remain4/7;
SQL fingerprint/version data is no authority or current carrier activation.

Tenant original-claim history is carried, unlike generic control API site
idempotency. It never creates local binding/accounting/hold/producer. Body replay
must separately prove original issuing epoch, current authenticated proof, actual
site-local binding and all live admission gates. A newer current lease may send
a late original report separately, without receiving permission to redispatch
an old command body. No copied receipt creates original host custody/proof.

Immediate carry/verdict/operator/all affected cleanup integration accompanies
schema. Exact structural native evidence/limits belong to the leaf, not an HTTP
replay/conflict or full import qualification. Book examples show original empty
and offered correlations; report receipts/once logical answer are next3.3.2,
with actual guarded services/runtime later3.3–.9/current8/7 unchanged.

## Report and shared answer-key storage — R1081

PEER-COLLAB.4.4.3.2.2.3.3.2.2 adds0137 immutable original report receipts and
mailbox_answers. Receipts retain the existing event/command/attempt identities,
complete bounded canonical typed JSON and its UTF-8 SHA-256, scoped valid terminal
accounting, accepted node/epoch/version/audit/time and original reply if answered.
Known observations agree with accounting; late unknown observations never
release the original hold. Actual source-derived reply/body and existing finite
input ACK are structural requirements for an answered receipt. A partial unique
index refuses another ordinary answered receipt for the logical input.

The once-only publication identity is a separate immutable logical answer key.
It is shared by future completion and explicitly authorized adjudication, so
an unknown receipt remains immutable if its saved answer is later published.
The binding preserves exact original report/source/reply and finite root/source
window/publication/ACK correlation. No permission-selecting flag or answer row
grants authority or changes unknown accounting. Services must atomically commit
the shared key with reply/quota/ACK and applicable settlement/correction; missing
binding under answered history means incomplete/ineligible, never permission
for another answer. Complete-transfer validation owns required-child presence.

The carried graph is accounting/logical/messages/audit→receipt→answer, with no
reverse receipt FK, cycles or excluded-site key. Carry/verdict/operator and
affected fixture plans accompany schema. No rows/grants/runtime activation.
Exact focused evidence/limits belong to the leaf; book examples distinguish
acceptance and later publication. Guarded services/endpoints/adjudication/full
relocation remain3.3–.9 and current8/7/profile/SDK remains unchanged.

## Shared transactional input ACK — R1082

PEER-COLLAB.4.4.3.3.1 fixes the ordinary ACK's confirmed stale-clock boundary.
The original statement used now() before a possible input-row wait, allowing
a request to commit an acknowledgement after expiry with an earlier timestamp.
The actual public native RED and repaired control belong to the owning leaf.

The primitive now requires the caller's retained transaction, locks the exact
tenant/input/recipient, preserves an existing first ACK, then samples advancing
database time and binds that single instant to a new ACK. It cannot commit.
The ordinary HTTP route owns the cancellation-safe transaction/shared tenant
guard and fresh retirement recheck, and consumes COMMIT before success. Missing,
expired and original replay contracts remain. Shared send/quota/refusal and
actual multi-effect automatic completion remain3.3.2–.3/3.4/4; current8/7 stays
unchanged. Book describes the waited-expiry refusal and commit-failure behavior.

## Sender quota lock before admission time — R1083

PEER-COLLAB.4.4.3.3.2.1 fixes the ordinary send's confirmed pre-quota clock
boundary. Actual public RED reproduces a message/quota use and allowed audit
after the sender grant expires during its quota-row wait. The route now retains
that row lock after replay lookup and before sampling new admission time.
Authorization, message validation/refusal, quota accounting and insert retain
their ordinary order. One private lock query serves both prelock and existing
quota checks; other callers' check behavior is unchanged.

Prelock records row presence only, never permission or a quota use. Captured
absence stays a later fail-closed quota refusal even if a configuration row
appears meanwhile, avoiding a new wait after the admission clock. Replay remains
before quota locking. Exact focused evidence/limits belong to the leaf; book
explains waited grant expiry, retained refusal audits and missing configuration.
Quota recording-contract clarification/shared send extraction remain3.3.2.2–.3,
refusal coordination3.3.3 and actual automatic completion3.4/4. Current8/7/SDK
and actual provider behavior stay unchanged.

## Commit evidence boundary — R1084

PEER-COLLAB.4.4.3.3.2.2.1 corrects overly broad book wording introduced by
R1082/R1083. The ACK native deferred-constraint fault proves a database-rejected
commit leaves no ACK. It does not establish rollback for a lost COMMIT
acknowledgement. The existing authority transaction contract explicitly treats
commit errors/deadlines as unconfirmed, and the ordinary send/ACK direct commit
paths likewise cannot infer rollback from a generic storage error.

The book now distinguishes definite database rejection from an unconfirmed
outcome. Reconciliation retains the original send key/exact payload or original
ACK message ID; an error supplies no new execution identity or permission.
This is documentation correction only. Original native evidence is preserved,
with no network-fault or lost-acknowledgement qualification added; that work
remains separately owned .9/38.3. No API, error mapping or transaction changes.

## Quota recording contract clarification — R1085

PEER-COLLAB.4.4.3.3.2.2.2 corrects source documentation that claimed both
Exceeded and Unconfigured had already written a quota event. Original
PHASE7.1.3.2 explicitly records that missing configuration writes nothing in
quota_events. The initial e7531b5f function, existing invite control, quota-id
foreign key and R1083 actual missing-sender native branch agree. This is a
source-prose defect, not an omitted required event or a new recording policy.

Configured quota use/ceiling-denial events belong to the caller's transaction;
missing configuration is a typed refusal with no quota row/event. Other outcome
and authorization records belong to each caller: ordinary new send retains its
authorization decision, while the existing MCP write gate counts admitted calls
in its prior transaction (the 2026-09-19 call-versus-effect decision). Preserve
those different units rather than promise that every refusal writes a quota
denial or every quota counts committed domain effects.

Comments now describe actual bindings/default lookup without stale wired/unwired
member counts. Book examples distinguish sender403/429/503 and own-tenant event
inspection. Non-document Rust lines and runtime behavior remain unchanged;
exact focused source/prose/format evidence and retained native limits belong to
the leaf. Shared send extraction2.3/refusal3.3.3 and actual automation remain next.

## Shared caller-owned send primitive — R1086

PEER-COLLAB.4.4.3.3.2.3 moves ordinary send admission into a private messages
module, taking the caller's retained transaction and actual guard/derived
principal contract. Input check/key lookup, replay before quota, retained quota
prelock/post-wait DB authorization, recipient/retirement/reply visibility/refusal,
quota and insert are reused. Provisional Inserted/Existing/KeyConflict/logical
Refused data is separate from storage failures. Existing is not fingerprint-
matched replay or original completion proof. The helper never commits, rolls
back, acquires a pool connection or calls HTTP.

The ordinary API keeps preflight/enrollment/guard and response mapping, commits
logical outcomes, and rolls back collision work before scoped winner lookup and
exact comparison. Storage errors abort provisional composition with existing
permanent-input/generic storage classification. Caller-owned send/quota/ACK can
therefore compose on one transaction; actual automatic fields/authority/root/
accounting/once-key/receipt completion still require3.4/4, with no new permission.

The focused private native control verifies ordinary reply/quota/ACK invisibility,
rollback and caller commit plus replay/mismatch/storage faults; the existing
quota-wait/grant-expiry integration control passes the moved path. Register the
private library case as message_transactions in the public owned PG runner so
routine CI does not skip it. A tracked wrapper separately records native exit
and requires the exact case/completion witness/one-passed result; zero/ignored/
skipped/wrong case refuses qualification. Original runner lifecycle and build
preparation policy remain unchanged. Exact results, initial wrapper-separator
repair, Python controls and public native qualification belong to the leaf.
No automatic mailbox execution, broad/full CI or lost-commit fault qualification
follows; current8/7/profile/SDK remain unchanged. Refusal coordination3.3.3 next.

The API calls the explicit crate-private messages::send::send_in_tx path so
the bounded write census retains ordinary send reach. Its API-bounded admission
census recognizes that exact evaluator convention, without treating a guard
acquisition or a copied label as authorization. Broader child re-export coverage
needs independent scope calibration under .38.7 before the full checkpoint;
the existing shared-registry baseline is preserved.

## Explicit actor-preserving role send — R1101

PEER-COLLAB.4.4.3.4.6.1 adds a private guarded delegated-role entry to the shared
send pipeline. Actual TenantTransaction scope checks cover caller and source
enrollment/retirement routes; represented sender must be a role of the target
tenant. Route/retirement checks and actual existing kernel delegation evaluate
caller OWN MessageSend and independent source grant/boundary/selector. The real
caller remains audit actor; the represented role remains sender, delegated
subject, source grant and quota owner. Grant-chain delegability is not a new
condition for acting under an existing grant.

Delegated authority is checked before key lookup because old role messages
retain no original delegate-caller binding, and again at fresh post-root/quota
wait time. Both admissions for a new send are recorded on the same caller
transaction. Direct authenticated-principal send/key replay is unchanged.
Parameters are DATA, never caller authentication, copied admin permission or
host-completion proof. Required final administrative/send conjunction and
atomic correction/publication remain6.4/5.3; no new route/default grant/channel
or mailbox execution is enabled. Exact focused native results belong to6.1.

## Coherent current role Handle/Send foundation — R1103

PEER-COLLAB.4.4.3.4.6.3.1 adds an actual guarded local-role entry to the shared
send pipeline. It preserves the provided actual caller principal, requires its
complete enrollment/retirement scopes and current liveness, and evaluates BOTH
MessageHandle and MessageSend before cached lookup and at ONE advancing DB
instant after root/quota waits. Both final audits and message use that instant;
earlier handling permission cannot be carried across a wait or mixed with later
send authority. The default send grant does not imply handling, and a human or
stored role ID cannot replace the authenticated caller.

The role remains actor/sender/quota owner; all effects share caller rollback.
Direct and delegated sends preserve their prior contracts. This is a private
permission foundation, not an original completion gate: source/hash/policy/
depth/manual-ACK/once/host checks and atomic accounting/ACK/receipt/answer key
remain6.3.2 with actual node/lease/producer dependencies before activation.
No route/default grant or provider execution follows. Focused same-instant and
actual quota-wait grant-expiry evidence belongs once to the owning leaf.

## Gated original reply/quota/ACK — R1105

PEER-COLLAB.4.4.3.4.6.3.2.2.1 derives exact draft fields from actual original
command/source/report on caller-owned TenantTransaction. The provided actual
caller remains unchanged, matches the original recipient and retains complete
principal scopes. Original allocation/root/source/handling/accounting precede
quota. Fresh source hash/kind/role, current policy/version/window, root/depth,
input ACK/expiry, source refusal and answer-key gates run after quota waits at
the SAME clock as both Handle/Send decisions, never cached early source proof.

Successful provisional reply/quota/input ACK retains actual current send audit
identity and one decision instant. Unbound manual-key occupancy refuses, not
receipt/producer reconstruction. Source/policy/manual ACK/authority/refusal/
quota cases yield named known cannot-publish data; storage or collision still
requires whole caller rollback and SAME report reconciliation. No commit or
terminal accounting/receipt/answer occurs here; child2 composes them. Node/
lease/site/host proof remains independently established in4/6 before activation.
The native fixture qualifies actual source/role/transaction/clock boundaries,
not legitimate policy issuance or provider execution. Exact evidence in leaf.

## Refusal writer coordination — R1087

PEER-COLLAB.4.4.3.3.3 coordinates the ordinary PUT/DELETE refusal writers with
retained shared-guard sends. A common safe transaction takes the actual exclusive
tenant guard and rechecks role retirement after that wait; PUT validates the
named sender inside it, and both mutations commit before success. Store helpers
borrow the caller's transaction and produce provisional data, never guard proof.
Management stays role-owned and identity-only, with no new send/handle grant.

An already admitted send can commit before the waiting writer. After a refusal
commits, a fresh send checks it before quota use/message insert; an original-key
exact replay still returns existing data. This supplies commit-order coordination
needed by future completion, without claiming the previous manual contract
cancelled overlapping sends. Named/wildcard/replay/clear and unknown DELETE
outcomes remain; guarded automatic completion/root/accounting services are next.
Exact concurrent native evidence and its qualification limits belong to the leaf.

## Private finite reservation follow-through — R1088

PEER-COLLAB.4.4.3.4.1 implements a private server reservation service for an
existing scoped logical handling. It takes the actual shared tenant guard on
the caller's retained transaction, then allocation→original root→source input→
logical handling locks. It revalidates actual source ancestry, windows, current
policy, retirement, acknowledgement and sender refusal, with fresh database
time and actual MessageHandle evaluation after the reservation waits. The full
current-policy attempt is reserved against recipient and original-root resources
and concurrency; the original founding version retains root cap provenance.

The streamed ledger sums every applicable immutable command across recipient
policy versions and root recipients. Missing parents fail closed. Missing,
invalid, open or unknown accounting keeps the full original hold and slot even
after expiry. Known charge needs its matching terminal receipt and required
answer child; incomplete valid known history counts the componentwise maximum
of original held and validated charge, retaining its slot. Missing children
supply no credit and cannot erase a recorded known overrun. Unknown retains its
original full hold; observations remain separately owned shared-breaker work.
Valid historical never-exposed release is zero. Checked arithmetic refuses
overflow. New command
and reserved accounting are provisional together, with canonical SQL metadata
readback including stored timestamp precision. Existing lookup is data, not
matched claim replay; a different command for an admitted handling refuses.

The service neither commits nor exposes a body, creates a local binding or
establishes current node/lease/original host proof. Original node/epoch are data;
the caller deadline only restricts actual source/root/current-policy/selected
authority windows. No stored audit supplies current permission, default grant
is widened or public fixture-only Rust interface is exported. R1089 below owns
root/logical derivation; exposure/settlement/adjudication, shared spend, custody,
legitimate provisioning and authenticated composition remain separately owned.

The exact private library case is registered as mailbox_reservations in the
owned PG bank, using the fixed case/witness/one-passed qualification wrapper.
Python registration/qualification controls and the selected native case pass;
the incomplete-known overrun regression was observed red and then green.
The same case forces fractional-microsecond deadline data; a deliberate Rust
deadline echo fails, and canonical SQL readback passes, independent of natural
host clock precision. The original service is restored before final validation.
Fixture policy/boundary configuration does not qualify an
administrative issuer or host custody. Exact results, superseded standalone
check and any fixture corrections belong once in the owning leaf; broader
feature/native/full/remote verification remains .9/38.3/38.4. Current8/7,
profile, SDK and provider execution are unchanged.

## Atomic admission follow-through — R1089

PEER-COLLAB.4.4.3.4.2.1 adds a private admit-and-reserve entry sharing R1088's
actual transaction, guards, post-wait MessageHandle evaluation and finite ledger.
It derives missing lineage only from an actual unlinked non-reply source or its
direct parent's scoped lineage. Unknown linked ancestry never founds a budget.
Every live admission gate precedes root/lineage/handling insertion; the first
original command and accounting are in that same caller transaction. Refusal
leaves no admission metadata, while collision/storage requires full rollback.
The one fresh allowed decision binds new root, handling and original command.

New roots capture actual founding policy and min(source, policy) lifetime,
independent of one physical command's restrictive caller deadline. Direct
inherited inputs retain original root caps/depth/window even when a newer
recipient policy supplies their per-attempt hold. Existing command lookup is
historical data; an old handling without its original command cannot recreate
an attempt or original host. No new route, default grant, lease/current-node
proof, local binding, shared breaker or provider permission is introduced.

The exact owned-PG selector mailbox_admissions requires its separate fixed
case/witness/one-passed summary. The selected native admission and reservation controls pass.
R1090 below owns manual send propagation and R1092 atomic pre-root catch-up.
Full feature and remote qualification remain deferred under their owners.

## Manual reply inheritance follow-through — R1090

PEER-COLLAB.4.4.3.4.2.2.1 integrates known lineage into shared send. Before
sender quota, capture actual same-tenant visible parent lineage and retain its
original root lock. No root found at that point means captured absence; never
perform a later reversed root wait after quota. Fresh send authority/time still
follow all waits. Only a successful new reply inserts inherited lineage with
actual source identity/time, on the same caller transaction. Key replay and
collision semantics remain unchanged; no logical handling/command is created.

Manual conversation remains available beyond automatic caps/windows. Checked
u32 increment becomes null on overflow; null descendants retain root and stop.
This is conversation metadata, not live handling, current lease, original host,
provider or grant permission. No root is founded by manual send. R1092 below
owns missed pre-root ancestry catch-up. Focused native admission/send controls pass after the prior implementation
fails the new lineage assertion;
full feature/remote qualification remains under its existing owners.

## Bounded ancestry data follow-through — R1091

PEER-COLLAB.4.4.3.4.2.2.2.1 prepares private resolver data before atomic catch-up
integration. Walk actual tenant-scoped source parents to an existing lineage,
at most1024 sources including requested input and anchor. Cycles, missing
parents, wrong input scope, unrooted originals and exhausted bounds provide no
path and cannot found a budget. Capture is routing data, not authority.

On the retained transaction acquire actual Shared tenant guard/root lock, then
all captured actual source locks in sorted key order. Then use a separate
statement to read current source/lineage: the locking JOIN snapshot can predate
a source wait. The owned source-wait P1 control observed that stale proposal
and passes the separate-read correction. Re-derive from fresh rows;
new intermediate lineage can shorten the missing list, while a changed root or
new out-of-set parent refuses without a late lock expansion. Normal source APIs
change only ACK; the helper does not rely on SQL-level source immutability.
Return checked/stopped input/parent depth and ancestor-first missing lineage
only, with no writes, authorization or commit. Actual original host ownership
cannot be reconstructed from this data. Focused root/source-wait, retained-lock and exact-bound controls pass;
R1092 below composes atomic lineage/handling/command integration.

## Atomic ancestry catch-up follow-through — R1092

PEER-COLLAB.4.4.3.4.2.2.2.2 composes the actual resolver with missing reply
lineage admission, including direct parents. Capture only routing before
allocation/root. Validate actual founding policy/source, retain/re-read real
source ancestry with separate post-wait SELECT, then lock current logical
identity and evaluate fresh authority/window/depth/finite headroom/slots. Virtual
current depth comes from that retained actual path, never caller ancestry.

Only after every live gate succeeds insert missing ancestor lineage from actual
source identity/time, then requested lineage/handling/command/accounting in the
same caller transaction. Intermediate messages gain no paid handling/command.
Logical refusal inserts no missing metadata; collision/storage rolls back all.
No new root for an unrooted linked chain, no reset of founding root limits or
reconstruction of original host. Focused native atomic admission/reservation controls pass; no
new default grant, BODY/endpoint/provider or full-feature qualification.

## Actual private operation follow-through — R1093

PEER-COLLAB.4.4.3.4.3.1 creates a private non-Clone/non-decoded pending object
only from this call's actual successful new admit/reserve mutation, retaining
the actual mutable creating transaction. Existing/refused/collision outcomes
remain data. No constructor accepts Stored, parsed reserved state, telemetry
absence or a boolean ownership assertion. Copying metadata cannot create it.

Consume the original object for never-exposed cancellation. Check actual
scoped original accounting validity/state under lock, then SQL closure clock
and canonical stored RETURNING metadata. Missing/offered accounting refuses
and requires caller rollback. Valid release contributes four zero dimensions
and no active slot, with original history retained and no input ACK. The still-
owned private operation may cancel after its command expires; expired stored
history without that object supplies no owner or refund. Dropping the object
and committing only reserved data keeps the conservative full hold.

Caller owns commit/rollback; no pool/HTTP/commit or BODY in this primitive.
It supplies server reservation ownership only, not current node/lease/local
binding or original host execution proof. R1094 below owns conservative exposure; receipt3 and
shared spend/custody/provisioning/endpoints remain. Fixed owned PG selector
mailbox_private_release uses its own exact case/witness/one-pass qualification;
the selected native release control passes. No default grant or provider activation.

## Conservative original exposure follow-through — R1094

PEER-COLLAB.4.4.3.4.3.2 consumes the actual retained Pending creator operation
for conservative offered accounting. Shared actual accounting lock/validity
check precedes one materialized SQL clock used for both exposure and original
window bounds. RETURNING gives stored first exposure; immutable original
metadata remains data. No body, node/lease, local binding or host permission.

A confirmed closed-window no-update returns the same actual Pending for private
cancellation, never a reconstructed object from fields. Success consumes it;
existing lookup provides no private owner. Storage error requires caller full
rollback. Exposure remains full held/active past expiry and does not ACK the
input or prove provider dispatch. Actual body caller still composes all live
identity/lease/authority/shared spend/source/local-opt-in gates before delivery.

Extend the existing exact private_release owned case for expired original
cancellation, provisional exposure rollback and committed fixed first instant
with post-expiry hold/no ACK/data-only lookup. Explicit fixture policy version2
adds headroom without resetting previous roots. The selected native original-operation control passes;
receipt3, settlement/shared spend/custody/provisioning/endpoints remain later.

## Fixed original transport receipt follow-through — R1095

PEER-COLLAB.4.4.3.4.3.3 records the first scoped original tenant/node/command
transport receipt under actual Shared tenant/accounting locks. IDs are caller-
derived scope data; actual current node credential/lease/original site binding
is the later endpoint's post-wait pre-commit premise, never inferred here.
Read accounting in a separate statement after the lock. First receipt SQL clock
must be at/after exposure, with no original-expiry upper bound. Return canonical
recorded metadata; existing received_at returns unchanged even in terminal
history. Terminal-without-receipt, reserved, missing/invalid and foreign scope
refuse, no guessed accounting or reopened state.

No input ACK, observation/charge/hold/slot change, BODY, execution/cleanup/usage
or host proof. Caller owns commit/rollback. Extend the exact original-private
control for post-expiry receipt, scope/refusal/rollback, actual contender wait
and fixed winner replay. The selected native original-operation control passes; no endpoint,
node authentication, profile/provider or full feature activation is claimed.

## Original terminal accounting follow-through — R1096

PEER-COLLAB.4.4.3.4.4.1 owns the private original accounting mutation. Actual
Shared tenant→recipient allocation→original root→source→logical→accounting locks,
then a separate fresh joined readback, precede one SQL closure clock. Scope IDs,
parsed report and named publication refusal are caller data, never current node/
lease/site binding or original host completion proof. Those remain the actual
caller's independent premises; no copied proof flag is introduced.

Known failure/nonpublishable derive exact no-reply reasons. An answer can close
without publication only with a named server refusal decision; no reply or ACK
is created here. Unknown preserves observations/full hold with no charge. Known
charge preserves independent zero/unknown/overrun values against original held
amounts. Missing/invalid/reserved/closed history refuses; no expiry shortcut or
state-as-replay. Caller commit/rollback; required immutable report receipt and
matched replay follow child2, with incomplete known accounting still counted at
max(held,charge) plus its slot. The selected native original-operation control
passes; the omitted-zero mutant failed before restoration. Shared breaker3.5 and authenticated atomic publication6/endpoint4 remain later.

## Atomic original report receipt follow-through — R1097

PEER-COLLAB.4.4.3.4.4.2 retains actual original caller transaction/locks through
bounded canonical typed report JSON/SHA-256 and immutable receipt insertion.
No copied lock state, scalar IDs, epoch, report or audit reference supplies an
authenticated current node/lease, original site binding or host completion proof.
The actual endpoint/producer caller owns those independent premises after waits
and before commit. No BODY/ACK/publication permission is created here.

Read any original receipt after locks and before mutation. Exact event/content/
saved-version replay returns the first accepted snapshot, even transported with
a newer current positive epoch. Changed content/attempt/event/version conflicts;
closed accounting without receipt remains incomplete, no state-as-replay. First
known no-reply accounting and its required receipt commit/rollback together;
unique insert collision requires whole caller rollback before reconciliation.
Unknown remains full held/active even with receipt/observed zeroes. Preserve the
existing0137/.5 contract with a conservative CompletionUncertain disposition
for a saved bounded answer: store unknown history, never publish or settle it
as known. Explicitly authorized later adjudication remains .5.

The selected original-private control uses a fresh fourth owned source/command
and explicit fixture policy3 headroom; this is not legitimate issuer/current-node
qualification. The selected native original-operation control passes; omitted
content comparison failed before restoration. Composition6, shared spend3.5,
actual endpoint4/journal/profile/producer and full feature9 remain later.

## Explicit quota no-reply contract — R1102

PEER-COLLAB.4.4.3.4.6.2 appends ReplyQuotaUnavailable, stored as
reply_quota_unavailable, for a known answer blocked by exhausted sender quota
or absent quota configuration. The previous no-reply list lacked an accurate
reason for either result. This extends prepared core state and actual private
known-answer settlement/receipt vocabulary; it does not select that outcome
from an actual quota check until completion6.3 is composed.

Forward0140 replaces the same accounting validator, preserving its identity
and every original structural/time/charge rule while extending only the reason
whitelist. Applied0135 and existing immutable history remain unchanged; both
the trigger and effective view use that validator. Known usage keeps zero,
missing-dimension holds and overruns, with no reply/answered ACK/answer key or
new paid retry. Exact original answer/report receipt remains replayable and
shares caller rollback with accounting. Quota storage failure still aborts the
whole composition, never a manufactured logical terminal result. Focused core/
native evidence lives once in6.2; no route/channel/default grant or activation.

## Answered storage and required-child replay — R1104

PEER-COLLAB.4.4.3.4.6.3.2.1 extends private storage with answered accounting,
immutable original receipt and required shared answer key on the same actual
caller transaction. It locks actual original/source/reply/child rows and uses
separate fresh joined reads after waits; exact role/source/body/reply/ACK/time
bindings come from those rows, never supplied permission flags. One fresh SQL
closure clock after locks supplies receipt acceptance and answer publication
ordering. Historical reply metadata is no current authority or host permit.

Shared previous-receipt lookup now includes answered history only when actual
answer/reply/input ACK children agree. Exact event/canonical bytes/fingerprint/
attempt/version preserves the first acceptance under newer transport epoch;
missing children remain incomplete, never ordinary repair. Whole caller rollback
is required on first refusal/collision/storage failure, including earlier reply/
quota/ACK proposals. The helper creates none of those proposals and never commits.
Focused rollback-only DATA fixtures qualify storage; live controller gates/
authenticated role/host/node/lease and actual atomic publication remain child2/
endpoint4/producer6. No route, default grant, channel or execution is enabled.

## Ordinary terminal controller — R1106

PEER-COLLAB.4.4.3.4.6.3.2.2.2 composes actual supplied role/original binding,
first validated immutable receipt replay and original publication/terminal
storage on the caller's retained guarded transaction. Historical replay precedes
current publication gates. Known failure/nonpublishable/unknown report paths
remain distinct; actual known-answer refusal closes named no-reply accounting,
while permitted reply/quota/ACK gains answered accounting/receipt/shared answer
with its actual current send-audit reference before caller commit.

Whole caller rollback removes all six effects; collision/storage/late terminal
failure cannot leave a partial publication. Reconcile the SAME report/event,
never replace native execution or infer rollback from unconfirmed COMMIT.
Unknown observed zeros retain full hold/slot and fixed first replay. No pool/
commit or authenticated transport/host proof is created; node/lease/site/host
premises remain4/6 before activation. Controlled fixtures qualify functional
transaction boundaries, not legitimate issuer/provider execution. Required
explicit correction6.4/5.3 and other activation/feature verification remain.

## Immutable original saved-answer correction data — R1098

PEER-COLLAB.4.4.3.4.5.1 owns additive0138 mailbox_corrections. Original unknown
saved-answer report and valid unknown accounting, matching shared mailbox_answers
logical key, and allowed tenant-admin audit DATA precede a unique immutable
correction with finite ordered time and SQL-byte-bounded reason. Same original
report/input/recipient binding is mandatory. No row updates original receipt/
report hash/accounting/full hold or creates actual principal admission, original
custody, current send permission or a new native attempt. Strict core reason
validation and actual guarded administrative admission/effect follow5.2; atomic
publication5.3 composes with6, so parent5 remains open through that integration.

Carry corrections with exact tenant predicate; import after original report/
shared answer/audit parents and delete child first, no reverse FK/cascade/backfill
or import repair. Published unknown saved answers missing required correction/
admission-effect history stay incomplete for later guarded use. Rollback-only
fixture history qualifies storage constraints/retained holds, never legitimate
issuer/current-node/admin/send/quota/publication. The selected native control
passes; original binding-group falsification failed before restoration.
Full relocation/window/feature matrix remains9 before checkpoint38.3/remote38.4.

## Prepared saved-answer administrative effect — R1099

PEER-COLLAB.4.4.3.4.5.2.1 appends MailboxSavedAnswerAdjudicate with strict
original report_event_id:EventId to the operation serializer, closed object
reader, kind producer and KINDS. Additive0139 widens only the existing database
kind CHECK and preserves old operations/outcomes/admission JSON. It is evidence
DATA, not a route, grant, actual principal admission, publication, host owner or
unknown-hold release. Ordinary TenantAdmin remains independent of MessageSend;
actual guarded admission/transaction integration5.2.2 and atomic publication5.3/
6 remain required. No frozen-boundary inspection carve-out applies to a future
administrative mutation merely because an effect kind is recognized.

Selected core codec and existing exact owned private_release typed NoOp-effect
fixture checks pass. The fixture is rollback-only audit DATA, not an
actual authorized actor or applied adjudication. Deliberately omitting the new
SQL kind failed before exact restoration; no broad feature/remote/provider claim.

## Actual guarded saved-answer administrative admission — R1100

PEER-COLLAB.4.4.3.4.5.2.2 adds a checked borrow of the SAME original Transaction
from actual TenantTransaction; the runner retains all sorted scopes/commit.
The production admission caller requires complete current actor/target/retirement
Shared scopes, derives immutable report command/node, retains original ordered
rows, rechecks principal route/retirement after waits and samples fresh advancing
DB time for actual TenantAdmin evaluation. IDs/principal/audit metadata alone
are not credentials or host proof. No lockset expansion or copied guard flag.

Actual denials retain their audit only. Post-allow missing/incomplete/occupied
original history records a distinct refused effect on the same transaction.
Eligible original unknown canonical saved answer returns admission/source DATA,
not cached permission or a recreated original owner. No publication, input ACK,
answer/correction, unknown accounting/hold or grant/route change. Composition5.3/
6 must admit after all its own quota/source/reply waits and atomically write final
publication/correction/effect under independent original-role send/live gates.

The selected existing exact native control uses actual enrolled human/root
permission versus role denial, scope/mode/rollback, refusal effects, uncommitted
retirement and actual grant expiry during an observed accounting wait. The
selected native control passes; deliberate BEGIN-time clock failed before restore.
The census's tracked corpus first missed untracked admission files; staging them
revealed one new contained original SQL grant-expiry restore, explicitly hand-
judged without changing logic/exclusions. All71sites69keys and27 controls pass.
Actual endpoint authentication/issuer/publication and feature9 remain separate.

## Authority and local opt-in

Initially handle same-tenant local roles only. Resolve the authenticated node's
current role through role_execution, require the node/recipient tenant to match,
and recheck retirement, active credential and current lease under the guarded
transaction. Imported/origin-bound cross-tenant execution stays ineligible;
recruitment permission is not mailbox-disclosure permission. No caller-selected
role, tenant or development identity header may substitute for this derivation.

The explicit MessageHandle action is recognized, separately from MessageSend;
actual handling endpoint admission remains pending.
Both must remain inside their issuer's boundary; tenant administration and a
message's content imply neither. Existing enrollment grants are not widened.
A guarded administrator surface provisions a finite recipient handling allocation
and chain ceilings. A missing allocation disables automation, rather than
borrowing a thread's money. All policy changes are versioned and audited.

The local recipient policy independently enables automation and names allowed
sender roles/kinds, input disclosure, runtime/provider profile, per-attempt and
per-root finite dimensions, depth, deadline and concurrency bounds. Store it as
protected repository-local configuration. Its declared digest is correlation
data, not remote attestation or budget authority. Recheck the actual local
policy before starting the original producer. Provider/runtime/key/path choices
never come from message text or the server work payload.

An invitation remains a notice, with no automatic acceptance, thread visibility
or reply. A person-originated message has no role mailbox to receive a reply;
initial automation leaves it readable without starting a provider. The sender
may still inspect its ordinary sent state. This preserves the role-only mailbox
contract rather than inventing a human recipient. Expiry, a refused sender,
unsupported kind/capacity or absent authority/policy/budget likewise start no paid
attempt. A later explicit policy change may reconsider a never-admitted message;
it cannot restart an admitted unknown or failed attempt through ordinary polling.

## Server ledger, budget and transaction boundaries

Add separate, tenant-bound mailbox handling/command, budget allocation/reservation,
reply-chain and result-receipt tables through additive migrations. No dummy
thread or null-thread weakening of existing tables. Reuse checked BudgetDimensions
arithmetic and shared guarded message/quota primitives, not a second HTTP send.
Every new table gets tenant export/import/cleanup and audit ownership before it
is enabled; the role mailbox's ordering survives relocation.

A unique logical handling identity binds tenant+input message+recipient. Immutable
physical command/attempt bindings retain original node, lease epoch, policy
version, authorization, source message, reply root/depth, reservation and expiry.
The node supplies no reservation/accounting selector in a completion report.
Claim request id and exact request fingerprint deduplicate a lost response:
retry returns the same command, never a fresh reservation or next input.

The budget service must count mailbox holds and charges in the existing tenant
spend breaker and observations, including concurrency with thread reservations.
Use one reviewed lock order compatible with the existing ceiling→breaker order;
serialize recipient allocation and root ledgers before their sums/inserts.
Reserve the complete next-attempt envelope against recipient and immutable root
headroom. Validate tenant/scope/policy bindings and checked sums, never saturate
or treat unknown dimensions as zero. Explicit ceilings constrain calls, input/
output tokens, wall time, chain depth and concurrency; no implicit unlimited
values. Unknown or exposed holds remain counted after the dispatch window.
An offer is conservative exposure, not measured dispatch or usage.

The guarded claim locks the selected input, rechecks eligibility with database
time after waits, reserves, writes the immutable handling/command and marks any
outward exposure before returning a body. It does not acknowledge the input.
The original role can still read or manually acknowledge it. Manual ACK races
serialize with completion: no later automatic reply rewrites that ACK or
pretends to have answered it; actual consumption still settles once.

A separately guarded completion transaction authenticates current lease/binding,
loads the original command, deduplicates its result id/body fingerprint and
rechecks current role/send authority, policy, input expiry and reply refusal.
It derives reply recipient from the original sender and reply_to from the input.
Model text supplies only bounded answer data. For an authorized answer, write
reply, sender quota use, central settlement, handling outcome, original input
ACK, report receipt and shared logical answer binding together. Authorized
adjudication uses the same answer key while preserving original receipt/history.
A rejected write or database-rejected commit rolls all of them back. Loss of
the commit acknowledgement leaves the outcome unconfirmed; reconcile using the
original report/command identity. Replay consumes neither quota nor reservation
twice. No new native/provider execution is permitted to obtain a lost acknowledgement.

| Observation | Durable handling and accounting outcome |
| --- | --- |
| No admission | Message remains ordinary readable mail; record an appropriate denial without a paid execution. |
| Command journaled/transport ACK | Mark only command receipt. Input stays unacknowledged. |
| Original known answer, all reply checks pass | One reply+quota+settlement+input ACK+deduplicated receipt commit. |
| Known answer but expired/revoked/retired/refused/manual ACK already won | Named no-reply outcome and actual/conservative accounting commit; no fabricated answer or changed input ACK. |
| Known failed attempt/nonpublishable answer | Named failed outcome and accounting, no automatic reply or answered ACK; ordinary claim cannot spend again on that handling. |
| Unknown dispatch/cleanup/result | Sticky outcome_unknown and retained complete applicable holds; no reply, answered ACK, ordinary re-execution or refund inferred from missing telemetry. |
| Lost completion response | Resend original durable report id/payload/version; replay original receipt. |

The message's existing queued/acknowledged/expired/recipient_retired state is not
repurposed as an execution state. Expose authorized handling status separately
for sender/recipient inspection, without repeating hidden bodies or leaking
foreign message existence. Any later possible-duplicate action needs its own
explicit authorization and new immutable physical reservation; ordinary wake
and budget replenishment never imply it.

## Channel and node journal

Define channel9 core messages for policy declaration/notification, claim,
command receipt and handling reports. Prefer a distinct mailbox command/result
store and transport cursor over changing the old thread inbox's required shape.
A notification/count is advisory and cannot authorize a body or spend. Each body
still crosses the guarded claim boundary. Keep8 byte-compatible with its frozen
work/envelope schemas;8 nodes receive no new mailbox fields or commands and
mail stays waiting. Never put mailbox delivery in extensions.

Before activating9/8, advance remaining7 implementations, including the independent
Python node, to8 during the8/7 window and drain their saved7 receipts with the
original writer. Then upgrade the server before9 nodes. Out-of-window peers get
the exact supported-range refusal; their queued messages are not discarded.
Frozen8 publication, old-journal/context migration, actual window/rollback and
independent-reader checks are explicit deferred qualification, not historical G8.

The node durably records the exact mailbox command before acknowledging its
transport receipt. A separate typed journal path records source/body/digest,
central reservation, policy/root limits, local operation/attempt, original
dispatch state and saved outgoing report version. No manufactured thread WorkItem.
Safe never-dispatched recovery and actual original in-process custody remain
separate from ambiguous restart classification. Retain one actual owner through
canceled ticks/channel errors; Drop must join the original producer, not reconstruct
it from metadata. A crash after possible dispatch remains unknown.

## Harness input and bounded replies

Add an explicit mailbox run type bound to the original mailbox command and
input, with a separately reviewed protected profile/source transport. Reuse
public SDK integration contracts and owned host-turn machinery where applicable;
do not inspect submodule internals, forge thread work or broaden the existing
contribution profile by reinterpreting message text as its objective.

Support the mailbox's entire valid body bound without truncation. The closed
mailbox envelope needs a finite encoded bound accounting for JSON escaping and
metadata; derive/falsify that bound in the core-type slice before publishing a
new profile's limits. A body too large for an installed profile remains readable
and never starts a provider. The new input/answer transport, image, private proof,
cleanup and action boundary require their own relevant controls before opt-in.
A successful empty/over-limit/unstorable answer is a named nonpublishable result,
with original usage retained, not silently trimmed, normalized or called a reply.

Automatic replies inherit server-derived immutable root and incremented depth.
There is at most one automatic reply for an input handling. The root's finite
aggregate envelope/deadline never increases, and every recipient independently
needs its own authority and budget. Root-wide accounting and local per-root
headroom include unknown holds. A reply cannot reset depth, select a new root,
create a thread or grant file/tool access. Ordinary manual messaging remains
available under its existing grant and quota; it is not an automation bypass.

## Implementation and qualification owners

PEER-COLLAB.4.4 owns the work; PARTICIPATION.2.8/.2.9 route here rather than grow
parallel implementations. Implement one coherent bounded slice and focused
check at a time, committing code/book/pointer together:

1. .4.4.2: closed mailbox data/state/budget contracts and encoded-bound controls,
   with no channel activation, migration or provider execution.
2. .4.4.3: guarded allocation/handling/chain storage, authorization and shared
   transactional send/quota/ACK primitives; include tenant data and breaker
   integration. Decompose into migrations and service slices before code.
3. .4.4.4: authenticated lease-bound claim/receipt/completion and inspection,
   deterministic replay/expiry/refusal/retirement/late-report controls.
4. .4.4.5: typed local journal, policy and crash/replay/unknown accounting.
5. .4.4.6: original mailbox producer/profile/SDK integration, bounds, actual joins
   and focused synthetic execution; retain original-owner/proof rules.
6. .4.4.7: independent8 preparation, frozen8 schemas and coherent9/8 integration,
   operator opt-in and old-node messages waiting. No activation before dependencies.
7. .4.4.8: selected actual authenticated server/node synthetic conversation,
   reply/quota/settlement/ACK atomicity and once behavior, not live-provider truth.
8. .4.4.9: separately deferred post-feature native/window/recovery/rollback/
   fault matrix. Broad local CI/source/API remains .38.3; remote .38.4; bounded
   real-provider claims remain .4.3.4/.4.6 and require their actual authority.

Source candidate .4.4.10 was qualified by REASONBRAID-REPAIR-1063 on2026-10-30.
Although messages::check does not reject U+0000 early, the existing shared API
classifier maps PostgreSQL22021/22P05 to permanent400/unrepresentable_input.
Actual HTTP probes at three body positions/bounds commit no authorization,
quota or message rows; ordinary Unicode is stored unchanged. No production
repair or wire-code change is needed. The retained public regression and exact
scope live in that task record. The new profile's nonpublishable-answer handling
remains an independent implementation requirement.

DOC0316 corrected the earlier fake-only book claim after the explicit
contribution task CLI landed. The book now distinguishes that selected profile
and prepared mailbox data from unimplemented mailbox automation. No live spend,
production policy installation, new authority grant, protocol activation or broad
pass follows from this design or its prepared data types.

## Administrative/send conjunction — R1107

PEER-COLLAB.4.4.3.4.6.4.1 adds a private actual-context adjudicated sender.
Actual caller owns TenantAdmin, without delegation of that action. Direct Role
requires own Send; explicit delegation additionally requires actual caller own
Send and independent represented local Role Send/boundary/selector, using the
existing kernel. Actual retained caller/source routing and retirement scopes
are revalidated. Administrative and Send decisions share SAME advancing final
post-root/quota DB instant, including current checks before cached-key content.
Return distinct actual final administrative/Send audit metadata; actual caller
stays actor and represented role stays sender/quota. Metadata authenticates no
caller or host. Handle is not added to explicit correction's no-new-attempt send.
Original saved report/body/source/ACK/shared answer/correction/effect/replay
composition remains required child6.4.2/5.3; no route/default grant/activation.
Focused controlled grant fixtures do not qualify legitimate issuer or host.

## Private saved-answer correction controller — R1108

PEER-COLLAB.4.4.3.4.6.4.2 integrates required5.3 with the actual caller-owned
guarded transaction. Actual independent caller/delegation is checked before
target lookup and after all publication/replay waits, never reconstructed from
stored role/node/audit data. Original ordered locks and shared canonical history
validation select only original saved Answer/unknown accounting. New correction
uses SAME final post-quota admin/Send/source instant, derives original exact body/
routing/key and atomically records reply/quota/input ACK/shared answer/correction/
typed Applied effect. Allowed admin plus logical source/send refusal retains
actual final admin audit metadata for Refused effect; denied admin has no effect.
Original unknown report/receipt/accounting/full hold and slot never change.
Exact ID/event/reason replay requires actual matching reply/ACK/answer/correction/
admin+Send audits and typed Applied effect, then fresh current admin/Send; adds
NoOp only, no source-window expiry invalidates complete historical publication.
Missing children refuse, no carry/import repair or copied host ownership.
Whole rollback on partial publication/storage/key collision; uncertain commit
reconciles same correction/original event, never another native attempt. Actual
node/lease/site/host/issuer and full feature9 remain separate before activation.
Focused evidence belongs once in the owning leaf; no route/default grant enabled.

## Shared tenant mailbox amount in thread breaker — R1109

PEER-COLLAB.4.4.3.5.1 shares one original-history SQL query and conservative
per-command amount classifier across recipient/root and tenant readers. Tenant
mode scans every original command for that tenant, left-joins children and
refuses missing original parents rather than losing a hold. Missing/invalid/open/
unknown accounting keeps full original hold, known complete terminal uses exact
charge, known incomplete children retain max(hold,charge), valid never-exposed
release zero. Raw observations stay separate per frozen0135 contract; no unknown
refund after expiry/correction and no discarded known zero/missing/overrun.
Existing thread check_spend_breaker retains ceiling→tenant breaker row before
adding checked tenant mailbox amount to thread recorded spend and requested
reservation. Partial thresholds still meter only named dimensions. Malformed/
overflow amount returns unavailable; no fictional mailbox thread reservation.
New mailbox admission/latch concurrency and usage observations remain required
3.5.2/3.5.3 before activation; full feature9 remains deferred. Focused actual
native evidence is recorded once in owning leaf, not copied here.

## Typed shared breaker and actual prelock — R1110

PEER-COLLAB.4.4.3.5.2.1 preserves actual SQL/storage error separately from logical
spend unavailability in the crate-private detailed checker. Existing public
thread BudgetError wrapper keeps its signature. New compositions use detailed
Storage to roll back WHOLE caller, including earlier provisional work; no guessed
logical trip/refund. True threshold crossing remains logical and can commit its
latch without an issued reservation. Actual transaction prelock borrows original
Tx and returns no lock/permission metadata, allowing final advancing live gates
after the wait before the same retained latch projection. Existing ceiling→
breaker ordering/amount arithmetic unchanged. New mailbox admission/concurrency
remains child3.5.2.2 and usage3.5.3; no endpoint/default grant/activation follows.
Focused SQL fault/caller rollback evidence belongs once in owning leaf.

## Actual shared mailbox admission — R1111

PEER-COLLAB.4.4.3.5.2.2 retains recipient allocation/root/source/logical locks,
then actual tenant breaker prelock before local ledger sum and final advancing
DB time/Handle/source/window/finite gates. Detailed shared thread/mailbox
projection uses SAME retained latch after local eligibility/expiry restriction
and before any new root/lineage/H/C. Logical SpendBreaker refusal may commit
actual latch/audit with no admission rows; actual Storage propagates whole caller
rollback. Existing scoped lookup is no new spend or host/body permission. Thread
ceiling→breaker and mailbox recipient/root→breaker orders remain compatible,
without a mailbox thread ceiling/reservation. Actual observed both-ordering waits
and grant expiry across latch protect shared sum AND current permission timing;
no early allowance or copied lock proof. Controlled fixture node/epoch data and
conservative exposure authenticate no node/lease/site/physical host or issuer.
Usage3.5.3 and full feature9/activation dependencies remain separately owned;
focused native evidence belongs once in owning leaf.

## Tenant usage and independent observations — R1112

PEER-COLLAB.4.4.3.5.3 extends existing actual tenant-admin usage inspection.
Shared original-history query/classifier supplies held versus complete known
charge (or zero released), once per command, including incomplete known
max(hold,charge), unknown full hold after expiry/correction and exact overrun.
Aggregate adds mailbox held/known/positive overrun to legacy thread amounts;
threads remain thread-only, denied counts actual denied thread reservations.
Mailbox effective summary shares actual breaker amounts. Independent original
reported sums and per-dimension reported/unreported command counts never turn
missing values into measured zero, charge, provider invoice or host proof.
Checked arithmetic preserves full BudgetError context for ledger_overflow,
including observations/counters; scoped malformed data errors rather than
inventing totals. Fix adjacent stored-thread-JSON expect panic path and misplaced
route doc comment. Unauthorized inspection reads no ledger data; own empty
scope keeps prior thread nulls. No original command/accounting/report mutation,
new authority/default grant or automatic activation. Focused HTTP evidence lives
once in owning leaf; custody/provisioning/endpoints and full feature9 remain.

## Prepared mailbox custody integration — R1113

PEER-COLLAB.4.4.3.6 exercises the existing carried-table registrations through
actual audited export/trust/import/re-export on an owned fresh destination.
All eleven mailbox tables carry immutable original provenance, complete known
history, sticky unknown holds and separate correction/Applied effects exactly.
Source-local bindings/hosts/nodes remain excluded; portable selectors recreate
neither a private Pending nor a second admission for the same logical input.
Required answer and correction-effect children remain mandatory on arrival;
missing history refuses rather than repairs or credits unknown execution.
Controlled source binding/claim rows are storage DATA only, without authenticated
node/lease, role execution or original host proof. Provisioning3.7, endpoints,
producer/rollout and full feature9 remain required. Focused evidence lives once
in the owning leaf; production transfer code is unchanged.

## Prepared recipient policy effect — R1114

PEER-COLLAB.4.4.3.7.1 names MailboxPolicyProvision with a strict recipient
AgentRoleId in the closed administrative operation codec and SQL kind allowance.
Applied/NoOp/Refused remain separate from admission. This representation installs
no policy, grant or local opt-in; actual finite versioning/admission follows3.7.2,
explicit legitimate grant issuance3.7.3 and public workflow3.7.4. Existing live
boundary must already permit Handle; ROADMAP4.4's new root-and-target enrollment
act cannot be replaced by tenant administration or a trusted standalone writer.
The recovered deployment operator gate authenticates SESSION_USER, separately
from current tenant administration and an actual enrolled human issuer. No
default boundary/grant widens and no copied identity becomes issuer authority.
Focused core/SQL representation evidence belongs once in the owning leaf.

## Private guarded finite recipient policy — R1115

PEER-COLLAB.4.4.3.7.2 borrows the actual caller TenantTransaction with target
Exclusive and complete current principal/retirement scopes. Current TenantAdmin
precedes target lookup; scoped allocation wait precedes final route/retirement/
advancing database-time admission. Existing live enrollment boundary must already
permit Handle. No grant/parent widening or protected local opt-in is performed.
Explicit finite total/attempt/root/depth/concurrency/expiry and expected current
version govern immutable append plus pointer update. Stored-precision expiry is
validated against actual issuance; policy/allocation fields are read back.
Exact selected configuration produces NoOp under current admission; stale version,
missing/retired role, invalid bounds or incomplete history refuses with a typed
effect. A final effect fault aborts the whole caller, including provisional rows.
New zero/lower totals and disablement never change old versions, root ceilings,
commands, unknown holds or known charges. Result metadata is provisional until
the actual caller commits, with original guard errors/uncertainty preserved.
Controlled fixture boundary/administrator checks do not qualify legitimate
issuer3.7.3, public workflow3.7.4, host/producer or complete feature9. Focused
evidence lives once in the owning leaf; no automatic dispatch is enabled.

## Caller-owned site authority composition — R1116

PEER-COLLAB.4.4.3.7.3.1 adds a private site gate on the actual caller's retained
TenantTransaction. Target Exclusive precedes the real site guard; actual current
site grant/parent evaluation uses database time after that wait. The callback
receives that same clock for independent domain admission. Existing pool-owned
site factories and evaluator/audit semantics remain unchanged. No transaction,
commit, savepoint, guard upgrade or reusable metadata permit is introduced.
The caller prelocks its domain rows/complete tenant scopes before entering and
retains original rollback/commit handling. Denied site authority never invokes
the callback; current-authority domain refusals retain actual root references.
Callback or final site-audit errors abort the whole caller, including earlier
independently admitted mutations. Returned identifiers/values are provisional
until caller commit. Current prepared outcomes cover inspection/domain refusal;
Handle-issuance capability and actual grant effects follow3.7.3.2/public3.7.4.
Root authority is explicit protected operator issuance, not implied by tenant
administration, a database session naming another human, or a standalone grant
writer. Actual requesting human/root/tenant admission remains required in the
issuance controller. Focused native evidence lives once in the owning leaf.

## Explicit Handle issuer capability and once-request data — R1117

PEER-COLLAB.4.4.3.7.3.2.1 adds the explicitly issued site capability
mailbox_handle_grant_issue and a strict administrative operation carrying
recipient AgentRoleId, request EventId and submitted requested_expires_at.
Submitted expiry is data, not a granted window or trusted decision clock;
an issuer supplied in the body is not part of this vocabulary. Additive0142/0143
retain old site/effect values and seed no authority. The existing carried
administrative-effect history is the request receipt; a partial unique index
permits one Applied per tenant/request for this kind while NoOp/refused attempts
remain separate. Another tenant's same request id is independent.
Protected operator APIs can explicitly issue this site capability; that creates
no recipient Handle grant or local opt-in. Rollback-only simulated receipt DATA
qualifies SQL uniqueness/readback, not actual issuance or actor consent.
The actual writer3.7.3.2.2 must combine current requesting-human site/tenant
authority, existing live Handle parent and matching original grant/Applied
history. Missing children never reconstruct permission. Public3.7.4/full9 remain
separate; focused core/native/book evidence lives once in the owning leaf.

## Actual additional Handle issuance and historical reconciliation — R1118

PEER-COLLAB.4.4.3.7.3.2.2 implements the private caller-owned additional-grant
writer. Its actual enrolled requesting human needs independent current specific
site authority and TenantAdmin, with final decisions at the same advancing clock
after the actual site wait. Existing live Handle parent, own current recipient,
canonical finite expiry, H-only/nondelegable grant, actual issuer and unchanged
parent risk/spend ceilings govern issuance. Target Exclusive and original
grant/Applied prelocks precede the site guard. No pool/helper commit or copied
permission is introduced. Grant, tenant effect and site audit share the caller's
whole rollback and uncertain-commit handling.
Stable tenant/request identity binds original body/reason/issuer. Exact replay
requires original grant/Applied/admin/parent/matching Applied site audit and
returns historical status/window without renewal, including expiry/revocation.
Missing children refuse rather than reconstruct; no second Applied or grant.
Current authority remains mandatory. No Send, policy/local/provider opt-in,
resource conversion, budget reset or execution owner follows. Existing dev
enrollment/standalone issuer trust is unchanged and does not qualify G6 or the
separate root-and-target new-enrollment act. Public3.7.4, node/host/producer and
full feature9 remain open; focused evidence lives once in the owning leaf.

## Public additional Handle mandate request — R1119

PEER-COLLAB.4.4.3.7.4.1 adds POST /v1/admin/mailbox/handle-grants as a strict
adapter over the completed private writer. Actual resolved dev-header Human is
the issuer; body supplies only tenant/recipient/request EventId/submitted expiry/
reason. No body-selected issuer/actions or automatic mandate is admitted.
The actual target-exclusive runner retains original root/admin/parent/once/
rollback handling and must confirm commit before grant/tenant/site receipts
reach the wire. New issue201, exact historical200, typed denial/refusal status
mapping, original storage failure and commit_outcome_unconfirmed500 are retained.
No receipt after failure/uncertain commit; reconcile with original stable request.
No new parent/G6/local/provider/owner proof follows. Public policy and CLI remain
children2/3, full feature9/checkpoint/remote separate. Focused actual public-route
evidence lives once in the owning leaf.


## Selected recipient policy inspection — R1120

PEER-COLLAB.4.4.3.7.4.2.1 adds strict TenantAdminInspection::MailboxPolicy with
recipient AgentRoleId to the existing evaluation codec, retaining object-only/
duplicate-preserving decoding and old purpose variants. Existing0055 outer
evaluation kind already permits this nested purpose; no SQL migration/table.
The own-enrolled-tenant public GET /v1/admin/mailbox/policies/{role_id} requires
the existing named direct administrator inspection, records actual frozen parent
status and returns its real committed receipt. That established admission does
not retain a guard across the response query or serialize later revocation.
A single own-role-filtered SQL snapshot returns typed allocation/selected policy/
latest history; wholly absent history is unconfigured null, partial/mismatched
history fails closed without version0 or repair. It grants no permission and
changes no policy, allocation, mandate, spend or unknown hold. Schema/path/query
errors and own/foreign namespace hiding remain explicit. This enables CAS/lost-
response inspection before the separately owned configuration POST .2.2.
Development identity/new-enrollment/local opt-in/owner/full9 limits unchanged;
focused evidence lives once in the owning leaf.


## Public finite recipient policy configuration — R1121

PEER-COLLAB.4.4.3.7.4.2.2 adds POST /v1/admin/mailbox/policies with the
existing strict finite Config, explicit tenant/recipient/expected version/reason.
The actual dev-header Human or Role must be enrolled in the target before any
body-selected guard; the existing bounded principal route discovers complete
Role coordination scopes. The runner retains target Exclusive and other Shared
guards and rechecks actual caller liveness before the private current-Admin
service. Existing post-allocation-wait admission, Handle-permitting parent,
canonical finite values, immutable append/CAS/NoOp and whole rollback remain.
Typed scope/storage/commit-uncertainty errors survive the runner. Confirmed
Applied201 or NoOp200 returns full stored policy/allocation and the actual
committed authorization reference; failures advertise no provisional receipt.
Null/omitted expected version means first creation only. Lost responses require
selected GET reconciliation, never wildcard replacement. New versions neither
issue grants nor reset old root ceilings/charges/unknown holds or local opt-in.
Role administration retains the existing development issuer trust; this is no
G6/new root-and-target enrollment proof. Focused actual HTTP/rollback/source
evidence lives once in the owning leaf; CLI3/full9/checkpoint/remote stay open.


## CLI adapter and native inspection outcome — R1122

PEER-COLLAB.4.4.3.7.4.3.1 exposes the existing additional-grant request through
rb with explicit retained request data and the existing bounded HTTP client;
server admission/once/rollback authority is unchanged. The caller-owned site
gate's inspection-only outcome has no production constructor: it belongs to
the native gate control and is now compiled only for tests, including its audit
mapping arm. Production domain callers retain Applied/NoOp/refusal outcomes.
This resolves the normal-library dead-code warning without a lint exemption or
changed grant admission. Focused evidence is recorded once in the owning leaf;
policy CLI/full9 remain separately owned.


## Lease verification after actual row acquisition — R1124

PEER-COLLAB.4.4.4.1.1 repairs the existing in-transaction fencing prerequisite
before mailbox caller composition. Actual no-update lease-row contention
reproduced expiry admission; the measured plan projected the volatile clock
comparison in Index Scan below LockRows. A matching row is now locked and its
expiry read first, then an advancing database clock is read in a separate
statement on the same transaction. No caller transaction/commit or pool is
introduced, and token/epoch refusal, immediate expiry, replacement handshake and
renewal/revocation bounded-tail contracts are preserved. This proves freshness
at the verifier's call point, not a permit across later waits or original host
custody. Exact original regression/plan/repair evidence lives once in the leaf;
other relevant projection candidates belong to post-feature verification9.1.
Current production8/7 and prepared9 activation boundary remain unchanged.


## Exact local-role execution-key representation — R1125

PEER-COLLAB.4.4.4.1.2.1 repairs private reservation/receipt/settlement input
shapes before authenticated caller composition. The actual published local
role_execution node key is the rol_ role id, while the original private fields
required the distinct nod_-only core NodeId. A native actual registered-role
lookup reproduced that construction failure. Private ExecutionNodeKey now
accepts either existing strict family and preserves that family; stored SQL
strings, command/report/custody formats and public core parsers remain unchanged.
No alternate node or relaxed global identifier family is introduced. The
prepared public command still carries no node selector. This is DATA support,
not current registration/credential/lease/retirement/custody proof. Actual caller
checks and the guarded original claim writer remain later slices. Focused native
evidence and limits live once in the owning leaf; production8/7/prepared9 rollout
and full9/checkpoint/remote qualification boundaries remain unchanged.


## Prepared actual mailbox caller composition — R1126–R1127

PEER-COLLAB.4.4.4.1.2.2 separates metadata discovery from the original guarded
callback lifetime. The public Rust NodeChannelState route method uses its own
pool and the actual signed session's node/token/epoch, excludes all imported
Roles and requires one same-tenant local execution binding/current lease/usable
credential. Existing principal coordination may wait/create an anchor; discovery
rereads eligibility afterward. The snapshot is no admission or guard receipt.

The private callback runner retains the complete sorted principal scope set
Shared on its own original transaction, rechecks Role routing/liveness, locks
the matching actual lease without a clock projection, then validates binding,
lease and credential at one separately sampled SQL clock. It repeats after
successful callback work; failures roll back the entire composition and preserve
original domain/storage errors and uncertain commit outcomes. A borrowed context
can request fresh data after domain waits, never reconstruct ownership from
stored metadata or switch pools. Its narrow unused-code expectation lasts only
until actual claim composition4.2 uses this prepared internal API.

Actual claim/source/ancestry/finite original admission, original custody, report
and body services still require their own post-wait coherent predicates. Focused
native evidence/limits live in the owning leaves. No handler/opcode or protocol
activation, new H/G6/import authority, paid provider or full9/checkpoint/remote
qualification follows from this foundation. Production8/7 remains unchanged.


## Actual private empty claim — R1128

PEER-COLLAB.4.4.4.2.1 defines the smallest closed private claim intent: one
existing RequestId. Its domain-separated SHA-256 context serializes fixed-order
format1/prepared9/request/actual tenant/Role/node/epoch fields; no client target,
body/provider/cap selector, token or mutable lease expiry enters it. This is not
an activated channel9 wrapper. Actual signed8/7 sessions authenticate the native
private invocation; they do not qualify a9 network exchange.

The actual own-pool caller runner is now composed, so its narrow prepared-module
dead-code expectation is removed. Complete sorted caller scopes/actual matching
lease precede a global transaction advisory request key, using separate two-key
class0x4D4243 and hashtext of the canonical request id. Other current classes are
recruitment0x5EC5/0x5EC6. Collisions only over-serialize; exact stored request and
context still decide identity. This orders request-key waiting BEFORE the fresh
caller clock and current H admission. Caller eligibility is revalidated
immediately after the key wait, before any receipt read/conflict interpretation;
a separate revalidation supplies H's fresh time after those history checks.
All work remains on the same bounded transaction; no callback-side pool,
commit, upgrade or external work.

Scoped original history/fingerprint/context checks precede effects. A minimal
global-ID existence probe only refuses a collision, never decodes foreign
outcome data. Exact empty replay preserves original request/audit/time even if
mail arrived later, but still needs today's independent H admission. The old
allowed boundary-checked audit must retain the exact actor/tenant/action/target,
source references and original time; missing evidence refuses without repair.
Current H denial commits only its actual denial audit. New empty writes require
no current live unacknowledged recipient message. Any populated branch returns
a typed error and rolls the whole provisional H audit back until original
admission2 is implemented; valid offered history stays with reader3. No false
empty, source ACK, BODY, command, hold, new Pending or producer is created.

Exact focused evidence, post-key-wait H-expiry mutation control and storage/
replay/collision limits live in the owning leaf. No root/G6/new enrollment,
legitimate H issuer, paid provider or full9/checkpoint/remote qualification
follows. Actual nonempty ownership, exposure/report and carrier6/rollout7 remain
pending; current8/7 is unchanged.


### R1128 bound timestamp adjudication

The ordinary hook correctly refuses the new empty_in_caller write of
mailbox_claim_receipts.decided_at until its provenance is judged. The lexical
(origin,escape) pair is (other,reaches_return), because the clock comes through
MailboxCaller::revalidate rather than a directly recognized clock expression.
Do not broaden the classifier or hide the site. The verdict is database_clock:
revalidate returns mailbox_route_snapshot's selected materialized
clock_timestamp() value on the SAME transaction after the actual request-key
wait and history reads. It is already PostgreSQL microsecond-granular before
Rust receives it. The current H audit and first empty receipt bind exactly that
value; the returned Empty keeps it, and exact replay reads it back unchanged.
No Rust wall clock or caller timestamp participates, and no sub-microsecond
copy can disagree with the database. The native exact original/replay equality
exercises this path; clock freshness remains separately demonstrated by the
real wait controls, not by this precision census.

Add only this adjudication key after that judgment. Population75→76 sites and
73→74 keys; prior sites/verdicts remain unchanged. The count is a source-census
measurement, not a lease/permission/SQL-plan qualification. Earlier dated counts
retain their revision scope. Owning evidence remains the R1128 leaf.


## Retained original exposure lifetime — R1129

PEER-COLLAB.4.4.4.2.2.1 prepares the original admission callback's transaction
handoff without reconstructing permission from metadata. Pending::expose_original
uses the SAME existing lock/validity/window/materialized-clock UPDATE/RETURNING
and constructs OriginalExposure only on actual successful exposure. Its private
non-Clone/non-decoded fields retain the creating mutable transaction, original
Stored and exact first SQL stamp. No constructor accepts Stored/Offered, parsed
state, receipts or boolean claims. A transaction accessor lends only that
creating transaction; outer caller still owns all live gates, guards and commit/
rollback. Internal SQL lending cannot inspect callback SQL or permit external
work/transaction control.

The existing expose metadata API delegates to this same event and consumes it
one-way into Offered data. Confirmed window closure returns the SAME original
Pending for never-exposed cancellation. No SQL clock/window/accounting mutation
changes; successful exposure still removes private cancellation and retains full
hold/slot past expiry. Discarding the live event does not refund it. No BODY,
current credential/lease/Role, local binding or host execution proof is supplied.

Actual retained local-role key/transaction identity/uncommitted visibility/SQL
stamp, both interfaces' closed-window original release and data-only-no-update
mutation controls belong to R1129. The local binding in that control remains an
explicit rollback-only schema fixture. Authenticated original claim factory2,
complete history4.2.3, lease-bound body exposure3, carrier6/rollout7 and full9/
checkpoint/remote remain separately owned. Current8/7 stays unchanged.


## Bounded potential source capture — R1130

PEER-COLLAB.4.4.4.2.2.2.1 adds private same-caller/H potential-source metadata,
not an original admission. Current H precedes the source SELECT; caller and H
are rechecked afterward so a waited query cannot return metadata under expired
permission. Both gates use the existing own-role tenant evaluator on the SAME
retained transaction. Empty-claim H evaluation is factored through that helper
without changing its actor/target/clock or once-history semantics.

The session snapshot now also selects actual lease expiry. revalidate_window
retains the same principal/complete guard/lease lock/separate advancing clock
checks and returns (at,expiry) DATA; revalidate delegates to its first element.
No lease renewal, extended command window or copied permission is created.

Source rows contain no BODY: exact input/sender/kind/time/reply/root hints only,
bound to actual tenant/recipient and supported role-origin, live/unacked,
unadmitted, non-retired/non-refused sources with supported references. Known
stopped lineage stays stopped. Ordered64 plus a sentinel gives explicit
has_more/same-scope server-only cursor, never a client selector or false Empty.
Pages/hints can stale and authorize no source mutation, finite budget or owner.
Discovery takes no lower allocation/root/source/handling/spend row locks; caller
tenant/lease locks remain. The original factory must not loop into a new root
after lower locks: complete its metadata discovery/declare needed scopes first,
then rederive final facts or refuse/retry without silently calling a truncated
scan empty. Actual candidate acceptance remains the next implementation slice.

Focused signed-session/filter/order/page/lease-window/query-wait/missing-recipient
controls live in R1130. H setup and the invitation-shaped adversarial row are
explicit fixtures, not legitimate issuer/invitation or G6 qualification. The one
real private released command and explicit ACK are setup history; source capture
creates neither claim/hold/ACK nor BODY/host/provider permission. Current8/7,
private RequestId-only intent and carrier6/rollout7/full9 boundaries are unchanged.


## First-source original callback composition — R1131

PEER-COLLAB.4.4.4.2.2.2.2.1 implements the bounded single-candidate kernel;
its selected native control and directly affected empty-claim control pass.
Shared original request-key/session/history
comparison preserves the empty branch's separate final advancing caller clock/H.
The new private RequestId-only helper captures actual caller/H source metadata,
selects only its first source, derives actual node/epoch/locked lease cap, then
uses the existing ordered finite reservation. No next-root iteration occurs after
lower locks. NoAdmission is internal DATA without a saved Empty/terminal once
result; complete bounded selection belongs child2 and must not hide a later
admissible source behind a refused head.

Only actual New Pending enters actual retained exposure. Through that SAME
creating transaction, new local binding and once-offered receipt preserve actual
node/epoch/exposureAt; receipt H comes from actual final reservation, not source
preflight metadata. A single scoped generic callback consumes the retained event
before original caller final revalidation/confirmed commit. No owner can be
reconstructed from Existing/Stored/receipt or escape borrowed as callback T.
Callback errors, collisions, original window closure and SQL faults abort the
whole composition; a real refusal supplies DATA only. Existing offered history
stays refused pending reader4.2.3; exact old Empty still needs current H and keeps
its original receipt. Body3/carrier6/rollout7/full9/provider remain separate,
current8/7 unchanged. H setup in the selected control is explicit fixture data,
not new legitimate issuer authority.


### R1131 timestamp provenance before adjudication

The new first::in_caller writes mailbox_local_bindings.bound_at and
mailbox_claim_receipts.decided_at from receipt.decided_at. Source census reports
both exact keys as (other,reaches_return); the initial --check correctly refuses
both unadjudicated sites. Each value is exposure.exposed_at(), whose private field
is constructed ONLY from Pending::expose_original's successful accounting
UPDATE RETURNING a.exposed_at. That UPDATE samples its materialized SQL
clock_timestamp() after actual lock_unexposed and checks original start/expiry.
The creating transaction stays borrowed through this stamp, both new writes and
the callback. Offer retains the same value, already at PostgreSQL microsecond
precision; neither caller time nor Rust wall clock enters either column. The
original reservation H audit is a separate earlier actual admission reference,
not a fabricated equality with exposure time. This is database_clock for both
keys; source freshness/current permission remain separately enforced and tested.

Add these two observed entries only, preserving detector/corpus/predicate logic.
Registry-read check remains31 site-global tables, unchanged. Bound census passes
at78 sites/76 keys with27 controls. Actual source-wait freshness and mutation
rejection are demonstrated separately by the selected native control; this
precision judgment does not establish full-feature qualification.

## Durable selection position DATA — R1132 plan and ownership

Bounded stateless prefix scans can indefinitely hide a later admissible input
behind refused heads. The planned selector will use separate confirmed no-offer
transactions before another root, carrying the actual unused callback by move.
Errors/unknown commits stop. Its per-recipient progress is durable tenant data,
so process restart/tenant transfer does not erase every bounded probe. This
changes no ordinary mailbox ordering and adds no client source selector.

Add144 mailbox_scan_positions: one tenant/Role key, nullable paired actual source
timestamp/opaque reference and diagnostic allowed-H audit reference. Carry it
with tenant rows and assign import/cleanup/operator grants/fixture ownership
before selector enablement. It contains no node/lease/provider/body/budget,
handling/claim result or execution owner. Missing progress starts at beginning;
that is not repair of missing original paid history. Imported old trace/progress
never supplies current H or local custody.

The private non-clone loan borrows actual MailboxCaller, seeds/locks only its
derived own row under current H, and rechecks caller/H after actual row waits.
Writes likewise recheck; a later logical denial restores original logical data
or deletes this transaction's actual seed. Whole errors roll everything back.
Advance before lower domain locks; restore touches the already-held position.
No callback transaction-control SQL/savepoints or scope flags create ownership.
This prepared store passes its focused signed-session control, independent
postwait H-denial mutation/restoration and public metadata transfer/cleanup.
Exact evidence is in owning leaf .4.4.4.2.2.2.2.2.1. Complete bounded selector,
body/replay/carrier/rollout and full qualification are separate.

Timestamp review before census adjudication: the one newly reported bound-unread
site is scan::restore_inner/mailbox_scan_positions.cursor_created_at, classified
(other, contained). The original row is decoded by the actual locking SQL SELECT,
so its timestamp already has PostgreSQL microsecond precision. Restore writes
exactly that value, not a caller or Rust clock; subsequent reads decode the stored
SQL value again. The advance UPDATE returns its timestamp immediately and the
seed binds NULL. Record the restore site's database_clock provenance without
changing the detector, corpus or escape rules.

## Bounded confirmed-probe composition — R1133

The prepared controller keeps RequestId-only input, one original15s deadline and
a64-probe cap including metadata-only wrap probes. Each probe holds actual own
tenant guards/lease/request key and scan position, captures current H/source data,
advances before lower locks, then attempts exactly one root. A known no-offer
result returns the actual unused FnOnce, never a clone/reconstructed closure.
Only confirmed successful completion releases lower locks and allows the next
probe to consume it. Real storage/caller/guard/unknown-commit errors stop.
Each paid original still uses its actual New/OriginalExposure creating transaction
for binding/once receipt/callback; history and progress never recreate an owner.

After a structural refusal, fresh caller/H gates cursor commit; denial restores
this probe's original logical position. Earlier confirmed no-offer progress is
ordering DATA. End after a stored position commits a null wrap before restarting.
Bound exhaustion returns internal NotAdmitted, not a saved Empty/completed once
result. At the beginning with no potential sources, restore the hint and reuse
the actual empty-only service. Its raw live-mail check still returns NonEmpty for
unsupported/refused/already-handled live mail; that error stops the controller.
Only actual raw-empty proof writes Empty, with exact old replay unchanged.
Offered reconciliation/body/carrier/rollout remain separate.

Timestamp judgment before census key update: factoring the selected-source
kernel moves the two actual exposure bindings from first::in_caller to
first::attempt_in_caller. Both still have (other,reaches_return), preserve the
same actual OriginalExposure SQL readback, creating transaction and microsecond
stamp, and return the same Offer DATA. Change only those two enclosing-function
keys; retain their database_clock reasons and all detector/corpus/rules. Native
controller selected verification passes, including cursor-loss mutation and
exact restored GREEN, under leaf .4.4.4.2.2.2.2.2.2. Direct affected original
first/empty/scan controls pass sequentially on one owned database, including
tenant-scoped fixture assertions with legitimate earlier paid rows present.
Full feature verification remains .4.4.9.

## Non-owning original-offer reader decomposition — R1134

Reconciliation of the original once offer is distinct from current BODY delivery
and terminal report recovery. The reader returns only the original request,
command, H reference and exposure stamp; it cannot create Pending/OriginalExposure,
a dispatch window, hold, cursor move or local binding. Current actual caller/H
before and after history reads remain mandatory, independent of the old audit.
Share the actual request-key/session/fingerprint comparison and strict original
audit predicate with existing claim code, not a second authorization path.

The first bounded slice accepts only complete offered/received originals: actual
scoped immutable command, source hash (text stays in SQL), logical/root/captured
policy parents, valid original accounting/exposure and matching actual local
node/binding/event stamps, plus original allowed Role H audit at issuance.
Missing children refuse without repair or full-hold credit. Exact empty history
uses its existing validation; a fresh key creates no claim. Valid closed-state
accounting yields only TerminalPending, not a reconciled original result or a
claim that report/answer children were checked. Child2 owns complete terminal
closure, child3 integrates the complete reader into factories. Their existing
Offered error remains until then. BODY/current source eligibility belongs3.
Focused signed original writer/reader/import and missing-child/H-wait controls
pass under .4.4.4.2.3.1, including an isolated local-binding predicate mutation
rejected at the actual imported coincident caller boundary, exact restored GREEN
and the affected old empty control. No full feature/channel9 qualification.

## Read-only terminal closure — R1135

The terminal extension shares the actual structural report validator and row
loader with existing report replay. A private owned History DATA snapshot is
constructed from existing locked data or a scoped SQL read; it has no close,
expose, dispatch or permission method. New reader code never constructs Locked
or calls a mutating acceptance/publication facade. Answered/correction replay
and the reader call common actual required-row/SQL completeness functions.

Share actual accounting first, sample its fields separately after that wait,
then retain report/answer/reply/audit/effect rows in existing compatible order.
Canonical bounded typed JSON/hash and original command/input/recipient/node/
state/attempt/closure correlation must agree. Known no-reply has no represented
publication; answered needs matching answer/reply/body/ACK/windows. Unknown
without represented publication remains valid unknown/full-held. Once answer
or correction is represented, both plus original audits/typed Applied effect
must be complete. Missing represented history refuses, with no repair or credit.

The original reader revalidates actual caller/H AFTER all terminal-row waits,
before interpreting either success or incomplete data. Return the unchanged
original once-offer receipt, including after original window expiry; no BODY,
new window, owner, cursor or paid effect follows. Old factories remain pending
integration3. Selected terminal control, final-H stale-clock falsification/exact
restored GREEN and affected prior-reader check pass under .4.4.4.2.3.2.
Synthetic report/administration data is not actual host/issuer proof.

## Admission-factory original replay — R1136

Both prepared factories call the complete actual-caller/current-H reader before
fresh capture, scan-position locking or reservation. Its request context returns
the same fingerprint needed by original new admission, without a second history
lookup or authorization copy. A verified old offer becomes explicit
OfferedReplay DATA; only actual new admission enters OriginalExposure and the
original callback. Empty remains exact, including after new mail. Errors and
denials stop before fresh selection; missing custody is never repaired. The
empty-only API retains its narrow Offered refusal. Public8/7, RequestId-only
intent, BODY/host/transport boundaries and deferred full verification remain.

## Original-only command projection — R1137

The private bounded delivery facade supplies the actual original callback;
projection consumes its live OriginalExposure on the creating transaction.
Saved Offer/Stored data cannot call this operation. Strict core command DATA
preserves actual source bytes/digest and original scope, root/depth, reservation,
captured policy, audit and epoch. Per-attempt resources come from this recipient's
captured policy; aggregate/depth/slots/window retain original root provenance.
Changing recipient policy never resets an inherited root's limits.

The original admission kernel checks actual caller/H and the immutable command
window after its callback. Failure rolls back all provisional original work;
the error exposes no reference to a rolled-back denial audit. No external
effects belong inside the callback. Only confirmed success may return command
BODY; original replay contains receipt DATA only. Receipt, actual host producer,
local opt-in, transport/rollout and full feature verification remain separately
owned. This remains prepared private behavior, without public9 activation.

## Shared original command history — R1138

Receipt composition needs the same complete original source/root/captured-policy,
allowed issuance audit, local binding and represented terminal history already
validated by claim replay. Extract that actual reader into private history DATA
code rather than maintaining another predicate. Its correlation uses the
immutable issuing epoch, not a replacement session's epoch. Claim replay still
compares its exact request context and evaluates actual caller/Handle after all
history waits before interpreting complete or incomplete DATA. No accounting,
permission, transport endpoint or BODY ownership follows from the helper.

## Guarded original transport bookkeeping — R1139

The prepared command-only receipt service derives actual tenant/Role/node from
MailboxCaller, scopes the original command, locks accounting through the fixed
primitive before lower history, then validates original claim9/request checksum
with the immutable issuing epoch and the shared complete original-history reader.
A same-node newer current lease may carry the receipt without rebinding the old
command. Actual caller validation after all accounting/history waits and the
runner's final gate precede commit; incomplete history or expiry rolls back any
provisional first timestamp. The runner preserves unconfirmed-commit errors.

Receipt records no new Handle action or allowance; original allowed issuance
history remains required. It can record first transport bookkeeping after the
original command window, including after Handle revocation, while current signed
node/lease/Role eligibility still holds. It ACKs no input, changes no paid hold,
publishes no answer and proves no local journal or original host custody. The
private service remains unmounted; handler/node/host/rollout and full feature
verification keep their separate owners.

## Current-caller non-answer terminal composition — R1140

Decompose reports into original non-answer bookkeeping and subsequent ordinary
Answer composition, then explicit saved-answer correction. The first private
service derives actual node/Role/tenant/current epoch from MailboxCaller, keeps
allocation/root/source/logical/accounting lock order through the existing
terminal locker, and shares original claim checksum/history DATA with transport
receipts. The original issuing epoch stays immutable under a newer current lease.

Known-failure/nonpublishable/unknown reports use existing once acceptance and
terminal accounting. Complete exact replay returns the first receipt; unknown
never gains credit from zero usage. Current caller validation follows original
waits and terminal/history work, before the runner commits. Event collision or
missing/storage/caller failure cannot retain provisional closure. Answer is
explicitly PublicationPending until child2 composes actual caller-owned ordinary
completion, H/Send/reply/quota/ACK/answer. No mounted handler or host proof is
claimed; whole feature verification stays later.

## Current-caller ordinary Answer composition — R1141

The actual MailboxCaller lends its same TenantTransaction, retaining the runner's
complete scopes without acquisition/upgrade/commit. Derive the Role principal
from the actual caller and invoke the existing ordinary completion controller
for all reports. Its first complete historical replay precedes current publication
checks. New Answer uses current H/Send, original source/policy/root/ACK/refusal
and quota, with reply/ACK/quota/accounting/receipt/answer on one transaction.

Keep wrapper original command/site checks and final complete-history/current
caller checks after the controller. Preserve actual storage/GuardError and
rollback-required variants, including commit uncertainty; no partially successful
publication result escapes. Remove temporary PublicationPending. Private prepared
composition does not establish host completion/usage or mount channel9. Explicit
administrative correction and node/host/rollout/full-feature work remain separate.

## Current node caller for explicit correction — R1142

The prepared event/correction/reason-only wrapper derives actual node/Role/tenant
from MailboxCaller. Independent current Admin+Send precedes scoped target lookup;
no current Handle is added to this explicit no-new-attempt operation (R1107).
Only the actual node/Role's original report9/command is eligible. Preserve the
existing original lock order and require original claim/site/represented history.

Reuse the actual correction controller on the same retained TenantTransaction,
with direct Role principal and no delegated actor selector. It re-evaluates final
Admin/Send/source after quota. Positive results get complete-history and actual
caller checks again before commit; failure rolls back provisional publication,
effect and audits. Original unknown acceptance/accounting/full holds never change.
Exact replay preserves its receipt and uses current permission/NoOp, no new quota.
The private uncertainty producer in focused fixtures is not a wire/host proof;
handler/host assembly and full feature verification remain separate.

## Original command handling inspection — R1143

The command-only private reader uses actual current caller and the existing
current Handle evaluator before/after waits (R1134), with no new read bypass.
Scope by actual tenant/node/Role, retain accounting SHARE, validate complete
original claim/site/represented history, then project explicit typed metadata.
Missing/foreign targets match; own incomplete history stays explicit.

Original reservation/window, strict handling state, exposure/receipt/closure,
reported and charged dimensions, input ACK time and report/correction metadata
remain DATA. No source/saved/reply text or credential is projected. A newer
current lease or expired original window does not rewrite history or renew
permission. Unknown stays unknown after explicit publication; manual ACK is a
separate fact. Current H expiry after a wait denies rather than returning cached
metadata. Claim-key inspection is child2; no cursor, ACK, repair, owner or paid
credit is created here. Carrier/host/full feature verification remain separate.

## Historical claim-key inspection — R1144

`PEER-COLLAB.4.4.4.5.2` adds a read selector distinct from admission replay.
Actual current caller/Handle scope tenant/node/Role; historical Empty validates
its original stored epoch/checksum and the shared strict original authorization
record after retaining its receipt. Offered history goes through the existing
accounting-before-claim command inspector and must correlate the requested key.
A newer current lease reads original DATA without changing actual claim/factory
fingerprint/epoch conflict rules. Missing/foreign match; incomplete original
history is never repaired. No BODY, new owner, hold/cursor/ACK or publication.
Empty is the original decision, not a present mailbox-empty assertion. Exact
focused receipts and limits belong to the owning leaf. Private prepared
inspection completes server5; handler6 and node/host/rollout/full9 remain separate.

## Prepared closed transport envelope — R1145

`PEER-COLLAB.4.4.4.6.1` adds a private strict9 byte codec outside the core
payload limits. Required node/token/positive-epoch context and one closed tagged
claim/receipt/report/claim-inspect/command-inspect/saved-correction intent carry
no caller-selected tenant/Role/root/budget/actor/delegation/profile/extension.
Node identity uses the existing family validator; node/token limits are128/256
UTF-8 bytes, token nonempty/no NUL. These checks authenticate no credential.
Analytical complete request396009 is2404 session+81 report intent+393524 core
report; original command response413166 is413049 core+117 outer metadata.
Other operations fit smaller branches. Parsers reject excess before serde and
retain only fixed errors/counts/positions. Original result discriminator and
request correlation preserve exact command DATA, without constructing custody.
Actual dispatcher must select the service's creating Original branch; no replay
BODY permission follows from encoding. Focused serializer/visible-book/boundary/
strictness receipts live in the leaf. Actual service integration6.2, finite HTTP
buffer/unmounted fixture6.3, node/host/rollout/full9 remain separate. Public8/7
schemas/router and production handshake negotiation stay unchanged.

## Prepared actual-service dispatcher — R1146

`PEER-COLLAB.4.4.4.6.2` composes the parsed request through existing actual signed
caller services, with no new transaction/authority predicate. Only actual creating
claim Original returns encoded BODY. Offer replay, fixed Empty/not-admitted,
receipt/report, historical inspection and explicit correction return closed
metadata. Denial carries typed audit identity without arbitrary reason text;
refusals map exhaustively to bounded codes/publication reasons. Whole metadata
cap22528 covers three maximum references at sixfold escaping plus4096 fixed
bytes. Its explicit field/object/scalar/key/status premises have a structural
serializer witness, independent of actual history validity. Metadata has no
body/token/owner or permission field. Actual typed service errors and uncertain
commit states remain unchanged internally; public diagnostic is fixed and future
HTTP mapping must not serialize underlying causes or imply safe retry. No8/7
router/schema or handshake activation changes. Exact focused receipts and fixture
limits belong to the leaf; finite HTTP buffering/unmounted fixture6.3, node/host/
rollout and full9 remain separate owners.

## Prepared unmounted HTTP boundary — R1147

`PEER-COLLAB.4.4.4.6.3` adds a crate-private prepared router, omitted by the
unchanged public8/7 node router. Body-only JSON has no query/encoding selectors;
content length/chunks are bounded before extending the decoder buffer, with an
actual15-second read deadline before any signed service transaction. Strict
codec then actual dispatcher/services retain current caller/authority ordering.
Fixed JSON errors omit raw parser/driver/participant/credential text. Existing
commit_outcome_unconfirmed explicitly retains guard Commit/CommitDeadline;
other absent responses do not imply nothing committed or safe new paid retry.
Production route/9 handshake negotiation, node/host/opt-in/rollout/full9 remain
separate. The selected actual HTTP fixture uses an unchanged supported signed
session and a separate internal listener; synthetic full Answer/report asserts
no original host/provider truth. Native receipt SQL-fault and read-deadline
receipts, typed uncertainty-mapping limits and exact outcomes live in the leaf.

## Prepared local mailbox journal data — R1148

`PEER-COLLAB.4.4.5.1` adds separate SQLite11 claim intent, full immutable command
and transport-receipt DATA. BEGIN IMMEDIATE serializes correlation/first writes;
claim marker and full body commit together before transport acknowledgement.
Store canonical command and exact UTF8 body digests, original root/reservation/
policy/epoch/window and first local instants. The original BODY frame has no
exposure instant: never infer it from reservation issued_at; only later actual
receipt data supplies exposed_at. Exact duplicates do not refresh original data;
changed data conflicts, missing marked-body or invalid digest refuses without
repair. Read expired history without granting new eligibility or a host owner.
No thread WorkItem/operation/event or provider is created. New mailbox rows carry
no credential/profile/path. Existing WAL/FULL/expansion behavior remains; current
8 worker/channel and old thread APIs stay unchanged. Remote Empty/known-without-
BODY persistence belongs to prepared client5.6; attempts/recovery, protected local
policy, finite root accounting and actual pending custody remain children2–5,
with host6/rollout7/full9 separate. Exact focused receipts belong to the leaf.

## Prepared local mailbox attempt data — R1149

`PEER-COLLAB.4.4.5.2.1` adds SQLite12 mailbox-only fixed operation/attempt and
canonical transition history. Serialize the full original-command/binding/history
check and write with BEGIN IMMEDIATE. One command keeps one attempt; exact replay
retains first instants. Possible dispatch must be committed before external work.
Restart classification changes possible dispatch to sticky unknown once; prepared
stays prepared, and reading/cloning records creates no current permission or
original producer. Only prepared can close through this data surface; original
post-boundary proof remains host6. Status/history share the transaction; a missing
attempt/history or inconsistent projection refuses without repair. This layer
invokes no provider, fills no usage, releases no hold and ACKs no input. Fixed
saved reports/context follow2.2, policy/budget/pending/client remain3–6 and actual
host/rollout/full qualification6–9. Focused evidence belongs to the owning leaf.

## Prepared fixed local mailbox report data — R1150

`PEER-COLLAB.4.4.5.2.2.1` adds SQLite13 outgoing report plus a separate immutable
command/attempt/event binding table. Original event/report/version9/disposition and terminal history
commit atomically. Exact replay retains first identity/context/instants. Ordinary
known results remain assertions requiring independent original producer proof;
CompletionUncertain always stays unknown, including a saved full answer. Never
promote archived text or counts to completion, refund or publication authority.
Prepared supports a named local refusal, never a completed/execution-failed result.
Prior prepared closure or recovery unknown can acquire first report intent without
refreshing terminal time. Missing marked payload/hash/history refuses without
repair or a fresh event. Fixed server acceptance/pending DATA follows2.2.2; actual
wire/host proof remains5.6/6. Current8/7 is unchanged; no provider is invoked.
Exact focused receipts/limits belong to the owning leaf.

## Prepared mailbox report delivery data — R1151

`PEER-COLLAB.4.4.5.2.2.2` adds SQLite14 immutable first server acceptance DATA
and bounded pending report pages. Preserve first event/command/version9/positive
accepted epoch/closed state/server instant and separate local recorded time, even
when later delivered by a replacement lease. Receipt state must match fixed
ordinary/uncertain intent; unknown cannot become answered through receipt DATA.
Exact replay retains first context; changed receipt conflicts. Scan at most16
immutable event markers, including acknowledged entries, and validate each full
chain/receipt before omission. Empty pending pages can have a continuation;
missing marked report or malformed receipt refuses without partial success.
No provider/host proof, current send permit, refund or input ACK follows. Actual
strict transport/session/uncertain-answer wire integration remains5.6/host6;
protected policy/local budgets/pending custody and rollout/full qualification
remain separate. Focused evidence/limits belong to the owning leaf.

## Prepared local mailbox policy data — R1152

`PEER-COLLAB.4.4.5.3.1` adds closed bounded8192-byte version1 local restrictions:
explicit enabled/full-input disclosure, expected tenant/recipient, distinct finite
role sender/kind lists, canonical repository-relative runtime/provider profile
names, input/answer byte caps and core finite local limits/window/depth/slots.
Parsing opens no path or credential and qualifies no profile. Input matching is
membership/disclosure/cap DATA only, with no current authority/clock/root headroom
or original producer. Raw-byte SHA256 is correlation, never local attestation or
remote budget permission. Token zero remains an explicit hard ceiling. Protected
optional file read/reload follows3.2; actual local admission/custody/client/host
and rollout/full qualification stay4–9. Exact focused evidence belongs to the leaf.

## Protected local mailbox policy file data — R1153

`PEER-COLLAB.4.4.5.3.2` reuses the owned task-file descriptor algorithm through a
shared private bounded operator-data reader. Separate task/mailbox byte bounds
and parsers remain; structural source wording is generic operator data, native
IO causes remain. Optional mailbox load returns None only for NotFound; invalid
or untrusted source refuses. Each call reopens/checks root/file before/after read
and parses protected bytes, never the named profiles/keys. Preserve same volume,
effective ownership, no symlinks/nested repository/hardlink/group-write/ACL/invalid
extent, macOS/Linux only. Loaded/cloned data is no continuing file attestation or
producer permission. Actual Node before-start recheck remains5; local budgets,
client/host and rollout/full qualification stay4–9. Focused file/old-task-loader
evidence and Linux/race limits belong to the owning leaf.

## Serialized local mailbox root admission — R1154

`PEER-COLLAB.4.4.5.4.1` adds SQLite15 local root/full original hold records and
new nullable immutable attempt marker. Preserve old fields/writes. BEGIN IMMEDIATE
precedes full history/current protected policy reads; actual local time is sampled
afterward, with checked recorded clock correction for original server windows.
Reserve the complete original central envelope only when local finite limits
cover it. Freeze founding central/local root minima/cut; current policy can only
narrow. Store complete u64 JSON values and aggregate with checked core arithmetic.
Counter/marker/hold/founding-command mismatches refuse without repair. Hold scans
use bounded pages and validate complete original history. Exact replay is old DATA,
not new admission or owner. All holds/slots stay fully charged past expiry and
public saved terminal/zero-usage DATA. Actual known charge/unused release requires
original host/custody proof under6; fresh paid-boundary4.2/Node5/client6/host6 and
rollout/full qualification remain separate. No provider or session permission
is issued. Exact focused SQLite evidence/limits belong to the owning leaf.

## Fresh local mailbox boundary records — R1155

`PEER-COLLAB.4.4.5.4.2` adds strict first budget-checked Prepared->Dispatched DATA
and fresh dispatched startup check. BEGIN IMMEDIATE precedes complete original
root/hold/history, protected current policy and required recorded clock reads;
actual time is sampled afterward. Compare exact frozen hold, original/current
windows/cuts/depth/full amounts/aggregate resources/slots and fixed profile names/
answer capacity. Current data cannot extend the original cut/envelope. Repeated
or unknown intent never returns Existing success. Status/history commit together;
startup writes no second boundary. These records/checks grant no reusable permit,
authenticated Node/session or original host owner. Node5 must combine actual
current context with retained private custody; host6 separately checks startup,
qualified producer/source and original terminal proof. All holds stay full; no
report/receipt/row flag credits them. Schema15/public8/7 unchanged. Exact focused
wait/race/refusal evidence and commit-fault limits belong to the owning leaf.

## Pre-producer authority prerequisite owned during Node review — R1155

Source review before Node5 finds the current prepared claim/reservation and
inspection path checks Handle, while the Handle+Send conjunction is at publication.
The six prepared transport operations provide no separate current conjunction
before a producer. The accepted design requires both before provider work.
PEER-COLLAB.4.4.5.5.1/R1156 owns the actual current-caller service and closed private
transport before Node/host owner construction. Do not use original audit IDs,
local DATA success or participant booleans as current server authority. This is
an unimplemented feature prerequisite; no mailbox producer is enabled and no
no-Send live paid path is claimed runtime-reproduced. Exact source evidence and
acceptance are tracked in the owning child.

## Actual current pre-producer service — R1156

PEER-COLLAB.4.4.5.5.1.1 owns the private guarded service before Node ownership.
It derives actual current caller scope, requires own Handle+Send before probing,
retains original completion lock order, validates complete original claim/local
binding history, then authorizes both actions at one fresh post-wait DB instant.
The original offered/received reservation, captured current policy version,
source/ACK/standing-refusal/answer occupancy/root/depth window and sender liveness
must remain applicable. No new reservation, quota, reply, ACK, grant or extended
window follows. Returned scope/time/audit IDs are DATA only; no existing row,
check result or copied receipt constructs original Node/host custody. Transport
prerequisite5.5.1.2 and actual Node5/client6/host6 remain before activation.
Exact focused runtime evidence and limits belong to the owning task leaf.

## Closed private pre-producer transport — R1157

PEER-COLLAB.4.4.5.5.1.2 adds check_start(command_id) to the closed unmounted9
transport, dispatching only the actual current-caller service. start_checked
contains exact original ID, derived tenant/Role/node/current epoch, check time
and two typed audit IDs. Denial stays fixed audit metadata; closed/window/source
refusals use finite codes/typed reasons. No BODY/reply/quota/ACK/reservation or
owner follows. Five single-ID intents remain below the existing longest selector;
request396009/original413166/metadata22528 bounds remain unchanged. Separate
start metadata structural witness includes sixfold128-byte node and fits4096.
Actual signed private HTTP and seven-intent codec checks belong to the leaf;
current8/7/public routing, client6/Node5/host6/activation/full9 stay separate.
Correct directly encountered prose calling private HTTP/controller foundations
pending; they are implemented privately and remain unmounted in production.

## Fixed-destination client prerequisite — R1158

Before reusing NodeChannel for strict mailbox receive, the owned actual loopback
control reproduced shared-client redirect forwarding:307/308 preserved a
controlled JSON lease-token body to another listener;302 also reached it after
changing method. R1158/PEER-COLLAB.4.4.5.6.1.1 disables automatic redirects in
the shared builder (including with_timeouts rebuilds), returning fixed sanitized
redirect_refused3xx before reading body/Location. Original endpoint/public8/7
payloads/default timeouts stay fixed; direct replies still work. This repairs a
confirmed controlled fixture, not a claim of any historical real credential leak.
Strict finite mailbox codec/client and private original Node receive/ownership
remain next, with loopback development transport and existing authentication
limits explicit. Native evidence and static review limits live in the task leaf.

## Conservative uncertain-report wire — R1159

PEER-COLLAB.4.4.5.6.2 carries immutable local CompletionUncertain event/report
through closed report_uncertain, using actual guarded original scope/full history
and existing CompletionUncertain settlement. It archives any strict report,
including exact Answer data, as full-held unknown without ordinary publication,
new Handle/Send grant, quota, input ACK, known usage credit or producer proof.
Recorded/Existing success must remain unknown; already-known receipt replay
refuses this mode. Ordinary replay of a prior unknown stays unknown. First
receipt/body/counts/event/carrier epoch/time stay immutable under newer current
leases; whole rollback/commit uncertainty remains. Explicit Admin+Send saved
correction stays separate and never releases original unknown. Longer outer tag
raises complete request allowance10 bytes to396019 (2404+91+393524); core report/
original413166/metadata22528 limits unchanged. Core OutcomeUnknown remains
body-free. Strict Node codec/actual original receive/ownership still follow;
public8/7/schema15/activation/full qualification unchanged. Exact focused receipts
belong to the owning task leaf.

## Independent Node request DATA — R1160

PEER-COLLAB.4.4.5.6.3.1 adds Node library closed request parts/operation/validated
reader-writer, using core public IDs/report/reason contracts. No server build or
runtime dependency is introduced. Complete396019 allowance is independently
budgeted; before-serde gate, required/duplicate/unknown/typed fields, current
prepared9/positive epoch/128-byte Node-or-Role/256-byte nonempty non-NUL token
checks and safe encoding/Debug/errors preserve the published eight-intent wire.
It is DATA only: no socket/journal/current rights/owner or public8/7 activation.
Reply DATA6.3.2/context6.3.3 and actual authenticated private receive6.4 remain
before original Node5.5.2 custody. Focused controls/static review live in the leaf.

## Independent Node original DATA reader — R1161

PEER-COLLAB.4.4.5.6.3.2.1 adds the closed original413166 reader, using published
core full command validation and request identity. Whole-envelope gate precedes
serde; exact original tag/version/required/unknown/duplicate/typed fields and
redacted diagnostics protect the DATA boundary. Read-only access/Clone/into_parts
never construct an actual receive/producer owner; valid past/future windows stay
representable without checking current time/authority. Metadata/inspection reader
6.3.2.2, context6.3.3 and actual private receive6.4 remain next, before Node5.5.2
ownership. Public8/7/schema15 unchanged; exact focused controls/static review in
owning leaf, no runtime qualification from decoding.

## Independent Node metadata DATA — R1162

PEER-COLLAB.4.4.5.6.3.2.2 adds the closed22528 metadata reader with13 results/
15 refusals and explicit required-nullable inspection/report/correction/Empty
shapes. Represented scalar/version/node/state/time/terminal-child constraints
follow published accounting0140/known-charge0135/correction0138 contracts;
known dimensions preserve zero/over-hold values and missing dimensions stay held.
Unknown has no known charge. Late received/closed facts can exceed expiry, and
manual ACK chronology is not invented. No current clock, stored-history query,
network/journal/permission/owner method follows from parsing or Clone/into_result.
Safe fixed diagnostics/opaque Debug and pre-serde bound protect the data surface.
Context6.3.3 and actual source receive6.4 remain before Node5.5.2/host6/activation;
public8/7/schema15 unchanged. Exact focused controls/static review in owning leaf.

## Independent request/reply DATA comparison — R1163

PEER-COLLAB.4.4.5.6.3.3 adds unit/error comparisons on validated Node request
DATA. Original Claim correlation binds request ID/current issuing epoch/input
scope; metadata binds its operation/result/refusal family, actual echoed IDs,
StartChecked scope/node/current epoch and historical epochs no later than carrier.
Fresh acceptance equals carrier; replay preserves its first older epoch. Uncertain
report receipts remain unknown-only, and ordinary replay preserves an earlier
conservative unknown archive. No absent scope/node/epoch echo is invented and no
DATA predicate constructs remote origin, current permission or original custody.
Actual exchange6.4 remains before Node5.5.2 and host6/activation. The owning leaf
retains focused synthetic mutation checks and reviewed static source evidence.

## Actual prepared Node exchange and original receive — R1164

PEER-COLLAB.4.4.5.6.4 composes the independent DATA codecs/comparisons with
an explicit actual NodeChannel HTTP exchange. It captures the existing atomic
current lease, uses a fixed configured-origin private path and dedicated direct
pooled no-proxy/no-redirect client, finite before-growth buffers/headers/deadline,
fixed diagnostics and a final atomic local pair check. Only a successful actual
original branch creates private-field non-Clone/non-Serde MailboxOriginalReceive;
read-only/copied DATA cannot reconstruct it. Private shared-lease Arc provenance
binds the actual channel family: clones match, independent channels with the
same visible node/epoch/token at the same or different origins do not. The
source-review gap and native mutation controls are owned/fixed in this leaf;
later Node admission must consume the receive and check its actual family.
No future authority/lease lifetime,
journal/receipt/ACK, producer start or host completion follows. Node5.5.2 must
retain this actual receive before client6.5 and host6 integration. Production
route remains unmounted, public8/7/schema15 unchanged. Controlled loopback HTTP
checks do not qualify signed issuance/TLS/server interoperability/full feature;
exact native results and static source review belong to the owning leaf.

## Live Node original retention — R1165

PEER-COLLAB.4.4.5.5.2.1 adds synchronous custody registration from the actual
sealed receive, checking Node/opaque channel provenance and atomically refusing
duplicate command/request keys while returning the rejected receive. Node clones
share the live registry; canceled/dropped read-only handles do not lose its
original. A live lookup aliases an existing actual object only, and reopening
SQLite creates no live original even when complete historical DATA is readable.
No state/lease/policy/permission/hold/journal/receipt/dispatch/release operation
follows from custody or a provenance query. Client6.5.1 next composes journal
before transport receipt, then Node5.5.2.2 current admission/3 never-dispatched
closure and host6 actual original producer proof. Schema15/public8/7 unchanged;
controlled native HTTP+file Node checks/full qualification limits live in leaf.

## Actual request capture before journal intent — R1166

PEER-COLLAB.4.4.5.6.5.1.1 adds sealed noncopy prepared request capture before
caller awaits: actual channel family/current atomic pair/fixed endpoint/expected
scope/complete bounded encoded request. Read-only claim context DATA omits token
and cannot construct a capture. Consuming send requires the actual same channel
family and current captured pair before transport; it never silently recaptures
another epoch after the intent write. Later races still need actual server/final
local checks. One-shot exchange delegates to the same finite machinery. No
journal/receipt/ACK, current authority, actual receive before response or producer
proof follows. Node journal/body/receipt driver6.5.1.2 remains next, then current
admission/closure5.5.2.2/3 and host6. Focused native actual HTTP evidence belongs
to leaf; public8/7/schema15 and production unmounted state remain unchanged.

## Actual retained body before transport Receipt — R1167

PEER-COLLAB.4.4.5.6.5.1.2.1 composes only Node's actual sealed live original:
per-original async delivery lock, existing immutable claim intent, full exact
body commit before actual Receipt exchange and immutable local receipt. Offline
can persist body/defer transport; a verified old receipt needs no new RPC.
Cancellation/SQL/HTTP failures leave actual receive in registry for same-ID retry.
Missing intent/marked missing body refuse without synthetic intent or repair.
No attempt/hold/input ACK/provider/credit/current paid gate follows. Captured
Claim orchestration2 remains, then Node5.5.2.2/3 and host6. Controlled actual HTTP/
SQLite focused evidence and limitations live in leaf; production unmounted,
public8/7/schema15 unchanged, no signed issuer/actual server/full feature claim.

## Actual Node Claim intent and original handoff — R1168

PEER-COLLAB.4.4.5.6.5.1.2.2 composes new Claim with current schedulability,
fresh protected local enable/disclosure/window opt-in, fixed actual captured
context persisted before POST, and synchronous actual receive registration before
any next await, then retained body/Receipt delivery. Existing live requests resume
actual objects; valid bound/reopened or mismatched historical context returns
recovery DATA with no repair. Claim metadata/lost-body replay constructs no
original; no paid permission follows. Live custody can finish bookkeeping after
policy removal while paid gates still require fresh policy. Node5.5.2.2/3 and
host6/report/inspection/rollout/full qualification remain separate. Focused native
controlled HTTP/file SQLite evidence and limits live in leaf; public8/7/schema15
and production unmounted state stay unchanged.

## Actual retained Node preparation — R1169

PEER-COLLAB.4.4.5.5.2.2.1 binds one privately chosen/confirmed attempt and full
local envelope to actual live original, retaining both through canceled checks.
Never select owner/attempt from rows; refuse loss of confirmed history without
repair. Actual scoped CheckStart follows reservation/history waits, then fresh
Prepared budget/policy check reuses boundary invariants without dispatch and
Node/context is rechecked. Sealed live preparation aliases actual slot only;
no Clone/serde/generic constructor or continuing launch permission. Host6 actual
source/profile/start/Child/join boundary must independently recheck fresh gates;
Node5.5.2.2.2 owns that integration,3 explicit nondispatch closure remains. No
provider/dispatch/known charge/credit/production activation here; exact focused
native controlled HTTP/SQLite evidence and limits belong to leaf.


## Actual retained pre-dispatch closure — R1171

PEER-COLLAB.4.4.5.5.2.3.1 freezes first attempt/event/reason/full zero report and
instant on the actual Node slot before writes; preparation shares its lock and
refuses once closing. Existing immutable intent/body required, Offline local
closure needs no receipt/current authority, and no new hold is reserved merely
to refuse. Atomic strict pre-dispatch report writer checks state inside its
write transaction, so an earlier Prepared read cannot bypass a winning Dispatch.
Generic report DATA behavior remains unchanged. Cancellation/fault retains the
first intent; confirmed missing history is not repaired. Actual closed alias is
sealed/noncopy and its report getter supplies DATA only. Existing full holds,
slots and admissions stay unchanged; no report RPC/input ACK/refund/producer.
Host6 actual startup must claim once under this same live lock before boundary
awaits; original producer/Child/join/current final gates and accounting remain
separate, as does conservative pending/recovery classification2 and outbox6.5.2.
Focused controlled loopback/SQLite evidence and limits belong to leaf; no actual
issuer/TLS/server/provider/full feature or activation qualification.


## Body-free original versus recovery observation — R1172

PEER-COLLAB.4.4.5.5.2.3.2 separates actual live retained/chosen/recorded/closing/
confirmed-local-closure facts from checked historical command/attempt DATA.
Command/attempt/report consistency shares one read transaction; live identities,
confirmed report and retained full hold are compared without reconstructing
owners. An unconfirmed closing intent stays Closing even if a row is visible;
reopened history supplies no live stage. Missing marked history refuses, no
repair or implicit fresh command. The public cloneable observation omits bodies/
report payloads, performs no recovery transition/transport/provider/ACK/credit
and pins no current authority. Host6 once-start/current final gates/source/Child/
join/accounting, outbox6.5.2, remote/read-only CLI3 and rollout/full verification
remain separate. Focused actual controlled lifecycle evidence belongs to leaf;
no issuer/TLS/actual server/provider/full feature qualification.


## Distinct full-bound mailbox run DATA — R1173

PEER-COLLAB.4.4.6.1 adds GuestMailboxRun with full validated command, separate
closed guest_mailbox/darwin_arm64_serial_mailbox/version1 envelope and SDK1 data
conversion. Analytical413136-byte payload allowance=core413049+fixed87; actual
maximum Reply witness413126. Raw cap precedes decode; SDK already allocated
Value gets iterative bounded depth/node traversal and exact byte count before
clone. This closes the latent byte-only preflight depth omission discovered
before commit (no crash observed). Original cut cannot extend reservation; old
valid DATA is not renewed. Full64KiB exact answers map to Answer DATA, while
empty/large/NUL/invalid UTF8 become named Nonpublishable without trimming. No
WorkItem reinterpretation or contribution limit change; no runtime/adapter/profile
capacity/current permission/actual producer/source/join/completion/usage/credit.
Actual protected transport/profile2, original host3/4, Node/accounting5 and selected
complete path6 remain before opt-in; focused evidence and limits belong to leaf.


## Independent mailbox input reader and held file — R1174

PEER-COLLAB.4.4.6.2.1 adds a separate Python closed canonical-producer reader:
413136 predecode cap, strict duplicates/scalars/fields, full input/reference and
command/limits/reservation relationships, calendar tuple UTC chronology supporting
extended years/nanoseconds without a live clock. Actual private MailboxInput
validates before mutation, creates only a fresh fixed mailbox-input.json, holds
same read-only non-inheritable FD/name/bytes/extent/metadata with cursor-independent
checks and retains original cut/cancel through preparation. Existing files not
adopted/rewritten/deleted; close once, no copy/reinit/serialization/subclass.
Actual Rust full escaped max/min UTC envelopes cross this independent reader and
file owner. Python controls cover refusal/mutation/cleanup; no runtime/profile/
VM/source/provider/current Node ownership/permission/completion/credit claim.
New script is unselected by existing protected runtime roots;2.2 framing and2.3
source/profile plus host3–5 retain actual integration owners. Exact evidence and
limits belong to leaf; no current SDK/profile/worker or public8/7/schema15 change.


## Distinct bounded mailbox input records — R1175

PEER-COLLAB.4.4.6.2.2.1 adds pure protocol5/guest_mailbox_input record codecs in
Rust/Python: input413136, chunk1500,276 records, JSON4096+length4 and complete
stream1131600. Prefix/metadata/ordered extent/lowerhex/complete envelope checked
before return; exact original JSON bytes preserved. Canonical producer values
(defaults/IDs/UTC precision) are distinct from broader general serde inputs and
are never silently normalized by record transport. Independent readers agree
through actual Rust->Python/held-file->Python->Rust proof with four time precisions.
Scope/context labels remain DATA, no file/socket startup/claim/producer/permission/
completion/usage/accounting authority. Contribution4/public8/7/current profile/
worker selection unchanged. Answer2, actual protected source/profile2.3 and host3–5
remain. Actual I/O must bound receive buffers before decode and retain original
cut/cancel/current gates; codec success supplies none. Evidence/limits in leaf.


## Complete mailbox answer/nonpublishable record DATA — R1176

PEER-COLLAB.4.4.6.2.2.2 adds protocol5 answer chunks and separate single named
nonpublishable record, exact source/scope/ordered extent and full64KiB valid
text in44 chunks. JSON4096+prefix4 and stream180400 bound decoding; UTF8 checked
only after complete assembly, permitting scalar splits. Invalid complete Answer
claims and missing/partial/extra/malformed streams refuse, never synthesizing
empty/known output. Named empty/large/NUL/invalidUTF8 DATA omits invalid content.
Actual Rust/Python bidirectional control covers full answer and all four labels;
no frame proves actual source/completion/usage/cleanup/accounting or grants credit.
Input5/contribution4/public8/7/current SDK/worker/profile selection unchanged.
Protected source/profile2.3 and original host3–5 retain actual I/O/cut/cancel/current
gates/Child/join/private proof before opt-in. Exact focused evidence in leaf.


## Exact original mailbox source-request DATA association — R1177

PEER-COLLAB.4.4.6.2.3.1 adds whole canonical mailbox envelope versus final user
single input_text comparison under same2MiB strict unique-key parser as task.
Generic parser extracted unchanged; no mailbox-to-contribution conversion.
Earlier environment/later non-user history permitted, changed/ambiguous/duplicate/
malformed/nonfinite/Unicode/depth/oversize refuse without trim/re-serialization.
Focused full run413126/source482108 and exact2MiB/+1 controls pass plus five
existing task source controls. No file/Call/digest/current policy/actual source/
producer/completion/accounting proof. Actual held-source/profile/startup2.3.2/3
requires original mailbox host3 before attachment/launch; select that owner next.
Current task capture65536 does not guarantee escaped full64KiB mailbox answer,
so dedicated profile must derive full finite capture/input/answer capacities.
No current SDK/worker/profile selection/public8/7/schema15 change. Evidence/limits
in leaf; source matching alone carries no authority or runtime qualification.


## Actual retained mailbox host attachment — R1178

PEER-COLLAB.4.4.6.3.1 attaches one sealed actual context from Node's own prepared
original/private attempt/full hold, with complete history and fresh local checks.
Private receive Arc and weak registry keep actual origin without Node/slot strong
backreference cycles; lookup aliases only existing context, no restart-row owner.
Old preparation/closure cannot bypass attached host custody. Refusal returns
actual preparation, canceled preassignment wait creates no context or replacement.
Freeze local deadline, corrected server-domain run cut and first monotonic cut;
retries do not renew them. Local check remains as-of with no server/source/
producer permit. Actual +5000ms controlled clock/native identity/cancel/history/
policy/weak-lifecycle proof passes; no new root reservation/marker/producer/credit.
Dedicated protected profile/source2.3.2/3 now has a concrete attachment interface;
actual per-call/source3.2 and known-unused/completion/accounting3.3 still remain
before execution4/5. Existing public8/7/schema15/current SDK/worker/profile unchanged.
Exact focused evidence/limits in leaf; no VM/host execution qualification here.

## Dedicated mailbox operator profile and required capacities — R1179

PEER-COLLAB.4.4.6.2.3.2.1 adds separate closed GuestMailboxProfile operator
DATA and a protected8192-byte snapshot loader. Canonical disjoint relative paths,
fixed family, distinct ports and bounded requested durations do not create a
second root budget or select the generic/task worker. No referenced runtime,
provider, certificate or artifact opens, and no live attestation survives from
the copied snapshot. Current local policy/actual hold/current gates remain separate.

Required mailbox capacities are full413136 input,65536 answer,2MiB source request
and524288 combined capture. The latter is sixfold escaped answer plus131072 for
all other CLI/console output, including JSON quotes/metadata/framing. This is a
finite design allowance, not a guarantee for unbounded diagnostics or actual
installed/native capture qualification. The actual serialized full valid U+0001
body witnesses393216 escaped content bytes; existing task capture65536 remains
unchanged. Actual held sources/entrypoint/image, independent CLI projection and
original startup/producer/private accounting remain before opt-in. Evidence and
limits are owned by the leaf; book includes the complete operator example.

## Independent full mailbox CLI answer DATA projection — R1180

PEER-COLLAB.4.4.6.2.3.2.2.1 adds independent project_answer under the dedicated
524288 combined capture allowance. Shared strict CLI event grammar retains task
32768/65536 limits and errors. Complete successful final text stays exact or
becomes named empty/too_large/contains_nul DATA, size checked first. Missing,
failed, malformed or invalid UTF8/surrogate CLI refuses; it cannot invent known
Empty/InvalidUtf8 success. Per-event depth guard precedes its decoder, not prior
valid events. Guest result/publication and actual capture remain unchanged.

Actual Rust serialized full escaped/Unicode/empty/NUL/overlimit CLI DATA crosses
five joined Python projection/record control children back to Rust; first case
reaches524288 combined bytes and independent capacity constants agree. Python
and directly affected task controls pass. This qualifies supplied DATA grammar/
records only, no physical CLI/VM completion, actual source, current permission,
usage or accounting proof. Shared parser is reachable from current task roots;
new mailbox wrapper stays unselected. Fixed guest program/image/held source and
actual startup/producer/accounting integration remain before opt-in. Exact
commands/results and initial corrected test assertion are recorded in the leaf.

## Fixed full mailbox firmware/CLI program — R1181

PEER-COLLAB.4.4.6.2.3.2.2.2.1 adds a distinct fixed mailbox-input-diagnostic
owned program and explicit artifact-builder/worker selections. It requires one
opt/reasonbraid/mailbox-v1 entry, positive decimal size<=413136, bounded413137
read and exact length; literal file goes directly to CLI stdin, never shell/
image interpolation or a contribution objective. Fixed generation seams refuse
missing/duplicate anchors. Existing program variants and image pins unchanged.

Generated-source/syntax/full-bound and focused controlled composite readback/
relabeling controls pass. Diagnostic canary bytes and mailbox firmware bytes
remain separate. This builds no actual image in the slice and qualifies no VM,
CLI, physical firmware transport, capture, current admission or private completion.
Next actual image/readback/protected preparation must bind its own measured pin,
full input/source/capture capacities and original host/cuts/cancel/FD identity;
actual startup/source/producer/accounting remain before opt-in. Exact initial
test fixture correction and final receipts are owned by the leaf; book explains
public selectors, input observations and runtime limits.

## Actual dedicated mailbox archive bytes — R1182

PEER-COLLAB.4.4.6.2.3.2.2.2.2.1 runs the public owned mailbox artifact builder
on fresh private output, retaining all original source pins and complete parent
readbacks. Initramfs165605097 bytes/SHA-256
c32a90a5dfc344a31fbc63fad20c6356c8884155bd5105196659bb9751c6ce2e, work
target/harness-gateway-probes/guest-composite/dd50a8e0a0604f8da57e7f67b1289c0a.
Independent complete file hashing agrees; task/default relabeling, incomplete
parent readback and missing consumed source verification refuse. Exact command,
native0/14.37s output, judge and durability facts are owned by the leaf/evidence.

This establishes complete archive facts only: one joined monitored builder,
zero VM/provider calls, artifacts_qualified=true while image_qualified and
launch_qualified stay false. Existing task/action pins and runtime selection
unchanged. Protected original source/input/image/capture support and focused
native mailbox firmware/CLI measurement remain before actual Node/startup/source/
producer/private accounting integration. The fresh current-qualification snapshot
is DATA; future actual consumers must verify original held files/cuts/current gates.

## Original read-only mailbox boot-source custody — R1183

PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.1 adds dedicated MailboxBootSources, retaining
the exact current qualification file plus three actual fully pinned boot FDs
under the R1182 fixed mailbox digest. Borrowed private directory, complete judge/
variant/work/pin, original receipt bytes and held/named identity/mode/ACL/volume/
link/extent/access/inheritance checks; no supplied pin/FD/task selector. First
cut/cancel controls preparation within existing sixty-second pin-helper ceiling,
metadata/receipt inspection and cleanup remain available after expiry, no renewal.

Four controlled Python file/FD tests pass. Separate actual archive diagnostic
uses unpatched R1182 pins and observes all four descriptor closes, no process/
disk/VM/provider starts. Refusal retains no half-prepared descriptor; files and
borrowed directory remain. Snapshot/boot pins do not prove actual consumer reads,
current permission, original Node root or private completion/usage/accounting.
New module remains unselected; existing runtime/SDK/public8/7 unchanged. Dedicated
input/image/VM/capture/result support and focused native firmware/CLI measurement
remain before actual original host/startup/source integration. Exact evidence
and limits are owned by the leaf; book includes context lifetime/diagnostic usage.

## Original full mailbox VM preparation and fixed arguments — R1184

PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.1 adds separate MailboxVmPreparation from
actual boot sources/private work, exact full input under the same first boot cut/
cancel, original exclusive FIFOs/disk/access FDs and fixed installed QEMU metadata
holder. No query/child/VM/provider starts. Sparse1GiB initial zero pin verified;
read-only and writable disk handles share original identity. Fixed dedicated
firmware argv and three driver/disk inheritance descriptors, no input/body in
arguments or generic/task selector/root substitute. Shared pure argv extraction
preserves existing generic/task guards and bytes.

Four mailbox controls pass plus seven directly affected task-session controls
and one focused generic argv control. Separate real archive/full413136 input/
1GiB disk preparation passes, six owned plus four boot FD closes observed, no
process/VM/provider. Actual runtime version/execution, live disk/capture/result/
first-error/Child/native/thread joins and physical firmware/CLI measurement remain
before actual original Node/startup/source/accounting integration. Initial file
preparation/argv/as-of checks cannot mint permission or completion/unused credit.
Exact commands/results and retained actual stdin diagnostic source are owned by
the leaf; book includes interface, external read-only tool dependency and limits.

## Private monitor cause retention before actual execution — R1185

PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.1 exposes a private empty-list cause sink
on the fixed engine, preserving actual handled exceptions after ordinary uncertain
receipt return as well as existing cleanup failure paths. Default monitor/public
receipt/raise/wait behavior unchanged. Six focused real-child controlled-fault/
streamed-file/compatibility controls pass, no cause text in JSON and no prior
cause reset. Collections are diagnostics only, no original producer, once-use,
permission or known accounting proof. This fulfills the future mailbox owner's
first-cause requirement without changing R0912's established receipt contract.
Actual once-execution/full capture/result and physical firmware/CLI measurement
remain next. Exact evidence is in the leaf; the shared monitor decision/book
explain the internal seam and unchanged limits.


## Once-claimed actual mailbox execution and retained cleanup — R1186

PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.2.1 owns synchronous original execution,
first query/VM cuts, final checks after preflight waits, bounded524288 capture and
immutable result DATA. Actual pending native Child cleanup is consumed before
original scopes close; reaped errors never grant a retry. Live disk checks retain
identity without repairing initial metadata. Private exact causes and frozen first
capture survive failure. Concurrent close waits through invocation and actual FD
cleanup, retaining interruptions; two-closer early-return defect was reproduced
and fixed within this leaf. No outer thread join or usage proof from an Event.

Ten real-child controls with controlled runtime query/metrics pass, plus three
monitor and four preparation controls. Actual fixed QEMU/mailbox firmware/CLI
full input/answer measurement remains sibling2 before original host/startup/source/
Node/accounting integration. Exact commands, failed witnesses, final native
statuses and limits are in the owning leaf; book includes execute/capture/result
examples. Source premise refresh is not runtime qualification.


## Dedicated exact full mailbox provider request carrier — R1187

PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.2.2.1 repairs the dedicated full envelope
incompatibility with existing per-text65536 validation. The complete413136 input
fits the2MiB source frame but is wider than generic/task text. Only the exact
final single typed user text gets its mailbox bound, via validation-only shallow
projection; original encoded bytes remain unchanged. Other field/text/schema/
route/credential/call guards remain, with actual MailboxInput and identical first
cut checked before/after validation. Actual input errors remain private.

Six new file/carrier controls, seven provider-input and eight existing local
synthetic broker controls pass. This establishes no actual mailbox VM/CLI or
current Node/source/Call/accounting authority. A separate measured response issue
is owned next: valid65536 control-byte answer becomes1,181,558-byte repeated
Responses SSE, above existing1MiB broker/guest response bound. Dedicated full
response bridge/fixture and new measured mailbox archive/pin must precede native
boundary measurement. Exact witness/evidence and scheduled children are in the
owning leaf/task tree; old generic/task limits/pins are not widened.


## Full escaped-answer response carrier and new mailbox archive — R1188

PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.2.2.2.1 closes the measured response
boundary: fixed mailbox bridge/broker responses2MiB, existing generic/task1MiB
unchanged. Bounded full-answer valid JSON SSE preserves existing fixed event
shape, plus an actual original single-thread local provider fixture retains work
through native join/socket cleanup and interruptions. New full transport controls
pass with413136 input and65536 non-NUL control-byte answer/1,181,558-byte SSE.

Actual new public mailbox archive/full parent readbacks and independent hash
measure165605095 bytes/SHA256
b4c29e336d7926f0e205aecf9e1bbf0556ba19afb20db48d3a6e808f924edd45,
work target/harness-gateway-probes/guest-composite/a44ed5eaff13453b9143ab478a44ce05.
Only the fixed mailbox pin is advanced after actual evidence. R1182 archive stays
historical, never overwritten/relabelled; old task/action/default pins stay intact.
Actual fresh boot-source read opens/verifies/closes all four FDs. Artifact-only
qualification, zero VMs/live provider calls; native full mailbox firmware/CLI
measurement remains sibling2 before actual host/Node/source/accounting/full9.
Exact commands/results and initial selected-test-name typo are in owning leaf;
book reflects current pin/bridge/fixture API and physical qualification limits.


## Actual mailbox diagnostic localizes full firmware delivery failure — R1189

Original R1189 parent was a leaf and owned source before edits. After concrete
native failure it is decomposed: diagnostic/reproduction child1 closes here;
bounded firmware repair2 and full native acceptance3 remain owned/immediate.
New fixed diagnostic preserves full raw capture/first receipts and actual scope/
Child/thread/FD cleanup, never claims Node/source/accounting authority.

Full413136 input actual native1 hits existing CPU guard30.006322708/34.799564s
before firmware read marker, provider0; all actual cleanup and original pin/input
readback confirmed. One controlled input-only19940 comparison with identical
runtime/archive/guards/full escaped65536 answer completes exit0/3.638784166CPU/
3.866242042s, exact input/provider/answer and397313 capture bytes. Size-sensitive
firmware delivery is the project-owned carrier defect, no private implementation
or universal upstream claim. Published Linux fw_cfg ABI and QEMU interface docs
were consulted read-only; neither substitutes for actual current measurement.

Immediate next repair uses small canonical manifest/<=13 parts each<=32768 under
unchanged guards, actual original file/cut/cancel/part FD/name custody, fixed
by_key reconstruction/count/order/extents/whole hash and fresh archive pin. This
preserves firmware transport and generic/task pins. Full native proof stays open
until actual child3. Commands/results/controlled nature and exact follow-on
ownership are in the leaf; book clearly says current full command returns nonzero.


## Bounded original firmware carrier v2 — R1190

PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.2.2.2.2.2 implements the owned carrier
repair after the R1189 full-size CPU failure. Pure wire constants/splitter define
small canonical RBMAILBOX2 whole-length/hash/count manifest and<=13 parts each
<=32768, with firmware names under opt/reasonbraid/mailbox-v2. Logical payload1/
outer input protocol5 and413136 capacity stay unchanged. Separate immutable
MailboxFirmware retains actual original input/first cut/cancel, exact create-only
private manifest/part names/bytes/read-only FDs through cleanup. Full prep owns20
FDs; inheritance remains original3 driver/disk FDs. Fixed full argv80/paused81,
finite dedicated string/count/total guard; generic/task behavior unchanged.

Fixed guest authoritative by_key enumeration checks manifest canonical form,
count/order/names/part extents and whole reconstructed length/hash before CLI.
Focused real file/native-child lifecycle and controlled host-shell assembly
controls pass. Host shell module/hash seams are controlled, not a guest-native
claim. Actual new public archive/full readbacks plus independent hash measure
165605681/ad9cf07492dc92804298bfc24c1fa8d69c36a1b803f5b4e847438eb1f3b68396,
work target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427.
Only current mailbox pin is advanced after evidence; previous archives retained.
Actual new boot-source read accepts/closes4 FDs; zero VM/provider starts here.
Full guarded mailbox native repeat stays sibling3 before actual Node/source/
accounting integration. Exact checks and limits are owned by the leaf.

Director DBIQNP discussion is recorded/parked under proposed PEER-COLLAB.6.1–.3,
not adopted or activated. Placement review also reproduced an older appended
maintenance block with wrong physical parent; explicit repair4.4.12 is scheduled
after current native repeat before Node integration, no dirty pivot. Neither
changes the active firmware feature or broad verification schedule.
