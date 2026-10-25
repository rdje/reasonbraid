---
answers:
  - Does capability attestation retain a foreign caller's lifetime?
  - What happens when an attestation caller retires while waiting?
  - Is profile administrative caller coordination natively verified?
  - Does card import distinguish the origin from its acting caller?
---
# Profile administration caller coordination

Owner: PEER-COLLAB.4.3.2.2.2.3.20.7.2; REASONBRAID-REPAIR-0761.

Attestation previously retained only the target Shared guard. The preliminary
HTTP retirement check could not retain a foreign acting role's lifetime through
later waits and the final commit. The writer now follows the existing node
administration PrincipalRoute pattern: discover minimal role coordination IDs,
retain target/enrollment/retirement scopes in Shared mode, and reload binding
and retirement before admission. Humans keep direct target acquisition. Both
phases consume one existing fifteen-second budget.

Private ProfileAdminError preserves transaction/commit errors and maps a retired
caller to the existing403 response and changed binding to409. These refusals
carry no authorization receipt. The admitted authorization, taxonomy/evidence,
profile anchor/version write, final effect and HTTP response logic are preserved.
The same implementation unit now covers card import. A private routing/freshness
helper is shared by both operations. Import retains target Exclusive, origin
Shared and distinct caller Shared scopes, preserving stronger modes on overlap.
The origin is never presumed to identify the caller. Admission, digest/consent
checks, provisioning, the existing grant-issuer limitation, replay/receipts and
the final effect keep their existing logic. This batches two closely related
operations under one small feature check, as the director requested.

The per-feature check is cargo fmt -p reasonbraid-server -- --check. It establishes
Rust syntax/format only. The cold cargo check -p reasonbraid-server --lib --locked
continues as background batch/cache work; it does not block feature delivery or
claim a current-source qualification while edits continue. Type and native
profile/federation/issuance interleavings, whole-library tests and strict lint
are explicitly deferred to the later batch20.7.1/20.7.3/38.3. This record describes the
implementation and a syntax/format smoke check, not native race qualification. No new public
Rust SDK surface, provider invocation, Internet or release qualification follows.
