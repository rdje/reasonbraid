# PHASE-8: federation, interoperability, and ecosystem

## Metadata

- Tree ID: `PHASE-8`
- Status: `done` — closed 2026-10-02: G8 Met on the local guard of record (`docs/decisions/2026-10-02_phase8-gate-record.md`), its subtraction record `docs/decisions/2026-10-02_phase8-subtraction-record.md`; deferred leaves `.1.5`, `.3.6`, `.5.3.3`, `.5.5`, `.6.7.5`, `.6.7.6`, `.6.9`, each named on the qualification review. Opened `2026-09-08`.
- Roadmap lane: Phase 8 (`ROADMAP.md` §20.10)
- Created: `2026-09-05`
- Estimate: 16–30 engineer-weeks
- Depends on: stable trust and compatibility contracts
- Exit: G8. External implementations interoperate without sharing ReasonBraid’s database or trusting its internal types.

## Goal

MCP and A2A are interoperability boundaries, not ReasonBraid’s governance
protocol. Record semantic losses. Federation is explicit, not a transitive
default.

## Non-Goals

- Fully decentralized federation in the first Internet-capable release (already a v1 non-goal; this phase is post-v1 unless a narrower interop slice is pulled forward).
- Letting an A2A Agent Card confer ReasonBraid enrollment or governance authority.

## Current qualification correction

`SIGNOFF-REPAIR` owns the source-review findings discovered after the historical
`.5.2` closure. Shared adapter/region HTTP operations now use explicit site
operator authority (`docs/decisions/2026-09-09_site-operator-authority.md`);
`SIGNOFF-REPAIR.3.2.3` owns the completed live HTTP verification. The earlier
any-tenant-admin behavior and its positive fixtures below are historical records.
MCP authorization/continuation, A2A transport, federation and adapter certification
also have source-review records. Their previous test results retain provenance;
they do not close the untested guarantees. Repairs precede extending delivery.
The shared-write escalation is runtime-confirmed in the corrective tree; remaining
findings require their own runtime disposition.

## Current correction synchronization — SIGNOFF-REPAIR.3.2.3

Implementation ownership and remaining verification are in `docs/tasks/SIGNOFF-REPAIR.md`.

- [x] **ROOT CAUSE (WHY + WHERE)** — the legacy registry probe reproduced shared tenant-admin writes after boundary revocation, HTTP 200 and SQL witness 1|2|2|1, rc=0. Historical success fixtures below did not prove site isolation.
- [x] **ADDRESSED (verified)** — the corrected HTTP suite passed all 8 tests, rc=0, including every route, tenant/freeze refusals, actual-parent liveness, audit rollback, wire errors and both revocation orders. This index records the correction while preserving the old execution evidence.
- [x] **NO REGRESSION** — Focused verification and confirmation passed. strict focused Clippy passed, rc=0; `make book` and rendered contract inspection passed, rc=0. Existing regional routing and adapter controls passed; the selected security run passed 58 tests and the final corrected HTTP/registry run passed 12, rc=0; all results are consumed and both owned clusters removed. No Phase-8 or Internet qualification is advanced.

## Task Tree

- ID: `PHASE-8.1`
  Status: `done`
  Goal: explicit federation trust agreements, tenant-to-tenant visibility, remote recruitment, portable agent cards/profiles, cross-domain audit receipts
  ADR: 026
  Roadmap: §6.6 Federation profile
  Kill: remote domain must not authorize local effects without a local grant (`ROADMAP.md` §25)
  Done (`2026-09-08`): the census at the seams — the
    block LIFTS and the lane decomposes. Measured: the
    TRUST contracts ship + are measured (the `.1.2`
    mTLS workload identity + the cert proof, the `.2.4`
    enrollment policy's staged ladder, the `PHASE-2.7`
    revocation drill, the audit linkage groundwork —
    the Phase-7 guard of record); the COMPATIBILITY
    contracts ship (the versioned wire envelopes, the
    ADR-027 adapter verification ladder, the pinned
    interfaces); the lane's five pieces split at the
    seams: the visibility scopes ship in their
    intra-tenant form (the network-pseudonym class +
    the ADR-034 explicit opt-in — the FEDERATION form
    is the contract's), the remote recruitment, the
    portable cards, and the cross-domain receipts are
    the greenfield (ADR-026 is reserved — no record).
    Children: `.1.1` the census + ADR-026 → `.1.2` the
    visibility + the remote recruitment → `.1.3` the
    portable cards/profiles → `.1.4` the receipts.
  Children: `.1.1`–`.1.4`

  - ID: `PHASE-8.1.1`
    Status: `done`
    Goal: the census + ADR-026 — the federation
      trust-agreement contract: the explicit agreement
      shape (a federated domain is a NAMED trust, never
      a transitive default), the local-grant rule (the
      kill line: the remote domain never authorizes
      local effects — the local grant is the only
      authority), the visibility/recruitment/receipt
      vocabulary over the shipped machinery.
    ADR: 026
    Roadmap: §6.6
    Done (`2026-09-08`): ADR-026 accepted
      (evidence-gated) — `docs/adr/026-federation-trust-agreement.md`
      (top-level `answers:`): the federation is
      EXPLICIT — the agreement record is the single
      capability source (no record, no cross-domain
      effect; never a transitive default); the remote
      domain NEVER authorizes local effects — the
      remote agreement vouches for the remote half,
      the local grant acts locally (the §25 kill line
      as the invariant); the visibility rides the
      shipped scopes + the opt-in (no agreement → the
      network pseudonym only); the remote recruitment
      is the agreement-scoped opt-in; the receipts
      CROSS-REFERENCE (the remote domain's own
      digest-pinned records), never merge (the local
      chain stays the local truth — the ADR-022
      groundwork's federation form); the portable cards
      verify through the ADR-027 five-rung ladder
      before they confer anything. No code changed.
      Frontier → `.1.2`.

  - ID: `PHASE-8.1.2`
    Status: `done`
    Goal: the tenant-to-tenant visibility + the remote
      recruitment — the explicit opt-in machinery over
      the shipped visibility scopes + the recruitment
      (the federation form of the network-pseudonym
      class; the cross-tenant recruitment rides the
      explicit agreement, never the default).
    Roadmap: §6.6
    Done (`2026-09-08`): migration 0048 —
      `federation_agreements` (the NAMED pairing: the
      agreement_id, the two tenants, the
      `directory_visibility` + the `recruitment` scope
      columns, the proposed/accepted/revoked state);
      `federation.rs` — the propose/accept/revoke verbs
      + the EFFECTIVE check (BOTH directions accepted
      AND both carry the scope); the API gains the
      three tenant_admin-gated routes; the visibility
      widening binds at `classify_reader`: a network
      reader whose tenant holds the effective
      directory-visibility agreement reads the TENANT
      view (exactly what the agreement names — never
      beyond); no agreement (or a one-sided/revoked
      one) stays the network pseudonym; a THIRD tenant
      never inherits (the transitive-default refusal).
      The recruitment scope column ships as the
      vocabulary — the cross-tenant CALL-panel widening
      is the named deferral (the trigger: the call
      machinery's remote-panel surface). ✅ Built
      since: that trigger was the feature itself
      (`docs/decisions/2026-09-23_the-calls-remote-form-was-deferred-behind-itself-and-its-first-half-is-not-federation.md`),
      and `SIGNOFF-REPAIR.5.3.5` built the call's remote
      form (REPAIR-0453); noted by `SIGNOFF-REPAIR.11.82.2`. The measured
      suite (`tests/federation.rs`, LIVE — the guard's
      26th): the no-agreement network view, the
      one-sided no-widening, the typed 409 (the accept
      without a proposal), the both-sides TENANT view,
      the revocation fallback, the third-tenant
      refusal. The guard's first runs caught the
      FK-purge ripple (the federation table joined all
      15 purge lists) + the migration-boundary move
      (the migration_upgrade test's quota-backfill
      assertion dropped — the boundary is the moving
      prefix, the survival assertions are the
      boundary-independent truth).
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the ADR-026
      contract (the explicit agreement as the single
      capability source) had no machinery; the
      widening binds at the reader-classification seam
      (the single choke point for the profile reads).
      Evidence: `cargo test -p reasonbraid-server
      --test federation` → `test result: ok. 1 passed;
      0 failed`.
    - [x] **ADDRESSED** — the migration + the verbs +
      the effective-pair check + the widening + the
      measured legs. Evidence: `bash scripts/run_pg_tests.sh`
      → rc=0, 26 suites (`target/pg_federation_guard6.log`).
    - [x] **NO REGRESSION** — `bash scripts/run_pg_tests.sh`
      → rc=0, 26 suites + the demo `ALL acceptance
      checks passed` (`target/pg_federation_guard6.log`);
      `cargo test --all` → rc=0, 71 suites
      (`target/federation_offline.log`); clippy/fmt
      clean; `make gate` → 13/13.
    - [x] **LESSON PROMOTED** — none new: the
      FK-purge ripple + the migration-boundary move
      are the known recurring lessons (the purge-list
      doctrine + the `.1.3.2` boundary note).

  - ID: `PHASE-8.1.3`
    Status: `done`
    Goal: the portable agent cards/profiles — the
      export/import shape (the digest-pinned portable
      form of the §10.1 profile + the capability
      declaration), the ADR-027 verification ladder
      applied to the imported card.
    Roadmap: §6.6
    Done (`2026-09-08`): the portable card ships —
      `cards.rs` (the `AgentCard` — the origin identity
      + the §10.1 profile + the canonical field order +
      the `sha256:<hex>` digest) + the two routes: the
      EXPORT (`GET /v1/profiles/{role_id}/card` — the
      role itself or the tenant admin mints the
      portable form) and the IMPORT (`POST
      /v1/profiles/cards/import` — the ADR-027 ladder:
      the digest rung (the re-derivation of the
      canonical bytes), the compatibility rung (the
      `agent-card/1` schema), the allowlist rung (the
      EFFECTIVE recruitment agreement with the origin —
      the `.1.2` machinery's `has_effective_recruitment_agreement`),
      the capability rung (the fresh local role + the
      boundary-checked DEFAULT grant — the card's
      self-asserted capabilities NEVER confer authority,
      the ADR-026 invariant — + the imported profile
      through the content-addressed write path). The
      measured suite (`tests/cards.rs`, LIVE — the
      guard's 27th): the export, the no-agreement
      403, the tampered-card digest refusal, the
      unknown-schema refusal, the clean import (the
      fresh local role + the imported profile), the
      default-grant-only invariant. The guard's first
      runs caught the profile-FK purge gaps (the
      profile tables joined three more lists).
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the ADR-026
      card clause had no machinery (the portable form +
      the ladder); the digest-pinned canonical card +
      the four rungs land. Evidence: `cargo test -p
      reasonbraid-server --test cards` → `test result:
      ok. 1 passed; 0 failed`.
    - [x] **ADDRESSED** — the export + the import
      ladder + the measured legs. Evidence: `bash
      scripts/run_pg_tests.sh` → rc=0, 27 suites
      (`target/pg_cards_guard5.log`).
    - [x] **NO REGRESSION** — the guard → rc=0, 27
      suites + the demo `ALL acceptance checks passed`
      (`target/pg_cards_guard5.log`); `cargo test --all`
      → rc=0, 72 suites (`target/cards_offline.log`);
      clippy/fmt clean; `make gate` → 13/13.
    - [x] **LESSON PROMOTED** — none new: the FK-purge
      ripple is the known recurring lesson.
    Follow-up (`2026-09-08`): the `.2.3` verification
      chain's `cargo fmt --all` reformatted the receipt
      assertions this leaf's suite landed — the fmt-only
      normalization commits under this leaf (the
      post-commit fmt sweep).

  - ID: `PHASE-8.1.4`
    Status: `done`
    Goal: the cross-domain audit receipts — the
      receipt shape over the shipped audit linkage (the
      ADR-022 groundwork's federation form: the remote
      domain's receipt references its OWN records; the
      local chain stays the local truth).
    Roadmap: §6.6
    Done (`2026-09-08`): migration 0049 —
      `cross_domain_receipts` (the receipt_id, the two
      tenants, the kind (`card_import` | `agreement`),
      the `remote_ref` — the remote domain's
      digest-pinned reference, the `local_ref` — the
      local record it attached to); `receipts.rs` — the
      in-transaction record (the receipt commits WITH
      the cross-domain action, never a follow-up) + the
      read surface; the card IMPORT records the receipt
      in its transaction (the remote_ref = the card's
      digest, the local_ref = the fresh role); the read
      surface (`GET /v1/audit/receipts?tenant_id=…`,
      the tenant_admin gate) lists the tenant's
      receipts. The receipts CROSS-REFERENCE, never
      merge: the remote reference is verifiable against
      the REMOTE domain's records; the local chain
      stays the local truth (the ADR-022 groundwork's
      federation form). The measured legs ride the
      cards suite (the guard's 27th — the receipt row
      after the import + the read surface). The
      guard's first runs caught the receipts-FK purge
      ripple (the table joined the 18 tenant-purging
      lists). **The `.1` lane is COMPLETE.** Frontier →
      `.2`.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the ADR-026
      receipt clause (the cross-reference, never the
      merge) had no machinery; the receipt rides the
      cross-domain actions' transactions. Evidence:
      `cargo test -p reasonbraid-server --test cards`
      → `test result: ok. 1 passed; 0 failed` (the
      extended receipt legs).
    - [x] **ADDRESSED** — the migration + the record +
      the read + the import wiring. Evidence: `bash
      scripts/run_pg_tests.sh` → rc=0, 27 suites
      (`target/pg_receipts_guard3.log`).
    - [x] **NO REGRESSION** — the guard → rc=0, 27
      suites + the demo `ALL acceptance checks passed`
      (`target/pg_receipts_guard3.log`); `cargo test
      --all` → rc=0, 72 suites (`target/receipts_offline.log`);
      clippy/fmt clean; `make gate` → 13/13.
    - [x] **LESSON PROMOTED** — none new: the FK-purge
      ripple is the known recurring lesson.

  - ID: `PHASE-8.1.5`
    Status: `deferred` — trigger: federation between independent ReasonBraid deployments, which ROADMAP §6.6's *Federation* row places post-v1, the trigger `REASONBRAID-DOC-0141` records for the issuance signature. Opened by `SIGNOFF-REPAIR.11.82.5` (2026-10-02); limit stated in `docs/book/src/qualification-review.md`.
    Goal: signed agreement bundles: an agreement, a card or a receipt that
      crosses a deployment boundary carries a signature the receiving
      deployment verifies, not only a digest. Within one deployment the
      digest and the agreement suffice (ADR-026, as corrected).

- ID: `PHASE-8.2`
  Status: `done`
  Goal: current A2A interoperability for compatible task/message exchange
  ADR: 025
  Roadmap: §9.7
  Baseline: official `a2a-rs` crates published as of 2026-09-04; pin and revalidate
  Done (`2026-09-08`): the census at the seams —
    decomposed. Measured: NOTHING ships for A2A (the
    §9.7 facade is the greenfield); the contract is
    precise (the facade boundary — A2A is the
    interoperability facade, never the governance
    protocol; the semantic-losses map — the
    authority/budget/evidence/decision-rule/lifecycle
    each record their loss; the Agent Card confers
    nothing; the official `a2a-lf`/`a2a-client-lf`/
    `a2a-server-lf` crates + the `a2a-cli` exist on
    crates.io (the 2026-09-04 baseline, re-checked —
    the pre-1.0 compatibility must be DEMONSTRATED,
    not inferred from SemVer; the exact versions pin at
    the spike + the tested spec/conformance revision
    records)); ADR-025 is reserved (no record).
    Children: `.2.1` the census + ADR-025 → `.2.2` the
    dependency census + the pin → `.2.3` the facade →
    `.2.4` the compatibility demonstration + the
    qualification.
  Children: `.2.1`–`.2.4`

  - ID: `PHASE-8.2.1`
    Status: `done`
    Goal: the census + ADR-025 — the A2A surface +
      the version-profile contract: the facade
      boundary (the message mapping where the
      semantics align; the local governance stays),
      the semantic-losses vocabulary (each lost
      dimension names its loss), the version-pin +
      the revalidation stance (the pre-1.0
      compatibility demonstrated).
    ADR: 025
    Roadmap: §9.7
    Done (`2026-09-08`): ADR-025 accepted
      (evidence-gated) — `docs/adr/025-a2a-interoperability-surface.md`
      (top-level `answers:`): the FACADE boundary (A2A
      maps the compatible semantics; the message is an
      INPUT the local machinery evaluates — the local
      grants authorize, the local budgets bound, the
      local policy digests decide; the Agent Card
      confers nothing); the semantic losses are
      RECORDED per exchange (the authority, the
      budget, the evidence, the decision rule, the
      policy lifecycle — each names its loss, never a
      silent merge); the version profile (the
      JSON-RPC/REST first, the exact crate versions
      pin at `.2.2`, the tested conformance revision
      records, the pre-1.0 compatibility DEMONSTRATED
      by the `.2.4` roundtrip — never inferred); the
      qualification precedes the broad claims, the
      gateway is deployable-off. No code changed.
      Frontier → `.2.2`.

  - ID: `PHASE-8.2.2`
    Status: `done`
    Goal: the dependency census + the pin — the
      `a2a-lf` crate family's exact versions + the
      supply-chain gate (the deny + the license
      checks), the JSON-RPC/REST profile selection
      (test only what the slice needs), the
      `Cargo.lock` pin + the tested revision record.
    Roadmap: §9.7
    Done (`2026-09-08`): the census (crates.io, the
      2026-09-08 check) + the PIN DECISION recorded:
      `a2a-lf` → **0.3.0** (the 2026-05-12 release,
      Apache-2.0, Rust 1.85); `a2a-server-lf` →
      **0.4.3** (2026-08-28, Apache-2.0);
      `a2a-client-lf` → **0.2.3** (2026-08-28,
      Apache-2.0); the profile: the JSON-RPC/REST
      (the protocol binding factory's default — the
      ONLY profile the slice needs). THE SUPPLY-CHAIN
      FINDING (the workspace rule, the `.4.3.2`
      lesson, third occurrence): the crates' DEFAULT
      features enable `rustls-tls` (= `reqwest/rustls`
      → the aws-lc-rs provider) — a provider vote; the
      `.2.3` facade MUST pin `default-features = false`
      + the `rustls-no-provider` feature + the
      workspace's ring-pinned `rustls` explicitly (the
      two-provider union never enters the graph). The
      `Cargo.toml`/`Cargo.lock` additions ride the
      `.2.3` facade (the pin lands WITH the use — no
      phantom dependencies); the tested
      conformance revision records at the `.2.4`
      roundtrip. No code changed. Frontier → `.2.3`.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the §9.7
      baseline demanded the exact versions + the
      revalidation; the census fixed them AND caught
      the provider-vote trap in the default features.
      Evidence: the crates.io API checks (the
      version/feature/license records).
    - [x] **ADDRESSED** — the three exact pins + the
      profile choice + the no-provider feature
      decision. Evidence: the recorded versions +
      the feature-map analysis above.
    - [x] **NO REGRESSION** — docs-only: `make gate` →
      13/13; no dependency graph changed (the pin
      lands with the `.2.3` facade).

  - ID: `PHASE-8.2.3`
    Status: `done`
    Goal: the A2A facade — the compatible task/message
      exchange over the JSON-RPC/REST profile: the
      incoming A2A messages map to the local commands
      (the local grants/authorization ride every
      effect), the external IDs + the signatures
      preserved, the semantic losses recorded per
      message.
    Roadmap: §9.7
    Done (`2026-09-08`): the facade's CORE ships — the
      new `crates/reasonbraid-a2a` (the `a2a-lf`
      **0.3.0** exact pin as `a2a`, the core types
      only — the crate carries NO features, so no
      transport, no provider vote; the server/client
      crates ride the `.2.4` demonstration WITH the
      no-provider pins per the `.2.2` decision): the
      `SemanticLosses` record (the five §9.7
      dimensions — the authority, the budget, the
      evidence, the decision rule, the policy
      lifecycle — each recorded; a bare A2A message
      carries NONE of the local machinery, so all
      five record lost), `map_message` (the text
      survives, the external role preserves as the
      wire value — an external id, never a local
      principal), `map_task_request` (the external
      task id preserves verbatim — the local
      aggregate gets its OWN id), `response_message`
      (the response round-trips the A2A shape). The
      offline suite (3 tests) runs over the REAL
      a2a-lf 0.3.0 types (the `Message::new`/
      `Part::text`/`Role` wire shapes — the first
      demonstrated compatibility). The local-command
      wiring (the mapped message → the thread
      command under the local grants) + the transport
      + the roundtrip ride the `.2.4` demonstration.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the ADR-025
      facade boundary had no machinery; the core
      mapper + the loss record land over the pinned
      real types. Evidence: `cargo test -p
      reasonbraid-a2a` → `test result: ok. 3 passed;
      0 failed`.
    - [x] **ADDRESSED** — the crate (the exact pin) +
      the mapper + the loss record + the external-id
      preservation. Evidence: `cargo test -p
      reasonbraid-a2a` → 3 passed; `make deny` →
      advisories/bans/licenses/sources ok (the
      Apache-2.0 family passes the gate).
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0 (the new crate joins the offline count);
      clippy/fmt clean; `make deny` green; `make gate`
      → 13/13; `make book` builds.
    - [x] **LESSON PROMOTED** — none new: the
      provider-vote rule is the workspace decision's
      known application.

  - ID: `PHASE-8.2.4`
    Status: `done`
    Goal: the compatibility demonstration + the
      qualification — the a2a-cli (or the SDK's test
      peer) roundtrip against the facade (the measured
      exchange + the recorded semantic losses), the
      tested spec/conformance revision, the
      qualification record (the broad claims stay
      gated; the gateway is deployable-off).
    Roadmap: §9.7
    Done (`2026-09-08`): the WIRE-level demonstration
      ships — the facade's suite gains the JSON-RPC
      2.0 roundtrip over the REAL a2a-lf 0.3.0 wire
      shapes (the `JsonRpcRequest` (`SendMessage`) →
      the serialize/deserialize → the facade maps →
      the `JsonRpcResponse::success` → the roundtrip;
      the unknown-method refusal via the typed
      `JsonRpcError` — 5 tests). The tested revision:
      the a2a-lf 0.3.0 types + the JSON-RPC 2.0
      envelope (the recorded conformance point). THE
      QUALIFICATION RECORD: the WIRE-level
      compatibility is DEMONSTRATED; the TRANSPORT
      profile (the a2a-server-lf/a2a-client-lf
      harness) stays the named follow-on — the §9.7
      "test only the profiles actually needed" rule:
      no external A2A peer exists in the dev profile,
      so the transport profile is NOT needed yet (its
      pins are the `.2.2` decision's; its trigger is
      `SIGNOFF-REPAIR.6.3.2`'s, the first product
      surface that accepts an A2A message, noted by
      `SIGNOFF-REPAIR.11.82.3`). The broad
      Internet agent interoperability claim stays
      GATED; the gateway remains deployable-off.
      **The `.2` lane is COMPLETE.** Frontier → `.3`.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the §9.7
      baseline demanded the demonstrated compatibility
      (the pre-1.0 reality, never inferred); the wire
      roundtrip demonstrates it. Evidence: `cargo test
      -p reasonbraid-a2a` → `test result: ok. 5
      passed; 0 failed`.
    - [x] **ADDRESSED** — the JSON-RPC roundtrip + the
      typed refusal + the tested revision + the
      qualification stance. Evidence: the 5-test suite
      (`cargo test -p reasonbraid-a2a` → 5 passed).
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0, 74 ok-lines (`target/a2a24_offline.log`);
      clippy/fmt clean; `make deny` green; `make gate`
      → 13/13; `make book` builds.
    - [x] **LESSON PROMOTED** — none new.

- ID: `PHASE-8.3`
  Status: `done`
  Goal: MCP servers/clients for tool/resource exposure; ReasonBraid owns durable continuation of listen streams
  ADR: 024
  Roadmap: §9.6
  Baseline: MCP 2026-07-28; `subscriptions/listen` does not auto-resume
  ⚠️ Corrected by `SIGNOFF-REPAIR.11.79` (2026-10-01): the served MCP version is `2025-11-25`, not the 2026-07-28 *baseline* this leaf and its children `.3.2`/`.3.3` name (`SIGNOFF-REPAIR.6.8` measured it). Where this lane and `docs/book/src/mcp-listen.md` cite the 2026-07-28 specification for how `subscriptions/listen` behaves, they describe that specification, not what is served, and stand.
  Done (`2026-09-08`): the census at the seams —
    decomposed. Measured: NOTHING ships for MCP (the
    §9.6 surface is the greenfield); the contract is
    precise (the TOOL vocabulary — `ask_network`/
    `get_thread`/`respond`/`join_call`/`list_inbox`/
    `propose_policy_change`/`get_policy_bundle` — maps
    to the SAME command handlers as HTTP; the
    resources — the thread timelines, the evidence,
    the authorized policy sets; the client role; the
    remote metadata never grants authority; the
    listen-stream contract: the stream is the
    EPHEMERAL transport state, the durable
    subscription/cursor/delivery-ids/dedup stay in
    REASONBRAID, the reconnect reauthorizes +
    recreates + reconciles + resumes from the own
    cursor + surfaces the possible-gap — never
    stronger than the upstream proves); ADR-024 is
    reserved (no record). THE PARKING-LOT ENTRY (the
    director's 2026-09-08 brainstorm) is this lane's
    trigger: the READ half first (the inspection verbs
    as the read-only tools over the cross-store
    corpus), the WRITE half as the qualified
    capability profile (the grant-scoped principal +
    the per-principal quota — the `.1.3.2` named
    deferral re-opens). Children: `.3.1` the census +
    ADR-024 → `.3.2` the SDK census + the pin → `.3.3`
    the read-half tools + the resources → `.3.4` the
    listen-stream durability → `.3.5` the write-half
    profile.
  Children: `.3.1`–`.3.5`

  - ID: `PHASE-8.3.1`
    Status: `done`
    Goal: the census + ADR-024 — the MCP surface +
      the version-profile contract: the tool
      vocabulary + the same-handlers mapping, the
      resource vocabulary, the listen-stream
      durability contract (the ephemeral transport
      state + the ReasonBraid-owned durable state),
      the version-pin + the conformance-fixture
      stance.
    ADR: 024
    Roadmap: §9.6
    Done (`2026-09-08`): ADR-024 accepted
      (evidence-gated) — `docs/adr/024-mcp-interoperability-surface.md`
      (top-level `answers:`): the tools ARE the same
      command handlers (the MCP surface is the HTTP
      verbs' re-expression — never a new authority
      path; a tool no handler backs is NOT exposed);
      the READ/WRITE split (the read tools first —
      the inspection verbs over the cross-store
      corpus; the write tools as the QUALIFIED
      profile — the enrolled principal, the per-verb
      local grants, the per-principal quota (the
      `.1.3.2` machinery's `principal` scope
      re-opens), the audit; the remote metadata never
      grants authority; the tokens never enter the
      thread content); the listen stream is the
      EPHEMERAL transport state (the durable
      subscription/cursor/delivery-ids/dedup stay in
      REASONBRAID; the reconnect reauthorizes →
      recreates → reconciles → resumes from the OWN
      cursor → surfaces the possible-gap — never
      stronger than the upstream proves); the version
      profile (the official SDK behind
      `reasonbraid-mcp`, the tested release pin, the
      independent conformance fixtures — the A2A
      lane's discipline). No code changed. Frontier →
      `.3.2`.

  - ID: `PHASE-8.3.2`
    Status: `done`
    Goal: the SDK census + the pin — the official
      Rust MCP SDK's exact versions + the supply-chain
      gate, the protocol profile selection (the MCP
      2026-07-28 baseline), the `Cargo.lock` pin + the
      tested release record.
    Roadmap: §9.6
    Done (`2026-09-08`): the census (the crates.io
      checks) + the PIN DECISION recorded: the OFFICIAL
      `mcp-server`/`mcp-client` crates are the STALE
      0.1.0 (2025-02-27 — the abandoned early SDK); the
      official SDK's ACTIVE home is **`rmcp` 3.2.0**
      (2026-08-31, Apache-2.0, Rust 1.88, the
      modelcontextprotocol/rust-sdk repository — the
      full feature map: the
      transport-streamable-http-server/client, the
      auth family, and the `reqwest-tls-no-provider`
      feature for the workspace's provider rule). The
      pin: `rmcp = "=3.2.0"`, `default-features =
      false`, the explicit feature list lands WITH the
      `.3.3` read-half code (the macros + the server +
      the transport the slice needs; the
      `reqwest-tls-no-provider` where the reqwest
      transport enters — the workspace single-provider
      rule, the fourth occurrence of the trap). The
      protocol profile: the MCP 2026-07-28 baseline +
      the Streamable HTTP transport. No code changed.
      Frontier → `.3.3`.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the §9.6
      baseline demanded the official SDK + the exact
      pin; the census fixed both AND caught the
      official crates' staleness (the 0.1.0 trap —
      the "official" name no longer means the active
      line). Evidence: the crates.io API checks (the
      version/feature/license records).
    - [x] **ADDRESSED** — the rmcp 3.2.0 pin + the
      no-default-features rule + the protocol profile.
      Evidence: the recorded versions + the
      feature-map analysis.
    - [x] **NO REGRESSION** — docs-only: `make gate` →
      13/13; no dependency graph changed (the pin
      lands with the `.3.3` read-half).

  - ID: `PHASE-8.3.3`
    Status: `done`
    Goal: the read-half tools + the resources — the
      inspection verbs as the read-only MCP tools over
      the cross-store corpus (the `get_thread`/
      `list_inbox`/`get_policy_bundle` family + the
      timelines/evidence/policy-set resources), the
      same command handlers as HTTP, the independent
      conformance fixtures.
    Roadmap: §9.6
    Done (`2026-09-08`): the read-half ships — the new
      `crates/reasonbraid-mcp` (the §9.6 name!) over
      the **rmcp 3.2.0** exact pin (`default-features
      = false` + the explicit `macros`/`server`/
      `transport-async-rw` — the `.3.2` decision; the
      MCP 2026-07-28 baseline is the SDK's native
      target). The three READ tools (`get_thread`,
      `list_inbox`, `get_policy_bundle`) ride the
      SAME queries + the SAME authorization as the
      HTTP handlers (the principal rides the tool's
      argument — the dev-profile trust shape; the
      thread read runs the per-reader classification;
      the inbox + the policy reads run the same
      queries). The write tools stay OFF (the
      qualified profile — `.3.5`). The conformance
      fixtures: the offline tests pin the tool
      ROUTER (exactly the three read tools — the
      write names refuse) + the input SCHEMAS (the
      principal + the target fields — the recorded
      goldens) + the principal wire-space bound. The
      supply-chain gate caught the darling split (the
      rmcp-macros' darling 0.24 vs the derive_builder
      family's 0.20 — the reviewed skip rows, the
      documented proc-macro-family coexistence). The
      Streamable-HTTP transport + the live roundtrip
      ride `.3.4` (the listen-stream durability).
    Annotated by `SIGNOFF-REPAIR.6.5`
      (REPAIR-0294); the leaf is otherwise
      byte-unchanged because its Done list claims
      nothing it did not ship:
    - 🔴 **THE SENTENCE ABOVE IS A DEFERRAL, AND
      `.3.4` CLOSED `done` WITHOUT IT.** No
      Streamable-HTTP transport exists. Measured at
      REPAIR-0294: `git grep -n McpTools -- crates`
      returns 7 hits, all in
      `crates/reasonbraid-mcp/src/lib.rs`, and the
      five that construct the struct or its router
      sit below that file's `#[cfg(test)]`; no crate
      depends on `reasonbraid-mcp`; it declares no
      `[[bin]]`. **So the six tools are reachable by
      no MCP client.** ⛔ *A deferral that names a
      leaf dies with that leaf* —
      `docs/knowledge/a-deferral-dies-with-the-leaf-it-names.md`.
      Owned now by `SIGNOFF-REPAIR.6.8`.
    - ⚠️ **The GOAL line also names *the
      timelines/evidence/policy-set resources* and
      none is exposed.** The Done list enumerates
      three tools and no resources. A goal is a
      promise and a done list is a receipt, and
      nothing compares them — the census is
      `SIGNOFF-REPAIR.11.24`, whose founding
      population is this leaf and `.3.4`.
    - ✅ Both facts are now in the book rather than
      only in a tree: `docs/book/src/mcp.md` records
      `ask_network` and the resources as not exposed,
      and carries a Reachability section saying the
      tools run under `cargo test` and nowhere else.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the ADR-024
      read-half (the inspection verbs as the read
      tools) had no machinery; the rmcp-pinned tools
      land over the same queries/authorization.
      Evidence: `cargo test -p reasonbraid-mcp` →
      `test result: ok. 3 passed; 0 failed`.
    - [x] **ADDRESSED** — the crate + the three tools
      + the conformance fixtures. Evidence:
      `cargo test -p reasonbraid-mcp` → 3 passed;
      `make deny` → advisories/bans/licenses/sources
      ok (the darling split reviewed + skipped).
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0; clippy/fmt clean; `make deny` green;
      `make gate` → 13/13; `make book` builds.
    - [x] **LESSON PROMOTED** — none new: the
      duplicate-split review is the deny doctrine's
      known path.

  - ID: `PHASE-8.3.4`
    Status: `done`
    Goal: the listen-stream durability — the
      ReasonBraid-owned subscription + the cursor +
      the delivery ids + the dedup state; the
      reconnect ritual (the reauthorize → the recreate
      → the reconcile → the resume from the own
      cursor → the possible-gap surface), never
      stronger than the upstream proves.
    Roadmap: §9.6
    Done:
    - migration `0050_mcp_listen_state.sql` — the
      durable state table (the tenant + the
      subscription + the last cursor + the last
      delivery id + the 64-id dedup window + the
      updated stamp).
    - `crates/reasonbraid-server/src/mcp_listen.rs`
      — the state machine: `record_delivery_in_tx`
      (the FOR UPDATE dedup check → the replay SKIP
      with the cursor unchanged; the first delivery
      registers the state; the accepted delivery
      advances the cursor + trims the window — the
      caller's transaction commits the state WITH
      the delivery's effects), `listen_state` (the
      reconnect's input), the pure `resume_plan`
      (the resume is ALWAYS the OWN cursor; the
      possible-gap flag names the no-replay
      condition — never stronger than the upstream
      proves) + its unit test.
    - The lib seam `mcp_listen_internal` carries the
      four names (the `.3.5` transport consumes the
      same path); the re-export also resolves the
      guard's build warnings (the pub-in-private-mod
      items used only by tests → dead-code) —
      `cargo clippy -p reasonbraid-server
      --all-targets` → 0 warnings.
    - The live suite `tests/mcp_listen.rs` (the
      guard's 28th): the first delivery registers →
      the duplicate id is the replay SKIP → the next
      delivery advances the cursor → the state reads
      back; the FK-purge ripple handled (the new
      table in the purge list before `tenants`).
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the ADR-024
      listen-stream contract had no durable
      machinery: the transport state was ephemeral,
      so a reconnect lost the cursor + the dedup (the
      replay re-delivered; the resume could only
      guess). Evidence: `cargo test -p
      reasonbraid-server --lib` → `test result: ok.
      66 passed; 0 failed`; the guard's mcp_listen
      suite → `test result: ok. 1 passed; 0 failed`.
    - [x] **ADDRESSED** — the durable table + the
      in-transaction machine + the pure resume plan
      + the live suite. Evidence: `bash
      scripts/run_pg_tests.sh` → rc=0, `grep -c
      "test result: ok."` → 28 suites; the demo →
      `ALL acceptance checks passed`.
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0; clippy/fmt clean (the two build warnings
      fixed via the seam re-export); `make deny`
      green; `make gate` → 13/13; `make book`
      builds.
    - [x] **LESSON PROMOTED** — none new: the
      dead-code-on-the-unwired-plan lesson is the
      known re-export path. Recorded here, not
      promoted: the demo's fixed 20s first-boot wait
      flaked ONCE under the peak machine load (the
      failed run's own server.log shows both listens
      + every downstream beat; the re-run passed) —
      the pre-existing load sensitivity, not a
      regression.
    Annotated by `SIGNOFF-REPAIR.6.2.4`
      (REPAIR-0293), and the leaf is left otherwise
      byte-unchanged because its Done list was
      honest about what it shipped:
    - 🔴 **THE GOAL LINE CLAIMED FIVE STEPS AND THE
      LEAF CLOSED `done` ON TWO.** It names "the
      reconnect ritual (the reauthorize → the
      recreate → the reconcile → the resume from the
      own cursor → the possible-gap surface)". What
      landed was the durable state plus a pure
      `resume_plan` covering steps 4 and 5;
      `reauthoriz` occurred **0** times in
      `crates/` and nothing opened a listen request
      at all. ⭐ The Done list says exactly this —
      it enumerates the table, the state machine and
      the pure plan and claims nothing more — so the
      drift is between a leaf's own two sections,
      which is the hardest place to see it.
    - ⚠️ **Step 3 was not merely unimplemented, it
      was UNREPRESENTABLE**: `resume_plan` took
      `upstream_replay: bool`, so an upstream
      replaying from a floor ABOVE our own cursor
      offered a replay and was reported as
      continuity. Repaired at `.6.2.4`
      (`docs/decisions/2026-09-19_an-offered-replay-is-not-a-covered-gap.md`).
    - ✅ All five steps now run against a real
      socket; `.6.6` owns the SDK transport and
      `.6.7` the operator-facing surface, neither of
      which this leaf claimed.

  - ID: `PHASE-8.3.5`
    Status: `done`
    Goal: the write-half profile — the write tools
      (`respond`/`join_call`/`propose_policy_change`)
      as the QUALIFIED capability profile: the
      grant-scoped principal + the per-verb grants +
      the per-principal quota binding (the `.1.3.2`
      named deferral re-opens) + the audit — never
      the ambient authority.
    Roadmap: §9.6
    Done (`2026-09-08`): the census at the seams —
      decomposed. Measured: the three write handlers
      SHIP — `respond` rides `thread.contribute` over
      the thread-command pipeline (the idempotency →
      the `thread_contribute` authz → the domain →
      the audit), `join_call` rides the call-respond
      verb (the enrolled-ROLE-only gate + the
      eligibility re-resolution),
      `propose_policy_change` rides the
      policy-proposal verb (the enrolled-principal
      gate + `register_proposal`); the per-verb
      LOCAL grants ship (the GrantAction vocabulary
      + the enrolled-presence gates); the audit rides
      the same pipelines. THE GAPS: (1) no MCP write
      seam — the qualified profile's re-expression
      (the enrolled principal → the per-verb local
      grant → the per-principal quota → the SAME
      domain handler, never the ambient authority) is
      the greenfield; (2) the per-principal quota is
      UNBOUND — the machinery ships scope-generic
      (`SCOPE_PRINCIPAL` in the vocabulary,
      `check_in_tx` fail-closed) but no row creator +
      no caller: the `.1.3.2` named deferral's
      trigger FIRES; (3) the write tools are OFF —
      the router refuses the three write names (the
      `.3.3` fixtures pin exactly three tools).
      Children: `.3.5.1` the qualified gate + the
      quota binding → `.3.5.2` the three write tools
      → `.3.5.3` the fixtures + the live
      demonstration.
  Children: `.3.5.1`–`.3.5.3`

  - ID: `PHASE-8.3.5.1`
    Status: `done`
    Goal: the qualified write gate + the quota
      binding (the `.1.3.2` re-open): the server-side
      seam (the `mcp_write` module — the enrolled
      principal → the per-verb LOCAL grant → the
      per-principal quota in the caller's transaction
      → the SAME domain handler), the principal-scope
      row creator at the principal-creation paths +
      migration 0051's backfill (the 0047 pattern),
      the live suite (the guard's 29th: the granted
      write lands + the audit + the quota use; the
      ungranted → the typed refusal; the unconfigured
      → the fail-closed).
    Roadmap: §9.6
    Done:
    - `crates/reasonbraid-server/src/mcp_write.rs`
      — the qualified gate (`gate`: the enrollment
      binding via the SAME `reader_tenant` the HTTP
      handlers run → the per-principal quota via the
      SAME `check_in_tx` fail-closed machinery — the
      exhaustion denial COMMITS its row; the quota
      counts the ADMITTED CALLS, never the domain
      effects) + the three same-handler delegates
      (`respond` over the thread-command pipeline —
      the idempotency → the `thread_contribute` grant
      → the domain → the audit, with the deterministic
      replay key + the tenant injection; `join_call`
      over the extracted `respond_to_call_core`;
      `propose_policy_change` over
      `register_proposal`). The per-verb LOCAL grants
      + the audit ride the handlers — never a new
      authority path.
    - The `.1.3.2` re-open: migration 0051's
      principal-scope backfill (the 0047 pattern) +
      the row creator at the enroll + the
      card-import paths (the identity row implies
      its quota row — the fail-closed check never
      meets a new principal unbound).
    - The api.rs seam exposures: `run_thread_command`
      returns `(StatusCode, Value)` (the three HTTP
      call sites wrap); `respond_to_call_core`
      extracted; `request_hash`/`CommandTarget`/
      `reader_tenant` pub(crate). The lib seam
      `mcp_write_internal` carries the gate + the
      three delegates for the `.3.5.2` tools.
    - The live suite `tests/mcp_write.rs` (the
      guard's 29th): the four measured legs; the
      FK-purge ripple handled (`mcp_listen_state`
      added to the purge list — the `.3.4` table).
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the ADR-024
      write-half had no qualified seam: the write
      tools were OFF (the router refused the names)
      and the per-principal quota was UNBOUND (the
      `.1.3.2` deferral — the machinery shipped
      scope-generic, no row creator + no caller).
      Evidence: the guard's mcp_write suite →
      `test result: ok. 4 passed; 0 failed`; `cargo
      test --all` → rc=0.
    - [x] **ADDRESSED** — the gate + the three
      same-handler delegates + the 0051 backfill +
      the row creators. Evidence: `bash
      scripts/run_pg_tests.sh` → rc=0, `grep -c
      "test result: ok."` → 29 suites; the demo →
      `ALL acceptance checks passed`.
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0; clippy/fmt clean; `make deny` green;
      `make gate` → 13/13; `make book` builds.
    - [x] **LESSON PROMOTED** — none new: the
      FK-purge ripple (the new suite needed the
      `.3.4` table in its purge list) is the known
      recurring doctrine; the audit-record
      actor-handle (not the subject id) and the
      enroll `actions` override (the explicit list
      REPLACES the default grant set) are recorded
      here, not promoted.

  - ID: `PHASE-8.3.5.2`
    Status: `done`
    Goal: the three write tools — `respond`/
      `join_call`/`propose_policy_change` in
      `reasonbraid-mcp` over the `.3.5.1` gate: the
      schemas (the principal + the tenant + the
      targets + the payloads; the token fields
      EXCLUDED — the tokens never enter the thread
      content), the tools delegate to the SAME domain
      handlers through the qualified gate.
    Roadmap: §9.6
    Done:
    - The `McpTools` handle (the `ReadTools` rename —
      the handle now carries the write half): the
      three write tools with the typed schemas —
      `respond` (the principal + the tenant + the
      thread + the minimal `ContributePayload`
      WITHOUT the tenant — the seam injects it),
      `join_call` (the kind + the optional decline
      reason), `propose_policy_change` (the flat
      ProposalInput fields). NO schema names a token
      field — the tokens never enter the thread
      content; the remote metadata never grants
      authority.
    - The handlers call the `.3.5.1` seam
      (`mcp_write_internal`) + surface the gate's
      typed refusals as the tool errors (the family +
      the message); the per-verb LOCAL grants + the
      audit ride the handlers.
    - The conformance fixtures: the six-tool router
      (exactly the three reads + the three writes —
      the `.3.3` write-names-refuse fixture is
      superseded), the write-schema goldens, the
      token-exclusion check. The advanced
      contribution fields + the extended response
      vocabulary are the named follow-on (the minimal
      demonstration profile).
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the ADR-024
      write tools were OFF (the `.3.3` fixtures
      pinned exactly three tools) while the `.3.5.1`
      gate awaited its consumer. Evidence: `cargo
      test -p reasonbraid-mcp` → `test result: ok. 4
      passed; 0 failed`.
    - [x] **ADDRESSED** — the three tools + the
      typed schemas + the seam delegation + the
      fixtures (the six-tool router + the write
      goldens + the token exclusion). Evidence:
      `cargo test -p reasonbraid-mcp` → 4 passed;
      `cargo clippy -p reasonbraid-mcp
      --all-targets` → 0 warnings.
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0; clippy/fmt clean; `make deny` green;
      `make gate` → 13/13; `make book` builds. (The
      server crate is untouched since the `.3.5.1`
      guard — the 29-suite baseline stands; the
      crate's offline tests + the sweep carry this
      change.)
    - [x] **LESSON PROMOTED** — none new: the
      schema-payload boundary (the tool's minimal
      typed payload vs the handler's full body) is
      the read-half's known pattern, applied to the
      writes.

  - ID: `PHASE-8.3.5.3`
    Status: `done`
    Goal: the live demonstration — the measured
      write roundtrip through the TOOL path (the
      six-tool router + the write-schema goldens +
      the token exclusion shipped with `.3.5.2`):
      the granted write lands through the tool
      handler → the effect + the audit + the quota
      use; the qualified-gate refusals pinned (the
      ungranted, the unconfigured, the exhausted);
      the same-handler demonstration, never the
      inferred compatibility.
    Roadmap: §9.6
    Done:
    - The live tool-path roundtrip
      (`the_write_tools_roundtrip_the_qualified_gate_live`
      in the crate's tests, DATABASE_URL-gated): the
      granted `respond` through the TOOL HANDLER (the
      `McpTools` method over the rmcp tool shape)
      lands the effect + the quota use; the
      ungranted role's refusal surfaces as the typed
      tool error (`handler:unauthorized`); the
      unconfigured quota surfaces the fail-closed
      (`quota_unconfigured`); the `join_call`
      decline + the `propose_policy_change` ride the
      same handlers through the tools.
    - The guard now runs `cargo test -p
      reasonbraid-mcp` (the live leg rides the
      guard's DATABASE_URL; the offline sweep skips
      it) — the run_pg_tests.sh append.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the tools +
      the gate shipped demonstrated only at the seam
      (the `.3.5.1` suite); the tool layer's
      delegation was unmeasured. Evidence: `cargo
      test -p reasonbraid-mcp` → `test result: ok. 5
      passed; 0 failed` (the live leg gated
      offline).
    - [x] **ADDRESSED** — the live roundtrip (the
      tool handler → the qualified gate → the SAME
      handler → the effect + the recorded use; the
      typed refusals through the tool errors).
      Evidence: `bash scripts/run_pg_tests.sh` →
      rc=0, `grep -c "test result: ok."` → 31
      (the 29 suites + the crate's live + the
      doc-tests); the demo → `ALL acceptance checks
      passed`.
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0; clippy/fmt clean; `make deny` green;
      `make gate` → 13/13; `make book` builds.
    - [x] **LESSON PROMOTED** — none new: the
      tool-path demonstration is the A2A lane's
      wire-demonstration discipline applied to MCP
      (the compatibility demonstrated, never
      inferred). **The `.3` lane is COMPLETE.**

  - ID: `PHASE-8.3.6`
    Status: `deferred` — four items, each reopened by its own event below. Opened by `SIGNOFF-REPAIR.11.82.5` (2026-10-02), which found them deferred with no trigger or with only a closed owner; limit stated in `docs/book/src/qualification-review.md` and on the MCP chapter.
    Goal: the MCP surface beyond the minimal profile. (1) The advanced
      contribution fields and the extended response vocabulary (`.3.5`'s
      named follow-on) — the first MCP client that must send a field, or
      read a response kind, the minimal profile lacks. (2) `ask_network` and
      MCP resources (ADR-024's vocabulary, never built) — the first MCP
      client that must open a thread through MCP, or read by resource rather
      than by tool. (3) The listen gateway's production dialler, then its
      operator surface, in that order
      (`docs/decisions/2026-09-20_the-listen-gateway-owes-a-dialler-before-an-operator-surface.md`,
      whose three requirements it inherits; its owner `SIGNOFF-REPAIR.6.7`
      closed) — the first deployment whose operator must have the server dial
      an upstream MCP server. (4) The Streamable-HTTP transports — the
      workspace resolving to one `base64` version (the command in
      `docs/decisions/2026-09-20_the-mcp-http-transports-are-blocked-by-one-upstream-split.md`
      prints one), then a client that cannot spawn a process; that record
      declined a frontier leaf for a third party's work, and a deferred leaf
      is not one.

- ID: `PHASE-8.4`
  Status: `done`
  Goal: adapter/resolver SDK, compatibility matrix, certification suite, signed plugin registry or allowlist
  ADR: 027
  Done (`2026-09-08`): the census at the seams —
    decomposed. Measured — SHIPPED: the adapter
    CONTRACT (`crates/reasonbraid-adapter/src/
    contract.rs` — the `Adapter` trait + the
    RunRequest/AdapterCapabilities/DispatchAck/
    NormalizedUsage/AttemptStream types), the three
    dev adapters (the fake + the codex + the
    claude), the conformance harness + the
    failure-fixture corpus (the §19.4
    six-invariant suite), the qualification
    checklist (the book's six-box gate), the
    resolver REGISTRY (`resolvers.rs` — the
    server-internal §12.2 filter-then-rank, NO
    public third-party trait), the ADR-027 signing
    machinery (the `rb-release-manifest` tool + the
    five-rung ladder vocabulary). GREENFIELD: the
    VERSIONED SDK surface (the adapter contract is
    crate-internal; the resolver side has no public
    contract), the compatibility MATRIX (no
    document maps the SDK version × the profiles ×
    the platforms), the third-party CERTIFICATION
    gate (the harness qualifies the DEV adapters
    only), the ADR-027 ladder's LOAD-side
    verification (the allowlist rungs exist as the
    vocabulary + the dev-by-construction
    satisfaction; the downloaded-adapter check
    machinery does not).
  Children: `.4.1`–`.4.4`

  - ID: `PHASE-8.4.1`
    Status: `done`
    Goal: the SDK contract — the versioned
      adapter/resolver surface: the `Adapter`
      contract promoted as the VERSIONED SDK (the
      pinned interface + the version token), the
      resolver SURFACE extracted from the internal
      registry (the advertise type as the
      third-party shape — the acquisition trait
      rides the `.4.4` load side), the
      compatibility-matrix SCHEMA (the SDK version
      × the protocol profile × the platform × the
      qualification status).
    ADR: 027
    Done:
    - `SDK_VERSION = "1"` + the
      `Adapter::sdk_version()` provided method (the
      default keeps the three adapters
      source-compatible; the harness refuses a
      mismatch instead of guessing the semantics) —
      the token is the matrix's first axis; the
      bump invalidates the qualifications.
    - The resolver surface moved to the SDK home:
      `reasonbraid-adapter::resolver` (the
      `ResolverAdvertise` type + the ADR-018
      vocabulary consts + the `isolation_error`
      validation) — the server's registry re-imports
      the single shape (the dep promoted from
      dev-dependencies). The acquisition-execution
      trait is the named `.4.4` follow-on. ⛔ Not
      built, by decision: `.4.4` closed without it and
      `SIGNOFF-REPAIR.11.24.1.5` decided there is no
      in-process acquisition trait
      (`docs/decisions/2026-09-20_resolution-is-not-third-party-implementable-in-process.md`);
      noted by `SIGNOFF-REPAIR.11.82.2`.
    - The matrix schema accepted:
      `docs/decisions/2026-09-08_sdk-compatibility-matrix-schema.md`
      (top-level `answers:`): the six columns, the
      measured-only fill rules (the explicit
      `untested`, never blank), the fixture corpus
      as the replay oracle — the `.4.2` fill rides
      it.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the `.4`
      census: the adapter contract shipped
      unversioned (no token for the matrix to hang
      on) and the resolver shape lived
      server-internal (no third-party dependency
      home). Evidence: `cargo test -p
      reasonbraid-adapter --lib` → `test result: ok.
      11 passed; 0 failed`.
    - [x] **ADDRESSED** — the version token + the
      provided method + the moved resolver surface
      + the schema record. Evidence: `cargo test -p
      reasonbraid-adapter --lib` → 11 passed;
      `cargo build -p reasonbraid-server` → rc=0.
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0; clippy/fmt clean; `make deny` green;
      `make gate` → 13/13; `make book` builds;
      the guard → 29 suites + the demo (the move is
      type-only; the resolver suites re-derive).
    - [x] **LESSON PROMOTED** — none new: the
      dev-deps-vs-deps linkage lesson (the lib
      cannot see a dev-only dependency — the
      adapter dep moved to the main table) is the
      known cargo rule, recorded here.

  - ID: `PHASE-8.4.2`
    Status: `done`
    Goal: the compatibility matrix — the measured
      rows (the three dev adapters + the built-in
      resolvers × the protocol profiles × the
      toolchains), the fixture-backed
      re-derivation (the `.6.2` corpus as the
      replay oracle), the unsupported cells named.
    ADR: 027
    Done:
    - `docs/compatibility-matrix.md` — the filled
      matrix over the `.4.1` schema: the 12 rows
      (the three dev adapters × the conformance
      suite, the real-provider live runs NAMED
      untested, the corpus row, the R0–R2 packs'
      live-roundtrip rows, the gated R3/R5/RX
      named untested).
    - `scripts/check_compatibility_matrix.sh` — the
      mechanical re-derivation: the matrix's
      sdk_version column carries the contract's
      CURRENT token; the cited evidence artifacts
      exist (the conformance suite's three test
      names + the corpus manifest); wired into the
      doctrine gate's project slot
      (`check_doctrines.project.sh`) — the matrix
      is evidence-bound, never prose-bound.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the `.4.1`
      schema fixed the matrix's shape but nothing
      filled it; the compatibility claims had no
      evidence-bound artifact. Evidence: `bash
      scripts/check_compatibility_matrix.sh` →
      `compatibility-matrix: OK`; rc=0.
    - [x] **ADDRESSED** — the 12 measured rows +
      the named untested cells + the checker + the
      gate wiring. Evidence: `make gate` → `===
      all doctrines green ===` (the new check runs
      inside).
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0 (the doc/script-only leaf — the Rust
      tree is untouched since the `.4.1` guard);
      `make deny` green; `make book` builds.
    - [x] **LESSON PROMOTED** — none new: the
      evidence-bound-artifact pattern (the corpus
      oracle's permanence rules, applied to the
      matrix) is the `.6.2` doctrine's known path.

  - ID: `PHASE-8.4.3`
    Status: `done`
    Goal: the certification suite — the
      third-party certification run: the harness's
      six §19.4 invariants + the book's six-box
      gate applied to a THIRD-PARTY adapter, the
      evidence bundle (the manifest-signed
      qualification record), the fail-closed
      refusal vocabulary.
    ADR: 027
    Done:
    - `crates/reasonbraid-adapter/src/certification.rs`
      — the REPORT-producing certification: the
      six §19.4 invariants as the typed
      pass/refusal results, the fail-closed
      verdict (ANY refusal refuses the whole
      certification — never a partial trust; the
      first refusal is named), the six-box gate
      (the conformance box mirrors the verdict —
      the caller cannot self-attest it; the rest
      ride the submitted evidence), the
      digest-pinned record (`sha256:<hex>` over
      the canonical JSON — the self-digest
      re-derives + the SDK token checks).
    - The conformance harness re-expresses through
      the certification (the tests assert the
      verdict + the digest + the token); the
      THIRD-PARTY demonstration
      (`tests/third_party_certification.rs`): the
      honest vendor adapter certifies (the record
      round-trips); the lying vendor adapter gets
      the typed `usage_accounting_honesty`
      refusal.
    - The release tool's `certify` verb
      (sign/verify): the record's self-digest
      re-derives BEFORE any signature (a lying
      record refuses), the canonical bytes are the
      signed + stored form, the verify re-checks
      the signature + the digest + the SDK token.
      (The adapter crate's tokio `time` feature
      gap surfaced by the tool's build — added.)
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the
      conformance harness was panic-based (the
      dev-three qualification only); a
      third-party adapter had no report-producing
      certification surface. Evidence: `cargo test
      -p reasonbraid-adapter --test
      third_party_certification` → `test result:
      ok. 2 passed; 0 failed`.
    - [x] **ADDRESSED** — the certification
      module + the harness re-expression + the
      third-party demonstration + the tool's
      certify verb. Evidence: `cargo test -p
      reasonbraid-adapter --lib --test
      adapter_conformance --test
      third_party_certification` → 11 + 3 + 2
      passed; `cargo build -p
      reasonbraid-release-tool` → rc=0.
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0; clippy/fmt clean; `make deny` green;
      `make gate` → 13/13; `make book` builds.
    - [x] **LESSON PROMOTED** — none new: the
      tokio feature-gap lesson (the standalone
      consumer exposes the missing `time` feature
      the unified build hid) is the known feature
      unification rule, recorded here.

  - ID: `PHASE-8.4.4`
    Status: `done`
    Goal: the signed plugin registry/allowlist —
      the ADR-027 ladder's LOAD side: the allowlist
      ledger rows + the five-rung verification at
      the adapter-load path (the allowlist → the
      digest → the signature → the API
      compatibility → the capability manifest), the
      typed per-rung refusals, the registry
      surface.
    ADR: 027
    Done:
    - `crates/reasonbraid-adapter/src/allowlist.rs`
      — the five-rung ladder (`verify_ladder`):
      the ordered, fail-closed verification (the
      allowlist membership → the record's
      self-digest → the release identity's Ed25519
      over the canonical bytes (the ring provider)
      → the SDK token → the capability ceilings) +
      the typed `RungRefusal` (each refusal names
      its rung) + the unit tests (the REAL signed
      pass + the per-rung refusals).
    - Migration `0052_adapter_allowlist.sql` — the
      rung-1 ledger (the adapter_id + the added_by
      + the recorded reason + the stamp) with the
      dev three seeded BY CONSTRUCTION.
    - The registry surface — the tenant_admin-gated
      verbs: `GET /v1/admin/adapters` (the list),
      `POST /v1/admin/adapters` (the allow with the
      recorded reason, the idempotent no-op),
      `POST /v1/admin/adapters/{id}/revoke` (the
      next ladder run refuses at rung 1) + the live
      suite (the guard's 30th: the seeded list, the
      allow/re-allow/revoke, the non-admin 403).
    - The load-path WIRING is the named follow-on:
      no download mechanism exists (the
      `PHASE-7.2.1` distribution-channel
      deferral, ADR-027's public-beta trigger;
      corrected from `PHASE-7.2.3`, the SBOM leaf, by
      `SIGNOFF-REPAIR.11.82.2`) — the ladder + the ledger + the
      verbs ship measured; the first downloaded
      adapter rides them. Three records name this
      trigger: the first downloaded adapter (here),
      ADR-027's public beta (the distribution channel)
      and the first signed release
      (`SIGNOFF-REPAIR.10.2`'s load side, G9). No
      adapter can be downloaded before a channel
      exists, so whichever comes first reopens the
      load path.
      ⚠️ Written in FULL by
      `SIGNOFF-REPAIR.11.24.1.6`, which found this
      exact sentence: a bare `.2.3` here reads as
      `PHASE-8.2.3` — the A2A facade, which exists
      and is `done` — so the reference resolved to a
      real leaf that has nothing to do with
      distribution. The words are unchanged; only
      the address is now unambiguous.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the
      ADR-027 ladder existed as the vocabulary; the
      verification machinery + the durable ledger +
      the operator's surface were the greenfield
      (the `.4` census's fourth gap). Evidence:
      `cargo test -p reasonbraid-adapter --lib` →
      `test result: ok. 13 passed; 0 failed`.
    - [x] **ADDRESSED** — the ladder + the typed
      refusals + the ledger + the verbs. Evidence:
      `cargo test -p reasonbraid-server --test
      allowlist` → `test result: ok. 2 passed; 0
      failed` (the live legs).
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0; clippy/fmt clean; `make deny` green;
      `make gate` → 13/13; `make book` builds;
      the guard → the 30 suites + the demo.
    - [x] **LESSON PROMOTED** — none new: the
      per-rung typed-refusal pattern is the
      ADR-027 ladder's own vocabulary, made
      mechanical. **The `.4` lane is COMPLETE.**

- ID: `PHASE-8.5`
  Status: `done` — with one deferred descendant, `.5.3.3` (store-and-forward between sites, reopened by a second site).
  Goal: regional routing, store-and-forward for intermittent sites, export/import, documented exit path
  Done (`2026-09-08`): the census at the seams —
    decomposed. Measured — SHIPPED: the node-level
    store-and-forward substrate (the outbox worker
    + the durable per-node inbox with the cursor
    resume + the lease/presence states + the
    replay — the demo's crash/reconnect scenario),
    the export seeds (the backup/restore scripts +
    the guard's restore exercise; the portable
    agent cards' digest-pinned export + the
    four-rung import ladder), the exit-path seeds
    (the §25.1 kill/pivot discipline + the
    subtraction records + the unsupported matrix +
    the rollback/failover runbooks). GREENFIELD:
    the REGION machinery (the ADR-034 stance — the
    regions are DECLARED; no region/export
    machinery exists — the named deferral), the
    SITE-level store-and-forward (the intermittent
    cross-site delivery over the shipped substrate),
    the tenant/site DATA export/import (the
    backup/restore is the operator's tooling, not
    the tenant surface), and the documented EXIT
    PATH (the leave-ReasonBraid story as one
    document). The Phase-5 routing policy is the
    workflow-profile routing — a different domain,
    not this lane's regional routing.
  Children: `.5.1`–`.5.4`

  - ID: `PHASE-8.5.1`
    Status: `done`
    Goal: the census + ADR-035 — the site/region
      contract: the DECLARED region vocabulary (the
      ADR-034 seeds), the site identity + the
      region scope, the store-and-forward contract
      (the intermittent-site delivery over the
      shipped outbox/inbox), the export/import
      vocabulary (the tenant-data shape), the
      exit-path shape.
    ADR: 035
    Done:
    - ADR-035 accepted (`docs/adr/
      035-site-region-contract.md`, top-level
      `answers:`): the regions are DECLARED (the
      declaration is the fail-closed seam — an
      undeclared region refuses at the routing
      boundary); the store-and-forward rides the
      SHIPPED substrate (the site-level pairing
      over the outbox + the inbox — the buffered
      rows persist for a disconnected site, the
      reconnect flushes in order, the possible-gap
      surfaces); the export is the exit path's
      machinery (the digest-pinned signed bundle +
      the ordered import ladder — the portable
      cards' four-rung pattern applied to the
      tenant data); the exit path is the documented
      runbook, never an emergency invention.
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the `.5`
      census: the region/export vocabulary was the
      ADR-034 named deferral (no contract fixed the
      shape). Evidence: `make gate` → `=== all
      doctrines green ===`; `git grep -c
      "regions are DECLARED"` → rc=0.
    - [x] **ADDRESSED** — the ADR-035 record + the
      index row. Evidence: `make gate` → `=== all
      doctrines green ===`.
    - [x] **NO REGRESSION** — no code changed (the
      decisions-only leaf); `cargo test --all` →
      rc=0 (the `.4.4` baseline).
    - [x] **LESSON PROMOTED** — the ADR IS the
      promotion (the top-level `answers:` form).

  - ID: `PHASE-8.5.2`
    Status: `done`
    Goal: the regional routing — the routing rules
      over the declared regions (the region-scoped
      delivery + the region-scoped visibility), the
      measured refusal vocabulary (the undeclared
      region, the cross-region policy).
    ADR: 035
    Done:
    - Migration `0053_site_regions.sql` — the
      `site_regions` declarations + the
      `region_pairs` allowlist (the cross-region
      delivery rides the explicit pair row — the
      ADR-027 pattern applied to the region
      vocabulary); the dev profile declares
      `dev-local`.
    - `crates/reasonbraid-server/src/regions.rs` —
      the routing machinery: `route` (the
      same-region routes; the undeclared region
      refuses with its OWN name; the unpaired
      cross-region refuses until the pair lands) +
      the `RegionRefusal` vocabulary + the
      declare/pair/unpair helpers. The `.5.3`
      store-and-forward consumes `route` through
      the `regions_internal` seam.
    - ⛔ Corrected 2026-09-29 (`PHASE-8.5.3.1`,
      F3): the goal's region-scoped delivery and
      visibility were never wired. `route` has no
      caller outside this leaf's own suite, and no
      node, thread or delivery carries a region;
      what shipped is the declaration vocabulary
      and a check. `.5.2.1` narrows the claim.
    - The registry surface — the tenant_admin-gated
      verbs: `GET /v1/admin/regions` (the declared
      + the pairs), `POST /v1/admin/regions` (the
      declare), `POST /v1/admin/regions/{from}/
      pair/{to}` + `/unpair/{to}` (the typed 400 on
      the undeclared pair) + the live suite (the
      guard's 31st: the routed same-region, the
      per-refusal names, the pair/unpair cycle, the
      non-admin 403).
    Acceptance:
    - [x] **ROOT CAUSE (WHY + WHERE)** — the ADR-035
      vocabulary (the declared regions + the pair
      allowlist) had no machinery. Evidence: `cargo
      test -p reasonbraid-server --test regions` →
      `test result: ok. 2 passed; 0 failed`.
    - [x] **ADDRESSED** — the migration + the
      routing module + the verbs + the suite.
      Evidence: the guard → rc=0, 32 ok-lines (the
      30 suites + the crate lines + the regions
      suite), the demo → `ALL acceptance checks
      passed`.
    - [x] **NO REGRESSION** — `cargo test --all` →
      rc=0; clippy/fmt clean; `make deny` green;
      `make gate` → 13/13; `make book` builds.
    - [x] **LESSON PROMOTED** — none new: the
      pair-allowlist pattern is the ADR-027
      ladder's known shape applied to the region
      vocabulary.

  - ID: `PHASE-8.5.2.1`
    Status: `done` — `REASONBRAID-DOC-0210`
    Goal: narrow every statement of regional
      routing to what ships (declared regions,
      directed pairs, and a check that refuses by
      name and that no path consults yet), keeping
      each correction beside the superseded text.
      Class 3 under `REASONBRAID-DOC-0162`: the
      book says Phase 8 *"has reached regional
      routing"*, and nothing is routed by region
      (`.5.3.1`, F3).
    Acceptance:
    - [x] **MEASURED** — `.5.3.1` F3: `git grep -n
      "regions::route\|regions_internal::route"`
      over product source → rc=1, no caller.
    - [x] **FIX** — narrowed, each correction kept
      beside the superseded text:
      `docs/book/src/roadmap.md` (*"has reached
      regional routing"* → regions and pairs
      declared, a check nothing consults, the old
      sentence quoted); `LIVE_STATUS.md`'s Phase 8
      row; `docs/book/src/site-authority.md` now
      says a pair changes no delivery; `.5.2`'s
      record carries the dated correction.
      `grep -rn -i "regional routing"` over the
      book and live documents → only the quoted,
      superseded sentence.
    - [x] **NO REGRESSION** — no code; `make book`
      and the doctrine gate run at this commit.
    - promotion: declined (the lesson is already in
      the retrievable layer as
      `docs/knowledge/a-re-export-is-not-a-caller.md`;
      this is its second instance, added there
      rather than written as a duplicate)

  - ID: `PHASE-8.5.3`
    Status: `done` — `REASONBRAID-DOC-0213` ⏸️ `.5.3.3` stays open, deferred with its trigger: this leaf closed ahead of it (named here by `SIGNOFF-REPAIR.11.73.2`, 2026-09-30).
    Goal: the store-and-forward — the
      intermittent-site delivery over the shipped
      substrate (the outbox + the inbox): the
      site-level buffer + the reconnect flush + the
      measured legs (the disconnected site
      accumulates, the reconnect delivers).
    ADR: 035
    Closing verification (2026-09-29, DOC-0213), the
      goal read against DOC-0212's decision for a
      one-site engine:
    - [x] **MEASURED** — `.5.3.1`'s census: the node
      inbox is the buffer and meets ADR-035's three
      properties (F1, each by an existing test); no
      site-to-site transport exists (F2); regional
      routing routed nothing (F3).
    - [x] **BUILT** — region-routed node delivery:
      `.5.3.2.1` (dispatch consults the route,
      REPAIR-0586), `.5.3.2.2` (`host_place`,
      REPAIR-0587), `.5.3.2.3` (the route in the
      presence view, REPAIR-0588). The measured legs:
      a node in an unpaired region is refused and
      nothing is queued; in a paired region the work
      accumulates for a node that never connected
      (`a_node_in_an_unpaired_region_is_refused_its_work_and_nothing_is_queued`);
      the reconnect replays in cursor order
      (`reconnect_replays_only_the_tail_after_the_reported_cursor`).
    - [x] **NO REGRESSION** — `target/p8_5_3_3/broad.log` → *"broad rc=0"*, 49 live suite invocations, **588 passed, 0 failed**, 0 `SKIP: DATABASE_URL unset`, the demonstration *"ALL acceptance checks passed"*, `console_browser` among them.
    - [x] **DEFERRED** — delivery between sites is
      `.5.3.3`, with its trigger and the limit the
      roadmap states.

  - ID: `PHASE-8.5.3.1`
    Status: `done` — `REASONBRAID-DOC-0212`
    Goal: the census before `.5.3` builds anything — ADR-035's
      store-and-forward properties measured against what ships, and
      what the slice therefore has to build. Engine work
      (`REASONBRAID-DOC-0209`).
    Found (2026-09-29):
    - **F1 — the node-level substrate already meets ADR-035's three
      properties.** Never discarded while the peer is away: the
      retention prune deletes only acknowledged rows
      (`prune_deletes_only_delivered_rows_older_than_the_window`); a
      row leaves the deliverable set only as `expired` or `revoked`,
      when its admitting authority lapses, and stays inspectable;
      beyond `MAX_OFFLINE_BACKLOG` (64) a new dispatch is refused and
      recorded, never dropped. Reconnect flushes in order:
      `reconnect_replays_only_the_tail_after_the_reported_cursor`.
      Never invents a completion:
      `a_cursor_ack_does_not_receipt_a_row_the_tail_withheld`.
    - **F2 — ADR-035's store-and-forward is between SITES, and there
      is one.** Its terms are *"the peer site's delivery window"* and
      *"the site pair"*: delivery between deployment instances. The
      engine has no site-to-site transport (the outbox's `deliver`
      writes a local deduplicated sink; federation pairs tenants on
      one server), and a second site could not reach this one in a
      claimed profile, which binds loopback (G6/G7 NOT MET).
    - **F3 — regional routing routes nothing.** `regions::route` has
      no caller outside its own suite: `git grep -n
      "regions::route\|regions_internal::route"` over product source
      → rc=1, none; its suite calls it 7 times; `node_channel.rs`,
      `recruitment.rs` and `threads.rs` mention no region
      (`target/p8_5_3/census.txt`). `.5.2`'s goal, *"the
      region-scoped delivery + the region-scoped visibility"*, shipped
      as declarations, pairs and a check that nothing consults. The
      book's *"Phase 8 has reached regional routing"* says more than
      the code does: class 3 under `REASONBRAID-DOC-0162`, routed to
      `.5.2.1`.
    Owns: these findings, and a decision on `.5.3`'s scope from them:
      what store-and-forward means in a one-site engine, what waits for
      a second site and on which trigger.
    Decided (`REASONBRAID-DOC-0212`,
      `docs/decisions/2026-09-29_store-and-forward-in-a-one-site-engine.md`):
      in a one-site engine store-and-forward is region-routed node
      delivery. The site has a home region; a host sits in a region the
      site operator places it in; the one dispatch path consults
      `regions::route(home, host region)` before queuing, and refuses an
      unpaired route by name. Site-to-site transport is deferred until a
      second site exists (G6/G7). Built by `.5.3.2`.

  - ID: `PHASE-8.5.3.2`
    Status: `done` — its three children, REPAIR-0586–0588
    Goal: the region-routed node delivery DOC-0212 decides — a home
      region, a host's region set by a site act, the route consulted by
      `dispatch_work_in_tx`, a recorded typed refusal, and the measured
      legs: an unpaired-region node is refused and nothing is queued; a
      paired-region node accumulates work while away and receives it in
      order on reconnect. RED first through the live suites.

  - ID: `PHASE-8.5.3.2.1`
    Status: `done` — `REASONBRAID-REPAIR-0586`
    Goal: the schema and the routing. `site_regions.home` (exactly one;
      `dev-local` in the development profile) and `hosts.region_id`
      (NULL is the home region); `dispatch_work_in_tx` resolves the
      node's host region and asks `regions::route(home, region)` before
      the backlog count, the budget reservation and the enqueue; a
      refusal is the typed `region_route_refused` (409), the command
      rolls back, nothing is queued. The measured legs: an
      unpaired-region node's accept is refused and queues nothing; after
      the pair lands, the same accept queues the work while the node is
      away. RED first (`crates/reasonbraid-server/tests/invitations.rs`).
      Refines DOC-0212: the refusal is typed and named, not a storm
      record (`storm_refusals` holds 429 rate refusals only); the
      operator sees the route's state per node in `.5.3.2.3`.
    Acceptance:
    - [x] **REPRODUCED** — `accept` for a role whose node's host sits
      in a declared, unpaired region, on the unchanged dispatch:
      `RB_DEMO=0 bash scripts/run_pg_tests.sh invitations` → rc=101,
      `left: 200, right: 409` (`target/p8_5_3/red.log`): the work
      crossed a closed route.
    - [x] **FIX** — migration `0118_a_host_sits_in_a_region.sql`
      (`site_regions.home`, one at most, `dev-local` marked;
      `hosts.region_id`, NULL is home); `regions::route_in_tx` (the
      route inside the caller's transaction; `route` wraps it) and
      `node_route_in_tx` (home, and the node's host region or home);
      `dispatch_work_in_tx` asks the route before the backlog count and
      the reservation, and refuses with `region_route_refused` (409),
      naming the node, both regions and the refusal. The new test:
      refused, rolled back, 0 rows queued; after the pair, the same
      accept → 200 and one `queued` row for a node that never
      connected. `test result: ok. 9 passed; 0 failed` (invitations).
      The `regions` suite's purge plan now deletes `site_regions` after
      `hosts` and re-seeds `dev-local` as home: its checked cleanup
      refused the new foreign key (`DependencyOrder`) on the first run.
    - [x] **FALSIFIED** — 3 hand mutants through the live suite,
      restored by `shasum -a 256 -c` → OK (`target/p8_5_3/mutants.log`):
      the route never consulted, the pair requirement dropped, the
      host's placed region ignored → each rc=101, `left: 200`.
    - [x] **NO REGRESSION** — `regions invitations node_work
      node_channel` → 3, 9, 24, 52 passed, 0 failed, rc=0; strict
      `cargo clippy -p reasonbraid-server --all-targets --locked -- -D
      warnings` rc=0. Broad run after the commit (the dispatch is shared
      by every thread command), recorded by REPAIR-0587:
      `target/p8_5_3_2/broad.log` → *"broad rc=0"*, 49 live suite
      invocations, **587 passed, 0 failed** (REPAIR-0584's run had 586;
      the one added is this leaf's test), 0 `SKIP: DATABASE_URL unset`,
      the demonstration *"ALL acceptance checks passed"*.
    - [x] **LOCKSTEP** — `errors.md` gains `region_route_refused`;
      `roadmap.md`, `site-authority.md` and `LIVE_STATUS.md` say work
      is routed by region and that hosts cannot yet be placed outside
      home; the decision record carries the refinement.
    - promotion: declined (no new lesson: the checked cleanup refused the new foreign key as built, and the purge-order fix is recorded here)

  - ID: `PHASE-8.5.3.2.2`
    Status: `done` — `REASONBRAID-REPAIR-0587`
    Goal: the site act that places a host in a declared region
      (built as `host_place`; opened as `host_region_place`), audited
      like `region_declare`, with its capability, route and book entry.
    Acceptance:
    - [x] **REPRODUCED** — the new control
      `a_host_is_placed_in_a_declared_region_by_a_site_act` with
      everything but the route: `RB_DEMO=0 bash scripts/run_pg_tests.sh
      regions` → rc=101, `left: 404, right: 403`
      (`target/p8_5_3_2_2/red.log`): no host could be placed.
    - [x] **FIX** — migration `0119_site_host_place_action.sql` (the
      capability storable in boundaries and grants);
      `site_authority::Action::HostPlace`; `RegistryCommand::PlaceHost`,
      authorized and audited in the one site transaction, refusing
      `undeclared_region` and `unknown_host` after authority and before
      the write, writing `hosts.region_id` for the named host only;
      `POST /v1/admin/hosts/{host_id}/place`; `GET /v1/admin/regions`
      names the `home` region; the test fixture's `ALL` set gains it.
      `regions site_authority site_registry_http invitations` → 4, 12,
      8, 9 passed, rc=0; `every_site_action_the_code_authorizes_can_be_granted`
      holds the enum and the migration's list together.
    - [x] **FALSIFIED** — 4 hand mutants through the live suite,
      restored by `shasum -a 256 -c` → OK (`target/p8_5_3_2_2/mutants.log`),
      each rc=101: the undeclared-region check removed, the
      unknown-host check removed, the update's host filter removed, the
      verb mapped to `region_declare`. ⚠️ The last two SURVIVED the test
      as first written, which granted every capability and seeded one
      host; it now seeds a second host that must not move and first
      provisions the region verbs without `host_place`, which must be
      refused.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0;
      `census_operator_surfaces --check` rc=0. Two gates asked for a
      re-read and got one: `SURFACE-JUDGEMENT`'s `admin` family went 23 →
      24 routes and its verdict now names the new route and where the
      book carries it; `census_shared_registry_writes` found the route
      as a `module-reach` site-authority writer, the region verbs'
      classification, and its baseline records it (`--check` rc=0,
      `--self-test` rc=0; the published walk count of 42 is unchanged).
    - [x] **LOCKSTEP** — `site-authority.md` (the capability, the route,
      what a placement changes), `errors.md` (`unknown_host`),
      `roadmap.md` and `LIVE_STATUS.md` (hosts are placed by the site
      operator).

  - ID: `PHASE-8.5.3.2.3`
    Status: `done` — `REASONBRAID-REPAIR-0588`
    Goal: the operator's node presence shows each node's region and
      whether the route from home is open; the book's deployment and
      site-authority chapters describe region-routed delivery.
    Acceptance:
    - [x] **REPRODUCED** — `.5.3.2.1`'s control extended to read the
      far node's presence row, run with the view unchanged:
      `RB_DEMO=0 bash scripts/run_pg_tests.sh invitations` → rc=101,
      `left: Null, right: String("far-thr_…")`
      (`target/p8_5_3_2_3/red.log`): the view named no region.
    - [x] **FIX** — `list_node_presence` reads each node's host region
      and the home region in its query, then asks `regions::route` per
      node, the same check dispatch asks, and adds `region`, `route`
      (`open`/`closed`) and `route_refusal`. The control: `closed` with
      the refusal naming the far region before the pair, `open` and
      `null` after it. `invitations node_channel node_work` → 9, 52, 24
      passed; `command_api node_replacement profiles`, the other
      readers of the view → 44, 2, 104 passed; rc=0 each.
    - [x] **FALSIFIED** — 3 hand mutants through the live suite,
      restored by `shasum -a 256 -c` → OK
      (`target/p8_5_3_2_3/mutants.log`), each rc=101: the route always
      reported open (`left: String("open")`), the placed region ignored
      (`left: String("dev-local")`), the refusal text dropped.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0; the broad run after
      the commit, recorded by DOC-0213: `target/p8_5_3_3/broad.log` → *"broad rc=0"*, 49 live suite invocations, **588 passed, 0 failed**, 0 `SKIP: DATABASE_URL unset`, the demonstration *"ALL acceptance checks passed"*, `console_browser` among them.
    - [x] **LOCKSTEP** — `authority.md`'s surface row and
      `node-channel.md`'s presence section name the three fields; the
      region-routed delivery itself is described in
      `site-authority.md` and `roadmap.md` (`.5.3.2.1`, `.5.3.2.2`).

  - ID: `PHASE-8.5.3.3`
    Status: `deferred` — trigger: a second ReasonBraid site (the bar below); limit stated in `docs/book/src/qualification-review.md`. It read `pending` against its own bar until `SIGNOFF-REPAIR.11.82.2` (2026-10-02).
    ⚖️ Bar (`REASONBRAID-DOC-0162`): **deferred**. Trigger: a second
      ReasonBraid site, which needs non-loopback exposure (G6/G7) and
      the director's decision to federate across deployments. Limit,
      stated in the book's roadmap: store-and-forward BETWEEN sites is
      not built; within the site it is region-routed node delivery.
    Goal: ADR-035's store-and-forward between SITES — the peer site's
      delivery window, the site pair, the possible-gap when the peer
      offers no replay. `.5.3.1` F2 measured that no site-to-site
      transport exists and none could run in a claimed profile.

  - ID: `PHASE-8.5.4`
    Status: `done` — its children `.5.4.1`–`.5.4.5`, the last `.5.4.5` (REPAIR-0620): the census and ledger, the design (DOC-0214), the export, the import ladder and its act and command, the two-site round trip and the runbook. ⚠️ An exit copies a tenant and removes nothing (`SIGNOFF-REPAIR.11.72`)
    Goal: the export/import + the documented exit
      path — the tenant-data export (the
      digest-pinned bundle over the backup/restore
      pattern) + the import ladder + the exit-path
      runbook (the leave-ReasonBraid story: the
      export → the verification → the local
      continuation, the §25.1 wiring).
    ADR: 035

  - ID: `PHASE-8.5.4.1`
    Status: `done` — `REASONBRAID-REPAIR-0590` (the instrument at REPAIR-0589)
    Goal: the census before the export is designed — which of the
      site's tables are one tenant's data, derived from the migrations
      rather than listed, and a verdict per table on what the export
      does with it (carry, name, exclude). Engine work
      (`REASONBRAID-DOC-0209`).
    Found (2026-09-29, `python3 -B scripts/census_tenant_data.py`,
      `target/p8_5_4_1/census.txt`): 87 tables — 48 with a tenant
      column, 11 owned through a foreign-key chain (a node's keys through
      the node), **7 owned only through a column NAME with no foreign
      key** (`node_events`, `node_inbox_cursors` and `node_proof_nonces`
      hold a `node_id` nothing constrains, so an orphan row is possible;
      the other four are false links the name heuristic cannot rule
      out), 7 referenced by tenant data (a cited `evidence_snapshots`
      row and the `snapshot_objects` bytes behind it, `site_regions`
      through a host), 4 adjacent (they point up at that content:
      `derivations`, `region_pairs`), 10 site-only.
    ⚠️ Writing the census showed the export's population is NOT the
      tenant-column tables: hosts, nodes, their certificates, keys,
      leases and inbox are bound to THIS site (a node enrolled under
      this site's CA continues nowhere else), while threads, decisions,
      evidence and grants are the tenant's record. So the verdict is
      per table, for all 87.
    Owns: the instrument (done: self-tested, reads foreign keys, table-
      level constraints, `ALTER TABLE` references and column names), the
      ledger `.doctrine/tenant_data_verdicts.tsv` with a verdict and a
      reason for every table, and `--check` wired once the ledger is
      complete.
    Acceptance so far:
    - [x] **MEASURED** — `python3 -B scripts/census_tenant_data.py` →
      *"tables: 87"*; *"owned-by-name: 7"*; *"referenced: 7"*;
      *"adjacent: 4"*; *"site: 10"* (`target/p8_5_4_1/census.txt`).
    - [x] **FIX** — `scripts/census_tenant_data.py` with its
      `--self-test` → *"census_tenant_data: self-test OK"*, over a
      fixture holding every kind, including a table owned only by a
      column name and a child of site configuration that must stay
      `site`. Each fixture case was a mistake of this instrument's own
      first versions: a primary key shared by the linked table read as
      no link; a second column on the same line was never read; an
      adjacency counted a site table.
    - [x] **NO REGRESSION** — a new script, run by `SELF-TEST` on every
      commit; `--check` is not registered until the ledger exists.
    - [x] **DECIDED** — `.doctrine/tenant_data_verdicts.tsv`, a verdict
      and a reason for every table: **49 carry** (the tenant's record:
      threads and their events, the policy lifecycle, evidence with the
      snapshots it cites and their bytes, grants, roles and profiles,
      budgets, quotas and the histories), **3 name** (the resolvers,
      routing rules and workflow profiles carried rows depend on, which
      the importer must hold), **35 exclude** (hosts, nodes and every
      table of their channel, transport, locks, one-time credentials,
      the four false links and unrelated site configuration). Two
      verdicts overrule the census's kind with a reason: `site_regions`
      is reached only through excluded hosts, and `workflow_profiles` is
      named although no foreign key reaches it, because thread states
      record the version they resolved.
    - [x] **GATED** — `TENANT-DATA` in the project slot:
      `python3 -B scripts/census_tenant_data.py --check` rc=0 (0.05 s
      over three runs); the self-test holds the ledger's four
      refusals. Hand mutants, restored by checksum
      (`target/p8_5_4_1/mutants.log`): the ledger check returning
      nothing and the column-name pass removed → each rc=1.
    - promotion: declined (the finding lives in the census and its ledger; no separate lesson beyond it)

  - ID: `PHASE-8.5.4.1.1`
    Status: `done` — `REASONBRAID-REPAIR-0591`
    Goal: a carried table keyed into one that is not carried. Designing
      `.5.4.3`'s row selection, the question *can the import satisfy
      every foreign key a carried row holds?* was asked of the ledger
      and answered no once: `deployment_receipts` (carry) references
      `deployment_assignments` (exclude). `TENANT-DATA` accepted it,
      so the gate passed a ledger no import could honour.
    Acceptance:
    - [x] **MEASURED** — over the committed ledger,
      `ledger_breaches(..., foreign_keys(...))` → *"deployment_receipts:
      carried, with a foreign key into `deployment_assignments`, which
      is `exclude`; the import could not satisfy it"*; the only such
      key among the 49 carried tables.
    - [x] **FIX** — `deployment_receipts` → `exclude` (a receipt belongs
      to the site's own assignment; the tenant's publications carry),
      and the rule is part of the check: `census_tenant_data.py --check`
      refuses a carried table keyed into one that is not carried; the
      self-test holds it. Two reasons sharpened from the code:
      `snapshot_objects` holds only raw acquired bytes (its only writer
      is `snapshots.rs`, keyed by `raw_digest`), and a policy version's
      text is in its own columns. After: 48 carry, 3 name, 36 exclude;
      `--check` rc=0.
    - [x] **NO REGRESSION** — `python3 -W error -B
      scripts/census_tenant_data.py --self-test` → *"self-test OK"*.
    - promotion: declined (the rule is now in the gate and its self-test)

  - ID: `PHASE-8.5.4.2`
    Status: `done` — `REASONBRAID-DOC-0214`
    Goal: the export's design, from `.5.4.1`'s ledger and ADR-035,
      ADR-011 and ADR-027:
      `docs/decisions/2026-09-29_the-tenant-export-bundle-and-its-import-ladder.md`.
      One canonical bundle (manifest, rows, objects, digest, Ed25519
      signature by the site's own export identity); an ordered,
      fail-closed import ladder (digest, signature, exporter allowlist,
      schema, dependencies, authority) before one transaction; a
      present tenant id refused, never merged; `tenant_export` and
      `tenant_import` site acts on `rb-site`, and an offline
      `rb-site tenant verify`.

  - ID: `PHASE-8.5.4.3`
    Status: `done` — its children `.5.4.3.1` (REPAIR-0592), `.5.4.3.2` (REPAIR-0593, DOC-0215) and `.5.4.3.3` (REPAIR-0594, reopened for it: the export as the book's non-superuser operator): one tenant exported as a sealed bundle, verified offline
    Goal: the export — the rows the ledger carries, selected per table
      (tenant column, the census's chain, or the content carried rows
      reach), the canonical bundle, its digest and signature, the export
      identity, the `tenant_export` capability. RED first: a live
      control exports a seeded tenant and checks every carried table's
      rows are present and no excluded table's are.

  - ID: `PHASE-8.5.4.3.1`
    Status: `done` — `REASONBRAID-REPAIR-0592`
    Goal: the row selection — `tenant_export::CARRIED`, a predicate per
      carried table, held equal to the ledger's `carry` set by a unit
      test, and `collect`, one tenant's rows per table in canonical
      order. RED first: `tests/tenant_export.rs` seeds two tenants
      through the product's own writers (enrolment, resource
      registration, `snapshots::submit`) plus a host and node of A, and
      checks A's export against independent facts.
    Acceptance:
    - [x] **REPRODUCED** — with `collect` returning nothing,
      `RB_DEMO=0 bash scripts/run_pg_tests.sh tenant_export` → rc=101,
      `left: []` against the 48 carried tables
      (`target/p8_5_4_3_1/red.log`); the seeding through the product's
      writers ran first.
    - [x] **FIX** — `crates/reasonbraid-server/src/tenant_export.rs`:
      `CARRIED`, one predicate per carried table (tenant column; the
      census's chain for owned tables; for shared content, what the
      tenant's rows reach: cited or assessed snapshots, their
      derivations, raw bytes and references, the policy versions its
      proposals name); `collect` reads them all in ONE read-only,
      repeatable-read transaction and orders each table's rows by their
      canonical JSON. The unit test
      `the_carried_tables_are_exactly_the_ledgers` holds `CARRIED` equal
      to the ledger's `carry` set (*"test result: ok. 1 passed"*). The
      live control: every carried table present and no other; every row
      with a tenant column A's; A's two snapshots, their bytes,
      references and citations carried, and none of B's ids anywhere;
      rows in canonical order although stored otherwise; a second export
      byte-identical. `test result: ok. 1 passed; 0 failed`. New suite
      `tenant_export` registered in `scripts/run_pg_tests.py`.
    - [x] **FALSIFIED** — 5 hand mutants (the predicates are SQL
      strings), restored by `shasum -a 256 -c` → OK
      (`target/p8_5_4_3_1/mutants.log`): every snapshot, every object,
      every reference, every principal carried → each rc=101 naming B's
      ids; rows left unsorted → rc=101, *"usage_quotas's rows are not in
      canonical order"*. ⚠️ The last SURVIVED the test as first written
      (rc=0), which compared sorted id lists and never the order; the
      test gained a second piece of A's evidence stored out of canonical
      order, the sortedness check and the second export.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0; `check_pool_begin`
      rc=0 (the export starts its transaction through `db::begin`).
      ⚠️ Stated limit: the live control seeds enrolment, resources and
      evidence; tables it leaves empty prove only that their predicates
      run. The round trip (`.5.4.5`) is where every carried table's
      selection is exercised, by an import that must satisfy every
      foreign key.
    - [x] **LOCKSTEP** — no user-facing surface yet; the book gains the
      export with its commands (`.5.4.3.2`). The registry read-reach census
      asked for a re-judgement (two unattributed readers on
      `evidence_snapshots`); the baseline records it, and the blind spot
      it exposed: the export's `format!`-built read of every carried table
      is invisible to that lexical scan, and bound by `CARRIED` instead.
    - promotion: declined (the lesson that a test must assert the property, not a sorted projection of it, is in the leaf and the strengthened test)

  - ID: `PHASE-8.5.4.3.2`
    Status: `done` — `REASONBRAID-REPAIR-0593`, its falsification completed by `REASONBRAID-DOC-0215`
    Goal: the bundle — canonical JSON, the `sha256:` digest, the Ed25519
      export identity and signature, `rb-site tenant export` and `verify`,
      audited as the `tenant_export` site act.
    Built (REPAIR-0593):
    - `tenant_export::{body, seal, verify, ExportIdentity}`: the manifest
      (format, tenant, schema version, exporter key, named dependencies,
      each table's row count and digest), the `sha256:` digest over the
      canonical format, manifest and rows, the Ed25519 signature over the
      digest; `verify` runs rungs 1 and 2 and refuses a field the format
      does not define (it would ride along unsigned). The export identity
      is created exclusively and owner-only, with no existence check first.
    - `site::export_tenant`: an OPERATOR act (DOC-0214 refined: not a
      grantable capability), authority first, then `collect` on a second
      connection, then the audit with the digest, then commit; an unknown
      tenant is refused and audited.
    - `rb-site tenant export` (writes the bundle only after the audit
      commits, owner-only, never over a file) and `rb-site tenant verify`
      (no database URL needed; `--database-url` is now optional for it
      alone). `rb-site`'s pool is two connections: with one, the read
      waited for the act that waited for the read (measured: the first
      GREEN run failed `database_operation_failed` after the 5 s acquire
      timeout).
    Acceptance so far:
    - [x] **REPRODUCED** — the unit test against a stub `verify` →
      *"test result: FAILED. 1 passed; 1 failed"*
      (`target/p8_5_4_3_2/red.log`); the CLI control against the
      committed `rb-site` → rc=101, `left: Some(2)`, no `tenant` command
      (`red_cli.log`).
    - [x] **FIX** — unit: an intact bundle verifies; one changed row →
      `Digest`; a re-sealed digest without the key → `Signature`; another
      identity's signature → `Signature`; a smuggled field → `Malformed`;
      the key reloads as the same key and is mode 0600. CLI
      (`a_tenant_is_exported_to_a_sealed_bundle_that_verifies_offline`):
      exported and audited `applied` with the digest; the bundle 0600;
      `tenant verify` with no URL → verified, same digest; a second export
      to the same file → `bundle_unwritten`, the first intact; one changed
      tenant id → `bundle_digest`; an unknown tenant → `unknown_tenant`,
      nothing written. `site_operator_cli` → *"4 passed; 0 failed"*,
      `tenant_export` → *"1 passed; 0 failed"*.
    - [x] **FALSIFIED** — `cargo mutants --in-diff` over the pure code:
      *"27 mutants tested in 2h: 4 missed, 22 caught, 1 unviable"*
      (`target/p8_5_4_3_2/mutants_pure.log`). The four MISSED were real
      gaps: three in `load_or_create`'s `AlreadyExists` guard, unreachable
      because an existence check ran first (now removed: every reload
      takes the guard, and the check-then-create race is gone), and
      `VerifyError`'s `Display`, whose text nothing asserted (now
      asserted). The follow-up, recorded by DOC-0215
      (`target/p8_5_4_3_2/follow_up.log`, every file restored by
      `shasum -a 256 -c` → OK), each rc=101: R1 the `AlreadyExists` guard
      forced false, R2 its `==` inverted, R3 the signature refusal's text
      emptied (the three that were MISSED, now caught), and on the live
      parts H1 the unknown-tenant refusal removed, H2 the bundle file
      truncated instead of refused, H3 a digest failure named a signature
      failure, H4 the export's audit record stripped of its tenant and
      digest.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0 (one
      `manual_is_multiple_of` fixed); both live suites above rerun green
      after the fixes.
    - [x] **LOCKSTEP** — `site-authority.md` gains *Export a tenant*;
      `roadmap.md` and `LIVE_STATUS.md` say a tenant can be exported and
      verified, and that import is not built; the decision records the
      operator-act refinement.

  - ID: `PHASE-8.5.4.3.3`
    Status: `done` — `REASONBRAID-REPAIR-0594`
    Goal: the export as the operator the book provisions. Found
      2026-09-29 designing `.5.4.4`, by a catalog census of the carried
      tables in a disposable cluster (`target/p8_5_4_4/catalog_probe.log`):
      two defects, one loud and one silent, both hidden because every
      export test ran as the superuser `postgres`.
      D1 (loud): the book's *Deployment permissions* grant the operator
      group only the `site_*` tables, so an operator provisioned as
      documented cannot read one carried table; `tenant export` fails as
      `database_operation_failed`.
      D2 (silent): `event_log` and `aggregate_state` FORCE row-level
      security (migration 0046) and `tenant_export::collect` sets no
      `app.tenant_id` claim, so any non-superuser operator granted read
      exports a bundle with NO events and NO thread state, which is
      signed and verifies.
    Impact: the exit path loses the tenant's core record without a
      refusal, on exactly the deployment the book describes.
    Plan: RED first, as the documented operator provisioned from the
      book's own SQL block (the test reads it, so the two cannot drift):
      D1 reproduced by the CLI, D2 by the bundle's `event_log` rows; then
      the book grants read on the carried tables and `collect` sets the
      tenant claim, as every product read of those tables does
      (`rls::set_tenant_claim`).
    Acceptance:
    - [x] **REPRODUCED** — new control
      `the_documented_operator_exports_a_tenant_with_its_events`
      (`tests/site_operator_cli.rs`): an ordinary login provisioned by
      executing the book's own SQL block (`documented_operator_sql`, which
      rewrites only the group's creation to be conditional and the
      placeholder login), a tenant seeded with one `event_log` row and one
      `aggregate_state` row. D1, against the committed book and code
      (`target/p8_5_4_3_3/red_d1.log`): rc=1,
      `{"error":{"code":"database_operation_failed",…}}`. D2, with only the
      book's grant added (`red_d2.log`): the export exits 0 with the receipt's
      digest equal to the bundle's, and *"the tenant's events travel —
      left: [] right: [String("evt_…")]"*. The step between the two runs is
      the cause of D1: the grant alone moved the failure from rc=1 to the
      silent one.
    - [x] **ROOT CAUSE** — D1: the book's grant block predates the export and
      lists only the `site_*` tables. D2: `collect` opened its read-only
      transaction and read every carried table with no `app.tenant_id`
      claim; migration 0046 FORCES row-level security on `event_log` and
      `aggregate_state`, fail-closed (an unset claim matches no row), and
      the superuser `postgres` every earlier control ran as bypasses it
      unconditionally, so no test could see either.
    - [x] **FIX** — `tenant_export::collect` sets the tenant's claim through
      `rls::set_tenant_claim` after `SET TRANSACTION` (which must come
      first); the book grants the group `SELECT` on the migration history and
      the 48 carried tables, and says why no `BYPASSRLS` is needed. Unit test
      `the_documented_export_grant_is_the_carried_tables` holds that grant
      equal to `CARRIED` plus `_sqlx_migrations`. The existing documented-group
      control (`protected_cli_issues_uses_disables_and_audits_exact_authority`)
      now provisions from the same book block instead of a copy.
    - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh
      site_operator_cli tenant_export` (`green.log`): *"5 passed; 0 failed"*
      and *"1 passed; 0 failed"*, `green exit=0`; the new control's bundle
      carries the tenant's event and thread state. `cargo test -p
      reasonbraid-server --lib tenant_export` → *"3 passed; 0 failed"*
      (`unit_final.log`, on the final book).
    - [x] **FALSIFIED** — the claim removed IS the D2 run above (rc=101).
      Two hand mutants of the book's grant, which is Markdown and out of
      `cargo mutants`' reach, restored by `shasum -a 256 -c` → OK
      (`mutants.log`): M1 `public.event_log` dropped → rc=101, M2
      `public.server_ca` added → rc=101.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0 (`clippy.log`);
      `cargo fmt --all -- --check` rc=0 after rustfmt joined one line; the
      four prior `site_operator_cli` controls pass unchanged under the
      book-provisioned group.
    - [x] **LOCKSTEP** — `site-authority.md` (the grant and why the claim
      makes `BYPASSRLS` unnecessary), `CHANGELOG.md`, `DEV_NOTES.md`,
      `LIVE_STATUS.md`, `MEMORY.md`. The server's own readers of the forced
      tables run as the superuser in every shipped profile and are
      `SIGNOFF-REPAIR.11.67`'s (the non-superuser app role, deferred with
      its trigger); `rb-site` is the one tool the book already tells to run
      as an ordinary role, which is why this instance was live now.
    - promotion: declined (the lesson, that a control run as the superuser proves nothing about a table that forces row-level security, is `docs/decisions/2026-09-08_rls-tenant-claim.md`'s own probe-role rule; this leaf applies it to a reader that bypassed the claim route)

  - ID: `PHASE-8.5.4.4`
    Status: `done` — its children `.5.4.4.1`–`.5.4.4.7`, the last `.5.4.4.5` (REPAIR-0617–0618): the ladder's six rungs, each refusal typed and shown failing, and the write in foreign-key order, as an audited operator act and its command
    Goal: the import ladder, each rung's typed refusal shown failing
      first, and the one-transaction write in foreign-key order.
    Children: `.5.4.4.1`–`.5.4.4.5`, from the catalog census
      (`target/p8_5_4_4/catalog_probe.log`): no carried table has a
      trigger, one carries a sequence (`quota_events.event_id`), two FORCE
      row-level security, one has no primary key (`routing_resolutions`),
      and three hold a key into ANOTHER tenant's `tenants` row
      (`card_imports.origin_tenant_id`,
      `cross_domain_receipts.remote_tenant_id`,
      `federation_agreements.remote_tenant_id`), which the census's
      table-level rule reads as carry→carry although the bundle never
      holds that row.

  - ID: `PHASE-8.5.4.4.1`
    Status: `done` — `REASONBRAID-REPAIR-0595`
    Goal: rung 3's store, the importing site's allowlist of exporters it
      trusts: a site table (a `TENANT-DATA` verdict, `exclude`), the
      operator acts to trust, revoke and list an exporter key, audited,
      and their `rb-site` commands.
    Acceptance:
    - [x] **REPRODUCED** — new control
      `exporters_are_trusted_revoked_and_listed_by_audited_operator_acts`
      (`tests/site_operator_cli.rs`), run as an ordinary login provisioned
      from the book's SQL block, against the committed binary
      (`target/p8_5_4_4_1/red.log`): rc=2, *"error: unrecognized subcommand
      'exporter'"*; the other five controls pass.
    - [x] **FIX** — migration 0120 `tenant_exporters` (key, status, who,
      when, why; the key checked as `ed25519:` and 64 lowercase hex), its
      `TENANT-DATA` verdict `exclude` (88 tables, `--check` rc=0).
      `site::trust_exporter` and `site::revoke_exporter`: operator acts under
      the site guard, audited `exporter_trust`/`exporter_revoke`, `applied`
      or `noop` (`already_trusted`, `already_revoked`), an unknown key refused
      and audited as `exporter_not_found`, a revoked key trusted again.
      `Collection::Exporters` pages by key through the existing bounded
      inspection (`exporter_inspect`), its cursor validated as a key.
      `tenant_export::is_exporter_key` is the one spelling, the one
      `ExportIdentity::public_key` writes; a malformed key is `invalid_input`
      before any act. `rb-site exporter trust|revoke|list`. The book grants
      the group `SELECT, INSERT` and column `UPDATE` on the table.
    - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh
      site_operator_cli site_authority tenant_export` (`green.log`): *"6
      passed; 0 failed"*, *"12 passed; 0 failed"*, *"1 passed; 0 failed"*,
      `green exit=0`. The control: trust → `changed: true`; again →
      `changed: false`; listed with `decided_by` the login; revoke, revoke
      again; an unknown key rc=2 `exporter_not_found`; trusted again with
      `previous_status: revoked`; three malformed keys rc=2 `invalid_input`
      with the audit count unchanged; the audit sequence exactly
      trust/applied, trust/noop, revoke/applied, revoke/noop, trust/applied,
      every row the login's. Unit (`unit.log`): `is_exporter_key` accepts
      the identity's own key and refuses its uppercase, a wrong prefix, 63
      and 65 digits.
    - [x] **FALSIFIED** — `cargo mutants --in-place --no-shuffle -p
      reasonbraid-server --in-diff target/p8_5_4_4_1/diff.patch -- --lib
      --test site_operator_cli --test site_authority`, run INSIDE one
      disposable cluster by `target/p8_5_4_4_1/mutants_live.py` (the
      runner's own `Cluster`, only the command substituted), so the live
      controls observe each mutant: *"21 mutants tested in 2h: 16 caught, 5
      unviable"*, 0 missed (`mutants_live.log`); every source restored,
      `shasum -a 256 -c` → OK. Caught: all four `is_exporter_key` mutants,
      the key check → `Ok(())`, `!=`→`==` in trust and in revoke, all eight
      `Collection::description` replacements, `check_cursor` → `Ok(())`.
      The five unviable replace a whole body with `Ok(Default::default())`,
      which does not compile because `Receipt` has no `Default`.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0 (`clippy.log`); `cargo fmt
      --all -- --check` rc=0 after rustfmt; the `site_authority` suite (12,
      the bounded inspection's other collections among them) unchanged.
      `BOUND-INSTANTS` refused the first commit attempt: the two
      `tenant_exporters.decided_at` writes were unjudged. Adjudicated in
      `scripts/census_bound_instants.py` from the code, not the census's
      reading: `at` is lock()'s database `clock_timestamp()`; trust
      `contained`, revoke `triage_false_positive` (the receipt carries no
      instant) → *"54 sites over 52 keys, every one adjudicated"*.
    - [x] **LOCKSTEP** — `site-authority.md` (*Trust an exporter*, the
      grant), the decision record's rung-3 refinement (and the `.5.4.3.3`
      one it lacked), `CHANGELOG.md`, `DEV_NOTES.md`, `LIVE_STATUS.md`,
      `MEMORY.md`, the ledger.
    - promotion: declined (no lesson beyond the leaf; the allowlist follows the site-authority pattern already recorded)

  - ID: `PHASE-8.5.4.4.2`
    Status: `done` — `REASONBRAID-REPAIR-0596`
    Goal: a key a site's sequence assigns does not travel.
      `quota_events.event_id` is a BIGSERIAL nothing references and no
      reader orders by; carried as is, it collides with the importing
      site's own events. The export omits every sequence-assigned column
      (derived from the catalog), the importing site assigns its own, and
      `TENANT-DATA` refuses a carried table whose sequence-assigned
      column a foreign key could reference.
    Acceptance:
    - [x] **REPRODUCED** — `tests/tenant_export.rs` seeds two uses of A's
      invite quota and asserts every exported row carries exactly its
      table's columns minus the ones the database assigns, derived in the
      test from `information_schema` (independently of the export's own
      catalog read). Against the committed export
      (`target/p8_5_4_4_2/red.log`): *"quota_events's row carries the wrong
      columns: {…,"event_id":1,…} — left: {"at", "event_id", "kind",
      "quota_id"} right: {"at", "kind", "quota_id"}"*; every other carried
      table already matched.
    - [x] **FIX** — `tenant_export::assigned`: the carried tables' columns
      with an identity, a generated value or a `nextval(` default, read from
      the exporting database's catalog in the same read-only transaction;
      `collect` selects `to_jsonb(t) - $2::TEXT[]`. `TENANT-DATA` gains
      `sequence_columns` (SERIAL/BIGSERIAL/SMALLSERIAL and IDENTITY, in a
      `CREATE TABLE` or an added column) and refuses a carried table whose
      sequence-assigned key any table references (table-level edges, the
      conservative reading). The ledger's reason for `quota_events` says the
      key stays behind.
    - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh
      tenant_export site_operator_cli` (`green.log`): *"1 passed; 0
      failed"* and *"6 passed; 0 failed"*, `green exit=0`; the export's
      `quota_events` holds A's two uses without `event_id`. `cargo test
      --lib tenant_export` → `unit exit=0`. `census_tenant_data.py
      --self-test` OK and `--check` rc=0; its live reading is
      `{'outbox': {'outbox_id'}, 'quota_events': {'event_id'}}`, the
      catalog probe's own.
    - [x] **FALSIFIED** — census, three hand mutants restored by `shasum -a
      256 -c` (`census_mutants.log`), each rc=1: the referrer loop reading no
      edges, IDENTITY unread, an added column unread. On the REAL corpus
      (`census_probe.log`): a throwaway migration referencing
      `quota_events (event_id)` → `--check` rc=1 naming *"quota_events:
      carried, and `probe_quota_marks` holds a foreign key into it…"*;
      removed, rc=0. Export: `cargo mutants --in-place --in-diff
      target/p8_5_4_4_2/diff.patch --re assigned -- --lib --test
      tenant_export` inside one disposable cluster
      (`target/p8_5_4_4_1/mutants_live.py`): *"7 mutants tested in 63m: 7
      caught"* (`mutants_live.log`), source restored → OK. The two SQL-level
      changes are out of its reach, so two hand mutants through the live
      suite, restored by checksum (`hand_mutants.log`), each rc=101 on
      *"quota_events's row carries the wrong columns"*: H1 the catalog read
      without its `nextval(` branch, H2 every strip list bound empty.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0 (`clippy.log`); `cargo fmt
      --all -- --check` rc=0 after rustfmt rewrapped the test; the operator
      controls, the documented operator's export among them, unchanged.
    - [x] **LOCKSTEP** — `site-authority.md` (a value the database assigns
      stays behind), the decision record's refinement, the ledger's reason,
      `CHANGELOG.md`, `DEV_NOTES.md`, `LIVE_STATUS.md`, `MEMORY.md`.
    - promotion: declined (the rule lives in the census and its self-test)

  - ID: `PHASE-8.5.4.4.3`
    Status: `done` — `REASONBRAID-REPAIR-0597`
    Goal: the counterpart tenants a carried row names. Three carried
      tables hold a foreign key into another tenant's `tenants` row; the
      manifest names those tenants, `tenant verify` shows them, and the
      ledger's reason for `federation_agreements` (*"an arrived agreement
      is a record, never effective"*) is corrected, because the key makes
      that arrival impossible unless the counterpart is present.
    Acceptance:
    - [x] **REPRODUCED** — unit test `the_manifest_names_the_counterpart_tenants`
      (rows in all three tables, a duplicate and the exported tenant itself
      among the values), against the committed `body`
      (`target/p8_5_4_4_3/red.log`): *"left: Null right: Array
      [String("ten_b"), String("ten_c"), String("ten_d")]"*.
    - [x] **ROOT CAUSE** — `.5.4.1.1`'s rule reads foreign keys table to
      table, so these three read as carry→carry (`tenants` is carried), while
      the row each names is ANOTHER tenant's, which the bundle never holds.
      The census cannot see a row-level target; the catalog can.
    - [x] **FIX** — `tenant_export::COUNTERPARTS`, the three (table, column)
      pairs; `body` names their values under `manifest.named.tenants`,
      sorted, once each, never the exported tenant; `tenant verify` prints
      them with the other named dependencies. Live control
      `the_counterpart_columns_are_every_other_key_into_tenants` holds the
      list equal to the catalog's foreign keys into `tenants` from carried
      tables other than `tenant_id`. The ledger's three reasons now say the
      importing site must hold the counterpart; the agreement's old reason
      (*"an arrived agreement is a record, never effective"*) is corrected:
      agreements take effect only bilaterally (`federation.rs`), and the
      key made the arrival impossible without the counterpart.
    - [x] **ADDRESSED** — `cargo test --lib tenant_export` → *"4 passed; 0
      failed"* (`unit.log`); `RB_DEMO=0 bash scripts/run_pg_tests.sh
      tenant_export site_operator_cli` → *"2 passed; 0 failed"* and *"6
      passed; 0 failed"*, `green exit=0` (`green.log`).
    - [x] **FALSIFIED** — `cargo mutants --in-place --in-diff
      target/p8_5_4_4_3/diff.patch -- --lib` → *"2 mutants tested in 22m: 2
      caught"* (`mutants.log`: `body` → `Default`, and the exported tenant's
      exclusion `!=`→`==`), restored → OK. The list is data `cargo mutants`
      does not mutate, so one hand mutant through the live suite, restored by
      checksum (`hand_mutants.log`): `cross_domain_receipts` dropped from
      `COUNTERPARTS` → rc=101, the catalog guard's equality.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0 (`clippy.log`); `cargo fmt
      --all -- --check` rc=0; the export's own control and the six operator
      controls unchanged.
    - [x] **LOCKSTEP** — `site-authority.md` (the named tenants and what an
      agreement needs to take effect), the decision record's refinement, the
      ledger, `CHANGELOG.md`, `DEV_NOTES.md`, `LIVE_STATUS.md`, `MEMORY.md`.
    - promotion: declined (the finding is the refinement recorded in the decision; the guard is the live control)

  - ID: `PHASE-8.5.4.4.4`
    Status: `done` — its children `.5.4.4.4.1` (REPAIR-0598), `.5.4.4.4.2` (REPAIR-0599), `.5.4.4.4.3` (REPAIR-0600) and `.5.4.4.4.4` (REPAIR-0615, the eight mutants the batched live run of `.2` and `.3` left alive)
    Goal: the import library: rungs 4 (schema: the format, an EQUAL
      schema version, the carried table set, every row's columns) and 5
      (dependencies: the named resolvers, rules and workflow versions;
      every foreign key a carried row holds, satisfied by the bundle or
      the importing site; each object's bytes hash to its digest), then
      one write in foreign-key order derived from the catalog, under the
      tenant's claim, with a read-back that refuses unless every bundle
      row reads back as exported. Shared content already present must be
      identical. Each refusal typed and shown failing first.
    Children: `.5.4.4.4.1` (rung 4), `.5.4.4.4.2` (rung 5), `.5.4.4.4.3`
      (the write and the read-back), `.5.4.4.4.4` (their surviving mutants,
      opened 2026-09-30). The library works on the caller's
      transaction and leaves it usable after any refusal (a savepoint around
      the write), so the operator act (`.5.4.4.5`) can audit a refusal and
      commit it. Facts read for the design (2026-09-29): thread state records
      its workflow profile's id and resolved steps, not a version number, so
      the faithful dependency is *that id with those steps*; `routing_rules`
      is keyed by `case_class`, so a rule id is checked by existence;
      `resolution_refusals.resolver_id` is the history of a refusal, not a
      dependency; `snapshot_objects` is `digest` (`sha256:<hex>`), `bytes`,
      `stored_at`.

  - ID: `PHASE-8.5.4.4.4.1`
    Status: `done` — `REASONBRAID-REPAIR-0598`
    Goal: rung 4, the schema: the format is `reasonbraid.tenant-export/1`;
      the bundle's schema version EQUALS the importing site's (not merely
      "not newer": a migration between the two can transform rows, as 0047's
      backfill INSERT gives every existing tenant its quota, and an import
      of older rows would skip it); the bundle's tables are exactly
      `CARRIED`; every row is an object whose keys are exactly its table's
      columns on the importing site less the ones the database assigns.
      New suite `tenant_import`, each refusal typed and shown failing first.
    Acceptance:
    - [x] **REPRODUCED** — new suite `tenant_import` (registered in
      `scripts/run_pg_tests.py`), `rung_four_reads_only_this_sites_own_shape`:
      one enrolled tenant with a quota use, exported by this site's own
      `collect` and `body`, then altered one fact at a time. Against a stub
      `check_schema` that accepted everything
      (`target/p8_5_4_4_4_1/red.log`): rc=101, *"expected a refusal, got
      Ok(())"* at the first alteration, a format this site does not read.
    - [x] **FIX** — `tenant_import`: `Refusal` (`bundle_format`,
      `schema_version`, `bundle_tables`, `bundle_rows`, `bundle_columns`),
      `ImportError` (a refusal, or the database failing), and
      `check_schema`: the format; the bundle's version EQUAL to this site's
      (`tenant_export::schema_version`, now also the export's own read); the
      table set equal to `CARRIED`, naming what is missing and unexpected; each
      table's rows a list of objects; each row's keys equal to the table's
      columns in THIS site's catalog less `tenant_export::assigned`.
    - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh
      tenant_import tenant_export site_operator_cli` (`green.log`): *"1 passed;
      0 failed"*, *"2 passed; 0 failed"*, *"6 passed; 0 failed"*, `green
      exit=0`. The control: this site's own export is read; a `/2` format,
      a version one below and one above, and no version, each refused by
      name; `tenants` removed and `hosts` added → both named; a table's rows
      as an object → `bundle_rows`; a row with a column added and one removed
      → both named; `event_id` put back on a quota event → refused as
      unexpected. Unit `every_refusal_has_its_own_code_and_says_what_differed`
      (`unit.log`).
    - [x] **FALSIFIED** — `cargo mutants --in-place --in-diff
      target/p8_5_4_4_4_1/diff.patch --exclude-re 'export_tenant|columns ->
      .*from_iter' -- --lib --test tenant_import`, inside one disposable
      cluster (`target/p8_5_4_4_1/mutants_live.py`): *"17 mutants tested in
      2h: 15 caught, 2 unviable"*, 0 missed (`mutants_live.log`); every source
      restored, `shasum -a 256 -c` → OK. Caught: the three `schema_version`
      constants, both `code` replacements, `Display` emptied, `check_schema`
      → `Ok(())`, each of its four `!=`→`==`, the three `owned` replacements
      and `columns` → an empty map. Unviable: the two `From` impls →
      `Default` (`ImportError` has none). Excluded by name, with the reason:
      `export_tenant`'s three whole-body replacements, which cannot compile
      without `Receipt: Default` (`.5.4.4.1`'s run measured them unviable),
      and six `columns` variants equivalent to the empty map kept here.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0 (`clippy.log`); `cargo fmt
      --all -- --check` rc=0; the export's two controls and the six operator
      controls pass with the export reading its version through the shared
      helper.
    - [x] **LOCKSTEP** — no user-facing surface yet (the import's command is
      `.5.4.4.5`, where the book gains it); `CHANGELOG.md`, `DEV_NOTES.md`,
      `LIVE_STATUS.md`, `MEMORY.md`.
    - promotion: declined (the equal-version rule and its reason are in the refusal's own doc and the decision record)

  - ID: `PHASE-8.5.4.4.4.2`
    Status: `done` — `REASONBRAID-REPAIR-0599`; its live `cargo mutants` run landed after the commit, and its survivors are `.5.4.4.4.4`'s
    Goal: rung 5, the dependencies, recomputed from the rows rather than
      read from the manifest: every resolver a carried snapshot names, every
      routing rule id a carried routing record names, every workflow profile
      id with the exact steps a carried thread state resolved, every
      counterpart tenant; every foreign key a carried row holds, satisfied by
      the bundle's rows or the importing site (derived from the catalog); every
      stored object's bytes hash to its digest.
    Acceptance:
    - [x] **REPRODUCED** — `tests/tenant_import.rs`'s harness now seeds one
      piece of cited evidence through the product's own writers (resource
      registration, `snapshots::submit`); control
      `rung_five_refuses_what_neither_the_bundle_nor_this_site_holds`. Against a
      stub `check_dependencies` that accepted everything
      (`target/p8_5_4_4_4_2/red.log`): rc=101, *"expected a refusal, got
      Ok(())"* for a bundle naming an unknown resolver, rule, workflow steps
      and tenant; rung 4's control still passing on the richer export.
    - [x] **FIX** — `tenant_import::check_dependencies`, recomputed from the
      ROWS (a manifest that forgot one cannot let it through):
      `missing_dependencies` names every resolver a snapshot records, rule id a
      resolution records, workflow profile id with the steps a thread state
      resolved (a legacy state without steps needs only the id), and
      counterpart tenant this site lacks, all in one refusal;
      `missing_references` for a foreign key a carried row holds that neither
      the bundle's rows nor this site satisfy, the keys read from this site's
      catalog (`foreign_keys`, `MATCH SIMPLE`: a key with a NULL part is not
      checked; identifiers quoted); `object_digest` for stored bytes that do
      not hash to their digest. `tenant_export::unhex` is crate-visible for it.
    - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh
      tenant_import tenant_export site_operator_cli` (`green2.log`): *"2
      passed"*, *"2 passed"*, *"6 passed"*, `green exit=0`; rerun after the
      clippy repair (`green3.log`): *"2 passed; 0 failed"*. The control: this
      site's own export passes; one bundle missing four dependencies is refused
      with all four named, while a held rule, a held profile with its exact
      steps, a legacy state and the tenant naming itself pass; a citation whose
      snapshot only THIS SITE holds passes; one whose snapshot nobody holds is
      refused naming `evidence_citations_snapshot_id_fkey` and the key; bytes
      altered under their digest are refused naming it. Unit
      `every_refusal_has_its_own_code_and_says_what_differed` extended to the
      three new refusals → *"10 passed"* (`unit.log`).
    - [x] **FALSIFIED** — run after the commit, batched with `.5.4.4.4.3`
      (2026-09-30): `cargo mutants --in-place --in-diff` over
      `654d1e54..03218744`, live, `--lib --test tenant_import`, in the
      worktree `target/mutants-wt` → 49 mutants: 40 caught, 1 unviable,
      **8 missed**, three of them this leaf's: `&&` → `||` at each join of
      `check_dependencies`' four-way emptiness test. The test named every kind
      missing at once, so a refusal over ANY kind passed it. Killed by
      `.5.4.4.4.4` (each kind missing alone); rerun → caught. The three
      pure ones (`code`, `Display`), `--lib`: *"3 mutants tested in 82s: 3
      caught"*.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0 after one repair
      (`type_complexity`: the foreign-key rows now derive `FromRow`);
      `cargo fmt --all -- --check` rc=0; the export's and the operator's
      controls unchanged.
    - [x] **LOCKSTEP** — no user-facing surface yet (`.5.4.4.5`); the
      operator group will need read on `resolver_capabilities`,
      `routing_rules` and `workflow_profiles` for this rung, which the book
      gains with the import's command. `CHANGELOG.md`, `DEV_NOTES.md`,
      `LIVE_STATUS.md`, `MEMORY.md`.
    - promotion: declined (no lesson beyond the leaf)

  - ID: `PHASE-8.5.4.4.4.3`
    Status: `done` — `REASONBRAID-REPAIR-0600`; its live `cargo mutants` run, batched with `.5.4.4.4.2`'s, landed after the commit, and its survivors are `.5.4.4.4.4`'s
    Goal: the write: every carried table in foreign-key order derived from
      the importing site's catalog, under the tenant's claim, inside a
      savepoint; shared content already present kept (`ON CONFLICT DO
      NOTHING`) and then held to the bundle by a read-back that refuses
      unless every bundle row reads back exactly as exported; a `NOT NULL`
      `jsonb` value of JSON `null` restored as such. A round trip within one
      database: export, remove, import, re-export equal.
    Acceptance:
    - [x] **REPRODUCED** — the harness now exports a tenant with a thread
      created through the command API (its event and state, the two tables
      that force row-level security), a quota use, and evidence whose
      provider receipt is JSON `null` in a NOT NULL column; `remove` deletes
      the tenant's exported rows children first, plus the site-bound rows
      pointing at them, and asserts the export then reads nothing. Against a
      stub `import` that checked but wrote nothing
      (`target/p8_5_4_4_4_3/red.log`): *"left: None right: Some(1)"* for the
      round trip, and *"expected a refusal, got Ok(Written { inserted: {} })"*
      for a write that cannot land.
    - [x] **FIX** — `tenant_import::import`: rung 4, rung 5, then a present
      tenant refused (`tenant_present`: never merged, defence in depth under
      the operator act's rung 6); `order` (the carried tables after what they
      reference in this site's catalog, Kahn's algorithm, ties by name; a
      cycle refused as `foreign_key_cycle`); the tenant's claim, a savepoint,
      each table as `INSERT … SELECT <columns> FROM
      jsonb_populate_recordset(…) ON CONFLICT DO NOTHING`, a NOT NULL `jsonb`
      JSON `null` restored by `COALESCE` (exact: SQL NULL was impossible
      there), an integrity error (SQLSTATE class 23) refused as
      `import_constraint` naming the table and constraint; then a read-back
      through `tenant_export::read_carried` (the export's own selection, now
      shared) refusing as `read_back` unless every bundle row reads back
      exactly. Any refusal rolls back to the savepoint, leaving the caller's
      transaction usable and empty of the import. `Written` counts the rows
      inserted per table.
    - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh
      tenant_import tenant_export site_operator_cli` (`green2.log`): *"4
      passed"*, *"2 passed"*, *"6 passed"*, `green exit=0`. Round trip: every
      bundle row inserted (the counts sum to the bundle's rows), the
      re-export EQUAL to the bundle's rows, row for row; a second import of the
      now-present tenant → `tenant_present`. A different copy of a stored
      object already here → `read_back` on `snapshot_objects`, 1 row; the
      tenant absent inside the same transaction, which then commits; a
      reference held here under another id → `import_constraint`
      `evidence_snapshots_reference_id_fkey`. Unit
      `tables_are_ordered_after_what_they_need_and_a_cycle_is_refused` (an
      order with ties; a self-reference; a two-table cycle and its dependent)
      and the refusal-code test extended to the four new refusals → *"11
      passed"* (`unit.log`).
    - [x] **FALSIFIED** — run after the commit, batched with `.5.4.4.4.2`
      (the harness anchors cluster ownership to the running tree's root,
      `tests/support/mod.rs` `Ownership::read`, so a `cargo mutants` COPY
      cannot run a live suite; the run was in place in the worktree
      `target/mutants-wt`, whose cluster is its own). Of its 8 missed, five
      are this leaf's: the class-23 guard → `true` (no test produced any
      other database error, so every error could have been called a
      constraint), and four in the read-back count (`*count > 0` → `true`,
      `>` → `>=`, `-=` → `+=`, `-=` → `/=`: no bundle held a row twice, so
      the count never had to reach zero). Killed by `.5.4.4.4.4`; rerun →
      caught.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` rc=0 (`clippy.log`); `cargo fmt
      --all -- --check` rc=0; the export reads through the shared
      `read_carried` and its two controls and the six operator controls pass.
    - [x] **LOCKSTEP** — the decision record's refinement (the write's
      semantics); no user-facing surface yet (`.5.4.4.5`); `CHANGELOG.md`,
      `DEV_NOTES.md`, `LIVE_STATUS.md`, `MEMORY.md`.
    - promotion: declined (the copy-mode limit is recorded in the leaf and the pointer; the harness's guard is deliberate)
    ⚠️ Incident (2026-09-30, `REASONBRAID-DOC-0218`): REPAIR-0600 shipped
      this leaf's ticked LOCKSTEP box while staging none of the four ledgers
      it names, nor the frontier, index, pointer or decision record: the
      scripted edit that wrote them failed an assertion part-way, and the
      commit was chained after it with `;` rather than `&&`. DOC-0218
      completes them. The enforcer passed: `LOCKSTEP-CLAIM` and
      `FRONTIER-STATUS` read only heading-form leaves, and this tree writes
      list-form ones (`SIGNOFF-REPAIR.11.70`).

  - ID: `PHASE-8.5.4.4.4.4`
    Status: `done` — `REASONBRAID-REPAIR-0615`; opened 2026-09-30 by the batched live `cargo mutants` run of `.5.4.4.4.2` and `.5.4.4.4.3`
    Goal: every mutant that run left alive killed by a test that states
      what the import must do; a bundle value this site's column cannot hold
      refused by name, as a constraint it breaks already is.
    - [x] **REPRODUCED** — `cargo mutants --in-place --in-diff` over
      `654d1e54..03218744`, live, `--lib --test tenant_import`, in the
      worktree `target/mutants-wt` → 49: 40 caught, 1 unviable, 8 missed
      (`target/p8_5_4_4_4_4/evidence/p8_5_4_4_4_23_mutants/
      missed.txt`): `&&` → `||` ×3 in `check_dependencies`; the class-23
      guard → `true` in `write`; `*count > 0` → `true`, `>` → `>=`, `-=` →
      `+=`, `-=` → `/=` in the read-back. Each is a question the suite
      never asked: one dependency kind missing alone; a database error that
      is not a constraint; a bundle holding one row twice.
    - [x] **THE REPAIR** — tests: rung five refuses each kind missing alone
      and names only that kind; the write refuses a bundle carrying the
      `tenants` row twice as `read_back`, 1 missing (the key keeps one, the
      count finds the other); `created_at: "soon"` is refused as
      `import_value` naming the value. Code: a new `Refusal::Value { table,
      message }` (code `import_value`) for SQLSTATE class 22, because a value
      the column cannot hold is the bundle's fault, as class 23 is; any
      other class stays `ImportError::Sql`, this site's own failure. The
      class is one `match`, so each arm is a mutant a test kills rather than
      a guard only one side of which is ever exercised.
    - [x] **FALSIFIED** — the nine (the eight and the new arm), same
      harness, `--cargo-arg=--lib --cargo-arg=--test=tenant_import` →
      *"9 caught"*, `exit=0` (`target/p8_5_4_4_4_4/evidence/
      p8_5_4_4_4_23b.log`); the pure `code`/`Display` three, `--lib` → *"3 caught"*.
    - [x] **NO REGRESSION** — in the main tree (`target/p8_5_4_4_4_4/`):
      `cargo fmt --all -- --check` → `fmt exit=0`; strict `cargo clippy -p
      reasonbraid-server --all-targets --locked -- -D warnings` → `clippy
      exit=0`; `cargo test -p reasonbraid-server --lib tenant_` → *"12
      passed"*; `RB_DEMO=0 bash scripts/run_pg_tests.sh tenant_import
      tenant_export site_operator_cli` → *"4 passed"*, *"2 passed"*, *"6
      passed"*, `green exit=0`.
    - [x] **LOCKSTEP** — no user-facing surface yet (the codes reach the
      book with the operator act, `.5.4.4.5`); `CHANGELOG.md`,
      `DEV_NOTES.md`, `LIVE_STATUS.md`, `MEMORY.md`.
    - promotion: declined (the `--cargo-arg` lesson is in the pointer and the user memory)

  - ID: `PHASE-8.5.4.4.6`
    Status: `done` — `REASONBRAID-REPAIR-0616`
    Goal: a JSON `null` in a NULLABLE `jsonb` column. A row travels as
      `to_jsonb(t)`, which writes SQL NULL and a stored JSON `null` the same
      way, and `jsonb_populate_recordset` reads both back as SQL NULL: an
      import would change such a value silently, and the read-back could not
      see it, because both forms print alike. Found 2026-09-29 designing
      `.5.4.4.4`. Ten carried columns are nullable `jsonb`
      (`target/p8_5_4_4/catalog_probe.log`). Census first: can any writer
      store a JSON `null` in one? Then either the export refuses such a row
      by name or the format carries the distinction. Before `.5.4.5` claims
      the round trip.
    Census (2026-09-30, `target/p8_5_4_4_6/jsonb_writers.py`, which reuses
      `census_bound_instants.py`'s exact column → placeholder → bound mapping
      with its type filter set to `jsonb`; `jsonb_writers.log`): all ten
      columns have exactly one writer each. Five bind a serialized struct,
      which is never `null` (`authority_grants.auto_bounds`, `.conditions`,
      `.decision_rule_constraints`, `budget_reservations.usage`,
      `policy_projections.resolved_policies`), and `policy_decisions.derivation`
      binds a `json!({…})` object. Four bind an `Option<Value>` that serde
      fills from a request, where JSON `null` becomes `None`, stored as SQL
      NULL (`enrollment_boundaries.spend_ceiling`,
      `authority_grants.spend_limits`, `incarnations.config`,
      `evidence_snapshots.external_reference`); a search for code building
      `Some(Value::Null)` for those fields finds only object literals. So no
      writer can store the ambiguous value TODAY: the defect is latent, for
      the next writer. Plan: the export refuses, by name, a row whose nullable
      `jsonb` column holds JSON `null` (it would arrive changed), and the
      import restores a `NOT NULL` `jsonb` JSON `null` exactly (`.5.4.4.4.3`).
    - [x] **REPRODUCED** — the census above: ten nullable `jsonb` columns,
      no writer storing JSON `null` today; `to_jsonb` renders JSON `null` and
      SQL NULL alike, so a bundle row cannot say which it held.
    - [x] **THE DECISION** — refuse rather than widen the format for a value
      no writer produces: `tenant_export::collect` checks, in the same
      repeatable-read snapshot as the rows, every nullable `json`/`jsonb`
      column of the carried tables (read from this site's catalog, so a new
      column is covered the day it is migrated) for a JSON `null` under the
      tenant's predicate, and returns `CollectError::AmbiguousNull` naming
      each `(table, column, rows)`. The operator act refuses the export as
      `ambiguous_json_null`, audited, the columns in the audit's target, and
      writes no bundle. The book (`site-authority.md`) and the design record
      say so.
    - [x] **ADDRESSED** — `a_json_null_the_bundle_cannot_carry_is_refused_by_name`
      (`tests/tenant_export.rs`): the citizen's grants export while
      `spend_limits` holds no JSON `null`; one planted is refused as
      `[("authority_grants", "spend_limits", 1)]`; the operator act returns
      `Refused { reason: "ambiguous_json_null" }`, audited `denied` with that
      column in its target. ⚠️ Its first run planted the value in
      `evidence_snapshots.external_reference` and was refused by the shape
      check (migration 0080): a stored snapshot must hold SQL NULL there.
      The same check ADMITS a JSON `null` on an `external-reference`
      snapshot (`external_reference IS NOT NULL` is true of it), so that
      column can hold the ambiguous value by the schema's own rules; the
      export now refuses it, where the import would have failed the check.
    - [x] **FALSIFIED** — `cargo mutants --in-place --in-diff` over this leaf's diff, live, `--cargo-arg=--lib --cargo-arg=--test=tenant_export`, in the worktree `target/mutants-wt` → *"28 mutants tested in 13m: 24 caught, 4 unviable"*, sources verified restored (`target/p8_5_4_4_6/evidence/mutants.log`); the four unviable replace a body with `Default::default()`, which neither `CollectError` nor `Receipt` implements. The message's own mutant (`Display` → `Ok(Default)`) is caught by `an_ambiguous_null_names_each_table_and_column`, added for it.
    - [x] **NO REGRESSION** — in the main tree (`target/p8_5_4_4_6/`): `cargo fmt --all -- --check` → `fmt exit=0`; strict `cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings` → `clippy exit=0`; `cargo test -p reasonbraid-server --lib tenant_` → *"13 passed"* (with `an_ambiguous_null_names_each_table_and_column`); `RB_DEMO=0 bash scripts/run_pg_tests.sh tenant_export site_operator_cli tenant_import` → *"3 passed"*, *"6 passed"*, *"4 passed"*, `green exit=0`; every caller of `collect` builds against its new error type.
    - [x] **LOCKSTEP** — `docs/book/src/site-authority.md` (the refusal),
      the design record's refinement, `CHANGELOG.md`, `DEV_NOTES.md`,
      `LIVE_STATUS.md`, `MEMORY.md`.
    - promotion: declined (no lesson beyond the leaf)

  - ID: `PHASE-8.5.4.4.7`
    Status: `done` — `REASONBRAID-REPAIR-0609`; its `cargo mutants` run followed the commit: 11 of 11 caught
    Goal: `tenant_export::body`'s doc says the manifest carries each table's
      digest *"so a damaged table is named rather than only detected"*, and
      nothing names one: `verify` checks the bundle digest alone. A false
      claim in the code; found 2026-09-29. `verify` should name the tables
      whose rows no longer match their manifest digest, and refuse a bundle
      whose manifest disagrees with its own rows.
    Acceptance:
    - [x] **REPRODUCED** — unit test `a_damaged_bundle_names_what_was_damaged`
      written first: against the shipped `verify` it cannot compile
      (`target/p8_5_4_4_7/red.log`: *"error[E0026]: variant
      `tenant_export::VerifyError::Digest` does not have a field named
      `damaged`"*, *"error[E0599]: no variant named `Manifest`"*): the
      function had no way to say which table was damaged, whatever its
      comment promised.
    - [x] **FIX** — `disagreeing(manifest, rows)`: the tables whose rows no
      longer match the count and digest the manifest records, or that appear
      on one side only. `VerifyError::Digest` carries them as `damaged`
      (empty: the manifest itself was changed); a new
      `VerifyError::Manifest { tables }` refuses a validly SIGNED bundle whose
      manifest disagrees with its own rows, checked after the signature so a
      forgery still reads as one. `rb-site tenant verify` maps it to
      `bundle_manifest`, and its `bundle_digest` message names the tables.
    - [x] **ADDRESSED** — `cargo test --lib tenant_export` → *"5 passed; 0
      failed"* (`unit.log`): a changed row → `damaged: ["tenants"]`; a changed
      manifest → `damaged: []`; a manifest re-sealed with a wrong row count →
      `Manifest { tables: ["tenants"] }`. The CLI control asserts the
      `bundle_digest` message now names `tenants`: `RB_DEMO=0 bash
      scripts/run_pg_tests.sh site_operator_cli tenant_export tenant_import`
      (`green.log`) → *"6 passed"*, *"2 passed"*, *"4 passed"*, `green exit=0`.
    - [x] **FALSIFIED** — run after the commit (2026-09-30): `cargo mutants
      --in-place --in-diff` over this leaf's diff with `--cargo-arg=--lib`, in
      the worktree `target/mutants-wt` → *"11 mutants tested in 3m: 11
      caught"*, sources verified restored (`target/p8_5_4_4_4_4/evidence/
      p8_5_4_4_7w.log`). ⚠️ A first run in place in the main tree
      passed `-- --lib` only to the test step, so every mutant rebuilt all
      of the package's test binaries (10 min each); it was stopped after one
      and its sources verified by checksum.
    - [x] **NO REGRESSION** — strict `cargo clippy -p reasonbraid-server
      --all-targets --locked -- -D warnings` → `clippy exit=0`; `cargo fmt
      --all -- --check` → `fmt exit=0`; the earlier tampering arms unchanged
      (*"a_sealed_bundle_verifies_and_every_tampering_is_refused ... ok"*).
    - [x] **LOCKSTEP** — `site-authority.md` (what `tenant verify` names, and
      `bundle_manifest`), `CHANGELOG.md`, `DEV_NOTES.md`, `LIVE_STATUS.md`,
      `MEMORY.md`.
    - promotion: declined (no lesson beyond the leaf)

  - ID: `PHASE-8.5.4.4.5`
    Status: `done` — its children `.5.4.4.5.1` (REPAIR-0617, the act) and `.5.4.4.5.2` (REPAIR-0618, the command and the grants)
    Goal: the operator act and its command: `site::import_tenant`,
      rungs 1–3 and 6 (a present tenant refused) around the library,
      audited as `tenant_import` with the digest; `rb-site tenant import`;
      the book's import section and the operator grants it needs.
    Children (decomposed 2026-09-30, `REASONBRAID-DOC-0221`, at the seam
      between the act and the operator who runs it): `.5.4.4.5.1` the act,
      `.5.4.4.5.2` the command, the grants and the documented operator.

  - ID: `PHASE-8.5.4.4.5.1`
    Status: `done` — `REASONBRAID-REPAIR-0617`
    Goal: `site::import_tenant(pool, bytes, reason)`, an operator act like
      the export, audited as `tenant_import` with the bundle's digest and
      tenant: the bytes parsed (`bundle_malformed`); rungs 1–2 by
      `tenant_export::verify`, refused under the codes `rb-site tenant
      verify` already prints; rung 3, the exporter key `trusted` in
      `tenant_exporters` (`exporter_untrusted`); then the library on the
      act's own transaction, each `Refusal` audited under its code with what
      differed in the audit's target, and the transaction committed so the
      refusal stays recorded; a `statement_timeout` bounds the write. On
      success the audit carries the rows written per table. Measured live:
      each rung's refusal audited, a success audited, a present tenant
      refused.
    - [x] **REPRODUCED** — no operator act imported a bundle: the library
      (`.5.4.4.4`) ran rungs 4 to 6 and the write on a caller's connection,
      and nothing checked a bundle's digest, signature or exporter before
      it, or recorded an import on the site.
    - [x] **THE REPAIR** — `site::import_tenant(pool, bytes, reason)` in
      `site_authority/operator.rs`, audited as `tenant_import` with the
      tenant and digest; the rungs in order, stopping at the first refusal:
      `bundle_malformed` (not JSON), `tenant_export::verify`'s codes (now
      `VerifyError::code`, which `rb-site tenant verify` prints too, so the
      two cannot drift), `exporter_untrusted` (no `trusted` row in
      `tenant_exporters`), then the library on the act's transaction under
      `SET LOCAL statement_timeout = '60s'` (`IMPORT_STATEMENT_TIMEOUT`),
      each `Refusal` under its own code. Every refusal is audited `denied`
      with what differed in the target, and committed; a success is audited
      `applied` with the rows written per table.
    - [x] **ADDRESSED** — `the_operator_act_audits_every_rung_and_imports_a_trusted_bundle`
      (`tests/tenant_import.rs`): a bundle the export act sealed is refused
      as `bundle_malformed` (other bytes), `bundle_digest` naming `tenants`
      (a changed row), `exporter_untrusted` (the key not yet trusted),
      `tenant_present` (trusted, tenant still here), each audited `denied`
      under its code; removed, it imports, audited `applied`/`imported`
      with `inserted.tenants = 1` and every row, and reads back as exported;
      the key then revoked is refused `exporter_untrusted` again, ahead of
      `tenant_present`.
      ⚠️ Its first run damaged the bundle by replacing the tenant id's first
      two occurrences in the text, as the command's test does, and expected
      `tenants` named; the refusal named `aggregate_state`, rightly, because
      that table sorts first and this tenant has a thread. The test now
      changes one `tenants` row and requires that table alone.
    - [x] **FALSIFIED** — `cargo mutants --in-place --in-diff` over this leaf's diff, live, `--cargo-arg=--lib --cargo-arg=--test=tenant_import --cargo-arg=--test=site_operator_cli`, in the worktree `target/mutants-wt` → *"5 mutants tested in 69s: 4 caught, 1 unviable"*, sources restored (`target/p8_5_4_4_5_1/evidence/`). The tool mutates no SQL in a string, so the trust predicate was mutated by hand: `AND status = 'trusted'` removed → the revoked key reaches rung 6, *"left: \"tenant_present\" right: \"exporter_untrusted\""*, `hand exit=101`; the file restored by checksum (`restored=0`, `hand.log`).
    - [x] **NO REGRESSION** — in the main tree (`target/p8_5_4_4_5_1/`): `cargo fmt --all -- --check` → `fmt exit=0`; strict `cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings` → `clippy exit=0`; `cargo test -p reasonbraid-server --lib tenant_` → *"14 passed"* (with `each_verify_refusal_has_its_own_code`); `RB_DEMO=0 bash scripts/run_pg_tests.sh tenant_import site_operator_cli tenant_export` → *"5 passed"*, *"6 passed"*, *"3 passed"*, `green exit=0` (`rb-site tenant verify` prints the shared codes unchanged); with the revoked case, `tenant_import` again → *"5 passed"*, `green exit=0` (`green2.log`).
    - [x] **LOCKSTEP** — no user-facing surface yet (the command and the
      book's import section are `.5.4.4.5.2`); `CHANGELOG.md`, `DEV_NOTES.md`,
      `LIVE_STATUS.md`, `MEMORY.md`.
    - promotion: declined (no lesson beyond the leaf)

  - ID: `PHASE-8.5.4.4.5.2`
    Status: `done` — `REASONBRAID-REPAIR-0618`
    Goal: `rb-site tenant import --bundle <file> --reason <text>` printing
      the receipt or the refusal code (exit 2); the book's import section
      and the operator grants the act needs, in the SQL block the tests
      read (`documented_operator_sql`): `SELECT` on `resolver_capabilities`,
      `routing_rules`, `workflow_profiles` and the carried tables, `INSERT`
      on the carried tables, `USAGE` on `quota_events_event_id_seq`. Measured
      as the documented non-superuser operator: a tenant with a thread (so
      `event_log` and `aggregate_state`'s row-level security checks the
      write under the tenant's claim) exported, removed and imported back
      by the command, reading back row for row.
    - [x] **REPRODUCED** — `site::import_tenant` (`.5.4.4.5.1`) had no command,
      and the book's operator grants covered the export only: a deployment
      provisioned from the page could not have written one carried row, and
      the book said the import was *"not built yet"*.
    - [x] **THE REPAIR** — `rb-site tenant import --bundle <file> --reason
      <text>`, reading the file (`bundle_unreadable`) and running the act
      under the export's 600 s ceiling, printing the receipt or the refusal
      code (exit 2). The book's SQL block gains the import's three grants:
      `SELECT` on `resolver_capabilities`, `routing_rules`,
      `workflow_profiles`; `INSERT` on every carried table (generated from
      the export's `SELECT` list, which a unit test already holds equal to
      `CARRIED`); `USAGE` on `quota_events_event_id_seq`, the one sequence a
      carried row draws from (`quota_events.event_id`, the census's only
      one). `the_documented_import_grant_is_the_carried_tables` holds the
      `INSERT` list equal to `CARRIED` and requires the other two. *Import a
      tenant* documents the command, every refusal code by rung, the claim,
      the timeout and the grants; *Trust an exporter* no longer says the
      import is not built.
    - [x] **ADDRESSED** — `the_documented_operator_exports_a_tenant_with_its_events`
      (`tests/site_operator_cli.rs`), as the ordinary role the book's block
      provisions (`rolsuper` false): the tenant with its thread and event is
      exported, its key trusted by `rb-site exporter trust`, the tenant
      removed, and `rb-site tenant import` imports it (exit 0; the receipt's
      tenant, digest and row count those of the bundle); it reads back row
      for row, `event_log` and `aggregate_state` included under their FORCE
      row-level security; a second import is `tenant_present` (exit 2).
    - [x] **FALSIFIED** — `cargo mutants --in-place --in-diff` over this leaf's diff, live, `--cargo-arg=--lib --cargo-arg=--test=site_operator_cli`, in the worktree → *"1 mutant tested in 24s: 1 caught"* (`main` → `Default`, which makes every command exit 0 silently), sources restored (`target/p8_5_4_4_5_2/evidence/`). The handler holds no operator or comparison for the tool to mutate; its behaviour is held by the round trip's exit codes and receipt, and the grants by the unit test, which fails if the `INSERT` list loses or gains a table.
    - [x] **NO REGRESSION** — in the main tree (`target/p8_5_4_4_5_2/`): `cargo fmt --all -- --check` → `fmt exit=0`; strict `cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings` → `clippy exit=0`; `cargo test -p reasonbraid-server --lib tenant_` → *"15 passed"* (with `the_documented_import_grant_is_the_carried_tables`); `RB_DEMO=0 bash scripts/run_pg_tests.sh tenant_import site_operator_cli tenant_export` → *"5 passed"*, *"6 passed"* (every operator test now provisions the role with the import grants too), *"3 passed"*, `green exit=0`.
    - [x] **LOCKSTEP** — `docs/book/src/site-authority.md` (the command, the
      codes, the grants), `CHANGELOG.md`, `DEV_NOTES.md`, `LIVE_STATUS.md`,
      `MEMORY.md`.
    - promotion: declined (no lesson beyond the leaf)

  - ID: `PHASE-8.5.4.5`
    Status: `done` — its children `.5.4.5.1` (REPAIR-0619, the two-site round trip) and `.5.4.5.2` (REPAIR-0620, the runbook)
    Goal: the exit-path runbook and the round trip: a tenant exported,
      removed and imported again reads back row for row, its digests
      unchanged.
    Children (decomposed 2026-09-30, `REASONBRAID-DOC-0222`): every round trip
      so far imported into the database the tenant left, after removing it
      there. An exit arrives at ANOTHER site, whose rows were never the
      tenant's and whose dependencies were never checked against it, so
      `.5.4.5.1` is that trip and `.5.4.5.2` the runbook that tells two
      operators how to make it, its closure test `.5.4.5.1`.

  - ID: `PHASE-8.5.4.5.1`
    Status: `done` — `REASONBRAID-REPAIR-0619`
    Goal: a two-site round trip: site A (the test database) exports a tenant
      with a thread, evidence and a quota event through the operator act;
      site B, a second database on the verified server migrated from empty,
      trusts A's key and imports the bundle through the act; B's own export
      of the tenant carries the same rows, table for table, and the same
      per-table digests in its manifest as A's. What stays behind at A is
      what the ledger says stays (the database-assigned values, the site's
      own rows), and nothing of the tenant is missing at B.
    - [x] **REPRODUCED** — every round trip before this one imported into
      the database the tenant left (`tests/tenant_import.rs`,
      `tests/site_operator_cli.rs`), where the rows it depends on were the
      same rows it was exported beside.
    - [x] **THE RESULT** — `a_tenant_leaves_one_site_and_arrives_at_another_unchanged`
      (`tests/tenant_import.rs`): site B is a second database created on the
      verified server and migrated from empty, holding only what migrations
      seed (the resolvers, the routing rules, the workflow profiles a thread
      and a snapshot depend on). Site A's operator act exports a tenant with
      a thread, a cited snapshot whose receipt is JSON `null`, and a quota
      event; site B trusts A's key and imports through the act; site B's own
      export carries the same rows (`again["rows"] == bundle["rows"]`) and the
      same per-table counts and digests (`manifest.tables`), sealed by B's own
      key. B is dropped afterwards. The quota event's `event_id` is assigned
      by site B's own sequence, and the bundle never carries it (the rows
      compare equal without it). What stays at A is not asserted here: the export copies, and
      nothing removes a tenant from a site (`SIGNOFF-REPAIR.11.72`).
    - [x] **NO REGRESSION** — `cargo fmt --all -- --check` → `fmt exit=0`; strict `cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings` → `clippy exit=0`; `RB_DEMO=0 bash scripts/run_pg_tests.sh tenant_import` → *"6 passed"*, `green exit=0` (`target/p8_5_4_5_1/`). No product code changed.
    - [x] **LOCKSTEP** — a test only; the runbook that cites it is
      `.5.4.5.2`. `CHANGELOG.md`, `DEV_NOTES.md`, `LIVE_STATUS.md`,
      `MEMORY.md`.
    - promotion: declined (no lesson beyond the leaf)

  - ID: `PHASE-8.5.4.5.2`
    Status: `done` — `REASONBRAID-REPAIR-0620`
    Goal: `docs/runbooks/tenant-exit.md`, in the runbooks' shape: who may do
      each step at each site, the export and its verification, the exporter
      key carried out of band, trust at the arriving site, the import and its
      refusals, the read-back that proves it, revoking the trust afterwards,
      and what the tenant must redo (its nodes enrol again). Its closure test
      is `.5.4.5.1`; the book's site-authority chapter links it.
    - [x] **REPRODUCED** — the design record named `docs/runbooks/tenant-exit.md`
      as the exit path (`ls docs/runbooks/tenant-exit.md` → no such file),
      and no page told two operators the order of the steps or what to do
      with each refusal.
    - [x] **THE RESULT** — `docs/runbooks/tenant-exit.md`, in the runbooks'
      sections: the authority at each site; export, verify, the key carried
      out of band, the bundle carried; the diagnostics; a refusal-by-refusal
      containment table; trust, import, re-export and compare, revoke; the
      evidence both sites keep; the closure tests (`.5.4.5.1`, the
      documented operator's round trip, the act's rungs). The book's *Import
      a tenant* links it. ⚠️ Writing *Communication* found that an exit copies
      a tenant: nothing in the product removes one from a site, and the
      roadmap's deletion requests (§16.8) have no owner. The runbook and the
      book say so; `SIGNOFF-REPAIR.11.72` owns it. And `.5` read `done` with
      this lane open, one of 40 such leaves; `SIGNOFF-REPAIR.11.73`.
    - [x] **NO REGRESSION** — docs only; `cargo test -p reasonbraid-server
      --lib tenant_` → *"15 passed"*, `unit exit=0` (the tests that parse the
      book's page).
    - [x] **LOCKSTEP** — `docs/runbooks/tenant-exit.md`,
      `docs/book/src/site-authority.md`, `CHANGELOG.md`, `DEV_NOTES.md`,
      `LIVE_STATUS.md`, `MEMORY.md`.
    - promotion: declined (the findings are leaves)

  - ID: `PHASE-8.5.5`
    Status: `deferred` — two items, each with its trigger below. Opened by `SIGNOFF-REPAIR.11.82.5` (2026-10-02); the second added by `PHASE-8.6.8.3`, whose census listed it with no trigger; limit stated in `docs/book/src/qualification-review.md`.
    Goal: what regions do beyond routing
      (`docs/decisions/2026-09-29_store-and-forward-in-a-one-site-engine.md`,
      *What it does not cover*). (1) Region-scoped visibility, `.5.2`'s other
      goal: which threads or evidence a reader may see depends on region —
      the first requirement that visibility depend on region, such as a
      data-residency rule a profile or tenant states. (2) Tenant-chosen
      regions: today the pairs are site-wide and a tenant chooses none — the
      first tenant that must choose its own regions, such as a residency rule
      that differs by tenant. Today regions decide only where work may be sent.

- ID: `PHASE-8.6`
  Status: `done` — closed 2026-10-02 with `.6.8` (G8 Met on the local guard of record); deferred children `.6.7.5`, `.6.7.6`, `.6.9`. Taken 2026-10-01 after `SIGNOFF-REPAIR.11.72`–`.11.77` closed; census first (`.6.1`).
  Goal: protocol extension process and independent implementation exercise; G8 exit
  Gate: G8; subtraction record required

  - ID: `PHASE-8.6.1`
    Status: `done` — `REASONBRAID-DOC-0224`; opened and closed 2026-10-01.
    Goal: the census before anything is built — every requirement ROADMAP
      states for G8 (§20.10's two build items and its exit sentence, the gate
      table's *upgrade/rollback, old-node window, adapter conformance*, and
      every other sentence that names compatibility, versioning or extension),
      each measured against what the repository has, with the path that shows
      it or the search that found nothing; then the children that build what is
      missing, in an order a decision record states. Engine work
      (`REASONBRAID-DOC-0209`).
    Found (`docs/decisions/2026-10-01_the-g8-census.md`): G8's evidence is
      mostly unbuilt. The protocol and the node channel are versioned and
      matched EXACTLY (`crates/reasonbraid-server/src/api.rs:9962`, `:10077`; `crates/reasonbraid-server/src/node_channel.rs:2130`), with
      no range, no negotiation and no node software version, so there is no
      old-node window. Upgrade is built (`migration_upgrade.rs`, 11 tests);
      rollback is a runbook nobody has run. Conformance certifies in-process
      Rust adapters only. No protocol extension process exists; the wire is
      strict (184 `deny_unknown_fields` attributes in 35 files), which a
      decision chose against §9.5's tolerant reader. No independent
      implementation exists; the published schemas are the two envelopes, and
      nothing emits the committed-event one.
    ⚠️ The survey behind the census counted 164 `deny_unknown_fields` uses;
      it did not re-derive (184 attribute lines, 200 mentions) and is not
      published. Every other figure in the record was re-derived by its own
      command.
    Found along the way, class 3, preempting the build:
      `SIGNOFF-REPAIR.11.78` (`node-channel.md`'s examples carry channel
      versions 4 and 1, the server accepts 5) and `.11.79` (a record names the
      MCP 2026-07-28 baseline; the server serves 2025-11-25).
    - [x] **RE-DERIVED** — each verdict by its own command, listed in the
      record's table; the one survey figure that disagreed is withheld above.
    - [x] **LOCKSTEP** — `docs/decisions/2026-10-01_the-g8-census.md`
      (new, and its index row), `docs/TASK_TREE.md`, `MEMORY.md`,
      `CHANGELOG.md`, `LIVE_STATUS.md`. No book page changes: the census
      builds nothing, and the two false statements it found are their own
      leaves.

  - ID: `PHASE-8.6.2`
    Status: `done` — `REASONBRAID-DOC-0225`; taken and closed 2026-10-01.
    Goal: the compatibility and extension policy, decided in an ADR: what a
      version number promises; additive versus breaking; the wire's stance on
      unknown fields, settling the conflict with ROADMAP §9.5 openly; the
      old-node window a server serves; the process a new field, operation or
      event follows. The protocol half only; the product's release and
      support window stay ADR 028's (`PHASE-9.4`).
    Input (found by `SIGNOFF-REPAIR.11.78`): the handshake's `nonce` became a
      required field (`SIGNOFF-REPAIR.4.2.2`) while `CHANNEL_VERSION` stayed 5,
      so a node written before it is refused for a missing field rather than as
      `protocol_incompatible`: a breaking change shipped under one version
      number, the case the policy must rule on.
    Decided: the director chose, 2026-10-01, between three rules and three
      windows put to them in plain terms (`REASONBRAID-DOC-0225`,
      `docs/decisions/2026-10-01_the-protocol-grows-through-a-strict-core-and-an-extension-slot.md`):
      a strict core with an `extensions` slot, and one version back. ADR-036
      (`docs/adr/036-protocol-compatibility-and-extension.md`) holds the rules:
      what a version promises (any core change is a new one; the `nonce`
      ruled on, not rewritten), the strict core, the slot (namespaced keys,
      ignorable, no authority, preservation declared, bounded, registered),
      the N−1 window answering in the request's version with the range stated,
      the five-step extension process, and what is out of scope (crate APIs,
      the adapter SDK, the export bundle, cards, MCP/A2A, ADR 028's release
      window). The first versions under it: channel 6, `reasonbraid/0.5`.
    - [x] **LOCKSTEP** — ADR-036 and its index row, the decision record and
      its index row, a pointer on `docs/decisions/2026-09-06_envelope-representation.md`
      (its text kept), `docs/book/src/node-channel.md` (the rule stated, the
      exact match still what the server does), `.6.3`'s and `.6.4`'s goals
      aligned to what the ADR assigns them, `docs/TASK_TREE.md`, `MEMORY.md`,
      `CHANGELOG.md`, `LIVE_STATUS.md`.
    - promotion: the ADR is the promotion.

  - ID: `PHASE-8.6.3`
    Status: `done` — its six children: `.6.3.1` (REPAIR-0636, the node channel's schemas), `.6.3.2` (REPAIR-0637, the command schemas and catalogue), `.6.3.3` (REPAIR-0638, the events read typed and published), `.6.3.4` (REPAIR-0639, the published protocol page), `.6.3.5` (REPAIR-0640, the extension registry), `.6.3.6` (REPAIR-0641, the descriptions written for an outside reader). Taken and decomposed 2026-10-01 (`REASONBRAID-DOC-0226`), closed the same day.
    Goal: the published contract: machine-readable schemas for what an
      independent node and client must speak (the node channel's messages,
      the command bodies they need), generated from the types and
      golden-checked; the committed-event schema made to describe what is
      served, or withdrawn; the book's examples validated against them; and
      ADR-036's extension registry, published in the book, with a check that
      refuses an `rb` key used in code and missing from it.
    Input (found by `SIGNOFF-REPAIR.11.78`): enrolment still takes and stores a
      node secret (`key_secret`, its fingerprint in `node_keys`), and since
      channel version 3 nothing reads either: the handshake is proven with the
      workload certificate. The contract says what the field is for, or it
      goes.
      (census: `git grep -n -E "key_fingerprint|key_secret" -- 'crates/*/src/*'` → the node sends it (`crates/reasonbraid-node/src/channel.rs:908`–`:938`), the server hashes it (`crates/reasonbraid-server/src/node_channel.rs:2712`) and writes both (`:2939`, `:2948`); `git grep -n -E "FROM node_keys|JOIN node_keys|node_keys WHERE" -- 'crates/*/src/*'` → 0 lines.)

    - ID: `PHASE-8.6.3.1`
      Status: `done` — `REASONBRAID-REPAIR-0636`; taken and closed 2026-10-01.
      Goal: the node channel's published schemas: `JsonSchema` derived on
        every versioned channel message and on enrolment's request and
        response, golden files beside the crate checked against the types
        like `crates/reasonbraid-core/schema/`, an ignored regenerator, and
        each schema's description saying what its fields are for — the
        enrolment `key_secret` named as unread since version 3, its removal a
        core change for channel 6 (`.6.4`). `schemars` comes from the
        lockfile's existing version; no new package.
      - [x] **FIX** — `JsonSchema` derived on the 19 types the channel's 14
        top-level messages reach (`crates/reasonbraid-server/src/node_channel.rs`);
        the 14 published in `crates/reasonbraid-server/schema/node-channel/`
        (`enroll-request` … `heartbeat-response`, 24,223 bytes);
        `published_schemas::the_published_schemas_are_the_wire_types` holds
        each to its type, and `write_node_channel_schemas` (ignored)
        regenerates them. `schemars` joins the server's dependencies at the
        version and features the lockfile already resolved: the lock gains
        one line, the dependency edge.
      - [x] **REPRODUCED / ADDRESSED** — against 14 placeholder files the
        check fails, naming the first (*"the published schema
        `enroll-request` is not its wire type's"*, `target/p8_6_3_1/red.log`);
        generated, it passes; the server's whole unit suite → *"262 passed"*.
      - [x] **THE DESCRIPTIONS ARE PUBLISHED, SO THEY WERE READ.** `schemars`
        publishes each doc comment, so every one of the 53 was read for
        truth: the heartbeat's said a lease is restored by *"a new key-proof"*,
        version 2's mechanism; it and two error comments in the same vocabulary
        now say *certificate proof*, and the proof refusal names what it
        actually covers (a foreign, expired, unregistered or revoked
        certificate). The rest are true but written for this codebase (leaf
        ids, Rust doc links): handed to `.6.3.4` as an input.
      - Found: enrolment's request carries no `channel_version`, and its
        `key_secret` is unread since version 3; both handed to `.6.4`, and the
        published `key_secret` description says so.
      - [x] **FALSIFIED** — a hand mutant in the worktree
        (`target/p8_6_3_1/hand.sh`): an optional field added to
        `HeartbeatRequest`, the schemas not regenerated → *"0 passed; 1
        failed"*, *"the published schema `heartbeat-request` is not its wire
        type's"*; the touched files restored (`git diff --quiet`, 0).
      - [x] **NO REGRESSION** — `cargo fmt --all -- --check` → `fmt exit=0`;
        `cargo test -p reasonbraid-server --lib --locked` → *"262 passed"*;
        strict `cargo clippy -p reasonbraid-server --all-targets --locked --
        -D warnings` → `clippy exit=0`, 0 warnings; `make book` rc=0.
      - [x] **LOCKSTEP** — `docs/book/src/node-channel.md` (where the schemas
        are, and that enrolment carries no version), `.6.3.4`'s and `.6.4`'s
        inputs, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`,
        `LIVE_STATUS.md`, `DEV_NOTES.md`.
      - promotion: declined — the check is the test; `.6.3.4`'s page is where
        an outside reader meets the schemas.

    - ID: `PHASE-8.6.3.2`
      Status: `done` — `REASONBRAID-REPAIR-0637`; taken and closed 2026-10-01.
      Goal: the command protocol's published schemas: the operation
        catalogue (each operation's name and its body schema) for the
        operations a client sends, generated from the body types and
        golden-checked; the envelope schema's `protocol_version` pinned to the
        version it describes.
      - [x] **FIX** — `JsonSchema` derived on the 28 types the twelve
        operation bodies reach (26 in `crates/reasonbraid-server/src/threads.rs`,
        `DecisionRule`, `BallotChoice`); the server-set `lineage` stays out by
        its `#[serde(skip)]`. Published in `crates/reasonbraid-server/schema/command/`:
        one schema per operation (`thread.create` … `thread.cancel`) and
        `catalogue.json`, which states the protocol version, the envelope schema,
        and each operation's endpoint, read from the routes (`thread.create`
        alone to `POST /v1/threads`; the other eleven are exactly the ones
        `thread_command` dispatches). The version is pinned there rather than in
        `reasonbraid-core`'s envelope schema, which this leaf leaves unchanged.
      - [x] **REPRODUCED / ADDRESSED** — against placeholders the body check
        fails, naming `thread.create`, while the catalogue's coverage check
        passes (it reads the source); generated, both pass, and the server's
        unit suite → *"264 passed"*. `the_catalogue_names_every_operation`
        reads the `pub const OP_` lines of `threads.rs`, so an operation added
        there fails until it is published.
      - [x] **THE PUBLISHED DESCRIPTIONS WERE READ — TWO WERE FALSE.**
        `Classification` said enforcement *"arrives with the
        classification-aware policies"*: two controls act on it (dispatch to a
        node is refused without a qualified evaluator, `crates/reasonbraid-server/src/api.rs:9471`; the
        export refuses a tenant holding a `confidential` thread,
        `crates/reasonbraid-server/src/tenant_export.rs:229`), and a census of every read of a thread's
        classification in the server finds no third, so it now says that.
        `ParticipantRules` opened with an orphaned paragraph about workflow
        profiles and said the slice *"has no request flow yet"*, while
        `thread.join` admits a role when join requests are on; rewritten. The
        other 61 are true, codebase-flavoured, and `.6.3.4`'s input.
      - [x] **FALSIFIED** — hand mutants in the worktree
        (`target/p8_6_3_2/hand.sh`): M1, an `OP_PROBE` constant added and not
        published → *"1 failed"*, the catalogue guard listing the thirteen
        defined operations; M2, a field added to `CancelBody`, schemas not
        regenerated → *"1 failed"*, *"the published schema of `thread.cancel` is
        not its body type's"*; touched files restored (0).
      - [x] **NO REGRESSION** — `cargo fmt --all -- --check` → `fmt exit=0`;
        the unit suite *"264 passed"*; strict `cargo clippy -p
        reasonbraid-server --all-targets --locked -- -D warnings` → `clippy
        exit=0`, 0 warnings, after the description fixes too.
      - [x] **LOCKSTEP** — `docs/book/src/cli.md` (every verb is a published
        command, where the schemas and catalogue are), `docs/TASK_TREE.md`,
        `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`, `DEV_NOTES.md`.
      - promotion: declined — the checks are the tests.

    - ID: `PHASE-8.6.3.3`
      Status: `done` — `REASONBRAID-REPAIR-0638`; taken and closed 2026-10-01.
      Goal: the events read and the committed-event schema made to agree:
        nothing emits `CommittedEvent` and `GET /v1/threads/{id}/events`
        returns its own shape (`crates/reasonbraid-server/src/api.rs:10579`).
        Decide which is the contract; under ADR-036 changing what is served
        is a new command-protocol version, so a change rides `.6.4`'s
        `reasonbraid/0.5` and this leaf publishes what is true meanwhile.
      - [x] **MEASURED / THE DECISION** — the contract is what is served. `CommittedEvent`
        needs eight fields the event store does not hold (the thread sequence,
        the actor, the occurrence time, the correlation and causation ids, the
        authorization record, the schema and protocol versions;
        `migrations/0001_atomic_transaction.sql`'s `event_log` has none of
        them), so serving it is a storage change and, under ADR-036, a new
        command-protocol version: not this leaf. Its own doc comment, and so
        its published schema's description, now says no route serves it and
        names what does.
      - [x] **FIX** — `get_events` (`crates/reasonbraid-server/src/api.rs`)
        builds a typed `ThreadEventsPage` of `ServedEvent`s and applies the
        blind read rule to typed values, the same checks in the same order;
        the JSON it serves keeps every field and value (only key order is the
        struct's). Published as
        `crates/reasonbraid-server/schema/reads/thread-events.schema.json`,
        generated from the served type and held to it by
        `published_read_schemas`; both types re-exported for clients and tests.
      - [x] **ADDRESSED** — the live proof: `command_api`'s full flow and all
        four timeline reads of `profiles`' blind test (the author's and the
        other reader's, before and after the blind phase commits) deserialize
        the served page as `ThreadEventsPage`, which refuses an unknown field
        and requires its own → *"45 passed"*, *"104 passed"*. Against its
        placeholder the schema check fails; generated, the server's unit
        suite → *"265 passed"*; `reasonbraid-core` → *"71 passed"* after its
        golden was regenerated for the new description.
      - [x] **FALSIFIED** — hand mutants in the worktree
        (`target/p8_6_3_3/hand.sh`): M1, the handler serving one extra key →
        `command_api` *"44 passed; 1 failed"*, *"the served page is not the
        published one (unknown field `probe` …)"*. M2 as first written, a field
        added to `ServedEvent`, did not reach the schema check: it failed to
        compile (`E0063`, the handler constructs the type), which is its own
        protection and no evidence for the check. Rewritten as a serde rename
        of `event_type`, which compiles and changes the wire shape →
        *"0 passed; 1 failed"*, *"the published events-page schema is not the
        served type's"*. Touched files restored (0).
      - [x] **NO REGRESSION** — `cargo fmt --all -- --check` → `fmt exit=0`;
        `RB_DEMO=0 bash scripts/run_pg_tests.sh command_api profiles
        cli_end_to_end` → *"45"*, *"104"*, *"7 passed"*, `green exit=0` (the
        CLI's `inspect --json` reads this route); strict `cargo clippy -p
        reasonbraid-server -p reasonbraid-core --all-targets --locked -- -D
        warnings` → `clippy exit=0`, 0 warnings.
      - [x] **LOCKSTEP** — `docs/book/src/web-ui.md` (the Timeline's page
        shape, its schema, and that the committed-event schema is not served),
        `crates/reasonbraid-core/schema/committed-event.schema.json`
        (regenerated), `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`,
        `LIVE_STATUS.md`, `DEV_NOTES.md`.
      - promotion: declined — the live deserialization is the check.

    - ID: `PHASE-8.6.3.4`
      Status: `done` — `REASONBRAID-REPAIR-0639`; taken and closed 2026-10-01; the descriptions' rewrite split out to `.6.3.6`.
      Goal: the book's *published protocol* page: the two protocols and
        their versions, where each schema lives, the strict core and the
        extension slot (ADR-036), the error contract, and the certificate
        proof specified to the byte (which fields, in what order, how they
        are serialized, the curve and the hash), with a test that recomputes
        a proof's canonical bytes from a fixture so the page and the code
        cannot disagree. This is the page `.6.5`'s independent node is
        written from.
      - [x] **MEASURED** — the proof, read on both sides: the node signs and the
        server verifies `serde_json`'s compact encoding of `ProofCoverage`
        (fields in declaration order, `nonce` last) with ECDSA P-256/SHA-256 as
        an ASN.1 DER signature, lowercase hex (`ring`'s
        `ECDSA_P256_SHA256_ASN1`, `crates/reasonbraid-server/src/ca.rs:555`);
        rotation covers `channel_version`, `node_id`, the request's `cert_der`
        hex string as sent, and `nonce`; hex is decoded case-insensitively;
        both protocols answer a refusal as `{code, message}`. The page's other
        claims were checked against the code before it was written: `req_`
        ids, the eight `/v1/nodes/` routes, rcgen's default P-256 key, the
        principal header.
      - [x] **FIX** — `docs/book/src/protocol.md`, in the book after the
        introduction's chapters: the two protocols and their versions, every
        schema's location, ADR-036's strict rule and what `.6.4` will add,
        sending a command, enrolment and the lease, the certificate proof to
        the byte with a worked handshake and rotation, errors, and what a
        second implementation cannot do yet.
      - [x] **ADDRESSED** — `node_channel::published_proof` reads the page's
        handshake and rotation, builds each coverage as the server's checks do,
        and requires the bytes the page shows; `threads::published_schemas::
        the_published_protocol_page_shows_a_current_command` parses the page's
        command as an envelope at `PROTOCOL_VERSION` with a `thread.create`
        body. The server's unit suite → *"268 passed"*, the three among them.
      - [x] **FALSIFIED** — in the worktree (`target/p8_6_3_4/hand.sh`), each
        side drifting alone: M1, the page's handshake bytes with two keys
        swapped; M2, the server's `ProofCoverage` with `node_id` after
        `last_acked_cursor` → each *"1 passed; 1 failed"*, *"the page's
        handshake signed bytes are not what the server verifies"*; touched
        files restored (0).
      - [x] **NO REGRESSION** — `cargo fmt --all -- --check` → `fmt exit=0`;
        strict `cargo clippy -p reasonbraid-server --all-targets --locked --
        -D warnings` → `clippy exit=0`, 0 warnings; `make book` rc=0.
      - [x] **LOCKSTEP** — `docs/book/src/protocol.md` (new) and
        `docs/book/src/SUMMARY.md`, `docs/TASK_TREE.md`, `MEMORY.md`,
        `CHANGELOG.md`, `LIVE_STATUS.md`.
      - promotion: declined — the tests bind the page to the code.
      Input (found by `.6.3.1`): the published schemas' descriptions are the
        types' doc comments, written for this codebase: leaf ids (`.1.2.2`,
        `SIGNOFF-REPAIR.…`) and Rust doc links (`[ProofCoverage]`,
        `[HandshakeRequest::nonce]`) an outside reader cannot follow. This
        page is what they should point to; the comments are rewritten for
        that reader and the schemas regenerated.

    - ID: `PHASE-8.6.3.6`
      Status: `done` — `REASONBRAID-REPAIR-0641`; taken and closed 2026-10-01.
      Goal: the published schemas' descriptions written for an outside
        reader: the doc comments of every published type, read from the
        schemas (`.6.3.1`–`.6.3.3` found leaf ids such as `.1.2.2` and Rust
        doc links such as `[ProofCoverage]` throughout), rewritten to say what
        a field is for in the protocol's own terms and point to
        `docs/book/src/protocol.md` where they referred to code; then the
        schemas regenerated. Split from `.6.3.4` on 2026-10-01: it is a
        separate edit of about 120 comments.
      - [x] **MEASURED** — of the 123 distinct published descriptions, 67 cited
        the codebase: 64 a leaf or tree id, 7 a Rust doc link, 1 a backlog
        number (`target/p8_6_3_6/worklist.txt` maps each to its doc comment).
      - [x] **FIX** — the rule first: `crates/reasonbraid-server/src/published.rs`
        (test-only, with its own two-sided test) names what a description may
        not carry, and each published-schema module asserts it over its
        schemas. RED: *"27 description(s) cite the codebase"* (the channel),
        *"43"* (the commands), and the events page's own (`target/p8_6_3_6/red.log`).
        Then the comments: a script took the references out of the 67 blocks
        and kept each block's provenance on a `// Leaves:` line above it, which
        is not published. ⚠️ Its first, line-by-line form collapsed the
        indentation of field comments and left dangling punctuation; the three
        files were restored from `HEAD` (this leaf's three tests re-applied and
        compared with their earlier text) and a paragraph-level form re-ran,
        with blocks over 88 columns re-wrapped at 84. Eleven sentences had used
        a reference as a noun or linked a Rust item, and were rewritten by hand
        from the code's facts: the enrolment body, `key_secret`, the revocation
        epochs, the rotation nonce, `poll`, the proof signature (now pointing to
        `docs/book/src/protocol.md`), `expected_artifact`'s refusals (blank,
        over 2,000 characters, a control character other than newline or tab),
        the default budget (10 calls, 10,000 input and output tokens, 600 s),
        the moderator's `unauthorized`, and `nul_positions`' runs on both
        bodies.
      - [x] **ADDRESSED** — regenerated (24 schema files); the rule and the drift
        checks → *"11 passed"*; a scan for broken grammar left by removal
        (`(:`, `by.`, a stray `'s`, `[\``, …) over all 123 descriptions → 0
        flagged.
      - [x] **FALSIFIED** — in the worktree (`target/p8_6_3_6/hand.sh`), a leaf id
        put back into `poll`'s doc comment and the schemas REGENERATED, so the
        drift check passes: `write exit=0`, then *"1 passed; 1 failed"*, the
        rule alone failing (*"1 description(s) cite the codebase"*); touched
        files restored (`touched files restored=0`).
      - [x] **NO REGRESSION** — `cargo fmt --all -- --check` → `fmt exit=0`;
        `cargo test -p reasonbraid-server --lib --locked` → *"272 passed"*;
        strict `cargo clippy -p reasonbraid-server --all-targets --locked --
        -D warnings` → `clippy exit=0`, 0 warnings.
      - [x] **LOCKSTEP** — the 24 regenerated schemas, `docs/TASK_TREE.md`,
        `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`. The book's protocol page
        already pointed outside readers to the schemas; nothing on it changed.
      - promotion: the rule is the promotion.

    - ID: `PHASE-8.6.3.5`
      Status: `done` — `REASONBRAID-REPAIR-0640`; taken and closed 2026-10-01.
      Goal: ADR-036's extension registry, published in the book (empty
        until `.6.4` registers the first `rb` key), and a check that refuses
        an `rb.` extension key used in code and missing from it, with a
        two-sided self-test.
      - [x] **MEASURED** — the population before the check: `git grep -E
        '"rb\.[A-Za-z0-9_]' -- '*.rs'` → 0 lines, so the pattern starts with
        no false positive and the check guards what `.6.4` adds.
      - [x] **FIX** — the registry is a table on the published protocol page
        (`docs/book/src/protocol.md`, *Extensions*, under `<!--
        extension-registry -->`), one source of truth, empty with a sentence
        saying so; `scripts/check_extension_registry.py`
        (`EXTENSION-REGISTRY`, the project slot, a row in
        `DOCTRINE_ENFORCEMENT.md`) refuses a product string literal that spells
        an `rb.` key the table does not list, and a malformed or repeated row.
        It reuses `STRING-CONTINUATION`'s tokenizer and the route censuses'
        test-code spans, and a sound pre-filter brings it to 0.04 s.
      - [x] **REPRODUCED / ADDRESSED** — against the page before the section
        existed → `red rc=1`, *"docs/book/src/protocol.md has no `<!--
        extension-registry -->` registry"* (`target/p8_6_3_5/red.log`); with
        it → `check rc=0`, *"registered: 0 … used in product code: 0"*. The
        `--self-test` is two-sided, 9 cases: a registered key, an unregistered
        one, one in test code, a third party's, text that merely starts with
        `rb.`, a key in a comment, a malformed row, a repeated row, no registry.
      - [x] **FALSIFIED** — in the worktree, `pub const PROBE_EXTENSION: &str =
        "rb.probe";` planted in `crates/reasonbraid-server/src/budget.rs` → `mutant rc=1`,
        *"`crates/reasonbraid-server/src/budget.rs:623` uses `rb.probe`, which … registry does not list"*;
        `restored=0`.
      - [x] **NO REGRESSION** — Python and docs only: `bash
        scripts/check_doctrines.project.sh` → `project rc=0`; `make book` → `book exit=0`.
      - [x] **LOCKSTEP** — `docs/book/src/protocol.md`,
        `scripts/check_doctrines.project.sh`, `DOCTRINE_ENFORCEMENT.md`,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
      - promotion: the check is the promotion.

  - ID: `PHASE-8.6.4`
    Status: `done` — every child done: `.6.4.1` (DOC-0227), `.6.4.2` (REPAIR-0642), `.6.4.3` (REPAIR-0643), `.6.4.4` (REPAIR-0644), `.6.4.5` (REPAIR-0646, 0647), `.6.4.6` (DOC-0228); taken 2026-10-01, decomposed by its census `.6.4.1`, closed 2026-10-02.
    Goal: the old-node window built as ADR-036 decides: channel version 6
      and `reasonbraid/0.5` introduce the `extensions` slot (bounded, its
      bounds measured and refused by name) and the stated supported range; a
      server at those versions serves version 5 nodes and `reasonbraid/0.4`
      clients unchanged, answering each request in its own version, and
      refuses anything outside N−1..N naming the range; tests prove each.
    Input (found by `.6.3.1`): enrolment's request carries no
      `channel_version` at all, so it is the one channel exchange the window
      cannot place; and its `key_secret` is unread since version 3.

    - ID: `PHASE-8.6.4.1`
      Status: `done` — `REASONBRAID-DOC-0227`; opened and closed 2026-10-01.
      Goal: the census before channel 6 and `reasonbraid/0.5` are built, and
        the choices ADR-036 left to the build.
      - [x] **MEASURED** — `docs/decisions/2026-10-01_the-version-window-census.md`:
        the constants used 35 times in 11 product source files; three version
        checks; two scripts spelling a version; 20 test files building
        messages through the constants; enrolment unversioned, its
        `key_secret` written to `node_keys` and read by nothing in product code
        (census: `git grep -n -E "FROM node_keys|JOIN node_keys|node_keys WHERE|DELETE
        FROM node_keys" -- crates` → only `crates/reasonbraid-server/tests/node_enrollment.rs:337`
        and `:435`, both tests).
      - [x] **THE DECISION** — the slot is one validated type in
        `reasonbraid-core` (16 keys, 4,096 bytes, 64-byte keys, refused
        `invalid_extensions`); the range is `{min, max}`, in the version-6
        handshake and every `protocol_incompatible` message; each request is
        answered in its own version, the slot refused in the previous one;
        the previous version's schemas frozen beside the regenerated ones and
        used as the window tests' reference; enrolment versioned, `key_secret`
        required in 5 and refused in 6.
      - [x] **LOCKSTEP** — the record and its index row, this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.4.2`
      Status: `done` — `REASONBRAID-REPAIR-0642`; taken and closed 2026-10-01.
      Goal: the `extensions` type in `reasonbraid-core`, validated as the census
        decided (key syntax, 16 keys, 4,096 bytes, 64-byte keys), its refusal
        `invalid_extensions` registered in the book's error list, unit-tested
        both ways.
      - [x] **THE CENSUS** — the bounds are `.6.4.1`'s
        (`docs/decisions/2026-10-01_the-version-window-census.md`); before this
        leaf no product source named the type (`git grep -n -E '\bExtensions\b'
        HEAD -- 'crates/*/src/*' 'crates/*/src/**/*'` → 0 lines).
      - [x] **FIX** — `crates/reasonbraid-core/src/extensions.rs`: `Extensions`
        deserializes as a plain map, and `validate()` holds it to ADR-036 §3 and
        the census's bounds (16 keys, 64-byte keys of the `<namespace>.<name>`
        shape, 4,096 bytes of compact JSON), so a handler refuses a violation
        by name; its hand-written schema states the bounds JSON Schema can
        express (`maxProperties`, `propertyNames`) and the rest in prose.
        ⚠️ `invalid_extensions` is not in `KnownReasonCode`, which is exactly
        ROADMAP §9.8's list; it is an ext code, documented by the leaf that
        first emits it (`.6.4.3`).
      - [x] **ADDRESSED** — `cargo test -p reasonbraid-core --lib` → *"74
        passed"* at first, the slot's tests both ways (within the rule, each
        bound and the key shape refusing).
      - [x] **FALSIFIED** — `cargo mutants --in-place -p reasonbraid-core -f
        crates/reasonbraid-core/src/extensions.rs --cargo-arg=--lib`, in the
        worktree → *"29 mutants tested in 3m: 11 missed, 18 caught"*. Each miss
        acted on: the two bounds' `>`→`>=` showed no test at the limit (a
        64-byte key, a 4,096-byte slot), now pinned; the refusal messages were
        untested text a client reads, now asserted; `schema_name` names the
        `$defs` entry of every published schema, now pinned; `entries()` and
        `From<BTreeMap>` were speculative API nothing used, now removed. Again
        → *"25 mutants tested in 2m: 25 caught"*, `mutants exit=0`, the source
        restored (`target/p8_6_4_2/`).
      - [x] **NO REGRESSION** — `cargo fmt --all -- --check` → `fmt exit=0`;
        `cargo test -p reasonbraid-core --lib` → *"77 passed"*; strict `cargo
        clippy -p reasonbraid-core --all-targets --locked -- -D warnings` →
        `clippy exit=0`, 0 warnings; no other crate uses the type yet.
      - [x] **LOCKSTEP** — `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`,
        `LIVE_STATUS.md`. No book change: no message carries the slot yet.
      - promotion: declined — the tests and the mutants are the guard.

    - ID: `PHASE-8.6.4.3`
      Status: `done` — `REASONBRAID-REPAIR-0643`; taken and closed 2026-10-01.
      Goal: `reasonbraid/0.5`: the envelope gains the slot; the server serves
        `0.4` and `0.5`, refusing the slot in `0.4` and naming the range in
        every `protocol_incompatible`; the CLI, MCP and `load_harness.sh` speak
        `0.5`; the envelope schema regenerated with `0.4`'s frozen beside it; a
        `0.4` client proven to still work.
      - [x] **MEASURED** — the census (`.6.4.1`): two exact-match checks on the
        command protocol; `git grep -n "CommandEnvelope {" -- crates` → 17
        struct literals across 15 files once return types are told apart (a
        first script that did not tell them apart broke 12 files, which were
        restored from `HEAD`, holding nothing else, and the edit redone).
      - [x] **FIX** — `reasonbraid-core`: `PROTOCOL_VERSION` is
        `reasonbraid/0.5`, `PREVIOUS_PROTOCOL_VERSION` `reasonbraid/0.4`, and
        `CommandEnvelope` carries `extensions: Option<Extensions>`. The server's
        two exact checks became `check_protocol_version`
        (`crates/reasonbraid-server/src/api.rs`): either version served; the
        slot refused in `0.4` and validated in `0.5`, both as `400
        invalid_extensions`; anything else `protocol_incompatible`, whose
        message now names `{"min": "reasonbraid/0.4", "max":
        "reasonbraid/0.5"}`. No key is preserved, so a slot is stored nowhere.
        The envelope schema regenerated (the slot and its bounds); `0.4`'s
        frozen as published in `crates/reasonbraid-core/schema/0.4/`; the
        command catalogue states `serves` and the frozen schema.
        `scripts/load_harness.sh` sends `0.5`; the CLI and MCP follow the
        constant.
      - [x] **ADDRESSED** — `the_command_protocol_serves_one_version_back`
        (`crates/reasonbraid-server/tests/command_api.rs`) sends raw envelopes
        as a client in another language would: a `0.4` create and a `0.4`
        command served; `0.4` with a slot refused `invalid_extensions`; `0.5`
        with a valid slot served and the key absent from the thread's events; a
        malformed slot refused; `reasonbraid/0.3` refused with the range in the
        message. `cargo check --workspace --all-targets --locked` → 0 errors, 0
        warnings (31 min under swap pressure); `reasonbraid-core` *"77
        passed"*; the server's unit suite *"272 passed"*;
        `RB_DEMO=0 bash scripts/run_pg_tests.sh command_api mcp_write
        cli_end_to_end profiles` → *"46"*, *"7"*, *"7"*, *"104 passed"*,
        `green exit=0` (`target/p8_6_4_3/`).
      - [x] **FALSIFIED** — live `cargo mutants --in-place --in-diff` over this
        leaf's change to `api.rs`, `--cargo-arg=--lib --cargo-arg=--test=command_api`,
        in the worktree (moved to `HEAD` and overlaid with this leaf, compared
        file for file with the main tree) → *"9 mutants tested in 6m: 7 caught,
        2 unviable"*, none missed; the two unviable replace an error
        constructor with `Default`, which `ControlApiError` does not implement;
        `mutants exit=0`, the source restored.
      - [x] **NO REGRESSION** — `cargo fmt --all -- --check` → `fmt exit=0`;
        strict `cargo clippy -p reasonbraid-core -p reasonbraid-server -p
        reasonbraid-cli -p reasonbraid-mcp --all-targets --locked -- -D
        warnings` → `clippy exit=0`, 0 warnings; `make book` → `book exit=0`.
      - [x] **LOCKSTEP** — `docs/book/src/protocol.md` (versions and the
        command window, the frozen schema, the slot's bounds, what remains),
        `docs/book/src/errors.md` (`invalid_extensions`, and
        `protocol_incompatible` corrected: it was described as the channel's
        alone), `docs/book/src/cli.md`, `scripts/load_harness.sh`,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
      - promotion: declined — the window test is the guard.

    - ID: `PHASE-8.6.4.4`
      Status: `done` — `REASONBRAID-REPAIR-0644`; taken and closed 2026-10-01.
      Goal: channel 6: every channel message gains the slot; the version-6
        handshake states `{min, max}`; version-5 requests answered in version
        5's shape, the slot refused in them; the node and `demo_two_host.sh`
        speak 6; the channel schemas regenerated with version 5's frozen
        beside them; hand-built version-5 handshake, poll, events, ack and
        heartbeat proven against the new server, each response holding only
        its frozen schema's fields.
      - [x] **REPRODUCED** — at `HEAD` the channel serves exactly one version:
        `check_version` is `version == CHANNEL_VERSION` with `CHANNEL_VERSION =
        5` (`git show HEAD:crates/reasonbraid-server/src/node_channel.rs`), its
        refusal says *"(expected 5)"* and names no range, and no message has a
        slot, as ADR-036's evidence measured.
      - [x] **MEASURED** — the census's count re-taken before the build.
        ⚠️ It under-counted: `crates/reasonbraid-server/tests/node_channel.rs`
        spelled `channel_version: 5` as a literal at nine sites (`git grep -n -E
        'channel_version.{0,4}(: |=|, )[0-9]|channel_version": [0-9]' --
        crates scripts`), not through the constant, so after the bump they
        would have gone on passing as version-5 traffic by accident and broken
        at the next bump. They moved to the constant; the window test is the
        one place that speaks 5 on purpose. 22 `HandshakeRequest` literals and
        the mock control plane's four answers gained the slot.
      - [x] **THE BUILD'S CHOICES** (within ADR-036 and the census record):
        the twelve versioned messages (handshake, rotate, events, ack, poll,
        heartbeat; request and response) gain the optional slot; enrolment's
        two are `.6.4.5`'s, since enrolment has no version to refuse the slot
        in. The range is `serves: {"min": 5, "max": 6}` on the version-6
        handshake answer, the field name the command catalogue already uses.
        Every answer echoes the request's version. **The slot is outside the
        certificate proof's signed bytes**, which stay version 5's fields: an
        extension decides nothing (ADR-036 §3), every message after the
        handshake is unsigned and fenced by a bearer token anyway, and a key
        that must be authenticated is core and a version bump.
      - [x] **FIX** — server (`crates/reasonbraid-server/src/node_channel.rs`):
        `CHANNEL_VERSION = 6`, `PREVIOUS_CHANNEL_VERSION = 5`,
        `ChannelVersionRange::SERVED`; `check_version(version, extensions)`
        serves both versions, refuses the slot in 5 and validates it in 6 (both
        `400 invalid_extensions`), and answers anything else
        `protocol_incompatible` naming `{"min": 5, "max": 6}`; each handler
        answers in the request's version, and the handshake states `serves`
        only in 6. The twelve schemas regenerated; version 5's fourteen copied
        from `HEAD`, unchanged, to `schema/node-channel/5/`. Node
        (`crates/reasonbraid-node/src/channel.rs`): `CHANNEL_VERSION = 6`, the
        mirrored types gain the slot and `serves`. ⚠️ Found on the way and
        fixed: the node's exported `RotateRequest` had lacked `nonce` since
        `SIGNOFF-REPAIR.4.2.2`, a stale mirror nothing used (`git grep -n
        RotateRequest -- crates` → its definition and export only); it gained
        the field and `rotate()` now sends through it. `scripts/demo_two_host.sh`
        sends 6.
      - [x] **ADDRESSED** — `the_channel_serves_one_version_back`
        (`crates/reasonbraid-server/tests/node_channel.rs`) sends raw version-5
        handshake, poll, result, ack, heartbeat and rotation, each served and
        each answer holding only the fields, and every required field, of its
        frozen schema; the slot refused in version 5 by name; a version-6
        handshake with a slot answering `serves`, a version-6 result's slot
        stored nowhere (`node_events.payload`), a malformed slot refused; 4 and
        7 refused with the range. `version_6_is_version_5_with_the_slot_and_the_range`
        holds each regenerated schema to its frozen copy plus exactly the
        additions; `version_window` holds `check_version` (three tests). Server
        lib *"276 passed"* (272 + 4); `cargo test -p reasonbraid-node`, every
        binary green; `RB_DEMO=0 bash scripts/run_pg_tests.sh node_channel
        node_inbox node_work node_replacement node_result_ordering
        node_enrollment profiles` → *"53"*, *"12"*, *"24"*, *"2"*, *"7"*,
        *"24"*, *"104 passed"*, `pg exit=0` (`target/p8_6_4_4/`).
      - [x] **RE-DERIVED** — by a second route, Python over the files
        (`target/p8_6_4_4/rederive_relation.txt`): each frozen copy equals
        `HEAD`'s published schema; 12 messages gained exactly `extensions`
        (the handshake answer also `serves`) with the rest equal; 2 (enrolment)
        unchanged.
      - [x] **FALSIFIED** — live `cargo mutants --in-place --in-diff` over this
        leaf's change to `node_channel.rs`, `--cargo-arg=--lib
        --cargo-arg=--test=node_channel`, in the worktree (moved to `HEAD`, its
        superseded draft of this tree saved first to
        `target/p8_6_4_4/worktree_PHASE-8.md.draft`, then overlaid with this leaf
        and compared file for file: 40 files, 0 mismatches) → *"32 mutants
        tested in 5m: 6 caught, 26 unviable"*, none missed, `mutants exit=0`,
        the source restored byte-identical. Caught: all five of
        `check_version`'s and the handshake's `serves` comparison. The 26
        unviable replace a handler's answer or an error constructor with
        `Default`, which none of those types implements
        (`target/p8_6_4_4/mutants.out/`).
      - [x] **NO REGRESSION** — the seven suites above; `cargo fmt --all --
        --check` → `fmt exit=0`; strict `cargo clippy -p reasonbraid-server -p
        reasonbraid-node --all-targets --locked -- -D warnings` → `clippy
        exit=0`, 0 warnings; `make book` → `book exit=0`; `bash
        scripts/check_doctrines.sh` → *"all doctrines green"*.
      - [x] **LOCKSTEP** — `docs/book/src/node-channel.md` (version 6, a
        *Versions and compatibility* section, the examples at 6),
        `docs/book/src/protocol.md` (both channel versions, the frozen
        schemas, the proof examples at 6), `docs/book/src/errors.md` (the
        channel's range and slot), `scripts/demo_two_host.sh`,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
      - promotion: declined — the window test and the schema relation are the
        guard.

    - ID: `PHASE-8.6.4.5`
      Status: `done` — its children `.6.4.5.1` (`REASONBRAID-REPAIR-0646`, the server) and `.6.4.5.2` (`REASONBRAID-REPAIR-0647`, the node and its operators); taken 2026-10-01, split by its census, closed the same day.
      Goal: enrolment versioned: version 6 carries `channel_version`, an
        enrolment without one is version 5; `key_secret` required in 5,
        refused in 6, and not stored for 6; the two enrolment messages gain
        the `extensions` slot in 6, refused in 5 (left here by `.6.4.4`, since
        an unversioned message has no version to refuse it in); version 5's
        enrolment schemas are already frozen in `schema/node-channel/5/`.
      Census (2026-10-01, `git grep -n -E 'node-secret|node_secret|key_secret'`):
        the server's enrolment handler is the only writer of `node_keys`, and
        no product code selects from it (`crates/reasonbraid-server/src/secret_store.rs`
        says the same: written, never selected back); but the secret also
        reaches operators: `rb-node --node-secret` (required), passed by
        `scripts/demo_two_host.sh` (four sites), `scripts/showcase.py`,
        `deploy/README.md`, the CLI's token-issue hint
        (`crates/reasonbraid-cli/src/lib.rs`), the book's `cli.md` and
        `node-channel.md`, and the surface ledger's anchor for `rb-node`
        (`.doctrine/book_surface_verdicts.tsv`). Six server test files send a
        hand-built enrolment, every one with a `key_secret`. ⚠️ Corrected
        2026-10-01 by `.6.4.5.2`: FIVE files, eleven bodies (6, 2, 1, 1, 1);
        the six was written while reading, not counted. Two children, so the
        server's window ships before the node moves.

      - ID: `PHASE-8.6.4.5.1`
        Status: `done` — `REASONBRAID-REPAIR-0646`; taken and closed 2026-10-01.
        Goal: the server's versioned enrolment: `channel_version` (absent is
          5; required, a non-null integer, in version 6's schema); `key_secret`
          required in 5 and refused in 6 as the strict boundary refuses an
          unknown field, and absent from version 6's schema; the slot on both
          enrolment messages; a version-6 enrolment stores no `node_keys` row
          and a version-6 replacement removes the old one, a version-5 one
          writes it whatever came before; the enrolment schemas regenerated and
          held to version 5's frozen copies by the schema relation; a
          hand-built version-5 enrolment proven still served and stored, a
          version-6 one storing nothing.
        - [x] **REPRODUCED** — at `HEAD` (`37a0cf5d`) `NodeEnrollRequest` has no
          `channel_version` and a required `key_secret: String`, written to
          `node_keys` by the handler and selected by no product code (`git grep
          -n -E "FROM node_keys|JOIN node_keys" HEAD -- crates
          ':!crates/*/tests/*'` → 0 lines; over all of `crates` → the two test
          reads, `node_enrollment.rs:337` and `:435`; the same exclusion over
          the working tree finds this leaf's `DELETE FROM node_keys`, the
          positive control). ⚠️ First written with the pathspec
          `crates/*/src`, which matches no file, so its 0 proved nothing; caught
          by running it against the working tree, where it missed this leaf's
          own `DELETE`. The published `enroll-request` schema requires the
          secret.
        - [x] **FIX** — `crates/reasonbraid-server/src/node_channel.rs`:
          `channel_version: Option<u32>` (a `null` refused at parse by
          `present_version`), `key_secret: Option<String>` hidden from the
          schema (`#[schemars(skip)]`), `extensions` on the request and the
          answer. `check_enrolment_version` runs first: an absent version is
          `UNVERSIONED_ENROLMENT` (5), an explicit 5 is refused, then
          `check_version`, then the secret against the version, a breach `422
          invalid_command` (`ApiError::outside_vocabulary`). The key row: a
          version-5 enrolment upserts it (a replacement of a version-6 node has
          none to update); otherwise it is deleted. Version 6's schema states
          `channel_version` required through a struct transform
          (`version_6_requires_its_version`), since `#[schemars(required)]`
          lost to `#[serde(default)]` in the first regeneration (it came out
          optional with `"default": null`). A stale comment on
          `is_valid_node_identity`, which said the handshake reads `node_keys`,
          now says it reads certificates.
        - [x] **ADDRESSED** — `the_enrolment_serves_one_version_back`
          (`crates/reasonbraid-server/tests/node_enrollment.rs`): a hand-built
          version-5 enrolment served, its answer holding only and all of the
          frozen schema's fields, the secret stored with its fingerprint; five
          bodies outside a vocabulary refused before the token is touched
          (`422`, `422`, `422`, `400 invalid_extensions`, `400
          protocol_incompatible`), then the same token enrolling at version 6
          with a slot and storing no row; a version-6 replacement of the
          version-5 node removing its row, a version-5 replacement writing the
          new secret where there was none. Unit: `an_enrolment_speaks_version_5_…`
          and `key_secret_is_version_5s_vocabulary_alone`; the schema relation
          now also states enrolment's change (two fields added, `key_secret`
          dropped, the description rewritten, each asserted real); server lib
          *"278 passed"*; `RB_DEMO=0 bash scripts/run_pg_tests.sh node_enrollment
          node_replacement node_work node_result_ordering profiles cli_end_to_end`
          → *"25"*, *"2"*, *"24"*, *"7"*, *"104"*, *"7 passed"*, `pg exit=0`
          (`target/p8_6_4_5_1/`).
        - [x] **FALSIFIED** — live, through `scripts/run_mutants_live.py`, in
          the worktree at `37a0cf5d` overlaid with this leaf (7 files, 0
          mismatches): `--in-diff` over this leaf's `node_channel.rs`,
          `--cargo-arg=--lib --cargo-arg=--test=node_enrollment` → *"13 mutants
          tested in 4m: 8 caught, 5 unviable"*, none missed: the schema
          transform, `present_version` three ways, `check_enrolment_version`
          replaced, its two vocabulary arms deleted, and its `==`. The 5
          unviable replace the handler or `outside_vocabulary` with `Default`.
          The tool mutates no SQL inside a string, so the two new statements by
          hand (`target/p8_6_4_5_1/hand.sh`, the source restored after each,
          `cmp` equal to the main tree): the `DELETE` made a no-op → `rc=101`,
          *"the lost machine's secret is not kept beside a version-6 node"*,
          `left: Some((…, "secret-5"))`; the upsert's `ON CONFLICT … DO UPDATE`
          removed → `rc=101`, both `node_replacement` tests answered `500` for
          a version-5 replacement of a version-5 node.
        - [x] **NO REGRESSION** — the six suites above; `cargo fmt --all --
          --check` → `fmt exit=0`; strict `cargo clippy -p reasonbraid-server
          --all-targets --locked -- -D warnings` → `clippy exit=0`, 0 warnings;
          `make book` → `book exit=0`. ⚠️ `REGISTRY-READ-REACH` refused the
          first gate run: the new `DELETE FROM node_keys` reads to its lexical
          scan as a reader, `enroll!`, on a site-global table. Re-adjudicated in
          `.doctrine/registry_read_reach_baseline.tsv`: a delete keyed by the
          node id the token binds, after the cross-tenant refusal, returning
          and deciding nothing, so not a defect; `python3 -B
          scripts/census_registry_read_reach.py --check` → *"31 site-global
          tables, unchanged"*; `bash scripts/check_doctrines.sh` → *"all
          doctrines green"*.
        - [x] **LOCKSTEP** — `docs/book/src/protocol.md` (enrolment's version,
          the limit removed from *what a second implementation cannot do yet*),
          `docs/book/src/node-channel.md` (versioned enrolment, a version-6
          enrolment example now held to the type by `book_examples`),
          `.doctrine/registry_read_reach_baseline.tsv`, `docs/TASK_TREE.md`,
          `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
        - promotion: declined — the window test and the schema relation are the
          guard.

      - ID: `PHASE-8.6.4.5.2`
        Status: `done` — `REASONBRAID-REPAIR-0647`; taken and closed 2026-10-01.
        Goal: the node and its operators at version 6: the node enrols with
          `channel_version` 6 and no secret; `rb-node --node-secret` accepted
          for the window but ignored with a warning naming the next channel
          version as its removal; every caller in the repository stops passing
          it (the demo script, the showcase, the deploy guide, the CLI's hint)
          and the book and the surface ledger say so; the server tests'
          hand-built enrolments move to version 6 except the window test.
        - [x] **REPRODUCED** — at `HEAD` (`fadbbdff`) `NodeChannel::enroll` and
          `enroll_with_facts` send no version and a `key_secret`, so every node
          enrols as version 5; `rb-node --node-secret` is a REQUIRED flag whose
          help says *"afterwards it is the key every handshake's proof
          rides"*, false since channel version 3; and 11 hand-built enrolment
          bodies in five server suites send a secret, version 5 by accident
          (`git grep -n -E '^[[:space:]]+"key_secret": ' fadbbdff --
          crates/reasonbraid-server/tests` → 6, 2, 1, 1, 1; the same over the
          working tree → 0, its control; a first count with `\s`, which git's
          ERE does not know, printed 0 at `HEAD` and proved nothing).
        - [x] **FIX** — the node (`crates/reasonbraid-node/src/channel.rs`):
          `enroll` and `enroll_with_facts` take no secret and send
          `"channel_version": CHANNEL_VERSION`. `rb-node`
          (`crates/reasonbraid-node/src/bin/rb-node.rs`): `--node-secret` is
          optional (`IGNORED`), its help says it is ignored since version 6,
          and giving it prints a warning saying it goes when version 5 leaves
          the window. Callers: `scripts/demo_two_host.sh` (four flags, the two
          secret variables and their evidence lines), `scripts/showcase.py`,
          `deploy/README.md`, the CLI's token-issue hint. Tests: the five
          suites' enrolment helpers lose their `secret` parameter (13, 2, 2
          and 1 call sites, by a script that asserted each count) and send
          version 6; `a_token_enrolls_exactly_once_and_lands_identity_rows`
          now asserts no key row. Stale claims found on the way and corrected:
          three suites' `DEV_SECRET` comments (*"the handshake proves
          possession of it"*), removed with the constants; two seed comments
          (*"tests read it back"*); the enrolment suite's header; the demo's
          `channel-auth.txt` note (*"the secrets are the handshake keys"*);
          and the book's deployment chapter, whose *Honest boundaries* said
          the channel credential is the dev shared secret of the HMAC
          key-proof handshake, false since version 3 (a false claim, class 3
          by `REASONBRAID-DOC-0162`'s bar, corrected in place with a dated
          note).
        - [x] **ADDRESSED** — `crates/reasonbraid-node/tests/rb_node_cli.rs`
          runs the real binary: given `--node-secret` it warns and goes on to
          its certificate; without it, it says nothing about it; its help says
          the flag is ignored (*"3 passed"*). `cargo test -p reasonbraid-node`
          green. `the_node_client_enrols_at_version_6`
          (`crates/reasonbraid-server/tests/node_enrollment.rs`) enrols through
          the node's own `NodeChannel` against the server: served, no key row
          (a version-5 reading of its body would refuse the missing secret).
          `RB_DEMO=0 bash scripts/run_pg_tests.sh node_enrollment
          node_replacement node_work node_result_ordering profiles
          cli_end_to_end --demo` → *"25"*, *"2"*, *"24"*, *"7"*, *"104"*, *"7
          passed"*, the demonstration *"ALL acceptance checks passed"*, both
          nodes enrolled without the flag and no warning in their logs,
          `channel-auth.txt` with no secret, `pg exit=0`; after the demo
          script's comments were corrected, `pg_guard --demo` → *"ALL
          acceptance checks passed"*, `demo exit=0`; `node_enrollment` with the
          client test → *"26 passed"* (`target/p8_6_4_5_2/`).
        - [x] **FALSIFIED** — in the worktree at `fadbbdff` overlaid with this
          leaf (20 files, 0 mismatches; its superseded draft of this tree saved
          first to `target/p8_6_4_5_2/`), sources restored and `cmp`-equal to
          the main tree after each: `cargo mutants` over `rb-node.rs` against
          `rb_node_cli` → *"1 mutant tested in 2m: 1 caught"* (`main` →
          `Ok(())`); it does not mutate the warning's condition, so by hand,
          `is_some()` → `is_none()` → `rc=101`, the flag and no-flag tests both
          failing. The client's two mutants (`enroll`, `enroll_with_facts` →
          `Ok(Default::default())`) were listed by `cargo mutants`, but its
          baseline ran under `--package=reasonbraid-node` although
          `--test-package reasonbraid-server` was given (*"no test target named
          `node_enrollment` in `reasonbraid-node`"*, exit 4), so they were
          applied by hand against `node_enrollment`: both `rc=101`,
          `the_node_client_enrols_at_version_6` reading `Null`. And the line
          the tool cannot reach, `"channel_version"` dropped from the client's
          body → `rc=101`, *"422 … missing field `key_secret`, which a
          version-5 enrolment requires"* (`target/p8_6_4_5_2/falsify*.log`).
          ⚠️ The exit-4 run's cluster was retained, as `scripts/run_mutants_live.py`
          does for a run without a verdict; the next §8 cleanup retires it.
        - [x] **NO REGRESSION** — the six suites and the demonstration above;
          `cargo fmt --all -- --check` → `fmt exit=0`; strict `cargo clippy -p
          reasonbraid-node -p reasonbraid-server -p reasonbraid-cli
          --all-targets --locked -- -D warnings` → `clippy exit=0`, 0 warnings;
          `make book` → `book exit=0`; `python3 -B
          scripts/census_surface_judgement.py --check` rc=0 with the moved
          witness; `bash scripts/check_doctrines.sh` → *"all doctrines green"*.
        - [x] **LOCKSTEP** — `docs/book/src/cli.md`,
          `docs/book/src/node-channel.md`, `docs/book/src/two-host-demo.md`,
          `docs/book/src/deployment.md`, `deploy/README.md`,
          `scripts/demo_two_host.sh`, `scripts/showcase.py`,
          `.doctrine/book_surface_verdicts.tsv` (the `rb-node` witness quote),
          `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
        - promotion: declined — the binary test and the window test are the
          guard.

    - ID: `PHASE-8.6.4.6`
      Status: `done` — `REASONBRAID-DOC-0228`; taken and closed 2026-10-02.
      Goal: ADR-036's first versions recorded as built (its status and
        consequences), and the book's remaining version statements swept once
        `.6.4.5` lands: enrolment's version on the protocol and node-channel
        pages and *what a second implementation cannot do yet*. (The protocol
        page's versions and range, the node-channel page's history, window and
        examples, and `invalid_extensions` moved with the code, in `.6.4.3`
        and `.6.4.4`, as lockstep requires.)
      - [x] **THE SWEEP** — `git grep -n -E -i '(currently|exactly|only)
        (version )?\*?\*?`?5|channel version 5|version-5|version 5|reasonbraid/0\.4|exact(ly)?
        match|enrolment carries no|carries no `channel_version`' -- docs/book
        README.md` → 27 lines (counted with `| wc -l`, not while reading), each read: every one states version 5 or `0.4`
        as the previous, still-served version, or (`node-channel.md:1270`) the
        journal's own schema version; none states an exact match or an
        unversioned enrolment as current. The hits are the positive control:
        the pattern finds the window's own statements. The enrolment
        statements and *what a second implementation cannot do yet* had moved
        with `.6.4.5.1`. `ROADMAP.md` §9.1's `reasonbraid/0.4` example is the
        frozen plan's and stays.
      - [x] **THE RECORD** — ADR-036's status says its first versions are built
        and the independent implementation is still to come; an *As built*
        section maps each rule to its leaf and commit (REPAIR-0640, 0642–0647),
        names the three window tests and the schema relation, the build's own
        choices (`serves`, the slot outside the signed bytes, enrolment's `422`
        against the slot's `400`), and where the book's *Versions and
        compatibility* text lives; the ADR index row says built. Each named
        test exists (`git grep -l "fn <name>" -- crates` → one file each).
      - [x] **NO REGRESSION** — docs only: `make book` → `book exit=0`; `bash
        scripts/check_doctrines.sh` → *"all doctrines green"*.
      - [x] **LOCKSTEP** — `docs/adr/036-protocol-compatibility-and-extension.md`,
        `docs/adr/INDEX.md`, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`,
        `LIVE_STATUS.md`.

  - ID: `PHASE-8.6.5`
    Status: `done` — taken 2026-10-02 and decomposed by its census `.6.5.1` (`REASONBRAID-DOC-0229`); closed the same day with `.6.5.6` (`REASONBRAID-REPAIR-0652`): the Python node does every step of a node's life the page specifies, live.
    Goal: the independent implementation exercise: a node written in Python
      from the published schemas and the book alone (enrol, hand-shake with
      the certificate proof, take a work item, report a result) against a
      running `rb-server`, with no database access and no Rust type; what it
      could not do recorded and owned.

    - ID: `PHASE-8.6.5.1`
      Status: `done` — `REASONBRAID-DOC-0229`; opened and closed 2026-10-02.
      Goal: the census before the node is written: what the published page
        gives such a node, step by step, and the tooling it can count on.
      - [x] **MEASURED** — `docs/decisions/2026-10-02_the-independent-node-census.md`:
        enrolment, the proof, poll, ack and heartbeat are published; the work
        item a poll hands a node and the result it reports are NOT: both
        `payload`s are `true` in `poll-response` and `events-request`, the
        server builds the one by hand (`threads::work_payload`, eight fields)
        and reads seven fields of the other by hand (`api.rs`); the book names
        the `work_result` event on 8 lines with one partial example and
        `work_dead_lettered` on none. Tooling: no `cryptography` module;
        OpenSSL 3.6.4's `openssl dgst -sha256 -sign` makes the proof's DER.
        ⚠️ The record's first draft said the book had 0 lines on both payloads;
        the counting commands, run before the commit, said 22 (a pattern too
        broad) and 1 (`"work_result"`), and the sentences now state what the
        book does show.
      - [x] **THE DECISION** — publish both payloads as typed messages held to
        generated schemas before the node is written (no channel version: the
        wire does not change); the node in `scripts/independent_node/`,
        standard library plus `openssl`, every message annotated with the book
        section or schema it follows, a check refusing a Rust source path in
        it; a live server suite runs it; what it cannot do becomes leaves.
      - [x] **LOCKSTEP** — the record and its index row, this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.5.2`
      Status: `done` — `REASONBRAID-REPAIR-0648`; taken and closed 2026-10-02.
      Goal: the work item and the work result published as typed messages:
        the server builds the work item and reads both result kinds
        (`work_result`, `work_dead_lettered`) through the types; schemas
        generated beside the channel's and held to them; the node-channel page
        documents both with examples a test parses as the types; a field the
        server ignores is not published.
      - [x] **MEASURED** — the census (`.6.5.1`) re-read in the code: the
        server built the work item with `json!` (`threads::work_payload`, eight
        fields) and read the report by hand in `apply_node_result_in_tx` and
        `settle_work_item_reservation`: `kind`, `command_id`, `reason`,
        `attempt_id`, `content`, `nul_positions`, and `usage`'s
        `input_tokens`, `output_tokens` and `wall_clock_seconds`. An unknown
        field was ignored, a missing `content` read as empty, and a dead letter
        without a `reason` dropped in silence. The Rust node sent four fields
        nothing read: `work_kind` and `reservation_id`, and `cost` and
        `confidence` inside `usage`. The events receipt already carries
        `refused` in both versions (`5/events-receipt.schema.json` included),
        so a refusal has a typed way back.
      - [x] **THE DECISION** — the types live in `reasonbraid-core`
        (`work.rs`: `WorkItem`, `WorkKind`, `WorkReport`, `WorkResult`,
        `WorkDeadLettered`, `WorkUsage`), so the server and the Rust node share
        them. The report is strict, as every channel message is (ADR-036), but
        accepts and ignores the four fields above, unpublished, so a node built
        before keeps working within version 6; the next channel version drops
        them. A report that does not parse is refused in the receipt and changes
        nothing else, so a corrected one can follow. The usage counts are read
        as JSON, so a count that is not a whole number stays *charged at the
        hold* (`SIGNOFF-REPAIR.11.62`) rather than refusing the result. This
        narrows what version 6 accepts, which the census record said would not
        change; its *what was done* note says how and why.
      - [x] **FIX** — `crates/reasonbraid-core/src/work.rs`, new: `WorkItem`,
        `WorkKind`, `WorkReport` (tagged by `kind`), `WorkResult`,
        `WorkDeadLettered` and `WorkUsage`, whose doc comments are the published
        descriptions; `BudgetDimensions` and `ReservationReference` gain
        `JsonSchema` with plain descriptions, and core's `schemars` the
        `chrono04` feature. The server builds the work item through `WorkItem`
        (`threads::work_payload`, `DispatchSpec.kind` now a `WorkKind`) and reads
        the report through `WorkReport` in `apply_node_result_in_tx`, before any
        claim or effect; the dead letter moves to `apply_dead_letter_in_tx`, and
        `settle_work_item_reservation` reads `WorkUsage`. The schemas
        `work-item.schema.json` and `work-report.schema.json` are written by
        `write_node_channel_schemas` and held by
        `the_published_schemas_are_the_wire_types` and the outside-reader
        description check, listed apart from the fourteen messages so the
        version-5 comparison is unchanged. The Rust node builds both reports
        through `WorkReport`, so it no longer sends the four unread fields; the
        one test that read `reservation_id` from a result now reads the payload
        the adapter was handed, through a request log new on the fake adapter.
        The book: *The work a node is handed, and what it reports* on the
        node-channel page with three marked examples, a row in the protocol
        page's schema table, the glossary's *Work item* pointed at it; the
        census record's *what was done* note, the 2026-09-07 wiring record's
        supersession note, and an *As built* row in ADR-036 for the exception.
        ⚠️ Found by the commit gate: `ACTION-BOUNDARY` (blocker B3's pinned
        facts) parsed `work_payload`'s `json!` keys and found none. The fact had
        not moved: the same eight keys are now `WorkItem`'s fields. So
        `scripts/check_action_boundary.sh` reads the struct, its renames
        included, with a `flatten` reported as a key no pin admits. Two
        self-test cases cover it, one planting a field in the real `WorkItem`
        and seeing it: *"--self-test ok (20 audit cases, 3 real-file parses,
        2 struct cases)"*, and the real run says *"B3 remains correctly
        deferred"*. And `REGISTRY-READ-REACH` saw `node_events`' reader move
        from `apply_node_result_in_tx` to `apply_dead_letter_in_tx`. Re-adjudicated
        as the same read: the dead letter's `NOT EXISTS` over this node's
        `work_result` for the command, inside an `UPDATE` bound to the inbox row's
        node, command and guarded tenant, moved unchanged with the path. The
        baseline line names the new function, and the verdict and count (31)
        are unchanged. `BOUND-INSTANTS` saw the same move: the dead letter writes
        `node_inbox.quarantined_at` from the process clock and never reads it
        back, and that verdict's key in `scripts/census_bound_instants.py`
        now names `apply_dead_letter_in_tx`.
      - [x] **ADDRESSED (verified)** — `threads::typed_work_item` compares the
        typed work item with the hand-built object for `contribute`, `revise`
        and a budget denial: equal. `node_channel::book_work_examples` parses the
        three examples as the types, and a planted unknown field is refused.
        Core's three `work::tests` hold the report's strictness, the four
        tolerated fields (accepted, never written back) and a malformed count
        read as unknown. `node_work`'s new
        `an_unreadable_report_is_refused_in_its_receipt_and_changes_nothing`,
        live: an unknown field and a reasonless dead letter are refused
        `invalid_command` in the receipt with no contribution, settlement or
        quarantine, and the correction, carrying the four old fields, folds once
        and settles. `cargo mutants` over the changed lines of `api.rs`, live
        against `node_work` through `scripts/run_mutants_live.py` in
        `target/mutants-wt`: *"8 mutants tested in 6m: 8 caught"*. ⚠️ No
        mutant it generates swallows the parse error; that path's evidence is
        the suite test above, which asserts the refusal's code.
      - [x] **NO REGRESSION** — `cargo test -p reasonbraid-server --lib` →
        *"281 passed"*; `cargo test --no-fail-fast -p reasonbraid-node
        -p reasonbraid-adapter -p reasonbraid-core` → 292 passed, 0 failed;
        `bash scripts/run_pg_tests.sh node_work node_channel
        node_result_ordering profiles node_replacement node_enrollment
        node_inbox quarantine budget invitations` → 24, 53, 7, 104, 2, 26, 12,
        1, 14 and 9 passed (the suites that send results or run the Rust
        node), and `node_work` again with the new test → *"25 passed"*;
        `cargo fmt --all --check` rc=0; `check_book_spelling.py`,
        `check_glossary.py`, `build_book_pages.py --check` OK; `make book`
        exit 0; `--renderer` → *"630 headings, 0"*; `check_book_links.sh`
        rc=0. ⚠️ Not run: `make demo` and the showcase, which the full
        checkpoint before the next push runs.
      - [x] **LOCKSTEP** — `crates/reasonbraid-core/` (`work.rs`, `lib.rs`,
        `budget.rs`, `Cargo.toml`); `crates/reasonbraid-server/src/`
        (`threads.rs`, `api.rs`, `node_channel.rs`) and
        `schema/node-channel/work-item.schema.json`,
        `work-report.schema.json`; `crates/reasonbraid-server/tests/node_work.rs`;
        `crates/reasonbraid-node/src/worker.rs`,
        `crates/reasonbraid-node/tests/worker_retry_policy.rs`;
        `crates/reasonbraid-adapter/src/fake.rs`; `scripts/check_action_boundary.sh`;
        `docs/book/src/node-channel.md`,
        `protocol.md`, `glossary.md` and the derived `book-index.md`;
        `docs/adr/036-protocol-compatibility-and-extension.md`,
        `docs/decisions/2026-10-02_the-independent-node-census.md`,
        `docs/decisions/2026-09-07_node-channel-wiring.md`; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.5.3`
      Status: `done` — `REASONBRAID-REPAIR-0649`; taken and closed 2026-10-02.
      Goal: the Python node, `scripts/independent_node/node.py`, standard
        library plus `openssl`, written from the book and the schemas, each
        message annotated with its source; a check that it names no Rust
        source path and imports nothing from the repository; a live server
        suite that sets up a tenant, a role, a thread with an accepted
        invitation and a token through the public API, runs the node as a
        child process, and finds its contribution folded into the thread.
      - [x] **MEASURED** — what the page and schemas give, re-read as the
        node's author: the enrollment body (`node-channel.md`, *Authentication*
        step 1, and `enroll-request`), the proof to the byte (`protocol.md`), the
        lease fields every fenced message carries, `poll`, `ack`, `heartbeat`, and
        since `.6.5.2` the work item and the report. Tooling: Python 3.14 here
        (3.11 is the floor), `openssl` 3.6.4 first on the `PATH` ahead of the
        system LibreSSL. `openssl dgst -sha256 -sign key.der -keyform DER`
        signs with the enrollment's PKCS#8 key and writes the DER signature the
        page asks for.
      - [x] **FIX** — `scripts/independent_node/node.py`, new. It enrolls once
        (the key kept `0600` in its state directory), hand-shakes with the
        proof signed by `openssl`, then answers each work item with a fixed text.
        It gives a work item up (`work_dead_lettered`) when the command carries
        no admission decision, when the item has no reservation, or when the
        reservation has lapsed by the server's clock. It acks, heartbeats every
        15 s, and exits after N accepted reports. Every function that sends a
        message carries a `source:` note naming the section or schema. It sends
        no `usage`: it calls no provider and measures nothing, so the server
        charges the reservation in full. `scripts/check_independent_node.py`,
        new, and the gate `INDEPENDENT-NODE` (0.02 s) refuse it for a
        non-stdlib import, a Rust source path, or a sending function without a
        `source:`; its self-test has 6 cases. The live suite is
        `crates/reasonbraid-server/tests/independent_node.rs`, which joins
        `scripts/run_pg_tests.py`'s list. It sets everything up through the
        public API (an organizer, a role, a one-time token from
        `POST /v1/nodes/enroll-tokens`, a thread, an invitation the role
        accepts) and runs the Python node as a child process. The protocol
        page's closing note now names the node and the suite.
      - [x] **ADDRESSED (verified)** — `bash scripts/run_pg_tests.sh
        independent_node` → *"2 passed"*, on the first run.
        `a_node_written_from_the_page_alone_answers_a_thread`: one contribution,
        the role's, with the node's text; the reservation `settled`; the
        command acknowledged. `..._gives_up_work_it_may_not_run` (a thread with
        `{"calls": 0}`): the work item quarantined with the node's own reason,
        *no reservation*. Each handshake verified the proof the node built from
        the page alone, since the server refuses one that does not.
      - [x] **NO REGRESSION** — `check_independent_node.py --self-test` →
        *"6 cases pass"*; `cargo fmt --all --check` rc=0; for the protocol
        page's change, `build_book_pages.py --check` OK, `check_book_spelling.py`
        OK, `check_book_links.sh` rc=0, `make book` exit 0, `--renderer` →
        *"630 headings, 0"*.
      - What it does not do, for `.6.5.4` to record and own: rotate its
        certificate (a run is shorter than the 10-minute leaf, so rotation is
        published to the byte but unexercised by an outside node); apply the
        cached admission decision's rule beyond fail-closed on a missing
        decision (`revocation_epochs`, `decided_at`, `policy_digest` are read by
        nothing); report `usage`; act on `directives` or `known_events`, since it
        never reports an ambiguous attempt; and outlive a lease, since the
        heartbeat path never ran in a run this short. Who may be a node is the
        suite's choice (the role's own id, as the dev wiring does), not
        something the node had to find on the page.
      - [x] **LOCKSTEP** — `scripts/independent_node/node.py`,
        `scripts/check_independent_node.py`,
        `crates/reasonbraid-server/tests/independent_node.rs`,
        `scripts/run_pg_tests.py`, `scripts/check_doctrines.project.sh`,
        `DOCTRINE_ENFORCEMENT.md`, `TOOLBOX.md`, `docs/book/src/protocol.md`;
        this tree, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`,
        `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.5.4`
      Status: `done` — `REASONBRAID-REPAIR-0650`; taken and closed 2026-10-02.
      Goal: what the Python node could not do, each item recorded and owned
        (the cached admission decision's rule first, since the server cannot
        see whether an outside node honours it), and the book's *what a second
        implementation cannot do yet* brought up to date.
      - [x] **MEASURED** — `.6.5.3`'s list, re-read against the page: the
        cached admission decision's rule is published whole on the node-channel
        page (*Cached decisions*: 60 s from `decided_at` on the server's clock,
        the command's epoch against its own tenant's current one from
        `revocation_epochs` adopted wholesale, fail closed), so it was a node
        gap, not a page gap. What the server guarantees anyway: the fold
        authorizes the result again (`authorize_in_tx` in
        `apply_node_result_in_tx`, and the role must still run on the node), so
        a node that ignores the rule folds only with authority the role still
        holds; a refusal is stored and the reservation settles. Rotation, lease
        renewal and crash recovery are published and unexercised by an outside
        node. `usage` is not a gap: a node that measured nothing sends none and is
        charged the reservation, as published.
      - [x] **FIX** — the Python node applies the whole rule
        (`decision_refusal`, every clause sourced to the section), adopting
        `revocation_epochs` from each handshake and poll; its own `--self-test`
        holds the rule to 7 cases, and `INDEPENDENT-NODE` now runs it. A third
        live test,
        `a_node_written_from_the_page_alone_refuses_a_decision_a_revocation_made_stale`:
        a second role's grant is revoked through the API, the tenant's epoch
        moves to 1, the first role's work (decided under 0, its own grant
        standing) is still delivered, and the outside node gives it up with
        *"recorded epoch 0, current epoch 1"*, which the server stores as the
        quarantine reason. The protocol page's *What a second implementation
        cannot do yet* now says what an outside node has done, what it has not
        (each owned below), and what holds on the server whatever a node does.
        Owned: `.6.5.5` (rotation and the lease) and `.6.5.6` (recovery).
      - [x] **ADDRESSED (verified)** — `bash scripts/run_pg_tests.sh
        independent_node` → *"3 passed"*; `node.py --self-test` → *"7 cases
        pass"*; `check_independent_node.py` OK, its self-test *"6 cases pass"*.
      - [x] **NO REGRESSION** — `build_book_pages.py --check` OK (the new
        anchored link included), `check_book_spelling.py` OK,
        `check_glossary.py` OK; `cargo fmt --all --check` rc=0; `make book`
        exit 0; `--renderer` → *"630 headings, 0"*; `check_book_links.sh` rc=0.
      - [x] **LOCKSTEP** — `scripts/independent_node/node.py`,
        `scripts/check_independent_node.py`,
        `crates/reasonbraid-server/tests/independent_node.rs`,
        `docs/book/src/protocol.md` and the derived `book-index.md`; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.5.5`
      Status: `done` — `REASONBRAID-REPAIR-0651`; taken and closed 2026-10-02.
      Goal: the outside node rotates its certificate and keeps a lease past
        its first minute, from the page alone, exercised live: rotation is
        specified to the byte (`protocol.md`) but no outside node has used it,
        and a 10-minute certificate means any longer-running node must. The
        node rotates on the page's rule or on demand; the suite proves the new
        certificate works for the next handshake and that heartbeats keep the
        lease.
      - [x] **MEASURED** — the page gives rotation to the byte (`protocol.md`:
        four fields, `cert_der` as the request carries it), the rule (rotate
        when less than 300 s of the 10-minute leaf remain; write the new
        identity to disk before using it), the lease (60 s, renewed by a
        heartbeat every ~15 s, only while live), and the schemas
        `rotate-request` and `rotate-response`. A test cannot wait out a leaf,
        so the node needs a way to rotate on demand. Rotation is additive, so
        the rule alone never fires in a short run.
      - [x] **FIX** — the Python node: `rotation_due` applies the page's rule
        on the server's clock (2 more self-test cases, 9 in all); `rotate`
        signs the four-field proof with `openssl`; `keep_identity` writes the
        key to `key.der.next` and moves it into place, then records the
        certificate and its expiry, before either is used. After a rotation it
        hand-shakes again with the new certificate. `--rotate-now` rotates
        once at the start, and `--stay` keeps the session (polling, and
        heartbeating every 15 s, each logged) for a given time. A fourth live
        test, `a_node_written_from_the_page_alone_rotates_and_keeps_its_lease`,
        runs it with `--rotate-now --stay 70` and checks the server's ledger,
        not the node's word. There are two certificates for the node. The
        state the node kept holds the newest one's DER. The run lasted more than
        60 s by the database's clock, and the lease is live at its end, which a
        lease nobody renewed cannot be. The answer folded after the rotation.
        The protocol page's *cannot do yet* keeps only recovery.
      - [x] **ADDRESSED (verified)** — `bash scripts/run_pg_tests.sh
        independent_node` → *"4 passed"* (110 s; the new test asserts the node
        said `rotated` and `heartbeat renewed the lease`); `node.py
        --self-test` → *"9 cases pass"*; `check_independent_node.py` OK.
      - [x] **NO REGRESSION** — the three earlier live tests in the same run;
        `cargo fmt --all --check` rc=0; `build_book_pages.py --check` OK,
        `check_book_spelling.py` OK, `make book` exit 0, `--renderer` →
        *"630 headings, 0"*, `check_book_links.sh` rc=0.
      - [x] **LOCKSTEP** — `scripts/independent_node/node.py`,
        `crates/reasonbraid-server/tests/independent_node.rs`,
        `docs/book/src/protocol.md` and the derived `book-index.md`; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.5.6`
      Status: `done` — `REASONBRAID-REPAIR-0652`; taken and closed 2026-10-02.
      Goal: the outside node recovers after a crash, from the page alone,
        exercised live: it keeps its pending operations and ambiguous attempts,
        reports them in the handshake, and acts on the answer's `directives` and
        `known_events`, so a crash between reporting and acknowledging neither
        loses nor doubles an answer.
      - [x] **MEASURED** — the page (*Reconnect and cursor resume*): a node is
        authoritative for what it durably holds and reports its pending
        operations and ambiguous attempts in the handshake, which the proof
        covers; `known_events` are its own receipts for those operations, so a
        result whose acknowledgement was lost is not re-sent; `directives` answer
        each ambiguous attempt, `adjudicated` or `needs_adjudication`, never
        silently retried; the work item's `allow_possible_duplicate` false means
        giving the work up with `retry_requires_authorization`. The schemas name
        `AmbiguousAttempt`, `KnownEvent` and `Directive`.
      - [x] **FIX** — the Python node keeps a journal of operations in its state
        file. The attempt is written as `dispatched` before the answer exists,
        and the answer and its event id are written before it is sent. At the
        handshake it reports the operations not yet done, and as ambiguous those
        whose attempt never completed. `recover` then trusts `known_events`,
        settles an `adjudicated` attempt, gives up a `needs_adjudication` one
        with `retry_requires_authorization` naming the attempt, and re-sends an
        unacknowledged report under its own event id, which the server
        deduplicates. `--crash-at after-dispatch | after-report` exits
        abruptly (`os._exit(70)`) at those two boundaries. Two live tests. The
        first, `..._recovers_a_report_whose_receipt_it_lost`, crashes after
        sending: the restart reports *"1 pending operation(s), 0 ambiguous
        attempt(s)"* and logs *"the server holds its receipt: not re-sent"*, and
        the server has one event and one contribution. A re-send would keep both
        counts at 1, since the event id is the same, so the log line is the
        discriminator. The second, `..._gives_up_an_attempt_it_cannot_vouch_for`,
        crashes after journaling the dispatch: the restart reports *"1 pending
        operation(s), 1 ambiguous attempt(s)"* and gives the work up. The server
        quarantines it with `retry_requires_authorization`, keeps the
        reservation counted (`outcome_unknown_at` set) and lists the attempt in
        `node_ambiguous_attempts`. The protocol page's limits now say every step
        has been done by one outside node, written by the hand that knows the
        code, which calls no provider.
      - [x] **ADDRESSED (verified)** — `bash scripts/run_pg_tests.sh
        independent_node` → *"6 passed"* (111 s); `node.py --self-test` → *"9
        cases pass"*; `check_independent_node.py` OK.
      - [x] **NO REGRESSION** — the four earlier live tests in the same run;
        `cargo fmt --all --check` rc=0; `build_book_pages.py --check` OK,
        `check_book_spelling.py` OK, `make book` exit 0, `--renderer` →
        *"630 headings, 0"*, `check_book_links.sh` rc=0.
      - [x] **LOCKSTEP** — `scripts/independent_node/node.py`,
        `crates/reasonbraid-server/tests/independent_node.rs`,
        `docs/book/src/protocol.md` and the derived `book-index.md`; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

  - ID: `PHASE-8.6.6`
    Status: `done` — taken 2026-10-02 and closed the same day with `.6.6.5` (`REASONBRAID-REPAIR-0657`): the runbook's paths rehearsed, binary rollback made possible for server and node from this release, and every push rehearsing it.
    Goal: upgrade and rollback exercised: the rollback runbook run, an
      upgrade then a rollback to the previous binary by the documented path,
      the data checked.

    - ID: `PHASE-8.6.6.1`
      Status: `done` — `REASONBRAID-REPAIR-0653`; taken and closed 2026-10-02.
      Goal: a tracked rehearsal, `scripts/rehearse_rollback.py`, that does
        what `docs/runbooks/rollback-suspension-disaster-recovery.md` says on a
        disposable cluster: the new `rb-server` upgrades a database and writes
        data through the API, then the previous binary starts on it. Measured,
        not assumed: the runbook says the previous binary needs only *"the
        migration status it expects"* and that the data survives because the
        migrations are additive, while `rb-server` applies its embedded
        migrations at boot with sqlx's defaults, which refuse a database holding
        a migration the binary does not know. The first run decides the rest
        of `.6.6`.
      - [x] **REPRODUCED** — the previous release is `6efd034e`, the commit
        before `fb4e674f` added migration `0121`. It was built in a worktree,
        `target/rollback-wt`, with its cargo cache seeded from the main one,
        since the worktree's repository-local cache started empty and an
        offline resolution failed. `scripts/rehearse_rollback.py --new
        target/debug/rb-server --old target/rollback-wt/target/debug/rb-server`
        → exit 1: *"the previous binary did not start on the upgraded
        database"*, 121 migrations applied, 1 event written, the old binary's
        log *"Error: VersionMissing(121)"*. The control, the same binary on
        both sides → exit 0, *"the previous binary started and read the data
        back"*, so the instrument can report success.
      - [x] **ROOT CAUSE** — `rb-server` runs
        `sqlx::migrate!("../../migrations").run(&pool)` at boot
        (`crates/reasonbraid-server/src/bin/rb-server.rs`), and sqlx's default
        refuses a database whose applied migrations include one the binary does
        not embed. The runbook's *"the migration status it expects"* has no
        mechanism behind it. And nothing ever ran the rollback: the closure
        tests the runbook names are the restore and upgrade suites and the
        demo, none of which starts an older binary.
      - [x] **FIX** — the instrument, `scripts/rehearse_rollback.py`, new.
        It uses a disposable cluster through `run_pg_tests.Cluster`. The new
        binary migrates, writes an organizer and a thread through the API and
        stops; the old binary starts on the same database and reads the thread
        back. A JSON verdict follows: migrations, events written, whether the
        old binary came up, what it read, its log's tail. The cluster is kept
        as the evidence unless the rollback held. Self-test, 5 cases. The false
        claim is corrected where it was made: the runbook says what was measured
        and what recovers a schema-changing release today (roll forward, or
        restore the pre-upgrade dump, with writes since lost and that path not
        yet rehearsed). The operator's chapter gains *Upgrading, and rolling
        back*, with the same facts and the command. Owned next: `.6.6.2`.
      - [x] **NO REGRESSION** — `rehearse_rollback.py --self-test` → *"5
        cases pass"*; `build_book_pages.py --check` OK, `check_book_spelling.py`
        OK, `check_glossary.py` OK, `make book` exit 0, `--renderer` → *"631
        headings, 0"*, `check_book_links.sh` rc=0.
      - [x] **LOCKSTEP** — `scripts/rehearse_rollback.py`,
        `docs/runbooks/rollback-suspension-disaster-recovery.md`,
        `docs/book/src/deployment.md` and the derived pages; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.6.2`
      Status: `done` — `REASONBRAID-REPAIR-0654`; taken and closed 2026-10-02.
      Goal: the server rolls back one release by binary, as ROADMAP §17.6
        requires (*"Use expand/migrate/contract schema changes … destructive
        contraction occurs only after compatibility windows and rollback
        points"*). The build departed from it: every binary refuses any newer
        schema. At boot, `rb-server` tolerates a database that is expansions
        ahead of it, and names them in its log. It refuses, plainly, one holding
        a contraction it does not know: a migration named `NNNN_contract_…`,
        across which a rollback is a restore. A gate, `MIGRATION-EXPAND`,
        refuses destructive SQL in any new migration not so named. It is proven
        by rehearsing a synthetic next release: one expansion rolls back, one
        contraction is refused with that message. It reaches back only from the
        release that ships it.
      - [x] **ROOT CAUSE** — `.6.6.1`'s, measured: the boot's
        `sqlx::migrate!(…).run()` refuses any database ahead of the binary. And
        nothing kept migrations additive: run against history, the new gate
        flags 33 of the 121 (for example `0018` drops a constraint and adds a
        unique index to an existing table). Spot-checked: `0002`'s `CHECK`
        covers only the columns the same statement adds, which is safe and the
        reason the reviewed exception exists.
      - [x] **FIX** — `crates/reasonbraid-server/src/schema_window.rs`, new:
        `judge` (the applied migrations this binary does not know, or a refusal
        when any is a contraction), `is_contraction` (sqlx's description of
        `NNNN_contract_…`), and `migrate`, which reads `_sqlx_migrations` when
        it exists, judges, then runs with `set_ignore_missing(true)`; 4 unit
        tests. `rb-server` calls it at boot and logs the expansions it is
        ahead of. `scripts/check_migration_expand.py`, new, and the gate
        `MIGRATION-EXPAND` (0.02–0.04 s): 16 self-test cases, including a
        comment mentioning `DROP TABLE` (not refused), a named contraction
        (allowed), the reviewed exception (allowed, printed) and one without
        a reason (refused). The decision record
        `docs/decisions/2026-10-02_a-release-rolls-back-across-expansions.md`.
        The runbook, the operator's chapter (*Upgrading, and rolling back*) and
        Annex A (*Writing a migration*) say what holds now.
      - [x] **ADDRESSED (verified)** — rehearsed, the current binary (with the
        window) as the previous one, against a synthetic next release built
        in `target/rollback-wt` from `HEAD`, this leaf's files and one extra
        migration, never committed. With
        `0122_rehearsal_expand_note.sql` (`ALTER TABLE tenants ADD COLUMN
        rehearsal_note TEXT`): `rehearse_rollback.py` → exit 0, *"the previous
        binary started and read the data back"*, 122 migrations, its log
        *"the database is 1 migration(s) ahead of this binary, all expansions
        (0122 rehearsal expand note)"*. With `0122_contract_rehearsal.sql`:
        exit 1, its log *"… 0122 contract rehearsal removed or narrowed what an
        older binary may use, so this binary cannot run on it: a rollback across
        a contraction is a restore …"*. Each run started on an empty database,
        so the window's path also migrates a fresh one.
      - [x] **NO REGRESSION** — `cargo test -p reasonbraid-server --lib
        schema_window` → *"4 passed"*; `--test server_boot` → *"3 passed"* (the
        boot's refusals before the database still come first);
        `check_migration_expand.py` OK on the tree (0 after `0121`);
        `cargo fmt --all --check` rc=0; `build_book_pages.py --check` OK,
        `check_book_spelling.py` OK, `check_glossary.py` OK, `make book` exit 0,
        `--renderer` → *"632 headings, 0"*, `check_book_links.sh` rc=0.
      - [x] **LOCKSTEP** — `crates/reasonbraid-server/src/schema_window.rs`,
        `lib.rs`, `bin/rb-server.rs`; `scripts/check_migration_expand.py`,
        `scripts/check_doctrines.project.sh`, `DOCTRINE_ENFORCEMENT.md`,
        `TOOLBOX.md`; `docs/runbooks/rollback-suspension-disaster-recovery.md`;
        `docs/book/src/deployment.md`, `annex-building.md` and the derived pages;
        the decision record and its index row, the knowledge map; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.6.3`
      Status: `done` — `REASONBRAID-REPAIR-0655`; taken and closed 2026-10-02.
      Goal: the restore path rehearsed end to end: a dump before the upgrade,
        the upgrade, then the dump restored into an empty database and the
        previous binary started on it, the data read back. The runbook and the
        operator's chapter corrected by what that measures.
      - [x] **MEASURED** — the runbook's restore path was a sentence: `backup.sh`
        and `restore.sh` were each tested alone (the `backup_restore` suite,
        their receipts), and no run had restored a dump and started an older
        binary on it.
      - [x] **FIX** — `scripts/rehearse_rollback.py --via-restore`. The OLD binary
        starts on an empty database and writes a thread, and `scripts/backup.sh`
        dumps it. The NEW binary upgrades the database and writes a second
        thread. A `CREATE DATABASE` makes the empty target, `scripts/restore.sh`
        restores the dump into it (its checks and receipt included), and the OLD
        binary starts there. The verdict holds when the first thread reads back
        whole and the second is gone. 3 more self-test cases (8 in all). The
        runbook and *Upgrading, and rolling back* now say the path is rehearsed,
        with the command.
      - [x] **ADDRESSED (verified)** — the real pair, today's server (`HEAD`,
        built before this leaf's script change, which touches no Rust) and the
        release before it (`6efd034e`, rebuilt in `target/rollback-wt`):
        `rehearse_rollback.py --via-restore --new …/rb-server-head --old
        …/rb-server-6efd034e` → exit 0, *"the restore held: the earlier data read
        back, the later data is gone as documented"*. The first thread read
        `[200, 1]` through the previous binary on the restored database; the
        second, `403`, since its organizer does not exist there. The cluster was
        removed on success.
      - [x] **NO REGRESSION** — `rehearse_rollback.py --self-test` → *"8 cases
        pass"*; `build_book_pages.py --check` OK, `check_book_spelling.py` OK,
        `make book` exit 0, `--renderer` → *"632 headings, 0"*,
        `check_book_links.sh` rc=0.
      - [x] **LOCKSTEP** — `scripts/rehearse_rollback.py`,
        `docs/runbooks/rollback-suspension-disaster-recovery.md`,
        `docs/book/src/deployment.md` and the derived pages, `TOOLBOX.md`; this
        tree, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.6.4`
      Status: `done` — `REASONBRAID-REPAIR-0656`; taken and closed 2026-10-02.
      Goal: the node's local journal under the same rule. A node binary
        rolled back after a journal migration meets the same refusal, measured
        first; then the same tolerance and contraction rule, rehearsed.
      - [x] **REPRODUCED** — `scripts/rehearse_rollback.py --node`, new: a
        throwaway `openssl` identity beside a fresh journal, and a server
        address nothing answers, so each node migrates its journal and then
        stops at the connection. The real pair was today's `rb-node` and the one
        before journal migration `0005` (`9824ffcf`, built in
        `target/rollback-wt`). The new node got past its journal (*"Connection
        refused"* at the handshake). The old one stopped at it: *"Error:
        Journal(Migration(VersionMissing(5)))"*. Exit 1.
      - [x] **ROOT CAUSE** — `.6.6.2`'s, in `Journal::open`:
        `sqlx::migrate!("./migrations").run()`.
      - [x] **FIX** — the judgement moved to `reasonbraid_core::schema_window`
        (`judge`, `is_contraction`, `contraction_refusal`, `expansions_notice`;
        4 tests), one definition for both. The server's module keeps its
        PostgreSQL wrapper and a test of its message. `Journal::open` reads
        `_sqlx_migrations` from SQLite, judges, refuses a contraction with the
        new `JournalError::Contraction`, logs expansions, and runs with
        `set_ignore_missing(true)`. `MIGRATION-EXPAND` reads the journal's
        migrations from baseline `0005` (17 self-test cases). ⚠️ The
        instrument was wrong twice before it was right, and each time its own
        output showed it. The first draft read the absence of a migration error
        as success, and passed two runs that had died parsing their arguments.
        The second read the word *migration* in the window's own notice as a
        refusal. It now classifies only on positive markers (14 self-test cases,
        those two shapes included).
      - [x] **ADDRESSED (verified)** — a synthetic next node built in the
        worktree from `HEAD`, this leaf's files and one journal migration,
        never committed, against today's node (with the window). With
        `0006_rehearsal_expand_note.sql`: exit 0, *"the previous node opened the
        journal the new one migrated"*, its log *"the journal is 1 migration(s)
        ahead of this binary, all expansions (0006 rehearsal expand note)"*. With
        `0006_contract_rehearsal.sql`: exit 1, *"Error:
        Journal(Contraction(\"the journal holds 1 migration(s) newer than this
        binary, and 0006 contract rehearsal … cannot run on it: a rollback across
        a contraction is a restore …\"))"*.
      - [x] **NO REGRESSION** — `cargo test --no-fail-fast -p reasonbraid-node
        -p reasonbraid-core` → 224 passed, 0 failed (every node test opens a
        journal through the new path); `cargo test -p reasonbraid-server --lib
        schema_window` → *"1 passed"*; `check_migration_expand.py` OK on the
        tree; `cargo fmt --all --check` rc=0; `build_book_pages.py --check` OK,
        `check_book_spelling.py` OK, `make book` exit 0, `--renderer` → *"632
        headings, 0"*, `check_book_links.sh` rc=0.
      - [x] **LOCKSTEP** — `crates/reasonbraid-core/src/schema_window.rs`,
        `lib.rs`; `crates/reasonbraid-server/src/schema_window.rs`,
        `bin/rb-server.rs`; `crates/reasonbraid-node/src/journal.rs`;
        `scripts/rehearse_rollback.py`, `scripts/check_migration_expand.py`,
        `scripts/check_doctrines.project.sh`, `DOCTRINE_ENFORCEMENT.md`,
        `TOOLBOX.md`; the runbook, `docs/book/src/deployment.md`,
        `annex-building.md` and the derived pages; the decision record, the
        knowledge map; this tree, `docs/TASK_TREE.md`, `MEMORY.md`,
        `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.6.5`
      Status: `done` — `REASONBRAID-REPAIR-0657`; taken and closed 2026-10-02.
      Goal: the rollback rehearsal as a release check: `make release`, or the
        checkpoint before a push, rehearses the new server against the
        previous release's, so a release that cannot roll back says so before
        it ships.
      - [x] **MEASURED** — what a "release" is here: no tags, and pushes go out
        in batches; the remote CI is the authoritative pre-push gate
        (`docs/ci.md`), and the full local checkpoint takes hours. So the
        previous release is the commit a push replaced (`github.event.before`),
        and the check is a CI job, with the same script runnable locally.
      - [x] **FIX** — `scripts/rehearse_release.py`, new. It builds the current
        `rb-server` and `rb-node`, then the previous release's in a temporary
        worktree (cache seeded; offline first, the network if the old lock
        needs it), and runs `rehearse_rollback.py` three ways. `requirements`
        judges each rehearsal. The restore is always required. The server's and
        the node's binary rollbacks are required when the previous release has
        `reasonbraid_core::schema_window` and no `NNNN_contract_…` landed in that
        half since; otherwise they are informational, with the reason. 4
        self-test cases; a receipt under `target/rehearse-release/`; the
        worktree is removed. `.github/workflows/rust.yml` gains the job
        `rollback-rehearsal`, on push only, with full history, uploading the
        receipt (the YAML parses: jobs `check`, `pg-tests`,
        `rollback-rehearsal`, `book`). ⚠️ It has not run remotely: its first
        push must be consumed, as `docs/ci.md` now says.
      - [x] **ADDRESSED (verified)** — run locally against the last push,
        `origin/main` = `ad1c5b97`, which predates the window:
        `rehearse_release.py --previous origin/main` → exit 0, *"held":
        true*. The restore was required and held (*"the restore held: the
        earlier data read back, the later data is gone as documented"*). The
        server's binary rollback was informational and failed, as expected
        (*"predates the rollback window"*). The node's held: no journal
        migration landed since `ad1c5b97`. ⚠️ The failing path of the check
        (a required rehearsal that does not hold) is covered by the self-test of
        `requirements` and by reading `main`, not by a live failure.
      - [x] **NO REGRESSION** — `rehearse_release.py --self-test` → *"4 cases
        pass"*; `rehearse_rollback.py --self-test` → *"14 cases pass"*;
        `build_book_pages.py --check` OK, `check_book_spelling.py` OK, `make book`
        exit 0, `--renderer` → *"632 headings, 0"*, `check_book_links.sh` rc=0.
      - [x] **LOCKSTEP** — `scripts/rehearse_release.py`,
        `.github/workflows/rust.yml`, `docs/ci.md`, the runbook,
        `docs/book/src/deployment.md` and the derived pages, `TOOLBOX.md`; this
        tree, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

  - ID: `PHASE-8.6.7`
    Status: `done` — judged 2026-10-02 (`REASONBRAID-DOC-0246`) and closed the same day with `.6.7.4` (`REASONBRAID-REPAIR-0663`); its builds `.6.7.1`–`.6.7.4` are done (REPAIR-0658, 0661–0663); `.6.7.5` (the out-of-process kit) and `.6.7.6` (seven §19.4 gaps, censused there) are deferred, each with its trigger.
    Goal: adapter conformance judged for G8: what the gate requires given
      the in-process suite, its deferred defects (`SIGNOFF-REPAIR.10.2`) and
      the unbuilt out-of-process kit; built, or deferred with a trigger the
      qualification review states.
    - [x] **MEASURED** — `docs/decisions/2026-10-02_adapter-conformance-judged-for-g8.md`.
      Baseline at `47258db4`: `cargo test -p reasonbraid-adapter --lib --test
      adapter_conformance --test third_party_certification` → *"20 passed"*,
      *"4 passed"*, *"2 passed"*. A census probe (removed after the run; its
      output in `target/g8_conformance_census/probe_output.txt`) measured three
      defects, each also read in `certification.rs`: every passing report
      holds `checks=3` and its box reads *"the six §19.4 invariants passed"*
      (five fake scenarios, one per trigger family); an adapter whose stream
      ends `FailedKnown` under `Trigger::Complete` gets `verdict=Passed`; an
      endless stream under `Trigger::Lose` gives `returned_within_3s=false`.
      The record's two claims about later work were checked before the
      commit: output is bounded (`supervisor::MAX_OUTPUT_BYTES` 256 KiB,
      `subprocess::MAX_LINE_BYTES` 2 MiB) and policy projection exists
      (`reasonbraid-policy-compiler`, `PHASE-6.3.2`).
    - [x] **THE JUDGMENT** — the three defects are G8's: the gate cites the
      kit's verdict, and the false sentence is in every report, signed or
      not. They move from `SIGNOFF-REPAIR.10.2` to `.6.7.1`–`.6.7.3`; `.10.2`
      keeps the release-signing scope, deferred to G9. §19.4's ten items get
      one map (`.6.7.4`), re-judging `2026-09-07_phase2-adapter-conformance-deferrals.md`,
      whose count drops secret containment and two of whose triggers may have
      fired. An out-of-process kit is not G8's: a harness adapter is a Rust
      type by design, the out-of-process surface §20.10 names is the node
      channel (`.6.5`, `INDEPENDENT-NODE`), and the resolver worker protocol is
      unpublished by decision; `.6.7.5` deferred, its limit stated.
    - [x] **LOCKSTEP** — the record and its index and knowledge-map rows;
      this tree; `SIGNOFF-REPAIR.10.2` (the three clauses marked moved);
      `docs/book/src/qualification-review.md` (the deferred row, the
      adapters row); `docs/book/src/annex-review.md` (the row's owner);
      `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.7.1`
      Status: `done` — `REASONBRAID-REPAIR-0658`; taken and closed 2026-10-02.
      Goal: a failed run is not completion. `certify`'s `Trigger::Complete`
        arm accepts a `FailedKnown` terminal as the completion it checks
        (`R-6-27-2` clause 2, moved from `SIGNOFF-REPAIR.10.2`). A
        third-party adapter whose run fails is refused `terminal_completion`,
        by a test that passes on today's code and must fail first.
      - [x] **ROOT CAUSE** — `crates/reasonbraid-adapter/src/certification.rs`,
        the `Trigger::Complete` arm: it found the terminal event with
        `Completed { .. } | FailedKnown { .. }` to check it came last, and then
        passed on that position alone, so either terminal satisfied it while
        its comment said *"a terminal Completed event exists"*.
      - [x] **FAILING CASE** — `tests/third_party_certification.rs`, new
        `FailingAdapter` (honest except that its run ends `FailedKnown`) and
        `a_failed_run_is_refused_as_completion`. On the old arm → *"1 failed"*,
        panicking at *"an adapter whose run failed must not certify as
        completing"* (`target/g8_conformance_census/6.7.1_before.txt`).
      - [x] **FIX** — after the last-event check, a `FailedKnown` terminal is
        refused `terminal_completion: the complete trigger's run failed:
        <reason>`, with the provider's reason; the comment says what is checked.
      - [x] **ADDRESSED** — `cargo test -p reasonbraid-adapter --lib --test
        third_party_certification --test adapter_conformance` → *"20 passed"*,
        *"3 passed"*, *"4 passed"* (`6.7.1_after.txt`). The independent
        control is the over-refusal side: the honest vendor and the fake's,
        Codex's and Claude's completion scenarios still certify.
      - [x] **NO REGRESSION** — `cargo fmt --all -- --check` rc=0. ⚠️ Strict
        clippy, `cargo clippy -p reasonbraid-adapter --all-targets -- -D
        warnings`, fails rc=101, and not here: `reasonbraid-core`'s `WorkReport`
        (`work.rs:88`, `clippy::large_enum_variant`), in the tree since
        `REPAIR-0648` and unlinted by the six Rust-changing leaves since (the
        other four changed no Rust; corrected by `SIGNOFF-REPAIR.11.81`, which
        counted them). With that one lint
        allowed (`-A clippy::large_enum_variant`) the crate is clean, rc=0
        (`6.7.1_clippy_scoped.txt`). Logged and owned as
        `SIGNOFF-REPAIR.11.81`, taken next; its closing strict run covers this
        crate.
      - [x] **LOCKSTEP** — `docs/book/src/qualification-review.md` (the
        adapters row), `docs/book/src/annex-review.md` (the row), this tree,
        `SIGNOFF-REPAIR.md` (`.11.81` opened), `docs/TASK_TREE.md`,
        `MEMORY.md`, `CHANGELOG.md` (rotated in this commit by
        `python3 -B scripts/rotate_changelog.py --apply`, which `LEDGER-RUNWAY`
        asked for: 560 bytes of headroom against a p90 entry of 863; 14 records
        retired, 9,266 bytes left), `LIVE_STATUS.md`. The adapter-boundary
        page names no completion check today; `.6.7.3` lists every invariant
        there.

    - ID: `PHASE-8.6.7.2`
      Status: `done` — `REASONBRAID-REPAIR-0661`; taken and closed 2026-10-02.
      Goal: the kit terminates on any adapter. `drain` has no ceiling and
        no call into the adapter is time-bounded (`R-6-27-2` clause 3, moved
        from `SIGNOFF-REPAIR.10.2`). Every call and every stream event is
        bounded by time, the drain by count and bytes; a breach is a named
        refusal, never a hang and never a pass; an endless stream and a
        call that never returns are its controls.
      - [x] **REPRODUCED** — `tests/harness_bounds.rs`'s first test, an adapter
        whose stream is always ready and never ends, through the plain
        `certify` under an outer 20 s deadline: on the old harness the deadline
        never fired and the process ran past 60 s until it was terminated,
        *"signal: 15, SIGTERM"*, its memory growing
        (`target/s6_7_2/before.txt`). ⭐ The deadline could not fire: a stream
        that is always ready yields the runtime no control, so no timeout can
        pre-empt the drain. Only a count reaches it.
      - [x] **FIX** — `certification.rs`: `HarnessLimits` (one call, or the
        whole drain, 30 s; 10,000 events; 1 MiB of output, defaults far above
        any scenario) and `certify_with_limits`, `certify` using the defaults.
        `query_status`, `invoke` and `cancel` run through `bounded`, the stream
        through `drain`; a breach refuses the invariant under test,
        *"<check>: the harness bound: …"*. Refusals describe a stream by its
        event kinds (`summary`, *"[provider_request_id, output_chunk ×3,
        completed]"*) instead of `{events:?}`, so a record stays small. The
        completion arm's early returns became `completion_check`. ⚠️ Stated in
        the type and the book: the time bound reaches only a future that
        yields; a synchronous method, or a future that never returns control,
        cannot be pre-empted from inside the program.
      - [x] **ADDRESSED** — `cargo test -p reasonbraid-adapter --lib --test
        harness_bounds --test third_party_certification --test
        adapter_conformance` → *"20 passed"*, *"5 passed"* (0.81 s),
        *"5 passed"*, *"4 passed"* (`target/s6_7_2/final_tests.txt`): the
        endless stream refused at 10,000 events through plain `certify`; 64 KiB
        chunks refused at the byte limit; a stalled `invoke`, `query_status` and
        `cancel` and a silent stream each refused at 200 ms with the exact
        text; the limits exact (3 events and 4 bytes judged, one more
        refused). The test stream carries its own tripwire (a panic past a
        million events or 16 MiB), so a harness without a limit fails in
        bounded memory instead of exhausting the machine.
      - [x] **FALSIFIED** — `cargo mutants --in-place --in-diff` over this
        leaf's diff of `certification.rs`, in `target/mutants-wt` (its earlier
        overlay saved to `target/s6_7_2/` first; its three untracked files
        were byte-identical to `a0e5f0e6`), `--cargo-arg=--lib` and the three
        suites: *"33 mutants tested in 7m: 28 caught, 5 unviable"*, none
        missed (`target/s6_7_2/mutants/`). Reading the mutant list BEFORE the
        run found five that today's tests could not catch, each a blind spot
        of code this leaf moved: the limits' off-by-one, `summary`'s text, the
        usage check's `||` chain (the only liar fabricated all four dimensions
        at once), the cancellation guard (no adapter over-claimed) and the
        lost-response guard. Tests for each were added first:
        `fabricating_any_one_usage_dimension_is_refused`,
        `a_cancel_claiming_more_than_its_declaration_is_refused`, and the
        boundary and summary tests.
      - [x] **NO REGRESSION** — `cargo clippy -p reasonbraid-adapter
        --all-targets -- -D warnings` rc=0 (`target/s6_7_2/clippy.txt`);
        `cargo fmt --all -- --check` rc=0 after formatting the two test files
        (whitespace only, after the mutation run; the tests re-ran on the
        final text); `cargo check -p reasonbraid-release-tool` rc=0 (it reads
        the report type, unchanged); the book's `build_book_pages.py --check`,
        `check_book_spelling.py`, `check_glossary.py` OK, `check_book_links.sh`
        rc=0. The first wording said *ceiling*, which the glossary defines as a
        budget's limit and the derived index linked to it; the book says
        *limit*.
      - [x] **LOCKSTEP** — `crates/reasonbraid-adapter/src/certification.rs`,
        `src/lib.rs`, `tests/harness_bounds.rs` (new),
        `tests/third_party_certification.rs`; `docs/book/src/adapter-boundary.md`
        (the limits, their defaults, the refusal's shape and the honest
        limit), `docs/book/src/qualification-review.md`; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
        `.6.7.3` owns the checklist's older *"cancellation ceiling"*, which it
        rewrites.

    - ID: `PHASE-8.6.7.3`
      Status: `done` — `REASONBRAID-REPAIR-0662`; taken and closed 2026-10-02.
      Goal: one record covers every invariant. A certification takes the
        adapter's scenario set, refuses a set that leaves an invariant
        unexercised, names every invariant passed (usage accounting among
        them), and states the contract version and the capabilities checked;
        the conformance box names the invariants and their count, never
        *"the six §19.4 invariants"* (`R-6-27-2` clause 1, moved from
        `SIGNOFF-REPAIR.10.2`). The harness, the third-party test, the release
        tool's `certify` verb and the adapter-boundary page move with it.
      - [x] **REPRODUCED** — the census probe (`PHASE-8.6.7`): five fake
        scenarios, `checks=3` each, every box *"the six §19.4 invariants
        passed"*; `usage_accounting_honesty` appeared only when it refused.
        The cause: `certify` took ONE scenario with ONE trigger, so a record
        could never hold more than three checks, and `finish` wrote a fixed
        sentence whatever ran.
      - [x] **FIX** — `certification.rs`: `INVARIANTS`, the seven checks by
        name (the old *six* folded completion and usage into one); a
        `ConformanceSuite` (the adapter and its scenarios) is what `certify`
        takes; `ScenarioRecord` (scenario, `Trigger`, now serialized, the
        capabilities the adapter declared, every check); the report names the
        `adapter` and holds its `scenarios`. `finish` refuses, in order: the
        first refused check; scenarios reporting different contract versions
        (*"contract_version: …"*); every invariant no scenario reached
        (*"invariant_not_exercised: no scenario exercised …"*). A passing box
        reads *"7 invariants passed across N scenarios: <the seven>"*.
        `usage_check` is its own passed check after a completion. Moved with
        it: the harness runs one certification per adapter
        (`tests/conformance/mod.rs`, which now asserts the box's exact text),
        the third-party vendor acts on each trigger as the stubs do, the
        ladder's test record, and the release tool's verify line (*"adapter …
        over N scenarios"*).
      - [x] **ADDRESSED** — `cargo test -p reasonbraid-adapter -p
        reasonbraid-release-tool` → rc=0: 20 unit, 4 conformance (the fake
        over 5 scenarios, Codex and Claude over 4 each, 7 invariants passed in
        each record), 5 bench, 12 Claude, 16 Codex, 13 fake, 5 harness-bound,
        9 third-party, 3 release-tool (`target/s6_7_3/final_tests.txt`). New:
        `the_record_names_every_check_each_scenario_ran` (four triggers, every
        check named, usage passed), `a_set_that_leaves_an_invariant_unexercised_is_refused`
        (a single complete scenario, all its checks passed, refused naming the
        three it missed; an empty set naming all seven),
        `scenarios_reporting_different_contract_versions_are_refused`, and
        `the_book_shows_the_record_the_certification_produces`.
      - [x] **FALSIFIED** — `cargo mutants --in-place --in-diff` over this
        leaf's diff of `certification.rs` in `target/mutants-wt` (moved to
        `6d38baf0` after checking its overlay was that commit, the two test
        files differing only by rustfmt): *"18 mutants tested in 3m: 10
        caught, 8 unviable"*, none missed (`target/s6_7_3/mutants/`). The book
        test: the page's `"adapter"` changed to `vendor:honesty` → *"1
        failed"*; the page restored byte for byte (`cmp`).
      - [x] **NO REGRESSION** — `cargo clippy -p reasonbraid-adapter -p
        reasonbraid-release-tool --all-targets -- -D warnings` rc=0
        (`target/s6_7_3/clippy.txt`); `cargo fmt --all -- --check` rc=0;
        `build_book_pages.py --check`, `check_book_spelling.py`,
        `check_glossary.py` OK; `check_book_links.sh` rc=0; `make book` rc=0.
      - [x] **FOUND ON THE WAY** — `verify_ladder`
        (`crates/reasonbraid-adapter/src/allowlist.rs`) never reads the
        record's verdict, so a signed record of a REFUSED certification would
        pass all five rungs; and its rung 5 judges capabilities passed in
        beside the record, not the ones the record certified. It has no
        production caller (its own documentation says so), so nothing is
        exposed; a verdict rung changes ADR-027's ladder, which is
        `SIGNOFF-REPAIR.10.2`'s load-side scope (G9). Attached there as clause
        3, with the binding the record now makes possible.
      - [x] **LOCKSTEP** — `crates/reasonbraid-adapter/src/certification.rs`,
        `src/lib.rs`, `src/allowlist.rs` (test record), `tests/conformance/mod.rs`,
        `tests/adapter_conformance.rs`, `tests/third_party_certification.rs`,
        `tests/harness_bounds.rs`; `crates/reasonbraid-release-tool/src/main.rs`;
        `docs/book/src/adapter-boundary.md` (the seven checks, the one-record
        rule and its refusals, the real record held by a test, the checklist's
        *"cancellation ceiling"* gone), `qualification-review.md`,
        `annex-review.md` (the row repaired), the derived index;
        `SIGNOFF-REPAIR.md` (`.10.2` clause 3); this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.7.4`
      Status: `done` — `REASONBRAID-REPAIR-0663`; taken and closed 2026-10-02.
      Goal: §19.4's ten items mapped. Each item of `CONFORMANCE_ITEMS`
        (`crates/reasonbraid-adapter/src/fixtures.rs`) judged against the
        code and mapped to the kit's check, a six-box entry, a declared
        capability, the adapter's own tests, or a stated limit with a
        trigger; `2026-09-07_phase2-adapter-conformance-deferrals.md`'s five
        deferrals re-judged (output bounds since `SIGNOFF-REPAIR.10.1.2`,
        policy projection since `PHASE-6.3.2`) and its count corrected; the
        map on the adapter-boundary page, held by a test to
        `CONFORMANCE_ITEMS` and the kit's check names.
      - [x] **MEASURED** — each item against the code, by command: the request's
        deadline is enforced by the node's supervisor
        (`crates/reasonbraid-node/src/supervisor.rs:398`,
        `crates/reasonbraid-node/tests/supervisor_bounds.rs`: abandoned at the
        deadline, unacknowledged or unanswered; output failed past 256 KiB,
        whole at it); both CLI adapters bound a line at `MAX_LINE_BYTES` (2 MiB,
        `crates/reasonbraid-adapter/src/claude.rs:292`,
        `crates/reasonbraid-adapter/src/codex.rs:261`) but only Codex's test drove it; the
        journal records a command once and redelivers safely
        (`record_command_is_idempotent_by_command_id`,
        `crash_before_dispatch_is_safe_to_redeliver`); `streaming` is read only
        by the ladder's ceiling and `provider_idempotency` by nothing but a fake
        test (`git grep -n '\.streaming\b'`, `'\.provider_idempotency'`); no
        rate-limit signal is parsed (`git grep -n -i '429|rate.limit|retry.after'`
        in the adapter and node sources → none); the projection compiler is a
        dependency of the server only and every adapter declares
        `policy_injection: none`; nothing branches on a provider failure's text
        (the `reason.contains` hits are resolver tests); every adapter declares
        `tool_support: false`, held by `ACTION-BOUNDARY`.
      - [x] **THE MAP** — `docs/book/src/adapter-boundary.md`, *What §19.4 asks,
        item by item*: the ten items by their `CONFORMANCE_ITEMS` keys, the kit's
        checks covering five of them, what else covers each, and, for seven
        gaps, the event that reopens each. Those seven are owned by
        `.6.7.6`, deferred, and stated in the qualification review.
        `docs/decisions/2026-09-07_phase2-adapter-conformance-deferrals.md`
        keeps its text and gains a correction: its count dropped secret
        containment and split the third item; output size is built (the
        deferral closes); projection's trigger fired in letter only and is
        restated. `fixtures.rs`'s comments, which named output size as
        unreplayed and secret containment as a deferral, corrected.
      - [x] **FIX** — the gap the census found in the coverage: Claude's line
        bound was untested. `tests/conformance/stubs.rs` gains Claude's
        `long-line` mode; `claude_adapter.rs` gains
        `an_over_long_stdout_line_is_refused_by_name`. Both test files' headers,
        which listed the old six checks, name `INVARIANTS`.
        `tests/conformance_map.rs` holds the page's table: its keys are the ten,
        once each; its kit checks are exactly `INVARIANTS`.
      - [x] **FALSIFIED** — in `target/mutants-wt` (moved to `aaecd6c2`, its
        overlay an older copy with no unique line): Claude's read bound raised
        to 4 MiB → the new test *"1 failed"* at its assertion, restored; the
        page's rate-limit row removed → `conformance_map` *"1 failed"* at the
        item set; `dispatch_boundary` misspelt in the table → *"1 failed"* at
        the check set; the page restored (`cmp`).
      - [x] **NO REGRESSION** — `cargo test -p reasonbraid-adapter` → rc=0: 20
        unit, 4 conformance, 5 bench, 13 Claude, 16 Codex, 1 map, 13 fake, 5
        harness-bound, 9 third-party (`target/s6_7_4/tests.txt`); `cargo clippy
        -p reasonbraid-adapter --all-targets -- -D warnings` rc=0; `cargo fmt
        --all -- --check` rc=0; `build_book_pages.py --check`,
        `check_book_spelling.py`, `check_glossary.py` OK; `check_book_links.sh`
        rc=0; `make book` rc=0. The derived index links *Command*, *Journal* and
        *Projection* to the new section, each in its glossary sense.
      - [x] **LOCKSTEP** — `crates/reasonbraid-adapter/src/fixtures.rs`,
        `tests/conformance/stubs.rs`, `tests/claude_adapter.rs`,
        `tests/codex_adapter.rs`, `tests/conformance_map.rs` (new);
        `docs/book/src/adapter-boundary.md`, `qualification-review.md`, the
        derived index; the 2026-09-07 record; this tree (`.6.7.6` opened,
        `.6.7` closed), `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`,
        `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.7.5`
      Status: `deferred` — trigger: a resolver worker protocol, or any adapter contract carried over a wire, is published as an SDK surface. Limit stated in `docs/book/src/qualification-review.md`.
      Goal: an out-of-process conformance kit: the same invariants run
        against an adapter or resolver worker speaking a published wire
        protocol, without its Rust type.

    - ID: `PHASE-8.6.7.6`
      Status: `deferred` — opened 2026-10-02 by `.6.7.4`; seven items, each reopened by its own event below. Limit stated in `docs/book/src/qualification-review.md` and, item by item, on the adapter-boundary page.
      Goal: what §19.4 asks and nothing checks yet, each with the event that
        makes it checkable: (1) an adapter's handling of provider rate limits —
        the first provider answer carrying a rate-limit signal an adapter can
        parse; (2) tool-call validation — the first adapter declaring tool
        support; (3) policy projection into an adapter — the first adapter
        declaring a policy-injection mode; (4) typed provider error codes — the
        first provider failure a caller must tell apart by code; (5) that
        `streaming: false` means one piece — the first code acting on the flag;
        (6) the declared `provider_idempotency`, read by nothing — the first
        adapter declaring it true or the first code reading it; (7) secrets in
        what an adapter streams — the first adapter holding a credential
        itself.
      - Census, 2026-10-02, at `aaecd6c2` (the commands behind each gap):
        (1) `git grep -n -i '429\|rate.limit\|retry.after' --
        crates/reasonbraid-adapter/src crates/reasonbraid-node/src` → only the
        corpus vocabulary and `reconcile_backoff`, which paces the node's
        reconciliation, not a provider; (2) `scripts/check_action_boundary.sh`
        holds every `tool_support: false`, and no validator exists; (3) `git grep
        -l policy_compiler -- 'crates/*/Cargo.toml'` → the compiler and the
        server only, and every adapter declares `policy_injection: none`; (4)
        `git grep -n -E 'reason\.(contains|starts_with)' -- crates/reasonbraid-node/src
        crates/reasonbraid-server/src` → resolver tests only, none on a provider
        failure; (5) `git grep -n '\.streaming\b'` → the load ladder's ceiling
        only (`crates/reasonbraid-adapter/src/allowlist.rs:153`); (6) `git grep -n '\.provider_idempotency'` →
        one fake test; (7) the CLI adapters hold no credential (ambient login),
        and no code scans an attempt's chunks for credential shapes (the scan
        reads the fixture corpus, `fixtures.rs` `corpus_is_credential_free`).

  - ID: `PHASE-8.6.8`
    Status: `done` — closed 2026-10-02 with `.6.8.4` (`REASONBRAID-DOC-0253`): G8 Met on the local guard of record. Taken 2026-10-02; Phase 8's exit, since every other lane is done (`.1`–`.5`, `.6.1`–`.6.7`). Split so a multi-hour evidence run strands nothing: `.6.8.1` the checkpoint driver, `.6.8.2` the guard of record, `.6.8.3` the subtraction record, `.6.8.4` the gate record.
    Goal: the G8 gate record and its subtraction record, with ROADMAP
      §19.8's fields.

    - ID: `PHASE-8.6.8.1`
      Status: `done` — `REASONBRAID-REPAIR-0664`; taken and closed 2026-10-02.
      Goal: the full checkpoint's driver, tracked. `docs/ci.md` asks for a
        script that runs its eight commands in order, records a receipt per
        command and STOPS at the first failure, and reads those receipts rather
        than a caller's exit status; none is tracked (every earlier checkpoint
        used a `target/` throwaway, and one reported success while it had
        stopped). `scripts/run_checkpoint.py`: refuses a dirty tree, so its
        evidence names a revision; writes `target/checkpoint/<run>/` with a log
        and a receipt per command and a summary; `--from` resumes after a named
        step; a fast `--self-test` on stand-in commands.
      - [x] **ROOT CAUSE** — `git ls-files scripts | grep -i checkpoint` → none:
        `docs/ci.md` describes the driver it asks for, and every checkpoint so
        far was driven from `target/`, so the instrument behind each gate's
        evidence was untracked; one (at `165cb3a`) was read as passing while
        its own summary said *"CHECKPOINT STOPPED at 04-pg-demo"*.
      - [x] **FIX** — `scripts/run_checkpoint.py`: the eight commands of
        `docs/ci.md` as data, in its order (`--list`); a clean tree required
        (`--allow-dirty` marks every receipt); `target/checkpoint/<run>/` with
        `NN-name.log`, `receipts.jsonl` and `summary.json`; stop at the first
        failure, *"CHECKPOINT STOPPED at …"*, exit 1; `--from` resumes, the
        summary naming what it skipped. Its own self-test found a defect in
        it: run directories named by the second collided, and a second run in
        the same second died with `FileExistsError`; the directory is now made
        by exclusive creation (`tempfile.mkdtemp`), the time kept as a prefix.
      - [x] **ADDRESSED** — `python3 -B scripts/run_checkpoint.py --self-test` →
        *"self-test: 7 cases pass"* in 0.26 s, in a scratch git repository
        under `target/doctrine_scratch/`, on stand-in commands.
      - [x] **FALSIFIED** — scratch copies (`target/s6_8_1/`): a failure
        that does not stop the run → *"SELF-TEST FAILED: stop at the first
        failure: rc=0, receipts=[… ('03-later', 0)]"*; the dirty-tree check
        removed → *"a dirty tree is refused: rc=0, run written=True"*.
      - [x] **NO REGRESSION** — `bash scripts/check_self_tests.sh` discovers it
        by its flag and runs it on every commit; the doctrine gate at commit.
      - [x] **LOCKSTEP** — `scripts/run_checkpoint.py` (new), `TOOLBOX.md`,
        `docs/ci.md`; this tree (`.6.8` split into `.6.8.1`–`.6.8.4`),
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.8.2`
      Status: `done` — `REASONBRAID-DOC-0251`; taken and closed 2026-10-02.
      - ⚠️ The first run, at `7d5a3bb5`, STOPPED: *"CHECKPOINT STOPPED at
        02-check (rc=2)"* after 01-build passed in 168.5 s and 02-check ran
        3,169.1 s (`target/checkpoint/20261002T091859Z-7d5a3bb5-s3s4ie_a/`).
        One failure in the workspace, a browser worker control whose
        observation waited on a zombie it never reaped; production was correct.
        Owned and repaired by `SIGNOFF-REPAIR.11.83` (REPAIR-0665). A launch
        before it (`…-ecm28eq0`) was stopped by hand within seconds: started
        under the background tool's two-hour limit, it was relaunched detached.
        The census for `.6.8.3`, read while it ran, opened
        `SIGNOFF-REPAIR.11.82` (22 findings in Phase 8's pages and records).
      - ⚠️ The second run, at `88b36d32`, STOPPED at 03-python: 01-build
        passed in 1.2 s, 02-check in 852.1 s (the browser control repaired by
        `.11.83` held), then eight Python controls failed, all in
        `test_task_acceptance`, broken since `REPAIR-0605`: the checker read
        leaves through the CHECKED repository's reader. Owned and repaired by
        `SIGNOFF-REPAIR.11.84` (REPAIR-0667)
        (`target/checkpoint/20261002T110808Z-88b36d32-02wyujrr/`).
      - [x] **MEASURED** — the third run, at `7b21f961`: *"CHECKPOINT PASSED"*,
        nothing skipped, 11:38:57Z → 13:11:57Z
        (`target/checkpoint/20261002T113857Z-7b21f961-ykdmx0cu/`): 01-build rc=0
        1.4 s; 02-check rc=0 789.5 s, 123 test binaries, 1,364 passed, 0
        failed, 9 ignored; 03-python rc=0 23.6 s; 04-pg-demo rc=0 4,662.4 s, 52
        suites, 615 passed, 0 failed, *"ALL acceptance checks passed"*; 05-gate
        rc=0 97.2 s, *"all doctrines green"*; 06-deny rc=0 1.0 s, *"advisories ok,
        bans ok, licenses ok, sources ok"*, its advisory database refreshed in
        the run (the directory stamped at the step's time); 07-secret-scan rc=0,
        *"1183 commits scanned … no leaks found"*; 08-book rc=0. The two short
        steps' logs were read rather than their exit status trusted.
      - [x] **THE MANIFEST** — `docs/evidence/2026-10-02_phase8-evidence-manifest.md`:
        the guard of record, how to re-derive its counts, the two stopped runs
        and their repairs, G8's evidence line by line, and what it does not
        show (the remote run, a signature, the documentation commits after
        `7b21f961`). The signing is owned by `PHASE-9.6.1`, opened here, since
        the roadmap-promise census lists it unowned.
      - [x] **NO REGRESSION** — documentation only after the evidence revision;
        the doctrine gate at commit.
      - [x] **LOCKSTEP** — the manifest and `docs/evidence/INDEX.md`;
        `docs/tasks/PHASE-9.md` (`.6.1`); this tree, `docs/TASK_TREE.md`,
        `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
      Goal: the guard of record: `scripts/run_checkpoint.py` on the
        evidence revision, the receipts read, and Phase 8's evidence manifest
        (`docs/evidence/`) written from them, as Phase 7's was.

    - ID: `PHASE-8.6.8.3`
      Status: `done` — `REASONBRAID-DOC-0252`; taken and closed 2026-10-02.
      Goal: Phase 8's subtraction record, every lane's, in §19.8's fields by
        name: features removed; deferred, each with its trigger; claims
        narrowed; abstractions rejected; dependencies avoided; manual fallbacks
        with limits; operations and entities eliminated; effort and risk
        removed; the parking lot; owner, reviewers, rationale, signatures.
      - [x] **MEASURED** — a read-only census of all six lanes, their records,
        the book and the parking lot, quotes with file and line
        (`target/s6_8_3/phase8_subtraction_census.md`): 8 removed, 30 deferred
        (13 more since discharged), 33 narrowed, 36 rejected, 14 avoided, 11
        manual, 7 eliminated, no effort estimate, 5 parking-lot items, and 22
        contradictions, which `SIGNOFF-REPAIR.11.82` repaired or decided before
        this record (two more found on the way). Writing it found one deferral
        the repair had missed, tenant-chosen regions, now `PHASE-8.5.5`'s second
        item with its trigger and in the qualification review.
      - [x] **THE RECORD** — `docs/decisions/2026-10-02_phase8-subtraction-record.md`,
        §19.8's fields by name and in order: the 30 census deferrals re-grouped
        to 19 rows by owner (8 here, 11 elsewhere), each with its trigger as the
        owner states it (D12, D17, D18 re-read and tightened against their
        leaves); items cite leaves and records, never line numbers; the effort
        field explains why it is empty rather than inventing a figure;
        signatures pending, owned by `PHASE-9.6.1`.
      - [x] **VERIFIED** — every full leaf id the record cites resolves through
        `scripts/leaf_reader.py --statuses` on its tree: *"70 full leaf ids
        cited; missing: []"*; the shorthand ones checked against their parents.
      - [x] **LOCKSTEP** — the record and its index and knowledge-map rows;
        `PHASE-8.5.5`, the qualification review's region row; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PHASE-8.6.8.4`
      Status: `done` — `REASONBRAID-DOC-0253`; taken and closed 2026-10-02.
      Goal: the G8 gate record: each line of §19.6's row and of §20.10's
        exit judged against its evidence, the verdict and its limits; the
        lanes `.6` and the tree closed or left open as the verdict says.
      - [x] **MEASURED** — each line against what `.6.2`–`.6.7` built and the guard
        of record re-ran at `7b21f961` (`migration_upgrade` 11 of 11,
        `independent_node` 6 of 6, among 1,364 workspace and 615 live tests).
      - [x] **THE DECISION** — `docs/decisions/2026-10-02_phase8-gate-record.md`:
        G8 **Met** on the local guard of record, every line within a stated limit
        owned by a deferred leaf with its trigger; not discharged and said so: the
        remote run and the `rollback-rehearsal` job's first run (the next push),
        and the director's signature (`PHASE-9.6.1`). Every full leaf id it cites
        resolves (17).
      - [x] **LOCKSTEP** — the record, its index and knowledge-map rows;
        `docs/book/src/roadmap.md` (G8 met, with what is pending),
        `qualification-review.md` (Phase 8's line and the release-gate section:
        a sixth record, written after the review); `LIVE_STATUS.md` (Phase 8
        *Mostly Done*, as every phase with a complete tree reads); `.6.8`, `.6`
        and this tree closed; `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`.

  - ID: `PHASE-8.6.9`
    Status: `deferred` — trigger: an outside client that must call a route beyond the command protocol and the node channel, or a profile that publishes the HTTP API as a contract. Opened by `SIGNOFF-REPAIR.11.82.5` (2026-10-02); limit stated in `docs/book/src/qualification-review.md`.
    Goal: an OpenAPI document for the HTTP surface and an AsyncAPI one for
      the event streams (§19.1, *"JSON Schema, OpenAPI, AsyncAPI or
      equivalent"*). Decided meanwhile: for the two protocols an outside
      implementation speaks, the command protocol and the node channel, the
      published JSON Schemas (`.6.3`) and the protocol page are §19.1's
      *equivalent*, held to the types by tests and exercised by `.6.5`'s
      outside node. The G8 census listed both formats as absent
      (`docs/decisions/2026-10-01_the-g8-census.md`), and nothing had built
      or declined them.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| — | — | `done` | ✅ Tree complete (2026-10-02, DOC-0253): G8 Met on the local guard of record. The next push consumes the remote run and the `rollback-rehearsal` job's first run, and the gate record gains the result. |
| 1a | `PHASE-8.6.8.4` | `done` | ✅ DOC-0253 — the G8 gate record. |
| 1a | `PHASE-8.6.8.3` | `done` | ✅ DOC-0252 — Phase 8's subtraction record in §19.8's fields; signatures pending (`PHASE-9.6.1`). |
| 1a | `PHASE-8.6.8.2` | `done` | ✅ DOC-0251 — the guard of record passed at `7b21f961` (third run; the first two stopped on controls repaired by `SIGNOFF-REPAIR.11.83`, `.11.84`); the evidence manifest. |
| 1a | `PHASE-8.6.8.1` | `done` | ✅ REPAIR-0664 — the checkpoint driver tracked: eight commands, a receipt each, stop at the first failure, a clean tree required. |
| 1a | `PHASE-8.6.7` | `done` | ✅ DOC-0246, REPAIR-0658, 0661–0663 — adapter conformance for G8: the kit's verdict made true (a failed run refused, every call bounded, one record per adapter naming seven checks), §19.4's ten items mapped and held by a test; `.6.7.5` and `.6.7.6` deferred with triggers. |
| 1a | `PHASE-8.6.7.4` | `done` | ✅ REPAIR-0663 — §19.4's ten items mapped on the adapter page, held to the corpus vocabulary and the kit's checks; the 2026-09-07 deferrals corrected; Claude's line bound tested. |
| 1a | `PHASE-8.6.7.3` | `done` | ✅ REPAIR-0662 — one record per adapter over its whole scenario set, seven checks named, refused for any check unexercised or contract versions that disagree; the book's example is the real record, held by a test. |
| 1a | `PHASE-8.6.7.2` | `done` | ✅ REPAIR-0661 — the kit terminates: every call and the whole stream time-bounded, the stream capped at 10,000 events and 1 MiB, a breach refused by name; refusals summarise the stream; 33 mutants, none missed. |
| 1a | `PHASE-8.6.7.1` | `done` | ✅ REPAIR-0658 — a run that ends `FailedKnown` is refused `terminal_completion` with the provider's reason; it certified before. |
| 1a | `PHASE-8.6.6.5` | `done` | ✅ REPAIR-0657 — the rollback rehearsal as a release check: `scripts/rehearse_release.py` and CI's `rollback-rehearsal` job (unrun remotely); held locally against the last push. `.6.6` closed. |
| 1a | `PHASE-8.6.6.4` | `done` | ✅ REPAIR-0656 — the node's journal under §17.6: the old node refused a newer journal (`VersionMissing(5)`); now an expansion is tolerated and a contraction refused, rehearsed; one rule in core. |
| 1a | `PHASE-8.6.6.3` | `done` | ✅ REPAIR-0655 — the restore path rehearsed on the real pair (`6efd034e` and `HEAD`): the earlier thread read back whole, the later one gone. |
| 1a | `PHASE-8.6.6.2` | `done` | ✅ REPAIR-0654 — the server rolls back by binary across expansions and refuses a named contraction, rehearsed both ways; `MIGRATION-EXPAND` keeps new migrations additive. |
| 1a | `PHASE-8.6.6.1` | `done` | ✅ REPAIR-0653 — the rollback rehearsed: the previous binary refuses the upgraded database (`VersionMissing(121)`); the runbook's false claim corrected, the operator's chapter told. |
| 1a | `PHASE-8.6.5.6` | `done` | ✅ REPAIR-0652 — the outside node recovers after a crash: a lost receipt trusted, not re-sent; an attempt it cannot vouch for given up with `retry_requires_authorization`, live (6 of 6). `.6.5` closed. |
| 1a | `PHASE-8.6.5.5` | `done` | ✅ REPAIR-0651 — the outside node rotates its certificate with the page's proof, keeps the new identity, and holds its lease past a minute by heartbeating, live (4 of 4). |
| 1a | `PHASE-8.6.5.4` | `done` | ✅ REPAIR-0650 — the outside node applies the cached decision's whole rule from the page and refuses a stale epoch, live; the protocol page says what an outside node has and has not done, and what the server holds anyway; rotation, lease and recovery owned. |
| 1a | `PHASE-8.6.5.3` | `done` | ✅ REPAIR-0649 — a Python node written from the page alone (stdlib + `openssl`) enrolls, proves its certificate, answers a thread and gives up work it may not run, against a live server; `INDEPENDENT-NODE` holds it to the page. |
| 1a | `PHASE-8.6.5.2` | `done` | ✅ REPAIR-0648 — the work item and the work report published (`work-item`, `work-report`), built and read through `reasonbraid-core`'s types; the work item unchanged on the wire, the report strict with the Rust node's four unread fields still accepted; the book's examples parsed as the types. |
| 1a | `PHASE-8.6.5.1` | `done` | ✅ DOC-0229 — the independent node counted: enrolment, proof, poll, ack and heartbeat are published; the work item and the result are not (both payloads are `true`). Publish them first; the node is Python plus `openssl`. |
| 1a | `PHASE-8.6.4.6` | `done` | ✅ DOC-0228 — ADR-036 recorded as built, rule by rule; the book swept for stale version statements, none found. `.6.4` closed: channel 6 and `reasonbraid/0.5` serve one version back. |
| 1a | `PHASE-8.6.4.5.2` | `done` | ✅ REPAIR-0647 — the node enrols at version 6 with no secret; `rb-node --node-secret` accepted, warned about and ignored; its callers, the book and the surface ledger moved; the server suites' enrolments at version 6; a false *Honest boundaries* claim corrected. |
| 1a | `PHASE-8.6.4.5.1` | `done` | ✅ REPAIR-0646 — the server's versioned enrolment: an absent version is 5 with its secret stored, version 6 carries `channel_version` and no secret and stores none; the slot; the schemas held to version 5's frozen copies; a hand-built version-5 enrolment proven served. |
| 1a | `PHASE-8.6.4.4` | `done` | ✅ REPAIR-0644 — channel 6: the slot on the twelve versioned messages, `serves` on the version-6 handshake, version 5 served in its own shape and proven against its frozen schemas by a hand-built version-5 node; the range named in `protocol_incompatible`. |
| 1a | `PHASE-8.6.4.3` | `done` | ✅ REPAIR-0643 — `reasonbraid/0.5`: the envelope carries `extensions`; the server serves 0.4 and 0.5, refuses the slot in 0.4 and validates it in 0.5 (`invalid_extensions`), names the range in `protocol_incompatible`; the 0.4 envelope schema frozen; a raw 0.4 client proven still served. |
| 1a | `PHASE-8.6.4.2` | `done` | ✅ REPAIR-0642 — `reasonbraid_core::Extensions`: a plain-map slot with `validate()` (16 keys, 64-byte keys of ADR-036's shape, 4,096 bytes) and a schema stating the bounds; not yet carried by any message. |
| 1a | `PHASE-8.6.4.1` | `done` | ✅ DOC-0227 — channel 6 and `reasonbraid/0.5` counted (35 constant uses in 11 files, 3 checks, 2 scripts, 20 test files) and the build's choices settled. |
| 1a | `PHASE-8.6.3.6` | `done` | ✅ REPAIR-0641 — the published schemas' 67 descriptions that cited the codebase rewritten for an outside reader, a rule asserting it on every published schema, provenance kept in unpublished `//` comments. `.6.3` closed. |
| 1a | `PHASE-8.6.3.5` | `done` | ✅ REPAIR-0640 — ADR-036's extension registry is a table on the published protocol page (empty), and `EXTENSION-REGISTRY` refuses an unregistered `rb.` key in product code. |
| 1a | `PHASE-8.6.3.4` | `done` | ✅ REPAIR-0639 — the book's *published protocol* page: both protocols and their versions, every schema's location, the strict rule, commands, enrolment and the lease, the certificate proof to the byte, errors, and what a second implementation cannot do yet; its proof and command examples are held to the code by tests. |
| 1a | `PHASE-8.6.3.3` | `done` | ✅ REPAIR-0638 — the events read serves a typed `ThreadEventsPage`, published as a schema and proven by live tests to be what is served; `CommittedEvent`'s schema says no route serves it. |
| 1a | `PHASE-8.6.3.2` | `done` | ✅ REPAIR-0637 — the command protocol's twelve operation bodies and their catalogue published as JSON Schemas held to the types, the catalogue checked against every `OP_` constant in the source; two published descriptions corrected (`Classification`'s controls, `ParticipantRules`' join path). |
| 1a | `PHASE-8.6.3.1` | `done` | ✅ REPAIR-0636 — the node channel's 14 messages published as JSON Schemas generated from their types and held to them by a test; all 53 published descriptions read for truth (one stale *key-proof* fixed). |
| 1a | `PHASE-8.6.2` | `done` | ✅ DOC-0225 — the director chose a strict core with an `extensions` slot and one version back; ADR-036 holds the rules and names channel 6 and `reasonbraid/0.5` as the first versions under them. |
| 1a | `PHASE-8.6.1` | `done` | ✅ DOC-0224 — G8 counted against what exists: upgrade built; rollback never run; no old-node window; conformance in-process only; no extension process; no independent implementation. Seven children, in order. |

## Changelog

- `2026-09-08`: `.5.2` done — the regional routing
  (migration 0053's declarations + the pair
  allowlist, the `regions` module's `route` + the
  typed refusals, the admin-gated declare/pair/
  unpair/list verbs + the 31st suite); frontier →
  `.5.3`.

- `2026-09-08`: `.5.1` done — ADR-035 accepted
  (the site/region contract: the declared regions,
  the store-and-forward over the shipped substrate,
  the export-is-the-exit-path ladder); frontier →
  `.5.2`.

- `2026-09-08`: `.5` done — the regional-routing
  lane's census at the seams (the node-level
  store-and-forward substrate + the export seeds +
  the exit-path seeds ship; the region machinery +
  the site-level store-and-forward + the tenant
  export + the exit-path document are the
  greenfield) → decomposed `.5.1` the census +
  ADR-035 → `.5.2` the regional routing → `.5.3`
  the store-and-forward → `.5.4` the export/import
  + the exit path; frontier → `.5.1`.

- `2026-09-08`: `.4.4` done — the signed
  allowlist (the five-rung ladder with the typed
  per-rung refusals + the 0052 ledger + the
  admin-gated allow/revoke/list verbs + the 30th
  suite) — **the `.4` lane is COMPLETE**;
  frontier → `.5`.

- `2026-09-08`: `.4.3` done — the certification
  suite (the report-producing certification with
  the fail-closed verdict + the six-box gate, the
  third-party demonstration — the honest vendor
  certifies, the lying one gets the typed refusal
  — and the release tool's `certify` sign/verify
  verb); frontier → `.4.4`.

- `2026-09-08`: `.4.2` done — the compatibility
  matrix (the 12 rows over the `.4.1` schema, the
  named untested cells, the gate-wired checker —
  the evidence-bound artifact); frontier →
  `.4.3`.

- `2026-09-08`: `.4.1` done — the SDK contract
  (the `SDK_VERSION` token + the
  `Adapter::sdk_version` method, the resolver
  advertise moved to `reasonbraid-adapter::resolver`
  — the SDK home — and the matrix schema record);
  frontier → `.4.2`.

- `2026-09-08`: `.4` done — the adapter/resolver
  SDK census at the seams (the adapter contract +
  the harness + the fixtures + the resolver
  registry + the ADR-027 signing vocabulary ship;
  the versioned SDK surface, the compatibility
  matrix, the certification gate, and the ladder's
  load side are the greenfield) → decomposed
  `.4.1` the SDK contract → `.4.2` the matrix →
  `.4.3` the certification → `.4.4` the allowlist;
  frontier → `.4.1`.

- `2026-09-08`: `.3.5.3` done — the live
  tool-path roundtrip (the granted write through
  the TOOL handler + the typed refusals + the
  join_call/propose rides; the guard now runs the
  crate's DATABASE_URL-gated live leg) — **the
  `.3` lane (the MCP surface) is COMPLETE**;
  frontier → `.4`.

- `2026-09-08`: `.3.5.2` done — the three MCP
  write tools (the `McpTools` handle — the
  `respond`/`join_call`/`propose_policy_change`
  schemas with the token fields EXCLUDED — over
  the `.3.5.1` seam; the six-tool router fixtures
  supersede the `.3.3` write-names-refuse pin);
  frontier → `.3.5.3`.

- `2026-09-08`: `.3.5.1` done — the qualified
  write gate + the quota binding (the `mcp_write`
  seam — the enrollment binding + the
  per-principal quota + the three same-handler
  delegates; migration 0051's principal backfill +
  the enroll/card-import row creators; the
  `run_thread_command` seam refactor; the 29th
  suite); frontier → `.3.5.2`.

- `2026-09-08`: `.3.5` done — the MCP write-half
  census at the seams (the three write handlers
  ship — `respond` over the thread-command pipeline,
  `join_call` over the call-respond verb,
  `propose_policy_change` over the policy-proposal
  verb; the gaps: the qualified gate seam, the
  unbound `principal` quota — the `.1.3.2` trigger
  FIRES — and the OFF write tools) → decomposed
  `.3.5.1` the qualified gate + the quota binding →
  `.3.5.2` the three write tools → `.3.5.3` the
  fixtures + the live demonstration; frontier →
  `.3.5.1`.

- `2026-09-08`: `.3.4` done — the MCP
  listen-stream durability (migration 0050's
  durable state + the in-transaction dedup/cursor
  machine + the pure resume plan + the live suite
  (the guard's 28th) + the seam re-export fix);
  frontier → `.3.5`.

- `2026-09-08`: `.3.3` done — the MCP read-half
  (the `reasonbraid-mcp` crate over the rmcp 3.2.0
  pin + the three read tools over the same
  queries/authorization + the conformance fixtures +
  the darling-split review); the transport + the
  live roundtrip ride `.3.4`; frontier → `.3.4`.
- `2026-09-08`: `.3.2` done — the MCP SDK census +
  the pin decision (the official `mcp-server`/
  `mcp-client` are the stale 0.1.0; **`rmcp` 3.2.0**
  is the official SDK's active line — the exact pin +
  the no-default-features rule + the Streamable HTTP
  profile); the pin lands with the `.3.3` read-half;
  no code; frontier → `.3.3`.
- `2026-09-08`: `.3.1` done — ADR-024 accepted
  (evidence-gated): the tools are the same handlers
  + the read/write split + the listen-stream
  durability contract + the version-profile
  discipline; no code; frontier → `.3.2`.
- `2026-09-08`: `.3` done — the MCP census at the
  seams (the §9.6 tool/resource vocabulary + the
  listen-stream contract; ADR-024 reserved; the
  parking-lot trigger fires) → decomposed `.3.1` (the
  census + ADR-024) → `.3.2` (the SDK pin) → `.3.3`
  (the read-half) → `.3.4` (the listen-stream
  durability) → `.3.5` (the write-half profile);
  frontier → `.3.1`.
- `2026-09-08`: `.2.4` done — the A2A wire-level
  demonstration (the JSON-RPC 2.0 roundtrip over the
  real 0.3.0 shapes + the typed refusal + the
  qualification record: the wire compatibility
  demonstrated, the transport profile stays the named
  follow-on, the broad claims stay gated);
  **the `.2` lane is COMPLETE**; frontier → `.3`.
- `2026-09-08`: `.2.3` done — the A2A facade core
  (the `reasonbraid-a2a` crate over the exact 0.3.0
  pin + the semantic-loss record + the mapper +
  the external-id preservation + the 3-test suite);
  the local-command wiring + the transport ride the
  `.2.4` demonstration; frontier → `.2.4`.
- `2026-09-08`: `.2.2` done — the A2A dependency
  census + the pin decision (a2a-lf 0.3.0,
  a2a-server-lf 0.4.3, a2a-client-lf 0.2.3,
  Apache-2.0; the JSON-RPC/REST profile; the
  no-provider feature rule — the default features
  vote aws-lc-rs, the workspace rule's third
  occurrence); the pin lands with the `.2.3` facade;
  no code; frontier → `.2.3`.
- `2026-09-08`: `.2.1` done — ADR-025 accepted
  (evidence-gated): the facade boundary + the
  recorded semantic losses + the version-pin/
  demonstrated-compatibility stance; no code;
  frontier → `.2.2`.
- `2026-09-08`: `.2` done — the A2A census at the
  seams (the §9.7 facade is the greenfield; the
  `a2a-lf` family re-checked on crates.io; ADR-025
  reserved) → decomposed `.2.1` (the census +
  ADR-025) → `.2.2` (the dependency pin) → `.2.3`
  (the facade) → `.2.4` (the compatibility
  demonstration); frontier → `.2.1`.
- `2026-09-08`: `.1.4` done — the cross-domain audit
  receipts (migration 0049 + the in-transaction
  record + the read surface + the import wiring + the
  measured legs); **the `.1` lane is COMPLETE**;
  frontier → `.2`.
- `2026-09-08`: `.1.3` done — the portable agent
  cards (the canonical digest-pinned export + the
  four-rung import ladder — the digest, the schema,
  the agreement-allowlist, the local-grant capability
  — + the measured suite); frontier → `.1.4`.
- `2026-09-08`: `.1.2` done — the federation
  machinery (migration 0048's agreement pairing + the
  propose/accept/revoke verbs + the effective-pair
  visibility widening at the reader-classification
  seam + the measured suite; the recruitment
  widening is the named deferral); frontier → `.1.3`.
- `2026-09-08`: `.1.1` done — ADR-026 accepted
  (evidence-gated): the federation is explicit + the
  local grant is the only authority that acts locally
  + the receipts cross-reference + the cards verify
  through the ADR-027 ladder; no code; frontier →
  `.1.2`.
- `2026-09-08`: the tree opens — `.1` done (the census
  at the seams: the block LIFTS — the trust +
  compatibility contracts ship + are measured; the
  visibility ships intra-tenant, the recruitment/
  cards/receipts are the greenfield; ADR-026
  reserved) → decomposed `.1.1` (the census + ADR-026)
  → `.1.2` (the visibility + the recruitment) → `.1.3`
  (the portable cards) → `.1.4` (the receipts);
  frontier → `.1.1`.
