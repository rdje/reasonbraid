---
answers:
  - What does Phase 8's store-and-forward build, given that ReasonBraid runs as one site?
  - When does a node get work from another region?
  - Where does a node's region come from?
  - What waits for a second site, and on what trigger?
---
# Store-and-forward in a one-site engine is region-routed node delivery

- **Type:** decision
- **Status:** active. Refines ADR-035's store-and-forward clause for the engine as built.
- **Owner:** `PHASE-8.5.3`
- **Date:** 2026-09-29
- **Work unit:** `REASONBRAID-DOC-0212`

## What the census found (`PHASE-8.5.3.1`)

- The node inbox already meets ADR-035's three store-and-forward properties, each
  held by an existing live test: a queued row is never discarded while its node is
  away; the reconnect replays in cursor order; an acknowledgement never receipts a
  row that was withheld, so no completion is invented.
- ADR-035 describes delivery between SITES, meaning deployment instances. The
  engine has one site and no site-to-site transport, and a second site could not
  reach this one in a claimed profile, which binds loopback (G6/G7 NOT MET).
- Regional routing routes nothing: `regions::route` has no caller outside its own
  suite, and no node, host or delivery carries a region. The book's claim was
  narrowed (`PHASE-8.5.2.1`).

## The decision

In the engine as built, the intermittently connected party is the NODE, and a node
runs on a HOST that is somewhere. So store-and-forward is delivery to nodes, routed
by region:

1. **The site has one home region.** `site_regions` marks it; the development
   profile's `dev-local` is home. A region is still only what the site operator
   declares.
2. **A host sits in a region.** A host the operator has not placed is in the home
   region. Placing a host is a site act under its own capability, audited like
   declaring a region; a node's region is its host's, never the node's own claim.
3. **Dispatch consults the route.** `dispatch_work_in_tx`, the one path that writes
   work to a node, asks `regions::route(home, host region)` before it reserves or
   queues anything. An undeclared region or an unpaired cross-region route refuses
   the dispatch by name, the command rolls back, and the refusal is recorded, as
   the offline-backlog refusal already is. Nothing is queued for a node the route
   refuses, so nothing waits in an inbox it may not reach.
4. **The inbox is the store-and-forward.** A node in the home region or a paired
   region receives through the existing inbox: work accumulates while it is away
   and is replayed in order when it returns. The slice's measured legs are that
   accumulation and replay for a paired-region node, and the refusal for an
   unpaired one.

⛔ **Refined when built** (`PHASE-8.5.3.2.1`, REPAIR-0586): item 3's refusal is a typed
domain refusal, `region_route_refused` (409), like `classification_unqualified`; it is
NOT written to `storm_refusals`, which holds 429 rate refusals only. The operator sees
the route's state per node in the node presence view (`PHASE-8.5.3.2.3`).

## Rejected

- **Building a site-to-site transport now.** It would be a new server-to-server
  protocol, with its own trust model, that no claimed profile can exercise. It is
  deferred with a trigger: a second site, which needs non-loopback exposure
  (G6/G7) and the director's decision to federate across deployments.
- **Leaving regions as records.** They would keep reading as a feature while
  changing nothing, which is how the false claim arose.
- **A node declaring its own region.** Where work may go is a site decision; a node
  that could name its region could route itself around a pair.

## What it does not cover

- **Region-scoped visibility** (`.5.2`'s other goal) is not built: which threads or
  evidence a reader may see does not depend on region.
- **Tenant regions.** A tenant does not choose regions; the pairs are site-wide.
