# Phase 8's subtraction record, in §19.8's fields (`PHASE-8.6.8.3`)

- **Type:** decision
- **Status:** accepted, signatures pending (see the last section)
- **Owner:** `PHASE-8.6.8.3`
- **Work unit:** `REASONBRAID-DOC-0252`
- **Date:** 2026-10-02

## Context

`ROADMAP.md` §19.8 requires every phase and release gate to carry a signed
`SubtractionRecord`, so that review asks what can be removed or postponed and not
only what more could be built. Earlier phases wrote theirs as prose tables
(`docs/decisions/2026-09-08_phase7-subtraction-record.md`,
`2026-09-30_phase3-subtraction-record.md`); this one carries §19.8's fields by
name, in its order. An empty list is permitted only with a recorded explanation,
and none here is empty except the effort estimates, which are explained.

The record rests on a read-only census of all six lanes, their records, the book
and the parking lot (`target/s6_8_3/phase8_subtraction_census.md`, quotes with
file and line). The census found 22 places where those sources contradicted the
code or each other; `SIGNOFF-REPAIR.11.82` repaired or decided every one, and two
more, before this record was written, so the owners and triggers below are the
corrected ones. Items cite leaves and records, not line numbers: line citations
into living files drift (ten did, `.11.82.4`).

## gate_id and evidence_revision

- **gate_id:** G8 (`ROADMAP.md` §19.6, *Compatibility*), Phase 8's exit (§20.10).
- **evidence_revision:** `7b21f9616da3210995b9cdd5651822510fdb5ff0`, the revision the guard of record ran
  on (`PHASE-8.6.8.2`, `docs/evidence/2026-10-02_phase8-evidence-manifest.md`).

## features_removed[]

| # | Removed | Leaf |
| --- | --- | --- |
| F1 | `key_secret` from enrolment at channel 6: refused in 6, not stored | `PHASE-8.6.4.5.1` |
| F2 | `rb-node --node-secret`'s effect: optional, ignored, with a warning | `PHASE-8.6.4.5.2` |
| F3 | Four work-report fields nothing read, no longer sent by the Rust node (`work_kind`, `reservation_id`, `cost`, `confidence`) | `PHASE-8.6.5.2` |
| F4 | Speculative `Extensions` API (`entries()`, `From<BTreeMap>`) | `PHASE-8.6.4.2` |
| F5 | The certification's fixed sentence *"the six §19.4 invariants passed"* | `PHASE-8.6.7.3` |
| F6 | The adapter checklist's *"cancellation ceiling"*, which collided with the glossary's budget term | `PHASE-8.6.7.3` |
| F7 | The export identity's check-then-create existence check (every reload takes the guard) | `PHASE-8.5.4.3.2` |
| F8 | Test-side `DEV_SECRET` constants and their stale comments (test code) | `PHASE-8.6.4.5.2` |

## features_deferred[] with revisit trigger

Owned in this tree:

| # | Deferred | Owner | Revisit trigger |
| --- | --- | --- | --- |
| D1 | Store-and-forward between sites | `PHASE-8.5.3.3` | a second ReasonBraid site (non-loopback exposure, G6/G7, and the director's decision to federate across deployments) |
| D2 | Region-scoped visibility; tenant-chosen regions | `PHASE-8.5.5` | a visibility rule that must depend on region; a tenant that must choose its own regions |
| D3 | Signed agreement bundles across deployments | `PHASE-8.1.5` | federation between independent deployments, post-v1 (§6.6) |
| D4 | MCP beyond the minimal profile: advanced contribution fields and response kinds; `ask_network` and resources; the listen dialler, then its operator surface; the Streamable-HTTP transports | `PHASE-8.3.6` | per item: a client needing a missing field or kind; a client opening a thread through MCP or reading by resource; an operator who must have the server dial an upstream MCP server; one `base64` version in the workspace, then a client that cannot spawn a process |
| D5 | An out-of-process conformance kit | `PHASE-8.6.7.5` | a resolver worker protocol, or any adapter contract carried over a wire, published as an SDK surface |
| D6 | Seven §19.4 items nothing checks: rate limits, tool-call validation, policy projection into an adapter, typed provider errors, `streaming: false`, `provider_idempotency`, secrets in an adapter's output | `PHASE-8.6.7.6` | per item, on the adapter-boundary page |
| D7 | OpenAPI and AsyncAPI descriptions (§19.1); the JSON Schemas and the protocol page stand in for the two protocols | `PHASE-8.6.9` | an outside client that must call a route beyond the two protocols, or a profile that publishes the HTTP API |
| D8 | Version 5's shapes (`key_secret`, `--node-secret`) and the four tolerated report fields | ADR-036's window rule | channel version 7, when version 5 leaves the window |

Owned outside this tree, the subject Phase 8's:

| # | Deferred | Owner | Revisit trigger |
| --- | --- | --- | --- |
| D9 | The A2A transport, wired through local grants, and an independent peer | `SIGNOFF-REPAIR.6.3.2` | the first product surface that accepts an A2A message, or any claim that A2A interoperates |
| D10 | The adapter load path (download, the ladder at load, a verdict rung) and certification's release signing | `SIGNOFF-REPAIR.10.2` | the first signed release (G9); no adapter can be downloaded before a distribution channel exists (ADR-027's public beta) |
| D11 | A remote, authenticated MCP connector | `PARTICIPATION.5` | the director's engine-first order lifted, and the Internet-exposure gate for a public one |
| D12 | Deleting a tenant, and removing one from the site it left | `SIGNOFF-REPAIR.11.72.2` | a profile that admits a tenant not the site owner's own, or the first deletion request |
| D13 | Exporting a tenant that holds `confidential` threads | `SIGNOFF-REPAIR.11.72.4` | a profile that needs such a tenant to leave a site |
| D14 | Identifiers unlinkable toward other tenants | `SIGNOFF-REPAIR.11.46.1` | a claim of unlinkability, or opening the network to tenants that do not trust each other |
| D15 | The adapter's billing route and observable telemetry | `SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.4.1` | the adapter contract's next `SDK_VERSION` bump |
| D16 | Real-provider cells of the compatibility matrix, and the usage mapping against a real receipt | `SIGNOFF-REPAIR.10.1.5` | the first `RB_LIVE_CODEX` or `RB_LIVE_CLAUDE` run, or either adapter settling a budget in a claimed profile |
| D17 | The gated packs' matrix cells (R3, R5, RX) | `SIGNOFF-REPAIR.7.3.1` and its siblings | `RB_ENABLE_R5R3RX` turned on in a claimed profile, or a gated pack made default |
| D18 | A non-superuser application role, so row-level security binds | `SIGNOFF-REPAIR.11.67` | Internet exposure (G6/G7), or a deployment profile meant to rely on the database's row-level security |
| D19 | The product's release and support window (ADR 028) | `PHASE-9.4` | Phase 9 |

## product_claims_narrowed[]

| # | Narrowed to | Leaf |
| --- | --- | --- |
| N1 | *"Phase 8 has reached regional routing"* withdrawn: regions are declared and checked at dispatch | `PHASE-8.5.2.1` |
| N2 | Store-and-forward is region-routed node delivery inside one site | `PHASE-8.5.3.1` |
| N3 | Visibility does not depend on region | `PHASE-8.5.2` |
| N4 | An exit copies a tenant and removes nothing | `PHASE-8.5.4` |
| N5 | A tenant holding a `confidential` thread cannot be exported | `SIGNOFF-REPAIR.11.74.1` |
| N6 | A tenant whose nullable `jsonb` holds a JSON `null` cannot be exported (latent: no writer stores it today) | `PHASE-8.5.4.4.6` |
| N7 | Import only between sites at the same migration level | `PHASE-8.5.4.4.4.1` |
| N8 | An agreement arrives only with its counterpart tenant present, and takes effect once both are accepted | `PHASE-8.5.4.4.3` |
| N9 | A2A is serialization-only; broad Internet agent interoperability stays gated | `PHASE-8.2.4` |
| N10 | MCP's served version is `2025-11-25` | `SIGNOFF-REPAIR.11.79` |
| N11 | MCP is stdio only; cloud chat apps cannot reach it | `SIGNOFF-REPAIR.6.8` |
| N12 | The MCP listen transport is not called SDK-backed or conformance-tested | `SIGNOFF-REPAIR.6.6` |
| N13 | MCP exposes six of ADR-024's seven tools and no resources | `SIGNOFF-REPAIR.6.5` |
| N14 | A client authenticates only through the development profile's principal | `PHASE-8.3.3`, the protocol page |
| N15 | The independent implementation is one outside node, by the same author, calling no provider | `PHASE-8.6.5.1`, `.6.5.6` |
| N16 | The server cannot see whether a node honours the cached decision; the result is re-authorized on arrival | `PHASE-8.6.5.4` |
| N17 | Adapter conformance covers in-process Rust adapters | `PHASE-8.6.7` |
| N18 | The conformance record states what ran; seven of §19.4's ten items are unchecked | `PHASE-8.6.7.3`, `.6.7.4` |
| N19 | The harness's time bound reaches only futures that yield | `PHASE-8.6.7.2` |
| N20 | The allowlist ladder has no production caller and does not read the verdict | `PHASE-8.6.7.3` |
| N21 | The compatibility matrix excludes A2A and MCP | `PHASE-8.4.2` |
| N22 | Binary rollback works across expansions, back to a release built with the window | `PHASE-8.6.6.1`, `.6.6.2` |
| N23 | The rollback release check has not run remotely | `PHASE-8.6.6.5` |
| N24 | The extension slot exists; no `rb.` key is registered or preserved | `PHASE-8.6.3.5`, `.6.4.3` |
| N25 | Version 6's work report narrowed without a new version, a recorded exception to ADR-036 | `PHASE-8.6.5.2` |
| N26 | The committed-event schema is published and served by no route | `PHASE-8.6.3.3` |
| N27 | Imported card claims are `self_asserted` | `SIGNOFF-REPAIR.11.45` |
| N28 | *"Network pseudonym"* is the network view: the role's own id is shown | `SIGNOFF-REPAIR.11.46` |
| N29 | Published schema descriptions corrected (heartbeat *key-proof*, `Classification`, `ParticipantRules`) | `PHASE-8.6.3.1`, `.6.3.2` |
| N30 | A false *Honest boundaries* sentence and false `--node-secret` help corrected | `PHASE-8.6.4.5.2` |
| N31 | The node-channel examples and the MCP baseline record corrected | `SIGNOFF-REPAIR.11.78`, `.11.79` |
| N32 | Resolution is not third-party-implementable in process; the worker protocol is unpublished | `SIGNOFF-REPAIR.11.24.1.5` |
| N33 | G8's *external implementations* are the node channel and the command protocol | `PHASE-8.6.7` |

## abstractions_or_generalizations_rejected[]

| # | Rejected | Where decided |
| --- | --- | --- |
| R1 | Federation as a transitive default | ADR-026 |
| R2 | A remote domain, card or self-asserted capability conferring local authority | ADR-026, `PHASE-8.1.3` |
| R3 | Merging a remote audit chain into the local one | ADR-026 |
| R4 | A2A as the governance protocol; silent semantic merge | ADR-025 |
| R5 | MCP as a new authority path | ADR-024 |
| R6 | An in-process third-party acquisition trait | `SIGNOFF-REPAIR.11.24.1.5` |
| R7 | An out-of-process kit before a worker protocol is published | DOC-0246 |
| R8 | Matrix cells inferred from a sibling cell or from SemVer | the SDK matrix schema record |
| R9 | Strict everything, bumping the version for every addition | ADR-036's decision record |
| R10 | Tolerant readers as §9.5 words them | the same |
| R11 | Two versions back | the same |
| R12 | Exact match until Phase 9 | the same |
| R13 | A capability-negotiation step | ADR-036 (a recorded departure) |
| R14 | Separate Rust types per protocol version | the version-window census |
| R15 | Regenerating previous-version schemas instead of freezing them | the same |
| R16 | The extension slot inside the certificate proof's signed bytes | `PHASE-8.6.4.4` |
| R17 | An extension key carrying authority | ADR-036 §3 |
| R18 | Storing third-party extension keys | ADR-036 §3 |
| R19 | A site-to-site transport now | the store-and-forward record |
| R20 | Regions as records only | the same |
| R21 | A node declaring its own region | the same |
| R22 | A region refusal recorded as a storm record | `PHASE-8.5.3.2.1` |
| R23 | A whole-database dump as the tenant exit | the tenant-export record |
| R24 | Signing exports with the workload CA key | the same |
| R25 | Merging an import into an existing tenant | the same |
| R26 | Export and import as grantable capabilities | `PHASE-8.5.4.3.2` |
| R27 | Widening the bundle format for an ambiguous JSON `null` | `PHASE-8.5.4.4.6` |
| R28 | Importing an older bundle | `PHASE-8.5.4.4.4.1` |
| R29 | Publishing a field the server ignores | `PHASE-8.6.5.2` |
| R30 | A channel version bump only to publish the work payloads | the independent-node census |
| R31 | The Python node copying the Rust node's payloads | the same |
| R32 | Serving `CommittedEvent` as the events contract | `PHASE-8.6.3.3` |
| R33 | A `base64` skip entry in `deny.toml` | the MCP HTTP transports record |
| R34 | An MCP listen operator surface before a production dialler | the listen-gateway record |
| R35 | Fully decentralized federation in the first Internet-capable release | this tree's non-goals |
| R36 | A frontier leaf waiting on a third party | the MCP HTTP transports record |

## dependencies_or_services_avoided[]

| # | Avoided | Leaf or record |
| --- | --- | --- |
| S1 | The `a2a-server-lf` and `a2a-client-lf` transport crates | `PHASE-8.2.3`, `.2.4` |
| S2 | `a2a-lf`'s default `rustls-tls` (a second crypto provider) | `PHASE-8.2.2` |
| S3 | `a2a-cli` or an SDK test peer; a wire-level demonstration instead | `PHASE-8.2.4` |
| S4 | The stale official `mcp-server`/`mcp-client` 0.1.0 crates | `PHASE-8.3.2` |
| S5 | `rmcp`'s default features | `PHASE-8.3.2` |
| S6 | The rmcp Streamable-HTTP server (`async-trait`, `base64 0.23`, `sse-stream`) | the stdio-first record |
| S7 | The rmcp Streamable-HTTP client; the listen client stays hand-written | the MCP HTTP transports record |
| S8 | `reqwest-tls-no-provider`, conditional on a transport that never entered | `PHASE-8.3.2` |
| S9 | Phantom dependencies: each pin lands with its use | `PHASE-8.2.2` |
| S10 | A new package for the published schemas (`schemars` was already locked) | `PHASE-8.6.3.1` |
| S11 | Python's `cryptography` module; the standard library and `openssl` instead | `PHASE-8.6.5.1` |
| S12 | A site-to-site service | `PHASE-8.5.3.1` |
| S13 | An inbound MCP listener or socket | the stdio-first record |
| S14 | Acting as an MCP client | the MCP chapter |

## manual_fallbacks_accepted[] with limits

| # | Manual fallback | Limit |
| --- | --- | --- |
| M1 | Rolling back across a contraction, or to a pre-window binary, is a restore of the pre-upgrade dump, or a roll forward (`PHASE-8.6.6.1`–`.6.6.3`) | writes since the dump are lost |
| M2 | A tenant leaves by two operators following the exit runbook by hand (`PHASE-8.5.4.5.2`) | the exporter's key travels out of band; the tenant redoes what cannot travel |
| M3 | Adapter qualification's human gate: the manual checklist, and five six-box entries from submitted evidence (`PHASE-8.4.3`) | the conformance box mirrors the verdict and cannot be self-attested |
| M4 | A migration statement the expand gate cannot judge carries a reviewed `-- expand-safe: <why>` (`PHASE-8.6.6.2`) | the gate checks the schema, not the data's meaning |
| M5 | During the window, `--node-secret` is accepted with a warning and version-5 enrolment stores a `key_secret` nothing reads (`PHASE-8.6.4.5`) | until channel version 7 |
| M6 | The four unread report fields are accepted and ignored (`PHASE-8.6.5.2`) | until channel version 7 |
| M7 | The MCP listen transport is hand-written (`SIGNOFF-REPAIR.6.6`) | no SDK-backed or conformance claim |
| M8 | The rollback release check is a CI job, runnable locally; releases have no tags (`PHASE-8.6.6.5`) | unrun remotely until the next push |
| M9 | MCP identity is a caller-supplied `principal` on each tool call (`PHASE-8.3.3`) | no other client authentication |
| M10 | A site operator places hosts in regions; an unplaced host is in the home region (`PHASE-8.5.3.2.2`) | a tenant does not choose regions (D2) |
| M11 | The importing site must already hold the counterpart tenants a carried row names (`PHASE-8.5.4.4.3`) | refused at the dependencies rung otherwise |

## operations_and_persistent_entities_eliminated[]

| # | Eliminated | Leaf |
| --- | --- | --- |
| E1 | `node_keys` rows for version-6 nodes: none stored, and a version-6 replacement removes the old one | `PHASE-8.6.4.5.1` |
| E2 | Persisted extension keys: none stored | `PHASE-8.6.4.3`, `.6.4.4` |
| E3 | Site-bound state kept out of a tenant's portable record (the ledger's `exclude` verdicts) | `PHASE-8.5.4.1` |
| E4 | Sequence-assigned keys kept out of the bundle (`quota_events.event_id`) | `PHASE-8.5.4.4.2` |
| E5 | `deployment_receipts` moved from carry to exclude | `PHASE-8.5.4.1.1` |
| E6 | A new persistent record kind for a region refusal | `PHASE-8.5.3.2.1` |
| E7 | One certification report per scenario, replaced by one record per adapter | `PHASE-8.6.7.3` |

Also elsewhere above: F3 (four wire fields no longer sent), F7 (an existence check
removed), S13 (no MCP socket), R14 (no duplicate per-version types).

## estimated effort and risk removed

No effort is estimated. No record or leaf gives an engineer-week figure for work
removed or deferred; the only estimate is the phase's own (*"16–30
engineer-weeks"*, the tree's metadata), and no actual effort is recorded to
compare it with. Converting the risk statements below into effort would invent
precision nobody measured. The risk the records do state, as written:

| # | Risk removed | Source |
| --- | --- | --- |
| Q1 | *"twice the compatibility code for slack nobody has asked for"* (two versions back) | ADR-036's decision record |
| Q2 | *"every addition costs a bump and dual handling"* (strict everything) | the same |
| Q3 | *"a misspelled or forged field would be silently ignored"* (tolerant readers) | the same |
| Q4 | the HTTP server *"breaks `make deny`"*; stdio adds *"zero new dependencies"* | the stdio-first record |
| Q5 | a site-to-site transport is *"a new server-to-server protocol, with its own trust model, that no claimed profile can exercise"* | the store-and-forward record |
| Q6 | an out-of-process kit now *"would pin a worker protocol nobody has decided"* | DOC-0246 |
| Q7 | an in-process resolver trait *"is worse than an absent surface"* | the resolution record |
| Q8 | signing exports with the workload CA: *"compromising either use would compromise both"* | the tenant-export record |
| Q9 | merging on import: *"Two histories under one id cannot be ordered"* | the same |
| Q10 | a `base64` skip entry: *"a deliberate weakening of a supply-chain doctrine"* | the stdio-first record |
| Q11 | a node naming its region *"could route itself around a pair"* | the store-and-forward record |

## proposals retained in parking_lot[]

| # | Proposal | Where | Status |
| --- | --- | --- | --- |
| P1 | MCP-mediated introspection and control | `docs/parking-lot.md`, *Consumed* | consumed by `PHASE-8.3`; its follow-on is D4 |
| P2 | Semantic introspection and autonomous diagnostic workflows | `SIGNOFF-REPAIR.6.4` | a proposal, reopened when the roadmap plans introspection |
| P3 | A remote, authenticated MCP connector | `PARTICIPATION.5` | D11 |
| P4 | Streamable-HTTP as the MCP server's second profile | the stdio-first record | D4 |
| P5 | The product release and support window | `PHASE-9.4` | D19 |

No Phase 8 work unit added a row to the parking lot.

## owner, reviewers, rationale, signatures

- **Owner:** `PHASE-8.6.8.3`, on the director's behalf.
- **Reviewers:** the doctrine gate at commit; the guard of record
  (`PHASE-8.6.8.2`); the director, whose review the book serves.
- **Rationale:** Phase 8 built what a second implementation, a second release
  and a second tenant need inside one deployment, and stopped at every point
  that needs a second deployment, a third party's convergence, or a profile
  nobody has claimed. Each stop is owned and has the event that reopens it; no
  deferred item appears in a capability claim (the qualification review states
  each as a limit).
- **Signatures:** pending. Only the director can sign this as its owner, and the
  project signs release artifacts (`rb-release-manifest`) but no gate record:
  §19.7's machine-produced, signed gate manifest and §19.8's signed record are
  partly built, the evidence manifests hand-written from the checkpoint's
  receipts. `PHASE-9.6.1` owns the signing.
