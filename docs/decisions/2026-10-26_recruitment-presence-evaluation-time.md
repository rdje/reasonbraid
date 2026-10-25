---
answers:
  - Does recruitment judge lease expiry after call or tenant waits?
  - Which clock owns recruitment presence eligibility?
  - Does the presence clock correction alter the public view or state vocabulary?
  - Is lease expiry during recruitment waits natively qualified?
---
# Recruitment presence at its database evaluation time

Owner: PEER-COLLAB.4.3.2.2.2.3.12.1; REASONBRAID-REPAIR-0769.

respondent_candidate selected node_presence.online, whose current view uses
transaction-BEGIN now(). Respond and close pass a fresher database-sampled at
into capability and wake evaluation after waits. The lease could therefore still
read online from the older instant. This is a source finding, not a native
post-expiry dispatch or authorization effect claim.

The candidate SQL now compares the existing exposed lease_expires_at with $2,
bound to that same evaluation at, retaining the null-safe predicate. Both current
callers source at from the database. The comparison still executes in PostgreSQL,
consistent with the accepted database-clock lease policy. All other tuple inputs,
eight-state precedence and eligibility/wake behavior remain. There is no public
view, schema, lease-writer, SDK or vocabulary change. The latest role_execution
view already uses statement-time consent and is preserved.

An expired/missing lease makes lease-live false at this evaluation; the existing
state precedence still applies. Available-only eligibility refuses/skips an offline
candidate; an explicit offline allowance
retains its previous meaning. The small cargo fmt -p reasonbraid-server -- --check
passes, syntax/format only. Actual witnessed wait/lease-expiry, finite-live,
offline-allowed and panel/response controls remain12.2/38.3 for the later batch.
No native race closure, dispatch or wider presence guarantee is promoted.
