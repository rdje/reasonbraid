# Workflow profiles

## In short

A workflow profile is the shape of a deliberation: the ordered steps a thread
goes through, from asking to deciding. Every thread runs one, and a thread that
names none runs `quick_advice`. You name the profile when you create the thread.
Seven of the steps change what the server accepts or shows. For example, a
ballot is accepted only on a `vote` step. A profile is only configuration: it
cannot add an operation or a permission, or skip an authorization or budget
check.

## Configuration, not capability

A profile is configuration, not a capability (ADR-016). Its steps arrange verbs
the server already has, so a profile cannot add an operation, a permission or a
side effect, and it cannot skip an authorization or budget check: those live in
the verbs, and every step uses the same verbs. ROADMAP §13.1 defines the
built-in profiles, and `crates/reasonbraid-server/src/workflows.rs` holds the
registry and its rules.

## The eight built-in profiles

| Profile | Steps | Version | For |
| --- | --- | --- | --- |
| `quick_advice` | `solicit` → `synthesize` → `decide` | 1 | low-risk questions: one or a few answers, an optional synthesis |
| `independent_panel` | `blind_solicit` → `adjudicate` → `decide` | 1 | answers given without seeing each other, then judged |
| `critique` | `solicit` → `critique` → `revise` → `decide` | 1 | documents and designs: a draft, its critics, a revision, the owner's decision |
| `evidence_review` | `solicit` → `evidence_request` → `assess` → `decide` | 1 | factual research: claims, the evidence asked for, its assessment |
| `architecture_decision` | `blind_solicit` → `critique` → `adjudicate` → `decide` | 2 | technical choices: options, constraints, trade-offs, adversarial review |
| `incident_review` | `solicit` → `evidence_request` → `synthesize` → `decide` | 1 | operational and security events |
| `policy_proposal` | `solicit` → `revise` → `assess` → `vote` → `approve` | 1 | governed doctrine: revisions, impact, a vote |
| `retrospective` | `solicit` → `synthesize` → `retrospect` → `decide` | 1 | learning and repair: what was predicted against what happened |

`architecture_decision` is at version 2 because version 1 could never be used;
[the last section](#correction-architecture_decision-could-not-start-a-thread)
says what happened.

## Choosing a profile for a thread

Name it in `workflow_profile` when you create the thread:

```json
{
  "tenant_id": "ten_…",
  "subject": "Event bus",
  "objective": "choose between the two candidate message brokers",
  "workflow_profile": "architecture_decision"
}
```

From the CLI, the same thread:

```text
$ rb thread create --subject "Event bus" \
    --objective "choose between the two candidate message brokers" \
    --workflow-profile architecture_decision --as alice
```

The server looks the name up in the registry and takes its **highest version**.
The thread records the profile's name and its steps, and starts on the first
step. Inspecting the thread shows all three:

```json
{
  "workflow_profile": "architecture_decision",
  "workflow_steps": ["blind_solicit", "critique", "adjudicate", "decide"],
  "workflow_step": 0
}
```

`workflow_step` counts from 0, so 0 is `blind_solicit`. The steps are copied
onto the thread when it is created, so a newer version of the profile registered
later changes the threads created after it and not the ones already running.

A name the registry does not hold is refused, never stored as typed:

```text
400 invalid_command — the workflow profile `committee_of_everyone` is not registered
```

## Reading the registry

`GET /v1/workflow-profiles` lists every profile at its highest version, sorted
by name. Any enrolled principal may read it, because a tenant must be able to see
which profiles exist in order to name one, and the rows hold no tenant data.

```json
[
  { "profile_id": "architecture_decision", "version": 2,
    "steps": ["blind_solicit", "critique", "adjudicate", "decide"] },
  { "profile_id": "critique", "version": 1,
    "steps": ["solicit", "critique", "revise", "decide"] },
  …
]
```

## Moving through the steps

- **`thread.advance_round` moves the thread one step forward**, and one round.
  On the last step it stays there. An accepted participant holding the
  `thread_advance_round` grant advances it ([the CLI](cli.md) shows the verb).
- **Closing does not wait for the last step.** `thread.close` ends the thread
  from whatever step it is on, and the closed thread records the profile's last
  step as its step. Steps order the work; they do not stop the owner from ending
  it early.

## What each step does

Seven steps change what the server accepts or shows. A contribution of the kind
a step governs is refused on any other step, with `400 invalid_command` naming
the step the thread is on.

| Step | What it does |
| --- | --- |
| `blind_solicit` | A contribution made on this step is **blind**. When anyone other than its author reads the thread's events (`GET /v1/threads/{id}/events`), it shows its author, its round and a digest of its content, not the content, until the round advances past this step or the thread is closed or cancelled. Challenging someone else's blind contribution is refused until then. This is what stops one answer from anchoring the next. |
| `adjudicate` | The only step a `verdict` contribution is accepted on ([what a verdict may say](decision-rules.md#an-adjudication-verdict-applies-the-threads-rule-and-cannot-claim-a-count)). |
| `vote` | The only step a ballot is accepted on. Entering it fixes the electorate when the thread's rule counts ballots ([the electorate](decision-rules.md#the-electorate-and-the-ballot)). |
| `synthesize` | The only step a synthesis record, carried on a `summary` contribution, is accepted on. |
| `evidence_request` | The only step an `evidence_request` contribution, naming a claim of this thread, is accepted on. |
| `assess` | The only step an `assessment` contribution is accepted on. |
| `moderate` | The only step a moderation action is accepted on ([moderating a thread](moderation.md)). |

The timeline uses a shared tenant- and reader-bound event view for these blind
rules. Its public response shape and inspection permission are unchanged.
The opt-in [bounded Node context endpoint](node-channel.md#reading-bounded-thread-context)
uses this same view with explicit inspection authority and acquisition limits.
Automatic delivery to an agent is still being implemented: current work carries
the subject, objective and an optional revision target id, without the other
participants' words. Participant text must remain untrusted content; the complete
unbounded timeline is not a provider input.

The other six (`solicit`, `critique`, `revise`, `retrospect`, `decide`,
`approve`) **name the round and gate nothing**. Ordinary contributions, such as
a position, a claim, or a summary without a synthesis, are accepted on every
step, so on these steps the name tells the participants what the round is for.

## The rules every profile follows

The server checks a profile when it is registered and again whenever a thread is
created on it. A profile must:

1. have at least one step;
2. use only the thirteen step names above;
3. end on a terminal step: `decide`, `approve` or `vote`;
4. put a `blind_solicit` somewhere before any `adjudicate`. Adjudication judges
   independent answers, and answers given in the open have already seen each
   other.

A thread that declares a decision rule counted from ballots also needs a `vote`
step, or the create is refused ([declaring the rule](decision-rules.md#declaring-the-rule-at-creation)).

## Adding or changing a profile

Registering a profile, or a new version of one, is the `workflow_register` site
act ([site authority](site-authority.md)). Versions only go up: a new version of
an existing name becomes the one every new thread on that name runs, site-wide,
which is why registering is an operator's act and not a tenant's.

```text
POST /v1/workflow-profiles
{"profile_id":"reviewed","steps":["solicit","critique","decide"],"reason":"the review lane needs a critique step"}
```

## Correction: `architecture_decision` could not start a thread

From the day the registry shipped (2026-09-07) until 2026-10-01, every thread
created on `architecture_decision` was refused:

```text
400 invalid_command — the `adjudicate` step requires a preceding `blind_solicit`
```

Version 1 was `solicit` → `critique` → `adjudicate` → `decide`, which breaks
rule 4, and the check that refuses it runs on every create. No test and no page
named the profile, so nothing noticed until the roadmap census of 2026-09-30
(`SIGNOFF-REPAIR.11.74.3`).

Migration `0121` adds version 2, which gathers the options blind, and removes
version 1, which no thread ever ran on. A site whose operator had already
registered a version of their own above 1 keeps it, and threads there go on
running the operator's choice. A test now creates a thread on every built-in
profile it reads from the registry, so a built-in added later is covered without
anyone remembering to add it.
