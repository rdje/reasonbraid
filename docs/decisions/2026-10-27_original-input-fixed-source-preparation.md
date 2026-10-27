---
answers:
  - How does an original guest producer input prepare its fixed source fixture?
  - Can recovering a source preparation owner restart its call lifetime?
---
# Original input fixed source preparation

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.3.1; REASONBRAID-REPAIR-0867.
Parent e9023ff2/R0866 implements the fixed Python source worker. This slice
prepares the Rust owner; frame3.2 and actual controller allocation/launch4 remain
separate (scope refined before R0868 code; see its source frame record).

GuestProducerInput.prepare_fixture() takes no configuration or deadline. It
claims the input's preparation attempt before checks/opens, checks its original
worker/pending/policy/offer/endpoint, and holds fixed
scripts/harness_source_fixture_worker.py plus the original private work directory.
The same WorkerFiles guards now retain the fixed source family during rechecks;
legacy fixture preparation still selects its original family. This pins the
entrypoint and work namespace, not Python imports or arbitrary host runtime code.

PreparedGuestSourceFixture owns the whole actual input intact, the host-derived
HostFixtureConfig, held files and one absolute cut. Profile/port come from the
retained original host policy; work comes from the retained original call.
The cut is min(original guest work cut, entry time + policy call lifetime),
recorded before source opens. Remaining whole milliseconds are rounded down;
less than one millisecond refuses. Source preparation checks again after opens.
Its config view is data at preparation time and does not renew that private cut.
Later frame/send wiring must derive remaining life again from this same cut.

check() rechecks original input, fixed files/work and remaining whole time.
No profile/key read, file creation, runtime query, control-pair/child/VM/provider,
Node Dispatch or usage fact is produced. A preparation error cancels the original
control and returns the same input, pending hold, any endpoint and worker/offer
loan. into_input() recovers that same unlaunched input; preparation remains spent.
No clone/serialization or caller source/FD/command constructor is added. Original
worker finish stays excluded by the live loan; conservative root/call holds remain.

Focused commands through project_env: cargo fmt --all b07ba4 exit=0; then
cargo test -p reasonbraid-node --lib source_fixture_preparation_ -- --nocapture,
and cargo test -p reasonbraid-node --test worker_delivery
 guest_producer_input_refusal_retains_exact_pending_under_original_worker_loan
 -- --nocapture. Sequential wrapper24a5ee/41b2df exit=0/full. Library2pass,
68filtered,0.00s/33.72s compile; Node1pass,38filtered,0.46s/1m20s compile.
Native outputs/results retained in target/source_fixture_2026-10-27/library-1
and node-1. Own scoped diff436df4 reviewed before signoff.

The library controls exercise pure data/time containment, floor/expiry/one-call
and config association plus actual fixed source/private work, retained family,
identical-name work replacement and symlink refusal. They do not construct an
original Node input from copied data. The selected original Node control exercises
premature and foreign-turn input owners through preparation/repeated refusal,
actual same pending hold/turn recovery, conservative root state, no call facts/
events and both children reaped. It reads no key or runtime/provider inputs.
Positive original ready/call/endpoint preparation and allocation failures are not
qualified while the fixed broker is preparation-only. Native Node/VM/provider/
process-tree qualification stays4.4, full CI/fresh API38.3 and remote38.4.
No broad manual suite or repeated unchanged collection is part of this slice.

Canonical/INDEX/book/task/live/pointer sync. No general lesson; this promotes the
scoped preparation, custody and time contract. Product wire/SDK/schema, README
objectives/layout/standard commands and macro status remain unchanged.
