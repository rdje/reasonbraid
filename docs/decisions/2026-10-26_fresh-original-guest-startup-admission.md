---
answers:
  - How does guest startup recheck fresh original Node admission?
  - Does a successful guest startup preflight mint a reusable launch permit?
  - Does guest startup admission write a hold, marker or event?
---
# Fresh original guest startup admission

Owner: PEER-COLLAB.4.3.2.2.2.4.3.3.3.2.1; REASONBRAID-REPAIR-0834.
Context: cleanc8db1cb8/R0833 hooksce785c/postc744bc before activation9807ec.
Canonical start/call admissionfd75d3/5ecbae and Node statec5126e, original
preparation/roadmap11/17.4/book reviewed before code. Actual child lane split
keeps fresh startup preflight separate from protected work/child ownership.

Decision: PreparedHostGuest.check_startup_admission() first/last checks original
source/interpreter/remaining wall, retains the exact original Node Schedulable
read guard across its canonical journal check, and calls check_admitted_host_startup
with the exact original immutable scope. Short BEGIN IMMEDIATE transaction uses
existing start::checked_scope for Dispatched and fresh current time; it writes no
logical row, hold, marker, terminal or event. The existing checker revalidates
original snapshot, closure/deadline, attempt state and physical command binding,
fresh cached server-clock/admission/epoch and original parent window. No second
policy implementation or copied-snapshot authority is introduced.

The return value is not a reusable permit or proof of later freshness. Actual
launch must invoke this at its own boundary; inference retains fresh original
per-call admission/Dispatch before bytes. Preflight starts no child, VM, model
or broker, changes no local root debit and cannot settle/refund. I/O/domain
failure retains original preparation; error cause is kept through io::Error.
No late-evidence path is forced through fresh spending admission by this change.

Verification: cargo test -p reasonbraid-node --test worker_delivery
bound_guest_startup_admission --locked, actual9635c1 exit=0/full. One control/
two fresh scopes0.03s, compile1m10s, zero warnings. Raw/result under
target/guest_startup_admission_2026-10-26/run-1. Actual Node/SQLite/local/stub
initial success then original closure/epoch refusal while source metadata remains
valid. Exact scope/attempt/root retained, no event/terminal/local debit change.
Original canonical algorithms unchanged; format011761/diff4afc1d exit=0, no Rust
edits after launch. No actual process/VM/central issuer/provider/full CI claim.
Final pages7eed35/book096883 exit=0; historical cached API restored separately,
fresh Rustdoc/full bank later.

Consequences: protected project-local private environment and exact child/
transport/cleanup owner2.2 follows and must call this itself. No detached permit,
default route/public wire/schema/SDK/README command or macro qualification change.
Book/live/task/INDEX/pointer synchronized; no general lesson promoted.

Documentation completion: R0834 commitbb7239b8 omitted the generated Epoch index
link from staging. Post-check8c6cc0 detects dirty book-index; exactdiff8706b7 is
that one generated link, already produced7eed35/built096883. DOC0312 owns the
same-leaf correction before next feature; no runtime/code recheck or history
rewrite. Generated-pages check/normal commit complete the lockstep omission.
