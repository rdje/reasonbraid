# Annex D — The corrective review's records

## In short

The records behind the [current qualification](qualification-review.md): the source
review's findings reconciled clause by clause, the census behind the release-gate
position, and a proposal the review did not assess. They are written for an
auditor; a reader who wants to know what holds today needs only the qualification
page.

## The census records, reconciled clause by clause

The startup source review produced 131 records under
`docs/tasks/artifacts/signoff_review/`. Each names one or more candidate repair
leaves. `SIGNOFF-REPAIR.11.9` measured that **114 of them are cited by none of
those leaves** and rejected a gate over that population — 114 of 131 is a backlog,
not a gate. `SIGNOFF-REPAIR.11.9.1` then censused the backlog: roughly **491
clauses**, drawn from a vocabulary of only **33 distinct candidate leaves**, one of
which (`.11.4`) is named by **99 of the 131 records**.

That last figure changed the plan. `.11.9.1` had been told to work the records
that name a single leaf first, on the reasoning that a narrow routing was a real
assignment. Measured, the opposite holds: every single-candidate record points at
one of those broad containers, and the clearest case — `R-6-27-1` — carries **no
finding at all** and still received one. The backlog is now ordered by each
record's *narrowest* candidate instead, and the classification lives in
`docs/tasks/artifacts/signoff_review/RECONCILIATION.md`, one row per clause, with
a closed vocabulary an instrument re-reads.

Reconciling the first seven records found two limitations that were not otherwise
tracked, both now owned:

| Limitation | Effect | Owner |
| --- | --- | --- |
| ✅ **Repaired** (`.3.5.3`): `GET /v1/nodes/inbox` admitted on the caller's tenant and then selected the inbox by node id alone | **Reproduced and repaired.** A tenant administrator read another tenant's inbox rows — command ids, thread ids, delivery state and payloads — for a node id they could name. The three inbox *mutations* were bound to their tenant under `.3.3.4.10.3`; this read was outside that census's scope. The select now carries the admitted tenant. | `.3.5.3`, closed |
| ✅ **Repaired** (`.11.2.2`): three doctrine enforcers wrote their scratch to an ambient temporary directory | Project-owned temporary data landed off the repository volume, against §13, and the storage-locality gate enumerated Rust sources only, so it could not see them. The scripts now write under the repository's `target/`, and the gate reads shell and Python sources as well as Rust. | `.11.2.2`, closed |

Neither changes a documented product behaviour today; both are recorded here
because this chapter is where the manual states what is *not* yet qualified.

Tranche 2 was **2.8 times** tranche 1 by record text, so `SIGNOFF-REPAIR.11.9.1.1`
split it into three before classifying anything — on the same narrowest-candidate
measurement that formed the tranche, so each part covers one surface. Its first
part reconciled six records (27 clauses) whose narrowest candidate is the
site-registry authority leaf, and it found four further limitations plus one
correction to the backlog's own headline number:

| Limitation | Effect | Owner |
| --- | --- | --- |
| ✅ **Repaired** (`.7.1.3.1`): `POST /v1/resolvers` admitted on tenant administration and wrote a site-global registry | **Reproduced and repaired** (`.7.1.3.1`): a tenant administrator registered a row, answered `200`, before the change; registering is now the `resolver_register` site act, and the same caller receives `403`. What was found: any tenant's administrator could register a resolver row on a site-global table that has no tenant column. The site-operator repair pinned a closed set of six actions that does not include it. **Narrowed by `.7.3.6.2`:** the verb no longer REPLACES — it refuses an already-registered id by name, so a built-in pack's declared schemes, egress class, sandbox level and security evidence can no longer be rewritten through it. Creating a new site-global resolver on a tenant-admin grant was untouched by that narrowing, and `.7.1.3.1` closed it. | `.7.1.3.1`, closed |
| ✅ **Repaired** (`.7.1.2.1`): `POST /v1/workflow-profiles` admitted on enrollment alone | Registering a workflow profile is the `workflow_register` site act. What was found: any enrolled principal could register a new version of any profile id, and resolution takes the highest version, so a built-in deliberation profile could be shadowed for the whole site. | `.7.1.2.1`, closed |
| ✅ **Repaired** (`.11.56`): the publication reconciler never judged the effective channel ref | Its `effective` case compared only the immutable publication ref, so the §15.8 row "effective / ref missing or moved → freeze deployment" could not fire for a moved or deleted channel; measured, the newest publication read as consistent with its channel moved. It now freezes when the channel of the newest publication in a repository is missing or moved. An older publication, which a later one has superseded, sees the channel hold the later commit, and that is correct. | `.11.56`, closed |
| A decision-family close consults only the caller's own unresolved list | The durable open-challenge count the engine maintains is never read at close, so omitting a challenge closes the thread with a decision outcome. | `.8.1` |
| ✅ **Repaired** (`.11.10`): `regions::route` reported any database error as an undeclared region | **Reproduced and repaired.** With its reads failing, the routing answered ``the region `dev-local` is undeclared`` for a region the same run proved declared. The decision now returns a typed storage failure that names neither the region nor the word "undeclared", while every existing refusal keeps its exact wording. | `.11.10`, closed |

The correction concerns the backlog's headline: **eight** of the uncited records
*are* named in the task tree, in text that belongs to no leaf — six of them in one
historical dispositions table written by the leaf that did the work. "114 uncited"
therefore means "cited by none of their candidate leaves' own sections", not "114
that nobody re-read". No published figure changes; what changes is what may be
concluded from it.

The same reconciliation found a defect in its own instrument. Three clauses
classified as `attach` — the state meaning *a leaf owns this surface but its text
does not mention the clause, so its next census will drop it* — had been recorded
and never attached. All are now written into the leaves that own them, and the
ledger requires the attachment in the commit that classifies it.

The tranche's second part read four more records and added another five
limitations, plus the first clause the ledger has *declined*:

| Limitation | Effect | Owner |
| --- | --- | --- |
| ✅ **Repaired** (`.4.1.6`): an unvalidated host claim reached the certificate library's `expect` | **Reproduced and repaired.** Driven through the supported routes, a non-ASCII host claim was accepted at issuance and panicked at redemption: the node received a dropped connection rather than an answer, no node row was written, and the token was left unconsumed — so that node id could not be enrolled until the token lapsed. The claim is now checked at issuance, where an operator typed it, and both later paths answer with a typed refusal. ⚠️ The accepted set is deliberately unchanged: the check asks the certificate library, and whether a stricter grammar should bind was decided rather than left open (`docs/decisions/2026-09-14_host-claim-checked-at-issuance.md`), because it has a compatibility cost. | `.4.1.6`, closed |
| ✅ **Repaired** (`PHASE-8.6.7.3`, `PHASE-8.6.7.1`): one certification run asserted three of the six named invariants | The conformance box it wrote read "the six §19.4 invariants passed"; one record now covers an adapter's whole scenario set, names all seven checks, and refuses a set that leaves one unexercised. Its completion invariant also accepted a failed terminal as completion; a failed run is refused. Both moved to the compatibility gate on 2026-10-02, which relies on the verdict | `PHASE-8.6.7.3`, `PHASE-8.6.7.1` |
| ✅ **Repaired** (`.4.1.7`, `.4.1.8.1`, `.4.1.8.2`): the certificate authority was signed for a year, with no renewal and no check at load | A deployment that had run a year would issue leaves from an expired issuer, and a leaf was never compared against its issuer's expiry. A leaf is now capped at its issuer's expiry, an issuer at or near its end issues nothing, and the authority renews itself when a third of its life remains, with the old and new generations trusted together; the server's health prober runs the renewal. The one-year lifetime is kept by design. | `.4.1.7`, `.4.1.8.1`, `.4.1.8.2`, closed |
| ✅ **Repaired** (`.5.1.5`): the visibility policy's documented default and its actual default disagreed | The type's documentation said every profile field defaults to self-only, while the default publishes eleven of fourteen fields to the tenant or the network, and a profile that names no policy takes it. The tiered default was kept by decision; the code's documentation and [Profiles](profiles.md) now state it field by field (four to the network, seven to the tenant, three to the profile's owner). | `.5.1.5`, closed |
| ✅ **Repaired** (`.9.3.5.1.1`): a publication commit embedded the wall clock | Re-publishing byte-identical content a second later wrote a different commit, while the step's own documentation called it an idempotent re-write. The commit's time is now the publication's recorded staging time, so the same publication commits identically (REPAIR-0401). | `.9.3.5.1.1`, closed |

The declined clause is recorded rather than dropped: an unset optional profile
field is serialised as `null` rather than omitted, which is true, but the
documented promise it was said to contradict concerns *hidden* fields and still
holds — hidden means absent, unset means `null`, and a reader can still tell them
apart.

The tranche's third and last part read the remaining four records — the ones
about this project's own scripts and gates — and closed tranche 2 at fourteen
records and eighty-four clauses. It opened no new repair leaf, because every
clause reached a leaf that already owned its surface. It did add nine
limitations, and one of them is about the manual you are reading:

| Limitation | Effect | Owner |
| --- | --- | --- |
| The table-arity gate disagrees with the renderer that publishes this book | A pipe inside an inline code span is treated as part of the cell, and the renderer splits on it and discards whatever will not fit the header. Two tracked table rows lose content today while the gate reports none — including the doctrine registry's own row for the tree-index check, whose published third cell is a bare em dash instead of the script that runs it. The gate's self-test asserts the wrong behaviour, so it cannot catch this. | `.11.2` |
| Doctrine checks that read the staged file list then open the worktree | Staged evidence can be satisfied by text that was never staged. Seven of nine was the count first published, and the ownership check was one of the seven in error: it reads only the names of the staged files, and since `.11.40` the definition of code it shares with the acceptance check is read from what the commit carries too. | `.11.2` |
| The document-path check cannot see this repository's own checkout prefix | It matches `/Users` and `/home` only; this checkout is under `/Volumes`, so the one absolute path this project would leak is the one the gate is blind to. | `.11.2` |
| The handoff background-job census reports success when it fails | Both process censuses discard their errors and the script does not exit on error, so an unavailable census renders as "no job running". Its own `ps` arm also covers every user, where its documentation claims one. | `.11.2` |
| The scaffold updater would overwrite the task-tree index | It lists that file as project-neutral while the file holds this project's index of active trees, and its own header promises the opposite. A local donor path is copied whole, build artifacts and caches included. | `.11.2` |
| The template bootstrap treats the presence of one file as proof of a pristine copy | In a copy that still holds it, a named invocation overwrites the resume pointer, the decision index and the tree index. Its in-place edits are also written in a dialect a stock macOS `sed` rejects — mid-way through the destructive sequence. | `.11.2` |
| ✅ **Repaired** (`.11.3.7`): the demonstration's negative controls passed when the command failed | Each ran a negation over a pipeline, so a failing CLI and a genuine absence were indistinguishable, and its evidence-capturing requests ignored HTTP status. Each negative check now requires its command to succeed with output first, a capture that does not answer `2xx` is a recorded failure, and the authenticated-poll probe requires a `200`. | `.11.3.7`, closed |
| ✅ **Repaired** (`.11.3.4`): the load harness reported success for a run that issued nothing | A zero or negative command count passed both exit gates having sent no requests; a positive count was rounded up per worker, so 10 commands at 8 workers ran 16; and its latency percentiles included the failed requests, so a fast refusal pulled the published figure down. It now runs exactly the requested count or refuses, bounds every request, counts every worker's exit, takes percentiles over the committed requests with the failures beside them, and waits for its own server. The one published run (200 commands at 8 workers, 0 failures, 2026-09-08) is unaffected by either defect. | `.11.3.4`, closed |
| ✅ **Repaired** (`.11.3.3`): the one-command development environment built the caller's repository | It never changed to its own root before building, yet ran its own binary, and outside `make dev` it wrote its build cache off the repository volume. Its teardown removed the cluster whether or not the database stopped, reporting success either way, and its check accepted any server on its port. It now builds its own repository through the project environment, removes the cluster only once no database runs on it, and waits for its own server. | `.11.3.3`, closed |

Eleven of this part's thirty-eight clauses were `attach` — more than the other
three parts together. The cause is measurable and worth stating: these leaves'
goal lines are written as short lists of *named mechanisms*, so a finding inside
the surface but outside the list is invisible to a census driven by the goal
line. The earlier parts' leaves state *properties*, which generalise. All eleven
are now written into the leaves that own them.

The reconciliation's own instrument gained a gate. One of its six clause
states, `attach`, means *a leaf owns this surface but its text does not mention
the clause, so its next census will drop it* — and it is the only state whose
required next action is to write a sentence into a leaf the classifier does not
own. Every other property of a ledger row can be checked from the row. That one
could not, and tranche 1 recorded three such clauses and attached none of them.
A refusal now blocks any commit whose `attach` row is not named by the leaf that
owns it. Before registering it, the rule was run against each tranche's closing
commit: it fires on all three historical instances and on none of the
twenty-six rows standing today.

The next group of records — the first five of tranche 3 — added four
limitations, three of which are one missing predicate seen from three places:

| Limitation | Effect | Owner |
| --- | --- | --- |
| ✅ **Repaired** (`.4.3.1`, `.4.3.3`): a node's work was looked up by operation id alone, with the node it belongs to absent from the query | The reconciliation the handshake performs returns another node's event id for an operation id it names; a receipt written first under a known event id silently swallows the rightful node's own; and an inbox row is marked consumed by a different node's result carrying the same command id. Three places, two source records, one shape. ✅ The reconciliation lookup now takes the node and the receipt key names it (migration `0102`); the `consumed` rung joins this node's own receipt and the result fold's idempotency key names the node (migration `0104`). Each was reproduced first with two nodes. | `.4.3.1`, `.4.3.3`, closed |
| ✅ **Repaired** (`.4.3.2`): the inbox cursor's high-water mark was derived from the rows pruning deletes | Prune everything and the mark returns to zero, so the next item re-uses a cursor the node has already acknowledged and discards as seen. The existing test leaves a partial prefix that keeps the highest cursor, so the case never arises in it. ✅ **Reproduced first, as the clause asked:** a prune-everything-then-reconnect control failed on the old code (the reconnect was refused `cursor_ahead`). The mark is now one durable row per node (migration `0103`) that every writer bumps in the statement that reads it; pruning removes rows, never numbers. | `.4.3.2`, closed |
| ✅ **Repaired** (`.9.3.2`): a review trigger named "repeated waiver" fired on the first waiver, and on waivers that expired long ago | Neither recording a waiver nor scheduling a review consulted its expiry, so one bounded exception scheduled a review for ever, and a test asserted exactly that. It now takes two waivers in force, recorded within 90 days. | `.9.3.2` |
| ✅ **Refuted** (`.4.1`, DOC-0158): a node with no usable certificate did not read as suspended | The presence view reads whether a certificate is revoked, not whether it has expired, and that is correct rather than a defect: revoking a node revokes every certificate it holds, expired ones included, so a revoked node always reads suspended, and a node whose certificates have merely expired reads offline, which is its true state. | `.4.1`, closed |

⚠️ One clause was *declined*: two tests hardcode a correction expiry of
2026-09-15, and the record asked whether that makes them time-brittle already.
Measured on both sides the day before, it does not — neither writing a
correction nor scheduling a review compares that field to the current time. The
brittleness is real but conditional on the missing check being added, which is
what the repair will do.

The next five records concerned the MCP surface and the policy registry, and
produced the sharpest read finding this review has recorded:

| Limitation | Effect | Owner |
| --- | --- | --- |
| ✅ **Repaired** (`.6.1.1`): all three MCP read tools returned data the caller was not entitled to, while the module documented the opposite | The inbox tool declared a caller argument and never read it. The thread tool computed the correct reader class for a foreign tenant and returned the full projection anyway, reporting that class beside it; measured live, a caller in one tenant received another tenant's entire thread projection. The policy-bundle tool read neither its caller nor its tenant. ⚠️ **One part of this finding was corrected by measurement**: the policy registry has no tenant column and no site filters by one, so the bundle was not crossing a tenant boundary — it is a site-wide registry, and the HTTP surface returns the same set to any enrolled caller. What the tool owed was that surface's enrollment check, and what it got wrong besides was labelling a site-wide bundle with the caller's tenant. Whether the registry should be tenant-scoped was `.6.1.5`'s question, and it decided (DOC-0071) that the policy library is shared by design while its lifecycle records belong to their tenants. | `.6.1.1`, `.6.1.5`, closed |
| ✅ **Repaired** (`.6.1.2`): the call-response path checked the caller against one tenant and the call against none | A caller admitted on their own tenant could record a response on another tenant's recruitment call. The tenant binding is now in the shared path; a decline or recusal still skips the eligibility check, within the call's own tenant, by design. ⚠️ **The finding named the MCP tool and the plain HTTP verb was equally affected** — it takes no tenant at all and shares the same code — so the check was added to the shared path rather than to the tool, and the control exercises both. | `.6.1.2`, closed |
| ✅ **Repaired** (`.9.3.1`, `.9.1.2`): registering a policy accepted an expired authority grant | Registration checked the grant's status only, while resolution in the same module also checked its expiry, so a lapsed grant still registered a policy version. Both now ask one shared predicate, which is also the first time either consulted the grant's start date. Whether a policy's owner must be a grant the registrar personally holds was a separate question; `.9.1.2` answered it, and registration now requires a live grant the registrar holds. | `.9.3.1`, `.9.1.2`, closed |
| A policy's applicability selector defaults to the wildcard — **selectors repaired, `.9.1.5`** | A missing or malformed selector field was read as "matches everything", which is fail-open in the place the design requires fail-closed. ✅ A selector is now exactly a layer and a target; registration refuses any other shape, and a stored one that does not parse fails the resolution closed. The lifecycle half is decided, not changed (`.9.1.6`): the label is a one-time declaration and never transitions, so `draft`, `superseded` and `deprecated` versions resolve, with the label shown in each clause's path. Transitions are deferred with binding use. | `.9.1.5`, `.9.1.6` closed; `.9.1.8` |

⚠️ Two of the source record's claims were *narrowed* by measurement rather than
confirmed, and both are recorded that way: a panic on a malformed payload is
real but not reachable through the typed tool, and the quota's behaviour on a
retried call is stated exactly as it behaves in the module's own header.

The last five records of that group concern the processes the product spawns —
the browser worker and the two provider adapters — and they close the third
group at fifteen records and sixty-nine clauses:

| Limitation | Effect | Owner |
| --- | --- | --- |
| The browser worker waits for its child to finish before reading what the child wrote | The request allows four megabytes of output while an operating-system pipe holds at most sixty-four kilobytes, so any larger response blocks the child's own write, the child never finishes, and the wait runs to its deadline. The failure is reported as a timeout. | `.7.3` |
| The browser worker's error and timeout paths leave processes behind | A failure writing the request abandons a running child without killing or waiting for it, and the timeout kills the worker but not the browser it started. | `.7.3` |
| ✅ **Repaired** (`.10.1.2`): each provider adapter could panic while reporting a failure | The stderr excerpt attached to a failure reason was cut at a byte offset rather than a character boundary, so a child that wrote non-ASCII could crash the adapter on the path that was already handling an error. One shared reader now reads both streams as bytes, keeps the last 8 KiB, and cuts the excerpt on a character boundary. | `.10.1.2`, closed |
| ✅ **Repaired** (`.10.1.3`): each provider adapter kept every child it had ever started | The map of running children was added to and never removed from, and the successful path returned without waiting for the child or its output drain. Every terminal path now settles and reaps the child within a bound, and dropping a handle removes its own entry, and only its own. | `.10.1.3`, closed |
| ✅ **Repaired** (`.4.4.6`, `.4.4.6.1`): a per-attempt deadline was sent and never enforced | The value was computed, placed on the dispatch and carried in the contract, and nothing read it. The node's supervisor now bounds the provider's acknowledgement and every stream read by it, charging elapsed wall-clock time, cancels on expiry and records `outcome_unknown` naming the deadline. The adapters still do not read the field; the supervisor enforces it for them. | `.4.4.6`, `.4.4.6.1`, closed |
| ✅ **Repaired** (`.4.4.8`): a completed item that reached the retry gate was quarantined as a dead letter | The gate refused every state it did not name individually, completion included, and every refusal was reported to the server as a dead letter, which quarantined the row. A completed item is now settled at the gate, and the server quarantines only a command that no result from that node names. | `.4.4.8`, closed |
| A node never marks its own dead-letter report delivered | The node records the report in its outgoing journal and sends it, and never acknowledges it there, as it does a result. The record stays pending until the next reconciliation, at start-up or after a channel error, which sends it again under its original id or finds it already known. | `.4.4.11` |

⚠️ Two source-record claims were narrowed rather than confirmed: an unknown
provider outcome does leave the worker as an error, but the type documents that
as deliberate and what a caller does next was not measured here.

## Two things the census found before re-deriving anything

| Finding | Effect |
| --- | --- |
| The **G1–G2 record undercounts its own deferrals** | It states *five named deferrals* twice; its own table lists **six**, and the sixth row shipped in the same commit as the sentence — so the number was wrong when written rather than overtaken. A deferral is a named limitation with a revisit trigger, so an undercount is one limitation not being carried forward. This manual repeated the smaller number and is now corrected, with a note on the [roadmap page](roadmap.md). The record itself is a dated decision and is superseded rather than edited |
| A **gate cannot see the claim it was built to stop** | The check that guards against the superseded visibility instruction anchors all four of its sentence shapes on the full word *repository*. Two live sentences use the abbreviation instead and are invisible to it. Both are correct history — written before the visibility correction — which is exactly why nothing ever failed and the gap survived. The risk is a *new* sentence written the same way. ⭐ The check then proved precise by refusing **this page** while it was being written, twice: it fires correctly on every shape it knows |

The fourth group's second part read eight more records — the seven whose
narrowest candidate is the delegation leaf, plus one folded singleton — and its
finding is about that leaf rather than about the records. `SIGNOFF-REPAIR.3.4` is
open, all five of its sub-tasks are finished, and **two of the things its own
description promises have no sub-task at all**: whether a delegated subject
consents, and binding a command's replay key to the thread it acts on. The
description names both in so many words. What hid them is arithmetic nobody
checked — the sentence recording the split says it drew "five children along the
four mechanisms the goal line names", and the goal line names five. Both now have
owners, and the rule the case earns is written where the next split will meet it:
count what the description promises against what the split delivered, and make
the sentence recording it reconcile.

That reading added five limitations, and the last of them is about this manual:

| Limitation | Effect | Owner |
| --- | --- | --- |
| ✅ **Repaired** (`.5.2`): a role could start an automatic thread exactly **once per tenant, for ever** | The node-initiated creation derived its idempotency key from the role and the tenant alone, so a second automatic initiation replayed the first thread or was refused as a key conflict, and the covering test never reached a second legitimate initiation. Each initiation now carries its own required key, and a per-initiator quota bounds repeats. | `.5.2`, closed |
| ✅ **Repaired** (`.7.2.4`): the Git acquisition opened its repository with the library's **default** permissions, over an untrusted remote | The operator's global and system Git configuration and the Git environment variables were honoured while fetching a caller-supplied URL, against §12.5's default refusal of hooks, filters and alternates. The acquisition now opens its repository in the library's isolated mode, so none of them reaches it. Separate from the repaired question of where the acquisition WRITES. | `.7.2.4`, closed |
| Evidence quarantine **does not exist**, in either direction | The snapshot table has carried a quarantine column since it was created, and no code anywhere reads or writes it. The reason code that would report a quarantined snapshot, `evidence_quarantined`, is likewise never emitted — it is already listed on the [errors page](errors.md) among the registered codes this build never sends, and nothing had connected the two facts. | `.7.4` |
| ✅ **Repaired** (`.7.4.6`): a citation could be validated against a **tombstoned** snapshot | Deleting a snapshot stamps the row rather than removing it, which is the intended honesty. The citation check and the derivation parent check both joined that table without excluding stamped rows, so a deleted snapshot still supported a new assessment, and a re-acquisition of its bytes replayed onto it. Both checks now refuse a tombstoned row by name, and a re-acquisition is a new row. | `.7.4.6` |
| ✅ **Repaired** (`.3.3.4.12.2`): three superseded federation services remained, and **this manual contradicted itself about them** | The three direction verbs had moved onto the guarded, audited shape and the unguarded originals were left in place with no caller, while the [authority chapter](authority.md) said both that a card import is fenced by a revocation from either side and that nothing here could fence it. The originals are deleted and the chapter says one thing. | `.3.3.4.12.2`, closed |

Two further claims in the records were checked against the state of the code
when the review was written, and both turn out to have been **accurate then and
overtaken since** — a distinction worth keeping, because it separates a stale
finding from a mistaken one. A third was narrowed rather than confirmed: a test
named for expired *and revoked* grants exercises only expiry, which is exactly
true, but the revoked case is covered elsewhere, so what is wrong is the name
rather than the coverage.

The fourth group of records opened with a correction to this review's own
published figure. A row recorded that a test fixture accepts an unbound
adjudication digest "in four places"; counted with a command it is seven, across
seven separate tests, and the file has not changed since the row was written. The
row and the leaf that carries it are corrected, and the finding is larger than it
was published as. The first eight of that group added these limitations:

| Limitation | Effect | Owner |
| --- | --- | --- |
| ✅ **Repaired** (`.9.3.1`, `.9.3.4`, `.9.3.3.7`): citing an authority was the same as holding one | Recording a policy correction checked only that the named grant existed and was active, so anyone enrolled who knew a grant's identifier could suspend, retract or waive a publication in its name; and assigning a publication to a target checked no authority over the target at all, so one organization could set what another's target should run. A correction now requires a live grant the caller holds, from its valid-from time, that covers `policy_correction_record`; an assignment requires holding the target's own authority, and anyone else is refused `403`. ⚠️ A held grant still reaches every publication of its tenant, because no selector can name one publication (accepted, `.9.3.4`). | `.9.3.1`, `.9.3.4`, `.9.3.3.7` |
| ✅ **Repaired** (`.9.3.2`): a policy review could only ever happen once per publication and trigger | The review's identifier was derived from the pair and was the table's primary key, so once the first review was marked done, every later attempt collided and the error was discarded; the same discard made a storage failure look like "nothing was due". Reviews now have their own ids, recur on each new occurrence, and a failure is a `500`. | `.9.3.2` |
| ✅ **Repaired** (`.9.2.1.1`–`.9.2.1.3`, `.9.3.3.1`): publishing, marking-effective and deploying accepted declared values bound to nothing | A publication was written to any filesystem path the caller named, under enrollment-only authorization; marking a publication effective accepted any strings as its Git object identifiers without looking for them; and a deployment assignment accepted any well-formed digest and any ref without comparing either to the publication. The publish location is now inside one declared root, both publication verbs require an authority the caller holds, each declared object id must exist in the named repository, and an assignment's digest must be its publication's projection digest and its ref one of the ids the publication recorded, refused by name otherwise. ⚠️ A recorded id is proved to exist, not to be this publication's own. | `.9.2.1`, `.9.3.3.1` |
| ✅ **Repaired** (`.9.3.3.2`): any principal of the owning tenant could file a target's receipt | The receipt is what a target says it runs, and the drift comparison's input, and any enrolled principal of the publication's tenant could write it, including the operator who assigned what it should run. A target now names one reporter when it is registered, and only that principal files its receipts. ⚠️ A target registered before this takes no receipt, and a target's reporter cannot yet be named or replaced after registration (deferred, `.9.3.3.2.1`). | `.9.3.3.2` |
| ✅ **Repaired** (`.9.3.3.3`): each receipt erased the one before it | A target's reported state was two columns overwritten in place, so what a target said last week, and who said it, was gone. Every receipt is now its own row, naming its reporter, never rewritten, written together with the assignment's current state, and readable as a history. ⚠️ Receipts filed before this change had already been overwritten and have no history. | `.9.3.3.3` |
| ✅ **Repaired** (`.9.3.3.5`): a drift record's "should be running" half was whatever the caller typed | A drift record says a target is not running what was published, and its desired digest was stored as given, so it could disagree with the assignment it named. It must now be that assignment's desired digest; the observed half remains the observer's report. | `.9.3.3.5` |
| ✅ **Repaired** (`.9.3.3.6`): the deployment and drift records blamed database failures on the caller | Registering a target, assigning a publication, and recording drift, a correction or an outcome answered a database failure as a missing record, an inactive grant or a duplicate, so a caller could re-create or abandon a request that was fine. A database failure is now the server's `500`, only a real uniqueness conflict is a duplicate, and a unit test over both modules, run with the test suite and in CI, refuses the code shapes that discard a database error. | `.9.3.3.6` |
| A deployment wave orders nothing | An assignment's `wave` is a label the caller chooses; nothing holds a later wave back until an earlier one succeeds, and nothing pauses a rollout on failures, because the server does not yet carry out a deployment at all. The book called it a *canary wave* and now says it is a label (`.9.3.3.4`, decided). | `.9.3.3.4.1` |
| ✅ **Repaired and decided** (`.11.12`): the server changed the database before it validated the configuration it refuses to start without | An undeclared secret-store profile refused the boot only after the migrations had run, and binding every interface was accepted while the startup line reported the development profile. The secret-store profile and the bind address are now checked before the database is touched. Binding every interface is still accepted, by decision (`docs/decisions/2026-09-16_rb-server-bind-exposure.md`), for a trusted local network, and the startup line says it is reachable from every interface; gating exposure to the Internet belongs to G6. | `.11.12`, closed |

Every limitation listed above now has a leaf that can be finished, which was
not true when they were first recorded. Reviewing that claim directly: of the ten
leaves the earlier entries named as owner, eight had no acceptance criteria of
their own and six had no sub-tasks — they named the right area and left the work
undescribed. Eight of them have since been broken into eleven bounded leaves,
each stating how to reproduce the defect, what it owns, and what must be
observed — including a control that must be seen to fail against the current
code before any repair is accepted.

Two further repairs have landed since. The first: answering a recruitment call
was not bound to the call's own tenant, so a participant enrolled in one
organisation could decline or recuse themselves from another organisation's
call. The finding named the tool surface; the plain HTTP route turned out to
share the same code and to be equally open, which is why the check went into
the shared path — a fix at the tool would have left the route open while every
test in view still passed. The same change corrected a description that had
claimed all three write tools carry a per-action permission check and an audit
record: one of them does, and the sentence has been replaced by a per-tool
account of what each actually brings.

The second: Naming an authority was treated as holding
one: any enrolled principal who could name an active grant could record a policy
retraction under it, register a deployment target owned by it, or file an
approval as another person — and grant identifiers are derived from principal
identifiers, so naming one takes nothing but an identifier the caller has seen.
Taking the whole family in one search found five places asking that question in
four different spellings, a third affected surface the repair's own leaf had not
named, and one thing none of the five did: check whether the grant had begun. A
grant scheduled to start tomorrow authorised everything today. All five now ask
one shared predicate, and the three surfaces where a caller cites an authority
require that caller to hold it. One part of that repair's stated goal could not
be met and says so: the system has no way to name a publication or a deployment
target as the thing an authority is *over*, so "this grant covers this target"
has nothing to compare. That design question is now `SIGNOFF-REPAIR.9.3.4`.

The work is ordered by severity rather than by the order it was found. The
cross-tenant read on the MCP tools came first and is repaired: the three read
tools now call the HTTP handlers' own authorization instead of a private copy
that omitted it, and a fourteen-leg live control — observed failing on eight
legs against the unrepaired code, and made to fail again one gate at a time
afterwards — holds it there. Next is the authority check that accepts any grant
identifier a caller can name, then the call-response path that binds the caller
to one tenant and the call to none, then the table gate that disagrees with the
renderer, then the publish verbs that accept a filesystem path and a set of
object identifiers from the caller.

⛔ One consequence is stated plainly because it is visible on this page's own
neighbour: the doctrine reference still publishes one table row whose last cell
is lost, because that row is the only real-world example left to test the
corrected parser against. The leaf that owns the parser owns repairing the row in
the same change.

## Proposed semantic introspection

The director has proposed a clean semantic API, usable through MCP, for agents to
trace operations, explain authorization, inspect dependencies and check invariants.
`SIGNOFF-REPAIR.6.4` owns assessment of existing evidence and missing capabilities;
`docs/tasks/artifacts/signoff_review/semantic-introspection-proposal.md` preserves
the proposal. This is not an implemented diagnostic or autonomous repair surface.
The suggested progression is bounded read-only diagnosis, qualified isolated
replay, then separately permissioned repairs with preconditions and verification.
A diagnostic response must distinguish facts, hypotheses and missing evidence,
including committed, rolled-back and unknown operation outcomes. The current
bootstrap recovery work continues without a pivot.

The resumed **8d1504d** checkpoint passes eight gates but workspace testing stops
at one state-writer lock failure; PostgreSQL and the demo never start. All sixteen
browser controls pass. Six controlled actual-CLI scenarios then prove that an
inherited child descriptor can retain exclusion after parent success, error or
cancellation. Exact attribution of the original deleted fixture is unavailable.
All 341 source hashes match and fifty recorded groups are absent. That diagnostic commit left production unchanged; the explicit-release repair
and permanent controls follow below, before checkpoint resumption/public push. Broader inherited-descriptor process-loss
qualification remains owned separately. See
`docs/tasks/artifacts/signoff_review/state-writer-lock-lifetime.md`.

Inherited state-lock release is now repaired under .11.4.3.1.2.11.2. A guard
explicitly unlocks before closing its File, including post-acquisition failures;
two successful test probes do likewise. The permanent five-path child regression
fails on unchanged production and passes after repair. All 32 selected CLI tests,
the final twelve-writer rerun, six raw-fork actual-API scenarios and strict CLI
lint/format pass. Original assertions and 339 other non-Markdown sources remain
unchanged. The original holder remains uncaptured; inherited references after
abrupt owner death retain separate restart ownership. Resume the full checkpoint
from this committed repair before public push/remote CI. Evidence:
`docs/tasks/artifacts/signoff_review/state-writer-lock-release.md`.


The **ec8df08** checkpoint next stops at two PDF tests: zero chunks instead of
one, and a JavaScript-bearing fixture unexpectedly accepted. Eight other gates
pass; PostgreSQL/demo never start. An unchanged extractor rerun receives another
test's outer.zip. The exact old helper then reproduces three native-clock filename
collisions among 32 simultaneous writers. Original checkpoint paths are missing;
passing isolated/instrumented reruns do not erase the failures. Exclusive
repository-local unit/stdio inputs are repaired under .11.4.3.1.2.12, with all
original parser assertions preserved. All twelve selected tests, strict lint/format
and three independent locality cases pass. The analogous server input risk has concrete
next repair owner .7.3.3 before checkpoint resumption. See
`docs/tasks/artifacts/signoff_review/extraction-fixture-ownership.md`.


The subsequent production-boundary diagnosis under .7.3.3.1 uses the exact
server input-name/write span and unchanged extraction module/worker. With 32
simultaneous input owners, six paths collide and eight worker responses describe
another owner's bytes. Two positive controls return their own bytes correctly.
This reproduces input interference before the worker; it does not execute the
HTTP handler or prove an incorrect database write. The API currently lacks a
source/response parent-digest equality check. Production remains unrepaired at
this diagnosis: .7.3.3.2 establishes confirmed direct-worker completion, then
.7.3.3.3 adds exclusive same-volume inputs, exact digest binding and checked
cleanup/retention. For example, two acquired documents must never share a worker
input, and a response for different bytes must be refused before persistence.
Unconfirmed reader completion must retain its input. Pipe/output bounds,
descendant containment and aggregate retained-storage limits remain .7.3.4.
See `docs/tasks/artifacts/signoff_review/extraction-input-boundary.md`.

Direct-worker completion .7.3.3.2 is now repaired and qualified. The permanent
controls first reproduced the defect on the unchanged spawner: an early request
failure returned while its worker was still in the process table. Every exit
path now passes through one bounded stop and reap, and every return reports
never-started, consumed or explicitly unconfirmed completion without claiming an
unobserved termination. Sixteen process/evidence controls, six spawner controls
(four synthetic injections), 81 server library tests, twelve adjacent extractor
tests and strict lint pass. Exclusive same-volume inputs and digest-bound
cleanup remain .7.3.3.3; pipes, descendants and retained storage remain .7.3.4.
See `docs/tasks/artifacts/signoff_review/extraction-worker-completion.md`.

Exclusive input ownership .7.3.3.3.1 now provides the store the API will use:
one private 0600 file per request under a runtime-discovered repository root,
occupied candidates skipped whole, and removal gated on both a finished reader
and an unchanged file identity. Eleven controls pass, including 32 simultaneous
creators holding 32 distinct documents and the real worker describing an owned
input by its own digest. One control was itself racy and is root-caused by its
own retained input; both now serialize worker selection. No production caller
uses the owner yet at that child. `.7.3.3.3.2` then wires the R2 API onto it:
the handler's extraction leg is one bound call, and a response whose parent
digest is not the supplied bytes' digest is refused as
`extraction_source_mismatch` before any snapshot or derivation is written. Seven
integration controls, the live `profiles` suite (31 passed) and strict lint pass.
The production R2 input boundary `.7.3.3` is complete. One gap is explicit: no
live test drives a successful acquisition through to a snapshot and derivation,
because the live R2 test refuses at the loopback gate; `.7.3.3.4` owns that join.
See `docs/tasks/artifacts/signoff_review/extraction-owned-input.md`.

That join is closed under `.7.3.3.4.1`. `ApiState::with_acquisition` lets a
deployment supply the R0 fetcher its acquisition legs use, while `new`,
`with_gate` and both existing routers keep building the shipped https-only
public-destination policy. A live control resolves one reference through three
deployments differing only in that fetcher — the shipped state refuses at the
scheme, the shipped destination policy refuses the `loopback` class by name, a
loopback-admitting policy acquires — then reads the evidence back and asserts
the snapshot's digest and byte length and the derivation rows' content and
digests against the bytes the origin actually served. The profiles suite passes
32 of 32 live, alongside 97 library tests, 23 extraction controls and strict
lint; the owned cluster was removed. Three reverted injections prove the control
goes red on a wrong byte, a discarded fetcher and a wrong derivation.

The mismatch refusal has its own live control under `.7.3.3.4.2`. A dishonest
worker injected through the `R2_WORKER_BIN` override returns a well-formed reply
describing bytes the request never supplied; the handler refuses it
`extraction_source_mismatch` and the control asserts an ABSENCE — zero snapshots
for that reference, zero derivations joined to it, and the whole store's counts
unchanged across the request. Writing a snapshot before reporting the same
refusal leaves the refusal's own name intact and still fails that control, which
is why the counts are there and the error kind alone is not enough. The suite
passes 33 of 33 live with its cluster removed, and production source is
byte-identical after both injections were reverted.

That work also measured a finding: the R2 pack advertises five media types
its acquisition leg refuses. The R0 sniff accepts a declared content type only
when it is `text/html`, `application/xhtml+xml` or `text/*`, so a feed served
under its own `application/atom+xml` is refused `media_type_refused` before the
worker is reached, while the identical bytes served as `text/xml` succeed. A
caller is therefore ranked onto a resolver that cannot acquire its document and
receives an acquisition refusal rather than the explicit `resource_unresolvable_now`
the resolution contract reserves for "no eligible resolver". The per-format
census and the repair decision are owned by `SIGNOFF-REPAIR.7.3.3.5`. See
`docs/tasks/artifacts/signoff_review/r2-acquisition-join.md`.

The census is complete under `.7.3.3.5.1`, with no production change, and it
disciplined the finding. A declared type is accepted only from `text/html`,
`application/xhtml+xml` and `text/*`; untyped, the verdict depends on whether
the bytes are printable, not on the format, and ZIP and tar cannot pass that
branch by construction. The leg's rule is therefore not format-shaped at all, so
no subset of the advertisement satisfies it and narrowing the registry row is
rejected as unable to express the truth. The accepted repair is that the
acquisition leg admits the ranked resolver's own advertised media types, with
the destination policy, scheme list and every ceiling explicitly outside the
change. Decision: `docs/decisions/2026-09-12_r2-acquisition-accept-set.md`.

`.7.3.3.5.2` ships it. The advertised types are read from the ranked pack's own
registry row per resolution; `fetch_admitting` carries them and has exactly one
caller, so R0-ranked acquisitions keep the shipped accept set. A missing or
malformed row yields an empty set. The live control now acquires the same feed
served under its own `application/atom+xml` type and records that type on the
snapshot, while a type the pack does not advertise stays refused — a bound
proved live by admitting one such type and watching the negative control fail.
The suite passes 33 of 33 with its cluster removed; the R0 and R1 resolver
controls pass unchanged in the same run.

The full pre-push checkpoint now passes on source `7233122` — the first complete
run recorded. All eight commands return 0, 40 of 40 database suites run with 291
tests and no failures, the two-host demonstration reports all acceptance checks
passed, the browser controls render against the pinned runtime, and both
supply-chain scanners pass as real gates. This is a **local** qualification: the
remote gate has not observed this source.

⚠️ **Two clauses of that sentence were stale, and are corrected here rather than
deleted.** It read *"remote CI has never run … name clearance and the license
decision remain open"*. Both halves stopped being true while this paragraph
stood:

| The clause | What is true |
| --- | --- |
| *remote CI has never run* | **False, and was never true.** 41 runs, 29 success / 12 failure, all three workflows green at `c17841c` — which is `origin/main`. The real limit is the commits sitting beyond the last remotely-gated one, inside the documented push cadence. [Blockers](blockers.md) carries the measurement |
| *the license decision remains open* | **Cleared 2026-09-15.** `LICENSE-MIT` and `LICENSE-APACHE` ship at the repository root, carrying the texts the 13 manifests already declared |

What genuinely remains open is **G6/G7 Internet exposure**, **name clearance**
(ADR-001), and the historical phase closures under corrective review. See
`docs/tasks/artifacts/signoff_review/checkpoint-7233122.md` — the dated artifact
is left byte-unchanged, because it records what was measured on its date.
