---
answers:
  - When does original Node guest control time begin and can reads renew it?
  - How are readiness, guest lifetime and original root wall contained?
  - Why does the fixed source broker send a clock preface before preparation?
  - Can a provider duration exceed the remaining original guest time?
---
# Original contained guest control clock

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.4.2.1; REASONBRAID-REPAIR-0852.

Context: clean7c6d55f2/R0851 explicitly selects fixed broker startup. Before
original broker-call receiving, Node needs a once-launched contained work cut.
The prior original readiness cut alone is not a configured guest/root work cut.
This slice supplies that clock foundation, not a claim about an observed stale
readiness frame or actual positive protected startup. Roadmap14/17.4 and separate
body/hold3, producer4, uncertainty5, VM/reply4 and native4.4 remain unchanged.

Decision: private nonclone GuestControlClock retains the original startup cut
and claims work time once before the original process spawn. Capture host
Instant before reading original ActiveHostTurn elapsed time, then set work cut
from the shorter of validated guest duration and original remaining root wall.
That order excludes measurement latency from the available envelope. Zero root/
guest time, guest duration above30s, expired/out-of-bound startup or repeated
start refuses without changing the original cut. No new public constructor,
caller-selected work cut or data-derived admission exists.

Original frame publication and once readiness reception use the earlier of
startup and work cuts through header, payload, metadata guards and final time
check. The startup bound remains at most5s. No read or source inspection restarts
the guest/root clock. Both fixed source families use this contained startup;
configuration/source/Node fresh admission/child ownership remain as before.
Actual later call receiving will need the separately retained work cut and its
own original admission/hold/producer state, not a renewed readiness deadline.

Focused command: cargo test -p reasonbraid-node --lib
 guest_control_clock_keeps_original_startup_guest_and_root_cuts --locked.
Actual a3a87e/1e6cae exit=0/full, one selected invariant test0.00s; production
library compiles32.46s without warnings. Raw/result:
 target/guest_control_clock_2026-10-27/run-1. Fixed host Instant examples cover
root-shorter-than-guest, guest-shorter-than-root/startup-shorter-than-work,
last nanosecond/exact expiry/past expiry, repeat start preserving original cut,
zero/too-large guest, zero root and expired/too-distant startup. No sleep, VM,
provider, Node child, arbitrary socket or budget grant is used by this control.
Formatting67677b/476315 and diff479d01 exit0. No duplicate unchanged collection.

Book/live/task/INDEX/pointer synchronize; README standard commands/public product
wire/SDK/schema/macros unchanged. No new general lesson; scoped private-clock
boundary promoted here. This check qualifies clock invariants/type integration;
actual positive protected child/VM/native qualification stays4.4, actual call
reception2/notice3 follows, full CI/fresh complete API remains later38.3.


## Causal handoff to the fixed source broker

R0909 extends the original clock foundation across actual delayed Python entry.
Native original Node/VM controls reproduce a real VM launch after the Node cut:
the old frame sent the full configured duration before spawn, then Python added
it to its later local start. A fresh original grant queued before Node expiry
was not sufficient to prevent late redemption under that shifted local cut.
The attached PEER-COLLAB.4.3.2.2.2.4.4.5.2 record owns the exact native evidence.

The fixed typed source broker sends literal RB-GUEST-CLOCK-1 plus newline after
capturing its original local start and before preparation. Original Node reads
that bounded preface under unchanged readiness/work cuts, then samples remaining
whole milliseconds from its actual guest cut. Its private frame can only shorten
the configured lifetime; Python applies that duration to the causally earlier
local start. No peer epoch, timestamp, caller-selected cut or permit is accepted.

The private provider duration view also shortens to min(original policy ceiling,
remaining guest lifetime), preserving valid equal configured ceilings. Original
policy ownership and later fresh grant/Dispatch checks remain separate. Static
policy/path validation still runs before spawn; public data-only frames and
legacy preparation launch behavior remain unchanged. The source producer's
separate RB-SOURCE-CLOCK-1 preface retains its own original call/source cut.

Selected native positive/late original VM controls qualify this handoff on the
current macOS profile, with actual executable/parent/VM-argument observation and
original cleanup/root retention. A zero-VM result requires actual broker exit
before parent EOF; an expired observer window is not refusal. Other native
faults, original outer proof, legacy socket repair, Linux/full verification and
trusted adapter opt-in retain their task owners. This data ordering supplies no
creator authentication, remote cleanup fact, usage or root settlement.
