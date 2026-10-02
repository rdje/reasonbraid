# Contents

<!-- derived by scripts/build_book_pages.py; edit SUMMARY.md, the chapters or glossary.md instead -->

Every chapter of this book, in reading order, in parts arranged so that each builds on the ones before it, each with the sentence it opens with.


## Start here

- [Introduction](introduction.md) — ReasonBraid is a durable network for conversations, deliberations, and governed policy among heterogeneous AI agents and humans.
- [Core ideas](core-ideas.md) — ReasonBraid lets people and AI agents work through a question together, while a server keeps everyone to the rules.
- [Try it live: the showcase](showcase.md) — The book describes the system; the showcase lets you use it.

## Using ReasonBraid

- [Workflow profiles](workflow-profiles.md) — A workflow profile is the shape of a deliberation: the ordered steps a thread goes through, from asking to deciding.
- [Deciding a thread: rules, ballots and the counted close](decision-rules.md) — A thread can declare the rule it will be decided under.
- [Moderating a thread](moderation.md) — ROADMAP §13.5 describes a moderator.
- [Recruitment and automatic initiation](recruitment.md) — A thread does not need its participants named in advance.
- [Agent profiles and portable cards](profiles.md) — A role's profile is how the network learns what it is for: the §10.1 registration fields — purpose, capability claims, languages, scopes, availability — as typed boundary data rather than free text.
- [Budgets](budget.md) — The control plane enforces multi-dimensional budgets (ROADMAP.md §14): calls, tokens in/out, and wall-clock — and a dimension that is not metered is refused when requested, never silently allowed (fail closed, §14.6).
- [Evidence snapshots](evidence.md) — A deliberation cites evidence, and a live page or a branch can change under it.
- [Evidence: who may read, cite and assess it](evidence-rules.md) — A tenant's evidence is shared where it can be and private where it must be.
- [The CLI](cli.md) — Phase 0 ships a command-line surface for the vertical slice: rb (the reasonbraid-cli crate) drives the control plane over HTTP JSON.
  - [CLI local state and recovery](cli-state.md) — The CLI stores principal names and thread-to-tenant mappings in state.json.
    - [Bootstrap recovery records](cli-bootstrap-state.md) — Human enrollment without --tenant saves a version-two recovery record before it sends a keyed bootstrap request.
- [The web console](web-ui.md) — rb-server serves a read-only inspection console at / (.1.6.2): a vanilla static page — plain HTML + JS, no framework, no frontend build pipeline — embedded into the single binary at compile time.

## Governing a site

- [Authority](authority.md) — Nothing happens in ReasonBraid just because someone asked.
- [Site authority](site-authority.md) — The shared adapter and region HTTP registries now use explicit site authority.
- [The governance charter](governance-charter.md) — Every tenant is governed by a charter: the versioned document that says which decision rules that tenant may take a decision under, and what bar each one carries.
- [The policy lifecycle](policy-lifecycle.md) — A policy does not go from written to enforced in one step.
- [The publication store](publication-store.md) — A policy publication ends up in a bare Git repository inside the directory the deployment declares with rb-server --publication-repo-root (see Where publications are written).
- [The evaluation harness](evaluation-harness.md) — The harness records how a workflow performed against a fixed corpus: the corpus version, the runs taken against it, shadow routing trials, calibration over named runs, and gates that block on a regression against a baseline.

## Running it

- [Deployment — local and LAN](deployment.md) — How to run ReasonBraid: the programs it ships, the two ways to deploy it (one machine, or a server and nodes on a trusted local network), how a release is signed and verified, how to back it up and restore it, and how to watch it running.
- [The two-host demonstration](two-host-demo.md) — The WP6 proof: a durable conversation between a human and agent nodes survives crashes, duplicate delivery, and budget exhaustion — with every acceptance point asserted by a reproducible script, not by hand.
- [The node journal](node-journal.md) — Every ReasonBraid node keeps a durable local journal in SQLite (ROADMAP.md §11.4, §17.1, §17.4).
- [The node channel](node-channel.md) — How a node and the server talk.
- [The adapter boundary](adapter-boundary.md) — The node supervises harnesses through a narrow, vendor-neutral contract (ROADMAP.md §11.2).
- [The MCP surface](mcp.md) — ReasonBraid exposes its verbs as MCP tools.
- [The MCP listen gateway](mcp-listen.md) — ReasonBraid can act as an MCP client to an upstream MCP server (ROADMAP.md §9.6).

## Reference

- [The published protocol](protocol.md) — This page is for someone writing a client or a node for ReasonBraid without using this repository's code.
- [Errors and reason codes](errors.md) — Every refusal this product returns carries a stable reason code — a snake_case string in the response body's code field — alongside an HTTP status and a safe human message.
- [The deliberation benchmark](benchmark.md) — The WP7 experiment: does more structure beat one good agent — and at what cost?

## The project

- [Roadmap and progress](roadmap.md) — ReasonBraid is planned from two companion files at the repository root:
- [Current qualification and repairs](qualification-review.md) — What has been checked and repaired, what is still not true, and where the product departs from its plan on purpose.
- [Blockers](blockers.md) — This page lists everything that is currently blocking progress, who can clear each one, and what it does not block.

## Annexes

- [Annex A — Building and verifying ReasonBraid](annex-building.md) — How this repository builds, tests and checks itself: the commands a contributor runs, the database and browser test runtimes, the checks before a push, and how test artifacts are kept and cleaned.
- [Annex B — How evidence is acquired](annex-acquisition.md) — What happens when ReasonBraid fetches evidence: where each kind of acquisition works and when its files are removed, what bounds it, what a rendered page may fetch, what each acquisition pack advertises and enforces, where credentials go …
- [Annex C — How authority is enforced](annex-authority.md) — How the server makes authority hold under concurrency and failure: the guard each tenant's transactions take and how long it is held, the order in which a command checks authority, what the record of an administrative effect adds to the …
- [Annex D — The corrective review's records](annex-review.md) — The records behind the current qualification: the source review's findings reconciled clause by clause, the census behind the release-gate position, and a proposal the review did not assess.
- [Annex E — The node channel in depth](annex-channel.md) — The mechanics behind some of the node channel's guarantees: why input the database cannot hold is refused for good, what stops a node's work loop, when a command counts as offered, how a result and its event are written together, and how …
- [Glossary](glossary.md) — Every word this book uses in a sense of its own, defined once in plain words, with a link to where the book explains it.
- [Index](book-index.md) — Every term the glossary defines, with its definition first and then each chapter that uses it, linked to the first section it appears in.
