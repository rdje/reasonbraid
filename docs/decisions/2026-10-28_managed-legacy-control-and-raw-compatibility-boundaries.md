---
answers:
  - Which original managed legacy workers still read active control sockets?
  - Does raw worker-FD compatibility require managed launches to keep socket reads?
  - What original clock and cleanup contracts must a legacy pipe migration preserve?
---
# Managed legacy control and raw compatibility boundaries

Owner: PEER-COLLAB.4.3.2.2.2.4.4.6.1; REASONBRAID-REPAIR-0925.

Historical API/entrypoint/owner mapping before managed migration (R0925):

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

Historical R0925 original native launches observed real socket data and EOF for all
three managed legacy families, original Ready/direct waits/full parent and no
provider/VM grants. A separate native shared-reader collection measures imported,
inheritable, exec-surviving rights. These establish actual reader association and
mechanism evidence separately. They are not a full original-launch rights exploit
and never qualify these socket readers as safe. Native stdio0 socket shape alone
also cannot distinguish active socket data from a retired pipe-bootstrap socket.

Chosen managed migration, implemented by R0926–R0927: separate fixed no-selector
managed Python mains preserve the old raw mains and public raw FD/data contract.
Managed fixture preparation selects original pipes only while its public control
is untouched; guest controls are private and choose pipes before handoff in all
managed modes. The held source is the matching managed main. No active socket
fallback, new caller descriptor/command/role input, copied receipt or public
SDK1/node7/data-field drift. Failed setup/creation preserves the original owner;
actual builders own moved stdio before spawn, and read custody outlives its sole
reader until confirmed join. The source families retain separate original
bridge/reply contracts. The typed guest helper keeps the original factory clock
and write direction, preserving simultaneous preparation/cleanup causes.

The legacy fixture clock gap is now reproduced and repaired through the actual
original native owner/child/queued grant and valid owned TLS endpoint. The old
source=None branch sent unchanged full lifetime and anchored it at a later child
start. Node's launch cut preceded that origin; a queued grant carried no cut.
The managed repair first observes a fixed causal start preface and then encodes
remaining whole milliseconds under the original Node cut. Its original config
stays unchanged for grant checks; a shortened payload is not re-anchored at the
earlier Node origin. Guest/preparation and standalone broker now use the same
causal remaining-time discipline under their original guest/root cut. Public
frame constructors stay explicit data only. The same fixture probe has a valid
positive POST/Completed and a late no-POST/Unknown refusal with exact cleanup;
commands/native statuses and limits live only in R0927's owning leaf.

Historical Python raw readers had the measured native mechanism hazard;
R0934 repairs the original Node receiver and R0935 migrates shared Python raw
readers/mains, with focused checks. R0936 completes selected supported-profile
raw6.4 qualification, following independent managed migration/proof. Actual raw
Node measurements and all three retained raw mains complement the consumer
controls. No Rust import claim is inferred from Python or managed-only proof.
Legacy6 closes in this scope; R0937–R0938 add selected original outer fixture
proof. Successful serial integration, broad/full and opt-in remain pending.

R0929 now measures actual public raw Node imports and exec survival after
original control/sender cleanup, independently of Python. Direct Python read
also retains the mechanism. Compatible fixed byte isolation with original
endpoint/cursor/child custody is selected for Node by R0934 and Python by R0935; see
`docs/decisions/2026-10-28_raw-native-byte-reads-require-isolation.md` and the
owning4.2 implementation leaves before raw qualification4.3.

R0927 also retains the original raw late peer-exit NotConnected57 cleanup
refusal, with its exact returned owner consumed before reporting TLS; raw6.4
owns compatible resolution rather than normalizing away the cause.

Commands, actual native counts/receipts and limits live once in
`docs/tasks/PEER-COLLAB.md`, R0925–R0927. Managed Python foundation6.2.1 and
atomic Node/clock repair6.2.2 are implemented with focused controls; selected
native6.3 has focused supported-profile proof under R0928; raw safety6.4
(measurement4.1, compatible repair/decision4.2, qualification4.3) closes under
R0936 on the selected supported profile. R0937–R0938 add original outer fixture
proof; successful serial integration and actual central/broad/full CI/API/remote
qualification retain separate owners.

R0931's fixed helper/codec and R0933's Rust attempt are selected in the original
Node raw controller by R0934. Focused actual raw API/known-file/exec/peer-exit
controls pass; explicit cleanup retains original call/pending-helper custody
and first native causes. R0935 selects R0932's Python attempt atomically across
shared preparation/watchers and old raw mains, with held borrows before threads,
safe idle readiness polling, original pre-read/frame cuts and joined pending
cleanup. Current four-consumer actual rights/exec checks pass; old unsafe byte
probes are isolated kernel baselines only. R0936 adds unchanged raw fixture/
guest/broker CLI preparation/EOF and preparation/active-rights refusal with real
native inputs and exact child cleanup, plus the original public raw API collection.
Native legacy/raw qualification closes in this supported scope; R0937–R0938
add selected outer fixture proof. Successful serial integration, central/broad/
full and opt-in remain pending. Standalone CLI data constructors
and test-driver exits supply no managed origin, work or refund authority.


R1216 adds child-only macOS close-on-exec hygiene at shared fixed spawn. R1217
requalifies the three original managed preparations with ambient canary exclusion
and unchanged parent flags/bytes, plus both original cancellation arms. Their
former inherited-canary refusal expectations are historical; actual inherited
handles still refuse at the unchanged Python boundary. Original source/broker
exclusion and the positive Node/VM/source/TLS exchange also pass. This selected
native scope does not promote broad, other-host or opt-in qualification. Design:
`docs/decisions/2026-11-05_macos-fixed-exec-descriptor-hygiene.md`.
