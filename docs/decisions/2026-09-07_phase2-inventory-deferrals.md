# Phase 2.4's inventory groundwork: four §17.5/§17.6 controls have nothing to bind yet — deferred with triggers (`PHASE-2.4.3`)

- Date: 2026-09-07 · Leaf: `PHASE-2.4.3` · Decision record

## Context

`.4` picked up the backup/PITR/inventory/migration lane. The census found
zero backup tooling (fixed by `.4.1`), the upgrade path unexercised (fixed by
`.4.2`), and four controls from §17.5–§17.6 that have nothing to BIND in the
dev profile: there is no object store (Phase 4), no canonical Git mirror (the
repository is the dev workspace), no release signing, and no production
deployment whose keys need a recovery procedure. Building machinery for
absent systems would violate the subtraction doctrine (§19.8) — so the honest
act is to name each deferral with its trigger, not to build placeholder
infrastructure.

## Decision

- **Object-store inventory** (§17.5: "object-store versioning or immutable
  backup with manifest inventory") — deferred until the object store exists
  (Phase 4's resource store). Trigger: the first object-store-backed
  resolver/resource write.
- **Canonical Git mirror in a separately administered location** — deferred
  until the canonical policy/repository product surfaces exist (Phase 6's
  Git publication). Trigger: the first policy repository publication.
- **Signing-key recovery procedure** (or a documented non-recoverable key
  rotation design) — deferred until a signing key exists (the release-signing
  design, Phase 9's G9 territory). Trigger: the first signed release
  artifact.
- **Post-restore reconciliation** (database, objects, and Git agree after
  restoration) — deferred with the two above; the `.4.1` restore exercise
  already reconciles the DATABASE's state against its pre-mutation self (the
  only store that exists). Trigger: the first restore exercise that spans
  more than one store.
- **Backup encryption** — deferred with the key story; the dev-profile dump
  is plaintext and the `.4.1` scripts say so.

> 🔴 **Reopened by `SIGNOFF-REPAIR.11.74.5` (2026-09-30): four of these triggers fired
> and nothing reopened them.** Each, as it stands:
>
> - **Object-store inventory** — fired in Phase 4 (the snapshot store). Discharged by
>   design: evidence bytes are rows of `snapshot_objects`, addressed by their digest
>   (`snapshots.rs:447` is the only writer), so the table is the inventory and the
>   database dump is its backup; there is no second store to inventory.
> - **Canonical Git mirror** — fired in Phase 6 (the publication). Nothing to mirror:
>   publications live in PostgreSQL, and the policy source is not in Git at all. It
>   waits on §15.2's policy repository, which the roadmap census lists as unbuilt
>   (`docs/decisions/2026-09-30_the-roadmap-promise-census.md`, owned by
>   `SIGNOFF-REPAIR.11.72.4`).
> - **Signing-key recovery** — fired with the first signed release. Discharged:
>   `docs/runbooks/signing-key-incident.md` is the *"documented non-recoverable key
>   rotation design"* §17.5 allows, for a lost key and for a leaked one, and its
>   closure test drives the re-key and re-signature end to end.
> - **Backup encryption** — the dump is still plaintext. Owned by `PHASE-2.4.5`
>   (`deferred`), due before any profile above the Developer profile is deployed, and
>   stated in the qualification review.

## answers:

- **A deferred control must name its trigger**, not just disappear — each
  item above names the exact product surface whose arrival re-opens it
  (the subtraction doctrine's shape).
- **The `.4.1` restore exercise is the reconciliation that exists** — it
  proves the database restores to its pre-mutation state on every guard
  run; a multi-store reconciliation is a STRENGTHENING of that proof, not a
  missing control.
- **No placeholder infrastructure** — building an inventory for an absent
  object store would be the exactly-once-of-inventory lie; the dev profile
  inventories what it has (the database, via the restore exercise) and
  defers the rest.
