# Evidence: who may read, cite and assess it

## In short

A tenant's evidence is shared where it can be and private where it must be. This
chapter gives the rules: who may read a snapshot or an assessment, what citing
costs and what it is refused for, how references and the resolvers behind them
work, and how a deliberation records an assessment. What a snapshot is comes
first, in [evidence snapshots](evidence.md); how evidence is fetched is
[Annex B](annex-acquisition.md).

## Who may read an evidence snapshot

An evidence snapshot is one row shared by every tenant that acquired the same
bytes. `resource_references` is unique on `(original_locator, expected_digest)`
and `snapshot_objects` is keyed by digest alone, so two tenants citing the same
URL at the same digest hold the same snapshot: that is the content-addressed
design, not an accident, and it is why the row carries no owning tenant.

What names the tenant is the decision to disclose the row. `evidence_citations`
records which tenants cited which snapshot, and the server writes a citation
every time a snapshot is acquired through `POST /v1/snapshots` or through a
resolver pack — on a replay as well as on a first acquisition. Five surfaces
read that citation:

| Surface | A tenant that cited the snapshot | Any other enrolled tenant |
| --- | --- | --- |
| `GET /v1/snapshots/stale` | the tenant's own stale rows, by its own horizon | those rows are absent from the list |
| `GET /v1/snapshots/{id}` | 200 with the row | 404 |
| `GET /v1/snapshots/{id}/derivations` | 200 with the children | 404 |
| `GET /v1/snapshots/{id}/assessments` | 200 with the tenant's OWN assessments | 404 |
| `DELETE /v1/snapshots/{id}` | withdraws the tenant's own citation | 404 |

A tenant that did not cite a snapshot receives 404 rather than 403. The two
answers are deliberately indistinguishable: a refusal that separated them would
confirm that an identifier exists, which is the enumeration the binding closes.

A principal that is enrolled nowhere is refused earlier and differently: a
well-formed but unknown principal receives **403** `unauthorized` from the
enrollment gate, and a principal whose identifier is not of the right shape
receives **401** `unauthenticated` from the header parser, before any gate
runs.

Recording the citation on the write is what makes the read safe to narrow. If
the reads had been filtered without it, a tenant that submitted a snapshot
someone else had already acquired would have been refused its own evidence.
Instead the replay records the second citation, both tenants read the shared
row, and a count of `evidence_citations` for that snapshot returns 2.

## A tenant's own freshness horizon

A snapshot's `fresh_until` is the citing tenant's own decision about when to
re-acquire, so it is kept on that tenant's citation rather than on the shared
row. `POST /v1/snapshots` records the submission's `fresh_until` on the caller's
citation, and a re-acquisition of the same bytes replaces it. `GET
/v1/snapshots/stale` lists the rows whose horizon has passed *for this tenant*,
and `GET /v1/snapshots/{id}` shows the reader's own horizon. Another tenant that
cites the same bytes keeps its own horizon: its acquisitions never change yours.

For example, tenant A acquires a page with a horizon an hour in the past, so
the row is on A's stale list. Tenant B then acquires the same bytes with a
horizon a week away: the row is not on B's list, and it stays on A's. When A
re-acquires with a week's horizon, the row leaves A's list, and B's later
choice of a past horizon puts it back on B's list alone.

A re-acquisition that omits `fresh_until` leaves the tenant with no horizon, so
the row leaves that tenant's stale list. Horizons are stored at microsecond
precision. Citations recorded before migration 0116 carry the horizon the shared
row held, the only one that was ever recorded.

A submitted `fresh_until` date may carry an RFC 3339 offset. The stored
horizon is a UTC instant at PostgreSQL's microsecond resolution. A replay
keeps the original retrieval time and records the new horizon on the
re-acquiring tenant's citation.

Filing commits the snapshot and citation together for both storage classes.
If the citation write fails, the transaction also rolls back the new snapshot
and any newly stored inline bytes. A failed replay preserves the previous
refresh time and citation horizon. When the store recovers, the same input can
be retried. Concurrent filings of the same live identity share its snapshot
ID and record each successful caller's citation.

The snapshot read returns the UTC retrieval time, refresh time, deletion
time and the reading tenant's freshness horizon at stored precision.
Optional dates appear as JSON `null` until the corresponding fact exists.

## Who may read an assessment

An assessment is an authored opinion rather than a shared receipt, and the
schema already says so: `claim_assessments` replays on
`(claim_id, snapshot_id, assessment, author)`, so two tenants asserting the same
thing about the same evidence hold two separate rows. It therefore carries a
server-recorded `authored_by_tenant`, and both assessment reads return only the
rows the reading tenant wrote:

| Surface | Returns |
| --- | --- |
| `GET /v1/snapshots/{id}/assessments` | the reader's own assessments of a snapshot it cited; 404 if it did not cite the snapshot |
| `GET /v1/claims/{claim_id}/assessments` | the reader's own assessments of that claim, each labelled with its `claim_namespace` |

The lists return assessments oldest first. Their `created_at` values and the
`derived_at` values on a snapshot's derivation list use UTC with PostgreSQL's
stored precision. For example, a stored fractional second can appear as
`1969-12-31T23:59:59.123456Z`.

A claim can span several snapshots. The claim-keyed route scopes its results
to the reading tenant's own assessments. A `claim_id` may be a caller-assigned
label from the standalone route or a digest computed and membership-checked
by the deliberation writer. The row identifies the submission path through
[`claim_namespace`](#the-two-assessment-namespaces).

Two tenants that cite the *same* snapshot each read their own assessments of it
and not the other's. Their `derivations` of it remain shared, because a
derivation is content-addressed in the way a snapshot is — that half is open
under the same leaf family.

**An assessment's author is the principal that submitted it**
(`SIGNOFF-REPAIR.7.4.7`). Until that repair `author` and `verifier` were fields
of the request body, so any principal could attribute an assessment to anyone.
Neither route takes them now: the server records the authenticated principal as
`author`, and a body naming `author` or `verifier` is refused as an unknown field,
for example (captured from the control):

```json
{
  "code": "invalid_command",
  "message": "Failed to deserialize the JSON body into the target type: author: unknown field `author`, expected one of `claim_id`, `snapshot_id`, `assessment`, `excerpt`, `selector`, `rationale`, `source_authority`, `freshness`, `independence`, `uncertainty` at line 1 column 33"
}
```

The route's other body refusals keep their HTTP status and gain the same `code`:
`413` for a body over the size limit, `415` for one not sent as JSON.

**Resubmitting an assessment** (`SIGNOFF-REPAIR.7.4.8`). The same claim,
snapshot, kind and author name one assessment. Sending it again unchanged
returns the same `assessment_id`. Sending it again with anything else changed
(`excerpt`, `selector`, `rationale`, or one of the four quality indicators) is
refused, naming what differs, and the stored row is left as it was:

```json
{
  "code": "idempotency_mismatch",
  "message": "this claim, snapshot and kind already carry your assessment `asn_…`, and this one differs in excerpt, rationale; a changed assessment is not stored over it"
}
```

That is `409` on `POST /v1/assessments`, the code a reused key with a different
payload gets everywhere in the API. In a thread's `assess` step the
contribution is refused with `400 invalid_command` and the same sentence,
because there the command has its own idempotency key and `idempotency_mismatch`
would read as that key's. Until the repair both writers answered as if the
change had been stored: the route with the first row's id, the step with a
contribution event carrying an excerpt the row never held.

A **verifier** is not recorded at all. ROADMAP §12.7 has an assessment record its
author and verifier, and §12.8 describes the verifier as *a second authorized
verifier*: a different party's act. Nothing here performs one yet
(`SIGNOFF-REPAIR.7.4.13`), so `verifier` reads `null` on every new row. Rows
written before the repair keep the `author` and `verifier` their callers wrote.

Two limits are published rather than implied:

- **Snapshots written before this binding have no recorded citer, so no tenant
  reads them.** The attribution cannot be recovered: the only actor column
  reachable from a snapshot is a reference's `submitted_by`, which stores a
  one-way `Uuid::new_v5` of the submitting subject that joins to no identity
  table, and which the locator replay leaves naming the first citer regardless.
  Re-acquiring such a snapshot records the citation and restores the read.
- **Who may delete shared evidence is settled** (`SIGNOFF-REPAIR.7.4.4`; it used
  to be open here). A shared row could be tombstoned by any one of its citers,
  which removed it from the others' staleness surface and stamped their receipt
  with a reason they never wrote. The verb now withdraws the caller's own
  citation; tombstoning a shared row is a site act — see below.
- **An assessment written before its binding has no recorded author tenant** and
  is likewise read by no one. There is nothing to recover it from: `author` is a
  caller label, not a principal.
- **An assessment written before the namespace column has no recorded
  namespace**, and nothing backfills one. Which writer produced such a row is not
  recoverable even in principle: the only evidence would be the *shape* of its
  `claim_id`, and a caller could always type the minted shape — which is the
  collision the column exists to record. The row keeps its `null` namespace and
  is read as unattributed.

Run the control in the owned disposable PostgreSQL environment:

```bash
RB_DEMO=0 bash scripts/run_pg_tests.sh profiles
```

`the_evidence_reads_are_bound_to_the_citing_tenant` drives two enrolled tenants
through all five surfaces, including the shared row both of them cite.

## Withdrawing a citation, and tombstoning a shared row

These are two acts, and `SIGNOFF-REPAIR.7.4.4` separated them because one verb
carried both. A snapshot two tenants cite is ONE row — the pair key and ADR-011's
digest addressing make it so — and binding the delete verb to a *citing* tenant
does not separate two citers, because both are citers.

| Act | Verb | Authority | Effect |
| --- | --- | --- | --- |
| Withdraw a citation | `DELETE /v1/snapshots/{id}` | the citing tenant | that tenant stops reading the row; no other citer is affected |
| Tombstone one named row | `POST /v1/snapshots/{id}/tombstone` | a site `evidence_expire` grant | `deleted_at` + the operator's reason, visible to every citer |
| Tombstone every due row | `POST /v1/snapshots/expire-due` | a site `evidence_expire` grant | the retention sweep |

*Withdrawing* says "this tenant no longer relies on this evidence" — a statement
about one tenant's own reliance. *Tombstoning* says "this evidence must not be
relied upon by anyone" — a statement about shared bytes, which is the authority
the retention sweep already needs, because `retention_class` is a column on the
shared row.

The withdrawal is **recorded, not deleted**: the citation row keeps
`withdrawn_at`, `withdrawn_by` and `withdrawal_reason`, so *who stopped relying
on this, when and why* still has an answer (§12.9, *never a silent
disappearance*). A withdrawn citation is not a citation — every disclosure
surface in the table above requires `withdrawn_at IS NULL` — and **citing the
evidence again restores it**, keeping the original `cited_at` and `cited_by`.

Two behaviours are deliberate and worth stating, because the obvious
alternatives leak:

- **A delete is never refused because someone else cites the row.** Refusing
  would let a caller learn whether another tenant cites a snapshot by watching
  its own delete succeed or fail — the cross-tenant existence §9.8 forbids.
- **The last citer withdrawing does not tombstone the row.** That would hand any
  tenant the shared-row authority by the back door of being the only citer. A row
  nobody cites is read by nobody until it is cited again, and the retention sweep
  reaps it on its class TTL.

The tombstone remains irreversible — nothing clears `deleted_at` — but it is now
reachable only through an authorized, audited site act. What a tenant can do is
fully reversible.

### What a tombstoned snapshot refuses

A tombstoned row stays readable, with its reason, to every tenant that cites it.
Nothing new may rest on it (`SIGNOFF-REPAIR.7.4.6`):

| Request | On a tombstoned snapshot |
| --- | --- |
| `POST /v1/derivations` naming it as the parent | `400 invalid_command`, even to re-file a derivation made while it was live |
| `POST /v1/assessments`, or an `assess` step, citing it | `400 invalid_command`; in a thread, the contribution is refused |
| `POST /v1/snapshots` (or an R1 git acquisition) of the same content | `200`, `"replay": false`, and a **new** `snapshot_id` |
| `GET /v1/snapshots/{id}` and its derivation and assessment reads | unchanged: the row, `deleted_at` and `deletion_reason` |

Both refusals name the tombstone and the operator's reason, for example:

```json
{
  "code": "invalid_command",
  "message": "the parent snapshot is tombstoned (the publisher retracted the report) and must not be relied upon; acquire the evidence again for a live snapshot"
}
```

Until this repair all three writers relied on the deleted row: a derivation was
filed against it, an assessment's excerpt was checked against its bytes, and
acquiring the same bytes again answered `"replay": true` with the deleted row's
id.

⚠️ **A tombstone retires one acquisition, not the content.** The retention sweep
writes the same tombstone as the operator, and it is the common case: refusing
to acquire the same bytes again would turn a one-day or thirty-day expiry into a
permanent ban. So the new acquisition is a new row, with its own provenance and
its own retention clock, and it is live until that row is tombstoned too.
Refusing content wherever it is acquired is §12.6's quarantine status, whose
gate does not exist yet (`SIGNOFF-REPAIR.7.4.10`).

`one_tenant_does_not_tombstone_evidence_another_tenant_cites` drives the whole
sequence: two tenants cite one row, A withdraws, B's read stays live and
unreasoned, the row goes absent for A, re-citing restores it, a tenant's
tombstone is refused 403 having written nothing, and the granted site act
tombstones it for both with the operator's own reason on the row.

## Who may run the retention sweep

Retention is enforced by `POST /v1/snapshots/expire-due`, which tombstones every
live snapshot whose class TTL has passed. It is a **site-operator** act, not a
tenant one, and it requires the `evidence_expire` capability on an explicitly
issued site grant — the same machinery the shared adapter and region registries
use. Tenant enrollment, and tenant-administrator authority, convey none of it.

The reason is in the schema rather than in a policy preference: `retention_class`
is a column on the shared snapshot row, not on a citation, so *which rows are
due* is a site-wide fact that no single tenant owns.

The request carries a reason and no time:

```http
POST /v1/snapshots/expire-due
{"reason": "the scheduled retention sweep"}
```

| Caller | Answer |
| --- | --- |
| holds a live `evidence_expire` grant on its actual boundary | 200 `{"tombstoned": n, "swept_at": …}` |
| any other principal, enrolled or not | 403 `site_authority_required`, with the audit id |
| supplies an `at` field, or no reason | 400 |

The cutoff is the database's own clock, read inside the transaction that writes
the tombstones and the audit record together. It is not a caller input, and that
is the repair: the route previously accepted an unbounded `at`, so one enrolled
principal naming a far-future instant tombstoned every tenant's live `standard`
and `temporary` evidence — stamping each row `"the retention expired"` when it
had not, with nothing in the product able to clear `deleted_at` again.

Allowed and refused sweeps both leave a `public.site_audit` row naming the actor,
the action, the grant and boundary, the outcome and the time. A sweep that finds
nothing due records `noop` rather than nothing, so an operator can show the sweep
ran.

The temporary class expires strictly after one day from creation, and the
standard class strictly after 30 days. At the exact cutoff the snapshot is
still live. An identical re-acquisition does not reset its retention age.
The audit class has no automatic cutoff. A sweep records the shared database
clock on its tombstones at microsecond precision.

Issue the capability through the deployment-controlled operator tool, exactly as
any other site action — `--action evidence_expire` on the boundary and on the
grant bound to it. The full invocation, its environment and its prerequisites
are in [Site authority](site-authority.md).

## How a deliberation registers the evidence it cites

ROADMAP §13.2 step 2 is *"register context and resource references"*. A
contribution's `evidence_refs` is where that happens: each citation registers the
§12.1 resource reference it names, **in the contribution's own transaction**, and
the committed event carries the `resource_id` it resolved to.

```json
{
  "tenant_id": "...",
  "content": "the position this citation supports",
  "kind": "evidence_reference",
  "evidence_refs": [
    {
      "uri": "https://example.org/cited-report",
      "digest": "sha256:<64 hex>",
      "note": "the acquired report"
    }
  ]
}
```

The timeline then shows the citation *resolved*:

```json
"evidence_refs": [
  {
    "uri": "https://example.org/cited-report",
    "digest": "sha256:<64 hex>",
    "note": "the acquired report",
    "resource_id": "res_…"
  }
]
```

`resource_id` is the server's — it is not accepted on the wire, and the same row
is what `POST /v1/resources` returns for that locator and digest. Citing is not
acquiring: §13.2 registers at step 2 and acquires at step 6, so a citation of
something the network has not yet fetched is the flow working, not an error.

### What an acquisition costs the caller

`POST /v1/resources/{id}/resolve` is bounded by two §16.11 quotas, both per
tenant: one on the **ranked resolver** and one on the locator's **host**.

| The answer | Means |
| --- | --- |
| `200` | the attempt was within both bounds; one `use` is recorded against each |
| `429 quota_exceeded` | a ceiling is exhausted for this window; the **denial is recorded**, never silent |
| `503 quota_unconfigured` | the tenant has neither a specific bound nor a default one for that scope — the surface fails closed |

⛔ Until `SIGNOFF-REPAIR.11.14.3.14` this path carried **no quota, no storm
control and no breaker** while performing a real network acquisition per call —
which is exactly what §16.11 names as "resolver abuse" and "scraping". The two
scope kinds it needed had shipped in the vocabulary and in the schema with
nothing writing them.

**A tenant is seeded with a DEFAULT bound per scope, and a specific bound
overrides it.** Declaring `(destination, "cdn.example.net")` narrows one noisy
host without touching the rest; declaring `(resolver, "r1-git-fetcher")` narrows
one pack.

⚠️ **Why a default row rather than one per member**, since it is the part that
looks like a shortcut and is not. The two quota scopes already bound — tenant and
principal — can be seeded per member because the server creates their members. It
does not create these: the resolver space grows through `POST /v1/resolvers`, and
the destination space is the open internet. A fail-closed bound over a space you
cannot enumerate in advance is not a bound, it is an outage. So the default is a
**row** rather than an **absence**, and the fail-closed contract is unchanged —
with neither row, you still get the typed refusal.

⚠️ **The bound counts attempts, not successes.** An attempt is what a caller can
repeat and what reaches the network, so a resolution the destination policy then
refuses has still consumed its bound. A locator with no host takes the resolver
bound only.

⚠️ **A specific bound starts its own count.** Usage is recorded against the bound
that applied, so narrowing a scope begins a fresh window rather than inheriting
the default's spend.

⛔ **The ceilings are dev-profile defaults and are not production figures.** No
acquisition volume has ever been measured here; what is decided is the shape of
the bound, not its number.

### What a citation list costs

Each citation in a contribution registers its §12.1 reference **inside the
thread's own transaction**, which holds the thread's row for writing. So the work
is proportional to the number of **distinct** `(uri, digest)` pairs cited: 64
distinct citations register 64 references, and every other command on that thread
waits.

**Citing the same pair repeatedly costs one registration.** A reference's
identity is the pair, so a repeat can only fetch back the row the first citation
wrote. ⛔ The de-duplication is of the **work**, never the record: a contribution
citing one pair 48 times still shows 48 citations in its event, in order, each
with its own note and all resolving to the same `resource_id`.

⚠️ **This is not a bound**, and the distinction matters if you are sizing a
client. The cost of N *distinct* citations is unchanged. What limits a single
request today is its **body size** — 2 MiB, the default the HTTP framework
applies, which this product has not yet declared for itself.

⛔ **A per-hour quota would not help here**, which is why there is not one. The
cost is inside one request: a call ceiling bounds how many requests arrive and
says nothing about how long any one of them holds the thread.
`SIGNOFF-REPAIR.11.14.3.14` owns which verbs should carry a quota, for the
separate reasons §16.11 gives.

### The key is the pair, not the locator

A reference's identity is `(original_locator, expected_digest)` — the key
`resource_references` has declared since it was created. Two consequences a
client can rely on:

| The request | The result |
| --- | --- |
| the same locator **and** the same digest, again | the **same** `resource_id`; `POST /v1/resources` reports `"replayed": true` when **this tenant** had already registered it (a first registration by another tenant reports `false`, `SIGNOFF-REPAIR.7.1.4.1`) |
| the same locator at a **different** digest | a **second** reference. §12.6's live page changed, and §12.1 forbids erasing that distinction |
| the same locator with **no** digest, twice | one unpinned reference, replayed the second time |

⛔ `locator_digest_conflict` **no longer exists.** Until
`SIGNOFF-REPAIR.11.14.3.2` the store refused a second digest for a locator, and
that refusal was wrong twice over: §9.8 requires that cross-tenant existence is
not leaked, and a 409 told the caller that somebody else had pinned that locator
to a digest they were never shown; and it meant the first principal to pin a
locator made that locator **uncitable by every other tenant**, in any form,
including without a digest. A client that branched on the code should treat the
citation as accepted.

### What `scheme` is, and what it is not

`scheme` on a §12.1 reference is the **resolver-selection key** §12.2 ranks on —
not the locator's URI scheme. Two shipped packs make the difference concrete:

| Pack | advertises `schemes` | for locators matching |
| --- | --- | --- |
| `r1-git-fetcher` | `git` | `https://*` |
| the R3 browser pack | `web+render` | `https://*` |

A Git repository and a rendered page are both reached over HTTPS. The field is
how you ask for a **capability**, so `{"original_locator":
"https://…/repo.git", "scheme": "git"}` is correct, not a contradiction.

⚠️ **It is validated against nothing, deliberately.** §3.7: accepting a reference
is not a promise the core can resolve it, and unsupported references stay durable
for later. So a scheme no installed pack advertises registers fine and answers
`resource_unresolvable_now` at resolution — an explicit failure at the point where
resolution is actually attempted.

⛔ `SIGNOFF-REPAIR.11.14.3.5` tried to validate this field against its locator and
was **refused by the two packs' own controls**. The attempt is recorded because
the wrong reading is a natural one: a caller-supplied routing field that nothing
checks describes a defect and this design equally well, and only the consumer —
one `WHERE schemes @> …` lookup — tells them apart.

### Omitted fields take the schema's declared defaults

`visibility_scope` defaults to `network` and `risk_class` to `low` — the values
`migrations/0023` declares.

⛔ They used to default to the **empty string**, because the typed field's
`#[serde(default)]` is `String::default()` and the store binds it explicitly, so
the column default never applied. A contribution's citation had always written
the declared values, so the two writers produced different rows for the same
omission. They now agree.

⚠️ `low` is the permissive direction, and it is adopted rather than chosen — it is
what the schema already declared. Nothing in the product reads either column to
make a decision yet; §12.2's risk filter, when it is built, owns whether `low` may
be a default at all.

### A fragment stays in the locator

`…/page`, `…/page#a` and `…/page#b` are **three** references. §12.1 lists
`fragment_or_selector` beside `original_locator`, which invites the opposite
reading — but splitting the fragment out *is* canonicalization, and §12.1 says
canonicalization is scheme-specific and must not erase security-relevant
distinctions. Merging three locators onto one row is exactly such an erasure, so
the distinction is kept.

### What a citation is refused for

| The citation | Refused because |
| --- | --- |
| `{"uri": "see the internal wiki"}` | a §12.1 reference names a URI **scheme**; the citation's scheme is parsed from its own locator (RFC 3986 §3.1), never claimed beside it |
| `{"uri": "https://…", "digest": "md5:…"}` | the digest is the ADR-011 `sha256:<64 hex>` scheme — the same rule `POST /v1/resources` applies |

Both are new: before this change a citation's `uri` and `digest` were free text
that nothing read. A contribution whose citation is refused commits nothing —
the event and every reference it registers share one transaction.

### What a pin does

`expected_digest` is not a note. A reference that declares one **accepts only the
bytes it names**, and a snapshot of anything else is refused before it is written:

```text
400 the bytes do not match the digest this reference is pinned to — a page that
    changed is a SECOND reference (§12.6), so register the locator at the new
    digest and acquire against that
```

⛔ Until `SIGNOFF-REPAIR.11.14.3.6` the pin was recorded and read by **nothing**.
The snapshot store asked its reference table one question — does this
`resource_id` exist? — so a reference pinned to one digest accepted a snapshot of
entirely different bytes, and the field a caller supplied to say *"these are the
bytes I expect"* constrained nothing.

⚠️ **An unpinned reference is unchanged, and that is the shape of the rule rather
than an exemption.** A snapshot replays on `(reference_id, raw_digest)`, so one
reference holds many versions — which is what a living page needs. A pin says the
opposite about its own reference: these bytes, this row. The two compose because
the same locator at a different digest is a **second reference**, which is where
the changed page's snapshot belongs:

| The reference | What it holds |
| --- | --- |
| no `expected_digest` | every version acquired against it, over time |
| pinned to `sha256:…` | that one version; anything else is refused |
| the same locator at a different digest | a separate reference, holding the changed page |

⛔ **The refusal quotes neither digest.** You already have the one you sent, and
the pinned one belongs to a reference this route does not check you may read.

### A resolution that could not store its evidence says so

`POST /v1/resources/{id}/resolve` returns a receipt once the evidence it describes
has been stored. If the parent snapshot or a required chunk derivation cannot
be stored, the resolution carries `acquisition_error` with kind
`evidence_unstored`. A failed chunk write identifies its one-based position.
For example, the response can report the second chunk's storage failure.

```json
{"resolvers":["r2-extract-worker"],"unresolvable_now":false,
 "acquisition_error":{"kind":"evidence_unstored","message":"could not store chunk 2: the evidence store is unavailable"}}
```

The R2 extraction and R3 render paths stop at the failed chunk. The parent
snapshot and earlier saved edges remain readable. Resolve the same reference
again to retry. When the source bytes and chunks match, the retry reuses the
stored parent and matching edges and files any missing edges before returning
the acquisition receipt.

### How the eligible resolvers are ranked

A resolution first filters the registry (the scheme, the media-type hint, the
credential binding, the required sandbox floor and egress ceiling), then ranks
what is left by the **midpoint of each resolver's advertised latency range**,
fastest first. A resolver that advertises no range counts as 1000–60000 ms.
**A tie is broken by `resolver_id`**, so the ranking is the same for the same
registry whatever order the rows are stored in (`SIGNOFF-REPAIR.7.1.5`). Until
that repair a tie kept whatever order the database returned, and because every
resolver without a range shares one midpoint, ties were common; since the first
executable ranked resolver is the one that fetches, two identical requests could
acquire through different packs.

### The resolver that acts is the first one this server can execute

The ranked resolver that acts is the first one this server can execute
(`SIGNOFF-REPAIR.7.1.3`). The built-in packs always can, and the gated packs
(R3, R5, RX) can while their gate is open. Any other row cannot, including one a
site operator registered through `POST /v1/resolvers`. Such a row may
still rank; it is skipped, named in `unexecutable`, and the next executable
resolver acquires. Before this, one foreign row advertised as fast ranked first
and made every tenant's resolution an empty success, with neither an
acquisition nor an error, because the registry is site-global. When nothing
ranked can act, the answer is the named
`acquisition_error.kind: no_executable_resolver`. Adding a row at all takes the
`resolver_register` site capability (`SIGNOFF-REPAIR.7.1.3.1`); a tenant
administrator can no longer add one.

### Every refused resolution is recorded, and an operator can list them

A resolve request can be refused in three ways. The first executable ranked pack
can refuse by name (`acquisition_error.kind`). No pack may be eligible at all
(`unresolvable_now`). Or a quota can refuse the attempt (`429 quota_exceeded`,
`503 quota_unconfigured`). Until `SIGNOFF-REPAIR.4.6.1.2` each of these reached
only the caller: the quota denial was counted in `quota_events`, which names
neither the resource nor who asked, and the others were not stored at all.

Each refusal now leaves one row (migration `0088`), holding the words the
caller was given. A quota refusal commits in the same transaction as its
`quota_events` denial. The two rows are different facts: one is the counting
ledger, the other says which request was refused.

```text
GET /v1/admin/resolution-refusals?tenant_id=ten_…
```

```json
{
  "tenant_id": "ten_…",
  "refusals": [
    { "refusal_id": "rrf_…", "kind": "quota_exceeded", "resolver_id": "r0-https-fetcher",
      "resource_id": "res_…", "requested_by": "hpr_…", "message": "…",
      "refused_at": "2026-09-22T10:38:14.123456+00:00" },
    { "refusal_id": "rrf_…", "kind": "unresolvable_now", "resolver_id": null,
      "resource_id": "res_…", "requested_by": "hpr_…",
      "message": "no registered resolver serves scheme `https` within required_sandbox `vm_container` and required_egress `none`",
      "refused_at": "2026-09-22T10:37:40.234567+00:00" },
    { "refusal_id": "rrf_…", "kind": "destination_refused", "resolver_id": "r0-https-fetcher",
      "resource_id": "res_…", "requested_by": "hpr_…", "message": "…loopback…",
      "refused_at": "2026-09-22T10:36:57.345678+00:00" }
  ],
  "limit": 500
}
```

The list holds at most `limit` rows, newest first. Each `refused_at` date is
the stored UTC time with its microseconds and explicit `+00:00` offset.
Another tenant's administrator gets `403`. The admitted read and the denial
both carry `x-reasonbraid-authorization`.
From the CLI: `rb inspect refusals --as alice`.

⚠️ **Two answers are deliberately not recorded.** A resource the caller may not
read answers `404`, and recording it would put a row in a tenant that never
asked. A requirement outside the ADR-018 vocabulary answers `400`: that is an
error in the caller's input, not a resolver refusing.
`SIGNOFF-REPAIR.11.14.3.12` put all three on the same contract — the same `kind`,
so a client already handling it from R2 handles it from R0 and R5 unchanged.

⚠️ The acquisition itself still happened, and the server logs it
(`acquisition_evidence_unstored`, with the resource id and the reason). What the
caller no longer receives is a receipt implying evidence that is not there.

### A snapshot names its reference's locator

A snapshot is an acquisition **of** the reference it is filed against, so its
`original_locator` must be the one the reference carries — byte for byte. A
submission that names a different document is refused:

```text
400 this snapshot names `https://example.org/other` and its reference names
    `https://example.org/report` — a snapshot is an acquisition OF its
    reference, so the two cannot disagree (`final_locator` is where a redirect
    ended and is free)
```

⛔ Until `SIGNOFF-REPAIR.11.14.3.13` the two were never compared: the field went
straight into the row, so a snapshot could say it was an acquisition of one
document while its reference named another, and §12.6's *"original reference and
resolved final locator"* were two facts that need not agree.

⚠️ **`final_locator` is deliberately free.** It is where the acquisition *ended*,
and a redirect legitimately moves it — that is why the snapshot records both.

⚠️ **The comparison is strict, not normalising.** §12.1 keeps the original
locator immutable and canonicalization separate and scheme-specific, so deciding
that two spellings mean the same document is a decision this product has not
taken. Refusing a disagreement takes none of it.

### Who may file a derivation

`POST /v1/derivations` names a `parent_snapshot_id`, and the parent must be a
snapshot **this tenant cited**. One it did not cite answers exactly what an
absent one answers:

```json
{"code":"invalid_command",
 "message":"the parent snapshot does not exist, or this tenant did not cite it"}
```

⛔ Until `SIGNOFF-REPAIR.11.14.3.15` this route admitted any enrolled principal
and its store asked only whether the parent existed. Measured with a second
tenant against a snapshot it had never cited, the submission **succeeded** — a
derivation was attached to another tenant's evidence graph, and the tenant that
wrote it could not even read it back, because `GET /v1/snapshots/{id}/derivations`
is citation-bound.

⚠️ **The derivation graph itself stays shared.** Once a tenant cites the parent,
it reads **every** child of that snapshot, including ones another tenant derived.
That is deliberate — a derivation is content-addressed the way a snapshot is — and
this binding governs the write, not the read.

### Who may file a snapshot against a reference

`POST /v1/snapshots` names a `reference_id`, and the reference must be one **this
tenant registered**. A reference it did not register answers exactly what an
absent one answers:

```json
{"code":"invalid_command",
 "message":"the reference does not exist, or this tenant did not register it"}
```

One sentence for two cases, deliberately — separating them would confirm that a
`res_…` id exists.

⛔ **Until `SIGNOFF-REPAIR.11.14.3.11` this route admitted any enrolled
principal, and the consequence was a write rather than a read.** Measured with a
second tenant against a reference it had never registered, the submission
**succeeded**: a snapshot was attached to another tenant's reference. Nothing
could list it — no route returns a reference's snapshots — so the attachment was
invisible to the reference's own registrants.

⚠️ **The supported path is the one the submission already carries.** A snapshot
submission names its `original_locator`, so a caller that can make one can
register that locator, receive the **same** reference id back, and file. The
registration is recorded on the replay, exactly as a snapshot re-acquisition
records the second citation.

### Who may read a reference

The reference ROW is shared, exactly as a snapshot's is:
`UNIQUE (original_locator, expected_digest)` means two tenants citing one URL at
one digest hold the same row. What names the tenant is the decision to disclose
it — `reference_registrations` records which tenants registered which reference,
written on the replay as well as on the first registration.

| Surface | A tenant that registered the reference | Any other enrolled tenant |
| --- | --- | --- |
| `GET /v1/resources/{resource_id}` | 200 with **this tenant's own** statement of the §12.1 reference | **404**, the same answer an absent id gets |
| `POST /v1/resources/{resource_id}/resolve` | resolves and acquires | **404** |
| `POST /v1/resources` with the same locator and digest | `replayed: true`, the same `resource_id` | the same `resource_id`, **`replayed: false`** on its first registration — and it records the second registration |

⛔ **Until `SIGNOFF-REPAIR.11.14.3.4` the first two admitted any enrolled
principal.** Measured with a second tenant holding a `res_…` id it had never
registered, the read returned the whole row — `original_locator`,
`expected_digest`, `credential_binding_ref`, the free-text `purpose` one tenant
wrote about its own research, `risk_class`, `submitted_by`. ⭐ Including
`visibility_scope`, which that row declared as `"tenant"` while the read ignored
it.

✅ **The last row of that table used to be a limit, and it is closed**
(`SIGNOFF-REPAIR.7.1.4.1`). `replayed: true` answered a tenant's FIRST
registration of a pair another tenant had cited, which confirmed that citation,
the cross-tenant existence §9.8 forbids. It was recorded here, and in
`migrations/0067`, as a limit that *cannot be closed*, because §12.6 requires a
changed page to be a second reference and §12.1 forbids erasing that
distinction, so the same pair must return the same id. The pair key requires the
shared **id**, never the flag: `replayed` now reports whether **this tenant** had
already registered the pair, and the id is unchanged. It became closable when
`SIGNOFF-REPAIR.7.1.4` stopped the read showing the first citer's handle and
time, the other signals that gave the citation away. `migrations/0067`'s comment
still says otherwise, because an applied migration is never edited.

What the binding buys: **the read discloses nothing the caller did not already
hold.** A bare opaque handle used to be the whole predicate; the locator is now
required, and the locator is the thing the row would have disclosed.

⚠️ **A reference registered before this binding has no recorded registrant, so
no tenant reads it** — and registering the same pair again restores the read,
exactly as re-acquiring a snapshot restores its. The attribution cannot be
recovered: `submitted_by` is a one-way hash that joins to no identity table and
the pair replay leaves it naming the first registrant regardless. Since
`SIGNOFF-REPAIR.7.1.4` the read no longer shows that value: its `submitted_by`
and `created_at` are the reading tenant's own registrant and registration time.
The date is read as checked UTC with PostgreSQL's microsecond precision and
an explicit `+00:00` offset, for example `2026-09-22T10:38:14.123456+00:00`.

## A credential binding belongs to a tenant, not to a locator

✅ **`credential_binding_ref` no longer lives on the shared reference row**
(`SIGNOFF-REPAIR.11.14.3.10`). It is still a §12.1 request field and the wire
contract is unchanged, but it is stored on the *registration* — the tenant's own
row — and read back only from there.

⛔ **What that closed.** `resource_references` is keyed
`UNIQUE (original_locator, expected_digest)`: its identity is the CONTENT. A
credential binding is not content, it is the caller's means of ACCESS, and the
R5 arm feeds it straight to the broker. While the two shared a row, a second
tenant registering the same pair replayed the first tenant's row, inherited a
binding it never named, and `POST /v1/resources/{resource_id}/resolve` attached
the **first tenant's credential** to the second tenant's acquisition — the
confused deputy ROADMAP §16.3 invariant 5 forbids: *target credentials are
selected only after authorization for the concrete target and action.*

⭐ **And it closed a limit nobody had stated, in the other direction.** The pair
key meant two tenants citing one URL could not hold two *different* bindings —
the second tenant's own value was discarded by the replay. Both tenants may now
hold their own, because the binding is on the registration the pair key does not
govern.

⚠️ **The binding is a ranking input, so the effect is wider than a denial.** A
reference that names a binding ranks only the `credential`-class packs; one that
names none ranks only the `none`-class packs. A tenant that never named a
binding is therefore not routed to the credential broker **at all** — it is not
merely refused the credential.

⚠️ **Re-submitting a reference re-states its binding, including to nothing.** A
submission is the complete statement of a reference, so omitting the field on a
later submission clears that tenant's binding. `registered_at` and
`registered_by` are unaffected — they record when this tenant first registered,
and a re-registration must not rewrite that.

⚠️ **A binding recorded before this change survives only for the tenant that
submitted the reference.** `migrations/0069` backfills it by joining
`reference_registrations.registered_by` to `resource_references.submitted_by` —
the same value, written from one binding — and every other tenant's registration
gets nothing. That is the fail-closed direction §16.4 requires for secret access.
The old column is then dropped, so the read that caused the defect can no longer
be written.

⛔ **What this still does not close: the broker's namespace is global.** Nothing
stops a tenant naming a binding an operator created for someone else — it now
has to name it in its own registration rather than inherit it, but naming it is
still enough. Authorizing the selection needs an operator-issued, tenant-scoped
grant, and the authority engine's action vocabulary is thread-scoped today
(`GrantAction` names no resource or credential action), so it is a new
authorization surface rather than a wiring change. ⚠️ Its reach today is measured
rather than assumed: the R5 pack is off by default and no production code path
registers a broker binding, so every shipped deployment runs an empty broker
store. `SIGNOFF-REPAIR.11.14.3.10.1` owns it.

## Everything a tenant declares about a reference is its own

✅ **Since `SIGNOFF-REPAIR.7.1.4` the eight attributes a caller declares about a
reference are stored on that tenant's registration**, beside its credential
binding: `scheme`, `media_type_hint`, `fragment_or_selector`,
`owning_node_or_capability`, `visibility_scope`, `purpose`, `retention_class` and
`risk_class`. The shared row keeps only the content (`original_locator`,
`expected_digest`) and its provenance. The wire contract is unchanged.

⛔ **What that closed.** The shared row used to hold the declared attributes too,
written once by the first tenant to cite the URL, and every later tenant's replay
discarded its own. Resolution ranks on `scheme`, so the first citer chose how every
tenant's citation of the URL resolved. Measured before the change: tenant A cites a
loopback URL as `ftp`, tenant B cites the same URL as `https`, and B's read
answered `ftp`, with A's purpose, A's media hint, A's risk class and A's actor
handle, and B's resolution found nothing to serve it. Now each reads and resolves
by its own statement: B ranks `r0-https-fetcher`, A stays explicitly
unresolvable, and both still share one `resource_id`.

| Surface | Reads from the shared row | Reads from the tenant's registration |
| --- | --- | --- |
| `GET /v1/resources/{resource_id}` | `original_locator`, `expected_digest` | the eight declared attributes, `credential_binding_ref`, and `submitted_by`/`created_at` (this tenant's registrant and time) |
| `POST /v1/resources/{resource_id}/resolve` | the locator and digest | the `scheme` it ranks on, the media hint the acquisition admits, the credential binding |

⚠️ **Re-submitting states the whole reference again, for this tenant only.** A
field omitted on a later submission is cleared on this tenant's registration, as
the binding already was; no other tenant's statement changes.

⚠️ **Registrations recorded before `migrations/0111` hold the shared row's
values**, which is what every registered tenant had been reading. A later
citer's own values were discarded when it replayed and were never stored, so
they cannot be recovered; its next submission replaces them. The old columns are
then dropped from the shared row, so a read that inherits another tenant's
statement can no longer be written.

✅ **And `replayed` no longer reports another tenant's citation**
(`SIGNOFF-REPAIR.7.1.4.1`): it is this tenant's own history with the pair. See
*Who may read a reference* above.

## How a deliberation records an assessment

ROADMAP §13.2's deliberation flow registers resource references (step 2) and
acquires or assesses evidence (step 6). The `assess` workflow step is where that
happens, and two shipped built-in profiles declare it — `evidence_review`
(`solicit`, `evidence_request`, **`assess`**, `decide`) and `policy_proposal`
(`solicit`, `revise`, **`assess`**, `vote`, `approve`).

A contribution of kind `assessment`, on the `assess` step, records one §12.7
assessment:

```json
{
  "tenant_id": "...",
  "content": "the evidence supports the claim",
  "kind": "assessment",
  "assessment": {
    "claim_digest": "<a claim digest of this thread>",
    "snapshot_id": "<a snapshot this tenant cited>",
    "assessment": "supports",
    "excerpt": "preserved every row",
    "rationale": "the report states it in the acquired bytes"
  }
}
```

The claim is named by the digest **the server computed** when the claim was
contributed — the client never supplies it — so the identifier cannot be
invented. Six refusals, each naming the gate that produced it:

| The request | Refused because |
| --- | --- |
| the step is not `assess` | the contribution names the step it requires and the step it found |
| the claim digest is not a claim of this thread | the membership check an evidence request already applies |
| the snapshot is not one this tenant cited | assess evidence this deliberation acquired |
| the excerpt is not in the snapshot's bytes | citation existence alone never satisfies an evidence gate (§12.7) |
| the assessment payload rides another kind | it rides an `assessment`-kind contribution only |
| the assessment word is outside the five | `supports`, `contradicts`, `contextualizes`, `source_only`, `unverifiable` |

The contribution event and the assessment row commit in **one transaction**, so
a deliberation never records an assessment the evidence store did not accept,
and never accepts one the timeline does not show. The resulting row is readable
through `GET /v1/claims/{claim_digest}/assessments` by the tenant that authored
it — ⚠️ alongside any assessment the same tenant asserted on that claim through
the non-deliberation route, which the next section describes. That read is not a
list of what the deliberation recorded; each row says which it is.

## The two assessment namespaces

`POST /v1/assessments` still exists and still takes a free-text `claim_id`. It is
the **non-deliberation path**: an assessment asserted outside any thread, whose
identifier is a caller's label rather than a digest the server minted and
membership-checked. Both writers reach one table, so every row records **which
namespace its identifier belongs to**:

| `claim_namespace` | Written by | What `claim_id` is |
| --- | --- | --- |
| `thread` | a contribution of kind `assessment`, on the `assess` step | a claim digest the server computed and checked against that thread |
| `external` | `POST /v1/assessments` | a caller label, bound only by the authoring tenant |

The server records the namespace and authoring tenant. An older row with a known
authoring tenant can appear with `claim_namespace: null`. A row without an
authoring tenant is absent from both listing routes. The spelling of an older
`claim_id` cannot establish its namespace because a caller can type a digest.

The namespace is **part of the row's identity**, not a label beside it: it joins
the replay key, so the same claim, snapshot, kind and author in two namespaces
are two assertions and two rows.

It is one of **two** server-set columns in that key, and the rule behind both is
worth stating once:

> Every column of a replay key must be a value the submitter is entitled to
> assert. A caller-set column is safe only where the key space is already
> partitioned by something the server sets.

`author` on the standalone route was a caller-supplied string until
`SIGNOFF-REPAIR.7.4.7` — the authorization never read it — so before those two
columns it could be aimed, twice over:

| What a caller supplied | What it was handed back | Closed by |
| --- | --- | --- |
| a real thread's claim digest, its snapshot, its kind and its author | **the deliberation's own `assessment_id`**, for an assessment it never contributed | `claim_namespace` |
| another tenant's claim, snapshot, kind and `author` label | **that tenant's `assessment_id`** | `authored_by_tenant` |

Both now write their own row and read their own id back.

The last case, **two principals inside one tenant aliasing each other**, closed
with `SIGNOFF-REPAIR.7.4.7`: `author` is now the submitting principal, so two
principals never share a replay key.

Both namespaces ride `GET /v1/claims/{claim_id}/assessments`, labelled. Nothing
is filtered out: a read that returned only `thread` rows would make the
standalone route write-only, which is a worse outcome than removing it. What a
reader gets instead is the ability to tell an assessment a deliberation's gates
admitted from one asserted beside it.

## Both writers assess evidence their tenant acquired

⛔ **`POST /v1/assessments` used to apply no citation gate**, while the `assess`
step refused a snapshot the tenant did not cite. Both writers call the same
store function, and that function selected the snapshot's bytes on
`snapshot_id` alone. Measured against the unrepaired route, a second tenant
holding an `snp_` id it had never cited received three distinguishable answers:

| The request | The answer, before `SIGNOFF-REPAIR.11.14.3.8` |
| --- | --- |
| an identifier that names nothing | `400` `the cited snapshot does not exist` |
| a real snapshot, excerpt NOT in its bytes | `400` `the excerpt does not appear in the snapshot's bytes` |
| a real snapshot, excerpt IS in its bytes | **`200`**, and the row was stored |

The first two separate *exists* from *does not exist*. ⭐ The third is stronger:
a `200` says a **chosen substring appears in bytes the caller was never allowed
to read**.

⚠️ **The census behind that repair was WRONG, and the correction ships here**
(`SIGNOFF-REPAIR.11.14.3.15`). It said *seven surfaces name a `snapshot_id`, six
bound and one not*. Counted on the **identifier** instead of on the route table,
it is **eight**, and **two** were unbound — `POST /v1/derivations` names its
parent in the request **body**, so a route-shaped census could not see it. Both
are bound now; see [who may file a derivation](#who-may-file-a-derivation).

Both writers now ask the same question, in the store rather than at each route,
so no future writer can be built around it:

| Caller | Answer |
| --- | --- |
| a tenant that cited the snapshot | the §12.7 checks as before — the five kinds, the excerpt against the acquired bytes, the replay |
| a tenant that did not | `400`, **one message**, naming neither the snapshot nor any fact about it: `the snapshot is not cited by this tenant — assess evidence this tenant acquired` |

⚠️ **This is a change to a shipped route** — a caller that assessed evidence its
tenant never cited used to receive `200`. The objection that it breaks a team
legitimately assessing another team's evidence was *measured* rather than
accepted: every read of that snapshot — [the five surfaces
above](#who-may-read-an-evidence-snapshot) — already answers a non-citing tenant
`404`, so that workflow could not function. The excerpt check was running over
bytes the caller could not see, list or delete.

The supported cross-team path is the one this chapter already describes:
**re-acquiring the snapshot records the second citation on the replay**, and the
second tenant then assesses the shared row normally, holding its own separate
assessment. The rejected alternatives — a uniform refusal that leaves the
content probe, and leaving the oracle published — are in
`docs/decisions/2026-09-17_the-standalone-assessment-is-citation-bound.md`.

⚠️ Two limits stay open and are stated rather than implied. A caller that HAS
cited the snapshot still gets `the cited snapshot does not exist` and `the
excerpt does not appear …` as separate answers, which is deliberate: the
diagnosis is owed to a caller entitled to the bytes. Two principals inside one
tenant aliasing each other on this route, which the citation gate does not
touch, closed with `SIGNOFF-REPAIR.7.4.7` (the author is the submitter).

Run the control in the owned disposable PostgreSQL environment:

```bash
RB_DEMO=0 bash scripts/run_pg_tests.sh profiles
```

`the_two_assessment_writers_are_two_namespaces` drives both writers onto one
claim digest, then drives a **second tenant** at the first tenant's row: naming
the first tenant's principal as `author` is refused, and copying every field the
body still takes writes the second tenant's own row. Three labelled rows where
two aliased ones used to be.
`an_assessment_is_attributed_to_the_principal_that_submitted_it` is the
attribution control.
