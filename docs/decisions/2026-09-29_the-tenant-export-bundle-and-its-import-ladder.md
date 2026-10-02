---
answers:
  - What is in a tenant export, and what is left behind?
  - How is a tenant export verified before any row is imported?
  - Who can export or import a tenant, and with which key is the bundle signed?
  - What happens when an import meets data it cannot accept?
---
# The tenant export bundle and its import ladder

- **Type:** decision
- **Status:** active. Refines ADR-035's export and import clauses for the engine as built.
- **Owner:** `PHASE-8.5.4`
- **Date:** 2026-09-29
- **Work unit:** `REASONBRAID-DOC-0214`

## What goes in

`PHASE-8.5.4.1`'s ledger decides it table by table (`.doctrine/tenant_data_verdicts.tsv`,
enforced by `TENANT-DATA`): **49 tables carry** the tenant's record, **3 are named** as
dependencies the importer must hold, and **35 are excluded** as state bound to the
exporting site. The export follows the ledger and nothing else, so a table added
later is exported or left behind by the verdict it was given when it was created.

> 🔴 **Corrected by `SIGNOFF-REPAIR.11.82.4` (2026-10-02).** The counts above are the
> ledger's on 2026-09-29. It holds 48 carry, 3 name and 37 exclude today
> (`cut -f2 .doctrine/tenant_data_verdicts.tsv | sort | uniq -c`), tables having been
> judged since; the ledger, not this paragraph, is the count.

The rows a carried table contributes are the tenant's own: by its tenant column, by
the foreign-key chain the census prints for an owned table, and, for shared content,
the rows the carried rows reach: the evidence snapshots the tenant cites or assesses,
their derivations, the resource references they point at, the stored objects those
rows address by digest, and the policy versions the policy records name.

## The bundle

One file, `reasonbraid.tenant-export/1`, canonical JSON (sorted keys, no
insignificant whitespace, UTF-8):

- a **manifest**: the format, the tenant id, the exporting site's schema version (its
  highest applied migration), the export time, the exporting key's public half, the
  named dependencies (resolver ids, routing rule ids, workflow profile id and
  version), and for every carried table its row count and the `sha256:` digest of its
  canonical rows;
- the **rows**, per carried table, in primary-key order;
- the **objects**, the carried stored objects' bytes keyed by their `sha256:` digest;
- the **bundle digest**, `sha256:` over the canonical manifest, rows and objects
  (ADR-011's scheme), and an **Ed25519 signature** over that digest (ADR-027's
  scheme, through the workspace's single `ring` provider).

The signing key is the site's **export identity**, a key of its own, never the
workload CA's: the two sign different things for different parties. In the
development profile it is created on the first export, owner-only, on the
repository volume, the placement ADR-027 gives the release identity.

## The import ladder

Ordered and fail-closed, like ADR-027's adapter ladder. Each rung refuses by name,
and no row is written until every rung has passed:

1. **digest**: the bundle's digest is recomputed from its content and matches;
2. **signature**: the signature verifies under the public key the manifest names;
3. **agreement**: that public key is in the importing site's allowlist of exporters
   it trusts; an unlisted exporter is refused however valid its signature;
4. **schema**: the format is one the importer reads, and the bundle's schema version
   is not newer than the importer's;
5. **dependencies**: every named resolver, routing rule and workflow version exists
   on the importing site; each object's bytes hash to their digest; each carried
   policy version's text matches any version of the same id already present;
6. **authority**: the importing principal holds the site capability to import a
   tenant; a tenant id already present is refused, never merged.

Then one transaction writes every row in foreign-key order. An import that fails
after the ladder rolls back whole.

## The surfaces

Exporting and importing a tenant are site acts under their own capabilities
(`tenant_export`, `tenant_import`), audited like every other, on the site operator's
tool `rb-site`, which already holds the site's database connection and authority.
Verifying a bundle needs neither: `rb-site tenant verify` runs rungs 1 and 2
offline, so a departing tenant can check what it received.

⛔ **Refined when built** (`PHASE-8.5.4.3.2`): export and import are OPERATOR acts,
like issuing a boundary, not grantable capabilities. Only `rb-site` performs them,
and its authority is the database operator role itself; they are audited as
`tenant_export` and `tenant_import` in the site audit, with the bundle's digest.
The export's consistent read runs on a second connection after the operator's
authority is established on the first, which is why `rb-site` opens two.

⛔ **Refined when built** (`PHASE-8.5.4.3.3`): the export reads under the exported
tenant's row-level-security claim, as the product does. `event_log` and
`aggregate_state` force row-level security, and the operator is an ordinary role,
so a read without the claim returned none of their rows and the bundle was sealed
all the same. The book's operator grants include read on every carried table.

⛔ **Refined when built** (`PHASE-8.5.4.4.1`): rung 3's allowlist is the site table
`tenant_exporters`, one row per key with its present status and the act that set
it. `rb-site exporter trust|revoke|list` change and read it, as operator acts
audited `exporter_trust` and `exporter_revoke`. Revoking keeps the row; trusting a
revoked key trusts it again. The key has one spelling, the manifest's `ed25519:`
and 64 lowercase hex digits, so the rung compares text with text.

⛔ **Refined when built** (`PHASE-8.5.4.4.2`): a column the database assigns (a
sequence default, an identity, a generated column) is the exporting site's state and
is left out of every row; the importing site assigns its own. The one instance is
`quota_events.event_id`, which nothing references and no reader orders by, and which
carried as is would collide with the importing site's own events. `TENANT-DATA`
refuses a carried table whose sequence-assigned key another table references, since
the importing site could not preserve that link.

⛔ **Refined when built** (`PHASE-8.5.4.4.3`): the named dependencies include the
OTHER tenants carried rows key into — `card_imports.origin_tenant_id`,
`cross_domain_receipts.remote_tenant_id`, `federation_agreements.remote_tenant_id`
(`tenant_export::COUNTERPARTS`, held equal to the catalog by a live control). The
bundle never carries their rows, so rung 5 requires the importing site to hold each
one. The ledger's earlier reason, that an arrived agreement is a record and never
effective, was wrong in its premise: the foreign key makes the arrival impossible
without the counterpart, and where the counterpart is present the agreement takes
effect only once both tenants' rows are accepted there.

⛔ **Refined when built** (`PHASE-8.5.4.4.4.1`): rung 4 requires the bundle's schema
version to EQUAL the importing site's, not merely to be no newer. A migration between
the two can transform existing rows (0047's backfill gives every tenant present its
quota), and rows imported from an older bundle would skip it. Rung 4 also requires
the bundle's tables to be exactly the carried ones, and each row's columns exactly
its table's on the importing site less the ones the database assigns, so nothing is
dropped or defaulted on the way in.

⛔ **Refined when built** (`PHASE-8.5.4.4.4.2`, `.3`): rung 5 recomputes the
dependencies from the rows rather than trusting the manifest, and adds every foreign
key a carried row holds, satisfied by the bundle or by this site. The write takes
the carried tables in this site's foreign-key order, under the tenant's claim,
inside a savepoint; a row whose key the site already holds is kept as it is, and
the write then reads the tenant back with the export's own selection and refuses
unless every bundle row reads back exactly. That is how shared content is held
to *identical*: not by comparing it beforehand, but by requiring that what
arrived is what left. A refusal rolls back to the savepoint, so the operator act
can record it.

⛔ **Refined when built** (`PHASE-8.5.4.4.4.4`, `.5.4.4.6`): a bundle value the
column cannot hold (SQLSTATE class 22) is refused as `import_value`, the bundle's
fault as a broken constraint is. And a JSON `null` in a column that may also be
SQL NULL cannot travel, since a row is its `to_jsonb` form and both read back as
SQL NULL: the export refuses such a tenant as `ambiguous_json_null`, naming each
table and column, rather than widen the format for a value no writer produces
today. A `NOT NULL` column's JSON `null` is unambiguous and is restored exactly.

## The exit path

`docs/runbooks/tenant-exit.md`: export, verify, carry the bundle to the next site,
import there after that site has listed the exporter's key. What stays behind is
named by the ledger, so a tenant knows before it leaves that its nodes must enrol
again and that its agreements with other tenants arrive as history.

> 🔴 **Corrected by `SIGNOFF-REPAIR.11.82.4` (2026-10-02).** *"Arrive as history"*
> contradicts this record's own refinement of rung 5 above: an agreement with another
> tenant arrives only when that tenant is present at the importing site, and takes
> effect there once both tenants' rows are accepted. The runbook said the same and is
> corrected.

## Rejected

- **The whole-database dump.** It carries every tenant, and a site's backup is not
  a tenant's exit.
- **Signing with the workload CA key.** One key would then vouch for machines and for
  data, and compromising either use would compromise both.
- **Merging into an existing tenant.** Two histories under one id cannot be ordered;
  an import creates the tenant or refuses.
