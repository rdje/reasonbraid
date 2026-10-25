---
answers:
  - Do HTTP and MCP proposal registrations retain caller lifetime?
  - Does proposal registration require an administrative grant?
  - Does a refused MCP proposal still consume an admitted-call quota unit?
  - How are MCP lifecycle storage errors classified?
  - What does the tenant-only Rust register_proposal API authorize?
---
# Policy proposal caller coordination

Owner: PEER-COLLAB.4.3.2.2.2.3.17.1; REASONBRAID-REPAIR-0764.

Registration previously checked the global policy on the pool, the tenant's
thread in a separate claimed transaction, and inserted on the pool. It carried
no principal into that storage path and retained no caller retirement scope.
HTTP had an earlier retirement middleware; the MCP gate checks enrollment and
commits admitted-attempt quota before parsing and running the domain operation.

Both submissions now use one principal-aware API core. It reuses the profile
routing/budget/freshness primitives through crate-private principal aliases,
retains complete Shared caller scopes, reloads binding/retirement and checks
current role/human tenant enrollment before domain reads/writes. One existing
fifteen-second budget covers routing and final work. A borrowed-connection
lifecycle helper sets the transaction-local RLS claim and retains the explicit
tenant predicate, original lookup order, draft row and error classification.
The existing public tenant-only register_proposal signature remains a trusted
storage interface; it does not authorize a principal and now uses that same
borrowed operation on its own transaction. No schema, grant or audit admission
is added. Retired callers use403, changed routing409 and wrong enrollment403.

The MCP gate/parse order and independently committed admitted-call quota are
unchanged: an admitted call can still be counted without a proposal effect.
The old MCP conversion also flattened every lifecycle error into invalid_command.
Using the shared HTTP core repairs that adjacent defect: storage maps to
handler:dependency_unavailable, unrepresentable input to
handler:unrepresentable_input, and ordinary domain refusals still to
handler:invalid_command. The handler:<code> wire shape remains.

cargo fmt -p reasonbraid-server -- --check passes, a syntax/format check only.
Type/native HTTP/MCP retirement, quota, wrong-tenant, policy/thread/duplicate and
error-path controls remain17.2/38.3 for the later batch. The earlier cold check
completed0 while edits continued and is retained as cache/diagnostic work, not a
qualification of the final source. The book is current; Rustdoc stays a labelled
prior snapshot until the later refresh. No provider, Internet, release or wider
lifecycle/command caller qualification changes.

The registry-read baseline changes only the policy_versions reader name from
register_proposal to register_proposal_in_tx, where the identical site-global
catalog lookup now lives. The public wrapper delegates to it. The existing
shared-control adjudication and complete table population remain unchanged;
there is no newly exposed registry read or changed policy-register authority.
