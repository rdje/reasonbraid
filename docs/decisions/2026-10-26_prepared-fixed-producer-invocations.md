---
answers:
  - How are protected fixed-provider inputs prepared for a single consuming attempt?
  - Can another request with identical bytes replace the original request?
  - What happens after refusal, cancellation, semantic failure or pending cleanup?
  - Does a prepared fixture call confer Node authority or authenticate a private worker channel?
---
# Prepared fixed producer invocations

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.1; REASONBRAID-REPAIR-0802.

The fixed producer already held exact protected inputs and returned its own
accepted stream/evidence. It lacked a reusable preparation boundary retaining
the original request object and preventing accidental repeated consumption.
Source648e84/49f00d/17397a and current diffbe9317 locate that boundary.

Shared harness_provider_fixture.preflight extracts the existing exact input,
lease/stdin/runtime/body/CA/destination/port checks without starting a child.
Both preparation and the existing dispatch use it. Existing dispatch tuple,
endpoint, fixed argv, credential policy and caller cleanup custody stay intact.

PreparedFixtureCall retains original protected objects and request identity in
private slots. It accepts no response/process/command overrides. Reassignment,
deletion, reinitialization, ordinary copying, pickling and subclassing refuse;
repr is redacted. Request bytes and output/response bounds are observations,
not measured usage. This is trusted in-process association, not a sandbox
against arbitrary Python host code, and it does not grant durable spend.

A lock claims the instance once before checks or I/O. Current protected inputs
and original request object are checked again, then the original fixed
completion path supplies facts and actual engine evidence. Another validated
request with identical bytes cannot replace the original. Refusal/cancellation,
semantic failure and CleanupPending all keep the instance consumed. No retry,
refund or automatic resource close follows. Caller retains all protected inputs
and the exact pending owned-child handle until cleanup is actually consumed.
The used observation means instance consumption, not a POST, provider call,
completion or charge. Separate prepared instances/free dispatch remain separate
APIs; no global single-call permission is inferred.

85df76 actual0/full: python3 -B scripts/project_env.py python3 -B -m unittest
 discover -s scripts/tests -p test_harness_prepared_provider.py; 7 tests,0 failures,
0.143s. Synthetic runtime/engine evidence covers no-child preparation, original
request/stdin/FD/evidence, one concurrent winner, same-byte replacement refusal,
closed/changed/cancelled inputs, unchanged CleanupPending custody and semantic
refusal with no second engine attempt. Real TLS/provider/VM/worker spawning and
Node grants were not exercised. Normal SCRIPT-CONTROLS hooks also remain active.

Node-owned private control channel/runtime origin and current-boundary admission,
caps/cancellation remain.3.3.2/.3; cleanup/terminal integration.2.4 and actual
native provenance/central/old-binary qualification3.3.4/38.3 precede activation.
Rust8/Python7/SDK1/server source8/7/journal10 and macro statuses stay unchanged.
README objective/layout/commands unchanged. Book/live/tree/INDEX synchronized;
no generic lesson promoted or live route enabled.
