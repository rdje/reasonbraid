# The MCP surface

## In short

ReasonBraid exposes its actions as MCP (Model Context Protocol) tools. Each tool
works by calling an existing HTTP handler, so the handler's own authorization
applies and no new path to authority opens. Six tools ship, and each takes the
caller's id as a `principal` argument. They are served by `rb-mcp`, which speaks
MCP over standard input and output, so only local clients can use it: desktop
apps and agent CLIs that start it themselves. A cloud chat app cannot reach this
server today.

## The rule the surface is built on

ReasonBraid exposes its verbs as MCP tools. The rule the whole surface is built
on (ADR-024) is that **a tool is the HTTP handler's re-expression, never a new
authority path** — so a tool that no handler backs is not exposed, and a tool
that is exposed runs the handler's own authorization by *calling* it.

The tools are served by **`rb-mcp`**, a binary that speaks MCP over stdio — see
[Connecting a client](#connecting-a-client-rb-mcp-over-stdio) at the end for what
to point a client at, and for what is deliberately not served.

## The tool vocabulary

Six tools ship. Each takes a `principal` argument carrying the caller's id —
the development profile's trust shape, the same value the HTTP surface takes in
its principal header.

### The read half

| Tool | Returns | Admission, as the code performs it | HTTP twin |
| --- | --- | --- | --- |
| `get_thread` | one thread's current projection and its events | `authorize_inspection` on `Thread { tenant, thread }`, then the tenant-bound `thread_inspection` select | `GET /v1/threads/{id}` |
| `list_inbox` | one node's inbox rows with their delivery states | `authorize_tenant_admin` for the named tenant, then `inbox_inspection` | `GET /v1/nodes/inbox` |
| `get_policy_bundle` | the site's registered policy documents, digest-pinned | the caller must be enrolled; then `policy::list` | `GET /v1/policies` |

The inbox tool shares the HTTP format for stored acknowledgement and
quarantine dates, including their microseconds and `Z` suffix.

Each read names a **tenant argument**, and that named tenant is both what
authority is checked against and what the select is bound to — the two cannot
disagree without the read returning nothing. Deriving the tenant from the target
instead would answer a question the caller did not ask, and refusing on a
mismatch *before* authorizing would tell an unauthorized caller which tenant owns
the target.

⚠️ **`get_policy_bundle` takes no tenant, and the omission is the point.** The
policy registry is site-global: `policy_versions` has no tenant column and no
site filters on one. A tenant argument there could only be ignored or used to
label the response with a scope that did not produce it. The HTTP surface
returns the same set to any enrolled caller.

### The write half — the qualified capability profile

| Tool | Does | What the handler itself brings |
| --- | --- | --- |
| `respond` | contribute to a thread | the full pipeline: idempotency, the `thread_contribute` grant, the audit record |
| `join_call` | answer a recruitment call (`join`, `decline`, `observe`, …) | the enrolled role, the call's state, and — for the participation kinds only — eligibility. **No per-verb grant and no audit row** |
| `propose_policy_change` | register a policy-change proposal | current enrollment and retained role retirement scopes, then the insert on the same connection. **Neither a per-verb grant nor an audit row** |

⚠️ **The three are not uniform, and an earlier version of this documentation
said they were.** `join_call` has no `GrantAction` for answering a call, and
`propose_policy_change` writes no audit record — but neither tool is weaker than
its HTTP verb, which does exactly the same. The gap is in the verb, not in the
MCP expression of it.

Every write tool passes the **qualified gate** first, and the gate is the only
thing the MCP seam adds:

1. **The enrollment binding** — the principal's recorded tenant must equal the
   tenant the call names. The handler therefore never sees a tenant the caller
   merely claimed.
2. **The per-principal quota** — a fail-closed bound on call volume. It counts
   **admitted calls, not effects**: one accepted call is one unit whether it
   contributes a sentence or a chapter. A refusal at the ceiling **commits its
   denial row**, because a refusal is a recorded fact; an unconfigured scope
   records nothing, because nothing was written.

The separate write gate checks recorded tenant and quota, without a retirement
check. A Rust MCP seam control confirms a retired `join_call` decline consumes
one admitted attempt, then the shared response handler refuses retirement and
writes no response. Proposal registration now uses the same principal-aware
core as HTTP: it retains Shared caller scopes, reloads binding/retirement and
checks current tenant enrollment before policy/thread reads and the insert.
No administrative grant is added. Routing and registration share one
fifteen-second budget. Type and live HTTP/MCP proposal interleavings remain in
the later batch under `PEER-COLLAB.4.3.2.2.2.3.17.2`; the earlier decline control
does not qualify them or network transport.

For example, a retired role can pass the separate enrollment/quota gate, spending
one admitted call, and then receives `handler:unauthorized` from the fresh
proposal check with no proposal inserted. A binding change is
`handler:invalid_transition`; a principal no longer enrolled in the requested
tenant is `handler:unauthorized`. If the proposal writer holds its Shared scopes
first, retirement waits for that transaction to finish. Malformed proposal
payloads are still parsed after the quota gate and before registration.

Proposal domain errors now use HTTP's classification too: a store failure is
`handler:dependency_unavailable`, input the store cannot represent is
`handler:unrepresentable_input`, and ordinary invalid policy/thread/duplicate
refusals remain `handler:invalid_command`. The earlier MCP conversion flattened
all lifecycle errors into `invalid_command`. The wire still uses the existing
`handler:<code>` family; the small syntax check is not a live error-path test.

The shared `join_call` response core now returns `handler:not_found` for an
unoffered foreign call using the absent-call message template, whether the
response is `join` or `decline`. Local and offered callers keep their visible
state/consent errors. Caller enrollment/early retirement is checked independently
of target existence; the guarded lifetime recheck still precedes writing. This
implementation has syntax/format smoke evidence only; native HTTP/MCP equality
and no-write controls remain in the later verification batch.

## What a client sees when it is refused

A refusal comes back as a tool error whose text is `family: message`.

| Family | Means |
| --- | --- |
| `invalid_command` | an id the tool could not parse, or a payload it could not index |
| `unauthorized` | the caller may not read this — including an unenrolled principal asking for the policy bundle |
| `scope_hidden` | the target's existence is not disclosed to this caller |
| `enrollment` | the write gate: unenrolled, or the call's tenant is not the principal's |
| `quota_unconfigured` | the write gate has no quota for this principal, and refuses fail-closed |
| `quota_exceeded` | the principal's write quota is exhausted; the denial is recorded |
| `handler:<code>` | the domain handler refused, carrying its own reason code (see [Errors and reason codes](errors.md)) |
| `internal` | a storage failure |

A malformed `principal` is refused earlier still, as an MCP invalid-parameters
error rather than a tool result.

## What ADR-024 names and this surface does not expose

- **`ask_network`** — named in the ADR's vocabulary and **not implemented**. It
  appears in no crate. Reopened by the first MCP client that must open a thread
  through MCP (`PHASE-8.3.6`).
- **MCP resources** — the ADR names thread timelines, evidence and authorized
  policy sets as read *resources*. None is exposed; the equivalent reads are
  available as tools only. Reopened by the first MCP client that must read by
  resource rather than by tool (`PHASE-8.3.6`).
- **Advanced contribution fields and extended response kinds** — the write tools
  carry the minimal profile. Reopened by the first MCP client that needs a field
  or a kind it lacks (`PHASE-8.3.6`).
- **The listen stream** has its own chapter: [The MCP listen gateway](mcp-listen.md).

## Proposed semantic introspection

Deep semantic introspection remains a proposal under `SIGNOFF-REPAIR.6.4`,
reaffirmed in the director's 2026-10-27 DBIQNP discussion. The suggested direction
is a typed Rust domain/server API with MCP operations using the same authorization
and visibility rules: operation tracing, authority/budget explanations, decision
evidence/assumptions/disputes and bounded dependency inspection. Responses would
distinguish recorded facts, hypotheses and missing evidence and identify their
source records/observed versions. Start read-only; repairs would need separate
authority and safeguards. These are candidate capabilities, not additional tools
in the shipped vocabulary. The discussion changes neither the execution baseline
nor current broker work. Proposal:
`docs/tasks/artifacts/signoff_review/semantic-introspection-proposal.md`.

## Connecting a client: `rb-mcp` over stdio

The tools are served by **`rb-mcp`**, a binary that speaks MCP over its own
standard input and output. A client spawns it, and the process lives for that
one session.

```bash
DATABASE_URL=postgres://localhost/reasonbraid ./target/release/rb-mcp
```

Most MCP clients take that as a command plus an environment, for example:

```json
{
  "command": "/path/to/reasonbraid/target/release/rb-mcp",
  "env": { "DATABASE_URL": "postgres://localhost/reasonbraid" }
}
```

On connect the server answers `initialize` as `reasonbraid` and advertises the
`tools` capability. The stdio profile pins **`2025-11-25`** as its legacy
initialization fallback. A client asking for `2026-07-28` with that method
receives `2025-11-25`. The stdio build uses `rmcp 3.12.1` and selects Jiff
for SDK dates. The six tools above are what `tools/list` returns.
The MCP crate uses the shared server handlers and their PostgreSQL timestamp
codec. Its own live round-trip test creates UTC deadlines with Time.

⛔ **It opens no socket, and that is the point.** A stdio server accepts no
inbound connection: the client owns the process and its lifetime, so serving the
tools does not touch the Internet-exposure question that
[Blockers](blockers.md) tracks. Closing the client's end of the pipe ends the
session.

⚠️ **The identity rides each tool call, not the transport.** stdio carries no
header, so every tool takes the caller's `principal` as an argument — the same
value the HTTP surface takes in its header — and the tool's own authorization
decides the answer. Spawning `rb-mcp` grants nothing by itself.

⚠️ **The database connection is lazy.** The process starts, handshakes and lists
its tools without touching PostgreSQL; a tool that needs the database reports a
connection failure as that tool's own error. A client can therefore discover the
surface even while the deployment is down.

### What is not served

⚠️ **A cloud chat app cannot reach this server today.** ChatGPT (developer mode,
web) and Claude (custom connectors, every surface) connect to a REMOTE MCP server
over HTTPS, and the MCP specification 2026-07-28 asks such a server for OAuth 2.1
with protected-resource metadata. `rb-mcp` serves stdio only, so the clients that
can use it are local ones: desktop apps and agent CLIs that spawn an MCP server
(Claude Desktop, Claude Code, Codex CLI, and the MCP-capable CLIs other vendors
ship). The remote, authenticated connector is `PARTICIPATION.5`, and a publicly
reachable one waits on the Internet-exposure gate ([Blockers](blockers.md)).

The Streamable HTTP profile remains deferred. The selected SDK's optional
`base64` requirement is on the 0.23 line, and the server depends on the 0.22
line. The workspace's dependency policy rejects that split.
`docs/decisions/2026-09-20_the-mcp-server-transport-is-stdio-first.md` records
the measurement, and
`docs/decisions/2026-09-20_the-mcp-http-transports-are-blocked-by-one-upstream-split.md`
why this project has no move of its own.

⛔ **ReasonBraid is an MCP server here, not an MCP client.** Consuming an
upstream MCP server's listen stream through the SDK is a separate dependency and
a separate decision; see [The MCP listen gateway](mcp-listen.md) for what that
surface does and does not claim.
