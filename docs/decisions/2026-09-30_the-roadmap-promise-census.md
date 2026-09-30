# The roadmap's promises, counted against what exists: 94 had nothing behind them (`SIGNOFF-REPAIR.11.72.3`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `SIGNOFF-REPAIR.11.72.3`
- **Date:** 2026-09-30
- **Evidence:** `docs/evidence/2026-09-30_roadmap-promise-census.tsv` (one row per promise)

## Context

Two promises of `ROADMAP.md` were found on one day with nothing behind them and
nothing saying so: point-in-time recovery (§17.5, `SIGNOFF-REPAIR.11.71.4`) and
deletion requests (§16.8, `.11.72.1`). Both were found by accident. This record is
the census that looks on purpose.

## Method

Five read-only passes, one per range of chapters (§3–§8, §9–§11, §12–§14,
§15–§18, §19–§26), classified every normative item (a bullet, or a sentence with
*must*, *required*, *is implemented as*, *at minimum*, *every*, *never*) against
the code, the migrations, the scripts, the task trees, the decisions, the ADRs and
the book:

| Verdict | Meaning | Count |
| --- | --- | --- |
| built | the thing exists, cited by path | 701 |
| partly built | part exists; the rest is owned, stated, or not | 395 |
| owned | not built; an open leaf owns it | 62 |
| stated | not built; a record or the book states it as a limit | 50 |
| unowned | nothing built, no leaf, no stated limit | 94 |

1,302 promises in all; 91 items judged not normative were left out (24, 13, 11, 15 and 28 by range). Of the 395
partly built, the passes named 159 whose missing part has no owner either; each
row's note says which part.

⚠️ **How far to trust it.** The classifications are one reader's per range.
Re-derived by a different route (reading the code each row names, not the searches
that produced it), a random sample of six unowned rows held six of six: the adapter
children inherit the node's whole environment and working directory; corrections
have four operations and no historical one; a thread has no urgency, expiry,
maximum rounds or escalation; budgets have no CPU, GPU or memory dimension;
nothing randomises order. Every defect below was re-read in the code before it was
recorded. A row can still be wrong in either direction, which is why the census
is evidence and not a verdict on any one promise.

## The unowned promises

By chapter, with the roadmap line (the evidence file has the searches behind each):

- **§3 Functional requirements** (1): 269 Thread carries urgency, expiry, maximum rounds, escalation policy.
- **§4 Governance and authority** (6): 379 Grant subject may be a principal or a group; 419 Boundary names the target selector with the owner; 432 Boundary shown to target owner before enrollment; acknowledgement recorded; 469 High-impact actions require charter's separation of duties; 470 Queues expose age, capacity, time, rework rate, rubber-stamp indicators; 483 Historical correction adds metadata without deleting record.
- **§6 Architecture** (1): 572 Event model records disclosure level; synthesis cannot imply shared inspection.
- **§7 Workspace and technology** (1): 698 Release gates require fresh records for exposed compatibility profiles.
- **§8 Core domain model** (4): 720 AgentSession is a conversation/harness continuity handle; 753 Human-facing slugs are aliases, not authority-bearing identifiers; 755 Canonicalization rules are versioned; 755 Signatures cover type separator, tenant, object ID, canon version, digest, issuer, time.
- **§9 Protocol and API** (2): 850 Clients receive idempotency expiry semantics; 911 Upcasters are deterministic and tested.
- **§10 Directory and recruitment** (7): 986 Stage 1: conflict-of-interest and separation-of-duties rules; 987 Stage 1: local/central autonomy ceiling; 997 Stage 2: verified domain performance and recent outcomes; 1013 Indicator: overlap in initial context, retrieved sources, tool results; 1014 Indicator: same hosting or network failure domain; 1023 Call specifies role slots; 1031 Panel replacement follows the workflow's rule.
- **§11 Node, harness and provider** (11): 1084 Contract: estimate(run_spec) -> EstimateRange; 1090 Contract: resume(session_ref, input) -> Run; 1098 Capabilities declare session continuation semantics; 1104 Capabilities declare filesystem/network/tool sandbox controls; 1105 Capabilities declare side-effect class and retry safety; 1142 Document node journal filesystem requirements; 1147 Reconciliation outcomes not_started and running_known; 1178 Sidecar/CLI receives a minimal run directory; 1178 Claude auth/subscription-credit use complies with current vendor terms; 1189 Sidecar isolated working directory and OS user/container where practical; 1190 Sidecar explicit environment-variable allowlist.
- **§12 Resource acquisition and evidence** (4): 1311 High-criticality factual claims require an evidence plan; 1335 Acquisition CPU limit; 1335 Acquisition model-call limit; 1335 Thread budget may delegate a smaller acquisition budget.
- **§13 Deliberation quality** (13): 1427 Randomized order where order has no semantic meaning; 1429 Explicit search for counterexamples and disconfirming evidence; 1431 Context partitioning when testing leakage or anchoring; 1438 Cases: architecture trade-offs with expert rubrics; 1438 Cases: distributed-private-context tasks; 1438 Cases: prompt-injection cases; 1444 Baseline: single-model self-consistency or multiple samples; 1447 Baseline: unblinded panel; 1448 Baseline: provider/model-diverse panel where available; 1449 Baseline: human-owner or expert process for a subset; 1456 Measure: contradiction/counterexample discovery; 1457 Measure: information leakage and minimum disclosure; 1464 Model/provider/prompt changes trigger a relevant evaluation subset.
- **§14 Budgets and accounting** (12): 1493 Budget can constrain node CPU/GPU/memory; 1496 Budget can constrain human reviewer minutes or approval slots; 1504 Named budget profiles (tiny/standard/rigorous/incident) are tenant configuration; 1504 A profile states escalation thresholds; 1504 A profile states allowed models/tools; 1504 A profile states who may enlarge it; 1509 Recruitment/evidence planning refines the estimate before expensive work; 1516 Accounting corrections are compensating entries; 1523 Batch compatible recruitment or verification requests where providers permit; 1524 Reserve expensive models for steps proven useful by evaluation; 1530 Third-party relay not inferred from CLI login capability; 1540 Accounting corrections preserve prior entries and rationale.
- **§15 Policy and doctrine** (16): 1558 Verification/evaluation requirements on a policy version; 1560 Projection requirements and minimum compiler version; 1561 Migration, suspension, rollback, deprecation guidance; 1567 policy/ repository tree: charter, catalog, sets, decisions, evidence, suspensions, schemas…; 1607 Target relationship names a policy domain or set; 1608 Target relationship mode: advisory/subscribed/mandated/delegated; 1610 Automatic-offer versus manual-review behavior; 1613 Per-target waiver and drift policy; 1614 Target relationship effective/expiry dates; 1616 Later automation stays within accepted mode and is revocable; 1662 Step 9: emit deployment offers separately; 1695 Agent contribution records policy-set digest and projection digest; 1695 Nodes attest loaded policy, else adapter reports policy_application_unverified; 1700 Drift compares harness-reported loaded policy; 1701 Drift compares exceptions and local overlays; 1709 Historical queries answer 'authorized then' and 'authorized now'.
- **§16 Security and trust** (4): 1769 Scrub token formats and sensitive headers at ingestion and egress; 1804 Clock uncertainty is recorded; 1821 Break-glass: strong auth, reason, scope, expiry, alerting, review; 1821 Break-glass cannot rewrite history or bypass publication crypto.
- **§17 Persistence and recovery** (2): 1901 Wire and stored-payload upcasters, tested against a fixture corpus; 1903 Compiler output regenerated only with known source and compiler identity.
- **§18 Observability** (3): 1937 Directory metrics: leases, stale records, candidates, invitations, notification lag; 1939 Deliberation metrics: phase duration, contributions, challenges, objections, stop reasons; 1941 Policy metrics: lead time, approval wait, compile failures, reconciliation, coverage, drift.
- **§19 Verification strategy** (4): 1985 OpenAPI for synchronous HTTP surfaces; 2012 Lightweight formal/model-based verification of subtle invariants; 2052 Evaluate decision-rule correctness; 2054 Robustness under adversarial evidence and missing members.
- **§22 Backlog** (1): 2363 Generic process/MCP adapter for additional harnesses.
- **§23 ADR queue** (1): 2402 Async/concurrency model; whether an actor framework adds value.
- **§24 Definitions of done** (1): 2449 Projection: target validation.

## Found along the way: statements that are false, and deferrals whose trigger has fired

These are not missing features; they are records and pages that say something
untrue, or deferrals that should have reopened. Each is owned by
`SIGNOFF-REPAIR.11.74`:

- The tenant export (`PHASE-8.5.4.3`) is an export-capable surface, which is the
  trigger `docs/decisions/2026-09-08_declared-profiles-secrets-classification.md`
  set for the classification's export control, and it exports `confidential`
  threads with no control: a classification without its control, treated as
  general.
- `docs/book/src/recruitment.md` says `recommendations_allowed` decides whether a
  respondent may answer `recommend`; the respond path never reads it.
- The built-in `architecture_decision` workflow profile (`migrations/0032`) puts
  `adjudicate` without a `blind_solicit` before it, which `validate_steps` refuses,
  and `resolve()` runs that check when a thread is created: no thread can use it.
- `docs/runbooks/notification-storm.md` lists per-thread fan-out caps; only the
  per-tenant and per-initiator caps exist.
- `docs/book/src/budget.md` says estimate errors feed routing; nothing reads an
  overrun into routing.
- `docs/decisions/2026-09-07_phase6-gate-record.md` says *"the signed
  publication"*; publication manifests are not signed
  (`docs/book/src/publication-store.md`).
- `docs/decisions/2026-09-07_phase6-subtraction-record.md` routes the
  extract-fixture quarantine to *"a MAINT leaf"* that was never opened.
- `docs/decisions/2026-09-07_phase2-inventory-deferrals.md`: the object-store
  inventory, the canonical Git mirror, signing-key recovery and backup encryption
  were each deferred on a trigger that has since fired (the object store, the Git
  publication, signed releases), and no leaf reopened them.
- `docs/book/src/node-journal.md` and `docs/decisions/2026-09-06_node-journal.md`
  name Phase 2 and WP8 as owners of the journal's production defaults; both closed
  without them.

## Decision

- **The census is the statement.** The qualification review gains one row pointing
  here: these promises are not built, and a reader can see which.
- **An owner for all of them:** `SIGNOFF-REPAIR.11.72.4`, deferred, which reopens
  each promise when a phase or profile claims it; the census is re-run then rather
  than trusted.
- **The false statements are repaired now:** `SIGNOFF-REPAIR.11.74`, blocking.

## What would make this wrong

- A row classified unowned that a leaf or record does own under another name: the
  sample did not find one, and the fix is to cite it.
- A promise the passes judged not normative that is one.
