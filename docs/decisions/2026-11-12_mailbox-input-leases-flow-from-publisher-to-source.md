---
answers:
  - Which endpoint publishes the eight mailbox source leases?
  - Can Rust publish input leases from the source child endpoint?
  - Why does mailbox producer preparation precede consumer lease continuation?
---
# Mailbox input leases flow from publisher to source

- Type: fact and dependency correction.
- Date: 2026-11-12.
- Owner: `PEER-COLLAB.4.4.6.4.1`, REASONBRAID-REPAIR-1383.
- Status: accepted; runtime/activation qualification unchanged.

## Context

The source consumer owns the `GuestSourceProducer` end inherited on source
stdio1. `SerialChannels` publishes the opposite publisher end to the original
guest. The existing native pair control writes source input at that publisher
and reads it at the producer; reply bytes travel through the separate pipe in
the other direction. Retaining equal metadata or another socket endpoint cannot
replace that physical association.

The fixed mailbox source calls `GuestInputReceiver.receive()` on its inherited
source bridge. The existing legacy `GuestInputSender` publishes from the guest
side, borrowing an exact `GuestBrokerCall`. It does not accept protocol5 mailbox
Call labels as an original owner. The default mailbox main remains file-
preparation/EOF only. A mailbox producer/export interface is still required.

Sources: `crates/reasonbraid-node/src/node/host_admission/guest_control/process/source_bridge/serial_bootstrap.rs`,
`scripts/harness_guest_input_sender.py`, `scripts/harness_guest_exchange.py`,
`scripts/harness_mailbox_source_worker.py`, `scripts/harness_mailbox_worker.py`.
Native command and exact result live once in the owning task record.

## Decision

Preserve the published publisher-to-source direction. Do not implement a Rust
input-capsule send from the source endpoint: it would reach the guest end rather
than the source child sharing that same endpoint.

Split original mailbox producer preparation/export interfaces from actual
producer execution. Prepare the missing original owner and once publisher-side
export contract under `PEER-COLLAB.4.4.6.4.2` before continuing consumer eight-lease
coupling. The source retains its actual received capsule; the original publisher
retains the actual call/input files and its source-slot association. Their
original coupling/current key/cut/joins remain explicit obligations. Copied
pins, a source Ready, successful bytes or labels cannot construct either owner.

Actual execution/activation under `.4.4.6.4.3` still waits for the consumer,
original endpoint/received-lease coupling and fresh per-call grant. This changes
implementation order, not any authority, source protocol or qualification bar.
Do not widen the legacy sender to accept mailbox DATA as its original Call.

## Consequences

The completed no-argument source preparation writer and selected/work
certificate binding remain useful prerequisites. Consumer lease continuation
must consume the actual producer interface rather than invent a Node publisher.
The producer supplies the original successful Call needed by the later composed
controls. Until those run, focused physical checks qualify only their named
transport/file behavior. Provider/VM/paid/accounting/full/remote and historical
incident scopes remain separate.
