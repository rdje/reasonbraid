# Adapter conformance, judged for G8: the kit's verdict is repaired now, an out-of-process kit waits for a published worker protocol (`PHASE-8.6.7`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `PHASE-8.6.7`
- **Work unit:** `REASONBRAID-DOC-0246`
- **Date:** 2026-10-02

## Context

G8's row in the gate table (`ROADMAP.md` §19.6) names three lines of evidence:
*"upgrade/rollback, old-node window, adapter conformance"*. `.6.6` built the
first and `.6.4` the second. The G8 census (`2026-10-01_the-g8-census.md`) found
the third built for in-process Rust adapters only, with open defects deferred to
G9 under `SIGNOFF-REPAIR.10.2`, and no kit for anything out of process. This
record judges what the gate needs from that line before `.6.8` writes the gate
record.

What the roadmap means by the kit: §19.4 lists ten items every harness or
provider adapter must pass, and ends *"A 'works once' demo does not qualify an
adapter."* The SDK compatibility-matrix decision
(`2026-09-08_sdk-compatibility-matrix-schema.md`) makes the conformance suite's
run the evidence behind a `conformance-suite` cell, keyed by the contract's
version token `SDK_VERSION`, which a contract change bumps.

## What the kit does today, measured

The kit is `certify` (`crates/reasonbraid-adapter/src/certification.rs`). It
takes one scenario, one adapter wired to one trigger, and returns a
digest-pinned report the release tool can sign
(`crates/reasonbraid-release-tool/src/main.rs`, `certify sign`). The harness
(`crates/reasonbraid-adapter/tests/adapter_conformance.rs`) runs it once per
trigger for the fake and the two CLI adapters, and the baseline at `47258db4`
passes: 20 unit, 4 conformance and 2 third-party certification tests.

A probe run against that code, with its output kept in
`target/g8_conformance_census/probe_output.txt`, measured three defects. Each is
also visible in the source, so the probe is a second route to the same answer:

| Finding | Probe | Source |
| --- | --- | --- |
| **Every passing report holds three checks and claims six.** Its conformance box reads *"the six §19.4 invariants passed"* | five fake scenarios, one per trigger family: `checks=3` in each, box `Qualified { evidence: "the six §19.4 invariants passed" }` | two checks run always; the `match trigger` adds exactly one more on every path, the early returns included. The usage check appears only when it refuses, never as passed |
| **A failed run certifies as completion** | an adapter whose stream ends `FailedKnown` under `Trigger::Complete`: `verdict=Passed`, `passed:terminal_completion` | the arm searches for `Completed { .. } \| FailedKnown { .. }` under a comment saying *"a terminal Completed event exists"* |
| **The kit may never return** | an adapter whose stream never ends, under `Trigger::Lose`: `returned_within_3s=false` | `drain` is `while let Some(event) = handle.next().await`, with no ceiling on count, bytes or time; no call into the adapter is time-bounded |

The first two are the review's record `R-6-27-2`, clauses 1 and 2, already
listed in Annex D against `.10.2`. The third is its clause 3.

## Judgment

**1. The three defects are G8's, and are built now.** G8 cites the kit's verdict
as its evidence of adapter conformance. A verdict that passes a failed run,
attests six checks where three ran and may never return cannot be cited, and
the false sentence is in every report the kit writes, signed or not. `.10.2`
deferred these clauses to the first signed release because certification feeds
release signing; that reasoning holds for the signing and not for the verdict.
They move to three children of this leaf. `.10.2` keeps what is about the
release: binding the adapter's identity and artifact to signed evidence, key
creation, the manifest's paths and hex parsing, the load-side checks, and
documenting unsupported SDK execution, still deferred to G9.

**2. The kit's record says what it certified.** One record covers every
invariant the contract can express, or it refuses; each invariant passed is
named in it; it carries the contract version and the capabilities that were
checked; the conformance box states the invariants by name and count, never a
section number it does not cover. §19.4 lists ten items and the kit checks six
invariants of its own, so *"the six §19.4 invariants"* misnames even a complete
run.

**3. §19.4's ten items get one map.** The fixture corpus already names the ten
(`CONFORMANCE_ITEMS`, `crates/reasonbraid-adapter/src/fixtures.rs`), and
`2026-09-07_phase2-adapter-conformance-deferrals.md` deferred five with
triggers. That record counts five built and five deferred, but secret
containment is in neither list and the third item is split across both, and
two of its triggers may have fired since: output is bounded at the adapter and
the supervisor since `SIGNOFF-REPAIR.10.1.2`, and Phase 6 built policy
projection. So each item is judged again, against the code, and mapped to the
kit's check, a six-box entry, a declared capability, an adapter's own tests, or
a stated limit with a trigger. The map lives on the adapter-boundary page, and a
test holds it to `CONFORMANCE_ITEMS` and to the kit's check names.

**4. An out-of-process kit is not a G8 requirement, and is deferred.** A harness
adapter is a Rust type implementing `Adapter`, by the SDK's design
(`docs/book/src/adapter-boundary.md`); there is no harness contract carried over a
wire to test. The out-of-process surface G8's exit sentence names (§20.10:
*"External implementations interoperate without sharing ReasonBraid's database
or trusting its internal types"*) is the node channel and the command protocol:
`.6.5` exercised it with a node written in Python, and `INDEPENDENT-NODE` holds
that node to the published page. A resolver runs out of process, but its worker
wire protocol is unpublished by decision
(`2026-09-20_resolution-is-not-third-party-implementable-in-process.md`), and a
kit for an unpublished protocol would certify against internals. Deferred:
`.6.7.5`, reopened when a resolver worker protocol, or any adapter contract
carried over a wire, is published as an SDK surface. The qualification review
states the limit.

## Children, in order

1. **`.6.7.1` a failed run is not completion.** The smallest and plainest: a
   wrong verdict. A failing third-party adapter is refused, by a test that
   passes today and must fail first.
2. **`.6.7.2` the kit terminates on any adapter.** Every call into the adapter
   under certification and every stream event is bounded by time, the drain by
   count and bytes; a breach is a named refusal, never a hang and never a pass.
3. **`.6.7.3` one record covers every invariant.** A certification takes the
   adapter's scenario set, refuses a set that leaves an invariant unexercised,
   names every invariant passed, and states the contract version and the
   capabilities checked. The harness, the third-party test, the release tool's
   verb and the book move with it.
4. **`.6.7.4` §19.4's ten items mapped,** as judgment 3 says, on the
   adapter-boundary page and held by a test.
5. **`.6.7.5` the out-of-process kit,** `deferred`, as judgment 4 says.

> A sixth child came later: `.6.7.4`'s re-judgment opened **`.6.7.6`**, deferred,
> for the seven §19.4 gaps nothing checks yet, each with its own trigger
> (`REASONBRAID-REPAIR-0663`). Noted by `SIGNOFF-REPAIR.11.82.2`.

Then `.6.8`, the G8 gate record.

## answers:

- **Why not leave all of `.10.2` deferred?** Because G8 would cite a verdict the
  project already knows is false. The bug bar defers what is not in a blocking
  class; a record that claims checks it did not run is class 3, and the gate is
  now about to rely on it.
- **Why not build an out-of-process kit anyway?** There is nothing published for
  it to test. Building one would pin a worker protocol nobody has decided, which
  is the policy-before-build order `.6.1` set for the whole lane.
- **Does the in-process kit say anything about compatibility?** Yes, through the
  version token: a report carries the `SDK_VERSION` it ran under, the matrix
  invalidates a cell when the token moves, and `sdk_version_matches` refuses a
  stale report. `.6.7.3` adds the capabilities, so a report says what was
  certified, under which contract.
