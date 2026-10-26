---
answers:
  - Does the Rust worker now emit channel7 known-failure receipts?
  - How are failed attempts delivered without dispatching the provider again?
  - Which usage and failure reason does the worker report?
  - What happened to the retired node-secret CLI flag?
  - Which worker7 checks are executed and which qualification is still pending?
---
# Rust worker7 failure receipts

Owner: PEER-COLLAB.4.3.2.2.2.3.6.2.4.2; REASONBRAID-REPAIR-0774.

R0774 moves the Rust channel constant to7 after server-first activation R0772.
Successful results, dead letters and failures use the separate strict core7
vocabulary. The worker calls execute_attempt_reporting with both completed and
failed callbacks. They share one freshly minted event id: only the chosen
terminal state writes it, in the same transaction as its terminal attempt.
Both direct runtime failure and lookup-proven failure use the paired writer.
No provider retry is introduced; unknown outcomes and pre-dispatch refusal keep
their existing separate rules and the public completion-only APIs remain intact.

The failure report identifies the physical command and durable attempt. Measured
elapsed seconds accompany it. SDK1's reason-only failure supplies no measured
token counts, so omitted tokens stay unknown and central settlement keeps the
reserved amounts. Neither the reason nor the absence of counts is a zero-charge
adjudication. No client reservation/cost/confidence field is supplied.

An outgoing failure reason replaces NUL scalars with U+FFFD. It is bounded to
16 KiB UTF-8 including a visible truncation marker; truncation occurs on scalar
boundaries. Full original reason stays in the local attempt evidence. This is
a wire representation, not a modification of the provider fact. Success content
continues to preserve its existing NUL-position map independently.

Delivery uses Node::deliver_journaled_event: pending transport loss/deferred
schedulability reconcile the original event id, accepted or permanently refused
receipts are recorded by the existing acknowledgement path. The worker's retry
refusal suppresses an extra dead letter if that operation already has a failure
report with no recorded refusal. A refused receipt retains the old dead-letter
fallback without dispatch. Existing journals have no schema/profile migration.
Historical terminal failures that lack reports are deliberately not reconstructed
from timestamps in this slice; recovery belongs to6.2.4.3.

The obsolete --node-secret argument is removed from rb-node parsing/help.
Both active versions6/7 use workload certificates. Update scripts before node
upgrade. The synthetic rollback probe no longer passes the obsolete argument to
either binary; this is argv maintenance, not an operational rollback pass.
Rehearsal safety38.5 and native protocol/accounting qualification remain later.

Authored controls cover direct/proven worker failure, typed physical/attempt
identity, original local reason versus storable wire reason, unknown tokens,
measured elapsed, acknowledgement, repeated processing, no extra provider call,
refusal fallback and bounded multibyte/NUL text. CLI controls now require unknown
argument refusal and help absence while preserving no-flag identity startup.
The Rust implementation gate is syntax/format only. Four focused Python controls
pass, including both rollback argv without launching either binary or a native
rehearsal. The initial argv control was blocked by sandbox loopback binding; its
socket is now mocked, matching its argv-only purpose. No policy/gate weakened.
Native worker/CLI/server/restart, lint and full CI38.3 remain deferred. The
older selected journal/supervisor cold run finished actual0 (7994dc/full output,
receipt target/atomic_failure_2026-10-26/run-1/result.json): each selected test
passed, with51/8 filtered, after24m58s compilation. Later source changes mean
this bounded confirmation cannot qualify final worker7 source. Macro statuses,
G6/G7/G8 and provider/billing claims remain unchanged.
