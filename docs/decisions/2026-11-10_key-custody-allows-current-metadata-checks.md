---
answers:
  - Why must a native key loan allow independent current metadata checks?
  - How does key close wait for native custody without blocking current checks?
---
# Native key custody allows independent current metadata checks

- **Type:** `decision`
- **Date:** `2026-11-10`
- **Status:** `active`
- **Owner / source:** R1347, `PEER-COLLAB.4.4.6.3.2.4.2.2.4.1`.

## The fact / decision

Retain actual key-file custody for a native scope without holding the mutex used
by ordinary current metadata checks. Close stops admission first, waits for the
actual native loan to return, and only then retires the last stored file guard.
No original Host/Startup/slot or native-job backreference belongs in that terminal
cell or loan.

## Why

R1339's actual native borrow retains a file mutex guard throughout use;
`Cell.check()` obtains that same borrow. The real-key two-thread liveness control
fails while a loan is held and passes only after release. This would block the
fresh current check needed by a future consumer awaiting its grant. It is a
tracked P1 integration defect repaired before that consumer is enabled, not an
attribution of any historical runtime incident. Exact red/green evidence and
remaining scope are recorded once under R1347 in `docs/tasks/PEER-COLLAB.md`.

## How to apply

Use an actual file Arc for the one active, thread-bound native loan. Ordinary
checks hold only the short storage lock and verify the actual named file/bytes/
original cut. Loan return releases its file Arc before clearing the active
marker; a condition variable then permits final storage retirement. Same-thread
close returns WouldBlock rather than waiting for its own loan. Panic uncertainty
is sticky and actual mutex poison is recovered only for conservative cleanup.

The one-shot anonymous credential-stdin preparation retains this actual borrow,
exposes public checks only, and supplies no public key/FD/callback/cut constructor.
Its private reader closes before the native file loan returns. Fixed native
consumer/job registration, source/pair/key/cut matching and join-before-key-close
remain separate tasks. Metadata success, key closure or a prepared pipe grants
no Node/source/provider permission, usage, refund or known-unused proof.
