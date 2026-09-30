# Phase 3's subtraction record, written after the fact (`SIGNOFF-REPAIR.11.71.2`)

- Date: 2026-09-30 · Leaf: `SIGNOFF-REPAIR.11.71.2` · Decision record · §19.8 mandatory · **retrospective**

## Context

§19.8 requires every phase gate to name what it removed or postponed, not only
what it added. Phases 0, 1, 2, 4, 5, 6 and 7 each have a subtraction record.
Phase 3 closed on 2026-09-07 (`PHASE-3.6.3`) without one, while its own last leaf,
`PHASE-3.7`, still read `proposed` and carried the gate *"subtraction record
required"*. `SIGNOFF-REPAIR.11.71` found this on 2026-09-30, twenty-three days
later.

This record is written now and says so. It does not re-open Phase 3's close. It
states what the close left out, checked against the code as it stands on
2026-09-30, not against what the close said at the time.

Phase 3 built the directory profiles (ADR-014), presence, two-stage matching
(deterministic eligibility, then an explainable ranking), the recruitment protocol
(ADR-015) with its storm controls, subscriptions and wake policies, the
node-initiated thread API, and the dependence indicators with a diversity feature.
Its exit line (`ROADMAP.md` §20.5) holds at the development scale, one server with
one node per role. The words *"under storm tests"* hold only as far as the two
storm controls measured at that scale.

## The subtraction list

| # | Not built in Phase 3 | Why not | What re-opens it |
| --- | --- | --- | --- |
| S-1 | Churn and partition simulation (`PHASE-3.7`) | the development profile is one server and one node per role: there is no fleet to churn and no network to partition, so a simulation would measure a model, not the system | the public-enrollment profile's arrival, the same trigger as the multi-node churn game day (`docs/decisions/2026-09-08_game-days-pentest.md`, Phase 7's S-12) |
| S-2 | Storm tests at network scale (`PHASE-3.7`) | two storm controls are built and measured at the development scale: the per-tenant and per-initiator open-call caps, and call expiry (`the_open_call_storm_controls_hold_at_the_dev_scale`). No test drives many tenants or many nodes at once | as S-1, or the first multi-tenant storm observed |
| S-3 | Relevance and diversity evaluation (`PHASE-3.7`) | the ranking is deterministic and explains itself; measuring whether it picks *well* needs a labelled corpus that is not the loopback demo | the first measured under-selection on a non-loopback corpus (ADR-014's trigger) |
| S-4 | Versioned embeddings and semantic candidate retrieval (§20.5, items 1–2) | ADR-014 chose structural eligibility first; the profile schema carries no embedding column | ADR-014's trigger, as S-3; the engine then arrives in shadow mode |
| S-5 | Learned ranking, even in shadow mode | the Non-Goals forbid it as an authorization control; nothing measured a need for it as a shadow either | as S-3 |
| S-6 | Duplicate-thread suggestions (§10.7) | they need the semantic layer S-4 defers | as S-4 |
| S-7 | Storm-grade circuit breakers, per origin and global (§10.7) | the open-call caps are the development-scale control; a breaker needs a storm to calibrate against | the first multi-tenant storm observed |
| S-8 | Emergency broadcast authority (§10.7) | no emergency class of call exists to authorize | the first emergency call class |
| S-9 | Similarity and timing dependence indicators, and a calibrated correlated-error estimator (§10.4) | §10.4 requires an estimator to be domain-specific, versioned and evaluated; there is no labelled evaluation domain | the first labelled evaluation domain with measured outcomes |

## Deferred then, built since

`PHASE-3.4.3` named six storm controls as deferred. Four of them were built later
by the corrective work, and are listed here so that this record is not read as
saying they are missing:

| Named deferred at `PHASE-3.4.3` | Built by |
| --- | --- |
| Parent and causation chains, and the maximum autonomous depth | `REASONBRAID-REPAIR-0415` (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.1`): `threads::MAX_AUTONOMOUS_DEPTH` |
| Cycle detection | the same commit (`threads.rs`, *"autonomous initiation cycle"*) |
| Quiet hours (as operating hours) | `REASONBRAID-REPAIR-0419` (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2`): `wake.rs` |
| The maximum offline backlog | `REASONBRAID-REPAIR-0424` (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.3`): `node_channel::MAX_OFFLINE_BACKLOG` |

🔎 The doc comment above `recruitment::MAX_OPEN_CALLS_PER_TENANT` named the
quiet hours and the depth/cycle machinery as deferred until
`SIGNOFF-REPAIR.11.71.2` corrected it. It was true when written and false
from `REASONBRAID-REPAIR-0415` (depth and cycle) and `-0419` (operating hours).

## answers:

- **Phase 3's close holds at the development scale and at no other.** Every item
  above is scale-shaped (S-1, S-2, S-7), corpus-shaped (S-3 to S-6, S-9) or waits
  for a class that does not exist (S-8). None is a missing control on a surface
  that ships.
- **`PHASE-3.7` is deferred, not abandoned.** Its status says `deferred`, it
  names S-1 to S-3 as its content, and the qualification review states the limit.
- **A record written late is still a record.** It is dated for the day it was
  written and says it is retrospective. It does not claim to have been part of
  the 2026-09-07 gate.
