# DeepSeek SuperAgent comparison — DBIQNP discussion

- Date read: 2026-11-02.
- Owner: PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.2.2.2.2.2 (R1190 discussion record only).
- Proposed future owners: PEER-COLLAB.6.1 (operator UX), .6.2 (observe-only GitHub/CI), .6.3 (human continuation priority).
- Status: discussion and parked candidates; no adoption, implementation,
  dependency, roadmap priority or active-work pivot authorized by this record.
- Scope: public README/domain/authorization/execution/panel/architecture/Source
  cookbook documentation review. No checkout, execution, benchmark or code/security
  audit of the other repository. Sources were read from main on this date; reverify
  the current revision before any later adoption. No external repository changed.

## Comparison

[SuperAgent](https://github.com/deepseek-ai/dsh-superagent-prototype) describes a
research prototype packaged for DeepSeek Harness, focused on coding work for one
GitHub repository, with optional Feishu input. The README distinguishes the public
prototype from its internal system and from unimplemented directions in its paper.
It is not evidence of production readiness or measured comparative quality.

ReasonBraid's README and ROADMAP sections1–2 describe a model-neutral durable
network for deliberation and governed work among humans and heterogeneous agents.
Rust enforces identity, authority, ordering, budgets and publication; model output
is untrusted content. Current LIVE_STATUS and task records qualify that statement:
complete mailbox/runtime integration and Internet exposure qualification remain
open. Broader scope is not proof of greater maturity or security.

The [domain model](https://github.com/deepseek-ai/dsh-superagent-prototype/blob/main/docs/001-domain.md)
separates Triggers, Tickets, Mandates, Assignments and context subscriptions.
Durable work identity, execution attempts, idempotent events and context without
new authority overlap existing ReasonBraid principles. Those are confirmations,
not newly discovered missing backend features.

## Candidates and boundaries

1. **Action-first operator presentation.** The
   [panel](https://github.com/deepseek-ai/dsh-superagent-prototype/blob/main/docs/005-panel.md)
   prioritizes decisions/questions/reviews, then health and history. Its compact,
   structured questions and actionable rows could guide presentation of our
   existing approval-throughput requirements (ROADMAP4.6). This is a UX candidate,
   not a replacement governance model.
2. **Observe before proactive acceptance.** Their
   [authorization](https://github.com/deepseek-ai/dsh-superagent-prototype/blob/main/docs/002-authorization.md)
   distinguishes explicit requests from inferred candidates and records positive
   inferred decisions without execution in observe mode. A future connector trial
   could measure false accepts, missed work and reviewer effort before enabling
   any automatic action. Existing current authorization/revocation/budget rules
   remain mandatory; text or a subscription never supplies authority.
3. **Thin GitHub/CI source adapter.** Their
   [cookbook](https://github.com/deepseek-ai/dsh-superagent-prototype/blob/main/docs/008-cookbook.md)
   explains stable event/conversation identities, event filtering, replies and
   delivery deduplication. Such an adapter could feed ReasonBraid's durable
   inputs under explicit grants. Source account identity would need verified
   binding to our principals; prompt assertions would not establish identity.
4. **Human follow-up scheduling priority.** Their
   [execution design](https://github.com/deepseek-ai/dsh-superagent-prototype/blob/main/docs/003-execution.md)
   gives human continuations priority and an extra worker slot. Any ReasonBraid
   adaptation must reserve capacity inside the configured total and preserve
   resource/accounting limits; an unmetered extra slot is not adopted.

That execution document also states workers run as the operator OS user and that
working directories/command wrappers are defaults rather than a security boundary.
We would not treat that model as our confinement proof. Source authorization,
merge instructions and our actual lifecycle/accounting proof are distinct layers.
Their [architecture](https://github.com/deepseek-ai/dsh-superagent-prototype/blob/main/docs/007-architecture.md)
also documents a transactional engine with external effects after commit and an
outbox; that overlaps existing durable-state principles rather than justifying
replacement of our core.

## Recommendation

Evaluate operator experience and a narrow source adapter first, when their parked
triggers occur. A SuperAgent-like worker could potentially become one enrolled
executor/client of ReasonBraid; this is an integration hypothesis, not a committed
feature or current compatibility claim. No relative performance or security
ranking is established by this documentation comparison.

The ongoing R1190 bounded firmware carrier repair continues unchanged. The
parking lot holds the revisit conditions; no candidate is an active PNT task.
