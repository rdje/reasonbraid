# Runbook: a tenant leaves one site for another

- Owner: the director (the accountable owner, `docs/decisions/2026-09-06_accountable-owners.md`)
- Leaf: `PHASE-8.5.4.5.2` · Date: 2026-09-30 · Profile: dev (one database per site)
- Scope: a tenant's carried data moves from the site it leaves (site A) to a
  site it arrives at (site B), as a sealed bundle. The design and what the
  bundle carries are `docs/decisions/2026-09-29_the-tenant-export-bundle-and-its-import-ladder.md`;
  the commands and every refusal are the book's
  [site authority](../book/src/site-authority.md) chapter.

## Detection

This is a planned procedure, not an incident. It starts when a tenant asks to
leave, or when site A is retiring and its tenants must go somewhere. Nothing in
the product starts it on its own.

## Authority

- **At site A:** a database operator with the book's grants runs `rb-site tenant
  export`. The export is audited as `tenant_export` with the bundle's digest.
- **At site B:** a database operator runs `rb-site exporter trust` for site A's
  key, then `rb-site tenant import`. Both are audited (`exporter_trust`,
  `tenant_import`).
- The two operators are different people at different sites. Neither can act at
  the other's site, and neither needs to.

## Safe first actions

1. **At site A, export.** The bundle is written owner-only and never over an
   existing file:
   ```bash
   python3 -B scripts/project_env.py target/debug/rb-site tenant export --tenant 'ten_<UUID>' \
     --out target/exports/tenant.bundle --reason 'the tenant leaves for site B'
   ```
   If the export is refused as `ambiguous_json_null`, some of the tenant's rows
   hold a value the bundle cannot carry exactly. The audit's target names each
   table and column. Resolve those rows with the tenant before exporting again.
   If it is refused as `confidential_unexportable`, the tenant holds a thread
   classified `confidential`, which no export control covers yet: the audit's
   target names the threads. A tenant with such a thread cannot leave today.
2. **At site A, verify** the file before it leaves, and note the digest and the
   `exporter_key`:
   ```bash
   python3 -B scripts/project_env.py target/debug/rb-site tenant verify target/exports/tenant.bundle
   ```
3. **Carry the key out of band.** Site A's operator gives site B's operator the
   `exporter_key` over a channel the two already trust (a call, a signed
   message), never inside the bundle's own transport. The signature proves which
   key sealed the bundle; only this step says the key is site A's.
4. **Carry the bundle** by any means. It is signed, so a changed byte is refused
   at site B (`bundle_digest`, naming the changed tables).

## Diagnostic queries

- `rb-site tenant verify <file>` at either site, with no database: the digest,
  the exporter key, the schema version, and the counterpart tenants the rows
  name.
- `rb-site exporter list --reason '…'` at site B: the keys it trusts, and which
  it has revoked.
- The audit at either site: `tenant_export`, `exporter_trust` and
  `tenant_import` rows, each with the digest in its target. A refused import's
  target says what differed.

## Containment

An import is all or nothing: a refusal leaves no row of the tenant at site B.
What to do with each refusal:

| Refused as | What it means | What to do |
| --- | --- | --- |
| `exporter_untrusted` | site B does not trust the sealing key | step 3, then `rb-site exporter trust` |
| `bundle_digest`, `bundle_signature`, `bundle_manifest` | the file changed, or was not sealed by the key it names | get the file again from site A; do not import a changed file |
| `schema_version` | the two sites are at different schema versions | upgrade the older site; the versions must be equal |
| `missing_dependencies`, `missing_references` | the rows name resolvers, rules, profiles, tenants or rows site B does not hold | register them at site B, or bring the counterpart tenant first |
| `tenant_present` | the tenant is already at site B | an import never merges; stop and find out why |
| `import_constraint`, `import_value`, `read_back` | a row cannot land at site B exactly as it left | the audit's target names the table; this is a defect to report, not to work around |

## Recovery

1. **At site B, trust site A's key:**
   ```bash
   python3 -B scripts/project_env.py target/debug/rb-site exporter trust 'ed25519:<64 hex digits>' \
     --reason 'the tenant arrives from site A'
   ```
2. **At site B, import:**
   ```bash
   python3 -B scripts/project_env.py target/debug/rb-site tenant import \
     --bundle target/exports/tenant.bundle --reason 'the tenant arrives from site A'
   ```
   The receipt counts the rows written per table. The import has already read
   every row back and compared it to the bundle before it committed.
3. **At site B, re-export the tenant and compare** the manifest's per-table
   counts and digests with site A's bundle. They must be equal, table for
   table.
4. **At site B, revoke site A's key** once the tenants it brings have all
   arrived: `rb-site exporter revoke`. The record of the trust stays.
5. **The tenant redoes what cannot travel.** Its nodes enrol again at site B:
   workload identity belongs to a site, not to a tenant. Values the database
   assigns, such as a quota event's sequence number, are assigned afresh.
   An agreement with another tenant arrives only if that tenant is already at
   site B (the import refuses the bundle otherwise, at its dependencies rung),
   and takes effect there once both tenants' rows are accepted.

## Evidence preservation

- Keep the bundle file and its `tenant verify` output until site B's re-export
  matches (Recovery step 3).
- Keep both sites' audit rows. The digest in `tenant_export` at site A and in
  `tenant_import` at site B is the same, and it ties the two acts together.

## Communication

- Tell the tenant before the export what stays behind: its nodes, and anything
  the tenant-data ledger (`.doctrine/tenant_data_verdicts.tsv`) keeps at the site.
- Tell the tenant when site B's re-export matches.
- ⚠️ **Tell the tenant what stays at site A.** The export copies the tenant; it
  does not remove it. The product has no command that removes a tenant from a
  site, so after the exit site A still holds every row it exported. The tests
  remove a tenant with scaffolding that runs as the database superuser, which is
  not an operator procedure.

## Closure tests

- `a_tenant_leaves_one_site_and_arrives_at_another_unchanged`
  (`crates/reasonbraid-server/tests/tenant_import.rs`): site A exports through
  the operator act; site B, migrated from empty, trusts A's key and imports; B's
  own export carries the same rows and per-table digests.
- `the_documented_operator_exports_a_tenant_with_its_events`
  (`crates/reasonbraid-server/tests/site_operator_cli.rs`): the commands above,
  run as the ordinary role the book provisions.
- `the_operator_act_audits_every_rung_and_imports_a_trusted_bundle`
  (`crates/reasonbraid-server/tests/tenant_import.rs`): a malformed, a changed,
  an untrusted, a revoked and an already-present bundle, each refused and
  audited under its code.
