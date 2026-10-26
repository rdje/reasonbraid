---
answers:
  - How does server work decoding retain channel8 calls through settlement?
  - Do missing call counts differ between legacy7 and prepared8 reports?
  - Does counted usage change physical reservation selection or existing hashes?
  - Which server decoder checks ran and which native checks remain pending?
---
# Count-preserving server report decoder

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.2.1; REASONBRAID-REPAIR-0785.

A single private version-aware decoder now produces domain input plus all four
reported BudgetDimensions. Prepared8 reads WorkReportV8 and preserves measured/
unknown calls; legacy7/6 retain their one-call default and existing token/time
unknowns. Unsupported private decoder versions refuse. Shared kind classification
and targetless strict validation recognize prepared8 consistently with the fold.
The outer channel gate remains7/6, so no8 HTTP request becomes supported here.
SDK1, node7 and published schemas stay unchanged.

An8 success projects only non-accounting fields into the ordinary domain fold;
its complete reported dimensions travel separately to settlement. All five
success/domain-refusal exits and the known-failure path pass that same typed
report directly to the existing unknown-at-own-held-reservation function. There
is no intermediate one-call reconstruction on the prepared8 path. The physical
reservation still comes from the guarded own inbox row, never a node-selected id.
Authorization/role guards, logical retry outcome and ordinary answer-only fold
hash/first-result idempotency remain unchanged.

A common private failure record retains command/attempt/reason, exact serialized
typed hash body and reported dimensions. Version7 produces the same failure hash
body as before; prepared8 includes usage.calls in it. Historical immutable-binding
refusal and replay, own-node/tenant settlement and failure quarantine keep their
existing ordering. No failed attempt claims a logical answer slot.

Focused rustfmt --edition 2021 --check crates/reasonbraid-server/src/api.rs
crates/reasonbraid-server/src/api/work_report.rs
crates/reasonbraid-server/src/api/work_failure.rs returns0/dbfda0;104f83 source
diff confirms all five result settlement sites plus failure carry reported
values. This is implementation-only syntax/format evidence, not type checking
or runtime behavior. Three actual decoder controls are authored for counted
success/failure, failure hash retention, legacy semantics, missing/invalid/zero/
overrun calls and strict old-reader refusal. They have not run. Native type/
parser/HTTP/PG/version/window/accounting3.3.4 and full CI38.3 remain required
before live opt-in; no broad/cold server compilation is started per this feature.
The director-approved feature-first workflow accepts this small implementation
gate with later batch verification; no build-cost extrapolation is needed.

The first apply attempt was rejected for a repository-path typo before writes;
64a98d confirmed only owned task/memory/index changes and no decoder file.
The corrected patch uses repository-relative paths. No other repository changed.
No generic lesson or macro/G6/G7/G8 qualification promotion is claimed. Next
.3.3.3.1.2.2 activates8/7 with frozen7 publications/operator examples; local
counted reporting and actual issuer still follow their separate prerequisites.

R0786 subsequently implements8/7 and freezes exact7/publishes8. The focused
core publication check passes, while server type/runtime/HTTP/PG and operational
upgrade qualification remain pending. Current7 nodes and SDK1 stay compatible;
actual local counted reporting/issuer is still gated. See
docs/decisions/2026-10-26_server-8-window-and-publication.md.
