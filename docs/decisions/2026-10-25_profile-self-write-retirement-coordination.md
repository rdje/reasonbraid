---
answers:
  - Does a profile self-write retain its role's lifetime while waiting?
  - Does declaring a profile require an administrative grant?
  - How are concurrent profile versions and retirement ordered?
  - Has profile self-write retirement coordination been natively verified?
---
# Profile self-write retirement coordination

Owner: PEER-COLLAB.4.3.2.2.2.3.15.1; REASONBRAID-REPAIR-0763.

The old put_profile transaction protected the profile version and anchor but
retained no tenant authority guard. An earlier HTTP retirement check could not
retain caller lifetime through later profile-lock waits. Its claim of one
transaction-wide snapshot was also incorrect under READ COMMITTED.

The handler keeps self-only, provenance and availability validation first. Its
minimal tenant lookup supplies a routing hint to the guarded connection-bound
write in the handler. It reuses crate-private profile PrincipalRoute/budget/
freshness helpers, retains target/caller scopes Shared, and reloads binding and
retirement before lineage and version-anchor locks. The self-only gate binds
the target to the acting role. No administrative grant, admission or receipt is added.
A changed binding receives the existing409 family; retirement the existing403.
Unknown-role404, invalid-lineage400, write-stage storage mapping and the existing
content-addressed version/anchor/writer shape remain. Guard acquisition precedes
domain locks; live parallel writes still serialize at the role's existing anchor.
Routing/final work share the existing fifteen-second ceiling and database time
is sampled after guard waits. Atomicity does not imply one statement snapshot.

cargo fmt -p reasonbraid-server -- --check passes. This is syntax/format smoke
only, under the director's feature-first policy. Type/native retirement and
parallel-version controls remain owned by15.2/38.3 for the later verification
batch. The original source review is not a demonstrated post-retirement effect;
no runtime race closure or broader caller-safety qualification is claimed.
The book is current; Rustdoc remains the labelled prior snapshot until refresh.
