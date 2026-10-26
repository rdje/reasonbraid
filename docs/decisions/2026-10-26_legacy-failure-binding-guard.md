---
answers:
  - How does historical failure recovery avoid settling an overwritten reservation?
  - Does migration0129 automatically qualify old command bindings?
  - Can a node supply immutable-binding provenance or choose a reservation?
  - Do finalized failure receipts still replay when provenance is unavailable?
  - Which legacy-binding checks remain in the later native batch?
---
# Guard legacy failure settlement before journal recovery

Owner: PEER-COLLAB.4.3.2.2.2.3.6.2.4.3.1; REASONBRAID-REPAIR-0775.

R0770 made risky retries new physical commands prospectively. Pre-upgrade
same-command retries could overwrite the reservation JSON while an older node
was offline. A journal's latest local attempt or duplicate flag cannot prove
that the central binding was not replaced without that node seeing it. Current
administrative effects preserve the target and applied/refused outcome, not
missing reservation generations. This is source-derived, not a census of live
historical databases. Existing reconciliation6.2.3.1.3 owns retained independent
evidence and eventual repairs/adjudication; unknown old charges remain counted.

Before emitting historical receipts, R0775 adds a private server-owned
work_binding_immutable marker. Migration0129 adds it NOT NULL/defaultfalse for
existing rows, then changes the insertion default totrue for prospective
commands. Existing data is not backfilled, including apparently usable legacy
payloads. The previously expanded node_inbox_state view keeps its columns/order;
no delivered payload, channel schema, version or client authority field changes.
Only the supported current writer's immutable physical command/reservation
contract justifies new insertion provenance. An operational rollback to older
writers is not qualified merely because they can read an expanded schema.

The guarded/fenced tenant-bound physical lookup locks and reads the marker with
the command. A fresh work_failed for an unproved row returns invalid_transition
before physical idempotency claim, settlement or quarantine. It still has its
ordinary received-event fact. No reservation identity is accepted from the node.
For unavailable provenance with an already finalized physical outcome, an exact
tenant-scoped existence lookup allows the existing claim's hash/replay check;
there is no new settlement. A conflicting hash remains a conflict. The legacy
lookup explicitly sets the tenant RLS claim before reading idempotency.

This is a conservative failure-settlement boundary, not historical binding
reconstruction or an automatic operator verdict. All pre-upgrade unproved rows
retain allowance even when their history might ultimately establish a stable
binding. The recovery writer can journal/report that a failure happened without
inventing authority to charge whichever hold the latest JSON names. The separate
historical reconciliation owner must resolve those rows using retained evidence
or an authorized adjudication; the API exposes no marker-edit shortcut.

Authored node_work controls verify new insertion provenance, an unproved legacy
refusal with unchanged hold/no quarantine/no result slot, a synthetic verified
positive, and prior finalized replay after unavailable provenance. The test-only
SQL marker edit is a control, not a production adoption workflow. Existing strict
report/usage, own-hold settlement, no answer and contradictory result controls
remain. The local gate is syntax/format smoke only; native migration0128→0129,
HTTP/accounting/tenant and rollback qualification remain6.2.4.4/38.3. No production
data, provider, billing or macro qualification claim is made. Historical receipt
journaling/restart follows6.2.4.3.2 after the clean commit.
