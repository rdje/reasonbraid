# Errors and reason codes

## In short

Every refusal from ReasonBraid carries a stable reason code in its `code` field,
plus an HTTP status and a human message. A client should branch on the code; the
message is for a person and may change. The chapter lists every code the server
emits, and the build fails if one is left out. Preserve a code you do not
recognize: the registry is versioned and will grow. Treat
`commit_outcome_unconfirmed` as unknown, not failed, because retrying blindly
can duplicate an effect.

## The shape of a refusal

Every refusal this product returns carries a **stable reason code** — a
snake_case string in the response body's `code` field — alongside an HTTP status
and a safe human message. The code is what a client should branch on; the
message is for a person, and it may change.

```json
{ "code": "quota_exceeded", "message": "the tenant's monthly call quota is exhausted" }
```

**A request body that does not deserialize** is refused before the handler runs,
and its status says which way it failed; the code is `invalid_command` either
way, and the `message` is the parser's own sentence, which names an unknown,
missing or mistyped field:

| status | the body | example |
| --- | --- | --- |
| `422` | parses, but is not the route's declared shape | an unknown field, a missing one, a string where a number goes |
| `400` | does not parse as JSON at all | `{` |
| `413` | is larger than the route accepts | |
| `415` | is not declared as JSON | no `content-type: application/json` |

```json
{ "code": "invalid_command",
  "message": "Failed to deserialize the JSON body into the target type: author: unknown field `author`, expected one of `claim_id`, … at line 1 column 33" }
```

A `400 invalid_command` produced by the HANDLER itself is a different level: the
body was the right shape and the request is still wrong. The site acts are the
one exception: they answer every malformed body `400` with a fixed message,
because an operator surface does not echo malformed input. Until 2026-09-26
fifty-two routes answered a malformed body with the web framework's default, a
plain-text sentence with no `code` (`SIGNOFF-REPAIR.11.36`,
`docs/decisions/2026-09-26_a-body-refusal-keeps-its-status-and-gains-a-code.md`).

## Two lists, and why both exist

`ROADMAP.md` §9.8 publishes a **stable registry** of 20 codes, mirrored in
`reasonbraid_core::KnownReasonCode`. That list is deliberately the *complete*
error model rather than the subset this build happens to use: a client and a
server can name a code consistently even when neither has reached the feature
that emits it.

The product also emits codes that postdate that list. A client decoding one gets
`ReasonCode::Unknown`, which **preserves the string verbatim** rather than
dropping it — the designed forward-compatibility path, not an accident.

What was missing until `SIGNOFF-REPAIR.11.7` is the list below: nothing told a
client author which codes this build actually emits, so the only way to learn
about `quota_unconfigured` was to receive one.

## Every code the server emits

Derived from the server's sources and held in step by the `REASON-CODE-DOC`
gate — a code the server can emit and this table does not name fails the build.
Re-derive it with `python3 -B scripts/census_reason_codes.py`.

**§9.8** marks a code in the stable registry; **ext** marks one this build added
after §9.8 was published.

| Code | HTTP | Registry | What it means |
| --- | --- | --- | --- |
| `unauthenticated` | 401 | §9.8 | No principal was presented, or the header was malformed. |
| `unauthorized` | 401 / 403 | §9.8 | A principal was presented and is not permitted this action on this resource. |
| `scope_hidden` | 404 | §9.8 | The resource may exist, but naming that is outside the caller's scope. Existence is never leaked across a tenant boundary. |
| `invalid_command` | 400 / 409; 413 / 415 / 422 for a body | §9.8 | The request is structurally wrong, or names something the command cannot accept. A body that does not deserialize keeps its own status (see above). |
| `invalid_transition` | 409 | §9.8 | The aggregate cannot make this move from the state it is in. |
| `version_conflict` | 409 | §9.8 | An optimistic-concurrency check failed; re-read and retry. |
| `idempotency_mismatch` | 409 | §9.8 | The idempotency key was reused with a different payload. |
| `dependency_unavailable` | 500 | §9.8 | A dependency this request needs did not answer. |
| `publication_conflict` | 409 | §9.8 | Stored publication content does not match its record: `GET /v1/policy-bundles/{manifest_digest}` found a manifest or bundle that does not hash to what the record names, and refused to serve it. See [Reading a published bundle](policy-lifecycle.md#reading-a-published-bundle). |
| `protocol_incompatible` | 400 | §9.8 | The command protocol or node channel version is one the server does not serve. The message names the range it serves: `{"min": "reasonbraid/0.4", "max": "reasonbraid/0.5"}` for the command protocol, `{"min": 5, "max": 6}` for the node channel ([the published protocol](protocol.md)). |
| `invalid_extensions` | 400 | ext | A message's `extensions` slot was refused: sent in a version that has none (a `reasonbraid/0.4` command envelope, a version-5 channel message), or outside its bounds (more than 16 keys, a key longer than 64 bytes or not `<namespace>.<name>`, more than 4,096 bytes). The message says which. |
| `budget_unavailable` | 409 | §9.8 | The budget ceiling has no room for what the request would reserve. Emitted by the possible-duplicate replay when the thread's ceiling cannot pay for the re-run; the denial is also a row in the budget ledger. |
| `ledger_overflow` | 500 | ext | `GET /v1/admin/usage` cannot total the tenant's thread/mailbox amounts or reported-value counts because a checked sum exceeds what `u64` counts. The message preserves the dimension and both addends. Admission refuses the same ledger with `budget_unavailable` rather than lending. |
| `not_found` | 404 | ext | The named resource does not exist within the caller's scope. |
| `ambiguous_peer` | 409 | ext | The exact mailbox name matches more than one active peer in the caller's tenant. Use an unambiguous enrollment name or a known role ID. |
| `unknown_node` | 404 | ext | The node id is not enrolled. Distinct from `not_found` so a channel client can tell "re-enroll" from "wrong id". |
| `recipient_refuses` | 403 | ext | The addressed role refuses messages from this sender, by name or by refusing every sender. Nothing is written and none of the sender's limit is used. Retrying will not help until the recipient clears the refusal — see [refusing a sender](messages.md#refusing-a-sender). |
| `recipient_retired` | 410 | ext | The addressed role has been retired by its tenant: gone for good, so the message is not kept. Distinct from a role that does not exist, which is `invalid_command`. Retrying will not help; address another role — see [retiring a role](authority.md#retiring-a-role). |
| `quota_exceeded` | 429 | ext | A declared usage quota for this scope is exhausted. The window slides; retry later. Emitted by `thread.invite` (tenant scope), the MCP write gate (principal scope), `POST /v1/resources/{id}/resolve` (resolver and destination scopes), `POST /v1/threads/auto` (initiator scope — see [how often a role may initiate](recruitment.md#how-often-a-role-may-initiate)), and `POST /v1/messages` (sender scope — see [what a send is checked against](messages.md#what-a-send-is-checked-against-in-order)). |
| `quota_unconfigured` | 503 | ext | The scope has **no** configured quota, and the surface fails closed rather than admitting an unbounded caller. Retrying will not help until an operator declares a bound. ⚠️ For the two acquisition scopes this means neither a specific bound **nor** the tenant's default one exists — see [what an acquisition costs](evidence-rules.md#what-an-acquisition-costs-the-caller). |
| `storm_control` | 429 | ext | A §10.7 storm control refused: an open-call fan-out cap, an autonomous-initiation cycle or an over-deep chain, or a node whose offline backlog is at its cap. **Every one is recorded** and listed by `GET /v1/admin/storm-refusals` (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.4`). |
| `region_route_refused` | 409 | ext | The node the work would go to sits in a region the site's home region has no route to: undeclared, or declared with no pair from home. Nothing is queued and the command rolls back. It succeeds once the site pairs the regions or places the host elsewhere. |
| `classification_unqualified` | 409 | ext | The thread's classification requires a qualified evaluator profile and the deployment registers none. |
| `idempotency_conflict` | 409 | ext | A bootstrap request id is already bound to a different request. Distinct from `idempotency_mismatch`, which is about a replayed command's payload. |
| `commit_outcome_unconfirmed` | 500 | ext | The transaction's outcome is genuinely unknown — **not** a failure. Inspect the target before retrying; the write may have committed. |
| `publication_repository_unconfigured` | 503 | ext | The deployment declares **no** publication repository root, so the publish verb is closed. Like `quota_unconfigured` this is a deployment gap, not a request fault: retrying with another `repo_path` will not help until an operator configures one. |
| `undeclared_region` | 400 | ext | Both regions must be **declared** before they can be paired. A DOMAIN refusal from the site registry, not an authority one — the caller held the grant and asked for something the registry cannot express. ⚠️ Documented only in `SIGNOFF-REPAIR.13.4.6.1`: it is emitted through a JSON object rather than the error struct, so the census that keeps this table honest could not see it and reported full coverage while this row was missing. |
| `bundle_unwritten` | — (`rb-site` exit 1) | ext | `rb-site tenant export` recorded the export in the site audit (its `audit_id` is in the answer) but could not write the bundle: an existing file is never replaced. Choose another `--out` and export again; each export is audited. See [site authority](site-authority.md#export-a-tenant). |
| `unknown_host` | 400 | ext | Placing a host named a host id the site has no record of. A DOMAIN refusal from the site registry, like `undeclared_region`: the caller held the grant. |
| `unrepresentable_input` | 400 | ext | The input holds a character the store cannot represent (U+0000, the NUL character). **Permanent**: the same input is refused again, so a caller must change it rather than retry. A genuine store fault on clean input is `dependency_unavailable`, never this. Emitted by the node channel and the command API alike (`SIGNOFF-REPAIR.4.4.10.1`). |

⚠️ `commit_outcome_unconfirmed` is the one a client must not treat as a failure.
It is the honest answer when the server cannot observe whether its own commit
landed, and retrying blindly can duplicate an effect. The CLI's
`--resume-bootstrap` exists for exactly this case.

⚠️ **What the MCP write quota counts, because a client can be surprised by it.**
The principal-scope quota on the MCP write tools bounds **calls**, not effects.
It is charged when the gate admits the call — before the handler runs — so:

- a call the handler then refuses, for example because the role holds no
  `thread_contribute` grant, **has still spent quota**; and
- an identical call repeated, which the pipeline correctly replays rather than
  performing twice, **spends quota again** even though no second contribution is
  written. The replayed response carries the original event id and says
  `"replayed": true`.

That is deliberate. The surface being bounded is the call itself, so refunding on
refusal would leave a caller with an unlimited supply of refused calls — the
storm the bound exists to stop, inverted rather than prevented. A `429
quota_exceeded` therefore counts every call a principal made in the window, not
every one that achieved something.

## Every `kind` an acquisition refusal carries

⛔ **These are NOT the codes above.** An acquisition that fails puts a refusal in
`acquisition_error`, whose field is **`kind`**, not `code` — a separate
namespace that shares not one string with the §9.8 registry. A client handling
a resource resolution branches on both, in different places:

```json
{ "acquisition_error": { "kind": "timed_out", "message": "the acquisition exceeded the time ceiling" } }
```

Every refused resolution is also recorded with its `kind`, and a tenant
administrator can list them at `GET /v1/admin/resolution-refusals`
([deployment](evidence-rules.md#every-refused-resolution-is-recorded-and-an-operator-can-list-them)).

Derived from the producers — every `AcquisitionError { kind: … }` construction in
the server — and held in step by the `ACQUISITION-KIND-DOC` gate, the same way
the table above is held.

| `kind` | surface | what it means |
| --- | --- | --- |
| `acquisition_failed` | R1 git | the transfer failed |
| `ambiguous_ref_selector` | R1 git | the short ref selector names both a branch and a tag, at different commits — write the full ref name |
| `ambiguous_numeric_host` | R0 fetch · R1 git | the host is a numeric form that could resolve more than one way |
| `browser_spawn_failed` | browser | the browser worker failed to spawn |
| `browser_worker_missing` | browser | the browser worker binary is absent |
| `budget_exceeded` | R1 git | an object, byte or file budget was exceeded — the message names which |
| `byte_ceiling_exceeded` | R0 fetch | the body exceeded the byte ceiling |
| `client_build_failed` | R0 fetch | the HTTP client failed to build |
| `connect_failed` | R0 fetch | the connection (dial or TLS) failed |
| `credential_unavailable` | resolver | the named credential binding could not be resolved |
| `decompression_ratio_exceeded` | R0 fetch | the decoded body exceeded its declared length by more than the ratio limit |
| `depth_ceiling_exceeded` | R1 git | the resolved tree is deeper than the path-depth ceiling |
| `destination_refused` | R0 fetch · R1 git | the destination address was refused by the policy — the message names the class |
| `dns_lookup_failed` | R0 fetch · R1 git | the destination name did not resolve |
| `empty_body` | R0 fetch | the 2xx response body was empty |
| `evidence_unstored` | resolver | the acquisition succeeded and its evidence could not be stored |
| `extraction_failed` | extraction | the extraction request failed |
| `extraction_source_mismatch` | extraction | the extracted source is not the one that was requested |
| `extraction_timed_out` | extraction | the extraction exceeded its time budget |
| `hop_limit_exceeded` | R0 fetch | the redirect chain exceeded the hop cap |
| `http_status` | R1 git | the remote answered with a failing HTTP status |
| `media_type_refused` | R0 fetch | the media type is outside the accept set for this resolver |
| `missing_redirect_location` | R0 fetch | a redirect status carried no `Location` header |
| `no_addresses` | R0 fetch | the destination name resolved to no addresses |
| `no_executable_resolver` | resolver | every ranked resolver is one this server has no executor for, such as a tenant-registered row (`SIGNOFF-REPAIR.7.1.3`); the message lists them, and the answer's `unexecutable` names them too |
| `no_head_ref` | R1 git | the remote advertised no `HEAD` |
| `no_host` | R0 fetch · R1 git | the URL has no host |
| `port_not_allowed` | R0 fetch · R1 git | the port is not allowed by the policy |
| `read_failed` | R0 fetch | the body stream failed mid-read |
| `ref_selector_invalid` | R1 git | the requested ref selector does not parse |
| `refused` | R1 git | a named acquisition refusal — a submodule or an LFS pointer; the message names it |
| `render_failed` | browser | the browser request failed |
| `render_source_mismatch` | browser | the render worker declared a digest that is not the digest of the document it sent — no snapshot, derivation or receipt is written |
| `render_timed_out` | browser | the render exceeded its time budget |
| `resolved_commit_missing` | R1 git | the resolved commit is not present after the fetch |
| `scheme_not_allowed` | R0 fetch · R1 git | the URL scheme is not allowed by the policy |
| `timed_out` | R0 fetch · R1 git | the acquisition exceeded its time ceiling |
| `unexpected_status` | R0 fetch | the response status is not a success |
| `url_control_characters` | R0 fetch | the URL carries control characters or backslashes |
| `url_too_long` | R0 fetch | the URL exceeds the byte cap |
| `url_unparseable` | R0 fetch | the URL does not parse |
| `userinfo_forbidden` | R0 fetch · R1 git | the URL carries userinfo |
| `worker_missing` | extraction | the extraction worker binary is absent |
| `worker_spawn_failed` | extraction | the extraction worker failed to spawn |

⚠️ **The set is open at two points, deliberately.** A browser or extraction
worker that refuses with its own reason has that reason forwarded verbatim —
`BrowseError::WorkerRefused { kind, .. }` and the extraction equivalent pass the
worker's string straight through. A client must therefore treat an unrecognised
`kind` the way it treats an unrecognised `code`: preserve it, do not drop it.

## A code this build used to emit

`locator_digest_conflict` (409) was emitted by `POST /v1/resources` until
`SIGNOFF-REPAIR.11.14.3.2` and is **retired**. It refused a second
`expected_digest` for a locator — but a reference's identity is the
`(original_locator, expected_digest)` pair, so the refusal denied a legitimate
second version of a changing page (§12.6), and its 409 told the caller that
another principal had registered that locator at a digest they were never shown,
which is the cross-tenant existence §9.8 forbids. A client that branched on this
code should treat the submission as accepted: the same pair replays, a different
digest is a second reference. See
[the citation registration](evidence-rules.md#how-a-deliberation-registers-the-evidence-it-cites).

## Codes in the registry this build never emits

Ten §9.8 codes are registered and not emitted anywhere:
`rate_limited`, `budget_unavailable`, `resource_unresolvable`, `resource_denied`,
`evidence_quarantined`, `provider_outcome_unknown`, `retry_requires_authorization`,
`no_quorum`, `approval_expired`, `deployment_partial`. (`publication_conflict`
left this list when the bundle read began emitting it. `no_quorum` is a thread
*close outcome*, which [Deciding a thread](decision-rules.md) derives, but it is
never an error code.)

That is deliberate and is **not** drift. They belong to features this build has
not reached, and a stable registry that is carved down to whatever the current
build uses stops being stable. A client may name them today; it will simply not
receive them yet.

## What a client should do

- **Branch on `code`, never on `message`.** Messages are written for people and
  are not a contract.
- **Preserve a code you do not recognize.** The registry is versioned and will
  grow; `ReasonCode::Unknown` keeps the string so a log or a report stays
  truthful.
- **Treat `commit_outcome_unconfirmed` as "unknown", not "failed".**
- **Do not infer existence from `404`.** `scope_hidden` and `not_found` are
  deliberately hard to tell apart from outside: §9.8 requires that cross-tenant
  existence is not leaked.
