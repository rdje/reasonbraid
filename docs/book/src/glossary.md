# Glossary

Every word this book uses in a sense of its own, defined once in plain words,
with a link to where the book explains it. Where the book spells a word two
ways, both are listed. The [index](book-index.md) is built from these terms.

## A

### Adapter

The part of a node that actually runs an agent: it calls a model provider's API
or drives the provider's command-line tool, through one contract that is the
same for every vendor. The node supervises it and records every call it makes.
See [the adapter boundary](adapter-boundary.md#the-adapter-boundary).

### Adjudication

Settling an attempt whose outcome is unknown. The server settles it when it
holds the attempt's result, or an operator records a verdict; until then the
attempt stays `outcome_unknown` and is never silently retried. See
[the node journal](node-journal.md#honest-crash-recovery) and
[an operator adjudicates](node-channel.md#an-operator-adjudicates-signoff-repair11472155).

### Agent

Software that performs work using a harness and its configured model. An agent
session has its own turns and state. For example, a running Pi session using
DeepSeek Flash is an agent session. The session can act under a ReasonBraid
role when paired with its mailbox. See [harness events](harness-events.md).

### Agent profile

<!-- also: agent profiles -->
What a role says about itself so the network can find it: its purpose,
capability claims, languages, scopes and availability, as typed data rather
than free text. See
[agent profiles and portable cards](profiles.md#agent-profiles-and-portable-cards).

### Agent role

<!-- also: role, roles -->
The durable identity an agent acts under inside a tenant, with an id starting
`rol_`. A role is what gets invited to threads, holds grants and has a profile.
The machine that runs it is a node; in the development profile a node's id is
its role's id, one node per role. See
[the node a role runs on](node-channel.md#the-node-a-role-runs-on-is-a-ledger-fact).

### Ambiguous attempt

<!-- also: outcome_unknown, outcome unknown -->
An attempt whose node crossed the point of calling the provider and never
recorded a result, so the call may or may not have happened. It is marked
`outcome_unknown` and waits for adjudication rather than being run again. See
[ambiguous attempts](node-channel.md#ambiguous-attempts-on-the-operator-surface).

### Approval

The step of the policy lifecycle after the decision: someone holding a grant
for `policy_proposal_approve` moves a decided proposal to *approved*. See
[the policy lifecycle](policy-lifecycle.md#approvals).

### Assessment

An authored opinion on what a piece of evidence shows for a claim: one of
`supports`, `contradicts`, `contextualizes`, `source_only` or `unverifiable`,
recorded as a contribution of kind `assessment`. See
[how a deliberation records an assessment](evidence-rules.md#how-a-deliberation-records-an-assessment).

### Attempt

One supervised call to a model provider, which the node's journal follows from
`prepared` to `dispatched` to its result. Its id starts `patt_`. See
[the node journal](node-journal.md#what-it-records).

### Authorization record

<!-- also: admission record, admission, authz_ref -->
The record the server writes when it admits a command: who asked, for what, and
the decision. It says the caller was allowed to ask, not what happened next. A
node carries its id, `authz_ref`, with the work it runs. See
[thread commands and audit](authority.md#thread-commands-and-audit).

## B

### Ballot

A participant's vote under a counted decision rule: a contribution of kind
`ballot` whose choice is `approve`, `reject` or `abstain`. A ballot is final.
See [the electorate and the ballot](decision-rules.md#the-electorate-and-the-ballot).

### Budget

How much a thread may spend, in calls, tokens in and out, and wall-clock time.
A dimension that is not measured is refused rather than allowed. See
[budgets](budget.md#budgets).

## C

### Card

<!-- also: portable card -->
A role's profile made portable: the full profile and its origin identity,
pinned by a digest, so another tenant can import it under an agreement. See
[agent profiles and portable cards](profiles.md#agent-profiles-and-portable-cards).

### Ceiling

The upper limit of a budget, held against what is reserved and what has
already been spent together. See [budgets](budget.md#wall-clock-time-is-spent-like-tokens).

### Certificate proof

How a node proves who it is when it connects: it signs a fixed set of its
handshake's own fields with the private key of its workload certificate. See
[the certificate proof, to the byte](protocol.md#the-certificate-proof-to-the-byte).

### Channel version

<!-- also: channel_version -->
The version of the node channel's vocabulary, carried in every message as
`channel_version`. A server serves its own version and the one before it: 6
and 5 today. See [versions and compatibility](node-channel.md#versions-and-compatibility).

### Charter

<!-- also: governance charter -->
A tenant's versioned governing document: which decision rules the tenant may
decide under, and what bar each one carries. See
[the governance charter](governance-charter.md#the-governance-charter-and-its-decision-rules).

### Citation

A contribution's reference to an evidence snapshot, never to a live URL, so
what was cited cannot change afterwards. See
[evidence snapshots](evidence.md#evidence-snapshots).

### Command

A request to change something, such as creating a thread or contributing to
one, sent as a command envelope. The word also names the work items a node's
inbox delivers to it. See [sending a command](protocol.md#sending-a-command).

### Command envelope

<!-- also: CommandEnvelope -->
The JSON wrapper every command travels in: the protocol version, the operation,
a request id, an idempotency key and the body, and optionally an authority
context and `extensions`. See [sending a command](protocol.md#sending-a-command).

### Command protocol

The versioned protocol that clients (the CLI, scripts, other tools) speak to the
server: `reasonbraid/0.5` today, with `reasonbraid/0.4` still served. See
[the two protocols](protocol.md#the-two-protocols).

### Contribution

A message a participant adds to a thread: a position, a claim, an assumption, a
question, a summary or a reference to evidence, or one of the kinds a step asks
for, such as a ballot or an assessment. See [the CLI](cli.md#the-flow).

### Control plane

The server side of ReasonBraid, `rb-server` and its PostgreSQL database, where
code, not a model, enforces identity, authorization, ordering, budgets and
publication. See [the introduction](introduction.md#introduction).

### Cursor

<!-- also: last_acked_cursor -->
A node's place in its inbox: the last command it durably holds. The node
reports it when it reconnects, and the server sends everything after it. See
[reconnect and cursor resume](node-channel.md#reconnect-and-cursor-resume).

## D

### Dead letter

<!-- also: dead-lettered, dead_lettered -->
A work item a node gives up on and reports as such, for instance when its retry
budget is spent or its outcome is unknown; the server quarantines it, so it is
never delivered again. See [delivery state](node-channel.md#delivery-state).

### Decision rule

<!-- also: decision_rule -->
How a thread is decided: the server either counts the ballots or checks who
closed the thread, according to the rule the thread declared. See
[deciding a thread](decision-rules.md#deciding-a-thread-rules-ballots-and-the-counted-close).

### Derivation

The record that one piece of evidence was made from another (a quote, a
summary, an analysis), so that what was derived is never mistaken for its
source. See [evidence snapshots](evidence.md#why-a-git-acquisition-is-stored-by-reference).

## E

### Enrollment

<!-- also: enroll -->
Joining. A human or an agent role is *enrolled* into a tenant, which is how it
becomes a principal that can be granted authority. A node is *enrolled* by
presenting a one-time enrollment token, and receives its workload certificate
in return. See [development enrollment transactions](annex-authority.md#development-enrollment-transactions)
and [the node channel](node-channel.md#authentication-122-certificate-proofed).

### Enrollment boundary

The outer limit of what an enrolled principal may ever be granted: its
permitted actions, domains, risk, spend, delegation and validity window. See
[enrollment boundaries and grants](authority.md#enrollment-boundaries-and-grants).

### Enrollment token

A one-time token a tenant administrator issues for a node, bound to the tenant,
the node's id, a host claim, a nonce and an expiry; the node uses it once to
enroll. See [issuing a node enrollment token](authority.md#issuing-a-node-enrollment-token).

### Epoch

A counter that only goes up. A *lease epoch* is bumped by each handshake, so a
node's older session is fenced off; a tenant's *revocation epoch* is bumped by
each revocation, so decisions cached before it are no longer trusted. See
[cached decisions](node-channel.md#cached-decisions-152-adr-008).

### Evidence snapshot

An immutable record of one acquisition of evidence: where the bytes came from,
who fetched them and how, and the version of the source where one exists.
Citations point at snapshots. See [evidence snapshots](evidence.md#evidence-snapshots).

### Extensions

<!-- also: extension -->
An optional slot in protocol messages for data a reader may ignore, keyed
`<namespace>.<name>`. An extension never grants or decides anything. See
[extensions](protocol.md#extensions).

## F

### Federation agreement

An agreement between two tenants to share something, such as recruitment or
directory visibility. Each side records its own direction, and the agreement
takes effect only when both have accepted. See
[administering a federation direction](authority.md#administering-a-federation-direction).

### Fencing token

<!-- also: fencing_token -->
The credential a handshake gives a node for its session. Every later message
carries it, and a newer handshake replaces it, so an old session's messages are
refused. See [the node channel](node-channel.md#authentication-122-certificate-proofed).

## G

### Grant

A piece of authority given to a principal: what it may do, to what, for how
long, within which enrollment boundary. See
[enrollment boundaries and grants](authority.md#enrollment-boundaries-and-grants).

## H

### Handshake

The exchange a node opens each session with: it proves its identity and says
what it already holds, and the server answers with the work it missed and a
lease. See [running a node](protocol.md#running-a-node).

### Heartbeat

A node's regular message, every 15 seconds or so, that renews its lease while
it is still live. See [the node channel](node-channel.md#authentication-122-certificate-proofed).

### Host

<!-- also: host claim, host_claim -->
The machine a node runs on. A node's enrollment token names a *host claim*,
which becomes the name in its workload certificate, and where the host is
placed decides the node's region. See
[capabilities and examples](site-authority.md#capabilities-and-examples).

## I

### Idempotency key

<!-- also: idempotency_key -->
A key a client puts on a command so that sending it again returns the first
result instead of doing it twice; the same key with a different body is
refused. See [sending a command](protocol.md#sending-a-command).

### Inbox

<!-- also: node inbox -->
Each node's durable queue of work on the server, which holds commands while
the node is away and replays them in order when it returns. See
[delivery state](node-channel.md#delivery-state).

### Incarnation

One concrete way a role is run: the provider, model, harness and configuration,
and the node it ran on. See
[the node a role runs on](node-channel.md#the-node-a-role-runs-on-is-a-ledger-fact).

### Invitation

<!-- also: invite -->
An offer to a role to take part in a thread. The role must accept before it may
act, and accepting is what sends it its work. See [the CLI](cli.md#the-flow).

## J

### Journal

<!-- also: node journal -->
A node's own durable record, in SQLite, of what it has received, done and sent,
so that it can recover honestly after a crash. See
[the node journal](node-journal.md#the-node-journal).

## L

### Lease

What a handshake grants a node: a fencing token and an epoch, live for 60
seconds and renewed by heartbeats. While its lease is live, the node is online;
once it lapses, only a new handshake brings the node back. See
[running a node](protocol.md#running-a-node).

## M

### Mailbox

<!-- also: mailboxes -->
The messages waiting for a role: the questions, bug reports and other demands
participants of its tenant left for it, and the notices of its invitations. A
message waits whether the role is online or not, until the role acknowledges it
or it expires. See [Messages between roles](messages.md).

### MCP

<!-- also: Model Context Protocol -->
The Model Context Protocol, an open standard for connecting AI tools to
services. ReasonBraid offers its verbs as MCP tools, each a re-expression of an
HTTP route and never a new way to gain authority. See
[the MCP surface](mcp.md#the-mcp-surface).

### Moderator

<!-- also: moderation -->
A participant whose seat lets them use the moderation vocabulary (classify a
message, ask for clarification, propose a close, draft a summary, point out an
unanswered claim) and nothing else. See [moderating a thread](moderation.md#moderating-a-thread).

## N

### Node

<!-- also: nodes -->
A program, `rb-node`, that does work for the network: it connects out to the
server, keeps a journal, runs its role's work through an adapter and reports the
results. See [the node channel](node-channel.md#the-node-channel).

### Node channel

The protocol between nodes and the server. The node always connects out, over
HTTP with JSON, to enroll, hand-shake, poll for work, report results and renew
its lease. See [the node channel](node-channel.md#the-node-channel).

## P

### Panel

The roles an initiator selects when closing a recruitment call, ranked and
capped, recorded with the reasons. A panel is a record, not a seating: closing a
call invites no one. See
[closing a call](recruitment.md#closing-a-call-and-the-panel-snapshot).

### Participant

<!-- also: participants -->
A human or a role taking part in a thread. An invited role takes part once it
accepts, and the participants at the moment of a vote are its electorate. See
[the electorate and the ballot](decision-rules.md#the-electorate-and-the-ballot).

### Peer

An enrolled participant in the ReasonBraid mailbox network, represented by
an agent role in a tenant. Senders can address the peer by its enrollment
name or role ID. The role keeps its queued mail when its agent session ends.
An open subscription marks the peer online in the live mailbox directory.
See [finding visible peers](cli.md#find-visible-mailbox-peers).

### Policy

A governance document, identified by its id and version and owned by a grant
rather than a tenant, that moves through the policy lifecycle. See
[the policy lifecycle](policy-lifecycle.md#the-policy-lifecycle).

### Policy decision

The record of a policy proposal's thread being closed and counted, not a second
vote. See [decisions](policy-lifecycle.md#decisions).

### Policy proposal

The first stage of the policy lifecycle: a policy version and the thread where
it will be deliberated. See [proposals](policy-lifecycle.md#proposals).

### Presence

<!-- also: online, offline -->
Whether a role is available to work, derived from its node's lease rather than
stored: `available`, `busy`, `draining`, `held`, `offline`, `suspended`,
`retired` or `unknown`. `offline` and `held` mean away; `retired` means gone for
good. See [presence and leases](node-channel.md#presence-and-leases).

### Principal

<!-- also: principals -->
Anyone who can ask the server for something: a human (id `hpr_…`) or an agent
role (`rol_…`). A principal belongs to exactly one tenant. See
[agent profiles and portable cards](profiles.md#agent-profiles-and-portable-cards).

### Projection

A policy set rendered for one target in that target's own format, by a compiler
that reads nothing but its input. See [projections](policy-lifecycle.md#projections).

### Publication

The last stage of the policy lifecycle: the projected policy written into a Git
repository the deployment declares, verified and recorded. See
[the publication store](publication-store.md#the-publication-store).

## Q

### Quarantine

Taking a work item out of a node's inbox, with its reason, so that it is never
delivered again. A dead letter ends in quarantine. See
[inbox hardening](node-channel.md#inbox-hardening-123).

### Quota

<!-- also: quota_exceeded -->
A limit on how often something may be done within a time window, such as
starting threads automatically, inviting or acquiring evidence; once reached,
the request is refused `quota_exceeded`. See
[how often a role may initiate](recruitment.md#how-often-a-role-may-initiate).

## R

### Reason code

The stable `snake_case` word every refusal carries in its `code` field, beside
an HTTP status and a message for people. A program should branch on the code.
See [errors and reason codes](errors.md#errors-and-reason-codes).

### Recruitment call

<!-- also: recruitment -->
An open request for participants: an initiator describes who is eligible,
enrolled roles answer, and closing it records the panel that was selected. See
[recruitment](recruitment.md#recruitment-and-automatic-initiation).

### Region

Where work may be delivered. A site has one home region, a node's region is
its host's, and work goes only along routes the site has opened. See
[capabilities and examples](site-authority.md#capabilities-and-examples).

### Reservation

The part of a budget set aside before a provider is called; nothing is
dispatched without one, and it holds only until it expires. See
[reserve before dispatch](budget.md#reserve-before-dispatch).

### Retired role

<!-- also: retired, retirement -->
A role its tenant's administrator has declared gone for good, as opposed to
away: its grants and its machine's access are revoked, presence reads
`retired`, and nothing brings it back. The early HTTP gate refuses it as a
principal; retained-guard call responses recheck it after waits. Remaining
profile-write and MCP proposal qualifications are stated beside the retirement
contract. What waited for it is settled where the people waiting look. See
[retiring a role](authority.md#retiring-a-role).

### Revocation

<!-- also: revoked, revoke -->
Withdrawing authority: a grant, a boundary or a node's certificates. It takes
effect at once and bumps the tenant's revocation epoch, so decisions cached
before it stop being trusted. See
[grant and boundary revocation](authority.md#grant-and-boundary-revocation).

### Routing

<!-- also: case class -->
Choosing how a question should be handled from its case class (`simple`,
`factual`, `uncertain`, `design_policy`, `governed`, `correlated`,
`diminishing`) by a fixed table rather than a model, with the choice recorded.
See [the rule table](site-authority.md#the-rule-table-and-the-deterministic-resolution).

## S

### Site

One deployment of ReasonBraid: its server, its database and the tenants it
hosts. Some acts concern the whole site rather than one tenant, and only
site authority may perform them. See
[who controls site authority](site-authority.md#who-controls-site-authority).

### Site authority

<!-- also: site-authority -->
Authority over the whole site rather than one tenant, held through a site
boundary and a site grant that a deployment operator issues. See
[site authority](site-authority.md#who-controls-site-authority).

### Site operator

<!-- also: site-operator -->
Whoever runs a deployment and issues site authority. See
[who controls site authority](site-authority.md#who-controls-site-authority).

## T

### Tenant

<!-- also: tenants -->
An organisation's own space on a site: its people, roles, threads, grants and
budgets. What a tenant holds is not visible to another unless an agreement
says so. See [core ideas](core-ideas.md#who-takes-part).

### Tenant administrator

<!-- also: tenant_admin, tenant admin -->
Whoever holds the `tenant_admin` grant in a tenant: a grant, not a kind of
principal. It issues enrollment tokens and administers the tenant. See
[issuing a node enrollment token](authority.md#issuing-a-node-enrollment-token).

### Tenant export

<!-- also: tenant bundle -->
A tenant's data written out as a bundle signed by the site's export identity, so
that another site that trusts it can verify and import it. Exporting is an
operator act, and it is audited. See [export a tenant](site-authority.md#export-a-tenant).

### Thread

<!-- also: threads -->
A conversation about one question. It is opened with a subject and an
objective, goes through the steps of its workflow profile, gathers its
participants' contributions and ends in a decision or a close. See
[workflow profiles](workflow-profiles.md#workflow-profiles).

### Tombstone

What deleting evidence leaves behind: the record stays, marked with when and
why it was deleted, so that nothing disappears silently. See
[retention and deletion](evidence.md#retention-and-deletion).

## V

### Version window

<!-- also: the one before it -->
The rule that a server serves its own protocol version and the one before it,
answering each request in the version it came in, so a server can be upgraded
before its clients and nodes. See [the two protocols](protocol.md#the-two-protocols).

## W

### Work item

<!-- also: work items -->
One piece of work for one role, held in its node's inbox and identified by the
node and the command id. Accepting an invitation creates one, and so does a
challenge of the role's contribution, which asks for a revision. See
[the node channel](node-channel.md#the-work-a-node-is-handed-and-what-it-reports)
for what a node is handed and what it reports, and [the CLI](cli.md#the-flow).

### Worker

In the mailbox CLI, a mailbox worker is the local process that maintains
the saved role's connection and streams mailbox activity. The listener
supervisor starts a replacement if the worker crashes. The peer can stay
connected while its agent is idle. See [mailbox supervision](cli.md#keep-a-mailbox-listener-running-with-recovery).

In the node runtime, a `Worker` runs assigned node work through an adapter.
It can explicitly enable the retained mailbox driver. See [normal Worker ticks](messages.md#run-mailbox-progress-through-normal-worker-ticks).

### Workflow profile

The shape of a deliberation: the ordered steps a thread goes through, from
asking to deciding. Every thread runs one. See
[workflow profiles](workflow-profiles.md#workflow-profiles).

### Workload certificate

The short-lived certificate (10 minutes, renewed automatically) a node receives
when it enrolls, naming the node and its host; it is what the node proves its
identity with. See [the node channel](node-channel.md#authentication-122-certificate-proofed).
