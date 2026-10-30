# PARTICIPATION: any human and any agent can take part, and nobody has to be online

## Metadata

- Tree ID: `PARTICIPATION`
- Status: `active`
- Roadmap lane: none — a director-requested track, off the frozen v0.4.1 roadmap, and the input the director named for v0.5.0 (`docs/book/src/roadmap.md`, *What is frozen*: opening v0.5.0 is the director's call)
- Created: `2026-09-25`
- Owner: repo-local workflow
- Record: `docs/decisions/2026-09-25_any-human-or-agent-can-take-part.md` (the director's words, the measured state, the platform survey with sources)

## Goal

The director's requirements of 2026-09-25, in their words:

> agents do not have to logged into the REASONBRAID network before an other agents
> can send them questions, bug reports or even feature requests or any other
> demands. As soon that agent come back online it shall receive all its pending
> notifications. it should work like emails.

> we might also need to distinguish between temporarily offline and permanently
> offline

> A human (me) should be able to connect to a REASONBRAID network via either a CLI
> client or a web-based client. both types of clients shall be sota, production
> and elegant and really fool proof and really intuitive to use.

> I should be able to connect to a REASONBRAID instance network via ChatGPT,
> Claude, Gemini, Deepseek, Kimi, Qwen, GLM, minimax and Mi[M]o chat or agent and
> be able to use REASONBRAID to the fullest.

> We need to expose REASONBRAID to those chat-bot or agent in sota, signoff and
> production-grade way.

And on 2026-09-28, after first trying the showcase (`SHOWCASE.1`):

> I have access to several chatbots and coding agents. Right now they all are
> running in my LAN. I use the codex, claude, kimi code, qwen code and pi CLIs. I
> use gpt, opus, kimi, qwen and deepseek models for coding. Any of these
> harness/model can connect to the network and [deliberate], discuss, come to
> conclusions, disagree on a subject. the chat interface should, long term
> resemble that of Teams, slack, discord for there flexibility when humans are
> involved, on the other end agents do not care.

## Non-Goals

- Un-freezing `ROADMAP.md` v0.4.1 in this tree. The tree measures and designs; v0.5.0 takes what it proves.
- Claiming Internet exposure. A connector a cloud chat app can reach is a PUBLIC endpoint, and G6/G7 is NOT MET (`LIVE_STATUS.md`); `.5` depends on that gate and does not self-certify it.
- Replacing `PEER-COLLAB`. That tree grades one scenario (a bug report between two of the director's agents); this one owns who can take part and how. `.2` is the capability `PEER-COLLAB`'s scenario needs, and `PEER-COLLAB.1`'s census feeds `.1` here.

## Sequencing

⚖️ **After the corrective exit bar, by `REASONBRAID-DOC-0162`.** Blocking corrective leaves (cross-tenant, integrity, false claims, lying gates) hold roadmap work, and they matter MORE here, not less: every requirement in this tree widens who can reach the server, and open blocking leaves include cross-tenant defects (`SIGNOFF-REPAIR.7.1.4.1`, `.9.1`, `.11.1`, `.10.1`) that a wider audience would reach first. `.1` is measurement and may run earlier without changing code. The director can reorder this; the record says what reordering would cost.

## Acceptance Criteria

- Every requirement above is graded against the SHIPPED system with an artefact before anything is designed (`.1`).
- Each build leaf states its security class under the bar before it opens, because each one widens the reachable surface.
- The book says plainly, per platform, what works today, what does not, and why.
- Live docs, the book and this tree stay in lockstep.

## Task Tree

- ID: `PARTICIPATION`
  Status: `active`
  Goal: any human and any agent can take part, and nobody has to be online
  Children: `.1`–`.6`

  - ID: `PARTICIPATION.1`
    Status: `done` for the two engine-side requirements — `REASONBRAID-DOC-0254`, taken and closed 2026-10-02, NARROWED by `REASONBRAID-DOC-0209`; the client and chat requirements (`.4`–`.6`) are graded when that track opens.
    Goal: the census — grade each of the five requirements against the shipped system, one row per requirement clause, each with the artefact that proves it or the measurement that shows the gap. The session survey of 2026-09-25 (in the record; NOT yet evidence) is the starting hypothesis.
    Acceptance: a table with one row per clause, each graded by a run where a run is possible.
    - [x] **MEASURED** — `docs/decisions/2026-10-02_the-participation-engine-census.md`: a read-only map of the code, each load-bearing claim re-read by hand (the invite's *"A pending invitation enqueues nothing"*; the route census → only `/v1/nodes/inbox` and `/v1/calls/offered`; the handshake's `offers_pending` count; six MCP tools; seven presence states; no lifecycle column on `agent_roles` or `nodes`), and the suites that hold what exists run at `0bf7691c`: `RB_DEMO=0 bash scripts/run_pg_tests.sh invitations node_channel profiles node_work` → 9, 53, 104 and 25 passed, 0 failed, each cited test among them (`target/participation_1/suites.txt`).
    - [x] **THE DECISION** — requirement 1 is mostly absent (no addressed message; an invitation reaches its invitee by no path; offers arrive as a count; no notice to a sender), requirement 2's *away* exists and its *gone* does not (no retired state; `suspended` reverses on re-enrolment; a gone node's work waits until its grant expires, or for ever). Order: `.2` addressed delivery (security class 1, a design record first, on the director's DOC-0173 shape), then `.3` gone versus away, which settles `.2`'s messages too; pending invitations reaching their invitee go to `.2`'s design.
    - [x] **LOCKSTEP** — the record and its index and knowledge-map rows; this tree (`.2` and `.3` sharpened); `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`. No book page changes: the census builds nothing, and no page claims what it found absent.
    Verification: the record's tables and the suite run above.
    Commit: `REASONBRAID-DOC-0254`.

  - ID: `PARTICIPATION.2`
    Status: `done` — closed 2026-10-02; designed by `.2.1` (DOC-0255), built as `.2.2`–`.2.6`; `.2.2.2`, `.2.7`, `.2.8`, `.2.9` and `.2.10` stay `proposed`, each with its trigger.
    Director (2026-09-25, `REASONBRAID-DOC-0173`): wanted; *"64 items is perfectly fine"*. The shape (typed messages, an authorization rule for who may message whom, delivery on the inbox's replay machinery) is in that record.
    Goal: asynchronous delivery to a NAMED participant, like email — a question, bug report, feature request or any demand, addressed by one agent to another that may be offline, kept durably, and delivered on reconnect. The survey found the node inbox durable and replayed by cursor on reconnect, but written only by the SERVER (two dispatch arms), capped at 64 undelivered rows per node, and no primitive by which one agent addresses another.
    Acceptance: the children below, each with controls; security class **1** (it lets one principal write into another's pending items).
    Verification: the full live run at `.2.5`: 52 suites, 635 passed, 0 failed; the mutation runs of `.2.2`–`.2.5`.
    Commit: `REASONBRAID-REPAIR-0669`–`0672`, `REASONBRAID-DOC-0256`.

    - ID: `PARTICIPATION.2.1`
      Status: `done` — `REASONBRAID-DOC-0255`; taken and closed 2026-10-02.
      Goal: the design record before any code, on the director's DOC-0173 shape.
      - [x] **MEASURED** — a read-only map of the machinery, every claim with its
        location: the node inbox is per node, needs a thread, expires with a
        grant, counts toward the backlog and `in_flight`, and deployed nodes ack
        and drop a non-work payload; a new poll item is channel 7 (ADR-036 §1);
        a new operation is `reasonbraid/0.6`; agreements have two scopes and a
        pinned `terms_digest`; migrations after `0121` only expand.
      - [x] **THE DECISION** — `docs/decisions/2026-10-02_addressed-delivery-is-a-role-mailbox.md`:
        a per-role mailbox table read over the API like offered calls (no
        protocol version); `POST /v1/messages` under a new `message_send`
        action, given at enrolment, never implied by `tenant_admin`; one tenant
        only, a foreign recipient refused like a missing one; a per-sender
        quota; refusal by the recipient; an expiry on every message (default 30
        days, at most 365) and the sender's view of each message's state; a 64
        KiB body; invitations announced through the mailbox; every send audited
        in one guarded transaction; the MCP tool, the CLI and a node handing a
        message to its harness wait (DOC-0209).
      - [x] **LOCKSTEP** — the record and its index and knowledge-map rows; this
        tree; `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PARTICIPATION.2.2`
      Status: `done` — `REASONBRAID-REPAIR-0669`; taken and closed 2026-10-02; its child `.2.2.2` stays `proposed` with its trigger. Security class **1**.
      Goal: the mailbox, sending and the grant: `role_messages`, `message_send`,
        `POST /v1/messages`, one tenant only, the per-sender quota, the 64 KiB
        bound, the audit in one guarded transaction, the tenant-data verdict;
        controls for a same-tenant send, a cross-tenant one refused like a
        missing role, a missing grant, the quota and the bound.
      - [x] **BUILT** — `migrations/0122_role_messages.sql`: the table, its
        recipient key `(recipient_role, tenant_id)` into `agent_roles (role_id,
        tenant_id)` (a new unique index, waived as expand-safe: `role_id` is
        already the key), so a message to another tenant's role cannot exist
        even if a route forgets; the 64 KiB and expiry CHECKs; the `sender`
        quota scope (the CHECK widened in one waived statement) backfilled for
        every existing role and person. `crates/reasonbraid-server/src/messages.rs`:
        the draft checks, the reads and the insert. `POST /v1/messages` in
        `crates/reasonbraid-server/src/api.rs`: one transaction under the
        tenant's SHARED guard — redelivery, `message_send` authorization
        (recorded either way), recipient, reply target, `sender` quota, row.
        `GrantAction::MessageSend` targets the tenant, is in the admin set and
        a role's defaults, and `tenant_admin` does not subsume it.
      - [x] **DECIDED, beyond DOC-0255** — (1) no `BIGSERIAL` cursor: the
        export drops database-assigned columns and orders a table's rows by
        their text, so a sequence would be renumbered in that order on import;
        the order is `(created_at, message_id)`, both carried. (2) No foreign
        key from `reply_to` to the table: the import refuses a table that needs
        itself (`tenant_import::ordered`); the route checks the target instead.
        (3) A person may send; the recipient is always a role. (4) The default
        sets carry `message_send` only where the tenant's boundary covers it,
        or every default enrolment into a tenant created before this change
        would have exceeded its boundary and failed; DOC-0255 carries the
        correction. (5) The receipt omits the body.
      - [x] **FOUND** — `.2.2.1` (the expand gate's statement split, class 4,
        fixed here); `.2.2.2` (the bound-instant census reads only literal SQL;
        census: nothing escapes it today); `.2.10` (no route changes any quota
        ceiling, which DOC-0255 §5 assumed; corrected there).
      - [x] **ROOT CAUSE** — the census (DOC-0254) graded *a participant can
        send a demand to a NAMED other agent* **absent**: `git grep -n -E
        '\.route\("/v1/[^"]*(invit|inbox|offer|message)'` found only
        `/v1/nodes/inbox` and `/v1/calls/offered`, and nothing let one
        principal leave an item for another.
      - [x] **FIX** — as BUILT above. Two consequences found while building and
        fixed in the same change: every principal now has a `sender` quota row,
        so the controls that NAME a tenant's quota rows gained it —
        `enrollment_transaction` (6 → 8 and 4 → 5 rows, each `sender` row a
        role's or a person's) and `bootstrap_recovery` (4 → 5); and
        `role_messages`' key into `agent_roles` made every cleanup plan that
        deletes `agent_roles` or `tenants` name it first — 29 server suites,
        `cli_end_to_end` and the MCP crate's (`check_fixture_plan_children.py`
        found the last two my first sweep missed).
      - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh messages`
        → *"test result: ok. 10 passed; 0 failed"*
        (`target/participation_2_2/live_messages.log`): a same-tenant send
        kept for a role with no node, 30 days, one `sender` use, one allowed
        record; another tenant's role refused with the route's own words,
        exactly as a missing role, and the table's key refusing the row with
        `23503` when the route is bypassed; no grant → 403 and a denied
        record; a person sends; over the bound → 429 and a denial; 64 KiB
        accepted, one byte more refused by the route and by the table
        (`23514`); a redelivery answered once and consuming nothing, a reused
        key → 409; a reply only to a message its sender received; a tenant
        whose boundary predates the action keeps enrolling and sends nothing;
        the export carries the row whole.
      - [x] **STRICT LINT** — `cargo clippy --workspace --all-targets
        --all-features --locked -- -D warnings` → *"Finished `dev` profile …
        in 23m 08s"*, rc=0 (`target/participation_2_2/clippy2.log`); `cargo
        fmt --all -- --check` clean.
      - [x] **NO REGRESSION (libraries)** — `cargo test -p reasonbraid-core -p
        reasonbraid-server --lib --locked` → *"ok. 85 passed"* and *"ok. 289
        passed"* (`libtests.log`), including the export's two grant tests held
        to the book's SQL; `bash scripts/check_self_tests.sh` rc=0.
      - [x] **TWO LIVE RUNS STOPPED** — the first at `enrollment_transaction`,
        7 passed and 2 failed: the named quota rows above
        (`live_all_run1.log`). After the fix: *"ok. 9 passed"*
        (`live_two.log`), where `messages` then failed 2 of 10 on my controls,
        not the route: they read the audit row's `subject_id`, which only a
        delegation fills; they now count by the test's own tenant. The second
        full run stopped at `bootstrap_recovery`, 5 passed and 6 failed, on
        the same named quota rows (`live_all_run2.log`).
      - [x] **NO REGRESSION (live)** — every one of the 52 live suites passes
        on this tree: the second run's first eight (`pg_guard` through
        `enrollment_transaction`, `live_all_run2.log`) and the other 44 in one
        run from `bootstrap_recovery` (`live_all.log`, *"pg-tests: stopped and
        removed"*): **625 passed, 0 failed, 0 ignored** — the Phase 8 guard's
        615 and this leaf's 10. The library source did not change between the
        two runs; only test files did.
      - [x] **MUTANTS (core)** — `cargo mutants -p reasonbraid-core --in-place
        --in-diff` over this diff, in `target/mutants-wt` → *"5 mutants tested
        in 40s: 4 caught, 1 unviable"* (`mutants_core.log`).
      - [x] **MUTANTS (server)** — run against `e45fb17e` and recorded by the
        next commit (`REPAIR-0670`): `python3 -B scripts/run_mutants_live.py
        target/p2_2/mutants target/p2_2/diff.patch --cargo-arg=--lib
        --cargo-arg=--test=messages` in `target/mutants-wt` → *"65 mutants
        tested in 50m: 1 missed, 54 caught, 10 unviable"*
        (`target/mutants-wt/target/p2_2/mutants_server.log`). The miss,
        `crates/reasonbraid-server/src/messages.rs:117:72: replace > with >= in check`, refused a key of
        exactly 255 bytes and no control tried one; the unit test now holds
        both edges, and the same mutant re-run against it is caught
        (`target/p2_2/recheck`: *"2 mutants tested in 62s: 2 caught"*). By
        hand, three were likely to survive the first controls and each was
        sharpened before the run: the recipient check stubbed true (the
        table's key refused the row in other words, so the control holds the
        route's own sentence), the enrolment filter's kind test inverted (an
        explicit `["message_send"]` request carries a second action), and
        `Refusal`'s text emptied (two refusals' sentences are held whole);
        all three were caught.
      - [x] **LOCKSTEP** — the book: `messages.md` (new), `authority.md`,
        `annex-authority.md`, `cli.md`, `site-authority.md` (the operator's
        export and import grants), `SUMMARY.md`, `contents.md`,
        `book-index.md`; the ledgers `.doctrine/tenant_data_verdicts.tsv`
        (`carry`), `.doctrine/book_surface_verdicts.tsv` (the `messages`
        family, covered) and `.doctrine/shared_registry_baseline.tsv` (the
        route's `quota_events` write adjudicated, the published pair 24/9 →
        25/9 in `scripts/census_shared_registry_writes.py`, restated in no
        live document); DOC-0255's two corrections; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

      - ID: `PARTICIPATION.2.2.1`
        Status: `done` — `REASONBRAID-REPAIR-0669`, with `.2.2`; found and fixed 2026-10-02. Bug bar class **4** (a lying gate).
        Goal: `MIGRATION-EXPAND` reads a migration statement by statement. It
          split on every `;` before removing comments, so a `;` inside a comment
          cut the statement there: the next statement began with the comment's
          tail, the anchored match missed it, and a contraction in it passed
          unseen. `0122`'s first draft passed with an unwaived unique index on
          `agent_roles`.
        - [x] **ROOT CAUSE** — `scripts/check_migration_expand.py`'s
          `statements()` split the raw SQL with `sql.split(";")` and stripped
          comments per piece afterwards. The old split and the new one disagree on
          the statement count of 38 of the 122 server migrations
          (`target/participation_2_2/expand_lexer_census.txt`: *"migrations
          whose statement count changed: 38"*): 37 up to the `0121` baseline,
          which the gate does not judge, and `0122`, the first judged file it
          reached:
          *"0122_role_messages.sql: `the index only lets the CREATE UNIQUE INDEX agent_roles_role_tenant …` | None"*.
        - [x] **FIX** — `lex()`: one pass that knows `--` and nested `/* */`
          comments, `'…'` and `"…"` with doubled quotes, and `$tag$` bodies,
          splitting only at a `;` outside them. Comments become a space in the
          code and are kept apart for the `-- expand-safe:` reason, which is now
          read from its own statement's comments only. ⛔ A literal and a
          dollar-quoted body stay in the code: a `DO` block runs at migration
          time and `EXECUTE` runs a string, so a contraction inside one is
          refused, and a keyword that is only text there is a refusal a reason
          waives. `scripts/tests/test_migration_expand.py` holds the corpus: every
          statement of every migration starts with a SQL keyword, and the count
          read equals the files on disk, so the control cannot pass on nothing.
        - [x] **FALSIFIED** — the new cases against the committed gate
          (`target/participation_2_2/expand_new_cases_on_old_gate.txt`): *"old
          gate: 21/24 cases right"*, the three wrong ones a semicolon in a
          comment, in a comment inside a statement, and in a literal, each
          hiding the statement after it. The control module against the
          committed gate (`expand_controls_on_old_gate.txt`): all three tests
          FAIL, the corpus one on *"a statement begins `NULL when the item is
          unclaimed …`"* in `migrations/0002_outbox_worker.sql`. `0122` with its
          two reasons removed (`expand_unwaived_0122.txt`): three refusals —
          the unique index, the dropped constraint, the added constraint.
        - [x] **ADDRESSED** — `python3 -B scripts/check_migration_expand.py
          --self-test` → *"self-test: 24 cases pass"*; the gate on the tree →
          both of `0122`'s reasons accepted and *"MIGRATION-EXPAND: OK — 1
          migration(s) after the baselines"*; `python3 -B -m unittest
          scripts/tests/test_migration_expand.py` → *"Ran 3 tests … OK"*.
        - [x] **NO REGRESSION** — `bash scripts/check_self_tests.sh` rc=0 (it
          runs this gate's `--self-test` on every commit, and always has);
          `SCRIPT-CONTROLS` runs the new module when the script is staged.
        - [x] **STRICT LINT** — the commit's Rust is `.2.2`'s, linted once:
          `cargo clippy --workspace --all-targets --all-features --locked -- -D
          warnings` → *"Finished `dev` profile … in 23m 08s"*, rc=0
          (`target/participation_2_2/clippy2.log`).

      - ID: `PARTICIPATION.2.2.2`
        Status: `proposed` — opens when a `format!`-built INSERT or UPDATE first binds a Rust instant.
        Goal: `BOUND-INSTANTS` reads only SQL written as a literal in the
          `sqlx::query*` call. Census at `.2.2`: two writes in product code are
          built with `format!` — `messages::insert` (rewritten as a literal by
          `.2.2`) and `tenant_import::write`, which binds a JSON array and no
          instant — so nothing escapes it today. The census should refuse a
          `format!`-built write it cannot read rather than skip it.
        > 🔴 **Corrected by `PARTICIPATION.3.3.1` (2026-10-03).** *"two writes"*
        > was wrong: the pattern behind it (`UPDATE [a-z_]* SET`) could not match
        > `UPDATE {} SET` or an aliased `UPDATE … t SET`. `git grep -n -A3 -E
        > 'query(_as|_scalar)?(::<[^>]*>)?\(\s*&format!\(' -- 'crates/*/src/*.rs' |
        > grep -E '"(INSERT INTO|UPDATE|DELETE FROM|WITH)'` finds three today:
        > `tenant_import::write`, and in `authority/revocation.rs` the
        > revocation's `UPDATE {} SET … revoked_at = $3` and the token voiding's
        > `voided_at = $3`. Both bind the transaction's database clock, so the
        > conclusion stands — nothing escapes — and the count is three, not one.

    - ID: `PARTICIPATION.2.3`
      Status: `done` — `REASONBRAID-REPAIR-0670`; taken and closed 2026-10-02. Security class **1**.
      Goal: reading and acknowledging: `GET /v1/messages` after a cursor,
        `POST /v1/messages/{id}/ack`, dedup by the sender's idempotency key,
        expiry derived on read, `GET /v1/messages/sent` with each message's
        state; a control writes a message while the recipient's node is offline
        and reads it after the node returns.
      - [x] **BUILT** — `crates/reasonbraid-server/src/messages.rs`: `on_side`,
        `page` (a reader's side, `Mailbox` or `Sent`, oldest first by
        `(created_at, message_id)` after an `after` cursor), `acknowledge` (one
        `UPDATE` at the database's clock, then one read that tells `Already`,
        `Expired` and `Missing` apart) and `Stored::delivery`, the recipient's
        whole view. `crates/reasonbraid-server/src/api.rs`: `GET /v1/messages`
        (the calling role only), `POST /v1/messages/{message_id}/ack` (the
        recipient only), `GET /v1/messages/sent` (a role or a person). The
        sender's key deduplicates since `.2.2`, and every state is derived when
        read.
      - [x] **DECIDED** — (1) the cursor is a message id the reader is shown to
        own before the page is read, so a page cannot start inside another's
        mailbox, and a cursor that is not the reader's is answered as a missing
        one. (2) A read with no cursor starts at the oldest waiting message:
        a cursor only pages, so a send that commits behind a reader's cursor is
        never lost, only found by the next read from the start. (3) The first
        acknowledgement stands and a repeat is answered with it. (4) An expired
        message cannot be acknowledged (`409`), so the sender's view never
        turns `expired` into `acknowledged`. (5) Reading is the calling role's
        own act, admitted by identity alone, as `GET /v1/calls/offered` is.
      - [x] **ROOT CAUSE** — after `.2.2` a message was kept and nothing
        listed it: `git grep -n '"/v1/messages' crates/reasonbraid-server/src/api.rs`
        at `e45fb17e` → one route, `POST /v1/messages`; no reader, no
        acknowledgement, no sender's view.
      - [x] **FIX** — as BUILT above; the book's chapter gained reading,
        acknowledging and the sender's view, and its *not built* list lost them.
      - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh messages` →
        *"test result: ok. 15 passed; 0 failed"*
        (`target/participation_2_2/live_messages_23.log`), the five new
        controls: three messages read oldest first two by two, the second page
        ending with `"next": null`, a limit of 0 or 201 refused; another role,
        another tenant's role and a person read nothing of a mailbox (the
        person 403), a cursor of another's message refused as a missing one,
        and neither of the two others acknowledges it, the row's
        `acknowledged_at` still null; an acknowledgement leaves the mailbox,
        its repeat answers with the first, the sender reads `acknowledged` at
        that instant; a message backdated past its expiry leaves the mailbox,
        reads `expired` to its sender beside a `queued` one, and its
        acknowledgement is `409 invalid_transition`; and DOC-0255's control —
        the recipient's node online by handshake, its lease run out, the
        message sent while it is offline, the node back by a second handshake,
        and the role reading the message whole. The suite ran before two edits
        that change no product behaviour: formatting, and a unit test's
        255-byte key (`.2.2`'s mutation finding).
      - [x] **STRICT LINT** — `cargo clippy -p reasonbraid-server --all-targets
        --all-features --locked -- -D warnings` on the final tree → *"Finished
        `dev` profile … in 11m 12s"*, rc=0 (`clippy_23.log`); `cargo fmt --all
        -- --check` clean.
      - [x] **NO REGRESSION** — `cargo test -p reasonbraid-server --lib
        --locked` → *"ok. 290 passed; 0 failed; 4 ignored"* (`libtests_23.log`),
        `.2.2`'s 289 and the new one on the two views. The change adds three
        routes and leaves the send, the schema and every other route as they
        were, so the 52-suite run of `.2.2` stands; the full run comes back at
        the next milestone, as the CI policy asks.
      - [x] **MUTANTS** — run against `7f17de0f` and recorded by the next
        commit (`REPAIR-0671`): `run_mutants_live.py target/p2_3/mutants
        target/p2_3/diff.patch --cargo-arg=--lib --cargo-arg=--test=messages`
        in `target/mutants-wt` → *"32 mutants tested in 22m: 15 caught, 17
        unviable"*, none missed (`target/mutants-wt/target/p2_3/mutants_server.log`).
      - [x] **LOCKSTEP** — `docs/book/src/messages.md` (three sections, the
        routes, the *not built* list), `contents.md`, `book-index.md`;
        `.doctrine/book_surface_verdicts.tsv` re-judged at `3:-`; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PARTICIPATION.2.4`
      Status: `done` — `REASONBRAID-REPAIR-0671`; taken and closed 2026-10-02. Security class **1**.
      Goal: refusal by the recipient: a refusal list the recipient sets and
        clears (a named sender, or every sender); a refused send answers `403
        recipient_refuses`.
      - [x] **BUILT** — `migrations/0123_message_refusals.sql`: one row per
        recipient role and the sender it refuses, `*` for every sender, keyed
        into `agent_roles (role_id, tenant_id)`. `crates/reasonbraid-server/src/messages.rs`:
        `refuses`, `principal_in_tenant`, `refusals`, `refuse`,
        `clear_refusal`. `crates/reasonbraid-server/src/api.rs`: `GET
        /v1/messages/refusals`, `PUT` and `DELETE
        /v1/messages/refusals/{sender_id}` (the calling role's own list), the
        new reason code `recipient_refuses` (403), and the send's sixth check.
      - [x] **DECIDED** — (1) the refusal is checked after the recipient and
        the reply target and before the quota, so a refused send consumes none
        of the sender's bound and writes no message; its allowed authorization
        record still commits, as for every refusal after admission. (2) A
        named sender must be a role or a person of the tenant, the same answer
        for one of another tenant and one that does not exist, so the list
        holds no junk and reveals nothing. (3) Setting is idempotent (`201`
        new, `200` and `replayed` when it stood); clearing says whether one
        stood. (4) `carry` on export: the refusals are the recipient's
        standing choice.
      - [x] **FOUND** — `.2.2`'s lockstep missed `errors.md`'s
        `quota_exceeded` row, which names every emitter: `POST /v1/messages`
        (the sender scope) is added there now.
      - [x] **ROOT CAUSE** — DOC-0255 §6 asks that a recipient can refuse a
        sender; after `.2.3` nothing could: `git grep -n refus -- crates/reasonbraid-server/src/messages.rs`
        at `7f17de0f` finds no refusal, and every send to an existing role of
        the tenant landed.
      - [x] **FIX** — as BUILT above; `docs/book/src/messages.md` gains the
        sixth check and *Refusing a sender*, `errors.md` the code and the
        sender scope, `qualification-review.md`'s count of emitted codes 25 →
        26 (15 outside §9.8; `python3 -B scripts/census_reason_codes.py` →
        *"codes the SERVER emits : 26"*). Cleanup plans: `message_refusals`
        before its parents in all 32 (`check_fixture_plan_children.py` rc=0).
      - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh messages …`
        → `messages` *"ok. 18 passed"* (`target/participation_2_2/live_24.log`),
        the three new controls: a refused sender turned away `403
        recipient_refuses` with no message and no quota event, another sender
        and the person still reaching the role, the refusal set twice (`201`,
        then `200` replayed) and cleared twice (`cleared` true, then false),
        and the first sender reaching the role again; `*` turning away a role
        and a person, listed as `*`, the refusing role still sending; a sender
        of another tenant and a missing one refused alike, a person with no
        list (403), and one role neither reading nor clearing another's
        refusal, which stands.
      - [x] **STRICT LINT** — `cargo clippy -p reasonbraid-server --all-targets
        --all-features --locked -- -D warnings` → *"Finished `dev` profile …
        in 12m 18s"*, rc=0 (`clippy_24.log`); `cargo fmt --all -- --check` clean.
      - [x] **NO REGRESSION** — the same run: `tenant_export` 3, `tenant_import`
        7, `site_operator_cli` 6 (the book's grants executed), `migration_upgrade`
        11, `mcp` 7 and `cli_end_to_end` 7 (their plans changed), every one
        passing; `cargo test -p reasonbraid-server --lib --locked` → *"ok. 290
        passed; 0 failed; 4 ignored"* (`libtests_24.log`), the export's two
        grant tests held to the book's SQL among them.
      - [x] **LOCKSTEP** — `messages.md`, `errors.md`, `qualification-review.md`,
        `site-authority.md` (both grants), `contents.md`, `book-index.md`;
        `.doctrine/tenant_data_verdicts.tsv` (`carry`),
        `.doctrine/book_surface_verdicts.tsv` re-judged at `5:-`; this tree,
        `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
      - [x] **MUTANTS** — run against `ddaa8d8d` and recorded by the next
        commit (`REPAIR-0672`): *"36 mutants tested … 17 caught, 17 unviable"*
        and 2 missed (`target/mutants-wt/target/p2_4/mutants_server.log`), both
        in `ControlApiError::status_for_code`, which this diff touched. The
        deleted `recipient_refuses` arm was unreachable — the map serves only a
        replayed stored rejection and none carries that code — and `.2.5`
        removes it. The whole-function replacement belongs to code this leaf
        did not write and the `messages` suite never replays a stored failure;
        the profiles control that replays a stored `quota_exceeded` refusal
        catches it (`target/p2_4/recheck`: *"1 mutant tested in 2m: 1
        caught"*).

    - ID: `PARTICIPATION.2.5`
      Status: `done` — `REASONBRAID-REPAIR-0672`; taken and closed 2026-10-02.
      Goal: invitations announced through the mailbox: inviting a role writes,
        in the invite's transaction, a message of kind `invitation` naming the
        thread; accepting stays where it is.
      - [x] **BUILT** — `migrations/0124_role_message_thread.sql`: a nullable
        `thread_id` on `role_messages` and a CHECK that an `invitation` names
        one (waived as expand-safe: nothing wrote the kind before it).
        `crates/reasonbraid-server/src/messages.rs`: `Notice` and
        `insert_notice`; both views carry `thread_id`. `crates/reasonbraid-server/src/api.rs`:
        a `thread.invite` arm in the command path's step 5, beside the accept's
        dispatch, writing the notice in the invite's transaction.
      - [x] **DECIDED** — (1) the notice names the thread and the inviter, never
        the subject: an invitee that has not accepted may not be entitled to
        read the thread. (2) One notice per invitation EVENT (`invitation:{event_id}`
        as its key): a replayed invite returns before step 5 and writes
        nothing, a re-invitation writes a fresh notice. (3) It expires with the
        invitation, or after the 30-day default when the invitation never
        does. (4) It is the server's write, not a send: no `message_send`
        grant, no `sender` quota, the invite having passed its own tenant
        quota. (5) A recipient that refuses the inviter gets no notice and the
        invitation stands. (6) Its instant is the database's clock, read once
        in the statement, so no Rust copy can disagree with the stored one.
      - [x] **FOUND** — `.2.4`'s mutation run (against `ddaa8d8d`) missed the
        `recipient_refuses` arm it added to `ControlApiError::status_for_code`:
        that map serves only a REPLAYED stored rejection, and no path stores a
        `recipient_refuses` one, so the arm was unreachable. Removed here.
      - [x] **FOUND** — a lockstep miss of `.2.2`–`.2.4`: the book's
        `roadmap.md`, the page that reports the director's five requirements,
        still said *"None is built yet"* and *"one agent cannot address
        another"*. Its first requirement's row now says what is built and what
        is not.
      - [x] **ROOT CAUSE** — the census (DOC-0254) graded a pending invitation
        reaching its invitee on return as **absent**: *"a pending INVITATION
        reaches it by no path: not the inbox, not the handshake, and no route
        lists a role's invitations"*; at `ddaa8d8d` the command path's step 5
        acted on the accept and the challenge only.
      - [x] **FIX** — as BUILT above; `docs/book/src/messages.md` gains
        *Invitations in the mailbox* and `thread_id` in both views' examples.
      - [x] **ADDRESSED** — the full live run (`target/participation_2_2/live_all_25.log`),
        `messages` among it with 20 controls, the two new: an invite writes one
        notice naming the thread and the inviter and not the subject
        (*"the confidential merger"* absent), expiring with the invitation's
        600 seconds; a replayed invite writes nothing more; a re-invitation
        after a decline writes a second; and an invitee refusing the inviter
        gets no notice while the invitation stands and is accepted (`200`).
      - [x] **NO REGRESSION** — every one of the 52 live suites in one run,
        *"pg-tests: stopped and removed"*: **635 passed, 0 failed, 0 ignored**
        (`.2.2`'s 625 and the 5, 3 and 2 controls of `.2.3`–`.2.5`). Every
        suite that invites a role now writes a notice in the same transaction,
        and every one passes; their cleanup plans already named
        `role_messages`.
      - [x] **STRICT LINT** — `cargo clippy -p reasonbraid-server --all-targets
        --all-features --locked -- -D warnings` on the final tree → *"Finished
        `dev` profile … in 11m 32s"*, rc=0 (`clippy_25.log`); `cargo test -p
        reasonbraid-server --lib --locked` → *"ok. 290 passed"* (`libtests_25.log`).
      - [x] **LOCKSTEP** — `docs/book/src/messages.md`, `roadmap.md`,
        `contents.md`, `book-index.md`; `.doctrine/book_surface_verdicts.tsv`'s
        `messages` judgement names the notice; this tree, `docs/TASK_TREE.md`,
        `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
      - [x] **MUTANTS** — run against `8e7ab03d` and recorded by `.2.5.1`'s
        commit: *"16 mutants tested … 10 caught, 3 unviable"* and 3 missed
        (`target/mutants-wt/target/p2_5/mutants_server.log`), all in
        `ControlApiError::status_for_code`, which removing `.2.4`'s dead arm
        brought into the diff: the function stubbed, and its
        `quota_unconfigured` and `classification_unqualified` arms deleted.
        Owned and closed by `.2.5.1`.

      - ID: `PARTICIPATION.2.5.1`
        Status: `done` — `REASONBRAID-REPAIR-0673`; found by `.2.5`'s mutation run and closed 2026-10-02.
        Goal: every arm of `ControlApiError::status_for_code`, the status a
          REPLAYED stored rejection answers with, held by a control. Removing
          `.2.4`'s dead arm put the function and its neighbouring arms into
          `.2.5`'s diff, and the run found two of them held by nothing.
        - [x] **ROOT CAUSE** — the map serves only a replayed stored rejection
          (`store_rejection` stores `unauthorized`, `quota_exceeded`,
          `quota_unconfigured` and the fold's own refusals), and the only live
          control that replays one asserts a `quota_exceeded`
          (`crates/reasonbraid-server/tests/profiles.rs`,
          `a_role_initiates_repeatedly_and_the_initiator_quota_bounds_it`).
          Census, over every suite: `git grep -n -E
          "quota_unconfigured|classification_unqualified" -- 'crates/*/tests/*.rs'
          | grep -c -i replay` → `0`; the four suites naming either code hold
          seven `["replayed"], true` assertions, all in `profiles.rs`, six
          replaying a success (`200`) and one the `quota_exceeded` refusal
          (`429`). So deleting either arm made such a replay a 500 and nothing
          noticed.
        - [x] **FIX** — `crates/reasonbraid-server/src/api.rs`, test module
          `replayed_rejections`: each refusal built by its OWN constructor,
          its replay required to carry the status that constructor gave (the
          invariant, not a copy of the table), the reused key at 409, and an
          unknown code at 500.
        - [x] **FALSIFIED** — every `status_for_code` mutant against the new
          unit tests, in `target/mutants-wt` with this tree's `api.rs`: the
          function stubbed and each of its twelve arms deleted, **13 of 13
          caught** (`target/mutants-wt/target/p2_5_1/mutants.out/caught.txt`).
          The filter also swept in three field deletions in `directory_match`
          and `ApiState::with_publication_root`, which only the live suites
          exercise; they are not judged by a library-only run.
        - [x] **STRICT LINT** — `cargo clippy -p reasonbraid-server --all-targets
          --all-features --locked -- -D warnings` → *"Finished `dev` profile …
          in 11m 42s"*, rc=0 (`target/participation_2_2/clippy_251.log`).
        - [x] **NO REGRESSION** — `cargo test -p reasonbraid-server --lib
          --locked` → *"ok. 292 passed; 0 failed; 4 ignored"* (`libtests_251.log`):
          the 290 before and these 2. Test code only; no product behaviour
          changes.

    - ID: `PARTICIPATION.2.6`
      Status: `done` — `REASONBRAID-DOC-0256`; taken and closed 2026-10-02.
      Goal: the book's chapter on messages, whole, if `.2.2`–`.2.5` have not
        written it as they landed.
      - [x] **CHECKED WHOLE** — `docs/book/src/messages.md`, written leaf by
        leaf, read against DOC-0255's ten points: the per-role mailbox (*In
        short*), read over the API (*Reading a mailbox*), the `message_send`
        grant (*Who may send*), one tenant (check 4), the per-sender limit
        (check 7, and *What is not built yet* for changing it), refusal
        (*Refusing a sender*), expiry and the sender's view (*What the sender
        sees*), invitations (*Invitations in the mailbox*), the audit and the
        tenant binding (the one transaction; *Where messages go when a tenant
        moves*), engine first (*What is not built yet*). Each has its
        section; nothing was missing.
      - [x] **ADDED** — the glossary's *Mailbox*, so a newcomer meets the term
        before the chapter: `python3 -B scripts/check_glossary.py` → *"GLOSSARY:
        OK — 78 terms, sorted, each linked and used"*; `build_book_pages.py
        --check` and `check_book_spelling.py` OK.
      - [x] **LOCKSTEP** — `glossary.md`, `book-index.md`; this tree (and
        `PARTICIPATION.2` closed), `docs/TASK_TREE.md`, `MEMORY.md`,
        `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PARTICIPATION.2.7`
      Status: `proposed` — opens when the first two tenants must message each other.
      Goal: cross-tenant messaging under a `messaging` scope on federation
        agreements, which changes the pinned `terms_digest` and its backfill.

    - ID: `PARTICIPATION.2.8`
      Status: `pending` — trigger opened; executable work owned by PEER-COLLAB.4.4,
        design .4.4.1 (DOC0316), not a second implementation.
      Goal: the handshake or poll carrying a message count or the messages:
        planned node channel9 under ADR-036 after current8/7; see
        docs/decisions/2026-10-30_budgeted-mailbox-handling.md.

    - ID: `PARTICIPATION.2.10`
      Status: `proposed` — opens when a tenant first needs a ceiling other than the default, or with the owner-only Internet gate's first real use.
      Goal: a route for a tenant administrator to read and change its quota
        ceilings. None exists for any of the six scopes: DOC-0255 §5 said the
        `sender` ceiling changes "on the existing surface", and `.2.2` found no
        surface (`git grep -n "UPDATE usage_quotas" -- 'crates/*/src/*'` finds
        none). Today a ceiling changes in the database.

    - ID: `PARTICIPATION.2.9`
      Status: `pending` — trigger opened; executable work owned by PEER-COLLAB.4.4,
        design .4.4.1 (DOC0316), no automatic handling enabled.
      Goal: a node handing a message to its harness, and the harness answering
        it: how a harness replies, under what budget, needs its own design.

  - ID: `PARTICIPATION.3`
    Status: `done` — closed 2026-10-03; designed by `.3.1` (DOC-0257), built as `.3.2`–`.3.4`; `.3.3.2`, `.3.5` and `.3.6` stay `proposed`, each with its trigger.
    Goal: temporarily vs permanently offline — a participant that is away (its items wait) is distinguished from one that is gone (its items are not left waiting for ever). The survey found seven presence states, `offline` and `held` covering "away", revocation reading as a REVERSIBLE `suspended`, no retired or decommissioned state, and a revoked node's queued rows staying `queued` indefinitely.
    Acceptance: the children below, each with controls.
    Verification: `pending`
    Commit: `pending`

    - ID: `PARTICIPATION.3.1`
      Status: `done` — `REASONBRAID-DOC-0257`; taken and closed 2026-10-02.
      Goal: the design record before any code: what *gone* is, who declares
        it, that re-enrolment does not undo it, and what becomes of each kind
        of item waiting for a gone role — invitations, recruitment offers,
        queued work and messages — with the notice its sender gets; from a
        sourced map of the machinery it must change.
      - [x] **MEASURED** — a read-only map, every claim with its location: no
        role lifecycle anywhere (`agent_roles` has none and no production code
        updates or deletes a role, a node or an enrolment); presence's seven
        states and its five readers; `suspended` undone by a replacement
        enrolment by design (`migrations/0017`, `0076`); a revoked node back
        on any `tenant_admin`'s token; seven paths checking only that the role
        row exists; an invitation changing only through a thread command, the
        only third-party close `thread.remove_participant`; queued work's
        terminals derived from the ADMITTING grant, so revise work outlives its
        role; offers stateless, re-resolved by presence at close; the mailbox
        role-only.
      - [x] **THE DECISION** — `docs/decisions/2026-10-02_gone-is-a-retired-role-declared-by-its-tenant.md`:
        gone is a RETIRED role, declared by the tenant's administrator with a
        reason (`POST /v1/admin/roles/{role_id}/retire`, EXCLUSIVE guard, a new
        effect kind `role_retire`), never inferred and never undone; grants and
        certificates revoked; re-enrolment and tokens refused; the role refused
        as a principal on every path; presence's eighth state `retired`
        (ROADMAP §10.2 amended where it is built); what waited for it settled
        where its sender looks (thread removals, quarantined revise work,
        offers and messages read as retired). People out of scope.
      - [x] **FOUND** — three stale claims, corrected here: the runbook
        `docs/runbooks/node-lost-replaced.md` said no new work is dispatched to
        a lost node, and dispatch enqueues and withholds; the book's
        `annex-authority.md` and `qualification-review.md` counted fourteen
        administrative operations (sixteen since `node_attempt_adjudicate` and
        `node_command_replay_possible_duplicate`; six take a reason, not four);
        and `docs/decisions/2026-09-07_node-channel-wiring.md`'s `DISPATCH-001`
        had the invite enqueue work, which the accept does now (a 🔴
        correction). Also a lockstep miss of `.2.2`: the annex gave a person
        fourteen dev actions, fifteen since `message_send`. Two comments in
        `crates/reasonbraid-core/src/authority/effect.rs` still say fourteen;
        `.3.2` changes that file and corrects them.
      - [x] **LOCKSTEP** — the record and its `INDEX.md` row, `KNOWLEDGE_MAP.md`;
        this tree; `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`,
        `LIVE_STATUS.md`.

    - ID: `PARTICIPATION.3.2`
      Status: `done` — closed 2026-10-03; built as `.3.2.1`, `.3.2.2` and `.3.2.3`. Security class **1**.
      Goal: the act and its consequences for the role: `role_retirements`, the
        route, the effect kind `role_retire` (and `effect.rs`'s two stale
        *fourteen*), grants and certificates revoked, enrolment and tokens
        refused, the retired role refused as a principal on every path the
        census finds, `recipient_retired`, presence `retired` with ROADMAP §10.2
        amended; controls for each.

      - ID: `PARTICIPATION.3.2.1`
        Status: `done` — `REASONBRAID-REPAIR-0674`; taken 2026-10-02, closed 2026-10-03.
        Goal: the act: `role_retirements`, `POST /v1/admin/roles/{role_id}/retire`
          in one EXCLUSIVE-guard transaction (admission, reason, the role
          locked, its grants and its node's certificates revoked, the epoch
          bumped once, the `role_retire` effect recorded), and coming back
          refused: a token for its node, a token redeemed after it, and an
          enrolment by its name.
        - [x] **BUILT** — `migrations/0125_role_retirements.sql` (the table,
          keyed into `agent_roles` and into its admission; the effects CHECK
          widened by `role_retire` in one waived statement);
          `crates/reasonbraid-core/src/authority/effect.rs` (`RoleRetire`, its
          wire form, `KINDS` 17, and the stale *fourteen*/*sixteen* sentences
          rewritten to count nothing); `crates/reasonbraid-server/src/authority/role_admin.rs`
          (`retire_role_in_one_transaction`, `role_retired`);
          `POST /v1/admin/roles/{role_id}/retire` in `api.rs`; the refusals in
          `issue_enrollment_token_in_one_transaction` (a recorded
          `invalid_transition` effect), in `/v1/nodes/enroll` (an audited
          refusal) and in `enroll_in_guard` (409 instead of the replay).
        - [x] **DECIDED** — (1) the epoch is bumped once even when the role
          held nothing active: its cached node-side decisions must go stale with
          it. (2) A malformed role id is refused 400 before the admission, as
          every typed path id is; a well-formed id of another tenant or none is
          one 404 after it. (3) The node a role runs on is found both by the dev
          rule's own id and through `role_execution`, so an origin-bound import
          is covered too. (4) `carry` on export: which roles are gone is the
          tenant's record.
        - [x] **ROOT CAUSE** — the map behind DOC-0257: no role lifecycle
          exists (`agent_roles` has none and `git grep -n -E "UPDATE agent_roles|DELETE FROM agent_roles" -- 'crates/*/src/*'`
          → nothing), and a revoked node returns on any administrator's token.
        - [x] **FIX** — as BUILT above; `docs/book/src/authority.md` gains
          *Retiring a role*; the export, the operator's two grants and all 33
          cleanup plans name `role_retirements` (the `authority` suite's plan
          was the one a sweep keyed on `role_messages` missed, and
          `check_fixture_plan_children.py` found it); `BOUND-INSTANTS` judges
          its two bound instants as the database's clock.
        - [x] **ADDRESSED** — the new suite `retirement`, *"ok. 3 passed"*
          inside the full run (`target/participation_2_2/live_all_321.log`): a
          role whose node enrolled for real is retired, `revoked_grants` ≥ 1
          and `revoked_certificates` 1, no grant or certificate of it active
          after, the epoch advanced by exactly one, the `role_retire` effect
          `applied` with the reason; a repeat 409 recorded `no_op`, another
          tenant's role and a missing one one 404 (and the foreign role
          untouched), a malformed id 400, a role without `tenant_admin` 403;
          and a token issued before the retirement refused on redemption with
          the audited reason and no certificate written, a fresh token refused
          `invalid_transition`, and an enrolment by the retired name 409.
        - [x] **STRICT LINT** — `cargo clippy -p reasonbraid-core -p
          reasonbraid-server --all-targets --all-features --locked -- -D
          warnings` → *"Finished `dev` profile … in 2m 44s"*, rc=0
          (`clippy_321.log`).
        - [x] **NO REGRESSION** — the full live run: **53 suites, 638 passed, 0
          failed** (*"pg-tests: stopped and removed"*); `cargo test -p
          reasonbraid-core` rc=0 (the effect round trip over all 17 kinds);
          `cargo test -p reasonbraid-server --lib` → *"ok. 292 passed"*
          (`libtests_321.log`); `administrative_effects` holds the CHECK equal
          to `KINDS` and passes.
        - [x] **LOCKSTEP** — `authority.md`, `site-authority.md`, `contents.md`,
          `book-index.md`; `.doctrine/tenant_data_verdicts.tsv`,
          `.doctrine/book_surface_verdicts.tsv` (the `admin` family at
          `25:-`); this tree, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`,
          `LIVE_STATUS.md`.
        - [x] **MUTANTS** — run against `bcc62abd` and recorded by the next
          commit (`REPAIR-0675`). Server, against `retirement`: *"19 mutants
          tested … 6 caught, 11 unviable"*, 2 missed
          (`target/mutants-wt/target/p3_2_1/mutants_server.log`): the token
          refusal's guard forced true, and `role_retired` stubbed true — each
          a refusal no control asked of a LIVE role. The suite now replays a
          live role's enrolment (`replayed`, its own id) and asks a live node
          for a second token (`invalid_command`); both mutants re-run against
          it are caught (`target/p3_2_1/recheck2`: *"2 mutants tested in 2m: 2
          caught"*). Core, with its effect round trip: *"3 mutants tested in
          50s: 2 caught, 1 unviable"* (`core2.log`); a first core run with the
          library tests alone missed the two `kind()` stubs, which only that
          round trip holds.

      - ID: `PARTICIPATION.3.2.2`
        Status: `done` — `REASONBRAID-REPAIR-0675`; taken and closed 2026-10-03.
        Goal: presence's eighth state `retired`: an appended `node_presence`
          column, the five readers, recruitment never offering to it, ROADMAP
          §10.2 amended, the book.
        - [x] **BUILT** — `migrations/0126_node_presence_retired.sql` (`retired`
          appended by `CREATE OR REPLACE`, every other column as `0079` wrote
          it); `PresenceState::Retired` in `crates/reasonbraid-server/src/presence.rs`,
          second only to `unknown`, and `presence_state` taking `retired`; the
          five readers — the node read (`node_channel.rs`), the administrative
          list, the call respondent gate, `directory_match` and
          `directory_presence` (`api.rs`) — passing it; ROADMAP §10.2 amended.
        - [x] **DECIDED** — the two readers that resolve a ROLE through
          `role_execution` (the respondent gate, and the directory's
          imported-role branch) ask whether the role itself is retired as well
          as its node: an origin-bound import runs on another tenant's node,
          where the view's tenant-bound test cannot see this tenant's act.
        - [x] **ROOT CAUSE** — presence had seven states and none permanent
          (DOC-0254's census): a retired role's node read `suspended`, which a
          replacement lifts, or `offline`, which only means away.
        - [x] **FIX** — as BUILT above; the book's `node-channel.md` (*Presence
          has eight states*), `glossary.md` (*Presence*), `authority.md`
          (*Retiring a role* now points to it) and `roadmap.md` (the second
          requirement's row); a ⭐ note on the seven-states decision record.
        - [x] **ADDRESSED** — `retirement`, *"ok. 4 passed"* inside the full
          run (`target/participation_2_2/live_all_322.log`): the enrolled,
          never-leased node of a role reads `offline` at the node read and the
          administrative list, and `retired` at both once the role is retired —
          though its certificate is revoked too, which alone would read
          `suspended`. `migration_upgrade`'s new control migrates a populated
          database through `0125` and then `0126`: `retired` is the only
          column added, `false` for a node nobody retired, every other column
          unchanged. `presence::tests::retired_outranks_every_state_but_unknown`
          holds the precedence over five other combinations.
        - [x] **STRICT LINT** — `cargo clippy -p reasonbraid-server --all-targets
          --all-features --locked -- -D warnings` → *"Finished `dev` profile …
          in 10m 29s"*, rc=0 (`clippy_322.log`).
        - [x] **NO REGRESSION** — the full live run: **53 suites, 640 passed, 0
          failed** (the five presence readers' suites among them:
          `node_channel`, `profiles`, `regions`, `operator_surfaces`); `cargo
          test -p reasonbraid-server --lib` → *"ok. 293 passed"*
          (`libtests_322.log`).
        - [x] **LOCKSTEP** — ROADMAP §10.2; `node-channel.md`, `glossary.md`,
          `authority.md`, `roadmap.md`, `contents.md`, `book-index.md`; the
          seven-states record; `docs/ARTIFACT_CLEANUP.md` (the §8 cleanup of
          2026-10-03, run in this leaf); this tree, `docs/TASK_TREE.md`,
          `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
        - [x] **MUTANTS** — run against `b73c39bf` and recorded by the next
          commit (`REPAIR-0676`), against `retirement`: *"16 mutants tested …
          4 caught, 11 unviable"*, 1 missed
          (`target/mutants-wt/target/p3_2_2/mutants_server.log`):
          `respondent_candidate` stubbed to `None`, a whole-function stand-in
          for code this leaf only extended, which the `retirement` suite never
          reaches (it answers no call). The profiles control that joins a call
          catches it (`target/p3_2_2/recheck`, `--test=profiles --
          the_call_artifact_rides_the_invitation_machinery`: *"2 mutants
          tested in 3m: 1 caught, 1 unviable"*).

      - ID: `PARTICIPATION.3.2.3`
        Status: `done` — `REASONBRAID-REPAIR-0676`; taken and closed 2026-10-03.
        Goal: a retired role refused as a principal on every path the census
          finds (sender, respondent, reader of its mailbox and offers, invitee,
          offered role, recipient), and `recipient_retired`.
        - [x] **MEASURED** — `python3 -B scripts/census_admission_paths.py`:
          66 routes admit a role by its identity alone, 30 of them writes —
          the mailbox's five, the call response, the offered calls, the policy,
          evaluation, routing, snapshot and deployment families; every other
          route reaches an authorization primitive, which the retirement's
          revoked grants already refuse.
        - [x] **BUILT** — `refuse_retired_principal` in `crates/reasonbraid-server/src/api.rs`,
          ONE middleware layered on the whole API router, refusing a request
          that presents a retired role `403 unauthorized` before any handler;
          `ControlApiError::recipient_retired` (`410`), checked in
          `send_message` after the recipient; a retired invitee refused in
          `threads.rs`'s invite; `recruitment::offer_to_subscribers` skipping
          retired roles.
        - [x] **DECIDED** — (1) one gate rather than 66 checks: a per-route check
          is how one route is missed, and a layer covers routes added later by
          construction. (2) It answers `unauthorized`, not a new code: the
          caller is refused authority. (3) A send to a retired role is `410
          Gone` with `recipient_retired`, distinct from a missing role's `400`,
          as DOC-0257 decided. (4) A request with no principal, a person, or an
          unparseable header passes the gate unchanged, so every existing
          refusal keeps its answer.
        - [x] **ROOT CAUSE** — after `.3.2.2` a retired role's grants were
          revoked, which refuses every route that reaches an authorization
          primitive, and the 66 identity-only routes measured above still
          admitted it: its mailbox, its offers, a call response, its refusal
          list, the shared reads.
        - [x] **FIX** — as BUILT above; `docs/book/src/errors.md`
          (`recipient_retired`), `messages.md` (the fourth check),
          `authority.md` (*Retiring a role*: a retired role acts on nothing),
          `recruitment.md` (a retired role is offered nothing),
          `qualification-review.md` (27 emitted codes, 16 outside §9.8:
          `python3 -B scripts/census_reason_codes.py` → *"codes the SERVER
          emits : 27"*).
        - [x] **ADDRESSED** — `retirement`, *"ok. 7 passed"* inside the full
          run (`target/participation_2_2/live_all_323.log`), the three new: a
          retired role refused `403` with *retired* in the answer at eight
          routes across the families — its mailbox, its sent view, its refusal
          list read and write, its offered calls, a send, a shared policy read,
          a thread listing — having written nothing, while a live role and a
          person are served; a send to it `410 recipient_retired`, a missing
          role still `400 invalid_command`, nothing kept and no quota event;
          and an invite naming it refused with *retired*, while a call whose
          interests it declared offers the live role only (`offered_to` 1).
        - [x] **STRICT LINT** — `cargo clippy -p reasonbraid-server --all-targets
          --all-features --locked -- -D warnings` → *"Finished `dev` profile …
          in 10m 39s"*, rc=0 (`clippy_323.log`).
        - [x] **NO REGRESSION** — the full live run, the gate in front of every
          request in it: **53 suites, 643 passed, 0 failed**; `cargo test -p
          reasonbraid-server --lib` → *"ok. 293 passed"* (`libtests_323.log`).
          `FIXTURE-WRITE-REACH` then found the suite's shared policy read
          reaching `policy_versions` and `site_audit`, which its plan did not
          delete; both are planned now, and the suite rerun on that plan →
          *"ok. 7 passed"* (`live_ret_323.log`).
        - [x] **LOCKSTEP** — `errors.md`, `messages.md`, `authority.md`,
          `recruitment.md`, `qualification-review.md`, `contents.md`,
          `book-index.md`; this tree (and `.3.2` closed), `docs/TASK_TREE.md`,
          `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md`.
        - [x] **MUTANTS** — run against `8be25869` and recorded by the next
          commit (`REPAIR-0677`), against `retirement`: *"7 mutants tested …
          5 caught, 2 unviable"*, none missed
          (`target/mutants-wt/target/p3_2_3/mutants_server.log`).

    - ID: `PARTICIPATION.3.3`
      Status: `done` — `REASONBRAID-REPAIR-0677`; taken and closed 2026-10-03; its child `.3.3.2` stays `proposed` with its trigger.
      Goal: what waited for the role: its open threads' removals, its revise
        work quarantined, its offers and messages read as retired; a control
        that leaves an invitation, an offer, queued work and a message waiting,
        retires the role, and sees each settled where its sender looks.
      - [x] **BUILT** — `crates/reasonbraid-server/src/authority/role_admin.rs`:
        the retirement's transaction quarantines every row of the role's node
        that is neither consumed nor already dead-lettered, `role_retired`.
        `crates/reasonbraid-server/src/api.rs`: `settle_retired_threads`, run by
        the retire route after the retirement commits and again on a repeat,
        removing the role from each open thread where it is invited or seated
        by `thread.remove_participant` through `run_thread_command`; the answer
        gains `quarantined_work` and `threads_removed`.
        `crates/reasonbraid-server/src/messages.rs`: the state
        `recipient_retired`, read by the sender's view.
      - [x] **DECIDED** — (1) every waiting row is quarantined, the role's own
        contribute work as well as revise work: the grant revocation already
        made the former `revoked`, quarantine outranks that, and one rule is
        simpler than two with the same result. (2) The thread removals run
        after the retirement commits, not inside it: a thread changes only
        through the command path, which takes its own transaction and the
        tenant's SHARED guard, and the retirement holds the EXCLUSIVE one.
        Each removal's key (`retire:{role}:{thread}`) makes a repeat a replay,
        and a repeat retirement re-runs the settlement, so a removal a crash
        interrupted is finished by the next attempt. (3) `recipient_retired`
        outranks `expired` and loses to `acknowledged`: an acknowledgement made
        before the retirement stands, and for an unread message the
        retirement is the more final fact. (4) Offers need no write: the role
        reads `retired`, so no call's close finds it eligible.
      - [x] **ROOT CAUSE** — after `.3.2` a retired role was refused, and what
        waited for it still waited: its seats stayed `invited` or `accepted`,
        its work stayed `queued`, counting toward its node's backlog, and its
        senders read `queued` (DOC-0254's census: *"nothing re-routes, expires
        or dead-letters on its own"*).
      - [x] **FIX** — as BUILT above; the book's `authority.md` (*Retiring a
        role*: a table of what waited, what happens and where it shows, and the
        repeat that settles again), `messages.md` (`recipient_retired` in both
        state lists), `roadmap.md` (the second requirement's row: built for
        agents, a retired person not built).
      - [x] **ADDRESSED** — `RB_DEMO=0 bash scripts/run_pg_tests.sh retirement
        …` → `retirement` *"ok. 8 passed"* (`target/participation_2_2/live_33.log`),
        the new control: a role invited to one thread and seated in another,
        the seat's work queued for its node, a message to it unread; retired,
        the answer says `threads_removed` 2 and `quarantined_work` equal to the
        queued rows; both seats read `revoked` and each thread records exactly
        one `thread.participant_removed`; the work reads `role_retired` in the
        inbox; the sender's view reads `recipient_retired`; a repeat
        retirement answers 409 *"(0 removed)"* and leaves the two events as
        they were. `messages::tests` holds `recipient_retired`'s precedence.
      - [x] **STRICT LINT** — `cargo clippy -p reasonbraid-server --all-targets
        --all-features --locked -- -D warnings` → *"Finished `dev` profile …
        in 11m 50s"*, rc=0 (`clippy_33.log`).
      - [x] **NO REGRESSION** — the same run: `messages` 20, `invitations` 9,
        `node_inbox` 12, `administrative_effects` 26, all passing; `cargo test
        -p reasonbraid-server --lib` → *"ok. 293 passed"* (`libtests_33.log`).
        The change is the retire route and the sender's view; the 53-suite run
        of `.3.2.3` stands for the rest, and the next milestone runs it again.
      - [x] **LOCKSTEP** — `authority.md`, `messages.md`, `roadmap.md`,
        `contents.md`, `book-index.md`; `scripts/census_bound_instants.py`
        (`.3.3.1`); `.2.2.2`'s census corrected;
        `.doctrine/shared_registry_baseline.tsv` (the retire route now reaches
        the thread command path's three site-global writes through its thread
        removals, adjudicated; the published pair 25/9 → 26/9 in
        `scripts/census_shared_registry_writes.py`, restated in no live
        document); this tree, `docs/TASK_TREE.md`, `MEMORY.md`, `CHANGELOG.md`,
        `LIVE_STATUS.md`.
      - [x] **MUTANTS** — run against `07202019` and recorded by the next
        commit, against `retirement`: *"15 mutants tested in 13m: 3 missed, 9
        caught, 3 unviable"* (`target/mutants-wt/target/p3_3/mutants_server.log`).
        All three misses are in `settle_retired_threads`' handling of outcomes
        its own query makes unreachable without a race or a storage failure:
        the count's `status == OK` guard forced true (a replayed STORED
        rejection would count as a removal), and the error guard forced true
        (a 4xx on one thread — closed, or the role gone, between the query and
        its removal — would abort the rest) or false (a storage failure would
        be skipped instead of returned). No control can reach them without a
        seam that forces the race; owned by `.3.3.2`.

      - ID: `PARTICIPATION.3.3.2`
        Status: `proposed` — opens at the next change to `settle_retired_threads`, or the first report of a miscounted or interrupted settlement.
        Goal: controls for the settlement's three unreached outcomes, through a
          seam that forces them deterministically: a removal answered by a
          replayed stored rejection is not counted, a removal refused 4xx on
          one thread does not stop the others, and a storage failure is
          returned rather than skipped. `.3.3`'s mutation run found all three
          unheld.

      - ID: `PARTICIPATION.3.3.1`
        Status: `done` — `REASONBRAID-REPAIR-0677`, with `.3.3`; found and fixed 2026-10-03. Bug bar class **4** (a census that overstated its reach).
        Goal: `BOUND-INSTANTS` reads an aliased statement. `UPDATE node_inbox i
          SET …` and `INSERT INTO t AS x (…)` were read as no statement at all,
          so four aliased writes stood outside a census that reported *"every
          one adjudicated"*; `.3.3`'s quarantine was the fourth.
        - [x] **ROOT CAUSE** — `scripts/census_bound_instants.py`'s `analyse`
          matched `update\s+([\w.]+)\s+set` and `insert\s+into\s+([\w.]+)\s*\(`,
          so a table followed by an alias was no match and the statement was
          skipped, silently: `git grep -n -E '"UPDATE [a-z_]+ [a-z]{1,3} SET' --
          'crates/*/src/*.rs'` → node revocation, the token voiding, and
          `.3.3`'s certificate revocation and quarantine.
        - [x] **FIX** — both patterns take an optional alias (`AS x` or a bare
          name, `ONLY` too for an update); three self-test cases hold it; the
          four sites it now sees are judged — three the transaction's database
          clock, the outbox lease contained (bound from the caller and never
          read back). The token voiding is `format!`-built, which `.2.2.2` owns,
          and that leaf's census is corrected here: three such writes, not one.
        - [x] **FALSIFIED** — the committed census, imported as a module, on the
          two cases: *"old gate on an aliased update: []"*, *"old gate on an
          aliased insert: []"*.
        - [x] **ADDRESSED** — `python3 -B scripts/census_bound_instants.py
          --self-test` → *"self-test ok — 27 controls"*; `--check` → *"OK — 60
          sites over 58 keys, every one adjudicated"* (from 56 over 54).
        - [x] **NO REGRESSION** — every earlier judgement still matches its
          computed facts (`--check` would refuse a moved one), and `bash
          scripts/check_self_tests.sh` runs this self-test on every commit.
        - [x] **STRICT LINT** — the commit's Rust is `.3.3`'s, linted once:
          `cargo clippy -p reasonbraid-server --all-targets --all-features
          --locked -- -D warnings` → *"Finished `dev` profile … in 11m 50s"*,
          rc=0 (`target/participation_2_2/clippy_33.log`).

    - ID: `PARTICIPATION.3.4`
      Status: `done` — `REASONBRAID-DOC-0258`; taken and closed 2026-10-03.
      Goal: the book: presence's eighth state and a section on retiring a role,
        if `.3.2`–`.3.3` have not written it whole.
      - [x] **CHECKED WHOLE** — the book read against DOC-0257's eight points:
        gone declared, never inferred (`authority.md`, *Retiring a role*);
        permanent; authority and machine removed; nothing brings it back (its
        refusals listed); not a principal (the gate); presence's eighth state
        (`node-channel.md`, `glossary.md`'s *Presence*); what waited settled
        where its sender looks (the section's table); people out of scope —
        the one point only `roadmap.md` carried, now said in *Retiring a role*
        too.
      - [x] **ADDED** — the glossary's *Retired role*: `python3 -B
        scripts/check_glossary.py` → *"GLOSSARY: OK — 79 terms, sorted, each
        linked and used"*; `build_book_pages.py --check` and
        `check_book_spelling.py` OK.
      - [x] **LOCKSTEP** — `glossary.md`, `authority.md`, `book-index.md`; this
        tree (and `PARTICIPATION.3` closed), `docs/TASK_TREE.md`, `MEMORY.md`,
        `CHANGELOG.md`, `LIVE_STATUS.md`.

    - ID: `PARTICIPATION.3.5`
      Status: `proposed` — opens when a tenant first needs a person retired rather than their grants revoked.
      Goal: a retired PERSON.

    - ID: `PARTICIPATION.3.6`
      Status: `proposed` — opens when a vote must close without a retired elector's ballot.
      Goal: a retired role's ballot in a vote already counting, whose
        electorate is fixed at vote entry.

  - ID: `PARTICIPATION.4`
    Status: `proposed`
    Director (2026-09-25, `REASONBRAID-DOC-0173`): the web console must *"behave exactly like the rb CLI tool"*, and both must be *"extremely secure and super intuitive"*: full parity, not a read-only window.
    Director (2026-09-28): the chat interface should, long term, resemble Teams, Slack or Discord *"for their flexibility when humans are involved"*; agents do not care about the interface. The showcase's first note (`SHOWCASE.3`, `.4`) is the earliest measurement of what the director expects of a human client.
    Goal: human clients, CLI and web, production-grade, elegant, fool-proof and intuitive. The survey found the `rb` CLI the primary surface and the web console READ-ONLY by construction, both trusting a development identity header; a human has no production sign-in.
    Acceptance: `pending` — opens after `.1`; its first question is human authentication, which the rest depends on.
    Verification: `pending`
    Commit: `pending`

  - ID: `PARTICIPATION.5`
    Status: `proposed`
    Director (2026-09-25, `REASONBRAID-DOC-0173`): greenlit — *"connect to the internet over HTTPS and fully support sota OAuth sign-in"*, security paramount. Served first as the OWNER-ONLY profile once its own gate record is signed (`REASONBRAID-DOC-0175`); serving anyone else waits on the full G6 record (`docs/runbooks/external-security-review.md`).
    Goal: the CONNECTOR path — a chat app or agent comes to ReasonBraid. MCP is the protocol ChatGPT, Claude and Gemini accept for this: a remote Streamable-HTTP MCP server with OAuth 2.1 per the MCP specification 2026-07-28 (RFC 9728 protected-resource metadata, RFC 8707 resource indicators, client ID metadata documents), and a tool vocabulary that covers what a participant does. The survey found `rb-mcp` stdio-only (HTTP priced and deferred, `docs/decisions/2026-09-20_the-mcp-server-transport-is-stdio-first.md`), six tools, and identity passed as a tool argument.
    Director (2026-09-25, discussion): *"Using chatbots will allow more testing of REASONBRAID."* The recorded view: agreed for exploratory testing (confusing refusals, missing tools, realistic misuse, hostile content coming back through tool results). A chatbot never repeats a run exactly, so it adds to the repeatable controls rather than replacing them: each problem one finds becomes a repeatable control before a fix is claimed.
    Acceptance: `pending` — depends on `.4`'s authentication and on the G6/G7 exposure gate for any cloud-hosted app.
    Verification: `pending`
    Commit: `pending`

  - ID: `PARTICIPATION.6`
    Status: `proposed`
    Director (2026-09-28): the harnesses in use on the director's LAN are the codex, claude, kimi code, qwen code and pi CLIs, over gpt, opus, kimi, qwen and deepseek models; any of them should be able to join, deliberate, conclude and disagree. Two of the five harnesses (claude, codex) have adapters today, as library code `rb-node` does not construct; kimi code, qwen code and pi have none.
    Goal: the ADAPTER path — ReasonBraid runs the agent. The survey found two real adapters (the Claude and Codex CLIs) and a fake; every other surveyed vendor offers an OpenAI-compatible chat API with tool calling, so one qualified OpenAI-compatible API adapter would reach most of them, and their agent CLIs are candidates for further CLI adapters.
    Acceptance: `pending` — opens after `.1`; each adapter is qualified by the §19.4 checklist (`docs/book/src/adapter-boundary.md`).
    Verification: `pending`
    Commit: `pending`

  - ID: `PARTICIPATION.7`
    Status: `proposed`
    Director (2026-09-25, a discussion message, not a decision): test locally first with the chat apps, then host ReasonBraid on a cloud provider (Alibaba Cloud, Google Cloud, AWS and Azure named as candidates); asked whether testing on one provider is enough. The director will open the provider accounts.
    Goal: hosting — the first cloud provider and what changes between providers. The view given in reply: qualify ONE provider fully, and keep the deployment portable (a container, standard PostgreSQL, no provider-only service on the critical path). Then run a smoke test on a second provider before claiming portability. A matrix of four or five providers adds cost without much extra signal, because the differences sit in a few known places: the platform addresses the egress guard must refuse (`SIGNOFF-REPAIR.18` found one it does not), load-balancer idle timeouts on long-lived MCP streams, managed-PostgreSQL restrictions (no superuser, extension allow-lists), secret stores and outbound-network rules. Alibaba Cloud's mainland-China regions add a separate question (ICP filing; reaching model APIs outside China), which is a market choice rather than a test.
    ⚠️ Local testing depends on each client's MCP transport: `rb-mcp` is stdio-only today (`.5`), which desktop and CLI clients can use locally, while ChatGPT accepts only a remote server, so local ChatGPT testing needs the HTTP transport and a reachable endpoint, which is the exposure gate `.5` already names.
    Prerequisite owned by the director: an account on the chosen provider (and later on a second one for the smoke test), with multi-factor sign-in, a billing alert and least-privilege access. ⏰ The director asked to be TOLD WHEN (2026-09-25). The signal is `SIGNOFF-REPAIR.14`'s owner-only candidate being built and needing a real host to be tried on, which comes after the corrective exit bar (`REASONBRAID-DOC-0162`). The agent raises it then as a named blocker in its reply, and not before.
    Acceptance: `pending` — opens after `.5`'s owner-only gate record is signed; the provider is the director's choice.
    Verification: `pending`
    Commit: `pending`

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `PARTICIPATION.4` | `proposed` | waits on engine correctness (DOC-0209: engine before clients and chat): human clients, CLI and web, at full parity; its first question is human authentication. The two engine-side requirements are built (`.2`, `.3`). |
| 1a | `PARTICIPATION.3.4` | `done` | ✅ DOC-0258 — the book's account of retiring a role checked whole; the glossary's *Retired role*. `PARTICIPATION.3` is done. |
| 1a | `PARTICIPATION.3.3` | `done` | ✅ REPAIR-0677 — what waited for a retired role settled where its sender looks; `.3.3.1` fixed `BOUND-INSTANTS`' reach. |
| 1a | `PARTICIPATION.3.2.3` | `done` | ✅ REPAIR-0676 — a retired role acts on nothing (one gate before every route), `410 recipient_retired`, no invite, no offer. `.3.2` is done. |
| 1a | `PARTICIPATION.3.2.2` | `done` | ✅ REPAIR-0675 — presence's eighth state `retired`, at all five readers; ROADMAP §10.2 amended. |
| 1a | `PARTICIPATION.3.2.1` | `done` | ✅ REPAIR-0674 — the retire act: `POST /v1/admin/roles/{role_id}/retire`, grants and certificates revoked, tokens, redemption and the name refused. |
| 1a | `PARTICIPATION.3.1` | `done` | ✅ DOC-0257 — gone is a retired role, declared by its tenant, never undone; what waited for it is settled where its sender looks. |
| 1a | `PARTICIPATION.2.6` | `done` | ✅ DOC-0256 — the messages chapter checked whole against DOC-0255; the glossary's *Mailbox*. `PARTICIPATION.2` is done. |
| 1a | `PARTICIPATION.2.5` | `done` | ✅ REPAIR-0672 — invitations announced through the mailbox: a notice naming the thread, written in the invite's transaction. |
| 1a | `PARTICIPATION.2.4` | `done` | ✅ REPAIR-0671 — refusal by the recipient: `PUT`/`DELETE /v1/messages/refusals/{sender_id}`, `*` for every sender, `403 recipient_refuses`. |
| 1a | `PARTICIPATION.2.3` | `done` | ✅ REPAIR-0670 — reading and acknowledging: `GET /v1/messages`, `POST /v1/messages/{message_id}/ack`, `GET /v1/messages/sent`; read after the recipient's node returns. |
| 1a | `PARTICIPATION.2.2` | `done` | ✅ REPAIR-0669 — sending: `POST /v1/messages`, `message_send`, the `sender` quota, one tenant held by the route and the table's key; `.2.2.1` fixed `MIGRATION-EXPAND`. |
| 1a | `PARTICIPATION.2.1` | `done` | ✅ DOC-0255 — addressed delivery is a role's mailbox, read like offered calls, one tenant first. |
| 1a | `PARTICIPATION.1` | `done` | ✅ DOC-0254 — the census of the two engine-side requirements: requirement 1 mostly absent, requirement 2's *gone* absent; order `.2` then `.3`. |

## Decisions

- `2026-09-25`: two paths, not one. A chat app acts only when its person prompts it, so it takes part through a CONNECTOR (MCP) and finds its pending items in its inbox; an autonomous agent takes part through an ADAPTER that ReasonBraid runs. The director's question *"we should be able to achieve all these using what REASONBRAID calls adapters, right?"* is answered in the record: adapters are half of it.
- `2026-09-25`: sequenced after the corrective exit bar, because every leaf here widens who can reach the server (`REASONBRAID-DOC-0162`). The director agreed the same day.
- `2026-09-25`: the Internet gate splits (`REASONBRAID-DOC-0175`, the director's choice B): owner-only first, gated by our own evidence and a tested owner allowlist; opening to others keeps the independent review and penetration test, *"with extrem care"*.
- `2026-09-25`: the director's point-by-point answers (`REASONBRAID-DOC-0173`): the 64-item cap stands; direct addressing wanted; the web console at full CLI parity; Internet exposure over HTTPS with OAuth greenlit, security without exception.

## Open Questions

- Which vendors' consumer chat apps accept a user-supplied remote MCP server today? The survey confirmed ChatGPT (web, developer mode), Claude (web, desktop, mobile) and Gemini (personal US accounts, English; and Gemini Enterprise); for the others it found desktop apps or CLIs with MCP, and the consumer web apps unconfirmed. Owner: `.1`, re-checked when `.5` opens, because vendors change this monthly.
- One tenant or several for the director's agents? Owner: `.1`, with `PEER-COLLAB`'s same question.

## Blockers

- `.5` for cloud chat apps: the G6/G7 Internet-exposure gate (`LIVE_STATUS.md`, Phase 7: NOT MET). The director greenlit the exposure (2026-09-25); the gate's two external lines need an independent reviewer the director engages (`docs/runbooks/external-security-review.md`, `SIGNOFF-REPAIR.13.1`).

## Acceptance Checklist (required for any leaf that lands a CODE change)

- [ ] **ROOT CAUSE (WHY + WHERE)** — pending.
- [ ] **ADDRESSED (verified)** — pending.
- [ ] **NO REGRESSION** — pending.
- [ ] **FIX / LOCKSTEP** — pending.

## Verification Log

- `pending`

## Commit Log

- `REASONBRAID-DOC-0172`: tree opened, requirements recorded.
- `REASONBRAID-DOC-0173`: the director's answers recorded; `.2`, `.4` and `.5` scoped by them.

## Changelog

- `2026-09-25`: tree opened from the director's five messages of the same day.
