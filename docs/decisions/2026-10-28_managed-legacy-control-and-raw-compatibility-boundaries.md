---
answers:
  - Which original managed legacy workers still read active control sockets?
  - Does raw worker-FD compatibility require managed launches to keep socket reads?
  - What original clock and cleanup contracts must a legacy pipe migration preserve?
---
# Managed legacy control and raw compatibility boundaries

Owner: PEER-COLLAB.4.3.2.2.2.4.4.6.1; REASONBRAID-REPAIR-0925.

Original API/entrypoint/owner mapping before managed migration:

| Path | Original custody and fixed main | Active data transport |
| --- | --- | --- |
| Public raw fixture data | PendingHostCall.prepare_control → HostCallControl.take_worker_fd once; send_prepare/receive_ready retain original pending call | Published anonymous socket FD/length-prefixed protocol1 data |
| Managed fixture | Untouched control.prepare_fixture → original WorkerFiles/program/child, harness_fixture_worker.py | Same original socket at stdin0; shared prepare reader and ParentWatch |
| Managed guest preparation | Private GuestTurnControl → prepare_sources/launch, harness_guest_worker.py | Socket0; shared prepare reader and unarmed ParentWatch |
| Managed standalone broker | Private GuestTurnControl → prepare_broker_sources/launch_broker, harness_guest_broker_worker.py | Socket0; shared prepare reader and unarmed GuestNoticeParent; preparation only |
| Fixed source producer/broker | Original private NodePipeControl creator and fixed source mains, source/call/child loans retained | Startup socket only, then original directional data pipes; source bridge/reply roles separate |

Raw take_worker_fd/prepare/frame/readiness and old raw CLI contracts are published
in the book and existing records. Managed fixture preparation requires untouched
control with its worker FD still retained, no offer/readiness, and can choose its
own private pipe creator before handoff without replacing caller-used endpoints.
Guest endpoints are never exposed to callers. All changes retain original pending/
active owners; a clone or label cannot supply a new call, channel or cleanup proof.

Selected original native launches now observe real socket data and EOF for all
three managed legacy families, original Ready/direct waits/full parent and no
provider/VM grants. A separate native shared-reader collection measures imported,
inheritable, exec-surviving rights. These establish actual reader association and
mechanism evidence separately. They are not a full original-launch rights exploit
and never qualify these socket readers as safe. Native stdio0 socket shape alone
also cannot distinguish active socket data from a retired pipe-bootstrap socket.

Chosen managed migration: add separate fixed no-selector managed Python mains;
keep old raw mains and public raw FD/data contracts explicit. Extend shared
preparation/write/cleanup helpers to the typed owner, with sole-reader join before
read-custody close. Only after that foundation, atomically select the new held
managed entrypoints and original private data pipes in all three Node launch
paths. No active socket fallback, new caller descriptor/command/role input,
copied receipt or public SDK1/node7/data-field drift. Existing source families
retain their separate original bridge/reply/clock contracts.

Clock requirement: the legacy fixture source=None branch sends an unchanged
full lifetime, anchored at the child's channel_started rather than Node's earlier
launched_at. A queued grant contains no cut. Own actual native late-work
reproduction before atomic routing, then causal start-preface/remaining-duration
encoding under the original Node cut. Do not re-anchor a shortened payload to an
earlier start or preserve a shifted lifetime as compatibility. Legacy guest/broker
preparation similarly needs original-cut preservation; public frame constructors
remain data, not runtime authority. Native late-work is not yet claimed measured.

Retained raw readers still have the measured native mechanism hazard. P1 owner
6.4 follows independent managed migration/proof: measure actual raw Node receiver
behavior and resolve safe byte isolation/successor or explicit supported-host
refusal/retirement with concrete compatibility review. Do not infer Rust imports
from Python evidence or close the whole legacy parent on managed-only proof.
No qualified raw use or opt-in while required safety remains unresolved.

Commands, actual native counts/receipts and limits live once in
`docs/tasks/PEER-COLLAB.md`, R0925. Managed Python foundation6.2.1, atomic Node/
clock repair6.2.2, selected native6.3 and raw safety6.4 remain. Original outer proof
and actual central/broad/full CI/API/remote qualification retain separate owners.
