---
answers:
  - How does Node launch and retain one fixed guest preparation child?
  - Where do guest worker cwd, HOME and TMPDIR live?
  - What does stopped guest-process custody establish or return?
---
# Fixed guest child and private environment custody

Owner: PEER-COLLAB.4.3.2.2.2.4.3.3.3.2.2; REASONBRAID-REPAIR-0835.
Context: clean4fe86bf4/DOC0312 hooksc02c32/postf26e38 before activation03156f.
Existing fixed child5a137a, protected directory/public CLI mkdirat5dd50c,
nonblocking control reader234119, Node UUIDv7 f967d7 and fresh admission9635c1,
roadmap11/17.4/book reviewed before code. Server OwnedDirectory is not a Node
dependency; reuse Node directory guards, not a new server dependency.

Decision: PreparedHostGuest.launch(deadline) owns original preparation in
HostGuestWorker before awaiting fresh admission or starting a child. It creates
a fresh exclusive700 worker-UUIDv7 directory under fixed target/guest-workers.
Root/family/work descriptors remain held; runtime-derived protected names are
reopened to compare original directory identities, ownership, same volume,
private mode, ACL, no-follow and nested-Git checks. Existing protected target/
private family are verified; attempts are never adopted, repaired or deleted.
Configuration/retained environment paths stay repository-relative. Runtime
root derives cwd/HOME/TMPDIR, no ambient/off-volume store or cache default.
Private environments are retained after cleanup; no deletion from exit/ready data.

Actual launch calls original check_startup_admission at its own boundary, keeps
original source/program/wall checks, takes the sole original worker endpoint,
and starts only held fixed installed Python with -I -B -S and the fixed guest
script. Environment is cleared to fixed installed PATH/LANG and private HOME/
TMPDIR/cwd, stdout/stderr null, own process group, no peer command/raw FD/source/
credential selector. Original endpoint is stdin. Current preparation-only child
accepts no execution grant, and starts no VM/model/broker.

One receive_ready attempt reads bounded4-byte-length/JSON on the actual original
channel and startup cut, using the existing nonblocking piece reader plus
original codec/source/program/work checks. Unknown/foreign/malformed/EOF/size/
expiry/second receive refuses and closes original channel. Ready labels stay
original-owner lifecycle data, no spending/usage/outer outcome/refund authority.
Entrypoint guard remains not import-graph authentication.

Launch/finish errors retain HostGuestWorker, including any actual child.
finish/drop closes original control, requests EOF and waits/reaps only the exact
owned direct child. Interrupted waits retry; other wait loss is retained and
never waited/signaled again. No PID/group signals or detached reaper, no claim
of descendant cleanup or hard runtime bound. Cleanup may outlive startup cut.
Source/program/private environment stay held through direct-child consumption.
StoppedHostGuest retains original status/readiness/turn; into_turn transfers
exact ActiveHostTurn only after successful direct cleanup. GuestTurnControl can
also consume untouched control back into original active, closing endpoints.
No reconstruction from copied records, automatic journal fact/settlement, known
unused/provider usage/task success or refund follows from exit/readiness.

Verification: cargo test -p reasonbraid-node --test worker_delivery
bound_guest_process --locked, actual9a2b0e exit=0/full, two tests0.39s,
compile1m23s, zero warnings. Raw/result under
target/guest_fixed_process_2026-10-26/run-1. Actual fixed isolated Python child
refuses missing original profile before VM/query; readiness and second receive
refuse, exact direct child reaped with failed exit. Private environment700/
same-volume/relative/retained, original scope/attempt/binding/deadline/parent
and exact Active custody return, no extra root/event/terminal, drop unknown/no
safe redelivery covered. Expired/closed startup returns original owner with no
child/status, expired cut creates no environment. Shared read/write visibility
only; source/program/canonical checker algorithms unchanged. Format01a991/
diff57d1e6 exit=0; no Rust edits after check launch. Positive real protected
GuestSession readiness/VM, current native profile/caps/process-tree/fault/issuer/
PG/restart/adjudication and actual broker qualification remain later4.4/3.3.4.

Consequences: current fixed child is preparation-only; actual per-call broker/
guest execution must keep original Node admission/marker/host observations and
turn settlement. No default/public Node route, SDK/schema/wire/README command or
macro qualification changes. Book/live/task/INDEX/pointer synchronized; no
general lesson promoted.

Final pages2bd212/bookeee731 exit=0; historical cached API restored separately,
fresh API/full bank later. Earlier book stage pointers name implemented child
custody below; actual positive protected-session/native and broker limits stay.
No Rust changes after focused native result.
