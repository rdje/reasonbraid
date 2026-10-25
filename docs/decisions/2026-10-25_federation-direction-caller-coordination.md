---
answers:
  - Do federation direction verbs retain a foreign acting role's lifetime?
  - Is the federation counterparty the acting principal's tenant?
  - What changes when a direction caller retires or its binding changes?
  - Are the new direction caller interleavings natively qualified?
---
# Federation direction caller coordination

Owner: PEER-COLLAB.4.3.2.2.2.3.20.8.2.1; REASONBRAID-REPAIR-0762.

Propose, accept and revoke previously retained only the local target tenant's
Exclusive authority guard. A foreign acting role's enrollment and retirement
could therefore change outside that scope while the request waited or committed.

All three now discover minimal PrincipalRoute coordination IDs, retain the target
Exclusive plus each distinct caller scope Shared, and reload binding/liveness
before admission. Overlap preserves the target's Exclusive mode. Humans still
acquire the target directly. Discovery and final work consume one existing
fifteen-second ceiling. The counterparty is not presumed to identify the caller.
Private DirectionAdminError preserves transaction/commit errors and maps caller
retirement to the existing403 and changed binding to409, without an admission
receipt. Admitted state-machine bodies, authorization outcomes, digest pins,
cross-domain receipts, effect records and responses keep their existing logic.
The counterparty expiry read remains with its separate time owner PEER-COLLAB.4.3.2.2.2.3.11; no new
counterparty guard or effective-agreement guarantee is introduced here.

The director's feature-first policy groups the three closely related verbs in
one implementation slice. cargo fmt -p reasonbraid-server -- --check passes;
this is syntax/format evidence, not type or runtime qualification. Native caller
interleavings and existing federation/profile/authority regressions remain with
the later batch20.8.1/20.8.2.2/20.8.2.3/38.3. The existing cold library check is
background cache/diagnostic work while source changes continue. Rustdoc remains
the explicitly labelled prior snapshot until the later documentation refresh.
No provider, Internet, release or wider command-lifetime qualification changes.
