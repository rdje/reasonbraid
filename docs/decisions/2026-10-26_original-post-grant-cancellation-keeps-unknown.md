---
answers:
  - What happens when the original Node worker is cancelled after an actual POST?
  - Does a missing completion release the original root or publish a failure?
  - How is cancellation distinguished from a fixture response timeout?
---
# Original post-grant cancellation keeps unknown

Owner: PEER-COLLAB.4.3.2.2.2.3.3.4.5; REASONBRAID-REPAIR-0822.

Context: cleanc4b388f7/R0821, hooks18ea04/postc34d73 precede ownership.
Public existing held-response paired Event/cleanup contracts bf6932/7dbec1,
positive0284fa and original uncertainty/book/roadmap14/17.4 reviewed. A positive
original completion alone cannot qualify post-grant unknown/cancellation.

Decision: extend only fixed TLS test support and native Rust control with
positive/held modes. Fresh paired events use the existing server one-second
hold bound unchanged. Helper reports sanitized post_arrived only after actual
HTTP POST observation, then waits on original stdin EOF. Finally releases held
response even on Rust failure cleanup; context consumes server threads. Rust
waits for actual arrival, closes/reaps exact original Node worker before helper
EOF/release, and requires held observed/released/not timed out. This ordering
prevents a timed-out response from silently being classified as a cancellation
with an outstanding request. No producer/old diagnostic publisher change or
wider timeout, PID signal, detached reaper or external write.

878409 exit=0/full: cargo test -p reasonbraid-node --test worker_delivery
bound_host_turn_actual --locked -- --include-ignored --nocapture. Two pass/
0fail/0ignored/26filtered,30.77s compile/0.50s tests, zero warnings/no source
changes afterff82dd launch. Native process/full log/result under
target/host_turn_cancel_tls_2026-10-26/run-1. Positive is included because the
helper invocation changed; no unchanged full suite or broad bank repeated.

Actual owned TLS1.3 server observes one exact synthetic request/auth and no key
in body before original parent channel closure. Direct worker is reaped with no
stored completion. Original stopped resolver returns OutcomeUnknown and exact
replay, never Unused or guessed usage. Original outer UncertainHostTurn records
closure/unknown and retains full parent root; no terminal/event/refund, recovery
reports ambiguous rather than safe_to_redeliver, and drop retains charge.
Helper response observed/released without timeout, exact helper child and server
threads consumed, zero handler errors. Positive original completion-to-terminal8/
local once/stub delivery still passes in the same selected command.

Qualification is this actual fixture/direct-worker/unknown-root integration.
No real provider/key/model, VM, actual central issuer/PG, process-tree accounting
or independent descendant-reaping proof, killed-process/restart ledger, cap/
permission fault matrix, full CI or live/default route claim. Remaining native
owners3.3.4 and38.3 retain those gates. Next3.4 reviews the scoped synthetic
integration acceptance from these consumed receipts before launcher feature
implementation; this is not a claim that all broader native work is exhausted.
Book/live/task/INDEX align; README/versions/schema/SDK/macros unchanged. No new
general lesson promoted; this record owns the concrete integration result.

Final pages31e7e4/book694978/cached API5fddd7 exit=0 sequentially, no
fresh Rustdoc or broader bank.
