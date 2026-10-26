---
answers:
  - How is guest control bound to the original active Node turn?
  - Can copied scope data or arbitrary descriptors create another guest controller?
  - Does creating or dropping the guest-control pair grant dispatch or refund the root?
---
# Original guest-turn control custody

Owner: PEER-COLLAB.4.3.2.2.2.4.3.1; REASONBRAID-REPAIR-0827.
Context: clean4f3a32ff/R0826, hooks8c3f60/posta4ab2b precede ownership.
Original per-call/private pair and canonical checked_scope admissioncb94d4/
f2a7a6, parent interface78b6c9/4b0d43, current GuestSession/broker, roadmap14/
17.4 and book reviewed. Python broker remains synthetic, no inferred Node
allowance or authority from guest requests/console/serialized data.

Decision: ActiveHostTurn.prepare_guest_control consumes the unique original
active into GuestTurnControl owning both anonymous Unix endpoints. No clone,
serialization or public constructor from scope/descriptor/receipt can duplicate
this owner. Pair allocation failure returns that exact active in
GuestControlCreateError; no hold release/retry permission follows. Read-only
turn/scope/node access preserves original scope/parent/local/private clock and
supports existing fresh per-call admission. Endpoints stay private before a
fixed source/worker owner can take them. No process, listener path, new root
hold, durable mutation, worker authentication or provider/VM permission starts
from this allocation. Dropping closes endpoints and retains root charge.

03eab2 exit=0/full: cargo test -p reasonbraid-node --lib --test worker_delivery
bound_guest_turn_control --locked. Library1pass/0failure/59filtered, integration
1pass/0failure/28filtered; compile1m18s/tests0.00s+0.02s, zero warnings. No source
changes afterc1bd16 launch. Native process/full log/result retained under
target/guest_turn_control_2026-10-26/run-1.

Actual private Unix pair has no named local/peer path, both endpoints CLOEXEC,
exact peer drop yields EOF. Actual Node/SQLite/local/owned HTTP stub observes
original node/scope/attempt/binding/deadline/parent unchanged, pending call
borrowing the exact held turn through existing fresh gates, no extra local debit
or dispatch fact/outgoing event/terminal, retained parent root after drop, and
recovery ambiguous/no safe redelivery. Pair creation failure behavior is source/
ownership checked, not a forced OS descriptor-exhaustion qualification.

No worker/VM/provider/actual central issuer/PG, source/endpoint authentication,
new grant, full CI or live/default route is qualified. Fixed operator config/
source preparation4.3.2, bootstrap/readiness4.3.3 and fresh Node per-call broker
attachment4.3.4 follow; native4.4/3.3.4/38.3 and compiled SDK5 retain their gates.
Book/live/task/INDEX align; README/objective/layout/commands, wire/schema/SDK/
macros stable. No general lesson or extra authority promoted from data.

Final pagesc93381/book02f26c/cached API45e4e0 exit=0 sequentially, no
fresh Rustdoc or broader bank.
