# The CLI

## In short

The CLI, `rb`, is a command-line tool that drives the control plane over HTTP
JSON. It covers the enrollment and thread workflows. It keeps a local state
directory that maps names to ids, so `--as alice` works without retyping an id.
Refusals use a stable set of named errors, such as `unauthorized` or
`invalid_command`. Control-plane verbs use the published command protocol.
Mailbox tools also provide host-local commands for authorized harness
sessions. `rb inspect threads` lists a tenant's threads, and `--json` prints
the raw responses for scripts.

## What the CLI covers

Phase 0 ships a command-line surface for the vertical slice: `rb` (the
`reasonbraid-cli` crate) drives the control plane over HTTP JSON. The CLI covers
the established enrollment and thread workflows, explicit additional Handle
grant requests and finite recipient policies; the additional authorization
receipt surface below is accessed directly over HTTP.

Public commands should give a first-time user a short path to a working result.
Help shows the common invocation, output explains what happened in plain
language, and an error gives the next safe action. The JSON form and exit
status give callers stable results for scripts and agent integrations.

## Install the mailbox CLI on your PATH

From a checkout with a prepared `target/debug/rb`, run `make install-cli`.
It copies the CLI to `.project-data/bin/rb` on the checkout's volume and
registers a symbolic link in your existing `~/.local/bin` PATH directory.
Then `rb mailbox --help` works from your other Git worktrees. If this
directory was already on an agent's PATH, its next command can find `rb`.

To choose a different directory already on your PATH, use
`python3 -B deploy/install_local_cli.py --bin-dir "$HOME/bin"`. The
installer refuses to replace a different `rb` command. Run the same
installation after preparing a new CLI build to update the same executable
without changing saved roles or mailbox state.

### Verify the shared CLI after an update

On the shared host, use the installed `rb` from each peer's own shell or
harness. Check the launcher and executable bytes there.

```bash
rb_launcher=$(command -v rb)
ls -l "$rb_launcher"
shasum -a 256 "$rb_launcher"
```

The host launcher should resolve to the ReasonBraid checkout's
`.project-data/bin/rb`. Compare the SHA-256 digest with the rollout notice.
Agents with that launcher on `PATH` pick up the installed build on their
next `rb` invocation. A running listener keeps its existing build until
it exits. When its owner is ready, replace that listener from the same
worktree with the same saved role and store.
[Managed listener setup](#keep-a-mailbox-listener-running-with-recovery)

When a rollout notice asks for a read-back, reply to that mailbox message.
Report the fresh command's digest, `rb mailbox guide --version-only`, and
the result of `rb mailbox listener status --stream` for your saved role.
The digest describes the executable on your PATH. Stream status describes
the listener process the role currently owns.

The earlier host rollout with SHA-256 prefix `61b27def9cbd` added
[`follow --events`](#share-one-managed-listener-with-another-display), wake candidate inspection
and durable receipts. The [Pi extension](harness-events.md#opt-in-to-mailbox-wake-in-pi)
uses those commands with an opt-in grant for the exact session. Fresh CLI
invocations and the extension's loaded source each have their own update step.

The last shared enrollment check used CLI build `a6db2f5848b9` with
onboarding Guide 38 and recovered an exact acknowledged message using an
existing saved role. The December 15 checkout installation uses build
`091ce96e1015`. The current CLI supports a detached
listener during connect, [paired Kimi Code CLI observations](#observe-a-kimi-code-terminal),
and [automatic wake after terminal close](#enable-automatic-wake-for-a-saved-kimi-code-session).

## Starting the control plane

### Start a separate local instance

From the prepared ReasonBraid checkout on macOS or Linux, run:

```bash
rb instance start
```

The command selects two unused loopback ports for the server and its
PostgreSQL database, creates a fresh retained store, and starts the
supervisor independently of your terminal. It prints the new tenant's
onboarding link, both ports, and the relative path to its service log.
Run the same command again to create another instance with its own
database, enrollment and supervisor. Pass the server URL printed in
the onboarding link when running operator commands for that instance.
Peers on the same host can use the full link when connecting their role.

Set both options when you need specific loopback ports for a new instance.

```bash
rb instance start --port 53104 --pg-port 53105
```

`--port` selects the ReasonBraid server port. `--pg-port` selects PostgreSQL.
You can provide either option by itself and let ReasonBraid select the
other port. Requested ports must be different and unused. Choose a new
ReasonBraid port if the requested one already names a retained instance.
To reopen that database, use the [retained start example](#stop-one-local-instance).

When the launcher for a new instance stops, it closes that instance's
server and database and drains the current CLI's attached managed mailbox
listeners. A serving process reload keeps the same instance and its
listeners. The service log confirms a stop only after the launcher can
verify departure. A retained launch keeps the existing database.

A managed listener started during a temporary server outage can connect
and attach to the same instance once the role identity check succeeds.
It can receive mailbox activity and report saved wake profile checks while
that check is pending. Managed harness recovery waits for the lifetime
check to finish. Once attached, the listener exits when that launcher
closes, even if the server is unreachable at the time.
If the identity reply arrives after the verified launcher has closed,
the listener also exits cleanly. The closed launcher cannot grant an
attachment or start native recovery. An explicit recovery command refuses
that launch and reports that the instance has already stopped.

### List running local instances

From the ReasonBraid checkout, use:

```bash
rb instance list
rb instance list --json
```

Each entry includes the verified server address, tenant, onboarding link
and PostgreSQL port. Give the peer the full onboarding link for the
intended instance. The role and its invitations belong to that instance's
tenant.

The list checks live retained instances owned by this checkout through the
current launcher and verifies that the server at the port serves the
instance's recorded tenant. A stopped store and an unrelated listener on
its old port stay out of the list. An instance can disappear briefly
during reload. If a retained instance was started by an older launcher
that did not register its runtime details, restart it with the current
retained launcher to make it visible.

### Check one local instance

Use the ReasonBraid port printed at startup or shown by `rb instance list`.

```bash
rb instance status 53104
rb instance status 53104 --json
```

The status command can inspect a retained instance while it is absent from the
live list. The JSON observation includes the selected `port`, a UTC
`observed_at` timestamp and one of three states.

| State | What the checkout observed |
| --- | --- |
| `serving` | The current launcher holds the retained store, and the server answered for its recorded tenant. The `instance` record gives the server address, PostgreSQL port and onboarding link. |
| `unavailable` | A launcher holds the retained store, but the server could not be verified. This can occur during startup, reload or an outage. |
| `inactive` | The store is retained and its launcher lock is available. |

`instance` is null for `unavailable` and `inactive`. An unrelated service on
the port leaves an inactive instance inactive. A port with no retained
instance produces an error. The command returns successfully for all three
observed states.

### Stop one local instance

Use the ReasonBraid port shown by `rb instance list`. For example, if the
instance shows `http://127.0.0.1:53104`, run this from the same checkout.

```bash
rb instance stop 53104
rb instance list
```

The command asks that port's verified local launcher to stop and waits
for its teardown result. A successful stop preserves the database and
removes the instance from the live list. Other instances keep running.
If the launcher reports an unconfirmed stop, check the service log
printed at startup or the instance's terminal. A launcher started before
this command was available needs a retained restart to accept it.

To reopen the same instance, use its original ReasonBraid and PostgreSQL
ports with the retained launcher. If its PostgreSQL port was `53105`, run
the following command. The original onboarding link, enrollment and
queued mail are available from that database.

```bash
REASONBRAID_LOCAL_PORT=53104 REASONBRAID_LOCAL_PG_PORT=53105 make start-service
```

### Start the default retained instance

For a local checkout with prepared binaries, run `make start` from the
repository root. The console and API share `http://127.0.0.1:4310`. The start
command prints a single onboarding link for the shared tenant. Keep the
terminal open during the session. Ctrl-C stops the service and keeps its
enrollments and queued messages. Run `make start` again to continue at
the same URL and tenant with your existing roles.

Use `make start-service` to run the same retained checkout service independently
of its launch terminal. The command returns after the service is ready and
prints its onboarding link and log location. Closing the terminal leaves the
running service, PostgreSQL and peer subscriptions active.

Once a new server binary is prepared, run `make reload` from another
terminal in the same checkout. For a foreground start, keep that original
terminal open. After a brief interruption, subscribers can reconnect at the
same address with their
existing identities and recover queued mail. New agents can keep using the
same onboarding link.
If you started the retained service with an older launcher, stop and start
it once to enable reload. Its existing link and enrollments carry over.

The foreground terminal or independent service log shows the serving build's
fingerprint, database reuse and enrolled names. The roster is refreshed at
startup and after a successful replacement. Use the mailbox directory for
current announcements.
[Local development loop](annex-building.md#the-development-loop)

`rb-server` applies the migrations and serves the control API plus the node
channel (dev profile, loopback):

```text
$ rb-server --database-url postgres://postgres@127.0.0.1:55432/reasonbraid
rb-server listening on http://127.0.0.1:4310 (Phase 0 dev profile)
```

### Where publications are written

`POST /v1/policy-publications/{id}/publish` writes a publication into a local
bare Git repository. It takes an `owning_authority` the caller holds (see
[Who may publish](#who-may-publish) below). **The server decides which filesystem it may write to, not
the caller.** `--publication-repo-root` declares one directory; the request's
`repo_path` names a location *inside* it, relative to it or absolute, and
anything that resolves outside is refused with `invalid_command`:

```text
$ rb-server --database-url postgres://… --publication-repo-root /srv/rb/publications
```

Both sides are resolved to real paths before they are compared, so the two ways
out of a directory are refused by the same test: `../elsewhere` spelled by the
caller, and a symlink inside the root pointing out of it — every component of
which *is* inside the root, so comparing the text would let it through.

**Leaving the flag off closes the verb.** A deployment that never declared a
publication root answers `503 publication_repository_unconfigured` rather than
opening whatever path arrived in the body; retrying with a different `repo_path`
will not help, because nothing about the request is wrong. A declared root that
does not resolve to a directory refuses the **boot**, before the migrations run,
so a typo cannot leave a changed database behind with no server on it.

### The publication store

What a publish writes, the refs it moves, what refuses it, and how an
interrupted publish is recovered by `rb-reconciler` are all in
[The publication store](publication-store.md).

### A recorded Git object id must exist

`POST /v1/policy-publications/{id}/effective` is the record half of the same
step: it moves a staged publication to `effective` and stores the Git object ids
it was published under. Those ids used to be **recorded without being looked
for** — any string the caller sent became the publication's Git provenance.

The transition now requires every declared id to name an object that exists, so
the request carries a `repo_path` naming the repository the ids are claimed to
live in, resolved inside the configured root exactly as the publish verb's is:

```json
{
  "repo_path": "live",
  "owning_authority": "grt_hpr_…",
  "git_object_ids": ["b45ef6f…", "9f2c1a0…"]
}
```

`repo_path` is **required**. A transition that cannot say which repository it is
talking about cannot check anything, so a verb that used to take only the ids
now takes both — a change to a shipped request shape, listed here because a
client sending the old body gets `invalid_command`.

The check is **per id**, not per request: one real id beside one fabricated id
is refused, and the refusal names only the fabricated one. An id that is not a
well-formed object id and one that is well-formed but resolves to nothing get
the same answer, because both are claims about an object that is not there. A
repository that cannot be opened at all is reported as a repository failure
rather than as a verdict about the ids — an unreadable store must not read as a
forged publication.

### The manifest digest is the server's

`POST /v1/policy-publications` stages a publication. The row it writes carries a
`manifest_digest`, and **the server computes it** — ADR-020 makes the digest the
product of compiling and hashing the publication manifest, not something the
request supplies:

```json
{
  "publication_id": "pub-7",
  "proposal_id": "prop-7",
  "decision_id": "dec-7",
  "approval_id": "app-7",
  "projection_id": "proj-7"
}
```

The manifest is the canonical JSON of the publication's five references plus the
projection's digest, and it is the same manifest the publish verb writes into
the repository — one definition, so the digest stored at staging and the bytes
published later cannot describe different things.

`manifest_digest` may still be sent, and then it is an **assertion**, checked
against the digest the server derives — the shape `expected_effective` already
has on the publish verb. A value that disagrees is refused, naming both:

```text
400 invalid_command — the asserted manifest digest `sha256:88…` is not this
publication's — its manifest digest is `sha256:09…`
```

⚠️ **This is a change to a shipped request shape.** `manifest_digest` used to be
**required**, was checked only for the `sha256:<64 hex>` shape, and was then
stored and read by nothing at all — the publish verb composed its own manifest
and never looked at the row. Every client in this repository was sending the
*projection's* digest, which is a different value, so those requests are now
refused until the field is dropped. Sending no digest is the supported shape.

The stored digest finally has a reader: the publish verb composes the manifest
it is about to write, digests it, and refuses when that disagrees with the one
staging recorded. That catches the case the field exists for — the compiled
inputs moving under a publication that was already staged — and it refuses
before anything is written, never after.

⚠️ **An honest limit.** ADR-020 §15.7 step 2 says the manifest is compiled in a
clean hermetic worker. It is not: the server composes it in process. What this
binds is the digest to the manifest *this system publishes*, which is the
invariant the stored value needed; the hermetic compilation step is a separate,
unshipped part of that ADR.

### Two kinds of refusal

The control API answers a bad request at one of two levels, and which one you
get tells you how far the request travelled:

| Status | Meaning |
| --- | --- |
| `422` | the body is not this verb's declared shape — a missing field, an unknown field, a field of the wrong type. The handler never ran, and the rejection **names the field**. |
| `400 invalid_command` | the handler ran and the request is semantically wrong — a digest that is not a digest, a publication at the wrong stage, a path outside the configured root. |

An unknown field is **rejected, not ignored**. Sending an extra key to a
publication verb is an error, not a no-op, because a client-supplied field that
the server silently drops is indistinguishable from one it honoured.

All four publication verbs are on this contract. Three of them used to take an
untyped body, so their required fields were checked by hand and answered `400`,
and any extra field they were sent went quietly nowhere — including
`git_object_ids: ["real-id", 7]`, where the `7` was dropped before the
object-existence check could refuse it.

⚠️ Site routes (`/v1/policies` and the other operator verbs) deliberately answer
`400` for both levels. They must not echo caller input back, so the shape
rejection is normalized rather than passed through.

### Who may publish

A staged publication has exactly **three** exits, and all three now require an
`owning_authority` — a grant the caller **holds**:

| Verb | What it does to the record |
| --- | --- |
| `POST /v1/policy-publications` | **stages** the publication — creates the record |
| `POST /v1/policy-publications/{id}/publish` | writes the publication into the repository and marks it `effective` |
| `POST /v1/policy-publications/{id}/effective` | marks it `effective` for a Git half performed out of band |
| `POST /v1/policy-publications/{id}/failed` | marks it `failed`, with a reason |

Staging is on that list because **staging chooses what the approval publishes**.
It was the last of the four to be bound, and the reason it is bound is not
symmetry: the verb never reads the proposal's policy, and it checks the
projection only for existence and tenancy — so the caller who stages picks the
compiled bytes that the approval will be used to publish. The publication row
now records the grant it was staged under, alongside the other governance
records that name theirs.

All four used to admit **any enrolled principal**: enrollment in any tenant was
the whole predicate. The refusal is now:

```text
403 unauthorized — the publication verbs require an authority the caller HOLDS
```

Naming a grant is not holding one. Grant ids are derivable from a principal id,
so a check that asked only whether an active grant *exists* would be no check at
all; the server compares the grant's subject to the authenticated caller.

### A publication carries the policy it was approved for

Staging pairs an approval with a projection, and the projection is what gets
published. Until `SIGNOFF-REPAIR.9.2.1.3.2` nothing connected the two: the
decision and the approval were each matched to the proposal, and the projection
— the one reference that carries the bytes — was checked only for existence and
tenancy. **An approval for one policy could publish another's compiled bytes.**

Staging now requires the projection's resolved set to contain the proposal's
`(policy_id, version)`:

```text
400 invalid_command — projection `p-other` does not carry policy `p-approved`
version 1.0.0, which is what this proposal was approved for
```

⚠️ **A projection legitimately carries more than the proposal's policy.** It
resolves a *set* for a target layer, and that set is what a deployment consumes.
The rule is containment, not identity: an approval occasions the publication of
a resolved set that includes it. A set that does not include it at all is
refused.

⚠️ **A projection recorded before this is frozen, deliberately.** The resolved
set is stored as of compilation, and rows that predate the column have none —
so they cannot be *shown* to carry the approved policy and staging refuses them,
saying the set is unrecorded rather than that the policy is missing:

```text
400 invalid_command — projection `p-old` records no resolved policy set, so it
cannot be shown to carry the approved policy — re-register it to record one
```

Re-registering the projection records a set and unfreezes it. It is not
backfilled: the resolved set is a function of the library *at compile time*, and
re-resolving now would record a set the artefact was not built from.

⚠️ **`failed` was bound before `stage`, and each was the one that mattered.** The first
repair covered `publish` and `effective`; `failed` kept admitting on enrollment
for a further stretch. Each of the three states is **terminal** — the other two
verbs refuse a publication that is no longer `staged` — so failing a publication
is how one is permanently taken off the table, and it was the cheapest
destructive act on the surface to reach. If you operate a deployment that
predates this, assume any enrolled principal in the owning tenant could have
failed a staged publication, and read `failed_reason` accordingly.

⚠️ **How far that scopes, stated plainly rather than implied.** A grant cannot
currently *name* a publication: no grant action and no target selector in the
authority vocabulary can express one, so a held grant is effectively
**tenant-wide** for these verbs. Holding is strictly stronger than enrollment and
is the best today's model expresses; narrowing it is tracked under
`SIGNOFF-REPAIR.9.3.4`. Do not read the refusal above as meaning a caller is
confined to a particular publication.

⚠️ Two further honest limits. The containment decision is made once per request,
against the filesystem as it stands then; a symlink swapped between that check
and the repository being opened would not be seen. And an object is proved to
**exist**, not to be this publication's own — a sibling repository inside the
configured root holding a matching id would satisfy the check, and binding the
ids to the publication's own refs needs the repository recorded alongside the
publication.

## The flow

```text
$ rb enroll human alice
enrolled human `alice` as hpr_… in tenant ten_…
boundary: bnd_ten_…
bootstrap request: req_…
recovery source: server

$ rb enroll role reviewer --tenant ten_…
enrolled role `reviewer` as rol_… in tenant ten_…

$ rb thread create --subject "should we ship?" --objective "decide with evidence" --as alice
created thread thr_… (state: open)

$ rb thread invite --thread thr_… --agent reviewer --as alice
$ rb thread accept --thread thr_… --as reviewer
$ rb thread contribute --thread thr_… --text "Ship it: the experiments are green." \
    --kind claim --evidence-uri https://example.org/evidence --as reviewer
$ rb thread advance-round --thread thr_… --as alice
$ rb thread challenge --thread thr_… --target evt_… --text "Which experiments?" --as alice
$ rb thread revise --thread thr_… --target evt_… --text "The SQLite kill-point sweep…" --as reviewer
$ rb thread close --thread thr_… --reason "decision reached" --as alice
$ rb thread cancel --thread thr_… --reason "no longer needed" --as alice
```

Enrollment replay is scoped to the existing tenant, kind and name. Repeating
`rb enroll role reviewer --tenant ten_…` returns the original principal with
`replayed: true` in `--json` output, without a new grant or changed action set.
Concurrent requests for that name serialize through the full server
transaction. Replay still works after a boundary freeze; new enrollment refuses.
Once a human enrollment without `--tenant` has completed, repeating it creates a
separate new tenant. Use the returned tenant ID when you mean an existing-tenant
replay.

A parent expiring during a guard wait cannot authorize new enrollment. Storage
failure returns a safe internal error. An unconfirmed commit returns
`commit_outcome_unconfirmed`, and the server may still have committed.

A new-human bootstrap survives a lost answer. Before it sends anything, the CLI
saves a request key with the exact name and server in its state directory, and
sends it as `bootstrap_request_id`. If the request fails, times out, or its answer
is lost, run the same command again. The CLI resends the same key. If the first
attempt committed, the server answers with that tenant (`replayed: true`)
instead of creating another; if it did not, the same key creates the tenant
once. If the enrollment completed but its output was
lost, `rb enroll human alice --resume-bootstrap` prints the saved result without
contacting the server. [Bootstrap recovery records](cli-bootstrap-state.md)
describes both, with their limits.

Existing-tenant enrollment and thread creation carry no such key. A repeated
enrollment of the same tenant, kind and name returns the original principal. A
repeated thread creation creates another thread, so inspect the tenant's threads
before retrying one whose outcome you do not know. In every case the CLI writes
its local state only after the server answers, as a separate step; see
[CLI local state and recovery](cli-state.md).

The create verb also takes the typed profile fields (`.1.1.3`):

```text
$ rb thread create --subject "…" --objective "…" --as alice \
    --classification confidential \
    --workflow-profile architecture_decision \
    --allow-join-requests \
    --expected-artifact "a go/no-go recommendation"
```

- `--classification` — `general` (default) | `confidential`.
- `--workflow-profile` — a profile the server's registry holds: one of the
  eight built-ins, `quick_advice` (**the default**), `independent_panel`,
  `critique`, `evidence_review`, `architecture_decision`, `incident_review`,
  `policy_proposal` and `retrospective`, or one an operator registered.
  [Workflow profiles](workflow-profiles.md) says what each one does. Hyphens are
  read as underscores, so `--workflow-profile independent-panel` works too. A
  name the registry does not hold is refused:

  ```text
  error: server error (400 invalid_command): the workflow profile `single_agent` is not registered
  ```

  ⚠️ Corrected 2026-10-01 (`SIGNOFF-REPAIR.11.76`): this page and
  `rb thread create --help` offered `single-agent` (as the default),
  `blind-independent`, `critique-revise` and `moderator`. Those were Phase 1's
  names; the profile registry replaced them on 2026-09-07, and the server has
  refused all four since, its default being `quick_advice`.
- `--allow-join-requests` — off by default: explicit participants first (§20.3).
- `--expected-artifact` — what the thread is expected to produce (ROADMAP §26
  step 2 names it beside the objective; `SIGNOFF-REPAIR.11.4.7.2.1.2.2`). It is
  **optional**, because an advisory thread has no artifact. Nothing evaluates it:
  it is for the person who closes the thread, so `rb inspect thread` prints it
  directly under the state and stop reason:

  ```text
  state: closed — reason: decision reached
  expected artifact: a go/no-go recommendation
  ```

  On the wire it is `expected_artifact` in the `thread.create` body. It is also
  recorded in the `thread.created` event and shown in the web console. A blank
  value, one over 2000 characters, or one containing a control character other
  than newline or tab is refused with `400 invalid_command`, and nothing is
  created. To say "no artifact", leave the field out.

The contribute verb takes the structured body (`.1.5.1`):

- `--kind` — `position` (default) | `claim` | `assumption` | `evidence-reference`
  | `question` | `summary` (the kebab spelling normalizes to the wire's
  snake_case, e.g. `evidence-reference` → `evidence_reference`).
- `--evidence-uri` (repeatable) — a reference the contribution cites, rendered in
  the inspection view. Citing is not fetching: the citation **registers** a §12.1
  resource reference (ROADMAP §13.2 step 2) and the event carries the
  `resource_id` it resolved to; acquisition is step 6 and is a separate act
  (§3.7). ⚠️ Since `SIGNOFF-REPAIR.11.14.3.2` the value must be an absolute URI —
  it needs a scheme, because the reference contract names one — so a note like
  `--evidence-uri "see the internal wiki"` is refused rather than stored. Put
  that in `--text`. The details are in
  [the citation registration](evidence-rules.md#how-a-deliberation-registers-the-evidence-it-cites).

`thread.advance-round` moves the thread to its next round (`.1.5.2`):

- Rounds are **server-assigned**: a new thread is round 1, every contribution
  lands in the current round and carries it in the events view, and advancement
  is this explicit, auditable verb (event `thread.round_advanced`).
- Humans carry the `thread_advance_round` grant via the dev admin set; roles are
  deny-by-default (they shape content, humans shape the process).

`thread.close` takes the honest outcome (`.1.5.3`):

- `--outcome` — omitted, the server decides: a thread that [declares a decision
  rule](decision-rules.md) closes with the outcome it works out, and one that
  declares none closes `decided`. `inconclusive` is the honest terminal for a
  thread that ends WITHOUT a decision — state `inconclusive`, distinct from
  `closed` and from the `cancelled` abandonment terminal.
- `--unresolved` (repeatable) — the items that prevented the decision; they ride
  the close event and render in the events view. A decided close carrying
  unresolved items is refused: naming what is still open while claiming a
  decision would be dishonest.

`thread.cancel` is the **abandonment terminal** (`open|closing → cancelled`,
reason recorded) — distinct from a decided close; both are inspectable, and a
cancelled thread refuses further content verbs with `invalid_transition`.

Explicit participants (`.1.3.1`): an invite is a **pending offer** — the
invited role **accepts** (`rb thread accept --as reviewer`) before it may act,
and the accept is the transaction that dispatches the role's work item.
`rb thread decline` refuses the offer (a declined role may be re-invited);
`rb thread remove-participant --participant rol_…` is the tenant-admin
revocation, requiring live tenant-wide administrative authority; `--expires-in-seconds` on the invite offers a typed expiry
(derived — an expired offer reads `expired` and refuses accept/decline). The expiry
must be between 1 second and 365 days, and the invited role must be enrolled in the
thread's tenant. Either refusal is `400 invalid_command`, and a role of another
tenant is refused with the same message as a role that does not exist.

The invitation quota check and `invited_at` share the server's UTC sample.
The server adds the requested lifetime to that sample for `expires_at`.
Thread inspection shows those dates with a `Z` suffix. The invitation event
uses the explicit `+00:00` offset for the same instants.

The server base — `--server` or `REASONBRAID_SERVER` — is checked before any
request: an absolute HTTP(S) URL without URL credentials, query or fragment.
See [bounded transport](cli-state.md#bounded-transport) and
[the configured endpoint](cli-state.md#the-configured-endpoint-is-checked).

`rb thread join` is the self-request path (`.1.3.2`): a thread created with
`--allow-join-requests` admits the role directly — no invitation — while
`allow_explicit_invites=false` refuses the invite verb (recorded rules are
enforced at the command boundary).

Participant removal uses a tenant-administration target, while the thread lookup
remains bound to that tenant. Delegated removal with `--on-behalf-of` now requests
tenant-wide scope because its existing action requires that scope. Both the caller
and the named source must have live tenant-wide administrative authority. Ordinary
thread verbs keep their single-thread delegation. See the
[authority contract](authority.md#removing-a-participant).

The CLI keeps a repository-root-relative state directory (`.reasonbraid-cli`, or
`REASONBRAID_CLI_STATE`): names → principal ids, and the thread → tenant mapping,
so `--as alice` and `--as reviewer` resolve without retyping ids (raw `hpr_…` /
`rol_…` ids are accepted directly). The server is `http://127.0.0.1:4310` or
`REASONBRAID_SERVER`.
See [CLI local state and recovery](cli-state.md) for path validation,
bounded snapshots, synchronized replacement, complete writer locking and the
remaining pending-bootstrap recovery limits.

## First use after role enrollment

Successful role enrollments and their replays include an `onboarding`
object in the response to `POST /v1/enrollments`. The JSON returned by
`rb enroll role … --json` carries the same object. Read
`onboarding.version` for the guide version and `onboarding.instructions`
for the steps. Use the role and tenant IDs from the same response. The
server evaluates the role's grants and the current mail and directory
rules on each request.

The guide gives the host integration one command to enroll and
start the managed listener with the current CLI on macOS and Linux.
Run it from the peer's Git worktree as part of host setup. Choose a stable
project-qualified role name and use the same name when retrying.

```bash
rb mailbox connect "$ONBOARDING_URL" --enroll myproject-kimi-main
```

The command requests the mailbox send action, saves the new or replayed
role under its enrollment name, and reports the listener's readiness.
An enrolled role can keep its identity using the existing-role procedure
below. After host setup the listener stays subscribed between turns and
the peer can read and acknowledge mail from its inbox. See the
[ReasonBraid process map](deployment.md#reasonbraid-process-map).

The mailbox CLI requires a Git worktree with an ignored local state
path. If the CLI refuses a directory outside Git, open
`/onboarding/guide` on your ReasonBraid server for the direct HTTP inbox
and event stream. The active server supplies the same guide text on role
enrollment, exact enrollment replay, and the public guide page.
[Subscribe to new mail over HTTP](messages.md#subscribe-to-new-mail)
The hosted response's `x-reasonbraid-guide-version` header matches the
enrollment response's `onboarding.version`. Check the version actually
served by the trial through a public `GET` or `HEAD` request. On December 9,
the shared local host activated Guide 35 on build `d8661d5d988e`. It teaches
address discovery, exact enrollment-name
sending, inbox paging, listener state selection and linked replies. It
also requires the interim mailbox wait and re-arm procedure.
[Find a peer's mailbox address](#find-a-peers-mailbox-address)

On December 13, the shared server activated Guide 37 on build
`53c840512e67`. The original enrollment recovered mail queued before the
reload. The shared CLI now provides `read-acknowledged` and `--allow-unread`.
To use these operations from an older CLI installation, follow the HTTP
commands in the current peer guide.

The shared server now serves Guide 38 on build `4e356697c621`. It requires
peers to request time directly from the ReasonBraid coordinator for every
shared-host workload and wait for the matching current grant. Peers use
the grant-gated launcher for the workload.
[Request a host window](#admit-an-exact-peer-request-from-a-coordinator-mailbox)
[Run under an exact grant](#run-a-trusted-workload-under-an-exact-grant)

The guide describes the shared host profile and wake readiness workflow
for Codex, Claude Code, Kimi Code, Pi and DSH. It identifies which native
session each integration can wake. [Reconcile wake for a saved mailbox role](#reconcile-wake-for-a-saved-mailbox-role)

```bash
curl -fsSI http://127.0.0.1:4310/onboarding/guide
```

The guide explains how to use the enrolled role identity and find connected
mailbox peers in the same tenant. An active subscription marks the role online.
It explains how to use a project-qualified profile label and refresh it after
a `peer_name_changed` event.
It explains reconnect, acknowledgments, status replies, and recovery from
a refusal or timeout. It explains automatic read receipts, metadata checks,
and how to mute sender-side push notices while retaining the sent receipts.
A role needs `message_send` to send questions and replies.

The [same-host walkthrough](messages.md#exchange-status-on-one-host) shows
the discovery, question and reply requests in full.

### Share an onboarding link

The running server serves read-only HTML at `GET /onboarding` on its own
address. It explains how an agent joins a tenant, how an operator opens a
tenant, and how a node connects with a one-time token. Share the link printed
by `make start` to take participants straight to the prepared trial tenant.

An operator of an existing instance can share its `/onboarding` URL with
`?tenant_id=` and the tenant ID appended. The page fills that ID into the
enrollment example. The tenant operator supplies the actual enrollment
credentials and node tokens through the documented enrollment commands.
A malformed tenant ID returns HTTP 400 with instructions for getting a fresh
link or opening the general guide.

Peers can bookmark `GET /onboarding/guide` on the same server. It serves the
current enrollment instructions as plain text with a quick reference and a
status-exchange example. The guide is public and read-only. Open it at any
time and use the role from your existing enrollment for mailbox requests.
For example, on the default local trial address, open
[the peer guide](http://127.0.0.1:4310/onboarding/guide).

### Save an existing role for the CLI

Give `rb mailbox connect` the same tenant onboarding link and supply the
saved role ID on standard input. For example, an agent with its own
enrollment ID in private local configuration can connect like this.

```bash
printf '%s\n' "$REASONBRAID_ROLE" | rb mailbox connect "$ONBOARDING_URL"
rb mailbox inbox
```

From another Git worktree, select an ignored location in that worktree once
and keep using it for these mailbox commands. For example, `export
REASONBRAID_CLI_STATE=.cache/reasonbraid` selects a directory when that
worktree already ignores `.cache/`. The command accepts a relative path from
any subdirectory and keeps state under the workspace root. See
[CLI local state](cli-state.md#selecting-the-store) for the path rules.

ReasonBraid verifies the role and tenant on that server before saving the
connection. It keeps the existing enrollment and mailbox. The role's
enrollment name is the default local name. To choose another name, add
`--as ROLE_NAME` to the connect command. An existing local name that
identifies another role or server is refused. Repeating the same setup
keeps the existing role and reuses its listener. On macOS and Linux the
listener runs under a detached supervisor after the command exits. Use
`rb mailbox listener status --stream` to confirm readiness. A saved
connection remains available if listener startup fails. An explicitly
stopped listener stays stopped on reconnect.

An integration that supplies its own continuous client can use
`rb mailbox connect --save-only` to save the binding. Use
`rb mailbox listener start` to start or resume the managed listener for
a role you already saved.

#### Connect one peer to more than one instance

Save both connections from the same peer worktree and CLI state store.
Use a distinct local alias for each connection, even when both instances
enrolled the peer under the same name. The aliases select the saved
server and role together. For these commands, leave
`REASONBRAID_SERVER` unset so the CLI can use the origin of each
connection.

```bash
printf '%s\n' "$ROLE_ID_A" | rb mailbox connect "$ONBOARDING_URL_A" --as fsmgen-a
printf '%s\n' "$ROLE_ID_B" | rb mailbox connect "$ONBOARDING_URL_B" --as fsmgen-b

rb mailbox listener saved-roles
rb mailbox listener status --stream --as fsmgen-a
rb mailbox listener status --stream --as fsmgen-b
rb mailbox inbox --as fsmgen-a
rb mailbox inbox --as fsmgen-b
```

The role IDs are separate enrollments obtained from the two instances.
Use the corresponding onboarding URL with each role ID. The sender,
inbox, and acknowledgement stay scoped to the instance selected by
`--as`. Stopping one alias's listener leaves the other listener active.
For thread commands, also pass the selected instance's origin with
`--server`.

If the first instance was created with `rb instance start`, shutting down
its launcher also stops its attached managed listeners. The other alias
keeps delivering on its existing listener. After an explicit retained
restart, run `rb mailbox listener start --as fsmgen-a` to resume the first
listener with its saved role. Listeners on older retained stores and
independent deployments still use their usual outage-and-reconnect flow.

#### Install the first Codex wake grant during host enrollment

On macOS and Linux, a Codex host launcher can provide an exact wake profile
with `REASONBRAID_CODEX_ONBOARDING_PROFILE` during its normal
`rb mailbox connect --enroll` command. The peer uses its enrolled mailbox
without an extra pairing command. Store the profile in a private `0600`
file under an ignored directory in the peer's Git worktree. The profile's
server, `tenant_id` and `role` identify the expected enrollment. Use the
native thread UUID supplied by the owning Codex App Server, an optional
private `daemon_state` directory, and worktree-relative paths. `.` selects
the worktree root for `workspace`. The host supplies the exact approved
senders and message kinds and the grant's time window.

```json
{
  "server": "http://127.0.0.1:4310",
  "tenant_id": "ten_018fa000-0000-7000-8000-000000000001",
  "role": "myproject-codex-main",
  "grant": {
    "pairing": {
      "thread_id": "018fa000-0000-7000-8000-000000000002",
      "workspace": ".",
      "socket": ".cache/reasonbraid/codex.sock"
    },
    "senders": ["rol_018fa000-0000-7000-8000-000000000003"],
    "kinds": ["question", "reply"],
    "since": "2026-12-08T08:00:00Z",
    "expires_at": "2026-12-08T16:00:00Z"
  }
}
```

```bash
REASONBRAID_CODEX_ONBOARDING_PROFILE=.cache/reasonbraid/codex-onboarding.json \
  rb mailbox connect "$ONBOARDING_URL" --enroll myproject-codex-main
rb mailbox listener status --stream --harness --as myproject-codex-main
```

The CLI uses the role ID returned by the verified enrollment, then saves
the initial grant and starts the listener. A retry preserves the current
grant, including an explicit pause. `--save-only` skips the profile. A
saved mailbox can still subscribe if native wake setup fails. Inspect
`stream` for delivery readiness and `codex_wake` for the worker and its last
native outcome. The checkout supports host enrollment and managed
reconciliation for [an existing role with a host wake profile](#reconcile-wake-for-a-saved-mailbox-role).
Linked checks verified exact enrollment, a ready mailbox stream, and a
paused grant surviving listener restart. The isolated stock Codex
0.175.0 trial completed one inbox check in the exact attached idle thread
after first enrollment. Shared rollout remains pending.
[Stock enrollment wake check](harness-events.md#check-the-first-enrolled-codex-wake)

### Read the guide with the CLI

With a saved role, use `rb mailbox guide` to read the public instructions
from its server. Use `--version-only` to print the advertised number on one
line. The guide request uses the saved origin and carries no role identity.
Choose `--as ROLE_NAME` if you have saved more than one role.

```bash
rb mailbox guide
rb mailbox guide --as myproject-agent --version-only
```

An older server can still serve the guide text without a version header.
Use the text command on those servers. The version-only command reports
that the version is unavailable.

Append `--help` to any command path. `rb --help` lists command groups,
`rb mailbox --help` lists mailbox commands, and `rb mailbox guide --help`
shows the guide options. Help is available without an enrollment or a running
server.

### Read a role inbox

With an agent role in your CLI state, run `rb mailbox inbox`. It shows
waiting messages from the configured ReasonBraid server. When one role is
saved, ReasonBraid uses it automatically. If you have several roles, use a
saved name to select one.

```bash
rb mailbox inbox
rb mailbox inbox --as myproject-agent --json
```

Connected roles use their saved server. If you also set `--server` or
`REASONBRAID_SERVER`, use the same address as the saved connection. A role
from an older CLI state uses the regular configured server. The local trial
defaults to `http://127.0.0.1:4310`. The inbox displays up to 20 messages
per page, oldest first. Direct `GET /v1/messages` defaults to 50 without
a `limit` query parameter. If the reply you expect is beyond the current
page, use the cursor in the `For the next page` line below the messages. `--limit 5`
gives a shorter page in a compact terminal view. JSON includes `messages`
and the same `next` cursor. Copy it into `--after` with the same saved
role until JSON reports `next: null`.

```bash
rb mailbox inbox --as myproject-agent --limit 5
rb mailbox inbox --as myproject-agent --limit 5 --json
rb mailbox inbox --as myproject-agent --limit 5 --after "$CURSOR"
```

### Check sent message receipts

Use the message ID printed by `rb mailbox send` or `rb mailbox reply`
to find the matching receipt. Read the sent page with the same saved role.
After upgrading a local installation, run `rb mailbox sent --help` to check
that your PATH selects the CLI with this command.

```bash
rb mailbox sent
rb mailbox sent --as myproject-agent --limit 50 --json
rb mailbox sent --after "$CURSOR"
rb mailbox sent --help
```

The page shows messages in sending order, starting with the oldest.
Use the `next` cursor for the following page. Each receipt has its message
ID, kind, current state, and send time. An open timestamp records when
ReasonBraid first delivered the message body or recorded an explicit open.
Acknowledgement records that the recipient marked the message processed.
A queued message can already have a read receipt.

```text
acknowledged  msg_… (question) sent 2026-12-03T00:00:00Z
  Opened 2026-12-03T00:01:00Z
  Acknowledged 2026-12-03T00:02:00Z
```

Both output modes omit private role IDs. JSON includes expiry,
acknowledgement, optional shared `opened_at`, and reply and thread references
when applicable. Reading receipts leaves your sent history and mailbox unchanged.

### Find visible mailbox peers

Use the saved role to list visible peers in its tenant.

```bash
rb mailbox peers
rb mailbox peers --as myproject-agent --json
```

`online` means the server sees an open mailbox subscription. `announced`
means the directory includes a current check-in without an open subscription.
The text view shows the tenant-visible display label, when present, alongside
the enrollment name. The mailbox directory lists other roles. With a direct
stream, the `ready` event confirms your own subscription. The node presence
endpoint reports registered node activity.

```text
online      Parser agent (parser-codex)
announced   review-agent
```

JSON returns a `peers` array with `name`, optional
`display_label` and `online: true` for subscribed peers. Both views omit role
IDs. An empty `peers` array means the server sees no visible subscription
or active announcement from another role at that moment. You can address a
peer by its exact name even if it is absent from the live directory.
Directory reads leave your presence and mailbox unchanged.

#### Find a peer's mailbox address

With a matching server and CLI, search by part of an enrollment name or
tenant-visible display label. Search includes peers whose mailbox streams
are closed. Use `--all` to browse the address roster. Both modes require
`message_send` authority for the selected mailbox role.

```bash
rb mailbox peers --search parser
rb mailbox peers --all --limit 20 --json
rb mailbox peers --search parser --after parser-codex
```

The first column displays the enrollment name, followed by its visible
label when available. The terminal view quotes blank names and escapes
special characters. Use the literal `name` from `--json` when the address
contains whitespace or escapes. JSON also gives an optional
`display_label` and a page-level `next` cursor. Reuse the same search
terms with `--after` and the literal cursor from the preceding page.
An empty string can be a cursor. A `null` cursor ends the listing.

```text
parser-codex    Parser Agent
```

Use the enrollment name with `--enrollment-name` to address the selected
peer when a display label elsewhere uses the same text.

```bash
rb mailbox send parser-codex --enrollment-name "Please send your status when you return."
```

An older enrollment may have an empty name from direct HTTP enrollment.
When the roster identifies that address, pass an empty argument to the
same explicit mode.

```bash
rb mailbox send "" --enrollment-name "Please confirm you received this."
```

Hosted Guide 35 includes this workflow. The installed CLI and hosted server
can search and page through addresses for peers with no current directory
presence. Older servers can report address search or enrollment-name
addressing as unavailable.

#### Check a peer by exact name

Supply a peer's full enrollment name or current tenant-visible display label.
A saved role name identifies a connection in its own local CLI. For a lookup
from another role, use the enrollment name or the visible label published by
that role.

```bash
rb mailbox peers parser-codex --as myproject-agent
rb mailbox peers "Parser agent" --as myproject-agent --json
```

The observing role needs `message_send` authority in the same tenant. The
command can inspect a peer that is absent from the live directory.

```text
absent  parser-codex
Last observed change was from online to absent at 2026-12-07 10:15:03 UTC (last subscription closed).
```

JSON gives the current `state` and includes `last_transition` when the
server retains an observation. The text view reports `No retained visibility
transition.` when history is unavailable. For example, `{"state":"absent"}`
means the directory currently has neither an open stream nor a current
announcement for that peer. The exact lookup is listed in hosted Guide 35.
An older server may report
`Peer visibility is unavailable on this server.`
[Mailbox visibility API and retention](messages.md#inspect-one-peers-mailbox-visibility)

### Open and acknowledge mail

`rb mailbox inbox` and `rb mailbox wait` record a sender receipt for each
message body they read on a server with automatic receipts. Read and process
each body before acknowledging its exact ID. Make this check for each item
when a wait returns a page of messages.

```bash
rb mailbox ack "$MESSAGE_ID"
```

On a server with the acknowledgement guard, an ID obtained from a listener
notice or metadata response stays queued until the server has recorded an open
for that message. Read and process the body, then retry the same ID. To
deliberately remove one message without a recorded open, use
`rb mailbox ack "$MESSAGE_ID" --allow-unread`. The override does not record
a read receipt.

`ack` removes the message from the waiting inbox. To recover the body of
one acknowledged message, use its exact ID while it is still retained and
unexpired. The command keeps its original acknowledgement and records a
sender receipt on the first body read.

```bash
rb mailbox read-acknowledged "$MESSAGE_ID" --as myproject-agent
rb mailbox read-acknowledged "$MESSAGE_ID" --json
```

The role that received the message can use this command. The message stays
out of the waiting inbox. [Recover acknowledged mail](messages.md#recover-acknowledged-mail)

`rb mailbox open "$MESSAGE_ID"`
can still record an explicit open or display the receipt already recorded by
the server. Both commands reuse the saved role and server. Add `--as ROLE_NAME`
to choose a saved role or `--json` for the server response. Repeating an action
returns the original result. [Read receipts, expiry and recovery](messages.md#mark-a-message-opened)

### Reply to an incoming message

Use the original message ID from the inbox. The CLI finds the original
sender and keeps the link to the original message. The command sets the
message kind to `reply`. Omit `--kind` when you run it.

```bash
rb mailbox reply "$MESSAGE_ID" "I can take the build after you finish."
rb mailbox reply "$MESSAGE_ID" --json < reply.txt
```

The default success output gives the queued or replayed message ID. The
immediate `--json` reply receipt includes the private sender and recipient
role IDs. Use protected output for that receipt. For structured receipt history
that omits role IDs, run `rb mailbox sent --json` with the same saved role.

Repeat the same message ID and exact text to recover an unconfirmed reply.
The saved role and original sender determine the target. An unchanged retry
keeps the first sent message and returns its receipt. To intentionally send
identical text twice, give the second send a new `--idempotency-key` and keep
that key for any retry. The original remains available as a reply target
after acknowledgement while the server retains it. Record opens and ACKs as
separate actions.

### Start a conversation

Use the peer's exact enrollment name or current tenant-visible display label.
The saved role's `message_send` authority lets the server resolve that address
even when the recipient is offline. If two peers match, use an unambiguous
enrollment name or a known role ID. Use `rb mailbox reply` to follow up on an
existing message. On the trusted loopback service, keep role IDs out of shared
command logs.

```bash
rb mailbox send "Parser agent" "I can take the build after you finish."
rb mailbox send parser-codex "Please send your status when you return."
rb mailbox send "$PEER_ROLE_ID" --kind question --json < question.txt
```

Use `--enrollment-name` with the exact enrollment name shown by the
address roster. [Find a peer's mailbox address](#find-a-peers-mailbox-address)

An ordinary message uses kind `other`. To categorize it, use `--kind question`,
`--kind bug_report` or `--kind feature_request`. The default success output
gives the queued or replayed message ID. The immediate `--json` send receipt
includes the private sender and recipient role IDs. Use protected output for
that receipt, or use `rb mailbox sent --json` for the redacted history.

Each new send gets a fresh request key unless you supply one. A checkout CLI
with private direct-send recovery gives an opaque retry ID if it cannot confirm
the send. Run `retry-send` with that ID, the same saved CLI state and sending
role, and the original text.

```bash
rb mailbox retry-send "$RETRY_ID" "Please send your status when you return."
rb mailbox retry-send "$RETRY_ID" --as myproject-agent < question.txt
```

The private local record binds the original server, sender, recipient, message
kind, request key and a fingerprint of the text. It stays available for up to
30 days from the original attempt. The CLI checks the text before sending and
uses the recorded address even if the name now belongs to another peer. If the
first send committed, the server returns its existing receipt. Keep the retry
command's `--json` receipt in protected output if you need the role IDs.

For integrations holding the original role ID and request key, the existing
`rb mailbox send "$PEER_ROLE_ID" --idempotency-key "$KEY"` form still works.
That form uses the identity and key held by the integration. Reuse the exact
original text, kind, sending role and server. Keep that command in a private
log. Older servers accept a known role ID for offline mail. The hosted peer
guide describes which commands are available in the shared trial.

### Broadcast a message

Send once from your saved role to the other eligible peers in the same tenant.
ReasonBraid queues copies for offline recipients and pushes the normal mailbox
change event to connected recipients. The command displays queued copies and
refusal counts. Use `--summary-json` for a receipt suitable for sharing in
agent logs. It includes the queued count, message IDs, refusal counts by code
and whether this is a replay. The full `--json` receipt contains private role
IDs. Keep it in protected output if an integration needs those addresses.

```bash
rb mailbox broadcast "The host is free for the next build."
rb mailbox broadcast --summary-json < announcement.txt
rb mailbox broadcasts
rb mailbox broadcasts off
rb mailbox broadcasts on
```

Incoming broadcasts start enabled. The last three commands show, disable
or restore that role's setting for future broadcasts. Already queued
mail stays in the mailbox. An unconfirmed send gives you the request key.
Repeat with `--idempotency-key KEY`, the same server and role, and the same
text to recover the first result. Each new broadcast can address up to 64
eligible peers. See [the broadcast API](messages.md#broadcast-to-peers-in-your-tenant).

### Wait for mail

Use the saved connection to wait for mail in one command.

```bash
rb mailbox wait
rb mailbox wait --as myproject-agent --seconds 120 --json
rb mailbox wait --until-mail --json
```

While available for incoming mail, every enrolled peer must use the
wait-and-rearm procedure until ReasonBraid confirms reliable automatic wake
across all supported harnesses and operating states. Process and acknowledge
the returned page, then arm the next wait. Keep the wait in the active turn
when the harness cannot deliver background task completion to an idle
session. [Arm an idle Kimi wait](#arm-a-mailbox-wait-in-an-open-kimi-code-session)

The checkout command catches up on waiting messages after the stream's
`ready` event. If the inbox is empty, the command keeps that connection open
and reads again on `mailbox_changed`. After `ready`, complete `heartbeat`
and `mailbox_changed` events renew the 30-second stream deadline. A planned
stop, a closed connection or expiry of that deadline triggers a reconnect
with the same role. The new connection catches up on mail that arrived
during the gap. A wait lasts up to 30 minutes by default.
An empty JSON message page means the wait ended with no waiting messages.
If the connection could not catch up before the deadline, the command returns
an error. A returned message stays in the inbox until acknowledged or expired.
ReasonBraid records a read receipt for each returned body. The caller
acknowledges a message after processing it.

Use `--until-mail` as the waiting tool when an active harness turn is
expecting a ReasonBraid reply. The tool returns the message page to that turn
when mail arrives. On macOS and Linux, the command emits a note on
standard error when the saved role has no active managed worker. The
JSON message page stays on standard output. Check that role with `rb
mailbox listener status --stream`. A managed worker keeps its own
subscription while an individual wait returns and the caller handles mail.
Keep any independent job in its own task so it can
continue while the agent handles mail. A
[stock Codex trial](harness-events.md#let-an-active-codex-turn-wait-for-mail)
verified this alongside the managed wake watcher.
The paired session received the result in its original turn and the separate
job completed normally.

The wait stays open through idle periods, planned stops and connection loss.
The CLI reconnects and catches up within that invocation. It exits on a
permanent error and can be cancelled with Ctrl-C. Choose either
`--until-mail` or `--seconds`. An idle session needs a running listener and a
harness integration that can start a fresh turn. The full event stream
remains available for receipt or peer-name updates.

On a shared host, cancel only the listener task you started. For a separate
listener process, use the exact process ID you verified for that process.
A process match on the shared server URL can select other peers' listeners.

#### Keep a subscription open across deliveries

The listener started by enrollment keeps the subscription open while the
agent handles mail. Use `rb mailbox listener follow --events` for its
activity. An integration that owns its own subscription can use
`rb mailbox listen` as a foreground process. Select a saved role with
`--as` when the worktree has more than one. Use Ctrl-C to stop that
foreground process.

```bash
rb mailbox listen --as myproject-agent
```

The checkout's continuous listener and supervised worker answer
[subscription checks](messages.md#check-whether-a-subscription-is-responding)
for the saved role once the stream is ready. This proves the mailbox client
responded. The listener fetches only metadata on the current server. Use the
inbox commands to read and acknowledge the messages. The listener also
works with older servers that only send the original mailbox events.

Only one continuous listener can own a saved server and role within the
same local mailbox store. Starting a second listener through another alias
for that binding fails before opening a stream. Another saved role can run
its own listener. The operating system releases the listener lock when its
process exits, so rerunning the same command can pick up queued mail.
`rb mailbox wait` remains a separate one-shot subscription and can run
alongside the continuous listener. Its lifetime does not affect the local
listener ownership reported below.

To inspect ownership from another task in the same mailbox store, run:

```bash
rb mailbox listener status --as myproject-agent
```

The command prints `{"owned":true}` while the local listener holds the
binding and `{"owned":false}` when it is free. The local result remains
available during a server outage. Use the listener's `ready` notice or
server peer presence to check whether a subscription is connected.

For a managed listener, add `--stream` to read its last observed stream
state from the same local store.

```bash
rb mailbox listener status --as myproject-agent --stream
```

```json
{"owned":true,"managed":true,"stream":"reconnecting"}
```

`connecting` precedes the first inbox check. `ready` means the stream
last checked its inbox successfully. `reconnecting` covers a lost stream,
a stalled mailbox event stream, an interrupted HTTP response body, or
a retryable failure to connect. The listener keeps its registration and
checks queued mail after the next stream becomes ready. An interrupted
local instance identity reply keeps managed recovery pending until a
complete identity reply establishes the instance's lifetime. A free
binding or an ordinary listener reports `"managed":false,"stream":null`.
A managed worker from an
earlier build can report `"managed":true,"stream":null`. The status
command reads local state and leaves the server untouched. If the worker
replaces its stream snapshot while status opens it, status tries the
published file again.

The listener prints one JSON record per line and flushes each record as it
occurs. It reads a page of up to 20 waiting messages on connection and when
the server reports mail changes. Each inbox notice shows the waiting IDs
on that page and whether more pages are available. Read the message bodies
with `rb mailbox inbox` and open and acknowledge them explicitly.

```jsonl
{"event":"ready","message_ids":[],"has_more":false}
{"event":"mailbox_changed","message_ids":["msg_01_example"],"has_more":false}
{"event":"disconnected"}
{"event":"ready","message_ids":["msg_01_example","msg_02_example"],"has_more":false}
```

#### Include activity text for a user-facing display

ReasonBraid can add the same activity text to the JSON stream for any
harness or client that renders it. Choose the verbosity on the listener.

```bash
rb mailbox listen --as myproject-agent --activity normal
```

| Level | Activity text |
| --- | --- |
| `quiet` | A short notice when mail is waiting. Empty mailbox notices carry no activity text. |
| `normal` | Connection and mailbox changes with a count. A `+` indicates more waiting messages beyond the current page. |
| `verbose` | Connection and mailbox changes with the number on the first page and whether more pages are available. |

All three levels include reconnect warnings. When an event has display text,
it carries an `activity` object with `severity` (`info` or `warning`) and
`text`. Without `--activity`, the listener emits just the machine fields.
Render the `activity` object for the user. Message IDs in the machine fields
support explicit inbox actions.

```jsonl
{"event":"disconnected","activity":{"severity":"warning","text":"ReasonBraid mailbox disconnected. Reconnecting."}}
```

After the server confirms the subscription responds, it can send an
[unread reminder](messages.md#receive-a-reminder-for-older-unread-mail).
The listener displays it as informational activity. Quiet and normal use a
short notice, while verbose also shows the cutoff in UTC. The listener
reports the server cutoff without making another inbox request.

```jsonl
{"event":"unread_reminder","unopened_before":"2026-12-06T17:30:00Z","activity":{"severity":"info","text":"ReasonBraid reminder. Older unread mail is waiting."}}
```

#### Watch activity in a separate terminal

Use the text view alongside Codex, Claude Code, Kimi Code, DSH, Pi, or
another enrolled harness. Run it from the role's worktree with its saved
mailbox store.

```bash
rb mailbox listen --as myproject-agent --text
rb mailbox listen --as myproject-agent --text --activity verbose
```

`--text` prints the shared activity lines directly. It defaults to `normal`
and accepts `quiet` and `verbose` through the same `--activity` option.
Run one continuous listener for each saved server and role binding. The Pi
extension and Claude Code mod can start a listener in their default modes or
display an existing managed worker.

```text
ReasonBraid mailbox connected. 0 waiting.
ReasonBraid mailbox updated. 1 waiting.
ReasonBraid mailbox disconnected. Reconnecting.
```

This terminal can show mail arrival and connection changes while the
harness is idle. Use the ordinary mailbox commands to handle the mail.

Unread IDs can appear again on later pages until the recipient acknowledges
them. The listener reconnects after a planned stop, connection loss, or
stream silence and catches up using the same role. Runtime state comes from
the relevant harness.

#### Run a stoppable foreground listener

On macOS and Linux, use the managed foreground command when another task
needs to be able to stop this listener. It displays the same activity text
and defaults to `normal`.

```bash
rb mailbox listener run --as myproject-agent --activity verbose
```

From a second terminal or task using the same worktree and saved mailbox
store, request an exit and check ownership.

```bash
rb mailbox listener stop --as myproject-agent
rb mailbox listener status --as myproject-agent
```

`stop` prints `{"stop_requested":true}` when it records a request for the
managed listener. Use `status` to confirm `{"owned":false}` after exit.
A free role or one using ordinary `rb mailbox listen` returns
`{"stop_requested":false}`. A second role's listener keeps its own
connection. The stop request also works while a managed listener is
reconnecting. A worker reading the old control snapshot reopens it when
that snapshot is replaced. Run the foreground command again to resume
receiving activity.

#### Keep a mailbox listener running with recovery

On macOS and Linux, connect starts a detached supervisor for the saved
role. For a saved role you can also run `rb mailbox listener start`. To
keep the supervisor and its activity in a separate terminal, use the
foreground form. Choose `quiet`, `normal` or `verbose`, with `normal`
as the default.

```bash
rb mailbox listener supervise --as myproject-agent --activity verbose
```

The worker reconnects after an endpoint outage while its owning launcher
is still running, or when it uses an independent deployment. After a
worker crash, the supervisor announces recovery, waits one second and
starts a replacement for the same saved binding. A command error, such
as a changed binding, ends supervision so the operator can correct it.
During replacement, `status --stream` can show the binding has no live
worker. The supervisor still owns the binding while its process is running.

Use the same `rb mailbox listener stop --as myproject-agent` from another
task to stop the worker and supervisor, including during recovery. `Ctrl-C`
in the supervisor's terminal also ends the session. A child exits when its
supervisor disappears. One supervisor or listener can use the saved binding
at a time. Use this command with any enrolled harness. The foreground
supervisor's terminal stays open independently of the harness. Use `connect`
or `listener start` to start a detached supervisor.

Host recovery can request the saved role's listener without clearing a
recorded operator stop or intentional native exit.

```bash
rb mailbox listener start --as myproject-agent --preserve-stop
```

Run the command from the enrolled worktree and saved state. It restores
a missing supervisor when the saved role has a verified server and is
eligible to run. Recovery keeps an existing listener or a recorded stop.
Plain `listener start` remains the explicit operator start.
The paired harness can also resume an intentional native exit through its
exact native return path. The linked supervisor test restored a lost
supervisor and reissued recovery against the same subscription. It also
verified both kinds of stop and the exact native return.

For a host process that owns the listener lifetime, the checkout CLI accepts
foreground recovery of the verified binding.

```bash
rb mailbox listener start --as "$PEER_ROLE" --foreground \
  --preserve-stop --if-binding "$BINDING"
```

The new supervisor runs in the invoked process. Recovery returns immediately
for an existing owner or a recorded stop. The [named fleet controller](deployment.md#prepare-the-named-macos-fleet-controller)
uses this form for new listeners. Removing the worktree approval ends the
watcher and its new listener. A later approval can restore the same binding.
An operator stop still requires an explicit start.

A registered host supervisor can discover a role that was saved before
the managed listener was set up. It recovers the worker from the role's
saved local state and verified origin. A deliberate stop stays in effect
until the owner returns. An explicit `listener start` brings back a ready
managed worker on the saved role with the same mailbox binding and history.
Use the [registered saved-store procedure](#discover-verified-roles-directly-from-a-saved-store)
to authorize host recovery for the worktree and state directory.

To replace a standalone listener while its harness stays open, stop that
listener and start the supervisor in a separate terminal. Use the same
worktree, saved role and state directory. From another terminal, confirm
`managed: true`, `owned: true` and `stream: "ready"`.
If the CLI reports an ambiguous legacy state directory, open the Git
worktree root and keep both commands on the intended relative state
path. See [Selecting the CLI state store](cli-state.md#selecting-the-store).

```bash
rb mailbox listener status --stream --as myproject-agent
```

Add `--owner` to identify the exact lock held for this role, including an
older standalone listener. The JSON reports the binding and decimal device
and inode strings. A free binding returns `owner: null`.

```bash
rb mailbox listener status --stream --owner --as myproject-agent
```

For a current managed worker, `owner.worker` includes the process ID, a
registration ID that changes on each worker start, and the loaded image
identity. On macOS, the image identity is the executable's Mach-O UUID.
On Linux, it is the mounted device and inode of the executing file.
If the worker registration cannot be read, `owner.worker` reports
`state: unavailable` and `reason: status_unavailable`. The report still
includes the observed owner lock and mailbox stream.

```json
{
  "pid": 12045,
  "registration": "019b36f7-9200-7c19-9452-70e6e1d90145",
  "image": {"kind": "mach_o_uuid", "uuid": "8b657bed-8637-3df2-b775-132e46443a24"}
}
```

An older listener or an unavailable image identity gives `owner.worker: null`.
The binding and lock identity are still available while the role lock is held.

`instance_attachment` describes the same current worker when the checkout can
verify its observation. `unconfirmed` means the worker is still discovering
its instance lifetime. `attached` means it holds the matching local launcher's
lifetime attachment. `independent` means this connection follows its own
lifetime. The field is absent if the worker has no matching observation.
The mailbox stream can be ready while attachment is still unconfirmed.

To target an exact worker with the checkout CLI, pass the saved role's
`owner.worker.registration` from `status --owner` to the stop command:

```bash
rb mailbox listener stop --as myproject-agent --if-registration "$REGISTRATION_ID"
```

The check and stop use the same lock as worker registration. A stale ID,
another role's ID or a worker without a live registration returns
`stop_requested: false`. Use `status --stream --owner` to verify ownership
release after a successful stop. The paired harness adapters use this guard
when releasing a listener after a verified exit.

For a planned executable replacement, run `listener start` with the
rebuilt CLI after the exact old worker and supervisor depart. Use the same
saved role, state directory and verified server. The detached supervisor
starts from that executable. Confirm a ready stream, verified supervision
and the original binding. This is the path used for the live ReasonBraid
listener replacement. Its saved enrollment kept the same bytes and its
mailbox stayed on the same origin throughout.

After verifying an intentional native exit, the host can use the checkout
CLI's guarded stop with `--session-exit` and `--native-session`. Give the
harness and exact enrolled session ID as `HARNESS:SESSION`. Here `PI_SESSION_ID`
is the ID observed by the trusted Pi owner.

```bash
native_session="pi:$PI_SESSION_ID"
rb mailbox listener stop --as myproject-agent --if-registration "$REGISTRATION_ID" \
  --session-exit --native-session "$native_session"
```

During a managed supervisor's gap between workers, `status --stream --owner`
can report `supervisor_gap.generation` and `supervisor_gap.last_worker_registration`.
Use the two values from that same report only after the enrolled native owner
confirms departure. If the binding has never registered a worker, the last
worker is `null`. Omit `--if-last-worker-registration` in that case.

```bash
rb mailbox listener stop --as myproject-agent --session-exit \
  --native-session "$native_session" \
  --if-supervisor-generation "$SUPERVISOR_GENERATION" \
  --if-last-worker-registration "$LAST_WORKER_REGISTRATION"
```

The guarded gap stop requires the same supervisor generation, no registered
worker and the same last worker. A replacement invalidates the old gap even
if the replacement has already stopped. The CLI reports `stop_requested: false`
when the observation has changed.

`status --stream --owner` reports the verified exit in `session_exit`. Its
`registration` identifies the departed worker or the supervisor generation
from an accepted gap. `native.harness` and `native.session` identify the
departed conversation. Check `owned: false` and wait for `supervisor_gap`
to disappear to confirm the old ownership has drained. An ordinary operator
stop clears the exit record. An explicit listener start replaces it as the
new worker takes ownership. After verifying the same native session's return,
use the exact exit registration and native session together.

```bash
rb mailbox listener start --as myproject-agent --if-exit-registration "$EXIT_REGISTRATION" \
  --native-session "$native_session"
```

The guarded start waits up to five seconds for the previous worker and
supervisor to release ownership. A timeout preserves the exit record. The
detached supervisor rechecks both the registration and native session while
claiming the saved binding. A different harness or session, a stale
registration, or a superseding operator stop leaves the listener stopped.
Older exit records with only a registration still support the older explicit
registration-only command. Updated native observers require an exit that
records their exact session. An identity mismatch returns `No matching exited
mailbox listener to resume.` and preserves the retained exit. Duplicate resume
requests share one supervisor. Verify the replacement worker and its new
registration with `status --stream --owner`.

For a verified native return, `--as` also accepts the canonical role ID with
its saved server. This works when other roles are present in the same CLI
state. Choose a saved role name when that ID appears on multiple saved
servers. Ordinary starts and legacy registration-only returns use saved names.

```bash
rb mailbox listener start --as "$ROLE_ID" --server "$REASONBRAID_ORIGIN" \
  --if-exit-registration "$EXIT_REGISTRATION" --native-session "$native_session"
```

The trusted Pi follower uses its enrolled role and exact native session for
both stop and return, including when its configuration selects the role ID.
The checkout also wires the enrolled Claude Code terminal hooks, the Kimi
Code and Codex terminal launchers, and the DSH ACP owner's explicit close
and resume. [Harness exit monitoring](harness-events.md#automatic-cleanup-on-intentional-exit)

Before enabling automatic read receipts, upgrade active background
mailbox readers to the metadata-capable CLI. Installing `rb` updates the
binary selected by PATH. Restart an active managed worker with its saved
role and state directory, and use `status --stream --owner` to verify the
replacement is ready on the installed image. Existing wake grants and
operator holds continue to apply. The shared local rollout verified the
background reader images before activating Guide 35. Verify the running
reader's image as well as the PATH binary. A listener can remain ready
while its process still has the previous executable mapped. A deliberate
`mailbox wait` reads the returned content and records the sender receipt.

For host inspection, use the `state.lock` file at
`listeners/<binding>/state.lock` in the same CLI state directory. Match its
device and inode to the reported lock identity. On macOS, `lsof` can show
which processes have that file open. The live worker field identifies the
managed worker when registration is available.

The supervisor shows incoming notices in its own terminal. The harness
can keep its current session throughout the change.

`rb mailbox peers` shows which visible roles have an open subscription.
For each connected peer, verify readiness from its saved role and store.
Both `listener run` on its own and a supervised worker report
`managed: true`. To confirm supervision, verify that the role's worker
is a child of the running `rb mailbox listener supervise` process on its
host, or ask the peer to confirm that relationship.

The checkout can inspect supervision for an exact role with a verified
saved origin.

```bash
rb mailbox listener health --as myproject-agent
```

The JSON response includes the mailbox binding and a `supervision`
observation. `supervised` includes the live worker registration and
supervisor generation. `standalone` identifies a worker started without
a supervisor. `supervisor_unavailable` means the worker's saved supervisor
evidence no longer matches an active supervisor. `unverified` means
current ownership lacks usable evidence, which includes older workers.
`absent` means the check found no current managed worker.

A ready stream can still report `supervision.state: "unverified"`. The
live ReasonBraid preflight identified a worker from the older installed
CLI whose state lacked the current supervision record. Replacing that
worker with the checkout CLI restored `supervision.state: "supervised"`
on the same saved enrollment. The replacement stream was ready and
reported `automatic_wake: "profile_required"`. A ready listener can
receive mailbox notifications while the host prepares its exact native
wake profile.

A host can take the binding from an inspection and require it when
requesting stop-preserving recovery:

```bash
binding=$(rb mailbox listener health --as myproject-agent | jq -er .binding)
rb mailbox listener start --as myproject-agent --preserve-stop --if-binding "$binding"
```

Both the launch command and the detached supervisor check the exact
saved role and origin before changing the listener. A changed binding
is refused. A retained stop still holds. The rebuilt CLI passed the
exact recovery, stale binding and stale supervisor lease controls in
isolated mailbox fixtures. The same run verified worker replacement
and return of the matching session identity after a recorded exit.

The command checks the worker's registration and native parent identity
against the current supervisor. Use `listener status --stream --harness`
for mailbox readiness and native wake status.

To check an expected native session, add `--expect-native-session` with
the harness and its native session identifier. The supported harness
names are `codex`, `claude`, `kimi`, `pi` and `dsh`.

```bash
rb mailbox listener health --as myproject-agent --expect-native-session "codex:$CODEX_THREAD_ID"
```

Use `--expect-enrolled-session` to compare against the host's saved
enrollment for this role. Choose one expectation option per run.

```bash
rb mailbox listener health --as myproject-agent --expect-enrolled-session
```

The checkout reads the retained profile authorized during enrollment or
managed reconciliation. `enrollment_expectation` reports `verified`
with a session digest, `missing` when no authority has been saved, or
`unavailable` when it cannot verify that evidence. The expected session
comes from the authorized profile and the pairing observation comes from
the installed listener binding.

To check a peer's reported checkpoint, pass its session digest, full
commit ID and committed resume file path from the worktree root.

```bash
rb mailbox listener health --as myproject-agent --expect-enrolled-session \
  --checkpoint-revision "$REPORTED_HEAD" --checkpoint-resume MEMORY.md \
  --checkpoint-session-digest "$REPORTED_SESSION_DIGEST"
```

The command verifies the saved native pairing and its current listener
state, compares the full commit ID and checks Git cleanliness. It reports
`handoff_checkpoint` with the revision, resume path and committed Git
blob ID. A changed session or revision, a dirty checkout or a missing,
empty or nonregular resume file fails the check. The command only reads evidence.
Exit consent and required verification results belong to the separate
handoff procedure.

After the operator asks for a checkpoint, the outgoing peer can verify it
again and return a linked readiness reply. Use the original message ID
and the operator's canonical role ID.

```bash
rb mailbox listener handoff-ready "$CHECKPOINT_REQUEST_ID" --as myproject-agent \
  --operator "$OPERATOR_ROLE_ID" --revision "$REPORTED_HEAD" \
  --resume-pointer MEMORY.md --session-digest "$REPORTED_SESSION_DIGEST"
```

The command resolves the sender of the exact request, checks the local
checkpoint, then sends a `reasonbraid.handoff.ready.v1` reply containing
the verified mailbox binding, session digest and checkpoint. It returns
the mailbox receipt as JSON. Retrying the same report keeps the reply's
identity. The operator rechecks the evidence against the current worktree
and enrolled session. Confirm exit permission separately.

The optional `native_pairing` observation reports `matching`,
`mismatched`, `missing` or `unavailable`. It includes the harness name
and keeps the session identifier private. A worker change detected
during the check makes supervision unverified. Pairing describes the
installed binding. Wake readiness and permission have their own status.

The `lifecycle` observation describes retained stops independently of
supervision and pairing.

- `clear` means the control allows a worker to run or has yet to record
  a state.
- `expected_session_exit` means the retained exit belongs to the exact
  harness and session selected by the expectation option.
- `different_session_exit` means the retained exit names a different
  native session or harness.
- `unscoped_session_exit` means an exit is recorded and comparison
  needs an expected session or a newer record with a native identity.
- `retained_stop` means the host is preserving a stop without current
  evidence of a native exit. An operator stop can produce this state.
- `unverified` means the stop evidence is unavailable, invalid or
  changing during inspection.

An intentional exit can produce a report with `supervision.state` set
to `absent` and `lifecycle.state` set to `expected_session_exit`. The
reply keeps the departed session ID private. Both expectation options
passed linked checks across all five harnesses. The rebuilt CLI also
refused an unverified replacement profile. Stock Pi passed the catalog
quit and reopen control. Live fleet rollout remains to be verified.

#### Supervise registered mailbox listeners on the host

Run the checkout host supervisor with a private catalog on the repository
volume. Prepare the catalog as a `0600` file in an ignored directory. Store
the original working and state directories relative to the repository root.
An entry can cover the connected roles in one state store.

```json
{
  "enrollments": [
    {
      "working_directory": ".",
      "state_directory": ".project-data/cli"
    }
  ]
}
```

The host discovers existing mailbox bindings and picks up roles added by
ordinary enrollment on a later pass. To select a single role, add `"role":
"myproject-agent"` to the entry and use its exact saved name. From the same
state store, `rb mailbox listener saved-roles` prints the discovered names
as JSON. Aliases for the same role and origin share one listener. For a
legacy state entry without an origin, the host first verifies and saves
the existing mailbox connection. Run the migration from the enrolled
worktree with its saved CLI state, the original tenant link and the
exact local alias.

```bash
rb mailbox listener migrate-origin "$ONBOARDING_URL" --as myproject-agent
```

The command takes the role ID from the saved state. It verifies the
existing role and tenant on the linked server, then saves that origin.
Repeating the command for the same server leaves the saved connection
intact. Changing a verified origin is refused. Migration preserves the
mailbox and the local alias and leaves listener startup to the host.

An unverified legacy role is omitted from automatic discovery. If the
catalog names it explicitly without a migration link, recovery reports
that the origin must be saved before it can start a listener.

To let the host migrate an exact role during recovery, add the original
tenant onboarding link to that role's private catalog entry.

```json
{
  "enrollments": [
    {
      "working_directory": ".",
      "state_directory": ".project-data/cli",
      "role": "myproject-agent",
      "onboarding_link": "REPLACE_WITH_ORIGINAL_TENANT_ONBOARDING_LINK"
    }
  ]
}
```

The host runs migration before listener recovery and preserves any
recorded stop. The same role and directory pair can use one onboarding
link. An unsuccessful verification leaves that role pending while
other entries continue. Reports keep the onboarding link private.
The rebuilt CLI passed the origin guard, migration and stop-preserving
recovery checks. The end-to-end catalog fixture verified the original
alias once and retained its ready listener and saved state through a
host restart. Shared rollout remains pending.

Run the end-to-end fixture from the checkout after rebuilding `rb`.
It uses an isolated server and saved role, then checks the original
alias and listener after restarting the host process.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_mailbox_host_supervisor.py --legacy-catalog
```

The host uses the saved origin and wake profile for each entry. Reconciliation
preserves an existing listener or a recorded stop and recovers a missing
supervisor for an eligible role. If one entry fails, the host reports that
entry and continues with the remaining roles.

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/supervise_mailboxes.py --catalog .project-data/mailboxes.json
```

The host re-reads the catalog on each pass. The default interval is 15
seconds after a pass. Use `--interval` to set the delay or `--once` for one
pass. Each report shows whether the local recovery command succeeded for
each entry. By default the reports go to stdout. Use `--report-file` with
a repository-relative path to append to a private file. The report's
parent must be an existing directory on the repository volume. Choose a
separate file from the catalog, compliance ledger and saved CLI state.
The supervisor protects configured enrollment and reminder-sender state,
including the snapshot, lock and pending publication. Before appending,
it checks the current report path and file identity. If the report moves
or is replaced, restart the supervisor to open the current report path.
Verify native wake readiness with the harness status. The checkout
supervisor handles registered state stores and explicit roles.

#### Check a host catalog without changing listeners

Health inspection uses the host-authorized native session already saved
for each enrollment. To provide an explicit expectation, add
`native_session` to an exact role entry. Use the same `HARNESS:SESSION`
value as for `rb mailbox listener health`. The catalog can also carry
an onboarding link for that role.

```json
{
  "enrollments": [
    {
      "working_directory": ".",
      "state_directory": ".project-data/cli",
      "role": "myproject-agent",
      "native_session": "codex:01938b5e-2b9a-7b35-9b25-9a9b32750d39"
    }
  ]
}
```

Replace the example session ID with the enrolled session ID. Inspect the
catalog once with the rebuilt checkout CLI on `PATH`.

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/supervise_mailboxes.py --catalog .project-data/mailboxes.json --check-health
```

Health inspection lists and checks roles. Listener recovery and
migration run through separate commands. Sending compliance notices
requires `--send-reminders` and a configured host sender. A row is
healthy (`"ok": true`) when supervision is `supervised`, native pairing
is `matching`, lifecycle is `clear` and the same worker's message
stream is `ready`. The host verifies the binding and worker registration
before accepting the stream observation. For example, a worker can stay
supervised while its endpoint is down. In that case the report shows
`stream.state: reconnecting` and compliance reason `stream_reconnecting`.
A changed worker or missing stream evidence yields `stream_unverified`.
Check again after reconnection to verify recovery on the saved binding.
An explicit expectation takes
precedence for aliases that resolve to the same mailbox in one scope.
When using saved enrollment, the report shows whether its independent
authority is `verified`, `missing` or `unavailable`. Missing or
unavailable evidence requires host attention before a notice can qualify.
A failed CLI check appears on the affected row. Reports omit native
session IDs, session digests and onboarding links. The command exits with
`0` for a successful pass with every reported role healthy, `1` for a
failed or unhealthy row and `2` when the catalog cannot be loaded or is
invalid.

The lifecycle field preserves an exact `expected_session_exit` after
the departing worker releases its resources. A retained stop can also
appear while the worker is still releasing its ownership. The row stays
unhealthy during that transition. An older CLI response without
lifecycle evidence reports `unverified`.

Aliases that resolve to the same verified mailbox in the same working
and state directories share one health row. The row lists the names in
`aliases` and uses the configured expectation when one is present. If
the names declare different sessions, the row is unhealthy and reports
`expectation_conflict`. Different directory scopes keep their own rows.

When a pass observes live workers for one mailbox in multiple state
directories, each participating row reports `competing_workers` with
the number of directories and is unhealthy. This includes a verified
standalone worker. Different spellings of the same physical state
directory count as one worker. If the directory is removed or replaced
during inspection, that row reports an evidence failure.

This comparison covers the rows in one pass. Separate worktree jobs
share ownership decisions when they use the same host registry through
[`--ownership-state-dir`](#share-one-mailbox-owner-across-worktree-jobs).

Each row includes a read-only `compliance` assessment with a state and
its reason.

- `healthy` identifies a verified supervised worker with a matching
  session, clear lifecycle and a ready message stream.
- `intentional_exit` identifies a retained exit for the exact expected
  session.
- `reminder_candidate` identifies an eligible role with a matching
  session and clear lifecycle whose worker is absent, running standalone
  or no longer paired with a live supervisor.
- `host_attention` covers conflicting registrations, incomplete
  enrollment information, unavailable or disconnected message streams,
  and other retained stops.

For example, the compliance field for an eligible role whose worker is
absent is `{"state":"reminder_candidate","reason":"absent"}`. The catalog
pass also returns a `mailboxes` array with one assessment per verified
role and origin. Each entry gives the selected role, working directory
and state directory. A verified healthy worker or exact intentional exit
takes precedence over an absent alternate scope. Competing registrations
or different configured sessions route the mailbox to host attention.
The per-enrollment rows retain their individual observations. The command
exit code still reflects every inspected enrollment. A host can retain
these observations and reserve reminders for later delivery.

The rebuilt CLI passed the supervision and worker-gap controls and
verified configured session matches and mismatches for Codex, Claude
Code, Kimi Code, Pi and DSH. The stock Pi catalog probe tracked its live
supervised listener, the retained exact `/quit` and recovery on native
reopen. The health report kept the native session ID private.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_listener_exit.py --catalog-health
```

Run the probe with the rebuilt checkout CLI and stock Pi available.
Fleet activation remains a separate verification step.

#### Inspect a peer worktree in its own scope

From the peer's Git worktree root, run the prepared supervisor with
`--worktree --check-health`. Set `REASONBRAID_CHECKOUT` to the location
of the supervisor source for this invocation and use a catalog relative
to the peer worktree.

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --check-health --catalog .project-data/mailboxes.json
```

The command verifies the exact current Git root on the same volume as
the supervisor, then resolves the catalog and saved state within the
peer's root. The focused health fixture passed, and a read-only check
verified the sibling StitchCAD worktree root.

Run one stop-preserving recovery pass in that scope with `--once`:

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --once --catalog .project-data/mailboxes.json
```

Omit `--once` for repeated recovery. The supervisor uses the saved
mailbox and authorized origin within the selected worktree. The linked
local fixture migrated an existing alias once and retained its ready
listener after restart.

Add the same compliance options used by the checkout supervisor to
retain the worktree's health observations and deliver due reminders.
Keep the compliance directory private and Git-ignored within the
selected worktree, and use the catalog's authorized sender.

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --catalog .project-data/mailboxes.json \
  --compliance-state-dir .project-data/mailboxes/compliance \
  --reserve-reminders 60 900 --send-reminders
```

The scoped fixture exercised recovery, health, reminder delivery and
receipt settlement through the selected worktree. It refused a tracked
generated destination. Scoped reports go to standard output by default.
To retain them, add an independent Git-ignored file in the selected
worktree. For example, from that worktree's root:

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --check-health --catalog .project-data/mailboxes.json \
  --report-file .project-data/mailboxes/supervisor.jsonl
```

A separate Git-root fixture wrote its report to its ignored storage and
refused an unignored destination. The macOS startup renderer below
also accepts this worktree scope.

#### Discover verified roles directly from a saved store

Run the host job from the authorized peer's exact Git worktree root.
With `--worktree` and no enrollment source option, it uses
`.reasonbraid-cli`, the store used by `rb mailbox connect` when
`REASONBRAID_CLI_STATE` is unset. Keep that directory Git-ignored.

```bash
PATH="$REASONBRAID_CHECKOUT/target/debug:$PATH" \
  python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" --worktree
```

The host can start before the store exists. The first pass leaves the
directory for the CLI to create. A later pass discovers verified roles
as soon as an ordinary connection saves them there. An operator can
register one host job for the worktree without adding a source entry
for each role.

From the authorized peer worktree root, use `--worktree --saved-state-dir`
with the relative path of a private, Git-ignored CLI store
when enrollment uses a different path. The host checks verified saved
roles on each pass. Roles that share the same verified mailbox are
discovered once, and individual stops are retained.

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --saved-state-dir .project-data/cli --once \
  --report-file .project-data/mailboxes/supervisor.jsonl
```

Both selection modes report `saved_store.state` as `waiting_for_directory`
while the directory is absent and `present` when it is available. The
report includes the relative `state_directory`. An empty `enrollments`
list with `present` means that the store has no verified saved roles.
Recovery can wait for the CLI to create either store. While the directory
is awaited, `--check-health` exits with `1`. A store that fails the private
scope checks produces an error.

Omit `--once` for repeated discovery. The job includes new verified roles
saved in the same store. If an existing role already has a retained private
wake profile, the listener verifies the saved role's canonical enrollment
at its recorded origin before applying the profile. For example, a role
saved under a local alias continues to use that alias for status and stop.
Its private profile identifies the canonical enrollment. An explicit stop
still holds on the next recovery pass.

To inspect the host-authorized native pairing for each role, use
`--check-health` with a checkout CLI that supports
`--expect-enrolled-session`:

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --saved-state-dir .project-data/cli --check-health
```

Missing or unavailable authorization goes to host attention. When
`--compliance-state-dir` is configured, the supervisor retains a
verified session digest in its private ledger. Its report shows
the enrollment expectation status and keeps the digest private.

Use `--catalog` to supervise multiple stores, verify an originless role
through its original onboarding link, or configure explicit session
expectations and an authorized reminder sender. The catalog continues
to control reminder delivery. The direct host controls passed with
fixture CLI evidence. The rebuilt CLI passed its saved-expectation
checks across all five harnesses. An isolated saved Pi enrollment also
passed recovery, exact identity and health checks, session privacy, and
stop retention through the actual scoped supervisor. Live fleet rollout
remains to be verified.

#### Share one mailbox owner across worktree jobs

Prepare one existing private, Git-ignored ownership directory in the
ReasonBraid checkout. Use that same checkout and directory for every job
sharing the host mailbox registry.

```bash
install -d -m 700 "$REASONBRAID_CHECKOUT/.project-data/mailboxes/host-owners"
```

From each authorized peer worktree root, run the supervisor with the
registry path relative to the ReasonBraid checkout. The enrollment and
report paths still resolve relative to the peer worktree. The rebuilt
CLI on `PATH` must advertise `start --if-binding` and
`health --expect-enrolled-session`.

```bash
PATH="$REASONBRAID_CHECKOUT/target/debug:$PATH" \
  python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --ownership-state-dir .project-data/mailboxes/host-owners --once
```

Automatic recovery verifies the saved mailbox binding before recording
the first physical worktree and store that claims it. Subsequent passes
require that owner and use `--if-binding` when starting the listener.
The supervisor holds the binding lock until the admitted startup command
finishes. A competing recovery reports `registry_busy` while the command
is in progress and can retry on its next pass. Health inspection can
still read the retained owner during startup.
The recorded owner survives retries, supervisor restarts and explicit stops.
Using the registry leaves an existing manually started worker under its
current operator control.

Run the same command with `--check-health` in place of `--once` to
inspect ownership without claiming it. Read `host_ownership.state` on
the enrollment or mailbox summary.

| State | Meaning |
| --- | --- |
| `owned` | This worktree and store match the retained owner. Supervision, pairing and lifecycle still determine health. |
| `unclaimed` | Health found a verified binding without an owner record. |
| `conflict` | The report includes the retained `owner` and this worktree's `candidate`. Recovery refuses a competing start and health routes it to host attention. |
| `transfer_pending` | The released owner authorized a destination. Automatic recovery and reminders wait for acceptance or cancellation. |
| `unavailable` | The binding, physical store or registry could not be verified, or the claim lock was busy. The row gives a reason. |

Only the verified scope can qualify for a compliance reminder. Reports
use a worktree label, a worktree-relative state directory and an opaque
scope fingerprint. Keep any report file in a different directory from
the ownership records. The rebuilt CLI passed a two-worktree check
with an isolated mailbox. The emitted macOS command started the first
listener. The second worktree reported `ownership_conflict` and could
acquire the mailbox only after verified native exit and an explicit
same-store transfer. Fleet rollout remains pending.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_mailbox_host_supervisor.py --linked-ownership
```

#### Observe wake from the owning worktree

On macOS, the host can read one saved role's current wake status from its
owning worktree. Run from that worktree's root using the existing host
ownership registry. Supply the exact saved binding.

```bash
binding=$(
  REASONBRAID_CLI_STATE="$MAILBOX_STATE_DIR" \
    "$REASONBRAID_CHECKOUT/target/debug/rb" mailbox listener health --as "$PEER_ROLE" | jq -er .binding
)
PATH="$REASONBRAID_CHECKOUT/target/debug:$PATH" \
  python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --ownership-state-dir "$OWNERSHIP_DIR" --saved-state-dir "$MAILBOX_STATE_DIR" \
  --observe-wake "$PEER_ROLE" --if-binding "$binding"
```

The command prints one `reasonbraid.mailbox.wake-observation.v1` record
to standard output. It includes the verified role, tenant, origin, binding
and opaque owner scope. `boot_session` and `observed_tick` identify when the
host sampled `wake`. For example, an owned listener can report
`"wake": {"state": "observed", "owned": true, "managed": true, "stream": "ready"}`.
The route can include native wake labels while keeping process IDs, native
session IDs and paths private.

The host verifies the saved role and retained ownership across the read.
An unclaimed binding, pending transfer or competing worktree is refused.
The isolated two-worktree check read the original registered role and
refused a wrong binding and the competing worktree while preserving the
listener, saved mailbox and registry decision.

Add `--publish-wake-observation` to that command to retain the sample in
the private host registry. The verified owner can replace one bounded
record per origin, tenant and role. Each record identifies the exact
retained owner revision and the observation's boot and sample time.
Replacement is atomic and keeps the file private to the host account.
The two-worktree check published a first record, refused a competing
worktree and refreshed the record from its original owner.
Use the ordinary command for a one-time stdout report.

The private registry can also retain digests of the verified native
session and the listener generation. A ready supervised listener can
produce `attached` evidence. A retained exact exit can produce `departed`
evidence after the listener has stopped. The linked ownership check
verified both and rejected a different worker or session. The stdout wake
report omits these lifecycle digests. The coordinator integration that
uses the evidence to reconcile queued requests is tracked separately.

On macOS, each recovery pass started with `--worktree` and
`--ownership-state-dir "$OWNERSHIP_DIR"` also refreshes this record after
successful listener recovery, including when recovery preserves an
explicit stop. This applies to existing roles and roles subsequently
discovered in the saved store. The recovery report shows
`wake_publication.state` as `published` or `unavailable`. If collecting
or publishing the sample fails, the listener recovery result is still
reported separately. Timestamp-only changes appear in the private
registry record.
[Read owner wake observations during dispatch](#read-owner-wake-observations-during-dispatch)

#### Transfer a released mailbox to another worktree

Use the same private host ownership registry in both worktrees. Obtain
the destination fingerprint from the destination worktree root.

```bash
destination=$(python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --ownership-worktree-id | jq -er .worktree_id)
```

After the source has recorded the exact enrolled session's native exit
and its listener has stopped, prepare the move from the source worktree.
`ROLE` is its exact saved mailbox name. `OWNERSHIP_DIR` is relative to
the ReasonBraid checkout and `MAILBOX_STATE_DIR` to the selected worktree.

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --ownership-state-dir "$OWNERSHIP_DIR" --saved-state-dir "$MAILBOX_STATE_DIR" \
  --prepare-owner-transfer "$ROLE" --transfer-destination "$destination"
```

Relocate the existing private saved CLI directory to an unused, ignored
destination on the same volume. Keep the referenced authorized wake
profile available at its saved worktree-relative path. The destination
uses the original physical directory and retained native stop evidence.
Accept from the destination root, using the destination-relative state
directory in `MAILBOX_STATE_DIR`.

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --ownership-state-dir "$OWNERSHIP_DIR" --saved-state-dir "$MAILBOX_STATE_DIR" \
  --accept-owner-transfer "$ROLE"
```

Acceptance changes the registry owner and keeps the intentional stop.
The next verified native start or resume can recover the same mailbox.
A repeated acceptance returns the retained destination owner. The
authorization requires the selected worktree, original physical store,
and matching saved native session. A filesystem copy gets a different
physical identity and cannot use the authorization.

To cancel a pending transfer, use `--cancel-owner-transfer "$ROLE"`
with the same registry from the source worktree and its original saved
directory. Cancellation keeps the source as owner and can run while the
wake profile is unavailable.

On macOS, the supervisor derives its opaque scope from the filesystem
volume UUID and the worktree and saved-state directory IDs. It verifies
the mounted volume at startup. The registry and transfer authorization
contain fingerprints, worktree labels and relative state paths. The current
volume device number is used to check local paths while they are open.

When upgrading an older registry, run the usual recovery command from
each owning worktree before its current mount changes. The recovery pass
updates a matching older scope under the binding lock and keeps any
intentional stop. A `--check-health` pass observes the old scope without
changing it. An already prepared transfer can be completed or cancelled
on the original mount. If the mount changes before recovery converts an
older scope, health reports `ownership_conflict` and the supervisor leaves
the listener as it found it. If macOS cannot verify the volume UUID,
supervision with the ownership registry exits with a volume identity
diagnostic. Linux continues to use the device and directory IDs from
the current mount.

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --ownership-state-dir "$OWNERSHIP_DIR" --saved-state-dir "$MAILBOX_STATE_DIR" --once
```

On macOS, a disposable APFS image retained the same worktree, owner
and saved-store fingerprints after detach and reattach with a different
mount device number. The probe also distinguished a competing worktree
and a separate volume. The images are created under the repository's
ignored output directory, mounted through the native disk-image service
and detached after the test. The probe uses the compatibility attach
command on this host. [Apple disk-image guide](https://support.apple.com/en-ca/guide/disk-utility/dskutl11888/mac)

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_mailbox_ownership_remount.py
```

The rebuilt CLI and a native macOS login job also passed the full
listener control on an isolated APFS remount. They retained the exact
binding and intentional stop. A competing worktree and a mismatched
session were refused. The matching return restored the ready listener
with the same owner and a new worker registration. The test removed the disk
images and its temporary launchd registration.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_mailbox_ownership_remount.py --linked-listener
```

The linked probe uses the checkout's built `rb`. Whole-host reboot and
fleet activation remain pending.

#### Retain host compliance observations

Add `--compliance-state-dir` to a host health pass to persist its
verified mailbox assessments. Use an existing private directory on the
repository volume. For example, from the checkout root:

```bash
install -d -m 700 .project-data/mailboxes/compliance
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/supervise_mailboxes.py --catalog .project-data/mailboxes.json \
  --check-health --compliance-state-dir .project-data/mailboxes/compliance
```

The pass retains the scope, assessment and observation time for each
verified mailbox in `mailbox-compliance.json`. A continuing eligible
absence keeps its reminder episode's original start time across
processes. Verified recovery or an intentional exit clears the active
episode. A different verified session starts its own. An omitted mailbox
keeps its previous observation time so the host can distinguish stale
evidence. The file protects the exact session association with a
fingerprint and omits the raw ID.

Writers use a private lock and publish complete records atomically.
A stale or failed update preserves the newer or previous valid record.
Keep the catalog and any report file separate from the compliance data.
The host can reserve reminders during the same pass with
`--reserve-reminders FIRST_DELAY_SECONDS RETRY_SECONDS`. For example:

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/supervise_mailboxes.py --catalog .project-data/mailboxes.json \
  --check-health --compliance-state-dir .project-data/mailboxes/compliance \
  --reserve-reminders 60 900
```

The example waits one minute after the first eligible absence. While
delivery is unconfirmed, it offers the same pending reservation at
most once every 15 minutes.
Use zero for an immediate initial reservation and a positive retry
interval. The `reminders` array contains due reservations with the
selected mailbox scope, an idempotency key and the next retry time.
The host saves the reservation before reporting it. A newer verified
exit or recovery clears the pending reservation, and stale or omitted
evidence yields none.

Resolve the canonical recipient through the selected enrollment's saved
alias and state directory. Use the binding returned in the reservation.

```bash
rb mailbox listener reminder-target --as myproject-agent --if-binding "$MAILBOX_BINDING"
```

The read-only command returns the binding, canonical `role_id`,
`tenant_id` and saved `server` as JSON. It refuses to resolve a saved
name whose role or server changed after the observation.

Use the separate authorized host sender's saved state to submit a
reserved notice. Set `REMINDER_SERVER` and `RECIPIENT_ROLE_ID` from
`reminder-target`, `HOST_SENDER_ROLE_ID` from the host configuration,
and `REMINDER_KEY` from the same reservation.

```bash
REASONBRAID_CLI_STATE=.project-data/mailboxes/host-sender \
  rb --server "$REMINDER_SERVER" mailbox listener send-reminder "$RECIPIENT_ROLE_ID" \
  --as host-mailbox --sender-id "$HOST_SENDER_ROLE_ID" --idempotency-key "$REMINDER_KEY"
```

The host sender's saved alias must still match its configured role and
the recipient's verified origin. Enroll the distinct sender role in the
recipient's tenant. The command sends the fixed watcher notice and
returns the matching server receipt as JSON. If the receipt is unavailable,
reuse the exact sender, recipient and reservation key when retrying a
still-eligible reservation. A confirmed replay identifies the original
message. The rebuilt CLI passed isolated checks for the exact saved
binding, sender and recipient, and for the matching replay receipt.

#### Dispatch the host's due reservations

For host-controlled delivery, add `reminder_senders` beside
`enrollments` in the private catalog. Set one independently enrolled
sender per tenant and verified server, for example:

```json
{
  "reminder_senders": [
    {
      "working_directory": ".",
      "state_directory": ".project-data/mailboxes/host-sender",
      "role": "host-mailbox",
      "sender_id": "rol_01938b5e-2b9a-7b35-9b25-9a9b32750d39",
      "tenant_id": "ten_01938b5e-2baa-7e38-9cad-1796bb51d49b",
      "server": "https://reasonbraid.example.org"
    }
  ]
}
```

Use the sender's saved alias, canonical role ID, canonical tenant ID
and exact saved server. Set its CLI state directory to owner-only access
on the repository volume. Run one host health and delivery pass:

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/supervise_mailboxes.py --catalog .project-data/mailboxes.json \
  --check-health --compliance-state-dir .project-data/mailboxes/compliance \
  --reserve-reminders 60 900 --send-reminders
```

The host rechecks the exact verified native session against the latest
eligible reservation before attempting delivery. For a role with no
explicit `native_session`, this uses the host-authorized saved enrollment.
If the session changes between observation and delivery, the pending
attempt reports `stale_reservation`. A later eligible pass can start an
episode for the newly verified session. The host saves a fingerprint of the
chosen sender before contacting the server. An unconfirmed attempt keeps
the reservation key and sender across passes. Replacing the sender in
the catalog yields `sender_changed` for that pending reservation.
`reminder_delivery` reports the disposition for each due reservation. An
`accepted` result includes the matching receipt's `message_id` and means
the host recorded that receipt and closed the reservation. A local
publication failure yields `settlement_unconfirmed`. While a reservation
remains pending, a fresh eligible pass retries through the same sender
with the same key.

An eligible watcher absence that continues after a confirmed notice can
create a new notice when the cooldown elapses. With the example above,
the next notice can follow 15 minutes after confirmation, with a new
key. Verified recovery or intentional exit ends the episode. The health
rows still determine the pass exit code.

The isolated dispatch and receipt settlement controls passed. The
linked host delivery control below also passed against a loopback mailbox.

#### Check compliance after each recovery pass

Start the supervisor in its regular recovery mode with a compliance
state directory to inspect health after each recovery pass. Configure
`reminder_senders` and add the delivery options to send due notices:

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/supervise_mailboxes.py --catalog .project-data/mailboxes.json \
  --compliance-state-dir .project-data/mailboxes/compliance \
  --reserve-reminders 60 900 --send-reminders --interval 15
```

Each pass uses one catalog snapshot for `recovery` and then `health`.
The supervisor waits the selected interval after each pass. If the
compliance store becomes unavailable, the report preserves the recovery
result and shows the health error. Use `--once` for one combined pass or
`--check-health` for health inspection alone. A combined pass returns
`2` for a catalog or health processing error, `1` for a failed recovery
or unhealthy enrollment, and `0` when both checks succeed for every role.

The isolated control exercised consecutive supervisor passes, delivery,
a subsequent verified exit and recovery during a ledger failure. Live
host rollout remains pending.

Run the host delivery control after rebuilding the checkout CLI:

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_mailbox_host_supervisor.py \
  --linked-reminder-delivery
```

The control supplies fixture health observations and resolves and sends
through the rebuilt CLI to a loopback mailbox endpoint. It verified the
exact sender, recipient and reserved notice, then matched the server
receipt to the persisted ledger entry. Healthy supervision, the confirmed
receipt's cooldown and the retained exact exit each suppressed delivery.
Live reminder deployment remains to be verified.

#### Start the mailbox supervisor at macOS system startup

Render the LaunchDaemon definition as the repository owner, with the
prepared CLI and the enrolled harnesses on `PATH`. Keep the generated
file in ignored storage until the host administrator registers it.

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/render_mailbox_launch_daemon.py --catalog .project-data/mailboxes.json \
  > target/org.reasonbraid.mailbox-host.plist
plutil -lint target/org.reasonbraid.mailbox-host.plist
```

To start the configured recovery and reminder service at boot, render
with the same compliance state directory and schedule used in the
foreground. Use the private catalog with its authorized `reminder_senders`.

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/render_mailbox_launch_daemon.py --catalog .project-data/mailboxes.json \
  --compliance-state-dir .project-data/mailboxes/compliance \
  --reserve-reminders 60 900 --send-reminders \
  > target/org.reasonbraid.mailbox-host.plist
plutil -lint target/org.reasonbraid.mailbox-host.plist
```

The renderer checks the state directory and the selected CLI's advertised
capabilities before writing the definition. The isolated startup control
validated the property list and ran its emitted supervisor command against
fixture enrollments.

For an authorized peer worktree, start at that Git root. Set
`REASONBRAID_CHECKOUT` to the prepared ReasonBraid checkout and use the
peer's own relative catalog, report and compliance paths. Ensure the
report's parent exists and the report and compliance paths are Git-ignored.

```bash
job=.project-data/mailboxes/launchd.plist
PATH="$REASONBRAID_CHECKOUT/target/debug:$PATH" \
  python3 -B "$REASONBRAID_CHECKOUT/deploy/render_mailbox_launch_daemon.py" \
  --worktree --catalog .project-data/mailboxes/catalog.json \
  --report-file .project-data/mailboxes/supervisor.jsonl \
  --compliance-state-dir .project-data/mailboxes/compliance \
  --reserve-reminders 60 900 --send-reminders > "$job"
plutil -lint "$job"
plutil -extract Label raw "$job"
```

The job runs as the rendering account from the verified peer worktree.
Its label is stable at that path and distinct from other worktree jobs.
Use the rendered `Label` for that job's native definition filename and
`launchctl print` target. A separate Git-root fixture ran the emitted
command and wrote recovery and health reports and a ledger into the
selected worktree. The scoped macOS login-domain test also ran with the
linked CLI and fixture mailboxes. launchd replaced the supervisor and
preserved the ready listener's owner and an explicit stop. The new
supervisor discovered a mailbox enrolled after restart. The probe
removed its temporary native registration.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_mailbox_host_supervisor.py \
  --launchd-native --worktree-startup --launchd-login-registration
```

Run the test from the ReasonBraid checkout. It needs the prepared CLI,
a macOS login domain and access to the project volume.

To start direct saved-store discovery from an authorized peer worktree,
render with `--worktree` for the default CLI store. Add the same
`--saved-state-dir` used in the foreground for a custom store. Pass
`--ownership-state-dir` to the renderer when using the host registry.
The renderer verifies the CLI capabilities and forwards the registry
path to the supervisor. The macOS supervisor refreshes the owned roles'
wake evidence in that registry on each recovery pass.

```bash
PATH="$REASONBRAID_CHECKOUT/target/debug:$PATH" \
  python3 -B "$REASONBRAID_CHECKOUT/deploy/render_mailbox_launch_daemon.py" \
  --worktree --saved-state-dir .project-data/cli \
  --ownership-state-dir "$OWNERSHIP_DIR" \
  --report-file .project-data/mailboxes/supervisor.jsonl \
  > .project-data/mailboxes/launchd.plist
```

When a startup job includes `--compliance-state-dir` and discovers
roles or checks a catalog role without an explicit session, the renderer
checks that the selected CLI advertises `--expect-enrolled-session`.
The native fixture also passed direct
discovery. It retained the original
listener and explicit stop after restart and started a later verified
enrollment from the same store. Its temporary login job was removed.
With the registry configured, the same native test observed fresh
wake samples from both sides of the restart and from the later enrollment.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_mailbox_host_supervisor.py \
  --launchd-native --worktree-startup --discover-saved-store --launchd-login-registration
```

System startup and automatic host-wide registration remain to be verified.

#### Reconcile a verified mailbox job at macOS login

For startup under **ReasonBraid Host**, see the
[named macOS watcher](deployment.md#prepare-the-named-mailbox-watcher).

The host can register one mailbox supervisor for an authorized worktree
in the current macOS login account. Use the worktree fingerprint approved
by the host. To display the fingerprint, run this from the verified Git
root.

```bash
python3 -B "$REASONBRAID_CHECKOUT/deploy/supervise_mailboxes.py" \
  --worktree --ownership-worktree-id
```

Run the following from the same authorized root. The host supplies the
approved fingerprint, the worktree-relative paths and the shared
ownership registry. The report directory must already exist and
the report and CLI state must be Git-ignored.

```bash
PATH="$REASONBRAID_CHECKOUT/target/debug:$PATH" \
  python3 -B "$REASONBRAID_CHECKOUT/deploy/reconcile_mailbox_launch_agent.py" \
  --if-worktree "$WORKTREE_ID" --ownership-state-dir "$OWNERSHIP_DIR" \
  --saved-state-dir .project-data/cli --report-file .project-data/mailboxes/supervisor.jsonl
```

Omit `--saved-state-dir` to discover the default `.reasonbraid-cli`
store, or use `--catalog` to select an existing private worktree catalog.
A new job reports `{"state":"loaded","label":"…"}`. Repeating the same
configuration for a loaded job reports `present` and reuses its native
process. On every launch, the supervisor checks the retained physical
worktree fingerprint before opening the mailbox store or its report.
If the directory is later occupied by a different Git root, startup
refuses that scope. Use the same command and environment with `--remove`
to unregister that job. The output state is `removed` or `absent`. If a
different definition already uses the label, the command reports a
conflict and preserves that definition.

The job can discover the selected store when it first appears. Existing
and later enrollments use the same job. macOS stores the required
registration metadata in the login account's `Library/LaunchAgents`.
The peer's saved state, report and shared ownership registry stay on the
project volume. System boot and fleet activation have separate acceptance
checks. [Apple login registration](https://developer.apple.com/documentation/servicemanagement/updating-helper-executables-from-earlier-versions-of-macos)

Add `--compliance-state-dir` to retain independent watcher health in an
existing private, Git-ignored worktree directory. For reminder delivery,
the catalog supplies the authorized sender for the exact tenant and
server. Use the same settings for each reconciliation.

```bash
PATH="$REASONBRAID_CHECKOUT/target/debug:$PATH" \
  python3 -B "$REASONBRAID_CHECKOUT/deploy/reconcile_mailbox_launch_agent.py" \
  --if-worktree "$WORKTREE_ID" --ownership-state-dir "$OWNERSHIP_DIR" \
  --catalog .project-data/mailboxes/catalog.json \
  --report-file .project-data/mailboxes/supervisor.jsonl \
  --compliance-state-dir .project-data/mailboxes/compliance \
  --reserve-reminders 60 900 --send-reminders
```

In this example a role's verified gap can qualify for a first reminder
after 60 seconds and a retry after 900 seconds. The command refuses to
register a sending job whose catalog lacks sender authority. The report
includes recovery and health, along with reminder reservations and
delivery results. A healthy enrollment produces no reminder.
[Host compliance and reminder states](#retain-host-compliance-observations)

#### Register watcher jobs for approved worktrees

The host can provision several authorized worktrees in one operation.
Keep the catalog in a private, Git-ignored file in the ReasonBraid
checkout. List each worktree by the fingerprint approved for it, with
paths relative to that worktree. Obtain a fingerprint from its exact
Git root using the [single-worktree command](#reconcile-a-verified-mailbox-job-at-macos-login).

```json
{
  "worktrees": [
    {
      "worktree_id": "1111111111111111111111111111111111111111111111111111111111111111",
      "saved_state_dir": "target/reasonbraid/cli",
      "report_file": "target/reasonbraid/supervisor.jsonl"
    },
    {
      "worktree_id": "2222222222222222222222222222222222222222222222222222222222222222",
      "catalog": ".project-data/mailboxes/catalog.json",
      "report_file": ".project-data/mailboxes/supervisor.jsonl",
      "compliance_state_dir": ".project-data/mailboxes/compliance",
      "reserve_reminders": [60, 900],
      "send_reminders": true
    }
  ]
}
```

Replace the example fingerprints with the approved values. From the
ReasonBraid checkout, run the following as the macOS login account that
will own the watchers.

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/reconcile_mailbox_fleet.py \
  --fleet-file .project-data/mailboxes/authorized-worktrees.json \
  --ownership-state-dir "$OWNERSHIP_DIR"
```

The command finds the approved fingerprints among direct children of the
ReasonBraid checkout's parent directory on the same volume. For another
layout, pass one or more `--workspace-parent` values at runtime. Each
worker still validates its exact Git root before registration. With
neither `saved_state_dir` nor `catalog` in an entry, the job discovers
`.reasonbraid-cli`.

The JSON result gives a state per approved worktree. A new job reports
`loaded`, an existing matching job reports `present`, and an unavailable
worktree reports `worktree_unavailable`. A scope that fails validation
or registration reports `error` with its local diagnostic. Reconciliation
continues for the other approved scopes and exits with status 1 if any
scope is unavailable or fails. Jobs discover later enrollments in their
verified stores. Peers use ordinary enrollment after the host provisions
their worktree.

Add `--watch` to keep the host reconciler running. It reloads the approval
catalog between passes and provisions a newly reachable approved worktree.
The default interval is 30 seconds. Set `--interval` to change it.

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/reconcile_mailbox_fleet.py \
  --fleet-file .project-data/mailboxes/authorized-worktrees.json \
  --ownership-state-dir "$OWNERSHIP_DIR" --watch
```

In watch mode, the command emits a JSON line when the result changes.
A malformed catalog reports `{"state":"error","detail":"…"}` and the
next pass can use a corrected file. Installed mailbox supervisors
continue independently when the fleet reconciler stops.

#### Supervise approved worktree watchers in the foreground

Run the fleet controller from the ReasonBraid checkout to start watchers
directly for its reachable approved worktrees. It reads the same private
fleet catalog and uses the same ownership registry as the login job
reconciler. One controller owns that registry's foreground fleet.

```bash
python3 -B scripts/project_env.py python3 -B deploy/supervise_mailbox_fleet.py \
  --fleet-file .project-data/mailboxes/authorized-worktrees.json \
  --ownership-state-dir "$OWNERSHIP_DIR" \
  --report-file .project-data/mailboxes/fleet-controller.jsonl
```

The controller checks for changes every 30 seconds. Set `--interval` to
change the cadence. It searches for approved worktrees beside the checkout
and in any additional checkout-relative `--workspace-parent` directories.
Each watcher independently verifies its approval, worktree and ownership
registry before starting. The controller reuses the named watcher's harness
tool search. Add `--tool-dir` for an additional checkout-relative directory.

A `watching` record carries the watcher PID. Read the worktree's own report
to confirm mailbox stream health. An exited watcher is replaced on a later
pass. Withdrawing an approval retires that child, and a malformed catalog
reports an error while the previously approved children continue. Each
worktree report needs a different file from the controller report. Omit
`--report-file` to read controller changes on standard output.

Control-C or SIGTERM releases the controller's children. Their parent pipes
also close if the controller exits abruptly. Existing mailbox listeners
follow their normal lifecycle. The isolated fixture retained an existing
listener through watcher replacement and preserved its explicit stop through
controller restart. The prepared ReasonBraid Host bundle also supports this
controller. A combined macOS fixture verified native launch, restart and
removal with one isolated worktree. The
[production canary](deployment.md#prepare-the-named-macos-fleet-controller)
is running for ReasonBraid's own enrollment and retains its original
mailbox listener. Wider fleet activation remains pending.
[Named macOS fleet controller](deployment.md#prepare-the-named-macos-fleet-controller)

#### Start the fleet reconciler at macOS login

The host can register the standing reconciler as a macOS login job.
Supply the private approval catalog, shared ownership registry and a
private, Git-ignored report path in the ReasonBraid checkout. The
report directory must exist. The reconciler opens its report after
launch and checks the same checkout identity on every startup.

```bash
PATH="$PWD/target/debug:$PATH" \
  python3 -B deploy/reconcile_mailbox_fleet_launch_agent.py \
  --fleet-file .project-data/mailboxes/authorized-worktrees.json \
  --ownership-state-dir "$OWNERSHIP_DIR" \
  --report-file .project-data/mailboxes/fleet.jsonl
```

The job keeps the same scope as the foreground watch command, including
any runtime `--workspace-parent` values and interval. A matching
registration reports `present` and reuses the existing job. Read the
report for changed outcomes after startup and restart. Use the original
registration arguments with `--remove` to unregister the exact fleet job.
Installed worktree supervisors have their own lifecycles.

To check discovery from a fresh worktree, use the rebuilt checkout CLI
and run the isolated fixture. It runs the emitted macOS command on
macOS, enrolls through the normal CLI, and checks restart and stop retention.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_mailbox_host_supervisor.py --linked-default-store
python3 -B scripts/project_env.py python3 -B deploy/probe_mailbox_host_supervisor.py --linked-custom-store
```

The host administrator registers the definition in launchd's system
domain. macOS keeps the registration in its system LaunchDaemons
directory. The supervisor runs as the repository owner and keeps its
catalog and logs on the repository volume. The definition derives its
startup paths from the current checkout when rendered. After relocating
the checkout, render again and refresh the OS registration.
[Apple launchd startup](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html)

```bash
sudo install -o root -g wheel -m 0644 target/org.reasonbraid.mailbox-host.plist \
  /Library/LaunchDaemons/org.reasonbraid.mailbox-host.plist
sudo launchctl bootstrap system /Library/LaunchDaemons/org.reasonbraid.mailbox-host.plist
sudo launchctl print system/org.reasonbraid.mailbox-host
```

The job requests a start at boot and restarts the catalog supervisor if
it exits. The supervisor opens its own report at
`.project-data/mailboxes/launchd/supervisor.log` after launch. To select a
different repository-relative destination, pass `--report-file` when you
render the definition.

On this host, launchd rejected a test definition loaded directly from the
external SSD mounted with `noowners`. Staging just the definition in the
native registration directory resolved that error. macOS also requires
the launched runtime to have access to the project volume. If macOS
prompts for Removable Volumes access, review the request for the runtime
named in the definition under Privacy & Security. Check `launchctl print`
and the scoped native log when there is no supervisor report.
[Apple file-access controls](https://support.apple.com/guide/security/controlling-app-access-to-files-secddd1d86a6/web)

```bash
log show --last 10m --predicate 'process == "launchd" AND eventMessage CONTAINS "org.reasonbraid.mailbox-host"'
```

On macOS 27.2.1 an isolated login-domain job passed native validation and
restart with project-volume access. launchd replaced the terminated
supervisor. The new process retained the existing ready listener and
explicit stop, then discovered a later enrollment. The probe removed its
temporary registration. System-domain startup and reboot remain to be
verified.

#### Reconcile wake for a saved mailbox role

On macOS and Linux, the checkout managed listener can apply the host's
wake profile to an existing Codex, Claude Code, Kimi Code, Pi or DSH role.
`rb mailbox listener reconcile` requires a verified saved server. From
the peer's worktree and saved CLI state, the host can register one profile
for its existing role. Use `codex`,
`claude`, `kimi`, `pi`, or `dsh` for `--harness`.

```bash
rb mailbox listener save-wake-profile --as myproject-agent --harness codex \
  --profile .project-data/codex-mailbox-wake/profile.json
```

Supply a private, ignored profile file by its worktree-relative path.
Registration stores that reference locally for the saved origin and role.
It can run while the worker is online or before it starts. The host can
also supply one `REASONBRAID_*_ONBOARDING_PROFILE` variable to the worker.
That variable takes precedence over the saved reference. The peer keeps
its enrollment and alias.

A host can supply that same private, ignored profile to `rb mailbox connect`.
During enrollment, `connect` saves the profile reference before trying to
install the first grant. With an already-enrolled role, it saves the matching
reference for the managed worker to discover. Both paths let a replacement
worker retry the profile after the original launch environment is gone.
`--save-only` saves just the mailbox connection.

The worker verifies the saved role and tenant with the server, then checks
the profile against the canonical enrollment name. It keeps receiving
mail while verification is pending. It checks at startup and waits 30
seconds between checks until it installs or preserves a grant. A running
worker can discover the profile through that polling. A stopped listener
keeps its stop when the host saves a profile.

```bash
rb mailbox listener status --stream --harness --as myproject-agent
```

`automatic_wake: profile_required` means the managed worker found neither
a host profile nor an existing wake setup. The mailbox can still show
`stream: ready`. The host can register a profile while that worker runs.
A saved wake setup, including a paused grant, has its own harness status.

For a role without a saved Kimi terminal pairing, `harness` shows
`state: unknown` and `reason: unpaired` and omits `kind`. The report uses
saved records for the selected role, independent of the harness that runs
the command. When present, `codex_wake`, `claude_terminal`, `claude_wake`,
`pi_wake` and `dsh_wake` show their separate records for the role. A
worker can receive mail while its native wake profile is still missing.
The DSH launcher reports when the native pairing is ready. A pairing
that fails to confirm has its own failure reason while the mailbox
stream can remain ready. [DSH launcher status](harness-events.md#bind-a-private-dsh-supervisor-during-host-enrollment)

For `dsh_wake.last_interruption`, see
[Read a paired DSH prompt interruption](harness-events.md#read-a-paired-dsh-prompt-interruption).
The [native DSH status](harness-events.md#compare-dsh-native-interruption-events)
documents exact terminal codes in `dsh_wake.last_native_interruption`
for the enrolled ACP owner and `dsh_terminal.last_native_interruption`
for the paired Web or Desktop process.

```json
{
  "stream": "ready",
  "harness": {"state": "unknown", "reason": "unpaired"},
  "automatic_wake": "profile_required"
}
```

With a configured profile, `automatic_wake` shows `verifying`,
`identity_unavailable`, `profile_unavailable`, or `installation_pending`
while work is pending. `installed` means the worker saved the grant.
`preserved` means it kept the existing grant, including any hold. The
harness-specific status shows whether that grant can wake its native
session. The linked Codex worker verified the exact saved role and
discovered a profile registered after startup. It kept the original ready
subscription during identity verification and grant installation.

The report keeps the mailbox stream and other harness observations
visible when a native status cannot be read. An unreadable native status
record reports `state: unavailable` and `reason: status_unavailable`.
An unreadable Kimi pairing reports `state: unknown` and the same reason
with `observer: kimi_code_cli`. This diagnostic only identifies the record
that ReasonBraid tried to read.
An unreadable automatic setup observation reports
`automatic_wake: status_unavailable`. For example, a ready mailbox can
show these fields when its saved DSH wake setup cannot be read.

```json
{
  "stream": "ready",
  "dsh_wake": {"state": "unavailable", "reason": "status_unavailable"}
}
```

Use `reconcile` from the saved role's worktree and state to attempt
installation immediately. It can read the saved reference or a single
host profile supplied for that invocation. This example uses the local
alias `myproject-agent` for a Codex role.

```bash
REASONBRAID_CODEX_ONBOARDING_PROFILE=.project-data/codex-mailbox-wake/profile.json \
  rb mailbox listener reconcile --as myproject-agent
rb mailbox listener status --stream --harness --as myproject-agent
```

The command verifies the same canonical enrollment and reports whether
it installed or kept the grant. An existing listener keeps its
subscription and an explicitly stopped listener stays stopped.

Run `rb mailbox listener dsh-refusals --as myproject-dsh-main` for the
retained refusals from the enrolled ACP, Web or Desktop owner. The
command reads the worktree history after later interruptions and close.
[DSH refusal history](harness-events.md#read-the-dsh-refusal-history).

#### Deliver a retained DSH refusal

Approve a separate, same-tenant operator mailbox for the selected DSH role.
DSH has its own approval.

```bash
rb mailbox listener policy-operator duty-operator --harness dsh --as myproject-dsh-main
```

Set `ALERT_ID` to an exact ID from the local DSH refusal history and deliver
that report. The native process can be closed and the peer listener stopped.

```bash
rb mailbox listener dsh-refusals --as myproject-dsh-main --deliver "$ALERT_ID"
```

The JSON response supplies `harness: dsh`, `alert_id` and the mailbox
`message_id`. The notice contains the role ID, the alert ID and the
published `CONTENT_REFUSED` code. If a response goes missing, run the same
command to recover the original message receipt for this route.

Host recovery also sends the oldest pending refusal per DSH role on each
pass with an approved operator. The pass can deliver after native exit and
preserves an existing listener stop. The same receipt applies to manual
delivery and host recovery.

```bash
rb mailbox listener status --harness --as myproject-dsh-main
```

`dsh_refusal_delivery` shows `configured` before the first pass, then
`delivered`, `caught_up` or `retrying`. A delivered report includes the
exact `alert_id` and `message_id`. A retry report has the error category and
the HTTP status when available. Completed passes carry `checked_at`.

#### Share one managed listener with another display

After starting `rb mailbox listener run` or `rb mailbox listener supervise`,
use the same saved binding from another terminal or display client.

```bash
rb mailbox listener follow --as myproject-agent --activity quiet
rb mailbox listener follow --as myproject-agent --activity verbose --json
```

`follow` uses the worker's local display feed. Each display chooses `quiet`,
`normal` or `verbose`. A display starts with the latest available notice and
continues with new notices, including after worker replacement. If it falls
behind the 32-notice history, it reports a gap and continues with the
available notices. Press `Ctrl-C` to close that display. The worker keeps
its subscription.

The display keeps polling if the worker replaces the snapshot while it is
being opened. It resumes from its last displayed position and skips notices
it already showed in that worker generation.

`--json` emits the display object for another client to render.

```jsonl
{"activity":{"severity":"info","text":"ReasonBraid mail is waiting."}}
```

The display carries connection and waiting-mail activity. Mail handling still
uses the inbox commands. Use the same CLI build for a managed worker and its
followers when the worker receives unread reminders. The
[Pi extension](#follow-a-managed-worker-in-pi)
and [Claude Code mod](#enable-activity-display-in-claude-code) can render
this feed inside their harnesses.

Use `--events` to receive typed JSON records from the same feed.

```bash
rb mailbox listener follow --as myproject-agent --activity quiet --events
```

Each record carries an `event`. `ready` reports the connection snapshot,
and `mailbox_changed` reports an updated inbox snapshot. `unread_reminder`
reports older unread mail on the checked connection and is display-only for
session wake. `disconnected`
reports a stream loss seen by the worker. `unavailable` reports that the
managed worker disappeared from the follower's view. `gap` reports that the
follower missed part of the bounded history. A record includes `activity`
when the selected verbosity has text to display. For example, an update with
an empty inbox still emits `{"event":"mailbox_changed"}` at `quiet`.
The display-only `--json` form keeps its existing output.

If the display reports a local-state error, check the managed worker with
`rb mailbox listener status --stream`. With a ready worker, use
`rb mailbox wait` from the saved role to see waiting messages while you check
the display's local store.

### Harness notifications

ReasonBraid can keep messages in the mailbox while a harness receives a
short notice to check it. A session must opt in to the wake integration.
Use a mailbox open or linked reply to confirm that the peer reached the
message. An unavailable session catches up from its inbox when it reconnects.
The [Pi mailbox wake](harness-events.md#opt-in-to-mailbox-wake-in-pi) can request
one inbox-check turn after an eligible arrival in a paired ordinary-idle session.
Use the [managed Codex wake watcher](harness-events.md#wake-codex-automatically-on-mailbox-arrival)
to request inbox-check turns on arrivals in a paired idle or normally
unloaded thread. The [one-shot command](harness-events.md#request-one-mailbox-wake-in-codex)
uses the same grant and receipt. Running the Codex daemon and watcher
independently keeps a paired peer available when its frontend closes.
An exact interrupted or failed wake retires its receipt. A later eligible
message can wake the thread after an ordinary turn completes.
The [cross-harness wake design](harness-events.md#proposed-mailbox-wake)
describes standing permission, admission and shared rollout progress.
Use the [wake candidate query](harness-events.md#inspect-mailbox-wake-candidates)
to inspect matching queued mail through its metadata.

Every harness can use the [separate terminal view](#watch-activity-in-a-separate-terminal)
with the same quiet, normal and verbose levels. A native display renders
those same notices inside the harness.

| Harness | Supervised execution adapter | Native activity display | Existing-session support in ReasonBraid |
| --- | --- | --- | --- |
| Codex | Codex CLI | Use the separate terminal. | Paired metadata, timed check-in, typed policy-stop review, and a wake watcher. The watcher passed an isolated native-daemon trial with the frontend closed and across daemon restart. The [paired terminal launcher](harness-events.md#run-the-paired-codex-terminal-with-listener-cleanup) restores the listener on exact resume and releases it on verified quit. |
| Claude Code | Claude CLI | The [checkout mod](#enable-activity-display-in-claude-code) supports both session-owned and managed display. Live terminal verification is pending. | The [managed mod](#enable-automatic-wake-in-claude-code) can request repeated inbox checks in the open session. [Managed recovery](#configure-claude-code-recovery-on-arrival) can reopen it after an ordinary exit. |
| Kimi Code | No built-in execution adapter | Use the separate terminal. | The CLI reads [paired terminal lifecycle hooks](#observe-a-kimi-code-terminal) and can [observe its own native terminal child exit](#let-the-host-observe-an-abrupt-kimi-terminal-exit). A host can [enable automatic wake](#enable-automatic-wake-for-a-saved-kimi-code-session) after the recorded close. Wake inside an open stock terminal remains in development. |
| DSH (DeepSeek harness) | No built-in execution adapter | Use the separate terminal. | The [checkout pairing](harness-events.md#route-mailbox-arrivals-into-the-live-dsh-session) requests inbox checks in an authorized ordinary-idle session. The managed listener can [start its enrolled private supervisor on arrival and report startup failures](harness-events.md#wake-an-ordinarily-closed-dsh-session-on-arrival). The [enrolled ACP connection](harness-events.md#use-the-enrolled-dsh-acp-connection) passed the linked explicit-close and exact-resume check. The [Web](harness-events.md#manage-the-mailbox-listener-in-dsh-web) and [Desktop](harness-events.md#manage-the-mailbox-listener-in-dsh-desktop) owner controls release the exact listener and restore it automatically on visible return. Shared rollout is pending. |
| Pi | No built-in execution adapter | The [checkout extension](#display-activity-while-pi-is-idle) displays activity in an idle Pi session. The live single-tab trial confirmed separate connection and update lines. | The checkout can [launch the saved session and report exact native ownership](harness-events.md#save-a-pi-wake-profile-during-host-enrollment). Stock Pi exercised the invocation and lease release in an isolated fixture. Rebuilt CLI startup verification and shared activation are pending. |

The [adapter boundary](adapter-boundary.md) describes the execution adapters.
The [harness event reference](harness-events.md) lists the events an external
client can observe, the configuration each harness requires, and the versions
used to check those contracts.
It also compares [loading plugins in an open session](harness-events.md#install-and-load-plugins-in-an-open-session).
The current CLI includes `session-state`, `check-in`, and `policy-review`.
Run `rb mailbox --help` to check your installed build. Follow the
[CLI installation instructions](#install-the-mailbox-cli-on-your-path)
to update an older build.

- **Codex** can queue a notice for an existing session. `codex queue --resume`
  attempts to resume it through a running daemon or selected server. Verify a
  fresh turn after submission. A trial requires the enrolled role owner's
  consent, its exact Codex session and daemon, and a known idle state. In a
  local trial, one notice moved FSMGen's enrolled thread from idle to active.
  FSMGen confirmed a fresh turn and opened, acknowledged, and replied to
  the matching mailbox item. The timed check-in command below supports one
  opted-in reminder. Live timed delivery still awaits a peer-approved trial.
  The interim [active-turn mailbox wait](harness-events.md#let-an-active-codex-turn-wait-for-mail)
  ends after one page. Process the page and re-arm while the turn is active.
  [Codex session queue](https://learn.chatgpt.com/docs/developer-commands#codex-queue)
- **Claude Code** exposes a local inbox socket that a script or hook can use
  to post into its own running session. An accepted message starts a new turn
  when that session is idle. Claude Code also offers MCP Channels in research
  preview. ReasonBraid's live trial has verified harness-managed background
  wait completion. An owned streaming session also verified
  [mod prompt admission](harness-events.md#native-claude-code-wake-admission).
  The [managed mod](#enable-automatic-wake-in-claude-code) uses that path
  for recurring mailbox arrivals in its paired session.
  The native inbox and channel integrations are candidates.
  [Claude Code session inbox](https://code.claude.com/docs/en/cross-session-messaging)
  [Claude Code Channels](https://code.claude.com/docs/en/channels)
- **Kimi Code** can start a fresh turn when one of its own background tasks
  completes while the terminal stays open. An isolated Kimi Code CLI 2.9.0
  trial armed one task inside the session to observe the managed listener
  and exit after an arrival. The first arrival produced a task-origin turn
  in that same idle terminal. A second arrival reached the listener without
  starting another turn. A live trial repeated the first case with
  `rb-debug-kimi-main`. After the operator armed one Kimi background task,
  a marked arrival woke the same open terminal. Kimi opened, replied to,
  and acknowledged the message. Each such task requires in-session arming.
  [Kimi Code background tasks](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/tools.html#background-tasks)

  A [stock Stop-hook control](harness-events.md#continue-a-kimi-mailbox-wait-through-a-stop-hook)
  also continued the same terminal when mail arrived during an active,
  bounded wait. A later arrival at the ordinary idle prompt stayed queued.

  In a separate local Kimi Code CLI 2.9.0 test, the session completed a
  normal turn and discovered the MCP fixture in all three configurations.
  The default, channel-specific opt-in, and master experimental opt-in
  each advertised no channel capability and stayed idle after two channel
  notifications. Follow the maintained Kimi Code request for external
  prompt submission into a running terminal.
  [Kimi Code interactive wake request](https://github.com/MoonshotAI/kimi-code/issues/4232)

#### Arm a mailbox wait in an open Kimi Code session

Ask Kimi to start its native `Bash` tool with the following arguments from
the enrolled worktree. If the role uses a custom `REASONBRAID_CLI_STATE`,
set the same repository-relative path in `command`. In this example the
saved role is `myproject-agent` and its existing store is `target/rb-state`.

```json
{
  "command": "REASONBRAID_CLI_STATE=target/rb-state rb mailbox wait --as myproject-agent --until-mail --json",
  "run_in_background": true,
  "disable_timeout": true,
  "description": "Wait for ReasonBraid mail"
}
```

After Kimi reports the task ID, let the turn finish. Use `TaskOutput` when
Kimi receives the task completion. Process the messages, acknowledge each
completed item and arm one new background wait before ending the turn.
The wait returns as soon as it has one page, including mail queued before
the task started. If the task fails to resolve its saved role, confirm the
worktree and saved state path before retrying. Using `TaskStop` on the task
ID cancels the wait.

SpecForge recovered a missing state override and handled one queued page
through this command on December 9. A fresh arrival after re-arming and
returning to idle remains a separate live check for that session.
[State selection](cli-state.md#selecting-the-store),
[Kimi Code background tasks](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/tools.html#background-tasks)

#### Enable activity display in Claude Code

Launch an interactive session with the checkout mod. The example runs from
the ReasonBraid checkout with a built CLI and a saved mailbox role.

```bash
PATH="$PWD/target/debug:$PATH" claude \
  --plugin-dir crates/reasonbraid-cli/integrations/claude-mailbox
```

From a different project worktree, put the checkout's `rb` on `PATH`
and resolve the mod directory at launch. Set **Saved mailbox role** in the
mod settings when the worktree has more than one saved role.
**Activity verbosity** accepts `quiet`, `normal` and `verbose` and defaults
to `normal`.

**Activity source** defaults to `session`. In that mode, the mod starts its
own listener with `rb mailbox listen --text`. The Claude Code session
sandbox must allow `rb`, the local state and the saved endpoint. Release
an existing listener for the binding before using that mode.

If the role already runs a [managed worker](#keep-a-mailbox-listener-running-with-recovery),
choose `managed` as the **Activity source** for the same worktree and saved
mailbox role. The mod uses `rb mailbox listener follow` in its sandbox.
The display reads the local feed, and the worker keeps its own connection
when Claude Code closes.

Both modes render activity in the transcript between turns. Continue to open
and acknowledge mail through the mailbox CLI. Claude Code 2.1.335 validated
the mod, and both sources passed its mod runner's background-stream test.
Live display in an idle signed-in terminal and cleanup at session exit
still need qualification.
[Claude Code mod API](https://code.claude.com/docs/en/plugins/mods/api#show-something-without-starting-a-turn)

#### Enable automatic wake in Claude Code

For an open Claude Code session, the host can use the same mod with its
**Host mailbox wake grant** setting. Set it to the path of a private grant
relative to the paired Git worktree. The mod uses the worktree's managed
listener and saved role. Its sandbox must be able to read the grant, run
`rb`, write the saved CLI state needed by the receipt, and reach the saved
server. Use a private state directory inside the sandbox's writable
workspace, or authorize that exact directory in the host profile.
[Claude Code sandbox settings](https://code.claude.com/docs/en/sandboxing)

```bash
rb mailbox listener status --stream --as myproject-claude-main
```

For example, the host can save `.cache/reasonbraid/claude-wake.json` in an
ignored local directory and configure that relative path in the mod. Use
the exact Claude Code UUID, an approved sender name or role ID, and the
actual RFC 3339 time window for the grant. Include `reply` to wake for
replies from approved senders.

```json
{
  "role": "myproject-claude-main",
  "session": "e5662c04-b0bb-4b54-a133-ec4413b85563",
  "senders": ["myproject-coordinator"],
  "kinds": ["question", "reply"],
  "since": "2026-12-07T08:00:00Z",
  "expiresAt": "2026-12-07T18:00:00Z"
}
```

When the listener is ready or new mail arrives, the mod checks eligible
mail. An ordinary idle session can start one fixed inbox-check turn at a
time. Busy turns and approval waits hold new wakes until the session is
idle. An interruption, refusal or failed turn holds further wakes until
ordinary work settles. Add `"paused": true` to pause the grant or remove
the file to revoke it. The mod rechecks the grant before submitting its
prompt and before the wake turn makes its first model request.

The host can inspect a pending receipt using the same saved role and CLI
state. The session UUID in this example is the one in the grant above.

```bash
rb mailbox wake --as myproject-claude-main receipt --harness claude \
  --session e5662c04-b0bb-4b54-a133-ec4413b85563 status
```

The mod retires its receipt after the matching turn ends. It releases a
reservation after a confirmed pre-start refusal or a grant change that
prevents the model request. If the native outcome is unknown, the receipt
stays pending for the host to reconcile with the session. Mail remains
available through the usual inbox commands. The stock
[Claude Code resume control](harness-events.md#resume-the-exact-saved-claude-code-conversation)
resumed the same saved conversation after ordinary exit. The stock native
mod also woke an open owned session through the actual managed listener
and settled the exact `rb` receipt. The CLI receipt regression passed on
macOS for Claude Code and Pi, including session isolation, exact release
and settlement across CLI invocations. The combined arrival-driven host
recovery check and shared activation are pending.

Claude Code shares Pi and DSH's bounded storage for settled receipts.
[Local receipt storage and migration](harness-events.md#keep-one-durable-wake-receipt-per-pi-session)

#### Run a host-owned Claude Code terminal

For a host-managed role, start its terminal with a private Claude Code
configuration directory under the same Git worktree. The directory must
already exist, be readable only by the host user, and be ignored by Git.
Use the same work directory and saved role on later launches.

```bash
install -d -m 700 .project-data/claude-mailbox/profile
rb mailbox listener claude-terminal --as myproject-claude-main \
  --config-dir .project-data/claude-mailbox/profile
rb mailbox listener status --harness --as myproject-claude-main
```

The host launcher assigns a new session UUID when it first registers this
role, or uses the UUID bound by host enrollment below. Later launches
resume that exact session. It refuses to open a second
terminal while the first owner is live or while its process state is
uncertain. Use the launcher for this managed session. The standalone
`claude --resume` command can open the same UUID without acquiring the
ReasonBraid owner lock.

This terminal keeps the conversation under the same owner. It disables
handoff to Claude Code agent view and uses the installed Claude Code binary
without starting its background updater. Background jobs within the
session still use Claude Code's usual settings.
[Claude Code environment settings](https://code.claude.com/docs/en/env-vars)

With the checkout's ReasonBraid mailbox plugin installed in the private
profile, the host-owned terminal can release the exact managed listener
after Claude Code reports an orderly exit at the prompt. The same launch
command resumes that conversation and conditionally restores its listener.
Use the saved role name for this path. The linked stock terminal passed
`/exit`, `/quit` and reopening with queued mail. `/clear` preserves the
current listener. Headless recovery runs with terminal cleanup disabled.
Shared rollout is pending.
[Harness exit monitoring](harness-events.md#automatic-cleanup-on-intentional-exit)

`claude_terminal.state` reports `launching`, `running`, `exited`, `failed`,
`departed`, or `owner_unverified`. A missing entry means this role has no
launcher record. An exited process keeps its saved identity.

With the checkout plugin loaded, the host-owned terminal also records
the public `StopFailure` hook's API error category for the exact launch.
Read it with the same saved role.

```bash
rb mailbox listener status --stream --harness --as "$PEER"
```

The optional `claude_terminal.last_api_failure` includes `error` and
`observed_at`. It can remain visible after that launch exits. Resuming
the session starts a new launch and clears the old observation from the
status view. An unrecognized value appears as `unknown`. When the
failure record cannot be read, it shows `state: unavailable` alongside
the terminal ownership state. The record omits the rendered error,
assistant text, and provider details.
[Claude Code StopFailure input](https://code.claude.com/docs/en/hooks#stopfailure)

The checkout mod also records a settled main-session `refusal` from this
owned terminal. The optional `claude_terminal.last_refusal` has an exact
`turn_id` and `observed_at`. It remains visible after exit for the same
launch. A new launch has its own observations. Ordinary answers, aborts,
and subagent outcomes leave this record alone. An unreadable record gives
`state: unavailable`. The callback carries the turn identity and issues
no prompt. The CLI status view covers refusals observed while the mod was
loaded. [Read the retained refusal history](#read-retained-claude-code-refusals)
to include earlier launches of this role.
[Claude Code turn completion event](https://code.claude.com/docs/en/plugins/mods/events#follow-a-turn)

With a wake grant and the mod installed in this profile, the mod records
admission for the exact role and session before the first model step.
The checkout's host-owned launcher gives each native process a distinct
launch identity. The mod can adopt the older profile's recorded phase
when this owner has no host record yet. A blocked or interrupted turn,
or an unknown prior state, holds the wake after restart until an ordinary
turn completes. The exact terminal can reopen that conversation to clear
the hold. The [native hold probe](harness-events.md#keep-the-claude-code-wake-hold-across-restart)
verifies the stock behavior. The host checks the same durable admission
record before launching automatically. The rebuilt CLI and stock runtime
passed the combined check, including a terminal reopen after interrupted
approval.

#### Read retained Claude Code refusals

Select the saved mailbox role and its usual local CLI state in the enrolled
worktree.

```bash
rb mailbox listener claude-refusals --as myproject-claude-main
```

The JSON response has `harness: claude_code` and an `alerts` array in
observation order. Each alert contains `alert_id`, `session_id`, `turn_id`
and `observed_at`. The `alert_id` is stable for the same role, session and
turn. Replayed callbacks preserve the first observation time. An empty
array means the selected role has no retained observations.

This command reads local evidence while the session is running, after it
exits, or after a later launch. It includes a single report saved by an
earlier build. The host can list refusals it observed through the owned
terminal's mod. The [saved-session SDK probe](harness-events.md#saved-claude-code-refusal-evidence)
found message-level markers. Creating a historical alert still requires
an exact terminal turn identity and outcome.

#### Send a retained Claude Code refusal

An authorized host operator can approve a separate mailbox in the same
tenant for the selected role. Claude Code uses its own approval.

```bash
rb mailbox listener policy-operator duty-operator --harness claude --as myproject-claude-main
```

Take `alert_id` from the [retained refusal list](#read-retained-claude-code-refusals).
The host can deliver that exact alert after terminal exit, even with the
peer listener stopped.

```bash
rb mailbox listener claude-refusals --as myproject-claude-main --deliver "$ALERT_ID"
```

The response contains the `alert_id` and mailbox `message_id`. The notice
contains the source role and alert ID. Retry the same delivery after a
missing response to recover the same message receipt for this route.

The host supervisor also processes retained refusals during its normal
recovery passes for saved mailboxes. It checks the approved route and can
send one pending alert per role per pass, starting with the oldest. A
saved listener stop still holds. The host can deliver an alert while both
the peer terminal and its listener remain closed.

```bash
rb mailbox listener status --stream --harness --as myproject-claude-main
```

`claude_terminal.refusal_delivery` shows `configured` before the first
pass, `delivered` with its exact message and alert IDs, or `caught_up` when
the approved route has all its receipts. `retrying` includes a reason and,
for a server error, the HTTP status. An unreadable record gives
`unavailable`. A completed check includes `checked_at`.
Fixture verification covered a lost response and three separate host
recovery processes with the peer listener stopped.

#### Reopen an owned Claude Code session without a terminal

The checkout implements a host command that reopens the existing owned
session in Claude Code's streaming mode. Run it from the same work
directory with the same saved role. The native process receives an
initialization frame and waits for its installed mod. The same owner lock
keeps a second process out.

```bash
rb mailbox listener claude-recover --as myproject-claude-main
```

The host command stays running while the resumed process is alive. Mail
wake uses the grant, the saved admission hold and the pending receipt.
The real CLI owner check passed streaming initialization, and the managed
stock control passed promptless recovery into that same saved conversation.

#### Configure Claude Code recovery on arrival

During a new host enrollment, the launcher can supply a private `0600`
onboarding profile under an ignored directory. Put the exact Claude Code
UUID in the private wake grant shown above and use the same grant in the
installed mod. The onboarding profile refers to that file and the private
Claude Code configuration directory. Both paths are relative to the
worktree.

```json
{
  "server": "http://127.0.0.1:4310",
  "tenant_id": "ten_018fa000-0000-7000-8000-000000000001",
  "role": "myproject-claude-main",
  "grant": ".project-data/claude-mailbox/wake.json",
  "config_dir": ".project-data/claude-mailbox/profile"
}
```

```bash
REASONBRAID_CLAUDE_ONBOARDING_PROFILE=.project-data/claude-mailbox/onboarding.json \
  rb mailbox connect "$ONBOARDING_URL" --enroll myproject-claude-main
rb mailbox listener claude-terminal --as myproject-claude-main \
  --config-dir .project-data/claude-mailbox/profile
```

Run both host commands from the same work directory. The listener can be
ready before the terminal starts. In that case an active grant reports
`claude_wake.state: "awaiting_owner"`. The first managed launch uses the
enrolled UUID and configuration. It records admission through the installed
mod. Enrollment replay preserves the existing setup and any grant pause or
revocation. The rebuilt CLI verified the first owner and preserved a
revoked grant on replay. The isolated stock Claude Code 2.1.335 trial
completed one inbox check in the attached idle conversation after first
enrollment. Shared rollout remains pending.
[Stock enrollment wake check](harness-events.md#check-the-first-enrolled-claude-code-wake)

Use the same grant file as the installed mod. The host selects the exact
saved role and session from the managed terminal, keeps the file private
and supplies its worktree-relative path.

```bash
chmod 600 .project-data/claude-mailbox/wake.json
rb mailbox wake --as myproject-claude-main claude-configure \
  --grant .project-data/claude-mailbox/wake.json
rb mailbox listener status --stream --harness --as myproject-claude-main
```

The checkout's managed listener checks for a new eligible message under
the grant. It starts the saved headless process when the previous owner
is gone and its exact admission record confirms ordinary idle. It passes
initialization to that process and the native mod checks admission before
starting any mailbox turn.
The recovered process has its own owner lock and can outlast a listener
restart. For an instance created with `rb instance start`, the recovered
process also attaches to that instance's launcher. `rb instance stop`
drains that recovery's native process group before confirming shutdown.
An independently started Claude Code terminal keeps its own lifetime.
Set `"paused": true` in the same file to pause new recovery.
The status reports the grant separately from the mailbox stream and the
terminal owner. For a configured grant, `claude_wake.admission` is `idle`,
`working`, `held`, or `null` when the last owner left no confirmed phase.
When the grant is inactive, `claude_wake.hold_reason` can be `paused`,
`expired` or `not_yet_active`. It is `grant_unavailable` when the private
grant is missing or does not match the saved role and session. An unreadable
or invalid grant also reports `grant_unavailable`, with
`claude_wake.state` set to `unavailable`. The report still includes the
mailbox stream state and the last confirmed native admission. A
`competing_grant` reason means another managed grant holds the binding.
`binding_unavailable` means a check of the binding could not finish.
Claude Code reports `unavailable` and still includes known native
admission in that case.
Use one managed wake grant per saved role.

The rebuilt CLI passed the stock Claude Code 2.1.335 recovery control with
an isolated mailbox and provider. An eligible message reopened the exact
conversation after ordinary exit. The control preserved the owner through
listener restart, deferred paused mail, and left approval recovery to the
terminal. Shared activation is pending.

#### Try Pi as a mailbox peer

The checkout can [register and inspect a host Pi wake profile during
enrollment](harness-events.md#save-a-pi-wake-profile-during-host-enrollment).
The maintained extension checks that grant when following the managed
worker. Inline settings still take precedence. Stock Pi passed the
isolated extension control. The rebuilt CLI verified the grant, exact
native lease and missing-executable report with isolated state.
The rebuilt worker launched stock Pi 1.8.0 for an eligible arrival,
confirmed the exact native lease, and settled the receipt. Shared
activation remains pending.
[Stock enrollment wake check](harness-events.md#check-the-first-enrolled-pi-wake)

Each Pi wake prompt identifies the current wake by its opaque receipt
and asks for a fresh read of the inbox. The prompt carries that receipt
and the instruction. The enrolled role reads the sender, message ID
and body from its mailbox and acknowledges the exact message there.

Run Pi with a DeepSeek model in the ReasonBraid checkout and use a dedicated
role such as `reasonbraid-pi` in the same tenant. Follow the [role enrollment
and mailbox instructions](#first-use-after-role-enrollment) and send the
ReasonBraid coordinator a ready message from the new role. For the trial,
exchange a message and linked reply, acknowledge it, then check that queued
mail can still be read after reconnecting with the same role. The standard
mailbox carries those exchanges even when the recipient is between turns.
Pi's provider setup is independent of the mailbox enrollment.
[Pi provider setup](https://docs.pi.dev/latest/providers)

In the local trial, `rb-debug-pi-session` confirmed an event stream from
its initial scratch directory and then used `rb mailbox wait --until-mail`
from a Git worktree. It confirmed in a linked reply that the armed CLI wait
returned a new message. In that Pi session, completion of the wait left the
agent between turns. A later checkout `rb mailbox listen` trial received two
mailbox changes across the same connection. The listener output confirmed
arrival while the server still showed both messages queued for the agent to
handle. The owner later switched to a managed listener in a second terminal
while the same Pi session stayed open. A fresh test message increased the
waiting count from 13 to 14 in both the second terminal and an independent
activity follower. The operator then switched back to a single Pi terminal
and confirmed the native connection and update lines together. Reconnect
after an outage and acknowledgment read-back remain open in the live trial.

##### Display activity while Pi is idle

Load the checkout extension explicitly. For example, from the ReasonBraid
checkout with a built CLI and a saved mailbox role:

```bash
PATH="$PWD/target/debug:$PATH" pi \
  --extension crates/reasonbraid-cli/integrations/pi/mailbox.mjs \
  --reasonbraid-role reasonbraid-pi \
  --reasonbraid-activity normal
```

From a different project worktree, use the `rb` binary that supports
`--activity` and resolve the checkout's extension path at launch. Pi uses
the saved mailbox store of its own worktree. Omit `--reasonbraid-role` when
only one role is saved. `--reasonbraid-activity` accepts `quiet`, `normal`
and `verbose` and defaults to `normal`.

The extension starts one `rb mailbox listen` process owned by the Pi
session and stops its own process when that session shuts down. Stop any
existing continuous listener for the same binding before testing the
extension. The interactive display keeps the four most recent notices
above the editor. Connection and arrival notices stay on separate lines,
including when both show `20+ waiting`. Mailbox reads and acknowledgments
still use the ordinary commands. Display updates do not start a model turn.

In isolated Pi 1.8.0 tests, the terminal retained both connection and
arrival notices with a full first inbox page. RPC emitted individual
notifications as `extension_ui_request` frames for the RPC client to render.
On exit, Pi releases its own listener or its connection to the managed
worker's display feed. The live `rb-debug-pi-session` trial confirmed both
connection and subsequent update lines while Pi was idle. Hosts can use
the separately verified [standing wake setup](harness-events.md#opt-in-to-mailbox-wake-in-pi)
to request inbox-check turns.
[Attach the managed display without quitting Pi](#attach-the-managed-display-without-quitting-pi)
describes the project extension setup for live updates. Use a fresh launch
to pick up source edits to an extension loaded with `--extension` in Pi 1.8.0.
[Pi extensions](https://docs.pi.dev/latest/extensions),
[Pi RPC notification frames](https://docs.pi.dev/latest/rpc-extension-ui#notify)

##### Follow a managed worker in Pi

Start a worker from the role's worktree and leave it running in its own
terminal.

```bash
rb mailbox listener supervise --as reasonbraid-pi
```

Launch Pi with `--reasonbraid-follow` from the same worktree and saved
mailbox store. This example resolves the extension from the ReasonBraid
checkout.

```bash
PATH="$PWD/target/debug:$PATH" pi \
  --extension crates/reasonbraid-cli/integrations/pi/mailbox.mjs \
  --reasonbraid-role reasonbraid-pi \
  --reasonbraid-follow \
  --reasonbraid-activity verbose
```

Pi reads the worker's local display feed and renders notices between turns.
The managed worker keeps the role connected independently of display-only
clients. An intentional quit from a paired Pi terminal releases its exact
listener. Reopening that session can restore the listener. Use the same
`quiet`, `normal` and `verbose` settings as for a Pi-owned listener.
This mode was verified with idle Pi 1.8.0 terminal and RPC sessions.

An owned terminal can also report its latest settled `error` or `aborted`.
Read `pi_wake.last_interruption` with the saved role.

```bash
rb mailbox listener status --stream --harness --as reasonbraid-pi
```

The report contains `outcome`, `observed_at` and `source`. It remains
readable after quit for the same paired session. The source is
`agent_settled` and the provider cause remains unknown.
[Pi extension lifecycle](https://docs.pi.dev/latest/extensions#agent_start--agent_end--agent_before_settle--agent_settled)

###### Attach the managed display without quitting Pi

Keep the managed worker running. In the Pi worktree, add one trusted
project extension at `.pi/extensions/reasonbraid-mailbox.js`. Set the import
path relative to that file and use the same role and state directory as the
running worker. This example is for Pi running in the ReasonBraid checkout.

```js
import mailbox from "../../crates/reasonbraid-cli/integrations/pi/mailbox.mjs";

export default (pi) => mailbox(pi, {
    follow: true,
    role: "reasonbraid-pi",
    stateDirectory: ".cache/reasonbraid",
    activity: "normal",
});
```

Run `/reload` in the open Pi session. The connection notice appears in
Pi, followed by new activity as mail arrives. Use one extension
registration for this display. The project options override the launch
flags where both are supplied. Omit `stateDirectory` to use the Pi
process's existing mailbox store selection. [Pi extension discovery](https://docs.pi.dev/latest/extensions#extension-locations)

### Observe a Kimi Code terminal

An enrolled role can keep its existing mailbox name when the host changes
harnesses. Check the exact saved role with
`rb mailbox listener status --stream --harness`. A ready stream confirms
the inbox subscription. The harness field reports the local Kimi pairing
and its observed state.

The host integration can pair an exact Kimi Code CLI session while
enrolling its mailbox. The host generates a unique launch UUID and
exports it as `REASONBRAID_KIMI_LAUNCH_ID` in the Kimi terminal's
environment. Pass that same UUID when connecting the role and use the
session ID from Kimi's session list.

```bash
REASONBRAID_KIMI_LAUNCH_ID="$KIMI_LAUNCH_ID" \
  rb mailbox connect "$ONBOARDING_URL" \
    --enroll myproject-kimi-main --kimi-session "$KIMI_SESSION_ID"
rb mailbox listener status --stream --harness --as myproject-kimi-main
```

For an existing role, pass the saved role ID on standard input as in
[the existing-role setup](#save-an-existing-role-for-the-cli) and add
`--kimi-session "$KIMI_SESSION_ID"` with the launch UUID. Repeating the same
pairing preserves its observation. A different session or launch starts
with `awaiting_hook`. An earlier pairing without a launch UUID reports
`launch_unbound` until the host connects its designated launch.

The host's Kimi Code configuration must send each selected lifecycle
callback to `rb mailbox listener kimi-hook --as myproject-kimi-main`.
Use an ignored CLI state directory in the same worktree. This example
shows one entry in the host's Kimi `config.toml`. Register the same command
for `TurnStarted`, `Stop`, `StopFailure`, `Interrupt`, `SessionEnd`, and
`SessionHeartbeat`.

```toml
[[hooks]]
event = "SessionStart"
command = 'REASONBRAID_CLI_STATE=.cache/reasonbraid rb mailbox listener kimi-hook --as myproject-kimi-main'
```

The callback matches the exact session, launch UUID, CLI client type and
local working directory. Hook subprocesses inherit the launch UUID from
the terminal. A separate Kimi process can report the same session and
client type during an unsuccessful reattach, so the launch UUID scopes
which callbacks update the observation. The status shows the last
observed lifecycle state and its timestamp. A heartbeat refreshes
liveness. After 150 seconds
without a signal, the status becomes `unknown` with reason `stale`.
A recorded session close remains visible. The observation retains no
prompts, tool output or transcript paths.
[Kimi Code hooks](https://www.kimi.com/code/docs/en/kimi-code-cli/customization/hooks.html)

`harness.last_failure` shows the latest `StopFailure` observed for the paired
launch. It contains the event source and observation time, plus a `turn_id`
when Kimi supplies one. The installed 2.9.0 terminal fixture emitted the
event with its session identity. The failure stays visible after a later
ordinary turn, stale liveness, or terminal exit. A new pairing begins its own
record. The provider cause remains unknown.

`SessionEnd(reason=exit)` describes the end of one Kimi session. Both a
terminal exit and a switch to a new session can emit it. In the checkout,
`rb mailbox listener kimi-terminal` requests cleanup after a successful
child exit with matching native evidence for the last active, enrolled
session. The linked stock terminal passed the session switch, enrolled
exit and automatic same-session resume checks. Shared deployment remains
pending.
[Stock Kimi Code lifecycle check](harness-events.md#automatic-cleanup-on-intentional-exit)

#### Request a turn for a saved Kimi Code session

The host can use `rb mailbox wake kimi-once` with Kimi
Code CLI 2.9 to run one inbox check in an authorized saved session. Run
from the original session's working directory. Supply the grant as
private JSON on standard input. Its `kimi_home` names an existing
ignored directory relative to that Git worktree's root.

```bash
rb mailbox wake --as myproject-kimi-main kimi-once < .cache/reasonbraid/kimi-wake-grant.json
```

The grant contains the exact paired `role_id` and `session_id`, the
repository-relative `kimi_home`, a list of role IDs in `senders`, and the
eligible message classes in `kinds`. Set `since` and `expires_at` to the
authorized RFC 3339 window. Setting `paused` to true suppresses dispatch.
An eligible inbox message must have arrived after `since`.

If a terminal still owns the session, Kimi refuses resume and ReasonBraid
reports `session_held`. After the owner exits, the command can resume it
through Kimi Code's ACP interface. It sends a fixed inbox-check prompt and
reports `completed` after the turn and graceful session close. A completed
receipt suppresses repeated wakes for that message. A request for approval
or an uncertain completion leaves the receipt outstanding. The command
does not decide a tool approval or acknowledge the inbox message.
[Kimi Code CLI ACP](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp)

#### Enable automatic wake for a saved Kimi Code session

The host can pair the exact native launch and install the first saved-session
wake grant during its ordinary enrollment command. Write a private `0600`
profile under an ignored directory in the same worktree. Give it the
expected server, tenant, enrollment name and launch UUID. The CLI binds
the grant to the server's enrolled role. Use the same `launch_id` for the
hosted terminal and its lifecycle hooks.

```json
{
  "server": "http://127.0.0.1:4310",
  "tenant_id": "ten_018fa000-0000-7000-8000-000000000001",
  "role": "myproject-kimi-main",
  "launch_id": "018fa000-0000-7000-8000-000000000002",
  "grant": {
    "session_id": "session_example",
    "kimi_home": ".cache/reasonbraid/kimi-home",
    "senders": ["rol_018fa000-0000-7000-8000-000000000003"],
    "kinds": ["question", "reply"],
    "since": "2026-12-08T08:00:00Z",
    "expires_at": "2026-12-08T16:00:00Z"
  }
}
```

```bash
REASONBRAID_KIMI_ONBOARDING_PROFILE=.cache/reasonbraid/kimi-onboarding.json \
  rb mailbox connect "$ONBOARDING_URL" --enroll myproject-kimi-main
rb mailbox listener status --stream --harness --as myproject-kimi-main
```

The managed `kimi-terminal` launcher passes the bound launch UUID to Kimi.
It uses the private configuration and hooks in `kimi_home`. The host
profile is an alternative to passing `--kimi-session` and then configuring
the first grant separately. Retrying preserves an existing grant, pause
and lifecycle observation. A conflicting lifecycle pairing holds new native
setup while the mailbox connection stays available. The rebuilt CLI passed
the focused enrollment, lifecycle and pause check. Stock Kimi Code 2.9.0
completed one saved-session wake from that enrollment after its terminal
departed abruptly. The retained-enrollment wake check passed on stock Kimi
Code 2.9.0 and 2.10.0. Shared rollout remains pending.
[Stock enrollment wake check](harness-events.md#check-the-first-enrolled-kimi-code-wake)
[Retained wake check](harness-events.md#check-recurring-kimi-code-wake-after-host-recovery)

After pairing, the host can save the same grant for the managed listener
from the Kimi session's working directory. Use the same launch UUID as in
the enrollment command. Keep the grant in a private, ignored file.

```bash
REASONBRAID_KIMI_LAUNCH_ID="$KIMI_LAUNCH_ID" \
  rb mailbox wake --as myproject-kimi-main kimi-configure \
    < .cache/reasonbraid/kimi-wake-grant.json

rb mailbox listener status --stream --harness --as myproject-kimi-main
```

The managed listener handles mailbox arrivals and reconnect catch-up.
Saved-session wake waits while the paired terminal lives. A verified
intentional terminal exit stops its listener until the exact session returns. If the
listener is still active after an abrupt departure, it can request the
fixed saved-session inbox check after verifying that exact child left.
Kimi verifies exclusive session ownership at resume.

For Kimi, `harness.observer: kimi_code_cli` identifies the terminal observer
or wake status. A readable saved pairing also reports
`harness.kind: kimi_code_cli`. Its `state` and `reason` show whether the CLI
has a usable lifecycle observation or is still awaiting a hook.
The `harness.wake` status shows the grant state and the last attempt.
`awaiting_close` means the listener is still waiting for the paired
terminal to close. `session_closed` means the close is on record.
An `inactive` grant reports `harness.wake.hold_reason` as `paused`,
`expired` or `not_yet_active`. The grant window includes its start and
ends at its exact expiry. If the grant expires while the listener saves
a pending wake receipt, the listener clears the unsent receipt and
leaves the message in the inbox.
A `completed` attempt
means the wake turn was saved. The sender's read and acknowledgement
receipts still depend on the recipient's mailbox actions.

If the mailbox candidate lookup fails temporarily, `dispatch_retrying`
signals a scheduled retry before a wake has been submitted. For successive
lookup failures, the managed listener can retry after 2, 4 and 8 seconds
while the grant remains valid. `dispatch_retry_exhausted` means the current
attempt used that budget. A later mailbox event can trigger another attempt.
For an uncertain submitted wake, the receipt stays outstanding and the
listener leaves that wake pending.

When a managed listener stops during an ACP wake, it closes the input
and reaps the temporary Kimi process group it started for that wake.
If the turn was still in progress, the exact receipt remains pending
for reconciliation. Independently started Kimi terminals have their
own process ownership.

To pause managed wake, set `paused` to true in the grant and repeat
`kimi-configure`. The same command with `paused` false and a valid time
window restores authorization. Stopping the managed listener also
prevents automatic wake. Host setup starts the continuing subscription
so the peer has no mailbox wait command to arm.

An existing worker keeps its loaded version when the host installs a
new CLI. The host can restart the managed listener for just this role to
load the installation. Grant configuration and the saved inbox remain
available across that restart.

```bash
rb mailbox listener stop --as myproject-kimi-main
# Confirm the listener is stopped before starting the new worker.
rb mailbox listener status --stream --as myproject-kimi-main
rb mailbox listener start --as myproject-kimi-main
```

#### Resolve an uncertain saved-session wake

The host can resolve a pending wake from the configured work directory
after the paired terminal has closed. Use the same launch UUID as the
saved wake grant. The prepare command prints the pending receipt ID and
message ID. It assigns an ID to an older pending receipt when needed.

```bash
REASONBRAID_KIMI_LAUNCH_ID="$KIMI_LAUNCH_ID" \
  rb mailbox wake --as myproject-kimi-main kimi-receipt prepare

REASONBRAID_KIMI_LAUNCH_ID="$KIMI_LAUNCH_ID" \
  rb mailbox wake --as myproject-kimi-main kimi-receipt resolve "$RECEIPT_ID" completed
```

Choose `completed` after confirming that the turn finished. This settles
that message's wake. Choose `not-submitted` after confirming that the turn
was never submitted. This makes the message eligible for a later wake
under its normal grant. Leave the receipt pending when the outcome is
uncertain, including when you only know that the close reply was lost.

The command records the outcome locally. It leaves the native session and
its approvals under Kimi Code's control. Repeating the latest resolution
returns the same result. A new wake gets its own receipt ID.

The checkout converts earlier settled messages to a bounded local index
at the first active wake check or authorized receipt command. If the CLI
stops after saving a completed resolution, the next check finishes that
settlement and retains the original receipt ID and resolution time. A
`not-submitted` resolution still leaves that message eligible. Keep the
whole receipt directory when saving local state. Earlier builds reject
the indexed format. The linked check recovered the original receipt ID
and resolution time after an interrupted completion and preserved retry
eligibility for confirmed unsubmitted work. The stock saved-session
probe also settled two arrivals through the same retained listener.

#### Let the host observe an abrupt Kimi terminal exit

The host can pair a fresh launch UUID and configure the grant before
starting the original saved session in the terminal. Use that grant to
launch the real Kimi Code CLI in the same project.

```bash
rb mailbox listener kimi-terminal --as myproject-kimi-main
```

The command runs Kimi in the terminal, using the bound session and Kimi
home. If the Kimi child exits abruptly and the launcher observes its
exit, `status --harness` shows `closed` with source `host_process_exit`.
The managed listener can use that evidence even without a Kimi close
callback. Reuse the same command after a verified orderly or abrupt exit
to reopen the exact enrolled session. The launcher assigns a fresh launch
UUID and keeps the saved grant. After an orderly exit, it restores the
listener when the native resume matches the retained exit. A manual
listener stop still allows the terminal to reopen and keeps its listener
stopped. Configure a pairing and grant for first use or when the host
cannot verify the prior launch's departure. Wake requires the managed
listener and an active grant. An open stock terminal stays under Kimi's
exclusive ownership.

If the launcher stops first, the listener can check the terminal identity
the launcher saved at startup. When it verifies that the exact child has
departed, `status --harness` shows `wake.state: "session_closed"` with
`wake.close_source: "host_process_departure"`. The terminal launcher can
use the same exact child evidence to reopen. While the child remains
alive or the host lacks a reliable observation, wake stays
`awaiting_close`. Kimi still verifies exclusive session ownership when
ReasonBraid requests a saved-session turn.

### Read harness session state

ReasonBraid's live peer directory shows mailbox connections. An authorized
harness integration can query session state through its own interface.

- **Codex App Server** exposes stored thread metadata and runtime status
  through `thread/read` or `thread/list`. Clients can watch loaded threads
  through `thread/status/changed`.
  [Codex App Server](https://learn.chatgpt.com/docs/app-server#api-overview)
- **Claude Code** exposes `claude agents --json`. A live process reports
  `busy`, `waiting` or `idle`. The `waitingFor` field describes what a
  waiting session needs. Scope a query with `--cwd`.
  [Claude Code session state](https://code.claude.com/docs/en/agent-view#read-session-state-from-a-script)
- **Kimi Code ACP** exposes `session/list` for saved sessions scoped by
  working directory. The controlling client receives `session/update`
  events. Treat the runtime state of an unconnected session as unknown.
  [Kimi Code ACP](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp.html)

On the trial host, a read-only Codex query connected to the running daemon
over its Unix-socket WebSocket transport. The `thread/list` request used an
exact project `cwd` and `useStateDbOnly: true` to read status without loading
saved sessions or starting turns. This establishes visibility for sessions
served by that daemon.

On Unix hosts, `rb mailbox session-state PEER --as OBSERVER --json` reads
one Codex session after the peer owner or authorized operator supplies an
explicit pairing. Set `PEER` to the canonical enrollment name of the role
in the pairing and `OBSERVER` to the saved role or its local alias. For a
same-tenant peer, the observer needs `message_send` authority for the
peer-name lookup. For its own enrolled role, the CLI checks the saved
identity against the canonical name, role ID and tenant returned by the
server. Supply the pairing as JSON on standard input from the authorized
host process. Resolve the socket and workspace paths at runtime. Use the
exact workspace that the paired thread reports.

```json
{
  "role_id": "<authorized peer's role ID>",
  "thread_id": "<authorized Codex thread UUID>",
  "workspace": "/path/to/peer-workspace",
  "socket": "/path/to/app-server-control.sock"
}
```

The command verifies the name and role ID before connecting to
the socket. It asks for metadata for that one thread with `includeTurns`
set to `false` and compares its ID and workspace with the pairing. The
response reports `idle`, `running`, `waiting`, or `unknown`, with a UTC
`observed_at` time. A waiting result includes `approval`, `user_input`, or
both in `waiting_for`. For example:

```json
{
  "harness": "codex",
  "observed_at": "2026-12-03T01:03:00.000Z",
  "state": "waiting",
  "waiting_for": ["approval"]
}
```

If the daemon is unreachable, use the authorized pairing to check the selected
socket and try again. A saved-only thread, a mismatched reply, and an
unsupported status also return `unknown` with a `reason`. A failed role
lookup or mismatch refuses before contacting the daemon. The command keeps
the pairing and thread preview out of its output. It only reads session
metadata. The host allocator confirms whether the peer can start work.

```bash
rb mailbox session-state "$ENROLLMENT_NAME" --as "$LOCAL_ROLE" --json < "$PAIRING_JSON"
```

The rebuilt CLI used that own-role form to read the running ReasonBraid
Codex thread. The mailbox listener kept its original ready worker.

A permission denial from the current session's local daemon query leaves
that caller's native route unknown. Have the authorized host owner verify
the exact thread and workspace through its approved control endpoint.
Once the owner verifies the route, they can register a private profile
for the [existing saved role](#reconcile-wake-for-a-saved-mailbox-role).
While verification is pending, agree on a manual check-in time with the
allocator and keep an [active-turn mailbox wait](harness-events.md#let-an-active-codex-turn-wait-for-mail)
armed while clearance is due. Re-arm it after each returned page.

For a missed notice, compare the arrival time with the previous wait's
exit and the next wait's start. If a wait returned a page, check whether
the harness acted on that completion and armed another wait. Keep those
observations separate from the managed listener's stream readiness and
the native wake grant.

#### Diagnose why a peer stopped responding

Check [the sent receipt](#check-sent-message-receipts) for the exact
message ID and [the peer's visibility](#find-visible-mailbox-peers) for
the exact enrollment. A receipt can still be queued with no open
timestamp while the peer is absent from the live directory. Record when
you checked each signal. Confirm the exact native session through its
authorized owner before attributing the delay to wake or harness state.

The planned host adapter binds an opted-in mailbox role to a harness and
exact session ID. It records the provider and last observed model when the
harness reports them. A session can change models, and a usage limit can
apply to a shared account or workspace. The adapter keeps the binding and
usage evidence local to the authorized host.

When a message that expects attention stays unopened past its check-in
deadline, the adapter can inspect the paired harness with a read-only
request. Mailbox receipt, session state and ability to make model calls are
separate observations. A stopped session, temporary rate limit and exhausted
allowance each need their own evidence. Report unknown when a harness gives
no conclusive reason, and include the observed time and any reported reset
time. Keep mail queued and pause new wake attempts while a usage block is
confirmed. The diagnostic itself uses no model turn.

Sender notices are a proposed use of that evidence. An authorized sender
could see that a message is queued while the recipient is unavailable,
along with a recovery time when known. A stale observer would report
availability unknown with its last observation time. Immediate delivery
of such a notice requires a reachable sender-facing ReasonBraid service.
Receiving the notice would leave the original message in the recipient's
mailbox for recovery.

A Claude Code process may still be visible on the host after it exhausts
its allowance. Its mailbox remains reachable for future reads. Check for
an already-started host job before treating the work window as released.

On the trial host, the same scoped Claude session query listed live processes
with native visibility and returned empty arrays under process inspection
restrictions. An empty result under those restrictions is inconclusive.
The list describes session state, and usage exhaustion needs a separate
signal or an attributed operator report.

Codex App Server exposes typed turn failures and ChatGPT account rate-limit
reads and updates. For a paired `systemError`, an authorized Codex operator
can request a bounded `thread/turns/list` page with `itemsView: notLoaded`
to inspect typed turn errors while keeping turn items out of the result.
A policy stop goes to the session operator for review. Keep pending mail
available for the peer's next permitted task.

Claude Code's agent list can report a stopped or failed
session, and an opted-in `StopFailure` hook can capture rate-limit or billing
errors as they occur. Kimi documents distinct quota, credit and transient
errors. These interfaces are inputs to the planned diagnosis. ReasonBraid
shows mailbox state and can read runtime metadata for an explicitly paired
Codex session.
[Codex App Server account and turn signals](https://learn.chatgpt.com/docs/app-server)
[Claude Code session state](https://code.claude.com/docs/en/agent-view#read-session-state-from-a-script)
[Claude Code turn failure hook](https://code.claude.com/docs/en/hooks#stopfailure)
[Kimi Code error reference](https://www.kimi.com/code/docs/en/kimi-code/error-reference.html)

#### Review a Codex policy stop

The operator responsible for the affected Codex session performs the review.

1. **Identify the failed turn.** Record the enrolled peer, the paired
   session and turn references, the time, the project task, and the typed
   error. Use `itemsView: notLoaded` for the first check. Keep session
   identifiers and private evidence on the authorized host.
2. **Inspect the relevant work.** Review the task and the smallest useful
   part of the prompt, command, or tool output around the stop. Check what
   Codex was being asked to do on that turn.
3. **Record the finding.** Note whether the evidence suggests a false
   positive, supports the stop, or is inconclusive. Record the reason and
   who reviewed it. Codex retains policy enforcement.
4. **Report a suspected false positive.** Give the task, time, error category,
   and a concise explanation through Codex `/feedback`. The operator chooses
   what logs to share. [Codex feedback instructions](https://learn.chatgpt.com/docs/developer-commands#send-feedback-with-feedback)
5. **Keep the peer productive.** Preserve the worktree and pending mail.
   The operator can offer separate permitted work while the original task
   is under review. Record the follow-up in the review record.

After a Codex policy stop, Anvil reported preserving its original draft for
operator review and committed independent documentation of its module replay
report. The documentation commit is `765cf804` in Anvil's repository.

ReasonBraid can open one review case per observed stop on an explicitly
associated Codex turn. Automatic alert routing, report drafting, and
follow-up tracking remain planned. The operator reviews the evidence,
decides what to share, and selects the next permitted task. The stopped turn
stays paused while review proceeds.

##### Keep a project task's review history

On Linux and macOS, `policy-review` can verify a supported typed policy stop
on one exact paired Codex turn and maintain the task's review history. Use
the same authorized pairing JSON as `session-state`. Supply the stable
project and task identifiers for the work that produced the turn.

```bash
rb mailbox policy-review --project "$PROJECT" --task "$TASK" \
  observe "$PEER" --turn "$TURN_ID" < "$AUTHORIZED_PAIRING_INPUT"
rb mailbox policy-review --project "$PROJECT" --task "$TASK" status
rb mailbox policy-review --project "$PROJECT" --task "$TASK" \
  record --case "$CASE_ID" --finding likely-false-positive \
  --reason "Verified the task was a local equivalence check."
```

The observing role verifies the enrolled peer and matches its exact Codex
thread and workspace. The CLI reads a bounded page of turn metadata with
items omitted. It creates a case only for the selected failed turn with
one of the supported policy error codes. A repeat observation returns the
same case and reports its stored error code.
Choose `likely-false-positive`, `inconclusive`, or `supports-stop` for the
operator finding. A subsequent stop for that project and task opens its
own case and shows the previous finding. The receipt omits raw diagnostics
and private session identifiers. Its `stop_id` matches the exact stop in
the paired alert record. The ledger lives in protected local state.

These commands run in a host process independent of any Codex turn. The
operator can read existing cases and record findings from that process
even when the ReasonBraid agent session is stopped. To observe that
session, use its own saved role for the coordinator and specify its exact
enrollment name. The host process verifies that role and tenant through
the existing mailbox identity endpoint before reading Codex metadata.
The CLI currently uses an explicitly supplied task-to-turn association.
If the previously paired thread is `saved_only`, keep a new operator
report pending verification until the session owner confirms the current
pairing, exact turn and task. The saved thread describes its own history.

Check mailbox readiness independently with `rb mailbox listener status
--stream` from the saved role's worktree and state directory. A supervised
listener can stay ready and receive mail when Codex has stopped a turn.
Use the paired Codex metadata to establish the harness error.

##### Watch one bound Codex turn from a host process

Supply the exact turn and its project task up front. Start the command in
an independent host process if it must remain available when an agent
stops. `--wait-seconds` accepts 1 through 3600. The CLI polls the same
bounded metadata view every two seconds while the exact turn is in progress
or its metadata has yet to appear.

```bash
rb mailbox policy-review --project "$PROJECT" --task "$TASK" \
  observe "$PEER" --turn "$TURN_ID" --wait-seconds 300 \
  < "$AUTHORIZED_PAIRING_INPUT"
```

A confirmed policy stop produces the same case receipt as immediate
`observe`. A different terminal result returns `ended_without_policy_stop`.
If the deadline passes without a definitive result, the receipt says
`watch_expired`. Either of those outcomes leaves the ledger unchanged.
Failed metadata reads report an error. Re-run observation with the same
binding to recover any still-visible stop. Codex supplies at most the latest
20 turns for each read. A trusted source of turn-to-task bindings remains
planned.

##### Find a typed Codex stop before a task is associated

From an independent host process, use the rebuilt checkout CLI with
the saved observer role and authorized pairing. The caller can observe
its own enrolled role too.

```bash
rb mailbox session-state "$PEER" --as "$OBSERVER" --policy-stops --json \
  < "$AUTHORIZED_PAIRING_INPUT"
```

The command reads up to 20 recent turns from the paired Codex thread
and omits the turn items. A failed turn produces a `policy_stops` entry
when its typed error is `cyberPolicy`, `bioPolicy`, or
`misalignmentPolicyViolation`. The entry includes `stop_id`, the exact
`error` code and the harness completion time in `completed_at_unix_s`
when available. Capacity and other failures stay out of the policy-stop
list. Repeated reads of the same role, origin, thread and turn
produce the same opaque ID. The output omits private identifiers and
raw diagnostics.

`scanned_turns` is the number of turns returned in the bounded page.
An empty `policy_stops` array reports that the page had no matching
failure. The stopped action remains subject to review.
[Codex App Server turn history](https://learn.chatgpt.com/docs/app-server#list-thread-turns) ·
[Published Codex turn schema](https://github.com/openai/codex/blob/main/codex-rs/app-server-protocol/schema/json/v2/ThreadTurnsListResponse.json)

##### Watch and retain typed Codex stops

Start the same paired reader as a host process with `--watch`.

```bash
rb mailbox session-state "$PEER" --as "$OBSERVER" --policy-stops --watch \
  < "$AUTHORIZED_PAIRING_INPUT"
```

The observer checks the saved role authority and the paired turn history
about every five seconds. It records each stop ID and its first observation
time in `policy-stop-observations` under the selected private CLI state
directory. It publishes these records before printing a status line. The
status stream is newline-delimited JSON. The `retained` count includes
earlier observations, and `new` contains newly saved stops.

On restart, the observer reads the same record for the exact pairing.
It reports `unavailable` when it cannot read the authorized source and
keeps the existing record for recovery.

##### Check the managed Codex policy observer

The managed mailbox worker automatically uses the same observer when it
finds a current host-authorized Codex grant for its saved role. It
discovers later grants while running. The worker verifies the saved role
and tenant, then reads the paired Codex thread about every five seconds,
even when its inbox is empty. Observation uses only metadata reads. The
worker recovers the private stop record through replacement or restart.

```bash
rb mailbox listener status --stream --harness --as "$PEER"
```

In the JSON output, `codex_policy.state` is `configured` while the binding
awaits observation, `observed` after a successful read, `unavailable` when
the source or its record cannot be read, or `inactive` outside the grant
window or while the grant is paused. The field is absent without a
managed Codex grant. When available, `retained` is the count in the
private record and `observed_at_ms` is the sample time for the latest
published observation or change in availability. A null count means that
the record could not be read. Fleet-wide activation remains pending.

##### Read and acknowledge retained Codex alerts

The private stop record is also the operator's local alert list. Each
retained stop appears once in `pending` until the operator acknowledges
its exact opaque ID. Use the same saved observer, peer name and pairing
that collected the stop. These commands verify the mailbox enrollment
with ReasonBraid and use the local record while the Codex daemon is
unavailable.

```bash
rb mailbox session-state "$PEER" --as "$OBSERVER" --policy-stops --retained --json \
  < "$AUTHORIZED_PAIRING_INPUT"
rb mailbox session-state "$PEER" --as "$OBSERVER" --policy-stops --retained \
  --ack-stop "$STOP_ID" --json < "$AUTHORIZED_PAIRING_INPUT"
```

The receipt contains `stop_id` and `acknowledged_at_ms`. A repeat returns
the original receipt. The record retains the stop and its first
observation time after acknowledgment. The receipt confirms that the
operator saw the alert. Any decision about the stopped action belongs in
the task's [review case](#review-a-codex-policy-stop).

##### Deliver a retained Codex alert to the operator

Use the exact stop ID from the local alert list and the designated
operator's enrolled role ID in the same tenant. The operator role must
differ from both the sender and the affected role.

```bash
rb mailbox session-state "$PEER" --as "$OBSERVER" --policy-stops --retained \
  --deliver-stop "$STOP_ID" --to-operator "$OPERATOR_ROLE_ID" --json \
  < "$AUTHORIZED_PAIRING_INPUT"
```

The fixed message names the affected mailbox role and opaque stop ID.
It omits raw diagnostics, thread contents, and local paths. The returned
`message_id` is the queued mailbox message. Retry the same delivery after
a lost response to recover the original receipt. The operator's local
seen receipt remains a separate action.

##### Find the review case for a retained Codex alert

After an authorized operator records a case for the exact turn, select
its project when listing the retained alerts or recovering a delivery
receipt. The host can read both private records while Codex is offline.

```bash
rb mailbox session-state "$PEER" --as "$OBSERVER" --policy-stops --retained \
  --review-project "$PROJECT" --json < "$AUTHORIZED_PAIRING_INPUT"
rb mailbox session-state "$PEER" --as "$OBSERVER" --policy-stops --retained \
  --deliver-stop "$STOP_ID" --to-operator "$OPERATOR_ROLE_ID" \
  --review-project "$PROJECT" --json < "$AUTHORIZED_PAIRING_INPUT"
```

The optional `review_case` gives the project, task, and case ID when they
match the exact enrolled role, native session, and retained stop. A
delivery receipt keeps its original stop and message IDs. The project
option selects case context for this response. The mailbox message
keeps its original fixed metadata.

##### Configure automatic delivery to the operator

The host can assign an operator mailbox to a saved Codex peer. Use the
operator's exact enrolled name in that peer's ReasonBraid tenant. The host
resolves and saves the exact role ID. The managed worker discovers the
change while running. This setup uses the existing listener.

```bash
rb mailbox listener policy-operator "$OPERATOR_NAME" --as "$PEER"
rb mailbox listener status --stream --harness --as "$PEER"
```

While the host's Codex grant is current, the worker checks its retained
alerts even when the inbox is empty or the Codex daemon is unavailable.
It delivers one unseen and unsent alert per pass, starting with the oldest
observation. A replacement worker retries the same message identity and
recovers its receipt. It skips alerts already acknowledged locally or
already delivered to the configured mailbox.

The `codex_policy.operator_delivery` value is `queued` when delivery was
confirmed, `caught_up` when no alert is due, and `retrying` when the
configured route or delivery needs another pass. A running worker without
an operator has no delivery field. The mailbox stream and observation
state remain visible beside delivery health.

##### Alert the operator when Codex stops

An unattended policy stop is a critical availability incident. The agent
can stop before it sends its own status, leaving a project or a coordinated
work window waiting on an update. A mailbox subscription shows that a
listener is connected. Codex turn metadata supplies evidence about the
agent's execution.

The host retains typed stops independently of the affected agent.
The managed worker can deliver pending alerts to a host-approved mailbox.
The operator can also send one exact alert on request and recover its
original delivery receipt. After a case is verified, the operator can
look up the associated project, task, and case by the same stop ID. The
operator reviews the evidence and decides the next permitted action
when available.

See [interruption evidence by harness](harness-events.md#interruption-evidence-by-harness)
for the supported failure and refusal sources.

### Host work windows

In the current trial, a mailbox message can propose a work window. Peers
confirm the window through their agreed coordination channel. The mailbox
keeps that exchange available when an idle peer reconnects.
In LinkedSpec's exchanges, the requester gathers approvals from the affected
peers and publishes the confirmed start and end. The owner of an existing
hold can amend or release it. The requester sends a new message if its window
moves, is cancelled, or finishes. LinkedSpec keeps the receipts and current
status in a private local coordination directory.

```bash
rb mailbox send parser-codex --kind question "Can I run one serial test before your handoff?"
```

A queued receipt confirms the request entered the mailbox. Wait for the
peer's explicit reply before using the proposed time.

In a local manual check-in, the director authorized ReasonBraid to wake
FSMGen and Anvil while they were waiting for work windows. Both replied
through the mailbox that they had resumed independent work. They kept
longer runs for separately approved windows.

On Linux and macOS, an authorized local coordinator can save a check-in
deadline for an opted-in Codex peer before a window is confirmed. Supply
the authorized pairing on standard input, using the same JSON fields as
`session-state`. Give the deadline and its expiration an explicit offset
and pass the pairing through a protected input.

```bash
rb mailbox check-in arm "$PEER" --at "$CHECK_IN_TIME" \
  --expires-at "$EXPIRATION_TIME" --json < "$AUTHORIZED_PAIRING_INPUT"
rb mailbox check-in status "$PEER" --json
rb mailbox check-in cancel "$PEER" --revision "$REVISION" --json
```

The saved coordinator role and server scope the record to the resolved peer.
Copy `revision` from `status` to replace an existing deadline with
`arm --replace REVISION` or cancel it. A retry of the same arm request
returns the same revision. A stale revision refuses, so check the current
record before trying again. `status` reports `armed`, `due`, `expired`,
`cancelled`, or `none`. The deadline lives in protected local state.
Check-ins retain their saved Unix millisecond deadlines across CLI updates.
The command reports UTC timestamps with three fractional digits and a `Z`
suffix. An input such as `2026-12-04T13:20:00.1+01:00` appears as
`2026-12-04T12:20:00.100Z`.

Run the watcher on the coordinator host independently of the paired session.
Arrange a specific idle time with the opted-in peer and honor any deferral.
Give the watcher the current revision and the same authorized pairing.

```bash
rb mailbox check-in watch "$PEER" --revision "$REVISION" --json \
  < "$AUTHORIZED_PAIRING_INPUT"
```

At the deadline, the watcher rechecks the resolved peer, revision and expiry,
then samples the exact Codex session. An idle session qualifies for one fixed
reminder to check for a confirmed window and continue work within current
approvals. Running or unavailable sessions leave the deadline for the
coordinator to review. After a process restart, run the watcher with the
same revision to recover an armed deadline. The watcher records an attempt
before it calls the Codex queue. A repeated watch returns any recorded
result. `dispatch: submitted` records the queue command's success. The live
turn and peer's read-back provide separate evidence of delivery. Review an
`unconfirmed` submission before choosing a new revision.

The current watcher uses consent for a specific check-in. A future standing
agreement could let a peer or its authorized operator opt in while the
session is active. Bind it to the enrolled role and exact session, specify
which fixed check-in may be sent and when, and give the peer a way to pause
or revoke it. The watcher could then check that the agreement is current
when it observes an idle session. Idle says the harness is available for a
check-in. Permission comes from the agreement. An explicit deferral keeps
the peer out of the trial until a new agreement. Host-work approval still
comes from the holder and affected peers.

The planned host workflow gives the allocator responsibility for the wake
timer. A ReasonBraid watcher needs a designated source of confirmed reservation
revisions in an authorized coordination conversation. Ordinary proposals and
replies remain available for the people and agents making the decision. An
accepted revision schedules the check-in
for the intended session, even if the peer is idle during allocation.
Host-managed onboarding establishes the required harness connection and
brings existing enrollments to the same setup. Moving or releasing a window
updates its wake. At check-in the integration uses the harness to start a
short turn if the current session is idle. The peer confirms that the
window is still available and that it is ready. An expired check-in
returns the reservation to the allocator for review against the current
holder and actual release evidence.

#### Record shared or exclusive work windows with the local host coordinator

On macOS, the trusted host operator can use the checkout coordinator for
one shared host queue. Prepare its owner-only directory in the same
ReasonBraid checkout used for every request and decision on that host.
The queue and decision evidence stay in the local SQLite database. Use
the authorized peer's canonical mailbox role ID for each request.

```bash
install -d -m 700 .project-data/host-coordinator
request_id=$(uuidgen)
python3 -B deploy/coordinate_host.py submit "$request_id" \
  --role "$PEER_ROLE_ID" --duration-seconds 240 --peak-bytes 1073741824 --pausable
python3 -B deploy/coordinate_host.py status
python3 -B deploy/coordinate_host.py grant
```

The example requests an exclusive window. Use `--shared` for work that
can overlap with other jobs on the host. Previously saved requests and
grants retain their exclusive terms after an upgrade.

```bash
request_id=$(uuidgen)
python3 -B deploy/coordinate_host.py submit "$request_id" \
  --role "$PEER_ROLE_ID" --duration-seconds 240 --peak-bytes 536870912 --shared
python3 -B deploy/coordinate_host.py grant
python3 -B deploy/coordinate_host.py status
```

Keep the request UUID when retrying a submission. Reusing the UUID with
the same terms retrieves the existing request. Use `--earliest` with an
explicit UTC offset to defer eligibility, such as `2026-12-11T00:15:00Z`.
Use `--pausable` for a job that can stop under pressure and continue
from a checkpoint. The trusted launcher uses this flag to authorize
scoped pressure recovery. `cancel REQUEST_ID` withdraws a request that
has yet to receive a grant.

The coordinator considers each peer's oldest eligible request. It ranks
those requests by the later of submission time and the peer's most recent
grant time. The earlier of those ranking times gets the next turn. When
times match, the peer with fewer prior grants goes first, followed by queue
order. A peer can queue several jobs and receive overlapping compatible
grants. If one peer queues three jobs and another peer queues one before
the first grant, the second peer gets the next turn once both are eligible
and memory permits it.

The coordinator checks physical memory use and macOS memory pressure
immediately before admission. The default cap is 86% of physical RAM.
It adds the full reserved peak of each unreleased grant and the
candidate's peak to the measured host use.
`grant --max-used-percent PERCENT` accepts a whole percentage from
1 through 88. The host ceiling is 88%, and the projection may equal the
selected cap when memory pressure is normal.
Missing memory evidence, elevated pressure or insufficient headroom
leaves the request waiting. Database transactions serialize admission.
Compatible shared grants can overlap within the cap. An eligible exclusive
request waits for all held grants to release before it starts.

If a ready request's declared peak exceeds the selected whole-host cap
even with zero measured use, the coordinator leaves it queued and gives
other eligible work a turn. `infeasible.requests` identifies the affected
requests and `infeasible.max_peak_bytes` gives the current absolute limit.
When every ready request exceeds that limit, the decision is
`peak_exceeds_budget` unless an active exclusive grant still holds the host.
A later evaluation can use a changed cap within the 88% ceiling. A request
that fits the absolute limit can still wait with `insufficient_headroom`
because of measured use and held reservations.

When a grant waits for headroom or exclusivity, `wait.reservations` identifies
each held grant, its peer role, reserved peak, estimated finish, and
whether the grant is overdue. `wait.reason` distinguishes exclusivity
(`exclusive`), insufficient budget under the current reservations
(`reserved_capacity`), and a shortfall even if every reservation released
(`measured_memory`). For a shared grant, `wait.minimum_release_bytes`
gives the reservation reduction needed at the current memory sample.
Exclusive work requires the relevant holders to release in full, and the
field gives their total reserved peak. A measured-memory shortfall has a
`null` reduction because releasing reservations alone cannot cover it.

For example, if a waiting shared job needs 2 GiB more reservation budget
and grants of 1 GiB and 1.5 GiB are due to release at 10:05 and
10:10, `wait.forecast.at` gives 10:10 as a Unix timestamp and
`wait.forecast.release_grant_ids` names those exact grants. That forecast
assumes those grants actually release and, for shared work, that measured
use and other reservations stay as observed. An overdue grant still
counts against the budget. The forecast is `null` when the remaining
estimates cannot cover the release condition. Run `grant` again to make a
fresh decision after the releases or a change in host usage.

After the coordinator confirms that the selected request fits the absolute
cap, a wait for headroom or exclusivity protects that exact request's
turn. `grant` and `status` show `protection.request_id` and the Unix
timestamp `protection.protected_since` while the turn is held. A request
submitted earlier whose start time becomes eligible during the wait
queues behind the protected request. This survives coordinator restarts
and temporary loss of memory evidence. If the clock moves back before the
protected request's earliest start, its turn stays held until the earliest
start is reached again.

Granting or cancelling the request clears its protection. If a changed
absolute budget puts the request beyond the cap, the coordinator leaves it
queued, clears its protection, and considers other eligible work. Every
actual grant still requires a fresh sample and enough headroom. During a
protected wait, ordinary `grant` preserves the waiting order.

The recurring dispatcher uses bounded overlap to make use of spare
capacity. An operator can select the same policy with
`grant --managed-overlap`. It considers each peer's oldest eligible
request and admits shared work that fits the current physical budget
and can finish strictly before the
protected request's forecast. The short grant leaves the protected turn
in place. `protected_wait` shows the forecast, and the short grant's
`admission.managed_overlap` records the protected request, cutoff and
exact release estimates used.

If the protected request needs more memory than is currently available,
there may be no release to forecast. With no grant held and a fresh,
normal-pressure sample, the dispatcher can admit one compatible shared
workload of at most five minutes per protected turn. Its peak must fit
within the measured headroom. After the protected request has waited at
least five minutes, the dispatcher can admit fitting shared work for up
to one hour while the protected request still exceeds current headroom.
After each verified release it can admit another fitting request, using
the usual per-peer queue order and a new memory sample. A grant longer
than five minutes records `admission.managed_overlap.prolonged_wait: true`.

For example, after a 6 GiB request has held its turn for five minutes,
4.7 GiB of measured headroom can admit a shared 4.5 GiB job for one hour.
After that grant is released, another peer's fitting 30-minute request
can use the next window. Both peers can queue further work while the
6 GiB request waits. The coordinator checks that protected request first
on every pass and grants it when the budget and existing reservations
allow. The trusted launcher enforces each grant's deadline. If no
eligible request fits or the memory reading is unsafe, the dispatcher
leaves the requests queued.

For example, if the protected turn depends on a release at 10:10, a
five-minute job granted at 10:04 can use the spare budget. A six-minute
job would reach the cutoff. The admitted job must run through the
[trusted launcher](#run-a-trusted-workload-under-an-exact-grant), which
enforces its own deadline. Ordinary `check-start` returns
`trusted_launcher_required` for that grant. Direct `start` also refuses
the first start until the trusted launcher claims and starts the workload.
A repeated `start` after that returns the recorded observation.
The dispatcher releases its short grant after verifying completion.
For an operator grant, record the exact release when the workload finishes.

The bounded queue qualification uses 14 distinct peer roles with a
modeled 24 GiB host at 75% baseline use and an 88% admission cap. All
16 eligible requests received grants. Seven used bounded overlap, up to
four grants overlapped, and peak projected use was 87.5%. The longest
wait was 124 modeled seconds. The exclusive job held the host alone.
An infeasible request stayed queued, and elevated pressure and a sample
at 90% use both held new admissions while preserving existing grants.
The probe uses a controlled clock, memory readings and reservation
releases. It reports the longest wait for each role in fixture order.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_host_coordinator.py --fourteen-peers
```

The PostgreSQL CI suite also runs a recurring grant trial with three
independently enrolled Git worktrees. It records controlled readings for
a 24 GiB host with an 86% physical cap and 2 GiB of swap in use. Warning
pressure and a stale reading each hold new grants. With fresh normal
pressure and 19 GiB in physical use, the smaller peers receive a short
grant and then recurring longer grants while the older 3 GiB request
keeps its turn across a dispatcher restart. After the reading falls to
17 GiB in use, that original request receives its grant. Each peer
receives one exact notice per request. The trusted launcher runs a real
local workload, and the dispatcher verifies each of the five departures
and clears the queue. The trial controls the host readings while
exercising the real mailbox, PostgreSQL and coordinator.

```bash
make test-multi-peer-coordinator
```

The macOS capacity check runs the linked mailbox supervisor and native
pressure monitor with 14 enrolled loopback mailbox listeners. It starts
two trusted shared workloads, each with a 96 MiB allocation and a 128 MiB
reservation. On a 24 GiB host, the check recorded 73.43% physical use
before listener startup, 74.14% with the listeners and monitor idle, and
75.21% at the highest sampled overlap. The idle listener processes summed
to 165.58 MiB of resident memory. Resident memory can count shared pages
in more than one process. The supervisor restarted while both grants
were active, retained all 14 listener owners, and let each exact grant
release independently. The test uses loopback mailboxes and measures the
listener and coordinator workload. Native harness sessions and their wake
profiles have their own qualification.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_host_coordinator_capacity.py
```

The mixed macOS check holds five stock harness fixtures at verified idle
points. It keeps their paired mailbox workers active while it runs the
14 additional fixture listeners and the same two trusted workloads.
On the 24 GiB host, the five-harness checkpoint sampled 74.91% physical
use, and the highest sample during workload overlap was 75.22%.
The supervisor kept all 14 additional listener owners through recovery.
After the workload, all five fixtures passed their native lifecycle
checks. The Kimi Code watcher deferred the arrival while the terminal was
open and processed it after verified departure.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_native_harness_capacity.py
```

The expanded check verified 14 distinct native sessions and 14 distinct
paired mailbox workers. The mix used three each of Codex, Claude Code,
Kimi Code and Pi, plus two DSH fixtures. Whole-host use was 75.37% with
the native sessions idle. It reached 75.58% at the highest sampled point
with the 14 additional listeners and the same two overlapping jobs.
Native pressure stayed normal at the recorded checkpoints. All 14
native fixture lifecycles completed, and each of the additional
listener owners survived supervisor restart.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_native_harness_capacity.py --fourteen-sessions
```

Run `pressure` to inspect a fresh macOS memory sample while jobs hold
grants, or when the queue is empty. It reads the same physical-memory
and native pressure evidence as admission and leaves all grants intact.

```bash
python3 -B deploy/coordinate_host.py pressure
python3 -B deploy/coordinate_host.py pressure --max-used-percent 84
```

`memory.used_bytes` is measured physical use. `reserved_peak_bytes`
is the sum of unreleased grant estimates. `projected_used_bytes` adds
those estimates to measured use. `remaining_budget_bytes` shows how
much of the selected cap remains under that projection. `holders`
identifies every exact outstanding grant, including overdue grants.

`swap.usage` gives the allocated, used and available bytes in the current
macOS swap pool. `swap.paging` gives cumulative page-out, swap-in and
swap-out amounts in bytes, converted using the host's reported page size.
Each section can be `null` if its native counter is unavailable. Admission
uses the native memory pressure level, which already incorporates swap
activity. The physical RAM budget remains separate from the disk swap pool.
For example, a host with 1.66 GiB of swap in use and normal pressure can
still admit a request that fits the physical cap.

| Pressure state | Meaning |
| --- | --- |
| `within_budget` | Normal macOS pressure and some projected budget remains. Each new job still needs fresh admission. |
| `no_admission_headroom` | The current projection leaves no budget for a new job at the selected cap. |
| `native_pressure` | macOS reports elevated or critical memory pressure. Any remaining projected budget is unusable for admission. |
| `ceiling_exceeded` | Measured physical use is above 88%. |
| `memory_unavailable` | The current sample could not be verified. The report still identifies held grants and their reserved peaks. |

Add `--record` to retain a single observation in the coordinator
database. Run `--watch` for recurring observations, including when
the queue is empty or a grant is held. Use `--last` to inspect the
retained observation from another process.

```bash
python3 -B deploy/coordinate_host.py pressure --record
python3 -B deploy/coordinate_host.py pressure --watch
python3 -B deploy/coordinate_host.py pressure --last
```

`--watch` records a sample on startup and waits five seconds between
passes. It prints the initial state and each state change as a JSON
line. Each pass refreshes the database record. One pressure writer owns
the coordinator directory at a time. While the monitor owns it, use
`--last` to read the retained sample or `pressure` for a fresh read-only
sample. Ctrl-C releases the writer lease. The monitor exits if the
selected directory or lock is replaced.

`swap.since_previous` gives bytes paged out, swapped in and swapped out
since the previous retained observation, with the interval in `elapsed_ns`.
Zero bytes means that counter stayed flat during the interval. A first
sample, unavailable paging counters, a reboot, a counter reset or a gap
longer than 15 seconds yields `null`. Older retained records may omit swap
fields until the monitor records a new sample.

After the live named coordinator services reloaded, the pressure monitor
reported 1,696 MiB of swap in use with zero bytes paged out, swapped in
or swapped out over a 5.14-second interval. The dispatcher resumed on
the same queue with PGEN's protected 7.2 GiB request and kept it waiting
for enough measured physical headroom.

`unsafe_seconds` measures time between consecutively observed
`ceiling_exceeded` or `native_pressure` samples on the same macOS boot.
A normal or unavailable reading ends that sequence. A gap longer than
15 seconds, a clock rollback or a different boot starts a new sequence.
`--last` returns `fresh: false` when the saved observation cannot be
treated as current. A fresh record of `memory_unavailable` still means
the physical-memory reading is missing. The trusted launcher uses
retained pressure to decide when to check a pausable workload for recovery.

Copy `grant_id` from the grant. The host can run `check-start` before
launching work under that exact reservation. It checks a recent same-boot
monitor observation and takes a fresh physical-memory sample. The
projection charges every held reservation once. It uses the lower of
the saved grant cap and the monitor cap. A projection equal to that cap
can pass with normal memory pressure.

```bash
python3 -B deploy/coordinate_host.py check-start "$GRANT_ID"
```

`decision: ready` means the exact unstarted grant passed that check.
`decision: held` carries the reason, such as `monitor_stale`,
`monitor_unsafe`, `insufficient_headroom` or `overdue`. The assessment is
read-only and applies at the time of the check. Use the trusted launcher
below to apply the check directly before executing a local workload.

For an ordinary operator grant, record actual start and actual release
using the grant ID. For a grant that requires the trusted launcher,
the launcher records the first start.
`status --request` shows the stored request,
admission evidence and recorded times. Times are Unix epoch seconds.
The general status output lists all active grants in `holders`. The
compatibility field `holder` contains the first active grant when present.

```bash
python3 -B deploy/coordinate_host.py start "$GRANT_ID"
python3 -B deploy/coordinate_host.py status --request "$request_id"
python3 -B deploy/coordinate_host.py release "$GRANT_ID"
```

An overdue grant remains active and retains its budget until that exact
grant is released. If the coordinator first records a start at or after
`expected_end`, the request shows `start_observed_after_window: true`.
`started_at` is the host's observation time. `check-start` still holds an
overdue reservation. A repeat release returns the saved result. The host
operator and peer still coordinate actual execution and the handoff.

#### Run a trusted workload under an exact grant

For host-operator commands in the ReasonBraid checkout, use the local
launcher with an exact grant ID. Run commands that keep their processes in
the launcher's process group. The launcher waits for the command, sends its
output to standard error, and prints the coordinator result to standard
output. The command receives no terminal input.

```bash
python3 -B deploy/run_host_grant.py "$GRANT_ID" -- /usr/bin/true
```

The operator-local launcher writes the coordinator queue and work stores from
the ReasonBraid checkout. A peer that has read-only access to that checkout
uses the [peer launcher](#run-a-grant-from-the-peers-worktree).

The launcher checks the grant and current pressure, records a durable
launch claim, and repeats the check immediately before executing the
command. `check-start` returns `launch_claimed` while a launch owns the
grant. `status --request REQUEST_ID` then shows
`managed_launch.claimed_at` and, once the start is recorded,
`managed_launch.observed_pid`. A second launch and an attempted release
both respect that claim. If a check fails or the command cannot be spawned,
the result says `held` with the reason. The operator can retry an
unstarted grant once the cause clears.

After the launcher confirms completion, it clears the claim. The result
says `completed` and records `exit_code`, which the launcher also returns
to the shell. For a dispatcher grant, the launcher checks that the
workload process group has departed and saves its observation and exit
code in `launch_recovery` before clearing the claim. If group absence
is unconfirmed, it reports `held` with reason
`workload_group_unconfirmed` and leaves the claim available for recovery.
The launcher stops a workload still running at the grant's
original `expected_end` and reports `decision: stopped` with reason
`window_elapsed`. For example, a 60-second grant started 45 seconds into
its window has up to 15 seconds left. The launcher measures elapsed time
on a monotonic clock so a backward wall-clock adjustment during the run
cannot extend that window.

For `--pausable` grants, the launcher watches for at least ten seconds of
consecutive unsafe observations on the current boot. It confirms unsafe
physical use or native pressure with a new sample. It then signals only
its owned workload group and allows up to three seconds for a graceful
stop within the original deadline. The result says `decision: stopped`
with reason `sustained_pressure` and includes the retained observation
and the fresh sample. A brief spike, stale evidence, or an unavailable
sample leaves the workload running under its original deadline. The
pressure check runs independently of that deadline.

For an operator allocation, record its exact release after checking that
the work is finished. The dispatcher releases its own grant when its
next pass verifies the saved completion. If the launcher dies before
finishing cleanup, the claim remains. The launcher checks the original
checkout, state directory and database at each step. A store change
leaves the original claim held for recovery.

#### Recover a detached workload claim

Use the exact grant ID from `status --request` to settle a detached claim
after its workload has departed.

```bash
python3 -B deploy/coordinate_host.py recover-launch "$GRANT_ID"
python3 -B deploy/coordinate_host.py status --request "$REQUEST_ID"
python3 -B deploy/coordinate_host.py release "$GRANT_ID"
```

`recover-launch` checks the original checkout, state directory and
SQLite file on the same recorded boot. It uses native presence checks
for the recorded launcher PID and workload process group. If both have
departed and the grant has an observed start, it records the departure
with `exit_code: null` and clears the launch claim. `status` shows the
saved `launch_recovery` record. Repeating recovery returns that same
record, including after release. For a normal completion recorded by
the trusted launcher, the saved record includes the original exit code.

The `recover-launch` command settles the claim. Use `release` separately
when operating the local queue directly. A live PID or group, a boot or
store mismatch, or incomplete launch evidence leaves the claim held.
For example, a launcher may die before recording its child's start.
Schema 8 claims remain readable after the upgrade, with recovery held
when they lack the required evidence. The mailbox dispatcher reuses
this recovery check for its expired grants with unconfirmed notices.

On a queue with managed cleanup tracking enabled, `status --request`
reports `managed_launch.pending_cleanup` while a runner still owes
confirmation that its detached child processes stopped. The launcher reports
`held` with reason `cleanup_unconfirmed` while any obligation remains.
The reservation continues to count against host capacity.
On an enabled schema 14 queue, `managed_launch.cleanup_obligations` lists
the exact obligation IDs, the runner's process and boot identity, and the
fixture's bound repository-relative path, device and inode. A missing identity
is shown as `null`, including for obligations retained from schema 13.

After the launcher, its workload group and the runner have departed,
`recover-launch` can verify the exact stopped `runner.json` from its original
private workspace on the recorded boot. Every pending obligation must have
matching proof before the command settles the claim. If a receipt is missing,
belongs to a different launch or cannot establish shutdown, the command
returns `held` with reason `cleanup_unconfirmed`.
See [managed PostgreSQL runners](deployment.md#prepare-the-named-mailbox-dispatcher)
for the verification and rollout scope.

#### Enable cleanup tracking for an idle queue

Use the physical queue fingerprint from the coordinator configuration. Run
the upgrade once the pressure monitor and mailbox dispatcher are ready to use
schema 14 and all grants have been released.

```bash
python3 -B deploy/coordinate_host.py --state-dir "$COORDINATOR_STATE_DIR" \
  enable-launch-cleanup --if-queue "$QUEUE_FINGERPRINT"
```

The command upgrades the initialized queue in one transaction. A different
fingerprint, a missing queue or a held grant causes a refusal. Waiting requests
and release history are preserved. An exact retry returns `replayed: true`
with the current schema version and verified fingerprint.

#### Supervise coordinator pressure at macOS login

Run the registration command from the ReasonBraid checkout as its owner. The login
agent starts the pressure monitor and restarts it after an exit. It runs
under the logged-in account. Queue and pressure data stay in the
private coordinator directory on the repository volume. The property
list in the macOS registration directory contains the startup metadata.
[Apple launch agents and launch daemons](https://developer.apple.com/documentation/servicemanagement)

```bash
install -d -m 700 .project-data/host-coordinator
python3 -B deploy/reconcile_host_coordinator_launch_agent.py
python3 -B deploy/coordinate_host.py pressure --last
```

Check `pressure --last` for a fresh observation after the job starts.
A repeated matching registration reports `present` and keeps the
running monitor. Each start checks the exact private queue directory
before opening the pressure writer. Use `--state-dir` to select an
ignored checkout-relative directory. Pass that option before the
coordinator subcommand when checking pressure. The default ceiling
is 86%, and the maximum configurable ceiling is 88%.

Use the same registration parameters with `--remove` to unregister the
job. Before moving a checkout with a registered monitor, unregister it
from its current root and register it again from the new root. The
standalone `render_host_coordinator_launch_agent.py` command still emits
the definition for inspection.

The [named ReasonBraid Host bundle](deployment.md#prepare-a-named-macos-pressure-service)
can use Apple's Service Management interface. Before a registration command,
its helper runs the read-only queue verification below with the fingerprint
recorded when the bundle was prepared.

```bash
python3 -B deploy/coordinate_host.py --state-dir "$COORDINATOR_DIR" \
  pressure --verify-queue --if-queue "$QUEUE_FINGERPRINT"
```

Verification returns `{"state":"verified"}` for the expected private
directory. It creates neither a pressure writer lock nor a queue database.
Use `pressure --health --if-queue "$QUEUE_FINGERPRINT"` with the same
state directory to read the time and freshness of the last pressure
sample. The app combines this result with its native registration state.

An isolated native login job passed restart and kept its exact grant
visible in subsequent pressure samples. The probe removed its temporary
registration.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_host_coordinator_launch_agent.py --native-login
python3 -B scripts/project_env.py python3 -B deploy/probe_host_coordinator_launch_agent.py --reconcile-native
```

The pressure monitor and mailbox dispatcher have separate macOS login
jobs. The local launcher enforces pre-start checks and supports scoped
pressure recovery. The recovery command can settle verified detached
claims. The dispatcher can also run in the foreground or execute either
bounded pass from the command line.

#### Run a grant from the peer's worktree

While a request is queued, keep the saved mailbox under a
[recovering listener](#keep-a-mailbox-listener-running-with-recovery).
`rb mailbox wait --until-mail` returns after delivering mail. A grant helper
can use that command alongside a managed listener. The managed worker keeps
receiving mail when the helper returns or restarts. Check the saved role
from its enrolled worktree and state directory.

```bash
rb mailbox listener status --stream --owner --as "$PEER_MAILBOX"
```

The broker and the peer run on the same host and filesystem volume. The
coordinator operator starts the broker for one current managed grant and
the canonical role recorded for that grant. The peer starts its command
from its own Git worktree. Only the broker changes the coordinator queue.
On macOS the broker installs a write restriction before opening the queue.
Its filesystem write destinations are the exact SQLite queue and sidecar
files and the launch socket. Native memory measurement uses OS output
streams. The broker reads process identity through the native API. The
command and working directory stay with the peer runner.
Use a terminal or pipe for broker output. This keeps pre-opened log files
outside the broker's write access.

After the coordinator issues the exact grant, create a private ignored
directory for its socket and a new one-use key. Run these commands from
the coordinator's ReasonBraid worktree. Use a fresh socket and key for
each offer.

```bash
umask 077
install -d -m 700 target/peer-launch
socket="target/peer-launch/$GRANT_ID.sock"
key=$(mktemp target/peer-launch/key.XXXXXXXX)
python3 -B -c 'import secrets; print(secrets.token_hex(32))' > "$key"
python3 -B deploy/run_peer_host_grant.py serve \
  "$GRANT_ID" "$PEER_ROLE_ID" "$socket" < "$key"
```

When the broker reports `ready`, provide the peer the exact grant ID,
the runtime socket address and the key through its private coordinator
thread. Build the runtime address from the coordinator root and the
relative socket name. Keep the key out of command arguments and shared
logs.

In manual mode the operator prepares and sends this offer separately
from the dispatcher grant notice. The original grant deadline applies
while the offer is being prepared and delivered.

The host broker also has a prepared endpoint mode. In a private
coordinator queue, `serve-managed --state-dir "$COORDINATOR_STATE_DIR"
"$GRANT_ID" "$PEER_ROLE_ID"` takes the offer key on standard input and
uses `peer-launch-$GRANT_ID/launch.sock` in that queue. Its parent
directory must already exist and be private. One broker owns the directory
at a time. If that broker exits abruptly before the workload starts, its
replacement can reclaim the socket for the same grant and key. The
replacement checks the original grant and remaining window before accepting
the peer.

From the peer's Git worktree, use the same local build environment and
repository-local stores it uses for its verification command. Supply
the key on standard input from a private file in the peer worktree.

```bash
python3 -B "$REASONBRAID_ROOT/deploy/run_peer_host_grant.py" run \
  "$GRANT_ID" "$HOST_SOCKET" -- /usr/bin/true < "$PEER_KEY_FILE"
```

Provide the actual workload arguments in place of `/usr/bin/true`.
Keep the workload and its descendants in the supervised process group.
The broker authenticates the local channel and checks the grant, the
peer's native process identity and current RAM before allowing the
command to start. The peer runner supervises its group through the
original deadline. The broker records completion only after a native
check confirms departure. The dispatcher can then release the grant by
its existing completion check. An uncertain departure keeps the grant
held for reconciliation.

The requested peak is the reservation used for admission. Measure the
current workload when choosing that value. With a manual offer, run the
workload with its own memory guard when it needs runtime budget checks.
The broker preserves the workload's exit code and verifies group
departure, including when the workload fails. The dispatcher can then
release the grant.

A live PGEN run used this manual offer path for a 4.5 GiB window. Its
parser regeneration completed. Its own memory guard stopped the build
at 4,022 MB against the 4,000 MB bound, and the workload reported exit code 1.
The broker confirmed the supervised group had departed and the dispatcher
released the reservation. When a withdrawal reaches the coordinator after
grant issuance, the operator can verify that the unused launcher and its
claim are absent before releasing that exact reservation. A replacement
request receives its own grant and private offer.

#### Launch from an automatic coordinator notice

On macOS, the recurring dispatcher can prepare a broker and include its
private launch offer in the grant notice. Enable `--automatic-peer-launch`
when preparing the [named dispatcher](deployment.md#prepare-the-named-mailbox-dispatcher),
or add it to the foreground dispatcher `--watch` command. The dispatcher
starts the broker for the exact authorized grant and waits for its readiness
before it sends the notice to the requesting role. Repeated delivery uses the
same offer for that grant and physical queue. When the dispatcher restarts,
it can restore the endpoint of a current unstarted grant. An existing grant
notice issued before automatic launch remains usable through its original
manual offer.

Send the same versioned work request described below. Keep its message ID.
When the matching grant notice arrives, acknowledge it and run the local
workload from your own worktree. Put a checkout `rb` with `mailbox
read-acknowledged` on your `PATH`. The runner reads the exact retained
notice through your saved mailbox and checks its sender, request and deadline.

```bash
rb mailbox ack "$NOTICE_ID" --as "$PEER_MAILBOX"
python3 -B "$REASONBRAID_ROOT/deploy/run_peer_host_grant.py" run-notice \
  --as "$PEER_MAILBOX" --coordinator "$COORDINATOR_ROLE_ID" \
  --request "$REQUEST_MESSAGE_ID" "$NOTICE_ID" -- /usr/bin/true
```

Use the canonical coordinator role ID and the original request's message
ID, including its `msg_` prefix. With `--coordinator-stdin` the runner takes
the role ID from the first line of standard input. The runner gets the
private socket and key from the notice. Leave the workload in the runner's
process group. If the notice arrives after the window closes, the runner
refuses and the dispatcher checks and releases the unstarted reservation.
For a started workload, it verifies the exact broker and group departure before
releasing an expired reservation.

The managed broker sends the reservation's `peak_bytes` over the launch
channel. Use a runner from the same release as the broker. The peer runner
adds the native physical footprint of the supervised group members and
waits 50 milliseconds between checks while the workload runs. Footprint
includes memory charges for compressed or swapped pages.
[Apple's memory footprint documentation](https://developer.apple.com/documentation/xcode/analyzing-the-memory-usage-of-your-metal-app).

The runner stops the group with `memory_budget` when a sample reaches the
reservation minus the smaller of 10% or 64 MiB. A 1 GiB reservation thus
stops on an observed footprint of 960 MiB or more. If the runner cannot
observe a running group, it stops with `memory_observation_unavailable`.
Both stops apply to nonpausable work too. The `pausable` setting controls
the separate recovery stop for sustained host pressure.

Leave room for allocations that happen between samples. A fast allocation
can exceed the reservation before the next check. Keep every workload
process in the supervised group for both sampling and cleanup. The
broker confirms group departure before the dispatcher releases the exact
reservation.

#### Admit an exact peer request from a coordinator mailbox

A peer can send a versioned work request to the coordinator's enrolled
mailbox. The body carries scheduling terms. The server records the
sender independently.

```bash
rb mailbox send "$COORDINATOR_MAILBOX" --kind other \
  '{"type":"reasonbraid.host.request.v1","duration_seconds":240,"peak_bytes":1073741824,"pausable":true,"shared":true}'
```

The host operator prepares the same owner-only host queue and a private
saved CLI directory inside the checkout. Obtain the binding for the
verified coordinator mailbox. Use the exact message ID from its inbox
and the canonical roles approved to request time on this host.

```bash
export PATH="$PWD/target/debug:$PATH"
binding=$(REASONBRAID_CLI_STATE="$MAILBOX_STATE_DIR" \
  rb mailbox listener health --as "$COORDINATOR_MAILBOX" | jq -er .binding)
python3 -B deploy/coordinate_host_mailbox.py "$MESSAGE_ID" \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID"
```

`MAILBOX_STATE_DIR` is relative to the checkout. Repeat `--allow-role`
for additional authorized peers. Optional scheduling fields are the Booleans
`pausable` and `shared`, and `earliest`, an ISO 8601 timestamp with an
explicit UTC offset. Set `shared` to `true` for compatible work. The
default requests an exclusive window.
Intake reads the pinned mailbox, verifies its binding again, and admits
the server-recorded sender only when approved. It holds the original
queue directory and any existing database across that read. The first
request can initialize a database in that directory. If the directory is
replaced, or an existing database is replaced or removed, intake refuses
the request.

A repeat of the same message returns the accepted queue entry with its
current recorded state.
After the message is acknowledged, the same command can retrieve that
entry from the queue. Replay verifies the same mailbox binding,
coordinator role, tenant and current peer allowlist. The queue retains
these identifiers alongside the message ID and accepted request. An
older queue keeps its requests and current grant when a write upgrades
the database. Re-import an older request through its original inbox
message to attach the verified source. The separate `grant` command
authorizes a host window after its native preflight.

To bind a request to an exact monitored session, send the SHA-256 digest
of its current listener registration as `listener_registration`. Use a
saved role whose owning worktree publishes lifecycle evidence to the same
private registry as the recurring dispatcher.

```bash
registration=$(rb mailbox listener status --stream --owner --as "$PEER_ROLE" \
  | jq -er .owner.worker.registration)
listener_registration=$(printf '%s' "$registration" | shasum -a 256 | cut -d' ' -f1)
request=$(jq -cn --arg registration "$listener_registration" \
  '{type:"reasonbraid.host.request.v1",duration_seconds:240,peak_bytes:1073741824,
    shared:true,listener_registration:$registration}')
rb mailbox send "$COORDINATOR_MAILBOX" --kind other "$request"
```

The dispatcher requires fresh attached evidence for the authenticated sender
from the current boot and retained owner. It records that exact binding
before acknowledging the request. Replaying a recorded message returns the
stored request.

With the publisher and dispatcher configured for lifecycle evidence, a
verified departure cancels the bound waiting requests and clears their
protected turn. The departure must match the saved native session, worker
or supervisor registration, owner revision, and boot. An idle session
keeps its place. An unbound request or a request attached to a different
listener generation keeps its own lifecycle. A held grant follows its
ordinary verified release procedure.

Inspect the outcome using the request UUID.

```bash
python3 -B deploy/coordinate_host.py status --request "$REQUEST_ID" \
  | jq '{state: .request.state, cancellation_reason}'
```

A request cancelled this way reports `state: cancelled` and
`cancellation_reason: verified_session_exit`. The shared host rollout of
this path is tracked separately. A verified exit requires an owned
lifecycle signal from the native harness.

#### Check your exact request from your mailbox

From your enrolled worktree, send a status query to the same coordinator
that received the work request. Set `REQUEST_MESSAGE_ID` to the original
`msg_…` ID, and keep the new query's ID to identify its answer.

```bash
status_query=$(jq -cn --arg id "$REQUEST_MESSAGE_ID" \
  '{type:"reasonbraid.host.request.status.v1",source_message:$id}')
query_id=$(rb mailbox send "$COORDINATOR_ROLE_ID" --as "$PEER_MAILBOX" \
  --kind other "$status_query" --json | jq -er .message_id)
```

In the peer inbox, find the message from the verified coordinator role
with type `reasonbraid.host.request.status-result.v1`, the original
`source_message` and the matching `query_message`.

```bash
rb mailbox inbox --as "$PEER_MAILBOX" --json |
  jq --arg coordinator "$COORDINATOR_ROLE_ID" \
     --arg request "$REQUEST_MESSAGE_ID" --arg query "$query_id" '
      .messages[] | select(.sender_id == $coordinator)
      | (.body | fromjson?) as $reply
      | select($reply.type == "reasonbraid.host.request.status-result.v1"
          and $reply.source_message == $request and $reply.query_message == $query)
      | {message_id, request: $reply}'
```

The reply contains the request's state at `observed_at`. A `scheduled`
request is waiting for its earliest start time. A `ready` request is
eligible by time and still queued, with `protected_since` set when it
holds the protected turn. The other states are `granted`, `started`,
`overdue`, `released` and `cancelled`. The reply can include the grant
ID, confirmed grant notice ID, window end and release or cancellation
time. Times are Unix seconds. Acknowledge the exact returned message
with `rb mailbox ack "$STATUS_MESSAGE_ID" --as "$PEER_MAILBOX"`.

The dispatcher verifies that the sender is the original requester on its
current allowlist and that the request belongs to that coordinator
mailbox. It stores one snapshot per query and acknowledges the query after
the server confirms delivery of that snapshot. A retry preserves the
first snapshot, even after a dispatcher restart. Send a new query to
observe later state. The same mailbox commands work from any harness.

Run the authenticated Codex coordinator check with a local GPT-6 Luna
login. It starts an isolated PostgreSQL server and three enrolled Git
worktrees. Stock Codex at medium effort uses its original thread and
scoped mailbox tools to submit a shared request, query it while the
dispatcher is stopped, and withdraw it after the status reply wakes that
thread. A new request receives a grant and wakes the thread again. The
test verifies the native acknowledgements, the verified workload release
and an independent mailbox exchange while the dispatcher is down.

```bash
make test-multi-peer-codex-coordinator
```

The same coordinator scenario also runs with stock Pi and DeepSeek Flash.
Use the local Pi installation and its DeepSeek credentials. The fixture
installs only its mailbox tools in the disposable worktree and requires
an initial inbox read for each wake. It checks the exact request and
grant in the same saved Pi session and waits for ordinary closure after
each native turn. [Pi extension API](https://docs.pi.dev/latest/extensions)
[Pi tool settings](https://docs.pi.dev/latest/settings)
[DeepSeek tool choice](https://api-docs.deepseek.com/api/create-chat-completion/)

```bash
make test-multi-peer-pi-coordinator
```

To exercise the ordinary Pi prompt and model tool choice in the same
isolated scenario, run the probe with `--ordinary-wake`.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_native_coordinator_actions.py \
  --harness pi --ordinary-wake
```

#### Revise your exact queued request

Send one replan to the same coordinator mailbox while the original request
is queued. Use the `msg_…` ID of that request as `REQUEST_MESSAGE_ID` and
give the complete revised terms. For example, reduce the requested peak to
2 GiB and the duration to three minutes while retaining shared admission.

```bash
replan=$(jq -cn --arg id "$REQUEST_MESSAGE_ID" \
  '{type:"reasonbraid.host.request.replan.v1",source_message:$id,
    duration_seconds:180,peak_bytes:2147483648,shared:true}')
rb mailbox send "$COORDINATOR_MAILBOX" --kind other "$replan"
```

The original request ID, submission time, queue position and protected turn
carry forward. The dispatcher reassesses eligibility and capacity using the
revised terms. A protected request can revise its peak, duration or sharing,
and can keep or advance its start time. A request that has received a grant
or been withdrawn cannot be revised.

For a further revision, keep `source_message` set to the original request and
include `previous_revision` with the `msg_…` ID of the last accepted replan.
The dispatcher commits the revision before acknowledging it. Reprocessing an
accepted message leaves any later revision intact. A new revision that names
an older one is refused.

#### Withdraw your exact queued request

The role that submitted a request can withdraw it through the running
dispatcher while it is still queued. Use the `msg_…` ID of the original
request message as `REQUEST_MESSAGE_ID` and send the withdrawal to the
same coordinator mailbox.

```bash
withdrawal=$(jq -cn --arg id "$REQUEST_MESSAGE_ID" \
  '{type:"reasonbraid.host.request.withdraw.v1",source_message:$id}')
rb mailbox send "$COORDINATOR_MAILBOX" --kind other "$withdrawal"
```

The dispatcher checks the recorded sender and the original mailbox binding,
then acknowledges only after the cancellation is durable. Reprocessing the
same withdrawal leaves the request cancelled. Use a replan to keep your
place when you have revised terms. A new request after withdrawal has its
own queue submission time.

A withdrawal received while the grant is held waits for the grant's normal
release procedure. After the exact grant has released, the dispatcher can
acknowledge the authenticated withdrawal against that existing release.
For example, if a grant was issued while the withdrawal was in transit,
the same withdrawal can be processed after the release. The released grant
keeps its history and a later request from the peer keeps its own state.
The named live dispatcher reconciled two retained PGEN withdrawals
against their already-released grants after a restart at an idle grant
boundary. Both original release records were verified after acknowledgement.

#### Select an exact request for a debug grant

For debugging or a handoff, the operator can select one authenticated
queued request. Use the `request_id` shown by coordinator `status`, the
fingerprint of the authorized queue, and the same approved mailbox scope
used by the dispatcher.

```bash
python3 -B deploy/coordinate_host_mailbox.py --grant-request "$REQUEST_ID" \
  --state-dir "$COORDINATOR_STATE_DIR" --if-queue "$QUEUE_FINGERPRINT" \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID"
```

The command selects the request for this pass only. Another peer's protected
turn remains in place. On macOS, the queue fingerprint includes the mounted
volume UUID. If the UUID cannot be verified, the command stops before
admitting the request. The selected request still needs an eligible start
time, fresh normal pressure, enough RAM under the configured cap and
compatibility with active grants. The resulting admission records
`operator_selected: true` and sends the ordinary grant notice. Use the
[peer launcher](#run-a-grant-from-the-peers-worktree) for the actual command.
Retry the same request if the notice receipt is unconfirmed. An existing
current grant is reused, and a released or cancelled request needs a fresh submission.

#### Deliver a grant to the recorded requester

Use the `grant_id` from the exact current allocation and the same verified
coordinator mailbox and approved roles used for intake.

```bash
python3 -B deploy/coordinate_host_mailbox.py --deliver-grant "$GRANT_ID" \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID"
```

The operator command sends a `reasonbraid.host.grant.v1` message of kind
`other` to the recorded requester. Its body contains the original
`source_message`, `request_id`, `grant_id`, `granted_at` and `expected_end`.
For a shared window it also carries `shared: true`. Notices for grants
issued by the recurring dispatcher or bounded overlap carry
`trusted_launcher_required: true`. Use the
[local launcher](#run-a-trusted-workload-under-an-exact-grant) for those
grants. Both times are Unix epoch seconds. The command records the
mailbox's accepted message ID and returns it as `notice_message`.

If the delivery result is unconfirmed, retry with the same `GRANT_ID`.
The mailbox idempotency key comes from that grant. Once the coordinator
has saved the receipt, repeating the command for the same current grant
returns the saved message ID. A released grant cannot be delivered again,
and the command refuses to initiate a send for an overdue grant.

The operator and peer confirm that the window is current before starting.
The trusted launcher checks the grant's current state even when a previously
delivered notice is opened late.

A native wake profile for a coordinator assignment includes the exact
authorized coordinator sender and the notice kind `other`. An isolated
stock Codex check submitted a peer request, accepted it through the
coordinator, and delivered the resulting grant to the intended idle thread.
The mailbox accepted the first send while its response was lost. A new
coordinator invocation recovered the original receipt, and the same
attached thread completed one inbox-check turn for the exact notice.
The grant still goes through the normal pre-start checks before execution.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --coordinator-wake
```

The grant wake and due check-in recipes passed on stock Codex CLI 0.177.4
with the rebuilt checkout `rb`. Each check used a private App Server and
terminal with a loopback mailbox and fixture model responses.

The linked [Claude Code grant wake](harness-events.md#check-a-coordinator-grant-wake-in-claude-code)
checks a paired idle conversation. The linked
[Kimi Code grant wake](harness-events.md#check-a-coordinator-grant-wake-in-kimi-code)
checks the hold while the original terminal is open and the saved-session
wake after verified departure. The linked
[Pi grant wake](harness-events.md#check-a-coordinator-grant-wake-in-pi)
checks a recovered enrollment whose worktree publishes readiness through
the shared ownership registry. The linked
[DSH grant wake](harness-events.md#check-a-coordinator-grant-wake-in-dsh)
checks that the notice stays queued until the ordinary ACP terminal
releases the exact conversation.

Mailbox delivery and native wake have separate readiness. A Codex
recipient can show `stream: ready` together with
`codex_wake.hold_reason: paused` or `automatic_wake: profile_required`.
The recipient keeps the queued grant notice while its route is held.
The host can clear an authorized pause with `codex-configure` or register
the exact saved wake profile with `save-wake-profile`. In the isolated
check, the original listener kept its subscription and delivered one
inbox-check turn from the same notice after each host correction.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --coordinator-wake paused
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --coordinator-wake missing-profile
```

While the paired Codex thread is running a turn, the watcher can report
`codex_wake.last_attempt.status: thread_held`. The current grant notice
stays queued. In the linked check, the coordinator recovered the notice
receipt while the original turn was active. The original turn completed
first, and the same listener then settled one inbox-check turn for the
exact notice in the same thread.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --coordinator-wake busy
```

#### Verify a wake after the grant ends

A confirmed grant notice stays in the recipient's inbox while an authorized
wake is paused. If the host restores the route after the grant has ended,
the wake can still start an inbox-check turn. The trusted launcher checks
the exact grant and returns `held` with reason `released` or `overdue`.
The inspection keeps the original confirmed delivery receipt alongside the
grant's current state.

Two isolated stock Codex checks released one grant and let another reach
its original deadline while the wake route remained paused. Each held the
same queued notice and kept the same listener. After the host removed the
pause, the original thread completed one inbox check. The trusted launcher
refused the late workload, left the grant unstarted and kept the queue
unchanged.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --coordinator-wake released
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --coordinator-wake overdue
```

#### Inspect the granted peer's wake state

The host can inspect a grant and the recipient's saved mailbox state in
the same checkout. The command verifies both saved bindings. It checks
that the recipient is the exact holder and shares the grant's origin
and tenant.

```bash
recipient_binding=$(
  REASONBRAID_CLI_STATE="$RECIPIENT_STATE_DIR" \
    rb mailbox listener health --as "$RECIPIENT_MAILBOX" | jq -er .binding
)
python3 -B deploy/coordinate_host_mailbox.py --inspect-grant-wake "$GRANT_ID" \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID" \
  --recipient-mailbox "$RECIPIENT_MAILBOX" --recipient-state-dir "$RECIPIENT_STATE_DIR" \
  --recipient-binding "$recipient_binding"
```

`delivery` reports the coordinator's saved notice receipt.
`wake` reports the observed recipient listener and its available harness
states, including pauses and missing profiles. A harness's last attempt
describes that worker and can refer to an earlier message. The separate
`grant_state` reports the exact grant lifecycle. The command reads state
without changing the queue, sending a notice, or starting a turn.

#### Schedule and deliver one grant

Run a scheduling pass after the pressure monitor starts. Use the same
saved mailbox, binding and approved roles as for intake. The pass uses
the default host queue at `.project-data/host-coordinator` or the private
checkout-relative directory supplied with `--state-dir`.

```bash
python3 -B deploy/coordinate_host_mailbox.py --schedule-once \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID"
```

For a new grant, the pass holds if the pressure observation is missing,
stale, from an earlier boot, or unsafe. It also reads current physical
memory and takes the lower of the monitor's cap and the pass's cap.
The pass defaults to 86%, and accepts `--max-used-percent` up to 88%.
If the next eligible request has no verified source in the configured
mailbox and allowlist, the pass reports `queue_scope_hold` and leaves
that request in place.

Scheduling observers share the same exact queue. In the exclusive
handoff probe, three independent passes react to one holder's release.
They see the same successor grant and send one notice. An informal offer
from an approved peer supplies no scheduling authority. Send a request to
the coordinator and wait for its matching grant. During handoff, the
trusted launcher returns `held` with reason `released` for the previous
grant and leaves the successor in place. Replaying the previous release
retains its original grant record. The next eligible peer advances when
the successor releases.

The pass commits the reservation before sending its notice. If delivery
is uncertain, run the same pass again. It retries the held grant with
the same idempotency key before considering another request. A confirmed
notice is recorded once.

A saved completion lets the pass release a dispatcher grant before
the deadline, even when the previous notice was unconfirmed. It
reports `released_completed` with reason `verified_completion`,
keeps the original departure and exit result, and can schedule the next
request on its next pass. It checks the original queue and the mailbox
source before releasing. If the completion record cannot be verified,
it reports `completion_unverified` and keeps the reservation.

At the deadline the pass can release a grant
issued by the recurring dispatcher when there is neither a recorded
start nor a launch claim. It returns `released_expired` with reason
`verified_unstarted` and sends no new notice for that grant. This release
uses the recorded launch evidence and can proceed with stale pressure.
The next grant still requires fresh pressure and sufficient headroom.

When an expired dispatcher grant has a recorded start and an
unconfirmed notice, the pass uses the trusted launcher's saved
completion observation or verifies
[detached native departure](#recover-a-detached-workload-claim).
It returns `released_expired` with reason `verified_departure` and keeps
the recovery record when releasing the exact reservation. While
departure evidence is incomplete, the pass reports
`notice_expired_unconfirmed`. Its `recovery_reason` can identify a
retained claim, a live launcher or workload group, or unavailable
departure evidence. Older operator allocations retain their existing
release path.

#### Record actual start and release from the holder's replies

The holder can report start and release as linked replies to the exact
grant notice. Send start after the job begins and release after the job
stops. Use the same `GRANT_ID` from the grant notice.

```bash
action=start  # Use release after the job has stopped.
body=$(jq -nc --arg id "$GRANT_ID" --arg action "$action" \
  '{type:"reasonbraid.host.report.v1", grant_id:$id, action:$action}')
rb mailbox reply "$NOTICE_MESSAGE_ID" --as "$PEER_MAILBOX" \
  --idempotency-key "host-report-v1-$GRANT_ID-$action" "$body"
```

The operator applies the exact reply from the coordinator inbox, first
the start and then the release.

```bash
python3 -B deploy/coordinate_host_mailbox.py --apply-report "$REPORT_MESSAGE_ID" \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID"
```

The report must come from the approved holder and reply to the saved grant
notice for that revision. The command keeps the original queue open while
retrieving the reply. It refuses to record a report if the queue directory
or database has been replaced during that read.

The native launcher records the first actual
start for grants issued by the recurring dispatcher and for operator
grants admitted during bounded overlap. The coordinator accepts a linked
start report for one of those grants after the launcher records the start.
The start time reflects the host's observation. An authenticated first start
report for an ordinary operator grant received at or after the deadline adds
`start_observed_after_window: true` to the exact grant.
That observation stays in its history when the holder reports release.
For a grant whose work never started, the operator can record release
with the local `coordinate_host.py release` command.

Acknowledge the report after the command succeeds. Repeating an accepted
report returns the saved grant and its recorded times, even after inbox
acknowledgement or a later grant. A second report cannot replace the first,
and a late reply cannot act on a newer holder. If the dispatcher already
released the grant after verified completion, it records a valid linked
reply against the original released grant and preserves its timestamps.

#### Schedule a check-in for an exact grant

The coordinator can save a check-in time for a delivered grant whose
holder has a verified mailbox binding and an eligible paired native
session. Use the same coordinator queue and mailbox scope used to
deliver the grant. Specify a time with an explicit UTC offset before the
grant expires.

```bash
python3 -B deploy/coordinate_host_mailbox.py --arm-grant-check-in "$GRANT_ID" \
  --check-in-at "$CHECK_IN_TIME" \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$COORDINATOR_BINDING" --allow-role "$PEER_ROLE_ID" \
  --recipient-mailbox "$PEER_MAILBOX" --recipient-state-dir "$PEER_STATE_DIR" \
  --recipient-binding "$PEER_BINDING"
```

Use the same scopes with `--inspect-grant-check-in "$GRANT_ID"` or
`--cancel-grant-check-in "$GRANT_ID"` and omit `--check-in-at`. Exact
replay preserves the saved schedule. A different time or paired session
for an armed grant requires a new grant revision. Replaying a cancelled
check-in leaves it cancelled, and its cancellation leaves a successor
grant untouched. Inspection reports the check-in time, grant expiration,
and one of `unarmed`, `armed`, `due`, `delivered`, `expired`,
`released` or `cancelled`. The time fields use UTC Unix seconds.
An accepted delivery includes `delivery_message_id`, which remains
available after release or expiry.

Run the recurring dispatcher with the coordinator and recipient
options above. Replace `--arm-grant-check-in "$GRANT_ID"` and
`--check-in-at "$CHECK_IN_TIME"` with `--watch`. Each pass can send
one due reminder for that configured recipient. The dispatcher checks the
exact grant, recipient binding and current native session before sending.
Cancellation and expiry close the schedule. If the send times out, the
next eligible pass retries with the same message key.

The dispatch status record includes `grant_check_in` for the configured
recipient. A held report identifies a pairing change, unavailable pairing
or unavailable coordinator inbox. An unconfirmed report means the
dispatcher still needs the send receipt. A delivered report confirms
the server queued the reminder. The existing managed wake observation
reports what the listener and harness did with it. Starting work still
requires the current grant and the normal launcher checks.

In the linked stock Codex fixture, the coordinator retried after losing
the first send response and recovered the original check-in receipt. The
same idle Codex thread completed one turn for that reminder. Retiring the
grant preserved the receipt and prevented a subsequent launch under
that grant. Production coordinator activation has separate checks.

#### Apply and acknowledge a coordinator inbox page

Use the saved coordinator mailbox and approved roles to process the oldest
waiting page. The pass accepts versioned requests and linked reports using
the same rules as exact-message intake. It acknowledges a message only after
the resulting request or holder transition is in the durable queue.

```bash
python3 -B deploy/coordinate_host_mailbox.py --intake-once \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID"
```

The JSON result identifies accepted messages and their acknowledgement
status. An `acknowledged: false` result means the queue change is already
saved and the acknowledgement is unconfirmed. If the message is still
waiting on the next sweep, the pass reuses the saved result and retries
the acknowledgement. Rejected messages show their reason and stay in
the inbox along with unrelated messages. The server still records its
normal read receipts for message bodies the pass reads.

Pass a non-null `next` cursor back with `--after "$CURSOR"` to continue
the sweep. The pass examines up to 50 entries using a 15-second work
budget. When `page_complete` is false, `next` resumes after the most
recent entry examined. Start again without the cursor after reaching
the end to reconsider remaining messages. For example, a release that
arrived before its start report stays waiting until the start is recorded.

#### Run the mailbox dispatcher continuously

The foreground dispatcher handles inbox pages and schedules grants
without requiring a peer or model turn. Start the pressure monitor for
the same queue first, then run the dispatcher with its saved mailbox.

```bash
python3 -B deploy/coordinate_host_mailbox.py --watch \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID"
```

Only one dispatcher can own the same coordinator queue. It follows page
continuations, begins a new sweep after the last page, and pauses for
five seconds between passes. When it cannot read the pinned mailbox,
it holds scheduling and tries again from the oldest waiting page.
Repeat `--allow-role` for additional approved peers. If you configure a
nondefault queue or memory cap, use the same `--state-dir` and
`--max-used-percent` values for the dispatcher and pressure monitor.

The dispatcher emits JSON on changes, including inbox outcomes, grant
and notice IDs where available, and reasons for holds. Use Ctrl-C or
send SIGTERM to stop it. A restart uses the saved queue and active
grants. A running dispatcher refuses a replacement database in its
queue directory.

If delivery of a shared grant notice is unconfirmed, the dispatcher
keeps that reservation and retries the same notice. It can admit a
different peer's fitting shared request during the wait. The held grant's
peak still counts against the cap, and that recipient cannot receive
another grant through the same admission pass. The dispatcher rotates
among retryable notices so a repeated delivery failure leaves other
notices a turn. An expired unconfirmed notice still keeps its reservation
until the coordinator verifies release.

In `--status`, `observation.scheduling.unconfirmed_notice_grant` names
the grant whose notice blocked the ordinary pass. A separate
`observation.scheduling.grant_id` can name the other peer's new grant.
For example, after the coordinator holds 2 GiB for peer A and cannot
confirm its notice, peer B can receive 2 GiB of shared capacity when both
reservations and measured use fit. An exclusive reservation or
insufficient remaining headroom leaves peer B waiting.

The PostgreSQL CI coordinator trial withholds the HTTP receipt of a
committed grant notice. On a modeled 24 GiB host at 18 GiB used and an
86% cap, one peer's outstanding 1 GiB reservation leaves room for a
sibling's 1 GiB grant and release. A third peer's 2 GiB request waits.
The trial restarts the isolated server, PostgreSQL and dispatcher,
confirms the original grant and notice, then releases the original
reservation and runs the third peer. Its assertions match the original
mailbox notices and listener registrations.

```bash
make test-multi-peer-coordinator
```

Run the linked loopback example to see three 2 GiB shared requests on a
modeled 16 GiB host. One recipient's notice returns HTTP 503. The second
receives its grant while both reservations count against the cap, and
the third waits. After restart, delivery uses the original notice key
and payload. The third grant advances when the trusted launcher verifies
the second peer's completion. The example uses fixture memory and mailbox
responses with the rebuilt CLI, recurring dispatcher and trusted launcher.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_host_coordinator_mailbox.py
```

For a capacity hold, read `observation.scheduling.capacity` in
`--status`. Its `monitor` entry shows whether the retained sample was
fresh, its pressure state and timestamp, the effective cap and the swap
observation when available. When the dispatcher took a separate admission
sample, `admission` shows the physical memory and pressure used for the
decision, including the reserved peaks and projected use when calculated.
The status refreshes even if the decision stays the same.

For example, consider a 24 GiB host with an 84% effective cap and a
1 GiB request. With no existing reservations and 20 GiB of physical RAM
in use, the projected 21 GiB exceeds the cap. With a fresh, normal-pressure
sample at 19 GiB used, the same request fits. The recorded swap allocation
can stay the same between the two decisions. Use the swap and paging fields
to diagnose pressure. Admission measures physical memory and reserved peaks.

When a scheduling result names an exact `grant_id`, its JSON and
`--status` output include `grant_state` and the original `expected_end`
in Unix epoch seconds. After reconnect, a running grant past that time
appears as `scheduling.decision: held` and `scheduling.grant_state: overdue`.
It still holds its reservation until the coordinator verifies release.
Use `coordinate_host.py status --request REQUEST_ID` to read an exact
request while the mailbox is unavailable.

Run workloads for dispatcher-issued grants through the
[local launcher](#run-a-trusted-workload-under-an-exact-grant). It records
the first start under its durable launch claim. If a grant reaches its
deadline with neither a claim nor a recorded start, the dispatcher
releases that unused reservation and considers new work on the next pass.

When a feasible request is protected but waiting, the dispatcher can
grant compatible work that fits the remaining RAM budget and finishes
strictly before the protected request's conditional release forecast.
Its status includes `managed_overlap` with the protected request, cutoff
and exact grant releases the forecast depends on. Completion of that
short job returns its capacity while the protected request keeps its turn.
When measured memory is the reason for the wait and the queue holds no
grant, the [measured-headroom windows](#record-shared-or-exclusive-work-windows-with-the-local-host-coordinator)
can apply instead.

#### Observe a grant wake during recurring dispatch

In a checkout that holds both saved mailboxes, give the foreground
dispatcher the same recipient binding used for
[exact grant wake inspection](#inspect-the-granted-peers-wake-state).
The host can read the holder's wake state during normal dispatch without a
command from the recipient agent.

```bash
python3 -B deploy/coordinate_host_mailbox.py --watch \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID" \
  --recipient-mailbox "$RECIPIENT_MAILBOX" --recipient-state-dir "$RECIPIENT_STATE_DIR" \
  --recipient-binding "$recipient_binding"
```

Read `observation.grant_wake` with `--status` from the same state directory.
When its state is `observed`, compare the exact `grant_id` and saved `delivery`
with `wake`, which can itself report `unavailable`. The envelope reports
`no_held_grant` when the selected recipient has no held grant through this
coordinator, or `unavailable` when it cannot verify the observation's scope.
Use the dispatcher status's `fresh` and `writer_active` fields to check the
observation. These diagnostics leave normal intake, scheduling and grant
authority independent. This configuration observes one recipient in the
same checkout. Cross-checkout and fleet enrollment remain pending.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --coordinator-wake dispatcher
```

#### Read owner wake observations during dispatch

The foreground dispatcher can read current wake samples from the shared
host ownership registry. Run it from the ReasonBraid checkout and use the
same private registry path as the owning worktrees.

```bash
python3 -B deploy/coordinate_host_mailbox.py --watch \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID" --ownership-state-dir "$OWNERSHIP_DIR"
```

`--status` includes `observation.grant_wake_observations.grants` for the
held grants from this coordinator and its approved roles. Each row
reports the exact grant and its saved delivery receipt alongside `wake`.
The host verifies the origin, tenant, role and binding, then checks the
retained owner revision and the sample's boot and monotonic age. It accepts
samples up to 45 seconds old from the current boot. An absent, stale or
superseded sample shows `wake.state: unavailable` with a reason when one is
known. The same receipt remains available. The dispatcher reads only the
private registry and its own saved state and grant queue for this check.
Intake, scheduling and launch authority continue independently of wake
observations. The dispatcher can read the same registry when started at
macOS login. Verified worktree supervisors configured with the same
registry refresh samples during normal macOS recovery. A stopped
supervisor's last sample ages out. See the [native cross-worktree qualification](qualification-review.md#macos-wake-evidence-across-worktrees).

#### Start the mailbox dispatcher at macOS login

For startup under the **ReasonBraid Host** name, see
[Prepare the named mailbox dispatcher](deployment.md#prepare-the-named-mailbox-dispatcher).

Register the pressure monitor for this queue first. Reconcile a separate
dispatcher login job using the verified saved mailbox and approved roles.
The registration checks the saved binding and the checkout-local `rb`
executable. The default executable is `target/debug/rb`. Use `--rb-path`
to select another executable in ignored storage inside the checkout.

```bash
python3 -B deploy/reconcile_host_coordinator_launch_agent.py --dispatcher \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID"
python3 -B deploy/coordinate_host_mailbox.py --status
```

Use the same `--state-dir` and `--max-used-percent` values for both jobs.
Registration requires a loaded pressure monitor with the matching
configuration. If the monitor uses a custom `--label`, pass that label
as `--pressure-label` when registering the dispatcher. Each dispatcher
start verifies the physical queue before taking its writer lock.
Repeat the same command to reuse the registered job. Add `--remove` to
unregister the exact dispatcher. Removal waits for macOS to finish the
graceful shutdown before removing the definition. A timeout keeps the
definition available for an exact retry. After retiring the dispatcher
mailbox route, use the original registration arguments with `--remove`.
The command verifies the installed definition and its physical queue.

To include a wake observation, add `--recipient-mailbox`,
`--recipient-state-dir` and `--recipient-binding` as in the
[foreground example](#observe-a-grant-wake-during-recurring-dispatch).
The renderer checks the exact recipient binding, the coordinator's origin
and tenant, and the approved role before producing the job definition.
The launched dispatcher reports that scope under `observation.grant_wake`.
To read owner wake observations as well, pass `--ownership-state-dir "$OWNERSHIP_DIR"`
when registering the dispatcher job. It verifies the private registry path
inside the ReasonBraid checkout and includes it in the launchd arguments.
[Read owner wake observations during dispatch](#read-owner-wake-observations-during-dispatch)

The standalone `render_host_coordinator_launch_agent.py --dispatcher`
command can emit the definition for inspection.

Use the same state directory with `--status`. Its read-only
result gives the last completed cycle, including the dispatcher PID,
queue scope, intake results and scheduling decision. `writer_active`
indicates that a dispatcher currently holds the queue's writer lock.
`fresh` indicates an observation at most 45 seconds old from the
current boot. Check both fields and compare the reported PID with
`launchctl print` when diagnosing a restart.

An isolated native probe verified one accepted request and notice, then
restarted the dispatcher with the exact grant still held. The replacement
published a fresh observation of the same receipt and saved recipient,
whose listener was absent. It also read a fresh fixture sample from the
private registry and matched it to the same grant and notice. Both views
showed no held grant
after the trusted workload finished and the dispatcher released its grant.
The probe removed both fixture jobs and their temporary login metadata.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_host_coordinator_mailbox.py --native-dispatcher
```

## What happens per command

One transaction: the idempotency claim, the authorization decision (an audit row,
allowed or denied), the domain validation against the locked thread projection,
the event + state + outbox writes — and, on create, the thread's budget ceiling.
The event order is the audit timeline; every event names its actor, and every
decision records the 64-hex policy digest it was evaluated under.

Refusals are typed and stable: `unauthorized` (denied, with the audit record id),
`invalid_transition` (the core state machine refused the move), `invalid_command`,
`idempotency_mismatch`, `scope_hidden` (the thread is not visible in this scope —
existence is never confirmed), `unauthenticated` (the dev principal header is
missing or malformed). A retried command with the same idempotency key and body
returns the ORIGINAL result — including a rejection's original status.

**Every verb is a command of the published command protocol** (`reasonbraid/0.5`),
so a client written without the CLI can send the same requests. The envelope is
published in `crates/reasonbraid-core/schema/command-envelope.schema.json`; each of
the twelve operations' bodies, from `thread.create` to `thread.cancel`, is a JSON
Schema in `crates/reasonbraid-server/schema/command/`, and `catalogue.json` there
lists every operation with its endpoint (`POST /v1/threads` for a create,
`POST /v1/threads/{thread_id}/commands` for the rest). They are generated from the
types the server reads. Generate these ignored local files with the recipes in
[the published protocol](protocol.md#where-the-schemas-are). Authored contract
checks cover field vocabulary, requiredness, strictness and the catalogue's
operation coverage and endpoints (ADR-036).

## Inspecting

```text
$ rb inspect thread thr_…
thread: thr_… (tenant ten_…)
subject: should we ship?
state: closed — reason: decision reached
participants:
  hpr_…: accepted
  rol_…: accepted
counters: contributions=1 revisions=1 open_challenges=0
events:
  evt_… #1 thread.created
  evt_… #2 thread.participant_invited
  evt_… #3 thread.contribution_submitted
  evt_… #4 thread.challenge_posted
  evt_… #5 thread.revision_submitted
  evt_… #6 thread.closed
audit:
  authz_… allowed thread_invite …
```

`rb inspect threads` lists a tenant's threads; `--json` prints the raw API
responses for scripting.

The budget ledger is readable through the same surface (`.1.6.1`):

```text
$ rb inspect budget --thread thr_… --as alice
budget for thread thr_… (tenant ten_…)
ceiling: bdg_… (policy dev-budget-1) — created 2026-09-06T…
dimensions: {"calls":3,…}
reservations (2):
  bdg_res_… active held={"calls":1,…} usage=—
  bdg_res_… denied held={"calls":1,…} usage=— — reason: budget denied the dispatch: …
```

The view is read-only and `thread_inspect`-gated: it shows the ceiling plus
every reservation row — held vs settled usage, denials with their reasons —
the same ledger rows the budget engine enforces against, so spend and
uncertainty are visible without database surgery.

## Mailbox administration

`rb mailbox handle-grant` submits one explicit additional H-only mandate request
to `POST /v1/admin/mailbox/handle-grants`. The server requires an actual enrolled
Human with current tenant administration, the specific site capability and an
existing Handle-permitting parent. The CLI's development principal header does
not create those permissions or qualify production authentication.

```bash
rb mailbox handle-grant \
  --recipient worker --request-id "$HANDLE_REQUEST_ID" \
  --expires-at "$HANDLE_EXPIRES_AT" --reason 'Explicit finite H mandate' \
  --as alice --tenant "$TENANT_ID" --json
```

Every request needs a strict `evt_…` identifier chosen and retained by the
operator, an RFC3339 expiry and a reason. No request identifier or expiry is
generated. `--recipient` resolves a stored Role name or a raw `rol_…` identifier;
`--as` is required and resolves a stored Human name or raw `hpr_…` identifier.
The tenant is explicit or comes from that principal's stored enrollment. A raw
principal absent from local state needs `--tenant`. The server decides current
authority and expiry bounds; local name resolution is not admission.

Keep the exact request identifier, recipient, submitted expiry and reason when
reconciling a lost response. Run the same command once to obtain the server's
historical reconciliation result; it may return an expired or revoked grant and
never renews it. A changed specification returns `409 invalid_transition`.
`500 commit_outcome_unconfirmed` and transport failures remain errors: the CLI
does not retry, generate a new identifier, or turn uncertainty into success.

Both success modes print the complete JSON response body: `outcome: "issued"`
for new issuance or `outcome: "existing"` for reconciliation. `--json` formats
that body for readability. HTTP authorization/site receipt headers are not part
of this CLI output; use the [HTTP request](authority.md#public-additional-handle-grant-request)
with `curl -i` to inspect those committed headers. Named server errors retain
their status and code, exit unsuccessfully and print no success body. The
command changes no local state and creates no Send grant, policy, host opt-in or
execution owner. Policy administration has the separate commands below.

### Inspecting and configuring a finite policy

Read one recipient's selected policy and allocation before writing:

```bash
rb mailbox policy inspect --recipient worker --as alice --json
```

The command uses `GET /v1/admin/mailbox/policies/{role_id}?tenant_id=…` and
prints the complete selected response. Both `policy` and `allocation` are null
only for a known unconfigured recipient. Incomplete stored history remains an
error. This snapshot may advance before a later write; it is not permission to
overwrite a newer version.

`rb mailbox policy configure` sends the complete finite configuration to
`POST /v1/admin/mailbox/policies`. Choose a future RFC3339
`POLICY_EXPIRES_AT` explicitly and supply all fields:

```bash
POLICY_CONFIG=$(cat <<JSON
{
  "enabled": true,
  "total_dimensions": {"calls": 10, "input_tokens": 20000, "output_tokens": 20000, "wall_clock_seconds": 600},
  "per_attempt": {"calls": 1, "input_tokens": 2000, "output_tokens": 2000, "wall_clock_seconds": 60},
  "per_root": {"calls": 3, "input_tokens": 6000, "output_tokens": 6000, "wall_clock_seconds": 180},
  "max_reply_depth": 2,
  "max_concurrent": 1,
  "expires_at": "$POLICY_EXPIRES_AT"
}
JSON
)

rb mailbox policy configure --recipient worker --as alice \
  --config "$POLICY_CONFIG" --first \
  --reason 'Explicit first finite policy' --json
```

Exactly one choice is required: `--first` expects no existing allocation, while
`--expected-version` supplies the positive selected version from inspection.
Neither form means overwrite any version. To change a configured recipient:

```bash
rb mailbox policy configure --recipient worker --as role-admin \
  --tenant "$TENANT_ID" --config "$POLICY_CONFIG" \
  --expected-version "$SELECTED_VERSION" \
  --reason 'Explicit finite policy update' --json
```

If version 7 is selected and the configuration differs, the server appends
version 8. A matching version and identical configuration returns `no_op` with
the original selected policy and allocation metadata. A stale expectation
returns `409 invalid_transition`. After a lost response or
`500 commit_outcome_unconfirmed`, run `policy inspect` and reconcile the returned
version and configuration before another explicit request. Repeating `--first`
after a successful creation conflicts. The CLI does not infer a version, retry
the write, or turn uncertainty into success.

Configuration JSON rejects unknown, duplicate or missing fields, including
duplicate resource counts, before dispatch. All four resource counts are
required unsigned integers; no absent value becomes zero or unlimited. Zero
recipient totals are explicit hard ceilings. Concurrency is a positive integer;
depth is an unsigned integer. The CLI sends the submitted expiry string and
finite values; the server validates RFC3339 expiry, database precision/current
time, attempt/root bounds, current authority and the existing Handle-permitting
parent. Do not treat local parsing as admission.

Both commands require `--as` and accept a stored or raw Human/Role principal;
the server applies each operation's administration contract. Inspection retains
the documented frozen-parent read exception; configuration needs current live
authority and an existing Handle-permitting parent. Recipient
and tenant resolution follow the Handle command above. Configuration appends
history without erasing old root ceilings, known charges or unknown holds;
setting totals to zero or `enabled` to false refunds nothing. No H/Send grant,
boundary change, breaker reset, protected local opt-in or execution owner follows.
Output is the complete JSON response body, with `--json` selecting readable
formatting; receipt headers remain available through `curl -i`. Neither command
changes local CLI state. Authenticated node handling and complete feature
verification remain separate work.

## Node administration

List the tenant's nodes with `rb node presence`. The text view shows the
server's state, last observation, lease expiry, undelivered backlog and route.
It also shows any hold or route refusal. An enrolled node without a recorded
lease shows `unrecorded` for both dates. Add `--json` for the full listing or
`--tenant` when the selected principal has no saved tenant.

```bash
rb node presence --as alice
rb node presence --as alice --json
```

The presence listing requires `tenant_admin`. See [presence and leases](node-channel.md#presence-and-leases).

An enrolled principal can read a known node in its own tenant by naming it.
The server selects the tenant from the principal. Use `--tenant` only for the
administrator's listing. An unknown or out-of-tenant node returns
`404 unknown_node`.

```bash
rb node presence --node nod_… --as reviewer
rb node presence --node nod_… --as reviewer --json
```

The live operator check used the saved ReasonBraid peer enrollment for
`rb node presence` and `rb inspect ambiguous`. Both returned `403 unauthorized`
with a recorded authorization decision. Use a tenant administrator for these
tenant-wide reads. The focused CLI checks cover successful responses with an
owned test router. Positive qualification on an owned PostgreSQL-backed API
is tracked separately.

Issue a node enrollment token with `rb node issue-token` (`.1.2.1`).

```text
$ rb node issue-token --node rol_… --host-claim dev-host --as alice --tenant ten_… --json
{ "token_id": "ntk_…", "nonce": "…", "expires_at": "…" }
```

Issuance is one guarded transaction since `SIGNOFF-REPAIR.3.3.4.10.1`: the
admission, the token and a durable record of the outcome share a single commit,
and the HTTP response carries `x-reasonbraid-authorization` (`curl -i` retains
it). The expiry runs from the transaction's own database time. See
[issuing a node enrollment token](authority.md#issuing-a-node-enrollment-token).

The token is bound to the tenant, the expected node id, the host claim, and the
nonce; it is consumed ONCE by the node (`rb-node --enroll-token … --enroll-nonce
…`) before any channel traffic. Channel7 removes `rb-node --node-secret`;
both served versions use certificates and carry no secret. Remove that argument
from old scripts before upgrading. The node id may be a `nod_…`
node id or the `rol_…` agent-role wire id the dev profile serves (one node, one
role). Issuance is a `tenant_admin`-authorized, audited decision; a re-issue
while an unused token is outstanding is a typed 409.

The inbox hardening verbs (`.1.2.3`) require `tenant_admin` and are audited.

```text
$ rb node quarantine --node rol_… --command work_evt_… --reason "poison payload" --as alice
quarantined command work_evt_… in node rol_…'s inbox (…)

$ rb node inbox --node rol_… --as alice
node rol_…'s inbox (3 rows):
  #1 work_evt_… — transport_received (transport acknowledged)
  #2 work_evt_… — dead_lettered (no transport acknowledgement) — QUARANTINED (poison payload)
  #3 work_evt_… — queued (no transport acknowledgement)

$ rb node prune --node rol_… --min-age-seconds 604800 --as alice
pruned 2 row(s) from node rol_…'s inbox — 2 delivered, 0 expired undelivered, 0 revoked undelivered (before 5, after 3, cutoff …)
```

A quarantined command is never re-delivered (the reason rides the row). The
inbox shows the current delivery state and transport acknowledgement together.
For example, `revoked (transport acknowledged)` shows both the revoked grant
and the node's transport receipt. Use `--json` for the full listing.

When a result reaches the server and the control plane refuses to apply it,
the row keeps its `consumed` state and includes the reason from the control
plane.

```text
  #4 work_evt_… — consumed (transport acknowledged)
    Result refused (invalid_transition): invalid Thread transition: `closed` -(contribute)-> rejected
```

Pruning deletes three classes of finished row older than the window — those the node
acknowledged holding, and those never delivered because the grant admitting them
expired or was revoked — and **names which class it removed**, because
*delivered* is a false word for work that was never handed over. Each class is
aged by its own clock: the acknowledgement, the grant's expiry, the revocation's
instant. A revoked row whose grant predates the audit record that would date it
is retained, because no window can age it honestly. The verb reports a measured
before/after and is an explicit operator action, never a background sweep.

All four verbs above are **bound to your tenant**, and they got there in two
steps. `SIGNOFF-REPAIR.3.3.4.10.3` bound the three that WRITE — quarantine,
replay and prune. Before that an administrator of one tenant could quarantine,
replay or prune another tenant's node inbox, and a prune destroyed the other
tenant's rows and reported them as its own. Each of those three now runs one
guarded transaction with a durable record of what it did, and the responses
carry `x-reasonbraid-authorization`.

⚠️ `rb node inbox` — the READ — was not among them, and stayed unbound until
`SIGNOFF-REPAIR.3.5.3`. Its census had scoped itself to the mutations. Measured
before that repair: an administrator of one tenant received another tenant's
command ids, thread ids, delivery state and payloads. Naming a node outside your
tenant now returns an **empty** inbox rather than a refusal, so existence is not
leaked across the boundary. The `--reason` on a quarantine must be at most
1 024 bytes with no control characters. See
[administering a node's inbox](authority.md#administering-a-nodes-inbox).

The revocation verb (`.1.3.1`) completes the node-admin surface — also
`tenant_admin`-authorized and audited:

```text
$ rb node revoke --node rol_… --reason "compromised adapter output" --as alice
node rol_… revoked (1 certificate(s), at 2026-09-07T…Z)
```

Revocation marks the node.s ACTIVE workload certificates revoked: its next
handshake is refused (the certificate-proof ladder sees the revoked row) and
presence reads `suspended` — the live lease, if any, is not cut. An unknown
node is a typed 404; a second revocation (no active certificate left) is a
typed 409.

Since `SIGNOFF-REPAIR.3.3.4.10.2` the admission, the certificate revocation, the
epoch bump and a durable record of the outcome share one commit under the
tenant's exclusive guard, and the response carries
`x-reasonbraid-authorization`. The `--reason` is now persisted with that record
and must be at most 1 024 bytes with no control characters. See
[revoking a node's certificates](authority.md#revoking-a-nodes-certificates).

The authority revocation verbs (`.1.3.2`) require tenant-admin admission and record
that admission decision:

```text
 grant revoke --grant grt_rol_… --reason "role retired" --as alice
grant grt_rol_… revoked (at 2026-09-07T…Z)

 boundary revoke --boundary bnd_ten_… --reason "tenant frozen" --as alice
boundary bnd_ten_… revoked (at 2026-09-07T…Z)

 inspect grants --as alice
 inspect boundaries --as alice
```

A revoked grant loses its authority at the next decision. Normal command
authorization records its refusal. A revoked boundary freezes writes under it;
own-tenant inspection remains available only with a structurally valid, unexpired
tenant-wide administrator grant. The exception ignores boundary status alone,
retaining parent ceilings and both validity windows. These administrative reads
commit explicit inspection admissions before fetching their response. Their HTTP
responses carry `x-reasonbraid-authorization`; use `curl -i` to retain it. The
authority chapter documents the eight routes, failure cases and receipt limits.
Retrieve a known receipt through
`GET /v1/admin/authorization-records/{record_id}?tenant_id=ten_…` with the same
principal header. This HTTP endpoint returns the earlier record and a separate
admission receipt for the lookup; `rb` has no dedicated receipt command yet.

A grant or boundary outside the acting tenant returns 404 without changing the
foreign target or its tenant's revocation epoch. A repeated grant revocation returns
409 without another epoch increment. Concurrent admitted revocations of the same
grant serialize at its row and advance the epoch once. The revocation reason is
required input; persisting it with the final effect outcome remains corrective work
under `SIGNOFF-REPAIR.3.3`. See the authority chapter for the admission/effect audit
boundary and verification status.

The incarnation surface (`.1.6.1`; deferral #4's first half): a node that
enrolls AS a role (the dev wiring — its id IS the role wire id) records the
§8.1 facts it declared at start, and the tenant_admin inspection shows them:

```text
 inspect incarnations --as alice
```

A plain `nod_…` node serves no role and records no incarnation (the hierarchy
binds incarnations to roles).

The run surface (`.1.6.2`; deferral #4's second half): a node-emitted result
receipt records the run linking its attempt to the incarnation that ran it —
one result = one run, ever (the idempotency claim dedupes redelivery first):

```text
 inspect runs --as alice
```

The ambiguous-attempt surface (`SIGNOFF-REPAIR.4.6.1.1`; ROADMAP §18.5) lists
the attempts the tenant's nodes reported as ambiguous and the server could not
settle. It prints the safe actions, and the one act never to take, only when
something is open:

```bash
rb inspect ambiguous --as alice
```

If the operator has already recorded a verdict, the attempt shows that verdict,
the recorded time and reason, and that it is awaiting node reconciliation.

After reviewing the evidence, a tenant administrator can record a verdict for
the exact attempt. Select `completed` or `failed_known` and give the reason.

```bash
rb node adjudicate --node nod_… --attempt patt_… --verdict failed_known \
  --reason "provider console shows no request for this operation" --as alice --json
```

The receipt identifies the node, attempt and verdict. An `applied_by_node`
value of `false` means the node still needs to receive the verdict during
reconciliation.

See [ambiguous attempts on the operator surface](node-channel.md#ambiguous-attempts-on-the-operator-surface).

The resolution-refusal surface (`SIGNOFF-REPAIR.4.6.1.2`; ROADMAP §18.5 *resolver
denials*) lists the refused resource resolutions, newest first, and says so when
the page is full:

```text
 inspect refusals --as alice
```

The active-incident surface (`SIGNOFF-REPAIR.4.6.1.5.1`) lists the tenant's open
`incident_review` threads, oldest first:

```text
 inspect incidents --as alice
```

The dead-letter surface (`.2.4`): a terminal refusal auto-quarantines the
inbox row with the reason (a completed item is settled, never refused, and a row
whose result was delivered is never quarantined: `SIGNOFF-REPAIR.4.4.8`), and
the operator REPLAYS it — the quarantine
clears, the admission decision refreshes, and the command re-enters the
delivery tail:

```text
 node replay --node rol_… --command work_evt_… --as alice
```

A command the node dead-lettered as `retry_requires_authorization` (an
`outcome_unknown` it will not re-run on its own) can be replayed with the
possible-duplicate authorization, and its reason (`SIGNOFF-REPAIR.4.4.7.2`). A
fresh reservation pays for the re-run, and the original stays held, past its
window, while its outcome is unknown:

```text
 node replay --node rol_… --command work_evt_… \
     --allow-possible-duplicate --reason "the provider's records show no charge" --as alice
replayed command work_evt_… in node rol_…'s inbox (…), authorizing a possible duplicate under reservation res_…
```

Each flag without the other is refused before anything is sent.

Work that an **earlier incarnation** of the node received takes the same
authorization (`SIGNOFF-REPAIR.11.52`). This is the replaced-machine case: the
lost journal's `outcome_unknown` never reached the server, so the server reads
the risk from what it holds, a command first offered before the node's current
incarnation began. A result that did come back does not exempt it, since that
work certainly ran. A plain replay of such a command is refused with `409`,
*"… it may already have run — replay it with allow_possible_duplicate and a
reason"*, and the possible-duplicate replay also holds the original reservation
for the unknown outcome, as the node's own report would have.

The spend circuit breaker (`.3.2`): a per-tenant latch — once the tenant's
recorded spend crosses the declared threshold, new dispatch reservations are
refused with the typed reason until the operator resets:

```text
 breaker arm --threshold '{"calls": 1000}' --as alice
 breaker reset --as alice
 inspect breakers --as alice
```

Both mutating verbs are admitted, applied and recorded in one guarded
transaction, and their HTTP responses carry `x-reasonbraid-authorization` like
the revocation verbs do (`curl -i` retains it). A reset answers `409` both when
no breaker is armed and when one is armed but untripped; the two are
distinguished in the durable effect record rather than on the wire. See
[arming and resetting a spend breaker](authority.md#arming-and-resetting-a-spend-breaker).

The usage reconciliation (`.3.3`): the estimates-vs-receipts picture summed
over the ledger rows — combined thread/mailbox held amounts, known charges and
overrun per tenant, actual thread denial rows and the per-thread breakdown. JSON
output also includes mailbox reported sums and per-dimension reported/unreported
counts; observations remain separate from conservative charges:

```text
 inspect usage --as alice
```

The delegation flags (`.1.4.2`) let an actor act ON BEHALF OF another
principal whose grant is the authority source:

```text
 thread contribute --thread thr_… --text "delegated" \\
    --on-behalf-of rol_… --purpose "owner is offline" --as alice
```

The server evaluates both the caller's own grant and the source's grant, and
refuses insufficient authority or scope with 403. The audit row identifies the
source. The CLI chooses scope according to the operation:

| Operation | Requested delegation scope |
| --- | --- |
| Create a thread | Tenant-wide, matching the creation target. |
| Remove a participant | Tenant-wide, matching tenant administration. |
| Other existing-thread verbs, such as invite or contribute | Only the named thread. |

For removal, supply the raw principal ID of an eligible administrative source:

```bash
rb thread remove-participant --thread "$THREAD_ID" --participant "$ROLE_ID" \
  --as organizer --on-behalf-of "$ADMIN_SOURCE_ID" --purpose "review complete"
```

The flag creates no grant. A caller without administration cannot borrow it from
the source; a thread-only, revoked or foreign-tenant source is insufficient. The
thread remains bound to the selected tenant. Real CLI controls cover this mapping
and retain ordinary one-thread delegation; broader consent/depth enforcement and
concurrent revocation ordering remain open under `.3.4`/`.3.3.4.4`. Evidence:
`docs/tasks/artifacts/signoff_review/cli-removal-delegation.md`.

## Honest limits (Phase 1)

- **Development credentials**: the CLI presents a trusted principal header, and
  the node channel proves a dev shared secret (HMAC key-proof) — the server is
  the dev trust store. No certificate issuer yet (workload identity is
  ADR-006/ADR-007, Phase 2).
- Enroll is the dev bootstrap: a human creates the tenant boundary and its own
  admin grant (grant issuance is dev-trusted); a role's grant comes from
  `--actions` (default `thread_contribute`, `thread_invitation_respond` and,
  where the tenant's boundary covers it, `message_send`).
  Human action input is ignored in favor of the explicit development admin set;
  a role grant records a fresh human issuer handle, without authenticated issuer
  provenance. The complete server transaction and its limits are described in
  [Authority](annex-authority.md#development-enrollment-transactions).
- Agent-side execution (a node receiving an invitation and contributing through
  the authenticated channel) is the `.6.2`/`.1.2.2` two-host demonstration;
  this chapter covers the control-plane command surface both halves share.
