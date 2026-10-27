---
answers:
  - How does the original Node create and retain broker-to-producer source endpoints?
  - Can legacy or ordinary broker sources select the source-bridge launch family?
  - Does Node receive SCM_RIGHTS or grant provider work when creating this bridge?
---
# Original Node source bridge and launch family

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.2.2; REASONBRAID-REPAIR-0862.
Context: clean96dc9dc3/R0861 supplies the fixed Python source-bridge bootstrap.
This implements original endpoint creation/explicit source-family selection;
original producer-end handoff3 and actual fixed producer startup4 remain pending.

HostGuestConfig.prepare_source_broker_sources holds only the fixed
harness_guest_source_broker_worker.py via the existing protected WorkerSource
root/entrypoint guard. PreparedHostGuest.launch_source_broker selects that
explicit source family with retained host policy/certificate data. Existing
launch/launch_broker families remain unchanged and cannot silently select it;
every script/family mismatch refuses before work/pair/child. Entry-source
qualification remains bounded to its held entrypoint, not imported code.

HostGuestWorker owns a private GuestSourceBridge created by UnixStream::pair,
never from caller FDs, streams, scope snapshots or arbitrary commands. Both
endpoints are nonblocking; check held descriptor CLOEXEC flags using the public
rustix::io fcntl_getfd/FdFlags API. Cargo.lock4c1435 pins1.1.4; no dependency or
feature change. Public API reference:
[descriptor flags](https://docs.rs/rustix/latest/rustix/io/index.html).
Version-specific web open was unavailable; public search confirms the io API,
and the selected native build compiles/runs against the actual pinned dependency.
No internal submodule/dependency implementation inspection.

The publisher is taken once and consumed into fixed child stdout Stdio through
OwnedFd; original private control remains stdin. Installed fixed interpreter,
isolated flags/environment/work paths, fresh startup admission and contained
original clock remain the existing path. The exact other endpoint stays private
with the original worker. Work/source checks recheck its actual held FD flags,
not peer address as a liveness proxy after shutdown. Node never reads this
channel or receives SCM_RIGHTS; later Python producer startup adopts rights
before watchers/exec. No producer-end getter/raw-fd selector is introduced.

Source mode uses the existing strict protocol2 broker prepare/readiness/call/
notice codecs and original shared control operations. Only matching held
source/launch selects the bridge. Cancellation shuts down original control while
retaining the bridge. Exclusive finish consumes the producer endpoint only after
successful direct child wait; a wait error returns the original owner with that
endpoint still held for as long as the caller retains it. This proves neither
producer/descendant cleanup nor usage/outcome/refund or spending permission.
Actual source handoff/positive readiness/dispatch remain separate prerequisites.

Focused command through project_env with loopback authority for its existing
local test fixture: cargo test -p reasonbraid-node --test worker_delivery
 bound_guest_source_broker_keeps_original_root_and_refuses_foreign_families --
 --nocapture. c54c01/a25152 exit=0/full:1passed/0failed/36filtered,0.24s test,
compile1m06s, no warnings. target/guest_source_bridge_2026-10-27/node-1 retains
full native log/result. Four cases: correct source mode with actual fixed child
and unique fixture-derived absent provider path; ordinary-broker source as
source; source as ordinary broker; source as legacy. Exactly one child starts,
returns1 (not stdout-finalization120) and is reaped; no positive protected ready.
The actual original pending call borrows the turn through readiness refusal and
cancellation; original scope/attempt/binding/deadline return after cleanup. Root
consumption unchanged, no call facts/pending events/stub events. Both private
endpoints pass actual held CLOEXEC checks before/after spawn. This does not prove
positive source-export/adoption or full native process-tree/inheritance semantics.

Initial cargo fmt --all -- --check2fc0e0/a99e56 exit1 only formatting; cargo fmt
 --all97e760/d315dd exit0. Afterwards select a unique absent provider fixture
path before the native run; no user configuration/key/query/VM/provider is read.
No broad manual lint/library/integration collection or repeated unchanged check.

Canonical/INDEX/book/live/task/pointer lockstep; README objectives/layout/standard
commands and product wire/SDK/schema/macros unchanged. Scoped original endpoint/
source-family facts promoted, no general lesson. Original producer-end handoff3
must preserve existing pending-turn loans without mutable-worker E0502 or cloned
authority. Fresh hold/fixed producer/native4.4/full clean CI/fresh API38.3/remote
38.4 remain separate. Historical API cache is not fresh Rust API qualification.

Book pagesdd074a/book84ccff/cache1471cf exit0. Because the last two feature
commits hit different ledger limits, check changed-ledger runway before normal
hooks this time: rotate_changelog.py --check6ca1d3/1e0c51 exit1, changelog458B
<836B p90. Own standard rotation5bcad4/9263c9 exit0: ninety-first,6retired/113kept,
86,722B with9,278B headroom >=8,360B target, Git retrieval retained. No threshold
or code/feature-check change; this avoids a normal-hook retry for known debt.
