---
answers:
  - Which channel does the current Rust worker use, and is SDK1 changed?
  - How are independent calls and unknown usage preserved in new reports?
  - What happens to saved7, retired6 and unversioned pending receipts on upgrade?
  - What did the selected worker8 controls actually run and prove?
  - Does this change enable host execution or qualify a real server rollout?
---
# Rust worker8 counted reports

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.3.3.4; REASONBRAID-REPAIR-0795.

R0794 completes the prepared host receipt storage prerequisites. Source
6c0284/8fd41a/0cc99d/87d663/13b2d1/0a0feb identifies the remaining current7
worker projection and fixed channel constant. R0795 advances the Rust node to8,
replays previous7 only, and builds current success/known-failure/dead-letter
reports with strict core8 types. Success/failure project all four independent
ExecutionReport.measured_usage dimensions; there is no legacy1/0 fallback in
that projection. Ordinary SDK1 supervision still measures one actual dispatch,
normalizes tokens as before, preserves unknown tokens and measured zero, and
uses separate whole-turn elapsed seconds. SDK1 and Python7 are unchanged.

Historical known-failure recovery still has no measured usage. A newly created8
receipt omits usage entirely, including calls, and keeps original physical ids/
evidence/history without provider contact. Existing saved7 receipts remain7:
no conversion, payload rewrite, event-id replacement or guessed provenance.
The existing versioned sender permits only the client current/previous window
and peer-advertised window together. No advertised range permits current only.
Retired6/future contexts stay pending unless the server already knows the
original receipt. Unknown context stays unknown; known-events acknowledgement
still precedes context lookup and is no proof of consumption.

Operator sequence: bring remaining6 nodes to7 while a7 server still serves
those nodes, drain unversioned and any retiring6 pending receipts through their
original compatible writer, quiesce/stop/reinspect, upgrade the server to8,
then advance the Rust node to8. The independent Python7 remains supported.
Do not switch a writer/window while its required historical receipts cannot
drain; the existing P1 historical owner .4.3.2.2.2.3.6.2.3.1.3 retains such cases.
There is no fallback handshake/report downgrade or claimed repair tool for
undrainable real history. Frozen schema7/6 publications are not modified.

Focused cargo test -p reasonbraid-node --test worker_delivery counted_worker_v8
--locked first compiles in1m05s, then returns101/5c8fed:0pass/2fail/6filtered at
the shared loopback bind (EPERM), before any product assertion. The sandbox
blocked its local listener; no Rust changes followed. The exact command with
local socket access returns0/18f0a0, full output consumed:2pass/0fail/6filtered,
0.42s cached compile/0.07s tests. Process/log/native receipts retained under
target/worker_8_2026-10-26/run-1 and run-2. No network provider was contacted.

The two selected controls cover actual worker direct/proven completion/failure
through the loopback HTTP stub, count1, input7/output0 versus unknown tokens,
NUL normalization, physical correlation, strict7 refusal of the counted body,
current8 stored/delivered context, historical unknown usage with no dispatch
and unchanged evidence/history. Saved-context control covers real8/synthetic7
sends unchanged, retired6/future/peer/no-range refusals before HTTP, unknown
retention, conflict checks even offline and server-known acknowledgement.
Other event-context and worker-failure current assertions are source-aligned8,
not independently executed. Dead-letter typed8 source compiles; no new actual
unknown-outcome/dead-letter collection is claimed here.

A compatible publisher is now present for explicit8 pending receipts, but the
ordinary worker never invokes host execution/finalization. Host conservation,
actual trusted issuer admission and startup/cleanup custody remain separate.
Journal10/server source8/7/SDK1/macros stay. Native server type/HTTP/PG/accounting,
old binary/rollback, full CI38.3 and fresh Rustdoc stay later before live rollout.
The book/live/current protocol claims align, with dated earlier qualifications
preserved; README objective/layout/commands unchanged. No generic lesson promoted.
