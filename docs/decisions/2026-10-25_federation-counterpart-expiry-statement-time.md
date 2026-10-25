---
answers:
  - Does federation acceptance judge counterpart expiry after waits?
  - Why not reuse accepted_at to check the counterparty's lifetime?
  - Do the expiry correction's digest and receipt shapes change?
  - Is counterpart expiry during waits natively qualified?
---
# Federation counterpart expiry at statement time

Owner: PEER-COLLAB.4.3.2.2.2.3.11.1; REASONBRAID-REPAIR-0768.

The acceptance terms lookup used expires_at > now(), where now is transaction
BEGIN time before guard/admission waits. A counterpart could therefore lapse
during a wait and still meet that predicate. This is the source finding; no
native disclosure, dispatch or effective-agreement consequence is asserted.

The predicate now uses statement_timestamp(), matching the existing borrowed
federation agreement helper's convention. It judges lifetime at the terms
lookup after prior waits. Reusing at would leave an admission-wait gap because
at is sampled earlier for authority evaluation. accepted_at retains that
post-guard authority timestamp. Only the expiry predicate and explanatory
comments change: target/caller guards, own-row result precedence, term digest,
accepted_against, receipts, effect and HTTP families remain. Null expiry stays
unbounded; the existing strict > keeps the half-open end boundary.

An expiry found at lookup reaches the existing NoCounterparty refusal for a
proposed local row, with no accepted transition or agreement receipt. It does
not change how effective bilateral agreement is evaluated by later consumers.
The per-feature cargo fmt -p reasonbraid-server -- --check passes, syntax/format
only. Existing expired/live controls were reviewed; actual guard/admission-wait,
null/live/earlier-expired and precedence/receipt qualification remains11.2/38.3
in the later batch. No native race closure or broader qualification is promoted.
