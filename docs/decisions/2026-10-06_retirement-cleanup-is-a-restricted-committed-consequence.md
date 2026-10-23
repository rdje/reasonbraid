---
answers:
  - How does cleanup finish after a role administrator retires itself?
  - Which stored evidence permits retirement cleanup without a fresh admission?
  - Which actor and authorization receipt does retirement recovery retain?
  - Can old denied keys or public internal-key claims be rewritten as cleanup?
  - Which retirement mechanisms are built, and what does the roadmap overview still leave unqualified?
---
# Retirement cleanup is a restricted committed consequence

- **Type:** qualified bounded implementation
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.2`
- **Work unit:** `REASONBRAID-REPAIR-0743`
- **Date:** 2026-10-06
- **Original source:** `5af5cfb39ee50f41d55215842e1f85e16548a7b2`
- **Accepted policy:** DOC-0281 / owner acceptance of Option A on 2026-10-06;
  `docs/decisions/2026-10-06_retirement-cleanup-needs-an-explicit-authority-contract.md`

## Root cause and restricted repair

R0741's immutable producer establishes the former post-commit cleanup failures.
It asked for fresh TenantAdmin admission after retirement had revoked the
self-admin's own grant, and bound old keys to role/thread while hashes also bound
the actor. Eligible-human retries could not finish those denied intents. Foreign
cleanup used a surviving grant without retaining the caller's retirement scope.
The owner accepted a different authority contract: completing the already
admitted and applied retirement is a restricted server consequence, not a new
request of a retired principal. This changes the matched foreign controls'
expectation explicitly; it is not a general fresh-command liveness repair.

`crates/reasonbraid-server/src/authority/retirement_cleanup.rs` is private. Its constructor strictly decodes
the original retirement's tenant-scoped authorization record and administrative
effect on a guarded transaction. It requires allowed direct TenantAdmin,
BoundaryChecked provenance, exact tenant target, an applied RoleRetire for the
named role, and matching stored time/reason. The retained grant identifies the
original nondelegated principal; its tenant/boundary and opaque actor handle
must agree with the admission. Present grant status or principal liveness does
not determine whether the committed retirement's consequence can finish.

Each fresh removal rechecks that sealed proof after its claim wait, on the
thread transaction retaining the target tenant Shared guard. A private typed
mode constrains tenant, original principal, operation, participant body and key.
It permits no create, arbitrary participant, cross-tenant target, delegated
caller, provider work or new grant. Ordinary callers still enter the existing
fresh-admission wrapper. The wider caller-lifetime census remains `.20.9`.

## Shared write, attribution and retry

The mode uses the existing `threads::prepare_thread_command` and aggregate
claim/apply path. The locked projection still checks that the tenant-bound
thread is open and the named retired role remains invited/accepted. Closed or
already settled participation follows the shared domain refusal/skip semantics.
No independent thread writer or invented fresh allowed admission is introduced.

The event keeps its original `actor_principal_id` and `removed_principal`, and
adds `retirement_cause` with `kind: committed_role_retirement`, original
`authorization_record_id`, `tenant_id`, `role_id` and opaque audit `actor`.
The stored successful command result contains the same cause. Recovery never
substitutes its caller for the original actor.

Keys are `retirement-cleanup:{role}:{original-record}:{thread}` and hashes use
the original principal. Every old `retire:{role}:{thread}` key/hash/result/event
remains unchanged; an old denial cannot poison the new intent. Public HTTP/MCP
command callers cannot claim the reserved prefix. Causal replays revalidate the
stored proof and require matching cause/type/thread success metadata; they
count zero new removals. The ordinary replay contract is unchanged.

## Additional namespace defect owned in this repair

The preceding build accepted arbitrary public command keys. A row may therefore
already occupy this prefix before upgrade. The first repair draft could ignore
its conflicting hash as a domain skip, or credit a matching-hash noncausal
stored result as cleanup. That could report successful completion while the
participant remained invited/accepted. R0743 owns and fixes both branches:
conflicts and noncausal replays explicitly report incomplete cleanup and do not
rewrite the historical row. Such a retained collision requires investigation;
an eligible retry alone cannot reinterpret it as a causal removal.

The two controls deliberately seed retained rows after an actual committed
retirement whose first cleanup is faulted. They qualify the new collision
handling; they are not an assertion that those rows were observed in a deployed
installation or created by an actual old-build HTTP request. The public-prefix
refusal separately uses actual HTTP commands.

## Receipt, counts and commit boundary

The administrative retirement commit and each thread commit remain independent.
A later failure leaves retirement permanent and earlier acknowledged removals
committed. `retire_role` retains the real request's authorization header even
on an incomplete-cleanup failure and reports only removals newly acknowledged
in that pass. Replays and domain skips count zero. An unconfirmed later commit
is not evidence of rollback or an acknowledged new removal.

An eligible administrator can trigger recovery. Its request keeps its own real
allowed administrative no-op effect and receipt, while cleanup remains bound to
the original applied retirement. The original retired role is still refused
as a fresh request principal; the mode grants it no additional authority.

## Qualification custody and limits

The actual focused native runner exits0: retirement34, authority22,
administrative_effects26, command_api46, command_ordering7 and mcp_write7,
142 pass/0fail/0ignore/0filter. Strict `cargo clippy -p reasonbraid-server
--all-targets --locked -- -D warnings` exits0; server library regression293 pass,
four unchanged default ignores/zero failures; formatting exits0. The original14
retirement controls are preserved, with20 new matched/negative/recovery/order
controls. Seven strict proof faults fail closed and recover after exact restore;
the post-wait fault proves revalidation. Concurrent domain change skips an
already removed seat; concurrent recovery counts no removal twice. Foreign
caller retirement after the initial act cannot cancel its restricted consequence;
fresh retired-caller retirement is still refused.

The original362 explicit source inputs,12 immutable historical producers and
current364-input repair bank are retained in
`target/peer_cleanup_repair_proof.json`, with full136403B outer/122171B retirement
raw pinned. These are explicit own build/source/test/schema/runner inputs, not
complete transitive compiler/toolchain identity. Native31 observed owned PIDs/
10 groups are absent and51443 refuses61. The successful runner stops and removes
its cluster/receipt by its existing contract; the prior running receipt, exact
argv/ancestry, actual exit0 and full outer log are retained. No retained final
stopped-receipt claim. Committed tests and sources reproduce this bounded scope;
no wider ordinary-command or sibling-writer qualification follows.

The first draft verification was deliberately superseded before source edits:
its two owned native process groups were reverified, stopped and consumed143;
no PostgreSQL runtime result was produced. The revised source is frozen before
qualification. The canonical historical R0741 record and its exact19750B
producer remain unchanged. The book distinguishes that historical failure from
the newly accepted and implemented causal mode.

## DOC-0291 — overview mechanisms and qualification are separate

On 2026-10-23 the overview's second participation row still listed fresh
retired-role refusals and waiting-item settlement as missing, while its own
introduction called the requirement built. Row blame places that staged
description at072020197 on2026-10-03, the very commit completing settlement
in PARTICIPATION.3.3. Fresh refusals had already landed in .3.2.3 at8be25869;
.3.4 at86553c77 updated authority/glossary/index while leaving the overview
wording. This is the bounded documentation defect owned
by PEER-COLLAB.4.3.2.2.2.3.31, not a new implementation claim.

The corrected row names permanent retirement, the early HTTP refusal, work
quarantine, successful thread cleanup and sender-visible recipient_retired as
implemented. Source mapping: api.rs::refuse_retired_principal, role_admin.rs's
tenant-bound quarantine, messages.rs's derived sender state and the shared
cleanup path documented here. Existing retirement.rs controls cover fresh
refusals and sender-visible settlement; this record's R0743 qualification is
historical evidence for the restricted consequence, not a fresh DOC-0291 run.

The row retains remaining queued-write/caller-lifetime qualification, including
foreign administration, and the retired-person deferral. The overview explains
separate retirement/thread commits, incomplete cleanup and eligible retry;
it does not claim atomic settlement or that all ordinary writes are safe.
No production source or qualification value changes. The book's detailed
retirement and accepted-contract sections retain their full limits.
