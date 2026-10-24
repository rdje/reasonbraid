# PEER-COLLAB: two peer agents resolve a problem end to end over ReasonBraid

## Metadata

- Tree ID: `PEER-COLLAB`
- Status: `active`
- Roadmap lane: none — a director-requested acceptance track, off the frozen v0.4.1 roadmap (`ROADMAP.md` §26 owns Demonstrations A and B; this is a candidate C and is NOT added to §26 while the freeze holds)
- Created: `2026-09-20`
- Owner: repo-local workflow

## Goal

The director's stated first sign of a working ReasonBraid:

> any one of my running agents can establish a communication channel with one of
> its peers via ReasonBraid and work together until a specific problem involving
> both of them is fully addressed.

The concrete instance is a **bug report between two repositories**. B has git
submoduled A because A provides a feature B uses. Using that feature B observes a
misbehaviour, logs it and tracks it in its own repo, then tells A over ReasonBraid.
The report carries everything A needs to reproduce, fix and validate. Where it does
not, A asks B over the same channel. When A believes it is fixed, A pushes and tells
B to update the submodule and re-test.

## Non-Goals

- Un-freezing `ROADMAP.md` v0.4.1 or writing v0.5.0 (`docs/decisions/2026-09-05_roadmap-v0.4.1-frozen.md`). This tree MEASURES; it does not promote features into the frozen plan.
- External/third-party federation (that is `PHASE-8`'s G8 question). Both peers here are the director's own agents, on one machine or a LAN.
- A general file-transfer service. The question is the narrow one the scenario forces: what must cross the channel for a bug to be reproduced.

## Why this is measurement, not a feature addition

`ROADMAP.md` §68 freezes new features to a parking lot and says the next roadmap
version **must cite measurements, failure observations, or implementation
constraints produced by working code**. This tree produces exactly that: the
scenario is walked against the shipped system and each step is graded with
evidence. The two capability gaps it is expected to confirm are parked in
`docs/parking-lot.md` with this tree as their revisit trigger, so nothing is
silently promoted.

## Acceptance Criteria

- Every step of the director's scenario is graded against the SHIPPED system with a named artefact (a test, a route, a demo line), not an opinion.
- Each gap names the measured constraint that makes it a gap.
- The end-to-end run uses the director's REAL agents through the live adapters, not the demonstration's scripted fake.
- Live docs, the book and the parking lot stay in lockstep.

## Task Tree

- ID: `PEER-COLLAB`
  Status: `active`
  Goal: the director's peer-collaboration scenario, measured then closed
  Children: `.1`, `.2`, `.3`, `.4`, `.5`

  - ID: `PEER-COLLAB.1`
    Status: `done` — `REASONBRAID-REPAIR-0678`; taken and closed 2026-10-03.
    Goal: the census — walk the scenario step by step against the shipped
      system and grade each step with an artefact. The first pass (session
      note, NOT yet evidence) put most of it on Demonstration A's machinery:
      `ROADMAP.md` §26.1 already specifies two nodes enrolling from different
      LAN hosts, durable invitations, independent contribution, challenge and
      revise rounds, crash/duplicate handling and audit reconstruction — and
      `scripts/demo_two_host.sh` runs it green. The census must confirm or
      refute that mapping per step rather than inherit it.
    Acceptance: a table with one row per scenario step, each carrying the
      artefact that proves it or the measurement that shows the gap; no row
      graded from reading alone where a run is possible.
    Record: `docs/decisions/2026-10-03_the-peer-collaboration-census.md`.
    - [x] **THE CENSUS** — seven steps graded: S1 outside ReasonBraid; S2
      partly; S3 exists, by asking; S4 exists, with no read-back once
      acknowledged; S5, S6 and S7 partly. The first pass's mapping REFUTED: the
      two-host demonstration (`python3 -B scripts/run_pg_tests.py --demo
      messages retirement` → *"ALL acceptance checks passed"*, 34 checks, rc=0)
      runs a scripted fake on two threads that never exchange anything, so it
      proves S3 for thread work and S7's reconstruction and nothing of S2, S4,
      S5 or S6. Measured on the runs in `target/peer_collab_1/`: `rb-node
      --help` → `Usage: rb-node [OPTIONS] --journal <JOURNAL> --node-id
      <NODE_ID> --fake-script <JSON>`, rc=0 (the shipped node runs only the
      fake); the library claims (`git::tests::the_submodule_and_lfs_entries_refuse_with_their_names`,
      `git::tests::the_acquired_object_database_is_not_a_stable_identity`,
      `ssrf::tests::every_non_public_class_refuses_with_its_name`,
      `messages::tests`) → test result: ok. 1, 1, 1 and 8 passed; the live
      suites (`RB_DEMO=0 bash scripts/run_pg_tests.sh messages evidence_git_snapshot command_api mcp profiles`) → test result: ok. 21, 5, 46, 6 + 1 and 104 passed; 0 failed; rc=0.
    - [x] **THE PROBE** — the one claim no test covered, a bug report run as a
      conversation: `a_bug_report_runs_as_a_chain_of_replies_between_two_roles`
      (`crates/reasonbraid-server/tests/messages.rs`), B → A `bug_report`, then
      four `reply` turns each naming the one before, each read whole by its
      recipient and acknowledged; at the end both mailboxes are empty and no
      sent view carries a body — `cargo test --test messages` → test result:
      ok. 21 passed; 0 failed.
    - [x] **THE DECISION** — the channel carries the conversation inside one
      tenant; the first gap is the agent (`.4`, opening with a design record);
      `.2` and `.3` re-scoped on measured constraints; a fourth gap, read-back
      after acknowledgement, owned as `.5`.
    - [x] **STRICT LINT** — `cargo clippy -p reasonbraid-server --all-targets
      --all-features --locked -- -D warnings` → `Finished`, rc=0
      (`target/peer_collab_1/clippy.log`).
    - [x] **NO REGRESSION** — a test added, no code changed: `cargo test
      --test messages` → test result: ok. 21 passed (the 20 before it
      unchanged); `rustfmt --check --edition 2021` on the file → rc=0.

  - ID: `PEER-COLLAB.2`
    Status: `proposed`
    Goal: peer artifact exchange — what B attaches to a bug report and A
      retrieves. The census (`.1`) measured the constraints:
      - storage is no longer the blocker — `SIGNOFF-REPAIR.11.24.1.3.2` is
        closed (REPAIR-0325);
      - a message carries no attachment, only a text body of at most 64 KiB;
      - a snapshot's bytes are stored, but no route returns them (only the
        excerpt check and the tenant export read `snapshot_objects`), so A can
        verify a digest and read only what is re-posted as text;
      - a repository tree holding a submodule cannot be acquired: R1 refuses
        a gitlink (`the_submodule_and_lfs_entries_refuse_with_their_names`).
    Acceptance: `pending` — opens when an agent's report first needs more
      than 64 KiB of text, or a file A must read whole. ⛔ A log or a patch fits
      a message body today; a tree does not, and those are different features.
    Verification: `pending`
    Commit: `pending`

  - ID: `PEER-COLLAB.3`
    Status: `proposed`
    Goal: a source-revision pin vocabulary — "I fixed it at `<sha>`" and "I
      tested your fix at `<sha>`" as facts the thread can carry and verify,
      rather than prose in a message body. The census (`.1`) graded the
      existing machinery INSUFFICIENT for it, on three measurements:
      - an evidence reference is a URL registered and never resolved;
      - R1 git pins a commit only from a public https remote: a loopback or LAN
        remote is refused (`every_non_public_class_refuses_with_its_name`), and
        the director's repositories are local;
      - a thread citation's digest must be `sha256:`, so a commit id cannot be
        one; and nothing records *tested*.
    Acceptance: `pending` — its first question is a resolver decision: how a
      revision in a local or LAN repository is verified without opening R1's
      public-only rule.
    Verification: `pending`
    Commit: `pending`

  - ID: `PEER-COLLAB.4`
    Status: `active` — opened 2026-10-03; design and bounded engine slices below.
    Goal: the end-to-end run with the director's REAL agents. The census
      (`.1`) measured why no real agent takes part today:
      - `rb-node` builds only the scripted fake adapter (`--fake-script` is a
        required argument);
      - the Claude and Codex adapters (`crates/reasonbraid-adapter/src/claude.rs`,
        `codex.rs`) are library types driven only by tests and `rb-bench`, one
        with no tools and the other in a read-only sandbox;
      - a node's work item carries the thread's subject and objective, not
        another participant's words, and no node is told of its messages
        (`PARTICIPATION.2.8`) or hands one to its harness (`PARTICIPATION.2.9`);
      - no MCP tool and no `rb` command reads a mailbox.
    Acceptance: `pending` — opens with a design record, as `PARTICIPATION.2`
      and `.3` did: how an agent learns of its messages and work, and what
      repository access an adapter may have, are security decisions before
      they are code.
    Verification: `pending`
    Commit: `pending`

    - ID: `PEER-COLLAB.4.1`
      Status: `done` — `REASONBRAID-DOC-0260`; implementation remains in `.4.2`–`.4.6`.
      Goal: decide the agent-side security design before changing a protocol or
        dispatch path. This is engine work under DOC-0209.
      Acceptance: a decision record distinguishes an existing agent from a
        node-started harness; defines authenticated mailbox delivery, reservation,
        acknowledgement, reply and crash semantics; keeps repository writes out
        of peer-controlled dispatch; maps every mechanism to an executable child;
        states what remains unbuilt in the book. Recheck the three donor policies.
      Record: `docs/decisions/2026-10-03_the-agent-side-is-budgeted-work-not-repository-authority.md`.
      - [x] **DESIGN** — existing-session connector distinguished from node-started
        attempts; recipient opt-in, certificate/lease binding, both budgets,
        version-7 compatibility, durable handling and atomic reply/accounting,
        finite recursion and authorized context specified. The record's table
        covers each mechanism; no repository write profile is opened.
      - [x] **VERIFIED** — producer inspection at `8e748436`; `bash
        scripts/check_action_boundary.sh` → `ACTION-BOUNDARY: OK`. The three
        donor rechecks are recorded; neutral policy unchanged. `make book` →
        HTML book written; `make gate` → all doctrines green, rc=0
        (`target/peer_collab_design_gate.log`). The first sandboxed run refused
        because `ps` was denied; the process-inspection-enabled rerun passed.
        No live-provider claim.
      - [x] **LOCKSTEP** — the messages chapter distinguishes the proposed path
        from the shipped HTTP mailbox; the roadmap page links the design;
        `MEMORY.md`, `CHANGELOG.md`, `LIVE_STATUS.md` and the tree/index updated.
        The live snapshot's `Complete` label corrected to its prescribed `Done`;
        the qualification itself is unchanged.

    - ID: `PEER-COLLAB.4.2`
      Status: `done` — ✅ REPAIR-0679/0680/0681; local storage/restart/previous-reader profile qualified, remote Linux execution follows at the next gate.
      Goal: qualify and repair node-local workload identity persistence before a
        real harness shares the host. Inspection found enrollment and rotation
        using ordinary file writes; first reproduce permissions and symlink
        behavior through the public paths, then repair confirmed defects.
      Acceptance: key material is owner-only regardless of umask; a symlink cannot
        redirect either writer; enrollment and rotation share the protection;
        malformed material is refused without panic. Crash consistency of the
        certificate/key pair is assessed explicitly, not inferred from permissions.

      - ID: `PEER-COLLAB.4.2.1`
        Status: `done` — ✅ REPAIR-0679, including the confirmed macOS ACL gap.
        Goal: reproduce and repair owner-only and non-redirectable identity
          writes in enrollment and rotation; malformed enrollment hex is a
          typed refusal rather than a panic. Existing DER filenames stay compatible.
        Acceptance: public enrollment and rotation controls observe private
          modes under a permissive umask, no symlink target write, intact bytes
          on replacement, and panic-free non-ASCII hex refusal. Both callers
          consume one protected writer; strict node lint/tests and the book pass.
          A pair-level crash-consistency finding is owned by `.4.2.2` before
          claiming this parent complete.
        Reproduction (`2026-10-03`): the committed `rb-node` binary, driven
          against a loopback enrollment stub with synthetic DER, writes both
          files as `0666` under `umask 000`, overwrites an unrelated target
          through either filename's symlink, and exits `101` on `key_der =
          "€0"` after leaving `cert.der`. The probe records only modes, exit
          status and target integrity (`target/peer_identity_probe/`); the
          public regression controls live in
          `crates/reasonbraid-node/tests/rb_node_cli.rs`.
        Root cause: enrollment and `Node::open`'s rotation sink use ordinary
          `fs::write` (umask-derived mode, followed symlink, truncated inode).
          The enrollment-only hex decoder slices UTF-8 by byte indices; the
          channel's earlier repair did not cover this second decoder. The
          enrollment path writes the certificate before decoding the key.
        Additional defect (`2026-10-03`, same owner): the first repaired public
          writer produced `0600` files in a `0755` directory carrying an
          inheritable read ACL, but `key.der` retained an inherited everyone-
          read grant (`target/peer_identity_acl_probe/acl-evidence.txt`). Native
          descriptor probes confirm no ACL as null/ENOENT and the grant as an
          allocated ACL. The native API and Linux POSIX-mask distinction are
          recorded in
          `docs/decisions/2026-10-03_private-identity-storage-includes-acl-refusal.md`.
          Fixed within this leaf: macOS directory and pre-write staged-file ACL
          retrieval must establish absence; an ACL or other retrieval error
          refuses before bytes. Other unqualified host platforms refuse storage.
        - [x] **REPRODUCE / ISSUE** — `cargo test -p reasonbraid-node --test
          rb_node_cli --locked` against the original production code (`a0d04961`): the three
          existing CLI controls pass; all four identity controls fail on the
          expected permission, redirected target, writable-directory and UTF-8
          defects (`target/peer_identity_before.log`). The separate committed-
          binary probe exercises both symlink destinations and observes the
          partial certificate after malformed key hex.
        - [x] **ROOT CAUSE (WHY + WHERE)** — ordinary writes in enrollment and
          the rotation callback; a second, uncorrected string-slicing decoder
          in the binary and certificate-first decoding/publication order. The
          macOS ACL layer is independent of the mode bits; `fchmod(0600)` did
          not remove its inherited read grant.
        - [x] **FIX** — one descriptor-anchored writer stages private files and
          replaces inodes after both preflights; unsafe destination/directory
          types fail closed, and macOS extended ACLs are refused via the held
          descriptor before any bytes. Both callers share it. One byte-based decoder
          supplies enrollment and rotation; both enrollment fields decode first.
        - [x] **ADDRESSED (verified)** — all eight CLI controls pass, including
          private `0600` enrollment under `umask 000`, both redirected names,
          writable-directory refusal, non-ASCII hex and macOS inherited ACL
          refusal. Four rotation controls pass, including old hard-link bytes
          and ACL refusal. `target/peer_identity_acl_after.log`.
        - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py cargo test
          -p reasonbraid-node --locked`: 127 passed, 0 failed, 2 optional live
          provider tests ignored. Existing channel, journal, supervisor, delivery
          and retry controls pass. No live-provider claim.
          After the final fixed-chunk correction, `cargo test -p reasonbraid-node
          --lib --locked` passes 41 and `cargo test -p reasonbraid-node --test
          rb_node_cli --locked` passes 8; both via the project environment.
        - [x] **STRICT LINT** — `python3 -B scripts/project_env.py cargo clippy
          -p reasonbraid-node --all-targets --locked -- -D warnings` passes.
          Rust 1.98's fixed-chunk lint was resolved with `as_chunks::<2>()`;
          final decoder controls follow in the verification log.
        - [x] **LOCKSTEP** — node-channel storage contract and explicit pair
          limit, ACL decision record/index, `DEV_NOTES.md`, `CHANGELOG.md` and
          `LIVE_STATUS.md`; `make book` passes. Resume/frontier update at close.

      - ID: `PEER-COLLAB.4.2.2`
        Status: `done` — ✅ DOC-0261 / REPAIR-0680 / REPAIR-0681; bounded local recovery and previous-reader preparation qualified.
        Goal: assess and qualify certificate/key pair crash consistency and
          compatibility with the previous node reader; fix a confirmed torn-pair
          defect without relabeling per-file atomicity as pair atomicity.
        Acceptance: a controlled interruption between the pair's publications
          yields a usable old or new identity on restart, never a mixed pair;
          a recorded migration/rollback decision preserves the published identity
          contract or names an explicit versioned change, with reproduction and
          restart controls.

        - ID: `PEER-COLLAB.4.2.2.1`
          Status: `done` — ✅ DOC-0261; defect remains owned by `.4.2.2.2`–`.3`.
          Goal: reproduce the current reader's torn-pair behavior with two
            synthetic valid identities, and choose a bounded durable recovery
            and previous-binary rollback contract before changing persistence.
          Acceptance: an interrupted two-rename publication and the shipped
            reader are graded separately; synthetic signature verification
            proves whether the stored pair is usable. The design names every
            crash boundary, privacy requirement, concurrency rule and rollback
            limit; it is documented as proposed, with no shipped-recovery claim.
          Records: `docs/adr/037-local-workload-identity-recovery.md` and
            `docs/decisions/2026-10-03_two-der-renames-need-a-recovery-record.md`.
          - [x] **REPRODUCE / ISSUE** — `python3 -B scripts/project_env.py
            python3 -B scripts/probe_identity_pair.py` on the `6939d38a`
            binary: old/new pairs verify, constructed interrupted pair fails
            signature verification, reader attempts the handshake, exit 1.
            `target/peer_identity_pair_before.json`; no production-writer kill
            or live-provider claim. Both child and reader are reaped.
          - [x] **ROOT CAUSE (WHY + WHERE)** — `identity.rs` publishes the
            certificate and key by independent renames; `rb-node.rs` reads
            independently and parses the key without checking the cert matches.
            The constructed native-rename interruption and cryptographic
            negative control discriminate this mechanism.
          - [x] **FIX** — ADR-037 specifies the next repair experiment's
            bounded private redo record, ordered sync/retirement, no stale
            fallback, directory serialization and explicit offline rollback.
            This leaf fixes the missing recovery decision; the runtime defect
            is not closed and its implementation has the next leaf's owner.
          - [x] **ADDRESSED (verified)** — the complete design covers every
            interruption boundary, unsafe/corrupt state, legacy migration and
            the previous reader. Native macOS independent directory opens
            contend and acquire after release; Linux and production kill-point
            qualification remain explicit next-leaf requirements.
          - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py python3
            -B -m unittest discover -s scripts/tests -p
            test_identity_pair_probe.py`: 2 passed, 0 failed. The signature
            control observes coherent/mixed/coherent; the stage control refuses
            storage/parser/unrelated-transport failures. `make book` passes;
            no Rust or runtime behavior changes in this leaf.
          - [x] **LOCKSTEP** — ADR and index, promoted finding and index,
            node-channel book, `DEV_NOTES.md`, `CHANGELOG.md`, `LIVE_STATUS.md`,
            resume pointer and frontier; book build rc=0 in
            `target/peer_identity_pair_design_book.log`.

        - ID: `PEER-COLLAB.4.2.2.2`
          Status: `done` — ✅ REPAIR-0680; focused verification complete, broader confirmation pending.
          Goal: implement the selected private, bounded pair-recovery record,
            cooperative writer/reader serialization and offline recovery path;
            wire enrollment, rotation and startup through it.
          Acceptance: controlled interruption at each durable boundary recovers
            old or new coherent material; corrupted or unsafe recovery objects
            refuse without fallback, and previous privacy controls stay green.
          Implementation scope: one shared storage module; bounded version-1
            pending record and nonblocking directory lock; protected coherent
            reader; `rb-node --recover-identity --journal <path>` without
            provider/server/node arguments; existing enrollment/rotation wiring.
            Test-only hooks expose the production publication boundaries to
            controlled child termination without adding runtime fault flags.
          Pair-validation obligation: the earlier public enrollment probe wrote
            hex-valid but invalid synthetic DER before failing at key parsing.
            The redo writer must validate both DER values and their key match
            before publishing intent, so a malformed response cannot replace
            an existing coherent identity. Upgrade the storage fixtures to
            real synthetic matching pairs; retain malformed/mixed negative
            controls proving the old files and pending state stay unchanged.
          Verification plan: terminate at staged intent, durable intent, each
            final rename, final directory sync and intent retirement; recover
            real synthetic old/new pairs, refuse corrupted/unsafe pending state,
            contend on independent directory handles, and rerun node controls,
            strict lint, formatting, book and staged doctrine checks.
          In flight (`2026-10-03`): initial strict lint passes; the first
            library run passes 49, fails 0 and ignores one controlled child
            helper (invoked by the six-boundary termination control).
            Final full node tests and strict lint are running after the final
            material-validation and CLI-fixture updates. Retain
            `target/peer_identity_pair_{clippy,lib,all,final_clippy}.log`.
            No final verification or closure claim yet.
          CLI control correction: the first focused run passed 11 and failed
            one assertion expecting `Channel(Http)` after valid enrollment.
            The actual node correctly received `Channel(Server { status: 404 })`
            from the stub's absent handshake route. Add a named explicit
            handshake refusal and require that response as positive evidence
            of loading; this is a fixture correction, not a runtime repair.
            `target/peer_identity_pair_cli.log` records the original result.
          Rollback fixture dependency: `scripts/rehearse_rollback.py --node`
            creates its synthetic certificate with tool-default permissions.
            Its fixture must meet the protected reader profile before the
            journal rehearsal can qualify that separate contract; `.4.2.2.3`
            owns this alongside previous-reader preparation. The old reader
            executable is retained and hash-verified under
            `target/identity-rollback/previous-reader.json` (source `6939d38a`).
          Book link correction: the rendered HTML rewrote the proposal link
            to `../../adr/037-local-workload-identity-recovery.html`, but no such
            output exists. Replace this newly introduced broken link with a
            plain ADR reference; the complete operational explanation stays
            in the node-channel page. Record/index retrieval remains canonical.
          - [x] **REPRODUCE / ISSUE** — DOC-0261's constructed interruption
            and real-reader probe establishes the mixed pair; REPAIR-0679's
            public enrollment fixture additionally wrote hex-valid invalid DER
            before key parsing failed. Both defects have concrete witnesses;
            no production-writer fault injection is claimed for the old binary.
          - [x] **ROOT CAUSE (WHY + WHERE)** — separate renames and reads in
            the identity writer and CLI, no complete durable intent, no shared
            serialization and no certificate/key coherence check before storage
            or network activity. Mode protection alone did not make a pair.
          - [x] **FIX** — `identity.rs` validates bounded matching DER, publishes
            version-1 private redo intent before either final name, syncs finals
            before retirement, recovers under a nonblocking directory lock and
            refuses unsafe/corrupt state. Enrollment and rotation share it; the
            CLI's protected reader and offline mode use the same recovery.
          - [x] **ADDRESSED (verified)** — `python3 -B scripts/project_env.py
            cargo test -p reasonbraid-node --lib --locked`: 49 pass, 0 fail,
            1 child helper ignored in ordinary listing. The controlling test
            explicitly invokes and kills that helper at six production boundaries,
            then loads the coherent old/new pair. First-enrollment, corrupt record,
            legacy permissions, mismatched material, symlink/ACL and lock controls
            pass (`target/peer_identity_pair_lib.log`; same library leg passes
            in `target/peer_identity_pair_all.log`).
          - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py cargo
            test -p reasonbraid-node --test rb_node_cli --locked`: 12 pass,
            0 fail after the named-stub correction, including the original
            private write and malformed-hex controls, new material preservation,
            mixed-pair refusal and offline-only recovery. `target/peer_identity_pair_cli_after.log`.
            Broader `cargo test -p reasonbraid-node --locked` is running at this
            commit; it is confirmatory, not a claimed pass. Consume it before
            starting the next leaf; no Rust changes follow the final focused runs.
          - [x] **STRICT LINT** — `python3 -B scripts/project_env.py cargo clippy
            -p reasonbraid-node --all-targets --locked -- -D warnings` passes
            after the final fixture correction, rc=0 in
            `target/peer_identity_pair_final_clippy_after.log`. `cargo fmt
            --all --check` via the project environment passes.
          - [x] **LOCKSTEP** — node-channel book and generated index, promoted
            ordering record/index, `DEV_NOTES.md`, `CHANGELOG.md`, `LIVE_STATUS.md`,
            resume/frontier and this tree; `make book` passes. Original ADR-037
            remains the proposed experiment; no final architecture or security
            gate sign-off is asserted. Broader confirmation is explicit in the
            committed pointer rather than held in conversation alone.

        - ID: `PEER-COLLAB.4.2.2.3`
          Status: `done` — ✅ REPAIR-0681; taken 2026-10-03 after broader confirmation was consumed.
          Goal: qualify restart and the previous-binary rollback preparation
            with real synthetic certificates and the published CLI, including
            existing private and unsafe legacy files; reconcile the release
            rehearsal's limits and operator guidance.
          Acceptance: offline recovery publishes a pair the previous reader
            can use; corrupt/unsupported state never silently selects a stale
            pair. Local validation and operator rollback evidence agree.
          Scope: reproduce the release rehearsal's unsafe fixture, repair its
            private synthetic identity and held non-listening endpoint, then
            qualify the published offline CLI against the hash-verified
            `6939d38a` reader. Construct documented pending-record states with
            synthetic certificates; distinguish these from the preceding
            production-writer termination tests. Preserve refusal evidence.
          Confirmation consumed (`2026-10-03`, after REPAIR-0680): full node
            suite passes 139, fails 0, ignores two optional provider controls
            and one child helper explicitly invoked by the termination test.
            `target/peer_identity_pair_all.log`; process reaped with exit 0.
            Final tree clean and no project-owned background jobs before pivot.
            This dated result supplements, rather than backfills, `.4.2.2.2`.
          Fixture reproduction: the project-environment invocation passes
            because that wrapper sets `umask 077`. The documented direct
            invocation under `umask 000` fails before journal opening: the
            synthetic directory is group/other writable, and generated files
            inherit permissive modes. The rehearsal labels this identity
            refusal `unknown` and describes it as a journal-stage failure.
            `target/peer_identity_rollback_fixture_direct_before.json` records
            exit 1; the wrapped positive control is retained separately.
            Own both fixture protection and accurate identity-stage reporting.
          Endpoint observation: on this macOS host a held non-listening TCP
            socket times out instead of immediately refusing. The repaired
            rehearsal initially reports `unknown` despite an exact
            `Channel(Http(... /v1/nodes/handshake ... TimedOut))` witness.
            Accept that route-specific transport evidence as past journal,
            while keeping enrollment/unrelated errors unknown. Retain the first
            repaired run in `target/peer_identity_rollback_fixture_direct_after.json`.
          Record: `docs/decisions/2026-10-03_previous-node-rollback-needs-offline-identity-preparation.md`.
          - [x] **REPRODUCE / ISSUE** — wrapped rehearsal passes because
            `project_env.py` sets `umask 077`; documented direct invocation
            under `umask 000` exits 1 before journal opening with an unsafe
            directory, but reports an unknown/journal-stage failure. Retained
            before receipts distinguish the positive and negative controls.
          - [x] **ROOT CAUSE (WHY + WHERE)** — `node_path` used default mkdir
            and OpenSSL modes, released its endpoint before both readers, and
            classified only select error words without the identity stage or
            exact handshake route. The ordinary journal rehearsal is also not
            a pending-identity recovery experiment; its scope stays explicit.
          - [x] **FIX** — private synthetic directory and explicit file modes,
            held non-listening endpoint, positive identity/handshake-stage
            classification and honest non-journal verdicts. A separate tracked
            qualifier constructs ADR-037 states and drives real offline/restart
            readers, retaining all receipts and refusal evidence.
          - [x] **ADDRESSED (verified)** — `python3 -B scripts/project_env.py
            python3 -B scripts/rehearse_identity_rollback.py --new
            target/debug/rb-node --old target/identity-rollback/rb-node-6939d38a`
            passes all 13 checks, exit 0. Both old/new bytes are cryptographically
            discriminated; exact expected pairs, pending retirement, old-reader
            handshake, no offline journal, repeatability and preserved negative
            states pass. The previous hash matches its retained receipt.
            `target/peer_identity_rollback_after.json`. Direct journal rehearsal
            under `umask 000` passes, both stages past journal, exit 0:
            `target/peer_identity_rollback_fixture_final.json`.
          - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py python3
            -B -m unittest discover -s scripts/tests -p
            test_rehearse_identity_rollback.py`: 3 pass, 0 fail; independently
            false-success observations cannot fake recovery/refusal, a child's
            permissive umask still yields private coherent fixtures, and stage
            controls distinguish identity/journal/unrelated transport.
            `scripts/rehearse_rollback.py --self-test`: 17 pass. Existing pair
            probe controls pass 2. No Rust changes; previous full node result
            consumed at this leaf's opening: 139 pass/0 fail/3 documented skips.
          - [x] **LOCKSTEP** — node and deployment book chapters, operator
            rollback runbook, promoted preparation record/index, live ledgers,
            bounded resume and frontier updated. `make book` passes. The local
            profile excludes live authentication, power loss, network filesystems
            and concurrent earlier readers; Linux execution follows remotely.

    - ID: `PEER-COLLAB.4.3`
      Status: `active` — bounded qualification first; no real adapter enabled yet.
      Goal: opt-in selection of the existing compiled-in real adapters in the
        node, behind the existing supervisor and budget, with an explicit local
        execution policy and qualified working-directory/environment boundary.
      Acceptance: fake behavior remains compatible; no provider starts without
        central and local headroom; stub controls observe the exact invocation,
        confinement and identity facts; a bounded live run is separately graded.

      - ID: `PEER-COLLAB.4.3.1`
        Status: `done` — ✅ DOC-0262; command-profile experiment only, full harness remains due in `.4.3.2`.
        Goal: qualify the installed harness public invocation and host boundary
          before selecting a real adapter; use synthetic canaries only, never
          real credentials or another repository's private data.
        Acceptance: exact CLI versions/help and official runtime contracts are
          recorded; actual allowed/denied read, write, execution and environment
          probes distinguish required working directory/environment hygiene from
          confinement. Choose a bounded enforceable local profile, or record the
          precise missing prerequisite without enabling unsafe execution.
        Scope: read-only public CLI/help and offline sandbox probes; all fixture
          material under this repository's target directory. No provider run or
          other-repository write. The OpenAI documentation skill is applied for
          Codex's current public runtime interface. Docker/Podman are not on PATH;
          macOS sandbox-exec is available, subject to actual qualification.
          This leaf also owns its commit gate's required DEV_NOTES rotation,
          using the existing lossless Git-history procedure and derived runway;
          no policy threshold or archive topology changes.
        Measured finding (`2026-10-03`): the installed Codex public command
          sandbox with `sandbox_mode="read-only"` reads a private synthetic
          node-key canary by direct path and workspace symlink, inherits the
          synthetic environment marker, and executes `/usr/bin/true`. Writes
          and the local listening endpoint are denied. Thus mode protection,
          a read-only flag and `tool_support: false` do not prove confidentiality
          or absence of model-directed command execution. This leaf owns the
          qualification and canonical correction; the launch-profile children
          own enforcement before rb-node opt-in. Evidence:
          `target/peer_harness_boundary_probe.json`, actual public helper only,
          no provider dispatch or complete-harness claim. The first restricted
          profile fails before its probe starts (interpreter access denied),
          so it is not a successful confinement observation.
        Record: `docs/decisions/2026-10-03_read-only-harness-commands-still-read-host-data.md`.
        - [x] **ROOT CAUSE (WHY + WHERE)** — the compiled-in adapters inherit
          cwd/environment; Codex's read-only native mode limits writes/network
          but admits host reads and subprocess execution. The capability
          declaration and pinned flags are premises, not runtime confidentiality
          proof. Actual helper observations discriminate that distinction.
        - [x] **FIX** — choose restricted reads around the complete harness as
          the next bounded enforcement experiment; qualify its startup/config,
          MCP/plugin, provider-network and credential paths before opt-in.
          This leaf repairs the missing measurement and current book claims;
          it does not claim runtime enforcement is built. `.4.3.2` owns that.
        - [x] **ADDRESSED (verified)** — `python3 -B scripts/project_env.py
          python3 -B scripts/probe_harness_boundary.py` on installed Codex
          0.160.0: baseline reads both private canary paths and inherits the
          marker; restricted candidate reads permitted input and executes its
          subprocess control while denying both private reads/writes/network
          and dropping the marker. Both exit 0; candidate qualification true.
          `target/peer_harness_boundary_final.json`. Initial candidate exit 71
          is retained separately, never counted as a confinement pass.
        - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py python3
          -B -m unittest discover -s scripts/tests -p
          test_harness_boundary_probe.py`: 1 pass, 0 fail. Its judge refuses
          unlaunched children, denied permitted input and redirected leaks.
          Five version/help commands exit 0 with dedicated local state. No
          adapter/runtime Rust changes and no provider dispatch; book builds.
        - [x] **LOCKSTEP** — adapter chapter and B3 register distinguish command
          qualification from complete runtime; dependency ledger adds scoped
          observations without refreshing old live qualifications. Promoted
          finding/index, live docs, resume and frontier updated; `make book`
          passes. The first commit hook refuses LEDGER-RUNWAY; prescribed
          DEV_NOTES rotation retires 10 records byte-identical to HEAD, retains
          117 records byte-identical to the staged source, and leaves 8,129 bytes
          under the unchanged threshold. Rotation check exits 0; receipts
          `target/peer_harness_boundary_rotation{,_verification}.log`.
          No release/security gate promoted.

      - ID: `PEER-COLLAB.4.3.2`
        Status: `active` — bounded offline qualification first; no node enablement.
        Goal: implement the selected fail-closed local launch profile and
          compiled-in adapter selection with stub boundary controls.
        Acceptance: fixed locally selected binary/provider, private per-attempt
          workspace and explicit environment; unsafe/unqualified profiles refuse
          before dispatch; confinement and fake compatibility are verified.
          Actual complete-harness startup/config/MCP/plugin behavior, provider
          network and credential containment must be measured; command-helper
          controls alone do not close this acceptance. Reconcile/action-test
          the `ACTION-BOUNDARY` premises before any real-node opt-in; internal
          commands are possible despite `tool_support: false`.

        - ID: `PEER-COLLAB.4.3.2.1`
          Status: `done` — ✅ DOC-0263; actual startup only, production profile unqualified.
          Goal: qualify an outer public native sandbox around the actual Codex
            CLI, with generated fixed configuration and explicit local state.
          Scope: only synthetic inputs, credentials and local provider fixtures;
            private generated data under target, public runtime contracts only.
            Read-only installed executables are required external toolchain
            inputs. No ambient authentication, provider spend or other repository.
          Acceptance: positive actual CLI startup and stub response distinguish
            launch failure from containment; startup/config/MCP controls and
            inherited environment are observed; provider access uses an active
            proxy with allowed/refused local controls, never a domain table alone.
            Refuse unsupported/incomplete candidates and retain their evidence.
            This experiment does not enable rb-node or close live qualification.
          Record: `docs/decisions/2026-10-03_a-command-proxy-is-not-the-model-provider-route.md`.
          - [x] **ROOT CAUSE (WHY + WHERE)** — actual CLI diagnostics show direct
            model connections despite command-proxy environment; the public
            helper allocates a different listener port than configured. An
            active proxy's localhost rule also admits a second service port.
            The first positive MCP control's invalid combined config refuses
            startup; it was not evidence that MCP loading was disabled.
          - [x] **FIX** — explicit routing through the supplied active listener
            completes only the synthetic HTTP experiment; separate outer
            profile and valid user config make the MCP control discriminatory.
            Keep production qualification false, with exact gateway/credential
            containment owned next by `.4.3.2.2.1`; no unsafe runtime enabled.
          - [x] **ADDRESSED (verified)** — `python3 -B scripts/project_env.py
            python3 -B scripts/probe_harness_startup.py`: four subprocess runs
            exit 0; actual CLI and MCP control each complete a synthetic reply.
            Private direct/symlink reads, forbidden writes and direct network
            denied; permitted input/state write/proxy succeed. Fixed-run MCP
            marker absent, loaded-config marker present. Startup qualification
            true, production false; `target/peer_harness_startup_final.json`.
            A second localhost service is reachable: recorded limit, not a pass
            for exact endpoint isolation. Earlier timeout/invalid-config starts
            retained and refused by the judge.
          - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py python3
            -B -m unittest discover -s scripts/tests -p
            test_harness_startup_probe.py`: 3 pass/0 fail. Controls require
            startup/completion and that attempt's provider receipt, all positive
            and negative observations, and a living MCP canary; HTTP/SSE fixture
            verified. Initial local socket permission failure retained; retry
            in the authorized native/loopback execution profile passes.
            `target/peer_harness_startup_controls_final.log`. No Rust changes.
          - [x] **LOCKSTEP** — startup experiment and remaining network/credential
            limits added to the book; promoted record/index, live notes, resume
            and task frontier updated. `make book` exits 0. No release/security
            gate or live adapter qualification promoted.

        - ID: `PEER-COLLAB.4.3.2.2`
          Status: `pending`
          Goal: implement only the experimentally qualified fixed launch profile
            behind the compiled-in adapter contract, including private attempt
            storage, explicit environment and credential separation.
          Acceptance: unsupported/unsafe profiles fail before child dispatch;
            allowed runtime startup, synthetic secret refusal, cancellation and
            fake adapter compatibility pass; no runtime capability inferred from
            an adapter declaration. Credential/model network facts are explicit.

          - ID: `PEER-COLLAB.4.3.2.2.1`
            Status: `done` — DOC-0264–0269; bounded synthetic guest/gateway and assessment.
            Goal: qualify an exact inference gateway endpoint with provider
              credentials outside the complete harness, before launcher wiring.
            Root cause / impact: `.4.3.2.1` actually reaches another localhost
              port through the native domain rule; it cannot isolate one gateway
              from other host services. Automatic inference proxying also failed.
            Acceptance: use published runtime contracts to enforce the exact
              gateway transport, fixed upstream method/path/model and request
              bounds; prove credential canaries stay outside harness reads,
              environment, requests and output. Exercise allowed and refused
              endpoints with actual startup. If the public native mechanism
              cannot enforce this, choose qualified stronger isolation; do not
              enable the measured broad local-service profile.
            Scope: synthetic local gateways/canaries only. Public CLI schemas
              and OS sandbox integration/diagnostics are required read-only
              toolchain contracts, never implementation inspection or real
              authentication. Own any generated probes under target before use.

            - ID: `PEER-COLLAB.4.3.2.2.1.1`
              Status: `done` — ✅ DOC-0264; public contracts and selected experiment only.
              Goal: determine whether a supported native exact-endpoint contract
                exists and select the next enforceable isolation experiment.
              Acceptance: inspect published interfaces, retain installed runtime
                observations, and own executable qualification without claiming
                that an untested design confines the complete harness.
              Findings: installed Codex 0.160.0's generated public schemas have
                domain permissions and listener ports, but no destination-port
                allow rule or published SandboxStateMeta interface. Apple's
                sandbox-exec man page marks it deprecated; Apple DTS explicitly
                treats custom SBPL profiles as unsupported for third parties.
                Do not invent a helper state or a custom Seatbelt contract.
              Selected experiment: installed QEMU 11.1.1's public aarch64 virt
                interface; no NIC, host share, monitor, semihosting or guest
                agent. A private repository-backed guest disk owns writable
                state. One private framed virtio-serial channel carries bounded
                inference to a credential-holding host broker. This is not a
                qualified launcher or final architecture decision.
              Record: `docs/decisions/2026-10-03_exact-inference-needs-a-qualified-transport.md`.
              - [x] **ADDRESSED (verified)** — public schema generation exits 0;
                runtime inventory identifies QEMU and no installed container/VM
                manager. Corrected `-machine virt -chardev help` and `-accel help`
                exit 0, with pipe backend and hvf/tcg available. Read published
                QEMU no-NIC, no-default-device and pipe contracts; no VM started.
                Receipts: `target/harness-gateway-probes/public-contracts/receipt.json`
                and `target/harness-gateway-probes/runtime-inventory.json`.
                Earlier ARM help without a machine failed and counts as no evidence.
              - [x] **LOCKSTEP** — canonical record/index, book, live ledgers,
                frontier and bounded pointer updated; book build passes. No
                runtime code, live provider, release or security gate changed.

            - ID: `PEER-COLLAB.4.3.2.2.1.2`
              Status: `done` — ✅ DOC-0265; trusted boot only, no harness/gateway qualification.
              Goal: qualify a reproducible no-NIC/no-host-share guest boot with
                authenticated public assets and repository-backed writable state.
              Acceptance: permitted input and private guest writes succeed;
                host canary reads/environment and direct host/network access fail
                with living positive controls. Device/mount census and lifecycle
                termination are observed. Unsupported starts refuse, all output
                and asset receipts stay on this repository's volume. Boot alone
                does not qualify Codex, the gateway, malicious actions or escape
                resistance of the hypervisor itself.
              Fixture history: hash/size-verified official Alpine 3.24.2 ISO and
                minirootfs under target; full guest root switched to the private
                disk before controls. Initial module-path, unsupported modprobe
                option, missing formatter library and unavailable httpd starts
                are retained and refused by the judge. Public binary dependencies
                and netcat interface repair the fixture; no upstream code inspected.
                The first favorable boot preceded the final stronger controls;
                it is not the final qualification receipt.
              Lifecycle issue owned here: the probe helper must signal the owned
                process group during final cleanup even if its leading process
                exits before descendants; waiting only for the leader is not
                proof of complete cancellation. Final cleanup signals the owned
                group even after leader exit; the timeout control kills/reaps a
                TERM-ignoring child before final qualification.
              Record: `docs/decisions/2026-10-03_guest-boot-is-not-harness-qualification.md`.
              - [x] **ROOT CAUSE (WHY + WHERE)** — native domain rules do not
                isolate one host gateway; guest isolation needs positive actual
                boot, disk and service controls before any harness conclusion.
                The first fixture used mismatched public module layout, an absent
                modprobe option, missing shared library and unavailable httpd;
                all exit-0 poweroffs are refused rather than counted as success.
              - [x] **FIX** — `scripts/probe_harness_guest.py` pins publisher
                assets, translates archive members without host extraction,
                switches full root to a private SSD-backed disk and uses living
                input/disk/loopback/host canaries. Explicit environment and
                group cleanup; no network/share/monitor/semihosting/guest agent.
              - [x] **ADDRESSED (verified)** — `python3 -B scripts/project_env.py
                python3 -B scripts/probe_harness_guest.py`: final QEMU 11.1.1/HVF
                exit 0, no timeout, all 15 required observations pass. Host
                before/after receipts alone, canary unchanged, boot true and
                production false in `target/peer_harness_guest_boot_final.json`.
                Only loopback, vda and ext4 root observed; guest powered off and
                child/service reaped. Assets match both pinned sizes and hashes.
              - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py
                python3 -B -m unittest discover -s scripts/tests -p
                test_harness_guest_probe.py`: 4 pass/0 fail/0 skip, including
                malformed/dead/false observations, native cpio/traversal, asset
                digest/symlink refusal and TERM-ignoring timeout child cleanup.
                `target/peer_harness_guest_boot_controls_final.log`. No Rust change.
              - [x] **LOCKSTEP** — canonical boot record/index, book, live
                ledgers and frontier/pointer updated; book builds. Actual Codex,
                credential broker, malicious actions, TCG/Linux and hypervisor
                escape resistance unqualified. No release/security gate promoted.

            - ID: `PEER-COLLAB.4.3.2.2.1.3`
              Status: `done` — DOC-0266/0267/0268; bounded synthetic evidence only.
              Goal: qualify a bounded typed inference broker over the sole guest
                channel, with provider credentials retained on the host.
              Acceptance: actual guest Codex startup completes the synthetic
                Responses fixture; exact fixed method/path/model and finite
                calls/bytes/deadline enforced by the host. Wrong endpoints,
                malformed/oversized frames and exhausted/pre-cancelled requests
                never dispatch; redirects are not followed, admitted failed or
                cancelled attempts keep their charge. Synthetic canaries remain
                absent from guest reads, environment, requests and output.

              - ID: `PEER-COLLAB.4.3.2.2.1.3.1`
                Status: `done` — ✅ DOC-0266; public CLI version/help and bounded channel only.
                Goal: qualify the public Linux Codex distribution and sole private
                  bidirectional guest transport before building the typed broker.
                Acceptance: publisher-pinned Linux binary version/help actually
                  run in the no-NIC guest; a bounded positive channel exchange
                  works in both directions. Read-only driver assets and private
                  disk are observed, with no unexpected network/share/device.
                  Public binary integration only; no upstream implementation.
                  Generated assets/receipts stay on the repository's volume;
                  no actual inference, credential or production claim.
                First actual run: Linux Codex version/help pass, readonly driver
                  image and no-NIC/disk controls pass; hardcoded vport0p1 does
                  not bind the configured port and no reply occurs. Receipt
                  refuses runtime/channel qualification. Exact named sysfs
                  binding and character-device validation repair the fixture;
                  the actual port is vport2p1. Initial refusal remains retained.
                Record: `docs/decisions/2026-10-03_a-guest-channel-binds-by-name-not-enumeration.md`.
                - [x] **ROOT CAUSE (WHY + WHERE)** — the private guest needs
                  actual public Linux runtime and bidirectional transport evidence.
                  A fixed vport0p1 assumption in the first fixture misses the
                  configured port even while both CLI commands pass; an ordinary
                  file at that name would not be a channel.
                - [x] **FIX** — publisher size/digest verification and complete
                  Linux binary distribution reuse; public readonly driver image;
                  exact named sysfs selection plus character-device check. A
                  bounded private fixed-byte exchange, no command/destination
                  interpretation. Shared boot helper extensions preserve defaults.
                - [x] **ADDRESSED (verified)** — `python3 -B scripts/project_env.py
                  python3 -B scripts/probe_harness_guest_channel.py`: final
                  QEMU/HVF exit 0, no timeout, all 23 observations pass; actual
                  Codex 0.160.0 version/help and both exact channel markers.
                  Host before/after only, live parent marker absent in guest,
                  canary unchanged; private vda and readonly vdb observed.
                  `target/peer_harness_guest_channel_final.json`. No inference.
                - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py
                  python3 -B -m unittest discover -s scripts/tests -p
                  'test_harness_guest*probe.py'`: 7 pass/0 fail/0 skip (three
                  channel and four boot), with real fragmented FIFO positive,
                  wrong/oversized/cancelled silence and strict judge controls.
                  Original actual one-disk guest still qualifies, exit 0 in
                  `target/peer_harness_guest_channel_boot_regression.json`.
                  Script controls: `target/peer_harness_guest_channel_controls.log`.
                  No Rust change; all child/service/thread results consumed.
                - [x] **LOCKSTEP** — promoted record/index, book and live
                  ledgers/frontier/pointer updated; book builds. Typed inference,
                  actual completion, provider credential containment, malicious
                  actions and production profile remain due; no gate promotion.

              - ID: `PEER-COLLAB.4.3.2.2.1.3.2`
                Status: `done` — REASONBRAID-DOC-0267; synthetic host controls only.
                Goal: implement the typed host inference broker and deterministic
                  refusal controls over the qualified channel.
                Acceptance: fixed method/path/model, calls/bytes/deadline, exact
                  upstream and credential injection; malformed frames, wrong
                  destinations, redirects and exhausted/cancelled work never
                  dispatch. Credentials never enter guest-facing responses.
                Scope: synthetic fixture only, no real provider credential/API.
                  Exact installed curl public interface may enforce total request
                  deadline and response-size limits; no ambient curl config,
                  proxy or auth. Credential enters only host-side stdin/config,
                  never argv, guest, prompt or report. Own all script/fixture
                  output under target before use. Gateway evidence remains
                  separate from actual guest inference in the next child.
                Initial prototype defects owned before qualification: a function
                  tool with list-valued name raises TypeError instead of typed
                  refusal; a fixture CA path through an internal directory
                  symlink passes the lexical locality check. Pure local witnesses
                  in `target/harness-gateway-probes/broker-before/`, no network,
                  TLS or external file-content read. Fix name typing and every
                  CA path prefix before positive transport controls.
                Further failure-path defect: transport setup OSError/BrokenPipe
                  can escape handle instead of a fixed public refusal. Own and
                  verify a failed child launch before closing; preserve charged
                  attempt semantics and keep host diagnostics out of responses.
                Record: `docs/decisions/2026-10-03_the-host-broker-charges-the-attempt-not-the-answer.md`.
                - [x] **ROOT CAUSE (WHY + WHERE)** — the qualified byte channel
                  has no typed/fixed/bounded credential holder. Prototype tool
                  name typing and CA-prefix defects have retained local witnesses;
                  host setup errors also need fixed diagnostic-free refusal.
                - [x] **ADDRESSED (verified)** — strict framed request/policy,
                  exact loopback fixture route/model, finite call/byte/output
                  limits and deadline; host stdin credential injection, no
                  ambient config/proxy/retry/redirect. Charge admitted attempt
                  before transport; cancellation/failure retains it. Typed
                  malformed/unsafe state and launch failures refuse safely.
                - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py
                  python3 -B -m unittest discover -s scripts/tests -p
                  test_harness_inference_broker.py`: eight pass/0 fail/0 skip.
                  Actual curl 8.7.1 HTTP/TLS, argv/environment, wrong CA/name,
                  redirect/unknown-length oversize/reflection, deadline/cancel
                  and FIFO controls; all children/threads reaped. Retained
                  final log `target/peer_harness_broker_controls_final.log`.
                  Earlier misplaced TLS test block refused import, not evidence.
                  No Rust changes; script controls exercise the new module.
                - [x] **LOCKSTEP** — promoted record/index, live docs/pointer,
                  book and frontier updated; book builds. Actual guest inference,
                  real credentials, durable accounting, hostile-model actions
                  and production integration remain due; no gate promotion.

              - ID: `PEER-COLLAB.4.3.2.2.1.3.3`
                Status: `done` — REASONBRAID-DOC-0268; actual synthetic guest turn.
                Goal: complete actual guest Codex against the synthetic Responses
                  broker and prove end-to-end credential/refusal attribution.
                Acceptance: real CLI completion and its exact fixture receipt,
                  living secret/environment controls and denied alternatives;
                  incomplete startup and misattributed responses refuse. Retain
                  all failed starts and bound cleanup. No live provider claim.
                Scope: own the guest HTTP-to-typed-frame bridge, host broker
                  loop, synthetic authenticated provider and strict qualification
                  controls before creating them. Reuse public pinned distribution,
                  named channel and no-NIC/private-disk profile; keep credentials
                  outside every guest artifact/environment. No Rust or node opt-in.
                First actual run retained/refused: authenticated fixture POST and
                  broker response succeed, but an accidental shell '+' suffix
                  addresses response+ instead of response, so CLI stream decoding
                  fails. Fix the bridge output path before qualification; no
                  startup/POST-only success. Also expose the shared runtime judge
                  directly instead of synthesizing unperformed marker observations.
                Paired actual Linux user-config/MCP startup control: isolated
                  invocation must leave its canary absent; loading that config
                  must touch it. Its additional tools are refused before another
                  provider POST; a separate valid second request proves exhausted
                  budget refusal. Keep those reasons distinct. Startup control
                  only, not hostile-model or production qualification.
                Record: `docs/decisions/2026-10-03_guest-inference-needs-a-completed-attributed-turn.md`.
                Commit maintenance owned here before mutation: LEDGER-RUNWAY
                  refuses CHANGELOG.md at 654-byte headroom vs measured p90
                  1,018 bytes. Apply the existing guarded derived-target rotation
                  and verify retired full records against the named Git predecessor;
                  no threshold change or dirty-tree task pivot.
                  Applied seventy-first rotation: 17 retired full records equal
                  HEAD predecessor, all 115 kept full records unchanged; 10,568
                  bytes headroom, check rc=0. Independent full-byte receipt:
                  `target/peer_harness_guest_inference_rotation_verified.json`.
                - [x] **ROOT CAUSE (WHY + WHERE)** — CLI version/help, marker
                  exchange and host-only broker do not prove completed inference.
                  First actual authenticated POST succeeds but response+ typo
                  truncates the bridge body; CLI fails decoding, judge refuses.
                  Retained `target/peer_harness_guest_inference_first.json`.
                - [x] **ADDRESSED (verified)** — fixed guest-local HTTP/typed
                  frame bridge over exact named character device, credential
                  exclusively host-side. Actual final Codex completes one fresh
                  attempt-specific answer with exactly one authenticated POST;
                  credential absent from guest artifacts/request/console and
                  private host-file canary absent from the model request,
                  unchanged private host file and living denied alternatives.
                  Paired Linux startup-config canary passes; exact tool-policy
                  and valid second-request budget refusals stay distinct.
                  Final QEMU exit 0/no timeout, all 28 observations pass:
                  `target/peer_harness_guest_inference_mcp_final.json`.
                - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py
                  python3 -B -m unittest discover -s scripts/tests -p
                  'test_harness_guest*probe.py'`: eleven pass/0 fail/0 skip,
                  four new actual FIFO/host broker/judge/parser controls plus
                  seven prior boot/channel controls. Final strict judge also
                  rechecks retained actual final receipt: True. Controls log
                  `target/peer_harness_guest_inference_controls_qualified.log`.
                  No Rust changes; every actual VM/transport/thread is reaped.
                - [x] **LOCKSTEP** — record/index, live docs/pointer, book and
                  frontier updated; book builds. Synthetic usage is fixture data,
                  combined host fixture HTTP only; preceding host TLS controls
                  separate. No live provider, hostile-model proof, production
                  launcher, durable accounting or release/security promotion.

            - ID: `PEER-COLLAB.4.3.2.2.1.4`
              Status: `done` — REASONBRAID-DOC-0269; conditional assessment only.
              Goal: assess measured guest/gateway evidence and operational costs
                before selecting any production launcher profile.
              Acceptance: record actual asset/runtime requirements and refusal
                behavior, reconcile remaining controls and supported platforms;
                qualified facts only. No broad host proxy fallback or real-node
                opt-in before launcher/action/budget leaves complete.
              Scope: own a reproducible read-only asset/attempt metadata census
                and its controls before creation; measure current logical and
                allocated storage, same-volume premises and qualified platform.
                Select only a conditional candidate, with executable production
                storage/output/credential/accounting/action prerequisites. No
                new VM/provider dispatch, Rust code or node opt-in in assessment.
              Record: `docs/decisions/2026-10-03_the-guest-profile-is-a-conditional-operator-choice.md`.
              - [x] **ROOT CAUSE (WHY + WHERE)** — actual synthetic success
                leaves resource footprint and production prerequisites unstated;
                sparse disk logical size does not measure allocated file blocks.
                Read roadmap §§11/14/16, adapter SDK and DOC-0260 boundaries.
              - [x] **ADDRESSED (verified)** — read-only census binds producer
                receipt, rehashes held pinned assets, checks same-volume/no-link
                artifact paths. Captured shared assets: 248,267,526 logical /
                248,274,944 allocated bytes; retained attempt: 1,266,903,299 /
                667,131,904. Local Darwin/arm64/HVF candidate selected only;
                unsupported versions/platforms refuse rather than downgrade.
                Actual `target/peer_harness_guest_assessment_final.json`, rc=0.
              - [x] **NO REGRESSION** — `python3 -B scripts/project_env.py
                python3 -B -m unittest discover -s scripts/tests -p
                test_harness_guest_assessment.py`: two pass/0 fail/0 skip,
                independent sparse/binary/native block totals, unsafe path/link,
                digest and unqualified-receipt refusal. Final log:
                `target/peer_harness_guest_assessment_controls_final.log`.
                No Rust change, VM/provider or background job started.
              - [x] **LOCKSTEP** — assessment record/index, live docs/pointer,
                book and frontier updated; book builds. Storage, real endpoint/
                credential, authoritative spend, bounded lifecycle and adapter
                receive executable children before action/node-budget/live
                qualification. No production/profile/resource performance claim.

          - ID: `PEER-COLLAB.4.3.2.2.2`
            Status: `active` — bounded implementation children from DOC-0269.
            Goal: implement the qualified private launcher and compiled-in
              adapter option, with fixed operator-owned configuration.
            Acceptance: before-dispatch refusal for unsupported/unsafe profiles;
              private runtime-derived attempt storage/environment, actual child
              startup/cancellation and fixture/fake compatibility verified.

            - ID: `PEER-COLLAB.4.3.2.2.2.1`
              Status: `done` — protected prerequisites/local diagnostic children complete; production next.
              Goal: qualify prepared operator-owned assets/profile and protected
                same-volume runtime storage before any production workload.
              Acceptance: runtime-derived root, fixed pinned public assets,
                protected owner/mode/native ACL and held-path checks; symlink,
                mount escape, changed/missing asset and unsupported profile
                refuse. Bounded preparation/storage and retained evidence, no
                global-cache deletion or silent fallback. Public binaries only.

              - ID: `PEER-COLLAB.4.3.2.2.2.1.1`
                Status: `done` — REASONBRAID-REPAIR-0682; protected file primitive only.
                Goal: implement a reusable held-descriptor private runtime store
                  before profile/image files or host broker outputs use it.
                Acceptance: runtime-derived root and same-volume component walk,
                  owner/private-mode/native ACL checks before bytes, exclusive
                  safe creation and bounded reads, no symlink/nonregular/hardlink
                  or changed-parent redirection. Native inherited-ACL and directory
                  replacement controls; synthetic only, no provider/VM/keys.
                Scope: own scripts/harness_private_store.py and its controls
                  plus native ACL/metadata witnesses before creation. The trusted
                  host sidecar uses public OS descriptor/ACL APIs; no upstream
                  implementation or external-repository writes. Existing node
                  identity reader's public OS semantics inform the requirement,
                  without changing its persistence implementation or SDK.
                Native before witness: an inheritable extended ACL survives a
                  0700 directory created/admitted by the mode-only local_directory
                  helper. `target/harness-gateway-probes/private-store-before/receipt.json`:
                  mode 0700, inherited ACL true, secret bytes written false.
                  This does not prove a cross-user read through all ancestors;
                  it disproves using mode alone as the production private-store
                  premise. Own descriptor/ACL rejection before any private bytes.

                Record: docs/decisions/2026-10-03_private-harness-storage-holds-descriptors-before-bytes.md.
                - [x] **ROOT CAUSE (WHY + WHERE)** — actual inherited ACL under
                  mode-only helper refutes private-storage premise, not its general
                  contract; before receipt retained: mode 0700, inherited_acl_present true,
                  mode_only_directory_helper_admitted true, secret_bytes_written false.
                - [x] **ADDRESSED (verified)** — held-descriptor owner/device/type/
                  mode/native ACL checks before bytes, exclusive private files,
                  bounded changed reads; qualified unittest output: Ran 7 tests, OK,
                  rc=0, including actual inherited-ACL/replaced-parent controls.
                - [x] **NO REGRESSION** — seven Python controls pass/zero skip:
                  project_env.py unittest discover -p test_harness_private_store.py;
                  actual output: Ran 7 tests, OK, rc=0; existing modes preserved,
                  refusals release descriptors. New
                  primitive only; no Rust or existing runtime path changed.
                - [x] **FIX / LOCKSTEP** — live docs/book/canonical record agree
                  bounded local primitive only, profile/large preparation next;
                  make book → HTML book written, rc=0; production/security unchanged.
                Commit-hook maintenance: initial commit refused TASK-ACCEPTANCE
                  missing literal outputs and DEV_NOTES LEDGER-RUNWAY (766 bytes
                  below required 953). This leaf owns prescribed lossless rotation
                  and predecessor/kept full-record verification before retry: twenty-fifth
                  rotation, 12 retired/113 kept, every complete record byte-identical
                  to HEAD/before respectively; headroom 10156 bytes, rc=0.
                  target/peer_harness_private_store_rotation_verified.json.

              - ID: `PEER-COLLAB.4.3.2.2.2.1.2`
                Status: `done` — REPAIR-0683/0684; admission only, launch false.
                Goal: pin and validate the operator-owned runtime profile/assets
                  through the protected store before a workload can launch.
                Acceptance: exact qualified platform/version/assets and fixed
                  profile, descriptor-based digests, unsupported/missing/changed
                  state refusal and runtime-root relocation controls; no VM or
                  provider start on invalid state.

                Children: `.4.3.2.2.2.1.2.1`, `.4.3.2.2.2.1.2.2`.

                - ID: `PEER-COLLAB.4.3.2.2.2.1.2.1`
                  Status: `done` — REASONBRAID-REPAIR-0683; launch qualification false.
                  Goal: fixed protected operator profile and held-descriptor
                    publisher asset verification, with one canonical pin set.
                  Acceptance: strict bounded profile, exact local arm64/HVF
                    candidate, protected same-volume profile/assets/attempt root,
                    descriptor-held size/hash/change checks; unsafe/unsupported/
                    missing state refuses with zero VM/provider starts. Runtime
                    relocation controls; synthetic fixtures and real public assets.
                  Scope: own new harness_guest_assets.py, harness_runtime_profile.py
                    and controls before creation; extract existing probe pins into
                    the shared module and run all affected probe controls. Own
                    ignored synthetic operator-profile fixture, read-only real
                    publisher asset assessment and related receipts. No download,
                    provider credential or preparation/VM workload starts.
                  Runtime executable validation remains the next bounded child;
                    this leaf never claims launch readiness from a declaration.

                  Record: docs/decisions/2026-10-03_a-runtime-profile-pins-assets-without-authorizing-launch.md.
                  - [x] **ROOT CAUSE (WHY + WHERE)** — production prerequisites
                    need protected operator snapshots and held assets, not legacy
                    mode/path-only probe assumptions. Actual publisher qualification
                    receipt: protected-assets-qualified, vm_starts 0, launch false.
                  - [x] **ADDRESSED (verified)** — fixed strict private profile,
                    bounded descriptor hash/size/change checks, held consumer files;
                    actual three public pinned files qualify, tool rc=0. Seven
                    profile controls: Ran 7 tests, OK, rc=0, zero skipped.
                  - [x] **NO REGRESSION** — shared pin extraction preserves exact
                    bytes/hashes; project_env.py unittest discover -p
                    'test_harness_guest*.py' → Ran 13 tests, OK, rc=0, zero skipped.
                    No Rust or existing node/runtime dispatch changes.
                  - [x] **FIX / LOCKSTEP** — live docs/book/canonical record agree
                    launch/runtime dependencies unqualified, next bounded child;
                    make book → HTML book written, rc=0, no gate promotion.

                - ID: `PEER-COLLAB.4.3.2.2.2.1.2.2`
                  Status: `done` — REASONBRAID-REPAIR-0684; public queries only.
                  Goal: bounded installed public runtime dependency qualification
                    for the fixed profile, before any VM workload starts.
                  Acceptance: public version/help with finite output/time/process
                    lifecycle and required QEMU/HVF/curl versions/capabilities;
                    unsupported/changed/missing state refuses, no ambient fallback.
                    External OS/toolchain reads documented, no implementation read.

                  Native actual first refusal: chardev help exits 1 without
                    selected ARM machine (public diagnostic: No machine specified).
                    Fixed public -machine virt -chardev help exits 0 and lists pipe;
                    no actual VM/provider started. Retain fixed refusal record and
                    qualify corrected query with native profile before closure.
                  Found/owned dependency classifier: actual readonly metadata
                    shows Homebrew's installation prefix itself has .git, so a
                    blanket Git-ancestor refusal rejects its published installed
                    QEMU/Python binaries. Refine to trusted public binary queries
                    with fixed flags/private cwd/HOME/TMP, not source/build/git
                    mutation. Own readonly no-optional-locks Git-state before/after
                    witness for installed dependency prefix; never modify it.
                  Found/owned controls: profile fixture's sys.platform spoof
                    changes the shared native store's OS selection too (actual
                    alias witness retained); route host-admission mocking through
                    a dedicated helper so Linux CI keeps native filesystem semantics.
                    No actual Linux qualification claimed. Own the affected profile
                    helper/control repair in this leaf before changes.
                  Scope: own harness_runtime_dependencies.py and controls before
                    creation; bounded public command runner and readonly installed
                    tool snapshots, private repository-derived command HOME/TMP.
                    Own synthetic output/hang/cancel/group/environment controls,
                    actual installed QEMU/curl public help/version receipts. No
                    workload/VM/provider, implementation-source or foreign Git write.
                    External installed OS/toolchain binary/library reads are
                    necessary to use the selected public runtime; generated state
                    and all fixtures remain same-volume repository-local.

                  Commit-hook maintenance owned here: prose slash shorthand
                    was parsed as a home path; write clear separate words. Full
                    retained gate also requires LIVE_STATUS rotation: 917 bytes
                    headroom below p90 1109. Own prescribed lossless live-status
                    rotation and complete kept/retired record verification: 15 retired/
                    45 kept, all full records equal to HEAD/before respectively,
                    rc=0; target/peer_harness_runtime_dependency_rotation_verified.json.
                  Record: docs/decisions/2026-10-03_public-runtime-queries-are-bounded-prerequisites.md.
                  - [x] **ROOT CAUSE (WHY + WHERE)** — actual first public
                    chardev query exits 1, No machine specified; explicit ARM virt
                    query exits 0/lists pipe. Shared sys alias and installed
                    Homebrew Git prefix witnesses explain fixture/classifier issues.
                  - [x] **ADDRESSED (verified)** — fixed public queries and
                    bounded pipes/deadline/cancel/group/direct-child cleanup;
                    final native five queries qualify, zero VM/provider, rc=0.
                    target/peer_harness_runtime_dependency_actual_final.json.
                  - [x] **NO REGRESSION** — project_env.py unittest discover
                    -p 'test_harness_runtime*.py' → Ran 15 tests, OK, rc=0,
                    zero skip; includes eight new and seven repaired profile
                    controls, actual timeout/cancel/descendant disappearance.
                  - [x] **FIX / LOCKSTEP** — live docs/book/canonical record
                    agree public queries only, preparation and launch remain due;
                    make book → HTML book written, rc=0, no status/gate change.

              - ID: `PEER-COLLAB.4.3.2.2.2.1.3`
                Status: `done` — bounded preparation/complete artifacts/native regression complete; no production claim.
                Goal: qualify bounded prepared images/attempt storage for the
                  selected private guest profile.
                Acceptance: preparation CPU/time/memory/storage limits and
                  cancellation, retained receipts and safe reduction rules;
                  actual private-disk/named-channel regression with pinned public
                  binaries. Every generated path stays on the repository volume.

                Children: `.4.3.2.2.2.1.3.1`, `.4.3.2.2.2.1.3.2`,
                  `.4.3.2.2.2.1.3.3`.

                - ID: `PEER-COLLAB.4.3.2.2.2.1.3.1`
                  Status: `done` — DOC-0270/0271, REPAIR-0685/0686; truthful capabilities, hard requests refuse.
                  Goal: qualify truthful preparation limit capabilities on actual
                    host, never equating successful limit declaration with enforcement.
                  Children: `.4.3.2.2.2.1.3.1.1`, `.4.3.2.2.2.1.3.1.2`.

                  - ID: `PEER-COLLAB.4.3.2.2.2.1.3.1.1`
                    Status: `done` — REASONBRAID-DOC-0270; native limit premise refused.
                    Goal: measure native preparation memory/CPU enforcement premises
                      before claiming resource-bounded host image preparation.
                    Acceptance: paired trusted finite memory-allocation and CPU
                      controls through bounded runner, exact native resource limits/
                      outcomes and strict judge; outputs/receipts on repository volume,
                      no VM/provider. Unexpected or ignored limits refuse qualification
                      and retain root-cause evidence with implementation owner.
                    Scope: own probe_harness_preparation_limits.py and controls before
                      creation, synthetic private native limit fixture/receipt/logs.
                      Read public OS resource header/Python contracts, not implementation.
                      Allocation fixed at 128 MiB with 48 MiB requested address-space
                      ceiling; total child deadlines finite, one child at a time.
                      All native test processes consumed; no host credential access.

                    Native findings/owner: Python refuses 48 MiB address-space
                      setup; public native C ABI independently returns EINVAL 22.
                      A declared 1-second CPU limit allows 3.2 seconds of actual
                      process/rusage CPU, default/unblocked SIGXCPU, no pending
                      signal, even natively outside the tool sandbox. Raw public
                      C ABI comparison owns independent binding re-derivation.
                      First diagnostic assumed an admission file and lost the
                      startup result; preserve missing admission as unknown and
                      bounded private stderr evidence, never enforcement success.
                      No kernel defect inferred; tested primitives unqualified.

                    Record: docs/decisions/2026-10-03_native-limit-declarations-do-not-prove-enforcement.md.
                    - [x] **ROOT CAUSE (WHY + WHERE)** — actual memory setup
                      refuses/Python ValueError/native C ABI errno22; CPU setter
                      return0/readback1 lets3.2 process/rusage CPU complete with
                      default/unblocked signal, also outside tool sandbox. Do not
                      infer binding enforcement; underlying kernel cause not claimed.
                    - [x] **ADDRESSED (verified)** — tracked six-case diagnostic
                      and independent ABI probes preserve actual outcomes, no
                      admission becomes unknown/private stderr retained; actual
                      resource_premise_qualified false, CLI rc=1 as required refusal.
                    - [x] **NO REGRESSION** — project_env.py unittest discover
                      -p test_harness_preparation_limits_probe.py → Ran 3 tests,
                      OK, rc=0, zero skip; synthetic complete/forged/malformed/setup
                      controls. New diagnostic only, no Rust/runtime dispatch change.
                    - [x] **FIX / LOCKSTEP** — live docs/book/canonical record
                      agree failed premise and next supervision owner, production
                      remains false; make book → HTML book written, rc=0.

                  - ID: `PEER-COLLAB.4.3.2.2.2.1.3.1.2`
                    Status: `done` — DOC-0271/REPAIR-0685/0686; direct sampled guards, unavailable hard bounds refuse.
                    Goal: qualify actual parent watchdog CPU/footprint supervision
                      with truthful strength and unsupported-hard-limit refusal.
                    Acceptance: public OS metric for exact owned PID, positive and
                      denied/cancelled controls, bounded process cleanup, conservative
                      missing metrics and explicit precision/overshoot. Never call
                      a polling monitor a hard OS ceiling; if a hard cap is required,
                      refuse before worker/VM launch. Own any needed supported
                      enforcement alternative before streaming/production opt-in.

                    Children: `.4.3.2.2.2.1.3.1.2.1`, `.4.3.2.2.2.1.3.1.2.2`.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.1.2.1`
                      Status: `done` — REASONBRAID-DOC-0271; actual counter calibration only.
                      Goal: qualify the public exact-owned-PID Darwin resource
                        metric before any watchdog consumes it.
                      Scope: own harness_process_metrics.py, native diagnostic
                        probe and controls before creation; public installed OS
                        libproc/Mach ABI headers/libraries are necessary read-only
                        external inputs. No foreign process sampling/signalling,
                        VM/provider, credential or foreign Git write.
                      Acceptance: paired fixed finite trusted CPU/allocation
                        observations calibrate raw units against independent worker
                        process/rusage counters and touched byte counts; retain
                        sampling span, start identity and direct child reaping.
                        Missing/invalid/nonmonotone/changed-incarnation metrics
                        refuse. No process-tree, hard-cap or unobserved-peak claim.
                        Finite deadlines and private same-volume outputs.

                      Record: docs/decisions/2026-10-03_owned-process-metrics-need-unit-and-liveness-controls.md.
                      - [x] **ROOT CAUSE (WHY + WHERE)** — raw v0 CPU ticks are
                        not nanoseconds locally; actual Mach125/3 conversion
                        agrees with independent process/rusage. Late/dead phase
                        samples obscure held allocation, living markers qualify.
                      - [x] **ADDRESSED (verified)** — actual native final calibrated
                        CPU0.404435167 vs0.404002 process seconds, footprint delta
                        67,174,448B for67,108,864 touched bytes;50 samples, exit0,
                        reaped true. target/peer_harness_process_metrics_native_qualified.json.
                      - [x] **NO REGRESSION** — project_env.py unittest discover
                        -p test_harness_process_metrics.py → Ran 6 tests, OK,
                        rc=0, zero skip. ABI/conversion/identity/finite/missing/
                        malformed controls. No Rust or dispatch path change.
                      - [x] **FIX / LOCKSTEP** — canonical/live docs/book state
                        direct-child current samples, no tree/peak/hard cap;
                        make book → HTML book written, rc=0; supervisor next.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.1.2.2`
                      Status: `done` — REPAIR-0685/0686; owned cleanup and monitored candidate qualified.
                      Goal: implement parent monitored trusted-worker supervision
                        with exact qualified metric, finite output/time/cancel and
                        group cleanup; report sampling/overshoot/unknown dimensions.
                      Acceptance: actual positive, CPU/footprint denial, cancellation,
                        missing metric and cleanup controls. Unsupported hard caps
                        or whole-tree metering refuse before any child/VM launch.
                        Polling is best effort, never an OS-enforced hard ceiling.
                      Scope: own harness_monitored_worker.py, native finite probe
                        and controls before creation; refactor public metric API
                        loading for pre-child availability, preserve existing metric
                        controls. Trusted fixed worker only; no credentialed provider,
                        guest, general untrusted command or process-tree accounting.
                        All private receipts/logs remain repository-local.

                      Children: `.4.3.2.2.2.1.3.1.2.2.1`, `.4.3.2.2.2.1.3.1.2.2.2`.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.1.2.2.1`
                        Status: `done` — REASONBRAID-REPAIR-0685; consumer sequences repaired.
                        Goal: fix group-signal identity released by early leader
                          wait/poll before any watchdog reuses the cleanup helper.
                        Defect: shared public-command helper waits/reaps before
                          final KILL; guest diagnostic/broker also poll/wait before
                          final group signal. This permits a PID/group-id reuse
                          window; no actual unrelated-process signal observed.
                        Impact: stale group identifier could signal a new group;
                          priority prerequisite for owned native supervision.
                        Scope: own harness_owned_child.py/public waitid WNOWAIT
                          control, shared helper and all three identified diagnostic
                          consumer sequences, regression controls/receipts/docs.
                          Exact owned children only, no foreign PID experiment.
                        Acceptance: before-order witness, signals before any wait
                          reaping, already-reaped/unknown ownership zero signals,
                          actual completed/timeout/cancel/descendant controls and
                          native query/metric regression; no job remains.

                        Record: docs/decisions/2026-10-03_group-signals-must-precede-leader-reaping.md.
                        - [x] **ROOT CAUSE (WHY + WHERE)** — original helper
                          TERM/wait/KILL releases PID before last signal; query,
                          broker/guest/metric also poll/wait too early. Synthetic
                          before-order witness, no unrelated native signal observed.
                        - [x] **ADDRESSED (verified)** — shared WNOWAIT keeps
                          leader unreaped through TERM/grace/KILL; only then wait.
                          Reaped/unknown identity zero signals; native EPERM only
                          accepts exact held zombie via bounded public census.
                          Actual five queries/metric calibration pass, exit0/reaped.
                        - [x] **NO REGRESSION** — project_env.py unittest affected
                          harness suite → Ran 49 tests, OK, rc=0, zero skip,
                          including six new controls, timeout/cancel/descendant,
                          broker/guest/profile/metric/setup controls. Native logs:
                          target/peer_harness_owned_cleanup_affected_controls_final.log,
                          target/peer_harness_owned_cleanup_queries_native.json,
                          target/peer_harness_owned_cleanup_metrics_native.json.
                        - [x] **FIX / LOCKSTEP** — docs/book/canonical match
                          ownership/unknown cleanup, no tree/escape/hard guarantee;
                          make book → HTML book written, rc=0. Failed finite-fixture
                          census empty, all jobs consumed, monitored runner next.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.1.2.2.2`
                        Status: `done` — REASONBRAID-REPAIR-0686; explicit monitored guards only.
                        Goal: implement and qualify the parent monitored runner
                          after group identity cleanup is repaired.
                        Acceptance: parent acceptance above; explicit monitored
                          capability and unavailable hard/tree bounds refuse before
                          launch. Actual CPU/footprint/cancel/missing controls.
                        Scope: own harness_monitored_worker.py, finite native
                          diagnostic and controls before creation; public metric
                          API preloading refactor. Restrict native guards to tested
                          Darwin27.0/arm64 profile, other hosts refuse before child.
                          Mandatory caller-selected monitored strength and trusted
                          direct-process scope; unknown peak/tree never zero.
                          No VM/provider/credential or Rust/node dispatch change.

                        Record: docs/decisions/2026-10-03_monitored-guards-state-overshoot-and-refuse-hard-guarantees.md.
                        - [x] **ROOT CAUSE (WHY + WHERE)** — native setter premise
                          refused by prior paired controls; counters alone provide
                          samples, not hard/tree/peak guarantees. Guard admission
                          must require honest monitored scope and retain overshoot.
                        - [x] **ADDRESSED (verified)** — eight actual finite cases
                          qualify; CPU0.2→0.218550958, footprint48MiB→92,521,024B,
                          hard/tree requests zero child, missing metrics unknown,
                          cleanup handle retained when unconfirmed. All native
                          results reaped, no VM/provider/launch promotion.
                          target/peer_harness_monitored_worker_native_qualified.json.
                        - [x] **NO REGRESSION** — project_env.py unittest focused
                          suite → Ran 20 tests, OK, rc=0, zero skip, eight new plus
                          six metric/six cleanup controls; independent actual native
                          calibration still qualifies, exit0/reaped true.
                          target/peer_harness_monitored_worker_controls_final.log,
                          target/peer_harness_monitored_worker_metric_regression.json.
                        - [x] **FIX / LOCKSTEP** — docs/book/canonical match scope,
                          thresholds/overshoot/unknown dimensions, no hard claim;
                          make book → HTML book written, rc=0. Streaming preparation
                          follows; no real-node or overall category/gate change.

                - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2`
                  Status: `done` — bounded complete artifact children qualified; REPAIR-0702.
                  Goal: implement private streaming prepared images with explicit
                    byte/member/CPU/time/memory bounds and cancellation, using held
                    pinned assets and finite metadata rather than whole packages.
                  Acceptance: qualified actual platform mechanisms from prior leaf;
                    refuse unsupported bounds, safe guest paths/hardlinks and no
                    host archive execution/extraction, bounded prepared storage,
                    owned receipts/retained failure and evidence-preserving reduction.

                  Children: `.4.3.2.2.2.1.3.2.1`, `.4.3.2.2.2.1.3.2.2`,
                    `.4.3.2.2.2.1.3.2.3`, `.4.3.2.2.2.1.3.2.4`.

                  - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.1`
                    Status: `done` — REASONBRAID-REPAIR-0687; private streaming output only.
                    Goal: private streaming prepared-file output with explicit
                      aggregate file/logical-byte reservations, no whole-body writes.
                    Scope: own harness_prepared_storage.py and controls before
                      creation; reuse descriptor/private/native ACL checks. Small
                      private-file API remains bounded2MiB. Sparse disk creation
                      is bounded logical length, not a physical storage ceiling.
                    Defect ownership: private Directory checks nested Git marker
                      only at opening; later check misses a newly introduced marker.
                      Reproduce with synthetic invalid marker, never create/write
                      another Git repo; recheck before each storage operation and
                      extend retained private-store controls. Priority current blocker
                      for strict no-foreign-repository-write boundary.
                    Acceptance: exclusive owned same-volume600 files checked
                      before bytes/truncate; chunk/file/aggregate bounds checked
                      before operations, existing objects preserved, held parent
                      replacement safe, unsafe/changed objects refuse, partial
                      evidence retained, synced finish and released descriptors.
                      Native inherited ACL refuses before first byte, allocated
                      blocks versus logical bytes explicit, no VM/provider.

                    Record: docs/decisions/2026-10-03_prepared-files-reserve-logical-bytes-before-streaming.md.
                    - [x] **ROOT CAUSE (WHY + WHERE)** — prior diagnostic whole
                      archive bodies need bounded streams, small-file API2MiB
                      deliberately insufficient. Private directory Git guard only
                      at opening misses late marker, synthetic before write admitted.
                    - [x] **ADDRESSED (verified)** — descriptor-held private600
                      streaming outputs reserve file/logical-byte ceilings before IO,
                      chunk/sparse/metadata bounds, partial evidence retained and
                      synced finish/release. Late Git marker rechecked before bytes;
                      native inherited ACL leaves zero-byte600 file, ACL intact.
                    - [x] **NO REGRESSION** — project_env.py unittest affected
                      suite → Ran 51 tests, OK, rc=0, zero skip on native Darwin;
                      eight new streaming/one late-marker plus retained private,
                      profile/runtime/metric/monitored/cleanup consumers. No actual
                      foreign Git write, no provider/VM; all control jobs consumed.
                      target/peer_harness_prepared_storage_controls_final.log.
                    - [x] **FIX / LOCKSTEP** — docs/book/canonical state logical
                      versus physical/unknown overhead, no image/launch claim;
                      make book → HTML book written, rc=0. Archive codec next.

                  - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2`
                    Status: `done` — qualified streaming gzip/tar/newc children.
                    Goal: bounded streaming tar/gzip/newc handling with finite
                      metadata/members/expanded bytes and safe guest-only names,
                      symlinks/hardlinks, no host extraction/archive execution.
                    Acceptance: pinned real public archives and hostile/truncated/
                      expanded/metadata-bound fixtures; bounded buffers, unknown
                      unsupported archive semantics refuse, no full-package read.

                    Children: `.4.3.2.2.2.1.3.2.2.1`, `.4.3.2.2.2.1.3.2.2.2`,
                      `.4.3.2.2.2.1.3.2.2.3`.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2.1`
                      Status: `done` — REASONBRAID-REPAIR-0688.
                      Goal: bounded streaming gzip framing/deflate reader with
                        exact caller-verified compressed extent, finite headers/
                        members/expanded bytes/chunks and checksum/truncation refusal.
                      Scope: own harness_gzip_stream.py, finite pinned native probe
                        and controls before creation; public RFC1952/zlib interface,
                        no upstream implementation, host extraction or package body
                        materialization. Private same-volume receipts/logs only.
                      Acceptance: concatenated/optional-header/CRC/ISIZE/extent/
                        truncation/metadata/expansion/member limits and cancellation,
                        bounded read requests/output, actual pinned public gzip
                        packages under explicit monitored guard. No tar/image/VM
                        or production inference qualification from gzip alone.

                      Verification: pinned Alpine/Codex gzip streams validate framing
                        and exact extent; independent stdlib readers match count/SHA.
                        Four monitored native children exit0/reaped, no VM/provider;
                        target/peer_harness_gzip_stream_native_final.json and private
                        producer re-derived identical, strict typed judge qualifies.
                      Canonical: docs/decisions/2026-10-03_gzip-chunks-remain-provisional-until-framing-validates.md.
                      - [x] **ROOT CAUSE (WHY + WHERE)** — old image diagnostics
                        materialize whole compressed/expanded package bodies; output
                        reservation alone cannot bound headers or decompression.
                      - [x] **ADDRESSED (verified)** — exact trusted source extent,
                        64KiB IO/output chunks, finite expansion/header/member bounds,
                        checksum/truncation refusal, provisional completion, permanent
                        poisoned state and cancel/known accounting checks.
                      - [x] **NO REGRESSION** — project_env.py focused unittest
                        13 new gzip and20 retained monitored/metrics/owned controls
                        → Ran33 tests, OK, rc=0, zero skip; private SSD logs retained,
                        all children consumed. Independent native readers match both
                        actual packages; no upstream implementation/host extraction.
                      - [x] **FIX / LOCKSTEP** — book/canonical/live docs separate
                        raw archive bytes from file-body sums, monitored observations
                        from hard guarantees; make book passes, no launch promotion.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2.2`
                      Status: `done` — children qualify measured tar subset, REPAIR-0690.
                      Goal: strict bounded streaming tar metadata/body parser;
                        safe guest names/links, finite entries/metadata/bytes and
                        unsupported semantics refusal, actual publisher archives.

                      Children: `.4.3.2.2.2.1.3.2.2.2.1`,
                        `.4.3.2.2.2.1.3.2.2.2.2`.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.1`
                        Status: `done` — REASONBRAID-DOC-0272.
                        Goal: census actual pinned public tar dialect, guest paths/
                          links and bounded metadata before selecting parser semantics.
                        Scope: own probe_harness_tar_contract.py and controls before
                          creation; public Python/POSIX format APIs only, pinned inputs
                          through held descriptors under monitored native worker;
                          no host extraction, implementation inspection, image/VM.
                        Acceptance: bounded stream/entry/metadata report, actual two
                          publisher archives, unsupported/unsafe semantics separately
                          owned; independent format contracts and false-judge controls.

                        Verification: actual515 older GNU Alpine logical entries,
                          Codex108 raw/54logical POSIX+PAX mtime only/max28B;
                          raw/logical counts/SHA agree with prior independent gzip.
                          Two native monitored children exit0/reaped/stderr0;
                          private producer equality re-derived, no VM/provider.
                        Finding owned: Alpine306 absolute/26 parent-containing
                          symlinks stay within guest root; retain literal validated
                          guest targets, never apply host path resolution/extraction.
                          No entries beneath symlinks; parser owns strict refusal.
                        Canonical: docs/decisions/2026-10-03_tar-links-belong-to-the-guest-root.md.
                        - [x] **ROOT CAUSE (WHY + WHERE)** — whole-body diagnostic
                          translation assumes tar semantics; output/gzip primitives
                          cannot select header dialect/guest link interpretation.
                        - [x] **ADDRESSED (verified)** — finite pinned raw/public
                          streaming census measures metadata, safe names/targets,
                          guest-root links and body/stream quantities before parser.
                        - [x] **NO REGRESSION** — project_env.py focused unittest
                          → Ran41 tests, OK, rc=0, zero skip:8 new public-format
                          fixtures/refusals/judge controls plus retained gzip/monitor/
                          metric/owned-child. Actual2children consumed, logs retained.
                          target/peer_harness_tar_contract_affected_controls_final.log.
                        - [x] **FIX / LOCKSTEP** — book/canonical/live docs retain
                          measured dialect/subset and guest links, no host extraction;
                          make book passes, strict parser/production remain false.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.2`
                        Status: `done` — children qualify measured tar subset, REPAIR-0690.
                        Goal: implement strict bounded tar metadata/body reader from
                          actual census, safe guest-only paths/links and ceilings;
                          actual archives and hostile fixtures verify semantics.

                        Scope: own harness_tar_stream.py, fixed native comparison
                          probe and hostile/public controls before creation; parse
                          published byte format independently of public TarInfo,
                          bounded body reads/no host extraction, private SSD evidence.
                        Acceptance: entry/body/header/metadata/byte limits, precise
                          primitive types/CRC/checksum/truncation/end/padding refusal,
                          guest link/name/ancestor/duplicate/hardlink semantics, PAX
                          unknowns refuse; pinned native per-entry metadata/body hashes
                          compare with independent public API under monitored guards.

                        Children: `.4.3.2.2.2.1.3.2.2.2.2.1`,
                          `.4.3.2.2.2.1.3.2.2.2.2.2`.

                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.2.1`
                          Status: `done` — REASONBRAID-REPAIR-0689.
                          Goal: repair census absolute-root entry normalization and
                            share bounded guest-only name/link rules before parser.
                          Defect/reproduction: canonical_guest_name('/') strips
                            trailing slash to empty and returns '.', bypassing the
                            absolute-entry refusal. No host extraction/write occurs,
                            but it invalidates the safe-relative-name census claim.
                          Scope: own synthetic before receipt, harness_guest_paths.py,
                            shared census replacement and focused/native regressions
                            before changes; no host resolution or new Git repository.
                          Acceptance: absolute slash-only names refuse before root
                            aliasing, relative ./ root remains represented '.', safe
                            literal guest links unchanged, bounded pure validation;
                            native pinned census unchanged and no parser promotion.

                          Maintenance owned before mutation: DEV_NOTES ledger
                            runway153B is below derived p90 1037B; rotate with
                            guarded tool and verify full retired+kept byte identity.
                            Completed26th rotation,15 retired/108 kept,10442B
                            headroom;75847 before bytes reconstruct exactly and
                            retired suffix equals HEAD. Verification receipt retained.
                          Verification: before pure slash input aliases dot; after
                            direct/public USTAR controls refuse before normalization.
                            Relative ./ root and valid guest links unchanged. Actual
                            native two-archive facts exactly equal DOC-0272 receipts;
                            private producer equality/strict judge re-derived.
                          Canonical: docs/decisions/2026-10-03_absolute-entries-refuse-before-root-normalization.md.
                          - [x] **ROOT CAUSE (WHY + WHERE)** — census normalizer
                            rstrip('/') before absolute check maps slash to empty/dot;
                            direct synthetic before proves the guard bypass.
                          - [x] **ADDRESSED (verified)** — shared pure bounded guest
                            names/targets checks absolute entries before slash/root
                            normalization; literal guest links keep validated scope.
                          - [x] **NO REGRESSION** — project_env.py focused unittest
                            → Ran47 tests, OK, rc=0, zero skip;6 new and41 retained
                            controls. Two monitored native children exit0/reaped,
                            stderr0, all prior archive facts identical. No host lookup/
                            extraction/provider/VM; logs retained and jobs consumed.
                            target/peer_harness_guest_paths_controls_final.log.
                          - [x] **FIX / LOCKSTEP** — book/canonical/live docs and
                            DOC-0272 erratum expose defect and fix without promotion;
                            make book passes, strict parser/newc/images remain due.

                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.2.2`
                          Status: `done` — REASONBRAID-REPAIR-0690.
                          Goal: independent published-byte tar parser with bounded
                            body/metadata/entry limits and shared repaired guest path
                            rules; per-entry native/public comparison and hostile tests.

                          Scope: own harness_tar_stream.py, fixed native per-entry
                            comparison probe and controls before creation; published
                            byte layout independently parsed, no host extraction or
                            whole-body materialization. Retained private SSD evidence.
                          Acceptance: measured simple older GNU/POSIX plus finite
                            local mtime extension; unknown semantics refuse, checksum/
                            padding/truncation/metadata/header/entry/body caps, shared
                            repaired guest paths/link topology/hardlinks and poisoned
                            incomplete state. Actual pinned per-entry metadata/body
                            hashes compare to independent public API under guards.

                          Verification: four fixed actual pinned/native readers
                            finish0/reaped/stderr0, exact per-entry metadata/body
                            hash datasets byte-identical for515Alpine/54Codex rows.
                            Held private producer equality and strict judge re-derived;
                            target/peer_harness_tar_stream_native_final.json.
                          Canonical: docs/decisions/2026-10-03_tar-entries-and-bodies-are-bounded-provisional-data.md.
                          - [x] **ROOT CAUSE (WHY + WHERE)** — old diagnostics
                            materialize package bodies; public census establishes
                            subset but not independently bounded entry/body semantics.
                          - [x] **ADDRESSED (verified)** — independent byte reader
                            finite headers/metadata/entries/body/source limits,
                            repaired guest paths/topology and exact timestamps/links;
                            unknown/padding/checksum/truncation/cancel refuses, data
                            provisional until EOF and failure permanently poisons.
                          - [x] **NO REGRESSION** — project_env.py focused unittest
                            → Ran84 tests, OK, rc=0, zero skip:14 new and retained
                            paths/census/gzip/prepared/private/profile/monitor/metric/
                            owned-child. Four native results consumed, private dataset
                            digests rehashed and exact rows compared independently;
                            no body saved/host extraction/provider/VM. Logs retained.
                            target/peer_harness_tar_stream_affected_controls_final.log.
                          - [x] **FIX / LOCKSTEP** — book/canonical/live docs retain
                            measured subset, admission/witness and provisional scope;
                            make book passes, newc/images/production remain due.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2.3`
                      Status: `done` — qualified streaming gzip/tar/newc children.
                      Goal: bounded newc emission with preserved guest link
                        semantics and no host extraction; native image codec
                        validation before assembly, inherited archive controls.

                      Scope: own harness_newc_stream.py, public codec controls and
                        fixed native format probe before creation; published Linux
                        newc format only, bounded private output and trusted producers,
                        no host extraction/guest execution or full file body buffers.
                      Acceptance: finite entries/path/metadata/headers/body/output,
                        exact alignment/fields/trailer, guest literal symlinks and
                        known hardlink inode groups; explicit timestamp precision/
                        unsupported metadata refusal, partial evidence kept. Public
                        native cpio/tar format reader controls and actual pinned entry
                        conversion precede image/VM assembly claims.

                      Children: `.4.3.2.2.2.1.3.2.2.3.1`,
                        `.4.3.2.2.2.1.3.2.2.3.2`.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2.3.1`
                        Status: `done` — REASONBRAID-REPAIR-0691.
                        Goal: bounded newc emitter/finite metadata plan, known inode
                          hardlink groups and literal guest symlinks; explicit seconds
                          precision selected before output. Partial evidence retained.
                        Scope: own harness_newc_stream.py, synthetic primitive/native
                          public-reader fixture probe and controls before creation;
                          held private prepared output, published Linux format only,
                          no extraction/upstream implementation/VM/provider.
                        Acceptance: unsigned fields/4-byte alignment/trailer/count/
                          chunk/body/output/name/metadata bounds, deterministic link
                          groups, invalid unknown/incomplete refusal; independent
                          public native archive-reader recognition, all jobs consumed.

                        Verification: native private620B synthetic cpio recognized
                          by OS bsdtar3.5.3/libarchive3.7.4; names/numeric mode/uid/
                          gid/link metadata and regular stdout payload match;4 bounded
                          commands consumed, no host extraction or VM/provider.
                          target/peer_harness_newc_stream_native_final.json.
                        Corrections owned: trailer namesize hardcoded10 instead of
                          measured11includingNUL/124B alignment; derive from name.
                          Guessed public-reader version refuses first judge; observed
                          version adopted. Partial known2B separate from0full chunks.
                        Canonical: docs/decisions/2026-10-03_newc-plans-select-link-groups-and-time-precision.md.
                        - [x] **ROOT CAUSE (WHY + WHERE)** — old diagnostic newc
                          materializes archive and zeroes ownership/time/link fields;
                          protected conversion needs bounded faithful representation.
                        - [x] **ADDRESSED (verified)** — finite metadata/inode group
                          plan validates before private output, explicit time policy,
                          bounded body/encoded extent, alignment/trailer and retained
                          partial failures, source/image/launch qualification false.
                        - [x] **NO REGRESSION** — project_env.py focused unittest
                          → Ran101 tests, OK, rc=0, zero skip:9 new plus retained tar/
                          path/census/gzip/prepared/private/profile/runtime/monitor/
                          metric/owned-child. Independent public native reader passes,
                          four results consumed, private producer equality re-derived.
                          target/peer_harness_newc_stream_affected_controls_final.log.
                        - [x] **FIX / LOCKSTEP** — book/canonical/live docs separate
                          representation/second precision from source/image/guest
                          readiness, make book passes; actual conversion remains due.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.2.3.2`
                        Status: `done` — REASONBRAID-REPAIR-0692.
                        Goal: stream actual pinned tar distributions through bounded
                          newc with qualified plan/source identity and explicit time
                          representation; native protected output/reader regression.
                        Acceptance: per-entry metadata/body hashes preserved, known
                          second precision recorded, finite guarded lifecycle/output,
                          no whole-body buffers/host extraction or image/VM promotion.

                        Diagnostic repair owned: first actual conversion bytes and
                          independent readback pass, public sample selector rejects
                          because a directory pattern recursively selects children;
                          require published --no-recursion. Source symlink literal
                          length must be derived, not guessed. Second native public
                          samples all pass; judge wrongly equates allowed1GiB plan
                          ceiling with exact file reservation/extent. Repair separate
                          checks and exercise judge mutations, retain both failures.
                        Scope: own harness_tar_to_newc.py, fixed native converter/
                          protected-output inspection probe and controls before
                          creation. Two-pass held pinned source, bounded entry/body
                          hashes, private newc output and independent published-field
                          readback, no host extraction or upstream implementation.
                        Acceptance: source EOF/metadata/body digest binding before/
                          during conversion, explicit seconds-floor receipt, changed/
                          incomplete/cancel/output/inspection refusal; actual two
                          archives under monitored guards with output reservations,
                          per-entry readback/native public-reader samples. No image/
                          VM/provider/node promotion from archive conversion alone.

                        Verification: actual515/54 pinned source entries/body hashes
                          agree with prior independent public references; newc extents
                          8727472/401686620B, explicit0/51floored times. Independent
                          private field/body readback and public native samples pass;
                          two monitored workers reaped/all7 public commands consumed.
                          target/peer_harness_tar_to_newc_native_qualified.json.
                        Canonical: docs/decisions/2026-10-04_conversion-verifies-the-source-before-and-after-output.md.
                        - [x] **ROOT CAUSE (WHY + WHERE)** — old whole-body prototype
                          and primitive-only encoding do not bind streamed output to
                          validated source EOF/metadata/digests or faithful time.
                        - [x] **ADDRESSED (verified)** — held-source two-pass pins/
                          EOF/entry/body equality before trailer, exact reserved private
                          output, explicit time policy and independent field/readback;
                          partial retained on failures, source qualification scoped,
                          image/launch false. Public selector/ceiling judge corrected.
                        - [x] **NO REGRESSION** — project_env.py focused unittest,
                          15 new/144 affected tests, OK rc=0 zero skip;136 harness
                          controls including approved synthetic-loopback fixtures plus8
                          census. First sandbox bind refusals retained; native two
                          workers/seven commands consumed, producer equality and both
                          output hashes re-derived after judge correction. Evidence:
                          target/peer_harness_tar_to_newc_affected_controls_approved.log,
                          target/peer_harness_tar_to_newc_census_controls_final.log.
                        - [x] **FIX / LOCKSTEP** — canonical/book/live records explain
                          source versus representation/image, explicit whole-second
                          changes, independent actual proofs/resource scope and retained
                          failures. make book passes, protected image assembly next.

                  - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3`
                    Status: `done` — bounded complete artifact children qualified; REPAIR-0702.
                    Goal: assemble actual pinned kernel/initramfs/driver/private
                      disk through protected streaming output and monitored worker.
                    Acceptance: explicit caller-selected monitored strength,
                      unsupported hard bounds pre-child refusal, ISO public-reader
                      stream bounds/cancel/cleanup, complete/partial receipts and
                      retained evidence; no node/provider/launch promotion.


                    Decomposition: ISO stdout streaming needs its own owned bounded
                      subprocess contract before extraction; signed APK gzip/tar
                      member sequences need public-format census before conversion.
                    Children: `.4.3.2.2.2.1.3.2.3.1`, `.4.3.2.2.2.1.3.2.3.2`,
                      `.4.3.2.2.2.1.3.2.3.3`.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.1`
                      Status: `done` — REASONBRAID-REPAIR-0693.
                      Goal: protected streamed public ISO members with explicit
                        monitored direct reader guards and owned lifecycle.
                      Scope: own shared monitored-worker refactor/file-stream sibling,
                        fixed public ISO probe and controls before mutation. Held
                        pinned stdin descriptor, private bounded output, no archive
                        path on host/extraction or image/VM/provider promotion.
                      Acceptance: before-child source/sink/strength/host/cancel
                        admission; stdout disk extent and stderr bounds, truthful
                        known/observed/partial state, final group signals before
                        leader reaping; actual pinned kernel/initramfs/drivers/APK
                        members compare independent retained public-reader hashes,
                        cancelled/oversize/IO/metric/cleanup controls and docs/book.


                      Defect owned and fixed (priority immediate, before commit): a
                        BaseException during observation plus uncertain cleanup can
                        bypass post-finally CleanupPending, losing the unreaped
                        handle to callers. Reproduce with controlled KeyboardInterrupt
                        and injected cleanup uncertainty while retaining the test's
                        external handle; repair all interruption/cleanup paths and
                        verify ownership. Also own harness_owned_child.py and its
                        controls before mutation: its unconditional finally.wait can
                        reap after interrupted TERM/grace before final KILL. Reproduce
                        held real child signal/wait order, make final signal attempt
                        precede reaping even after ordinary interruption. Preserve
                        unknown-group refusal, no hostile-tree guarantee. No
                        production child loss observed.

                      Verification: actual fixed ISO six member sizes/hash/private
                        output pins match, kernel/driver match retained qualified
                        public-reader outputs;7 completed monitored readers and2
                        native overflow/cancel readers reaped, version query consumed.
                        Final producer 4fc3ccd558bc4c7fb52a31f4c4885bba; source child
                        read-byte totals unknown, no artifact/image/launch promotion.
                      Canonical: docs/decisions/2026-10-04_public-readers-stream-into-private-reserved-files.md.
                      - [x] **ROOT CAUSE (WHY + WHERE)** — old public ISO subprocess
                        captures whole body; ordinary monitored16KiB pipe contract
                        cannot carry bounded kernel/driver output privately.
                      - [x] **ADDRESSED (verified)** — shared owned loop plus held
                        pinned-stdin/private-Writer sibling, before-child admission,
                        stdout disk/diagnostic memory limits and known/observed bytes,
                        source/output checkpoints, interruption deferral/actual pending
                        handles and final KILL attempt before reaping even after TERM
                        interruption. Both reproduced cleanup defects fixed.
                      - [x] **NO REGRESSION** — project_env.py focused unittest:
                        146 harness/8 census/3 ISO tests, Ran157 total, OK rc=0 zero
                        skip;13new controls, real partial2B/7B IO, changed-source/
                        precancel zero-child, TERM-ignore cancellation, typed judges.
                        Original8 native guard scenarios re-run after shared refactor
                        pass, prior actual newc judge stays green. All9 actual native
                        reader results/version query consumed/private producer equal,
                        six output pins and qualified independent references re-derived.
                        target/peer_harness_iso_stream_affected_controls_final.log,
                        target/peer_harness_iso_stream_native_after_interrupt_final.json,
                        target/peer_harness_iso_stream_native_monitor_regression_final.json.
                      - [x] **FIX / LOCKSTEP** — live/book/canonical records distinguish
                        byte-copy versus APK/initramfs/image semantics, two output
                        policies, null child-input/peak/tree counters and retained
                        failures. make book passes; APK census/handling next.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2`
                      Status: `done` — DOC-0273 and REPAIR-0694/0695/0696 children complete.
                      Goal: qualify signed Alpine APK published member/archive
                        sequence, bounded conversion preserving required files.
                      Acceptance: public-format and actual fixed-package census,
                        unsupported metadata/truncation/expansion refuse; no package
                        scripts/host extraction, identities and selected guest files
                        explicit, finite plans/headers/body/stream/cleanup receipts.


                      Children: `.4.3.2.2.2.1.3.2.3.2.1`,
                        `.4.3.2.2.2.1.3.2.3.2.2`.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.1`
                        Status: `done` — REASONBRAID-DOC-0273.
                        Goal: actual three fixed APK public raw/logical format,
                          gzip/section/PAX/checksum/metadata/path census before
                          adapting strict bounded archive handling.
                        Scope: own probe_harness_apk_contract.py and controls before
                          creation; held ISO-derived six-member qualified receipt/
                          package pins, bounded raw/public tarfile streaming scans,
                          no metadata script execution/host extraction/signature or
                          image promotion. Ordinary package bodies only streamed hashes.
                        Acceptance: finite actual monitored workers/direct receipts,
                          matching independent raw/logical byte/body counts/datasets,
                          section/header/path/PAX/checksum measurement, strict judge
                          falsification, source framing/pin EOF and retained evidence;
                          unsupported semantics/refusal assigned to codec child.

                        - [x] **ROOT CAUSE (WHY + WHERE)** — measured APK requires three
                          gzip sections and local atime/ctime/checksum fields, outside
                          qualified mtime-only strict tar subset; census before codec.
                        - [x] **ADDRESSED (verified)** — three pinned native raw/public dataset
                          pairs byte/hash equal, EOF/stamps and 34 entries/68 headers;
                          section lengths contained, all eight file SHA-1 match,
                          zero observed PAX atime/ctime. Private producer re-derived.
                        - [x] **NO REGRESSION** — six new controls plus existing public tar and
                          gzip controls pass27, zero skips; malformed/forged typed
                          source/sections/storage/cap/cleanup/checksum refuse.
                        Evidence: target/peer_harness_apk_contract_native_final.json,
                          native_reverified.json and affected_controls_final.log plus
                          gzip_controls_final.log in same target prefix; private
                          apk-contract/f52213f55cf94f338874f82282c256c4.
                        - [x] **FIX / LOCKSTEP** — docs/decisions/2026-10-04_apk-sections-and-checksums-are-format-requirements.md,
                          index/book/live docs/frontier match. make book passes.
                          Changelog72nd rotation retires17 predecessor-verified
                          records/keeps115; target rotation log retained and check passes.
                          Three workers reaped, zero VM/provider, signature/datahash
                          unverified and strict/image/launch false; next codec owns
                          compressed framing/hash binding before selected conversion.

                        Tool output: python3 -B scripts/project_env.py python3 -B
                          -m unittest discover -s scripts/tests
                          -p 'test_probe_harness_*contract.py' → Ran14 tests, OK, rc=0;
                          -p 'test_harness_gzip_stream.py' → Ran13 tests, OK, rc=0.
                          Native census → apk_contract_qualified=true, rc=0;
                          make book → rc=0. Exact logs/canonical record above.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2`
                        Status: `done` — REPAIR-0694/0695/0696 children complete.
                        Goal: strict bounded measured APK subset and source-verified
                          selected payload conversion to private newc before assembly.
                        Acceptance: explicit signature/control/script non-execution/
                          selection and authority, measured checksum/PAX support,
                          complete pinned EOF/body binding, numeric metadata/time/
                          links preserved, unknown kinds/expansion/headers/metadata/
                          changed/cancelled inputs refuse, actual output readback.

                        Children: `.4.3.2.2.2.1.3.2.3.2.2.1`,
                          `.4.3.2.2.2.1.3.2.3.2.2.2`,
                          `.4.3.2.2.2.1.3.2.3.2.2.3`.

                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.1`
                          Status: `done` — REASONBRAID-REPAIR-0694.
                          Goal: exact bounded consumed compressed gzip-member
                            extents/digests and actual APK declared datahash binding.
                          Scope: own additive harness_gzip_stream.py member/source
                            consumption receipts, controls and finite actual/public
                            framing probe before edits. Read-ahead remains separate;
                            completed member includes header/deflate/trailer SHA-256,
                            expanded digest too. No signature/image/launch promotion.
                          Acceptance: short/read-ahead/empty/optional header/limited
                            output/CRC/truncation/cancel controls, actual three fixed
                            packages against independent public gzip decoding and
                            held-source slice rehash, declared versus measured SHA,
                            whole pin EOF/stamps, monitored direct lifecycle consumed.

                          - [x] **ROOT CAUSE (WHY + WHERE)** — declared APK datahash
                            cannot bind to compressed section from source read count;
                            bounded source IO includes later member read-ahead.
                          - [x] **ADDRESSED (verified)** — additive known consumed
                            prefix/completed member offsets and compressed/decoded SHA;
                            actual three whole pins/public gzip/slices agree and all
                            declarations match complete compressed data member hashes.
                          - [x] **NO REGRESSION** — python3 -B scripts/project_env.py
                            python3 -B focused unittest loader: gzip/public contract/
                            APK framing/tar/newc/conversion → Ran73 tests, OK, rc=0,
                            zero skips, eight new. Actual three workers reaped/final
                            CPU observed. Native probe → apk_framing_qualified=true,
                            rc=0; source/body/section datasets equal prior census.
                            target/peer_harness_apk_framing_affected_controls_final.log,
                            native_final.json/native_reverified.json same target prefix;
                            private apk-framing/d2b3f28d221a4f4c94d46fc70fe0909f.
                            Typed judge changes requalify unchanged producer; stale
                            synthetic extent/limit positive fixture corrected, failed
                            controls log retained, no redundant actual rerun.
                          - [x] **FIX / LOCKSTEP** — docs/decisions/2026-10-04_apk-datahash-binds-the-complete-compressed-member.md,
                            index/book/live/frontier match; make book → rc=0. No
                            signature/image/launch qualification or VM/provider; strict
                            PAX/data selection and actual conversion remain children.

                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.2`
                          Status: `done` — REASONBRAID-REPAIR-0695.
                          Scope: own shared strict tar metadata/body-settlement seams,
                            independent harness_apk_stream.py measured metadata/section
                            codec, fixed native/public selected-dataset probe and
                            controls before edits; central bounded PKGINFO helper
                            re-exported to census if needed. Preserve default tar
                            semantics and finite held-source/monitored lifecycle.
                          Goal: strict measured APK PAX/body checksum and section
                            handling, inert signature/control and selected data only.
                          Finding owned: first actual strict run refuses checksum on
                            nonregular entries for all three packages. Prior census
                            verified regular files only and did not quantify checksum
                            semantics by link kind; qualify actual literal-target
                            evidence before repair, retain refused workers/no promotion.
                            Evidence: target/peer_harness_apk_stream_native_first.json,
                            private apk-stream/d642de1122a940b399e5819f5868af10.
                          Acceptance: zero atime/ctime policy, body SHA-1 checks,
                            independently qualified source framing/hash boundaries,
                            guest topology/time/numerics/links preserved; hostile
                            unknown/script/header/checksum/padding/section refusal.

                          - [x] **ROOT CAUSE (WHY + WHERE)** — fixed APK metadata/
                            section effects require explicit strict sibling; first
                            actual run exposes unquantified symlink checksum coverage.
                          - [x] **ADDRESSED (verified)** — bounded measured PAX zero
                            time/body/literal-target checksums, inert metadata, selected
                            data only/full EOF/exact sections/datahash before completion.
                            Separate public pin pass measures ten target fields; three
                            actual strict datasets/24 entries/18 checksums equal prior
                            independent data rows, producer/private SHA re-derived.
                          - [x] **NO REGRESSION** — python3 -B scripts/project_env.py
                            python3 -B focused unittest loader: gzip/public contract/
                            APK framing/tar/newc/conversion/APK/stream probe → Ran87
                            tests, OK, rc=0, zero skips, fourteen new. Actual probe →
                            apk_stream_qualified=true, rc=0; three workers consumed.
                            target/peer_harness_apk_stream_affected_controls_final.log,
                            native_final.json/native_reverified.json same target prefix;
                            private apk-stream/a51947241df640549ab57790cb5fe183.
                          - [x] **FIX / LOCKSTEP** — docs/decisions/2026-10-04_apk-selected-data-verifies-body-and-link-checksums.md,
                            index/book/live/frontier align; make book → rc=0. Before
                            refusal retained, new target/referent falsification locks
                            repaired coverage; default tar policy preserved. Signature/
                            image/launch remain false, source pin belongs to caller;
                            next actual newc/readback still owned. Daily cleanup due
                            now, scheduled at clean commit boundary before next work.

                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.3`
                          Status: `done` — REASONBRAID-REPAIR-0696.
                          Scope: own optional fixed APK-package source mode in
                            harness_tar_to_newc.py preserving default tar API/receipts,
                            finite native APK conversion/public sample probe and
                            controls before edits. Share existing source pin, plan,
                            exact reservation, two-pass comparison/trailer/readback;
                            preserve strict APK section/checksum receipts each pass.
                            Own shared native rehash helper optional expected extent in
                            probe_harness_tar_to_newc.py before that additive edit.
                          Goal: actual pinned selected payload to private newc,
                            complete two-pass binding and independent readback.
                          Acceptance: actual data entries/fields/body digests agree
                            with qualified public census, exact reservations, failed
                            output retained, no hooks/host extraction/VM/launch claim.

                          - [x] **ROOT CAUSE (WHY + WHERE)** — selected strict APK stream
                            alone does not bind private newc output to two complete
                            source passes or independent public selected rows.
                          - [x] **ADDRESSED (verified)** — actual three pinned conversions
                            settle full source/section/checksums before trailer, exact
                            private reservations/readback/public metadata match24 entries.
                          - [x] **NO REGRESSION** —11new/98 affected controls pass, zero
                            skips; default tar retained, changed/cancelled/forged pin,
                            body, extent, metadata and cleanup evidence refuse.
                          - [x] **FIX / LOCKSTEP** — canonical
                            docs/decisions/2026-10-04_selected-apk-conversion-settles-both-source-passes.md,
                            live docs/index/book aligned; images/launch still owned.
                          Evidence: target/peer_harness_apk_to_newc_native_final.json,
                            native_reverified.json and affected_controls_final.log
                            with same target prefix; private
                            apk-to-newc/4bda362cfa47486e925165312711e063.
                          Tool output: python3 -B scripts/project_env.py python3 -B
                            - → unittest discovery over ten affected patterns (canonical
                            record) → Ran98 tests, OK, rc=0. Native
                            scripts/probe_harness_apk_to_newc.py →
                            apk_conversion_qualified=true, rc=0, three workers/seven OS
                            queries consumed; make book → rc=0.
                          promotion: canonical qualification record above.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3`
                      Status: `done` — bounded complete artifact children qualified; REPAIR-0702.
                      Goal: assemble the complete protected pinned guest artifacts
                        and private sparse disk with bounded codecs/readers.
                      Acceptance: actual complete kernel/initramfs/base/distribution/
                        driver, recorded path/metadata choices, private1GiB disk and
                        streamed gzip/newc outputs, explicit monitored guards,
                        refusal/cancel/retention evidence, image/launch separate.

                      Children: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.1`, `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.2`,
                        `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3`, `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4`,
                        `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.5`.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.1`
                        Status: `done` — REASONBRAID-DOC-0275.
                        Goal: measure the actual held-pinned base initramfs gzip/newc
                          fields, body hashes, link groups and bounded public reader
                          agreement before choosing any composition policy.
                        Scope: own probe_harness_initramfs_contract.py and controls
                          plus ignored finite native captures before creation; reuse
                          qualified framing/private store/streamed-reader supervisor.
                          No host extraction/VM/image/signature promotion.
                        Acceptance: complete pinned gzip/newc fields/body/tail census,
                          bounded private dataset; independent public names and fixed
                          regular-file sample hashes, exact coverage limits/resources,
                          unsupported/truncated/CRC/path/cancel/forgery controls;
                          measured overlaps and composition decisions owned next.
                        Owned diagnostic repair: first worker relative script path
                          incorrectly resolved under private cwd, exit2/reaped. Derive
                          executable script path from runtime root; retain first
                          refusal9a35e7a2ebe34f9188d610aacb586618, no archive promoted.
                        Second diagnostic repair: raw worker completes307 entries,
                          but parent requested4MiB through2MiB bounded private reader;
                          rootf7519541b50845f89b30f5474a2959cd retained. Use existing
                          store ceiling and persist producer/lifecycle before dependent
                          readback; finite dependent refusals retain final receipt.
                        Public sample diagnostic defect: both body bytes/hash match
                          but command exits1 since --no-recursion followed pathname.
                          Move options before first name, add exact argument control,
                          retain root67fb8e6eea744ea3b1e53dde9fcd27df; judge correctly
                          refuses completion despite matching sample bytes.

                        - [x] **ROOT CAUSE (WHY + WHERE)** — base prefix check alone
                          does not measure complete published newc fields/bodies/
                          groups/tail before composition; actual diagnostics owned.
                        - [x] **ADDRESSED (verified)** —307 private rows/one gzip/full
                          public decoded digest/all names/two sampled bodies agree;
                          independent private geometry/current producer re-derived.
                        - [x] **NO REGRESSION** —11new/55 controls pass, zero skips;
                          cancellation/corruption/path/typed forged metadata/source/
                          storage/public lifecycle and sample option order refuse.
                        - [x] **FIX / LOCKSTEP** — canonical
                          docs/decisions/2026-10-04_base-initramfs-is-a-bounded-measured-newc-source.md,
                          live/index/book aligned; gzip/placement/composite owned.
                        Tool output: python3 -B scripts/project_env.py python3 -B
                          - → unittest discovery over five affected patterns
                          (initramfs/gzip/newc/ISO-stream/two-pass conversion)
                          → Ran55 tests, OK, rc=0; eleven new controls included.
                          scripts/probe_harness_initramfs_contract.py →
                          initramfs_contract_qualified=true, rc=0; four guarded children
                          and version query consumed; make book → rc=0.
                        Evidence: target/peer_harness_initramfs_contract_native_final.json,
                          native_reverified.json and affected_controls_final.log
                          with same target prefix; private
                          initramfs-contract/4ea1f34306714bf48e1606755232d40b.
                        promotion: canonical qualification record above.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.2`
                        Status: `done` — REASONBRAID-REPAIR-0697.
                        Goal: bounded gzip encoder into private reserved output,
                          streamed source binding and independent decompression.
                        Scope: own harness_gzip_encoder.py, controls and finite
                          probe_harness_gzip_encoder.py/native private evidence before
                          creation. Fixed raw deflate/header/trailer into held reserved
                          Writer; bounded chunks/ceilings, exact input count and
                          caller verifier before finish/footer; primitive identity/
                          artifact/image/launch remain false. Actual pinned base decode
                          and re-encode/public full digest before composition.
                        Acceptance: deterministic wrapper/exact full input binding,
                          private output/readback, bad count/checkpoint/overflow/
                          cancelled/write failure prefixes refuse and remain retained;
                          focused/native CPU/current-footprint scopes all consumed.

                        - [x] **ROOT CAUSE (WHY + WHERE)** — earlier whole-archive gzip
                          compression lacks bounded reserved output or checkpoint
                          before footer; returned block can exceed chosen encoder
                          chunk policy (DOC-0277 corrects earlier Writer-cap wording).
                        - [x] **ADDRESSED (verified)** — exact input/final pin checkpoint,
                          reserved streams and OS-known versus complete-chunk counters;
                          actual output10229904B/full private pin/two decoded hashes agree.
                        - [x] **NO REGRESSION** —14new/50 controls pass, zero skips;
                          corrupt/forged source/checkpoint/CRC/typed limits/cleanup,
                          overflow/cancel/partial OS write refuse/retain. Initial
                          fixture state label repaired, storage contract unchanged.
                        - [x] **FIX / LOCKSTEP** — canonical
                          docs/decisions/2026-10-04_gzip-output-finishes-after-the-input-checkpoint.md,
                          live/index/book aligned; placement/composite/launch owned.
                        Tool output: python3 -B scripts/project_env.py python3 -B
                          - → unittest discovery over five affected patterns
                          (encoder/probe/gzip/base/private-output) → Ran50 tests, OK,
                          rc=0. scripts/probe_harness_gzip_encoder.py →
                          gzip_encoding_qualified=true, rc=0; worker consumed.
                          make book → rc=0.
                        Evidence: target/peer_harness_gzip_encoder_native_final.json,
                          native_reverified.json and affected_controls_final.log
                          with same target prefix; private
                          gzip-encoding/c841ce82f5e8449c9ed9c2054375323e.
                        Live-doc scope includes derived DEV_NOTES rotation:
                          runway357B below1127B p90 requirement; twenty-seventh
                          rotation17 predecessor-retrieved records retired/102 kept,
                          target11270B/headroom11763B before disposition note.
                          scripts/rotate_changelog.py --ledger dev-notes --apply
                          and --check → rc=0; independent Git predecessor SHA/bytes/
                          record retrieval matches, no threshold change. Evidence
                          target/peer_harness_gzip_encoder_devnotes_rotation.log,
                          devnotes_rotation_reverified.json with same target prefix.
                        promotion: canonical qualification record above.
                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3`
                        Status: `done` — DOC-0276 census and REPAIR-0698 conditional policy complete.
                        Goal: explicit measured guest placement/overlap/link policy
                          across base/root/APKs/prefixed Codex/generated init inputs.

                        Children: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.1`, `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.2`.
                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.1`
                          Status: `done` — REASONBRAID-DOC-0276.
                          Goal: measure actual layer path/kind/metadata overlaps and
                            link/prefix effects using already qualified held private
                            per-entry datasets; generated init/control namespace
                            reserved before implementing any composition semantics.
                          Scope: own probe_harness_guest_layers.py/controls and
                            ignored finite inventory outputs before creation; no
                            archive body extraction/VM/provider/foreign writes.
                          Acceptance: source producer/dataset pins qualified, finite
                            typed rows/digests, explicit ordered collisions/ancestor/
                            symlink/UID/time/prefix metrics; suspicious topology owned
                            and root-caused before policy; exact coverage and next owner.
                          Owned finding: qualified base has bin/sbin/lib symlinks
                            to usr/bin/usr/sbin/usr/lib; pinned minirootfs supplies
                            directories at those same paths. Ordered census shows
                            exactly3 symlink-to-directory transitions, not plain
                            metadata overwrites. Source rows/root cause measured;
                            next policy child owns explicit conditional overlay and
                            actual guest kind/target regression under .1.3.3 before
                            production image/launch promotion. No host paths followed.
                            etc/mtab targets virtual proc/mounts absent from archives;
                            planned mounted proc contract must remain explicit.
                          Initial exploratory invocation used wrong APK receipt key
                            selection; correct actual stream schema, no artifact or
                            source bytes changed, tracked probe now reads the contract.

                          - [x] **ROOT CAUSE (WHY + WHERE)** — qualified layers overlap,
                            three merged-base aliases become miniroot directories;
                            metadata-only precedence cannot prove physical semantics.
                          - [x] **ADDRESSED (verified)** — held qualified producers/six
                            dataset pins measure900 entries/855 paths/45 overlaps;
                            exact alias targets rooted, explicit future policy/guest
                            regression owns type changes before production promotion.
                          - [x] **NO REGRESSION** — six new/32 controls pass, zero skips;
                            source types/digests/topology/order/prefix/time/ownership/
                            link kinds and generated false flags covered, no children.
                          - [x] **FIX / LOCKSTEP** — canonical
                            docs/decisions/2026-10-04_guest-layers-have-three-directory-type-transitions.md,
                            live/index/book aligned; policy/physical regression owned.
                          Tool output: python3 -B scripts/project_env.py python3 -B
                            - → discovery of four patterns (layers/newc/guest-path/
                            base-census) → Ran32 tests, OK, rc=0. Actual
                            scripts/probe_harness_guest_layers.py with three qualified
                            directories → rc=0/stderr empty/900 rows45 overlaps;
                            make book → rc=0.
                          Evidence: target/peer_harness_guest_layers_inventory_final.json
                            and affected_controls_final.log with same target prefix.
                          promotion: canonical finding/qualification record above.
                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.2`
                          Status: `done` — REASONBRAID-REPAIR-0698.
                          Goal: explicit bounded placement/overlap/link policy,
                            transformed Codex plan and generated namespace binding,
                            refused unmeasured changes before complete assembly.
                          Scope: own harness_guest_placement.py/controls before
                            creation; fixed per-layer canonical metadata binding,
                            exact measured overlay allowlist, Codex prefix/time plan
                            and generated namespace/parent rules. Own additive
                            probe_harness_guest_layers.py load_layers seam/native
                            and probe_harness_guest_placement.py metadata-only diagnostic
                            current policy qualification before edits; no host body
                            extraction or VM. Physical3-kind transitions stay false
                            until scheduled actual guest regression; no source/image/
                            launch authority from a metadata plan alone.
                          Acceptance: fixed profile inputs and exact measured delta
                            set refuse unknown changes before output; preserved
                            UID/GID/body/literal targets, explicit51 seconds-floor
                            choices and root generated namespace; original32 controls
                            plus falsification/native metadata/book, jobs consumed.

                          - [x] **ROOT CAUSE (WHY + WHERE)** — metadata census alone
                            supplies no exact placement admission or generated order;
                            draft absent-parent rule incorrectly refused existing opt.
                          - [x] **ADDRESSED (verified)** — fixed canonical pins/exact45
                            overlays, explicit root-opt metadata and namespace rules;
                            validate scalar bounds before serialization, deep JSON
                            typed refusal, preserve source Entries and raw base strategy.
                          - [x] **NO REGRESSION** —14new/46 affected controls pass,
                            zero skips; exact native retained metadata/pins, prior
                            complete census equal, no prepared output/VM/provider.
                            Named fixture fields correct initial size/time test error.
                          - [x] **FIX / LOCKSTEP** — canonical
                            docs/decisions/2026-10-04_guest-placement-binds-metadata-before-output.md,
                            book/live/task aligned; physical transitions/virtual mount
                            still owned by .1.3.3, complete artifacts/disk .3.3.4 next.
                          Tool output: python3 -B scripts/project_env.py python3 -B
                            - → unittest modules placement, layers, newc, guest-paths,
                            base-contract → Ran46 tests, OK, rc=0. Native
                            scripts/probe_harness_guest_placement.py with three
                            qualified private work paths → rc=0/stderr0, fixed
                            metadata900/855/45, generated size fixtures unqualified.
                            make book → rc=0.
                          Evidence: target/peer_harness_guest_placement_native_final.json,
                            affected_controls_final.log, inventory_reverified.json,
                            reverified.json with same target prefix.
                          promotion: canonical placement qualification record above.
                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4`
                        Status: `done` — bounded complete artifact children qualified; REPAIR-0702.
                        Goal: assemble qualified complete private artifacts/disk,
                          cancellation/retention and independent final readback.
                        Children: prefixed Codex conversion .1, held prepared inputs
                          .2, trusted generated contents .3, composite/disk/native
                          readback and refusals .4. Physical guest regression .1.3.3
                          remains separate and required before launch qualification.

                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.1`
                          Status: `done` — REASONBRAID-REPAIR-0699.
                          Goal: actual bounded two-pass prefixed Codex newc output.
                          Scope: own additive harness_tar_to_newc.py fixed opt/codex
                            prefix and expected metadata digest seam/controls before
                            edits; probe_harness_codex_to_newc.py/controls and private
                            native diagnostic outputs before creation. Preserve default
                            API, original source order/complete source pins/body hashes,
                            transformed names/known hardlinks/literal symlinks and
                            independent full readback; no parent generation/VM/provider.
                            Also own required derived LIVE_STATUS lossless rotation/
                            predecessor retrieval and ignored verification before edits.
                          Acceptance: expected metadata mismatch before output, second
                            pass original versus transformed bindings before trailer,
                            actual401687156B/54entries/51floor choices, private full
                            rehash/public names/metadata/body samples, existing controls,
                            book/live sync and all jobs consumed.

                          - [x] **ROOT CAUSE (WHY + WHERE)** — ordinary converter
                            emits source names; Codex placement requires explicit
                            transformed names without losing original-pass binding.
                          - [x] **ADDRESSED (verified)** — required metadata pin
                            before output, fixed prefix/known hardlink rebasing/literal
                            link preservation, compare original/transformed entries
                            separately; full source checks before trailer.
                          - [x] **NO REGRESSION** —7new/62 affected controls pass,
                            zero skips; ordinary tar/APK retained. Actual54 entries/
                            401687156B/51floor choices/private full pin and public all
                            names/metadata/body agree, worker/four OS queries consumed.
                            Initial fixture hardlink conflict corrected to reach check.
                          - [x] **FIX / LOCKSTEP** — canonical
                            docs/decisions/2026-10-04_codex-prefix-keeps-source-and-output-bindings-separate.md,
                            book/live/task aligned; prepared inputs/generated contents/
                            composite disk/physical guest remain owned, launch false.
                          Tool output: python3 -B scripts/project_env.py python3 -B
                            - → seven affected unittest modules → Ran62 tests, OK,
                            rc=0. scripts/probe_harness_codex_to_newc.py with qualified
                            public reference directory → rc=0, conversion_qualified=true,
                            stderr0; current judge/full independent readback → true.
                            make book → rc=0.
                          Evidence: target/peer_harness_codex_prefix_native_first.json,
                            native_reverified.json, affected_controls_final.log and
                            final_proof.json with same prefix; private codex-prefix/
                            722524de7d5b428db4188a1b14d5cde7.
                          Required derived LIVE_STATUS rotation: first hook refuses
                            runway898B belowp90 1109B; independent-check exit status
                            retained after orchestration masked initial precheck.
                            Await failure before changes;33rd rotation retires14
                            exact full predecessor-retrieved records/55 kept,
                            headroom11106B versusderived11090B target. Git show/
                            cat-file/full kept/retired identity match; threshold unchanged.
                            scripts/rotate_changelog.py --ledger live-status --apply
                            and --check → rc=0. Evidence live_status_rotation.log and
                            live_status_rotation_reverified.json with same target prefix.
                          promotion: canonical prefix qualification record above.
                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.2`
                          Status: `done` — REASONBRAID-REPAIR-0700.
                          Goal: bounded private held prepared inputs/full pin and raw
                            base preservation for composition; no publisher cap widening.
                          Scope: own harness_guest_sources.py/controls and
                            probe_harness_guest_sources.py/native private diagnostics
                            before creation. Explicit1GiB prepared input/64KiB reads,
                            private held descriptor/full initial and consumed digest,
                            deadline/cancel/stamp/cursor checks; fixed qualified base
                            gzip decode into exact reserved raw bytes, no reencoding.
                            Native large prefixed401MB input and raw base28.5MB full
                            rehash qualify under sampled trusted worker; no VM/provider.
                          Acceptance: typed bounds/private modes/symlink/hardlink/
                            changed bytes/descriptor/cursor/cancel/truncation refuse;
                            both full source checkpoints/raw digest/private readback,
                            retained incomplete output, native measured and all jobs
                            consumed, focused controls/book/live/canonical sync.

                          - [x] **ROOT CAUSE (WHY + WHERE)** — prepared401MB Codex
                            exceeds publisher256MiB cap and needs its own private full
                            input contract; base metadata must retain original fields.
                          - [x] **ADDRESSED (verified)** — private held1GiB source/
                            initial and consumed full pins/deadline/cursor checks;
                            exact bounded raw base copy, no newc reencoding.
                          - [x] **NO REGRESSION** —15new/54 affected controls pass,
                            zero skips; private modes/links/metadata/hash/cursor/cancel/
                            CRC and final-pin failures refuse/retain, actual source/
                            raw parent hashes match, native worker consumed.
                          - [x] **FIX / LOCKSTEP** — canonical
                            docs/decisions/2026-10-04_prepared-inputs-verify-complete-private-passes.md,
                            book/live/task aligned; publisher cap unchanged, generated
                            contents/composite/disk/physical guest remain owned.
                          Tool output: python3 -B scripts/project_env.py python3 -B
                            - → six affected unittest modules → Ran54 tests, OK,
                            rc=0. scripts/probe_harness_guest_sources.py with private
                            ISO/prefix directories → rc=0/sources_qualified=true/
                            stderr0; current judge/fresh raw parent full pin → true.
                            make book → rc=0.
                          Evidence: target/peer_harness_guest_sources_native_first.json,
                            affected_controls_final.log/final_proof.json with same
                            prefix; private guest-sources/0322f839b0d84225aaaa060835e86b34.
                          promotion: canonical input qualification record above.
                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.3`
                          Status: `done` — REASONBRAID-REPAIR-0701.
                          Goal: bound trusted generated bootstrap/control contents and
                            runtime paths/channel configuration before artifact encoding.
                          Finding/root cause: generated rules omit probe/http-bridge.sh,
                            but synthetic inference's nc listener executes that path
                            (probe_harness_guest_inference.py). No composite built;
                            corrected generation policy must bind ninth required file
                            before actual complete assembly/regression.
                          Scope: own harness_guest_program.py/controls and pure bounded
                            probe_harness_guest_program.py diagnostic before creation;
                            move trusted fixed
                            bootstrap/root/channel/HTTP/synthetic script constants
                            from three existing guest probes to a shared program module,
                            preserving original public helpers; add required bridge rule
                            in harness_guest_placement.py/controls. Own canonical R0698
                            follow-up/book/live/task updates. New qualified scripts
                            verify physical directories/proc mounts before untrusted
                            Codex and exit on bootstrap fail, without claiming runtime
                            qualification until .1.3.3. Trusted relative canary/input
                            bytes are file bodies, never interpolated shell commands.
                          Acceptance: exact nine names/modes/IDs/time/body hashes,
                            bounded input/canary/script bodies and immutable program,
                            fixed synthetic-only channel/model/CLI configuration,
                            shared prototype contracts/no arbitrary script overrides,
                            geometry/placement/metadata/public script syntax controls,
                            book/live/canonical sync and jobs consumed; no VM/provider.

                          - [x] **ROOT CAUSE (WHY + WHERE)** — nc invokes missing
                            probe/http-bridge.sh; original eight-entry generated
                            allowlist omitted required dependency, no image yet built.
                          - [x] **ADDRESSED (verified)** — ninth fixed bridge/root
                            metadata and immutable script/input/canary bodies bind;
                            original six shared templates byte-identical, protected
                            physical metadata/proc checks precede untrusted Codex.
                          - [x] **NO REGRESSION** —9new/40 affected controls pass,
                            zero skips; public shell syntax/typed bounds/placement/
                            original child/FIFO/loopback controls consumed. Initial
                            import-in-docstring mistake corrected before controls;
                            native program12850 body bytes/476+13756 plan extents.
                          - [x] **FIX / LOCKSTEP** — canonical
                            docs/decisions/2026-10-04_generated-guest-content-includes-its-http-bridge.md,
                            R0698 follow-up/book/live/task aligned; complete artifacts
                            and actual guest/physical checks remain owned and false.
                          Tool output: python3 -B scripts/project_env.py python3 -B
                            - → six affected unittest modules (local loopback-only
                            escalation) → Ran40 tests, OK, rc=0. Native
                            scripts/probe_harness_guest_program.py with three qualified
                            metadata directories/trusted relative canary → rc=0,
                            stderr0; six original template hashes equal/current
                            program metadata equal; make book → rc=0.
                          Evidence: target/peer_harness_guest_program_native_first.json,
                            original_templates.json/templates_reverified.json,
                            affected_controls_final.log/final_proof.json with same prefix.
                          promotion: canonical fixed content qualification record above.
                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.4`
                          Status: `done` — REASONBRAID-REPAIR-0702.
                          Goal: complete bounded composite/gzip/kernel/drivers/sparse
                            disk, independent full readback/refusal/cancellation retention.
                          Scope: own harness_guest_composite.py, fixed artifact pins,
                            controls and probe_harness_guest_composite.py before creation;
                            finite ignored target/peer_harness_guest_composite diagnostics
                            and private guest-composite outputs. Hold all fixed inputs,
                            preserve base bytes, encode exact generated parents/controls,
                            concatenate eight archives through bounded gzip, verify every
                            consumed pin before footer; copy kernel/drivers and reserve
                            sparse1GiB disk. Independent gzip-wrapper decode/each extent
                            pin/private output rehash; no host archive extraction or VM.
                            Own docs/live/book/canonical qualification updates.
                          Acceptance: exact source/order/body pins/geometry/generated
                            program binding, six output reservations and final checks,
                            no output on invalid upfront contract/source, retained partial
                            bytes on cancellation/late pin/ceiling failures, actual native
                            monitored worker and independent full readback; flags separate
                            from physical guest/image/launch qualification.


                          - [x] **ROOT CAUSE (WHY + WHERE)** — complete protected
                            image/disk assembly still pending after qualified codecs,
                            metadata/content/pins; no full archive materialization.
                          - [x] **ADDRESSED (verified)** — fixed held inputs before
                            output, exact generated bodies/eight archives/checkpoint,
                            bounded gzip/copies/sparse disk; native165604936B output
                            and440099040B decode/all extent/copy/zero proofs agree.
                          - [x] **NO REGRESSION** —13new/79 affected controls pass,
                            zero skips; cancellation/late pin/metadata/ceiling retain
                            partial output before copies. Independent private full
                            readbacks/current CRC-emission judge requalify same native
                            artifacts without worker rerun; all jobs consumed.
                          - [x] **FIX / LOCKSTEP** — canonical
                            docs/decisions/2026-10-04_complete-guest-artifacts-have-independent-byte-proofs.md,
                            live/book/task align; artifacts_qualified aggregate true,
                            physical guest/production/launch remain false and owned.
                          Tool output: python3 -B scripts/project_env.py python3 -B
                            - → seven affected unittest modules → Ran79 tests, OK,
                            rc=0. scripts/probe_harness_guest_composite.py with three
                            metadata/five prepared directories/trusted canary → rc=0,
                            stderr0; worker CPU12.017399666s/current22577680B/554
                            samples/reaped true, original proofs unchanged/current
                            independent CRC equality3879755217; make book → rc=0.
                          Evidence: target/peer_harness_guest_composite_native_first.json,
                            native_final.json/affected_controls_final.log/final_proof.json
                            with same prefix; private guest-composite/0eeedbe5c2c843dba6dc37ad4e621eae.
                          promotion: canonical full artifact qualification record above.

                      - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.5`
                        Status: `done` — DOC-0277 boundary correction/DOC-0278 captured count complete.
                        Goal: correct false REPAIR-0697 wording that equated encoder
                          chosen64KiB chunk policy with global Writer acceptance cap.
                        Reproduction/root cause: harness_prepared_storage.MAX_CHUNK
                          is256KiB; encoder CHUNK is64KiB. Actual65827B compressor
                          result exceeds encoder policy, not storage capacity. Prior
                          record/DEV_NOTES/book incorrectly said Writer would refuse.
                        Impact: false resource-bound explanation; encoder actually
                          splits at64KiB and still satisfies its own stricter policy.
                        Scope: own finite ignored native Writer boundary/re-readback
                          diagnostics and docs corrections before creation/change;
                          no implementation change, source/production flags unchanged.
                        Acceptance: actual global256KiB boundary and65827B positive
                          control, chosen64KiB encoder policy distinguished from API;
                          record/book/live/task sync, focused evidence/book pass,
                          return to placement policy after clean commit.

                        - [x] **ROOT CAUSE (WHY + WHERE)** — prose conflated encoder
                          chosen64KiB policy with shared Writer256KiB API ceiling;
                          source interface read establishes exact discrepancy.
                        - [x] **ADDRESSED (verified)** — native65827/262144 writes
                          accepted,262145 chunk refuses before bytes; derived327971B
                          private readback hashes, record/book/lesson/task corrected.
                        - [x] **NO REGRESSION** — implementation unchanged; prepared
                          storage controls pass and existing gzip qualification retained.
                        - [x] **FIX / LOCKSTEP** — canonical
                          docs/decisions/2026-10-04_encoder-chunk-policy-is-smaller-than-storage-cap.md,
                          live/index/book aligned; actual limits/coverage distinguished.
                        Tool output: finite native Writer boundary invocation →
                          positive65827/262144/negative262145/held rehash PASS, rc=0;
                          python3 -B scripts/project_env.py python3 -B -m unittest
                          discover -s scripts/tests -p 'test_harness_prepared_storage.py'
                          → Ran8 tests, OK, rc=0; make book → rc=0.
                        Evidence: target/peer_harness_writer_cap_native.json,
                          writer_cap_controls.log and writer_cap_book.log in same
                          peer_harness target prefix; private
                          writer-cap/193b53f12cda45e9b05ea68fe80addad.
                        promotion: canonical correction record above.

                        Children: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.5.1`.
                        - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.5.1`
                          Status: `done` — REASONBRAID-DOC-0278.
                          Goal: repair DOC-0277 unsupported twelve-control claim using
                            retained focused summary's actual eight tests.
                          Root cause: count inferred from earlier mixed-suite totals
                            instead of read from completed focused run; current commit
                            finished before interruption, no processes were signalled.
                          Scope: own task/live/record/book/count corrections before
                            edits; no implementation change or invented verification.
                          Acceptance: retained exact command/summary verifies8 tests,
                            correction explicitly supersedes historical12 claim;
                            docs/book/gates pass, resume placement after clean commit.

                          - [x] **ROOT CAUSE (WHY + WHERE)** — unsupported12 inferred
                            from mixed totals; exact focused summary actually8.
                          - [x] **ADDRESSED (verified)** — retained full summary parsed/
                            hashed, captured8 tests/OK supersedes historical12 claim
                            in exact record/task/changelog/book, no tests fabricated.
                          - [x] **NO REGRESSION** — code/native results unchanged;
                            captured rc=0/eight tests used, no redundant rerun.
                          - [x] **FIX / LOCKSTEP** — canonical correction record updated
                            with exact invocation/summary/log SHA; live/index/book pass.
                          Tool output: parse target/peer_harness_writer_cap_controls.log
                            → Ran8 tests in0.028s/OK, SHA c57e833f026773c218c965cc8726b7bfb3b9b889adb427cb6bf285f303c799de;
                            make book → rc=0. Native boundaries remain unchanged.
                          promotion: docs/decisions/2026-10-04_encoder-chunk-policy-is-smaller-than-storage-cap.md.

                  - ID: `PEER-COLLAB.4.3.2.2.2.1.3.2.4`
                    Status: `done` — REASONBRAID-DOC-0274.
                    Goal: due 2026-10-04 daily artifact cleanup supporting PNT,
                      preserve preparation evidence/build caches and resume codec.
                    Scope: startup directive8/standing guarded cleanup procedure
                      SIGNOFF-REPAIR.11.4.3.1.10; own target/cleanup_2026-10-04
                      diagnostic output before creation and docs/ARTIFACT_CLEANUP.md
                      latest record. No foreign repository/cache/submodule write.
                    Acceptance: current stopped/uncited/same-volume cluster guard
                      dry-run/retire/residue, retained-fixture census, Rust bin/log
                      census plus protected preparation evidence preserved. Only
                      100% safe deletion; no cargo clean/manual evidence pruning.
                      Return to .4.3.2.2.2.1.3.2.3.2.2.3 after clean commit.

                    - [x] **ROOT CAUSE (WHY + WHERE)** — daily cleanup becomes
                      due after exact previous cleanup exceeds24h; normal maintenance
                      supporting PNT, no product defect or new scope.
                    - [x] **ADDRESSED (verified)** — current guard finds1 stopped/
                      uncited eligible cluster, separate frozen size/device/citation
                      checks and positive citation control agree. --retire --confirm
                      → residue verified:259 cluster(s) remain,52665224 bytes removed,
                      rc=0; removed set matches manifest and path absent.
                    - [x] **NO REGRESSION** — re-census → retirable:0; kept:259;
                      STRAY:none within depth2 main/worktree bases, rc=0. Fixture
                      census → reducible:0, three cited payload fixtures kept whole.
                      Publisher whole pins and strict APK producer/three datasets
                      rehash unchanged; no code/cache/foreign/submodule writes.
                      Evidence: target/cleanup_2026-10-04/{clusters_before.log,
                      frozen.json,clusters_retire.log,clusters_after.log,
                      fixtures_before.log,bin_log_census.json,residue_and_evidence.json}.
                    - [x] **FIX / LOCKSTEP** — docs/ARTIFACT_CLEANUP.md overwritten
                      latest only, live docs/book/frontier resume conversion; make
                      book → rc=0. Rust-specific bin/log census keeps9112 incremental
                      cache files, no logs in the three named directories. All
                      census jobs consumed; overall categories/gates unchanged.
                    promotion: declined (same standing guards; this is only the dated cleanup disposition).

                - ID: `PEER-COLLAB.4.3.2.2.2.1.3.3`
                  Status: `done` — R0703/0704/0705 bounded native completed/refused/cancelled diagnostics qualify.
                  Goal: qualify bounded prepared images through actual private-disk/
                    named-channel Codex regression, plus refusal/cancel/retention.
                  Acceptance: actual pinned QEMU/HVF guest uses prepared artifacts,
                    finite resource/lifecycle receipts and private storage; host/noNIC/
                    channel controls unchanged, cleanup consumed. No provider/live
                    spend or real-node opt-in claim from image qualification alone.
                  Scheduled DOC-0276 regression: after trusted bootstrap and before
                    untrusted Codex, prove bin/sbin/lib are physical directories
                    (directory positive and symlink negative), exact expected root
                    files/ownership/targets, and etc/mtab resolves to the mounted
                    virtual proc/mounts. Explicit3 kind transitions remain conditional
                    until this actual guest evidence passes; metadata inventory alone
                    cannot close them or qualify launch.

                  Required REPAIR-0701 positives: bin/sbin/lib physical
                    directory and0755 UID/GID0 checks, exact virtual_proc_mount,
                    Codex directory/binary0755 UID/GID1001, all before untrusted
                    CLI; absence of bootstrap_failed/additional_controls_failed.
                  Decomposition: existing prototype captures unbounded console
                    files; preparation-only worker policy has a512MiB ceiling and
                    cannot represent the configured2GiB guest's distinct host guard.
                    Own fixed trusted diagnostic policy without changing preparation
                    admission or claiming production lifecycle/hard bounds.
                  Children: .1 bounded fixed diagnostic VM runner/public descriptor
                    interface/control qualification, .2 actual complete-artifact
                    physical/named-channel Codex/host-canary/refusal/cancel regression.

                  - ID: `PEER-COLLAB.4.3.2.2.2.1.3.3.1`
                    Status: `done` — REASONBRAID-REPAIR-0703.
                    Goal: bound fixed trusted QEMU diagnostic logs/resources and
                      descriptor inheritance with explicit cleanup receipts.
                    Scope: own harness_guest_vm.py/controls,
                      probe_harness_guest_vm.py and finite native runner
                      diagnostics before creation; shared private monitored worker
                      engine admission/descriptor seam, preserving all public
                      preparation wrappers/limits. Fixed QEMU11.1.1/HVF1CPU/2GiB,
                      noNIC/share/monitor/agent/semihosting; finite sampled direct
                      CPU30s/current3GiB/wall45s/log64KiB guard, no hard/tree claim.
                      Public fdset image contract plus kernel/initrd inherited FD
                      compatibility must be measured, never inferred from source.
                      Own relative live/book/canonical updates before edits.
                    Acceptance: strict fixed typed arguments/limits/profile/private
                      working storage; only explicit kernel/initrd/driver/disk FDs,
                      bounded logs/cancel/refusals/cleanup/final metrics receipts;
                      preparation limits/signatures/controls unchanged. Synthetic
                      child/actual public runtime fixtures consumed; actual full
                      guest/Codex proof remains .2, production/launch false.
                    Owned native finding: first paused QEMU refuses disk fdset with
                      "Failed to find file descriptor with matching flags=0x0",
                      stderr130B/exit1/reaped true; only RDWR disk FD was supplied.
                      Published fdset example supplies RDWR and RDONLY descriptors
                      for one image. Root cause measured public access-mode contract;
                      current blocker repaired now with two same-inode disk access
                      modes (five inherited image FDs), no directory inheritance.
                      Evidence: target/peer_harness_guest_vm_native_first.json,
                      private guest-vm-startup/7ab8f7a2222145f1a6e08c352484a51c/vm.stderr.
                      Public reference: https://www.qemu.org/docs/master/system/invocation.html.
                    Second native control: five-FD paused child stays until two-
                      second cancellation, exits0 gracefully/confirmed groups/reaped;
                      original judge wrongly required negative cancellation exit.
                      Repair judge to accept0/TERM/KILL only with cancelled outcome
                      and confirmed cleanup; cancelled final CPU remains unknown,
                      never inferred from exit0. Same retained native receipt can
                      be rejudged; no repeated VM needed for that predicate change.


                    - [x] **ROOT CAUSE (WHY + WHERE)** — legacy console capture
                      lacks VM-bound receipts; preparation ceiling insufficient for
                      configured guest policy. Native public disk fdset needs both
                      access modes; cancellation judge wrongly assumes negative exit.
                    - [x] **ADDRESSED (verified)** — fixed VM guards/logs/separate
                      disk/five-FD contract and private shared engine seam, same-inode
                      disk pair; paused native cancelled2s/graceful0/reaped/signals
                      and full immutable pins/current qualification agree.
                    - [x] **NO REGRESSION** —9new/65 affected controls pass/zero
                      skips, preparation signatures/bounds unchanged; retained first
                      native refusal and misspelled-module log, corrected current
                      judge without third VM. Cancelled final CPU stays unknown.
                    - [x] **FIX / LOCKSTEP** — canonical
                      docs/decisions/2026-10-04_qemu-disk-fdsets-need-both-access-modes.md,
                      live/book/task align; actual guest/Codex/production/launch
                      still false and owned in .2. All jobs consumed.
                    Tool output: python3 -B scripts/project_env.py python3 -B -
                      → seven affected unittest modules → Ran65 tests/OK/rc=0.
                      scripts/probe_harness_guest_vm.py with qualified artifact
                      directory → first fdset refusal/second paused lifecycle;
                      current judge/fresh pins → true; CPU0.029294166s/current
                      33948392B/91 samples/cancelled/graceful0/reaped/groups true.
                      make book → rc=0.
                    Evidence: target/peer_harness_guest_vm_native_first.json,
                      native_second.json/native_final.json/affected_controls_final.log/
                      final_proof.json with same prefix; qualification-v2 record above.
                    promotion: canonical public fdset/runner qualification record.

                  - ID: `PEER-COLLAB.4.3.2.2.2.1.3.3.2`
                    Status: `done` — R0704 complete physical/inference and R0705 active cancel/pre-child refusal done.
                    Goal: actual complete prepared-artifact guest regression,
                      physical prerequisites/named channel/Codex and retained
                      refusal/cancellation/private-canary/cleanup proof.
                    Children: .1 complete positive/same-guest inference refusals/
                      physical metadata/host-canary proof; .2 active guest startup
                      refusal/cancellation and retained evidence/cleanup controls.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.3.2.1`
                      Status: `done` — REPAIR-0704
                      Goal: run actual unpaused fixed prepared-image guest through
                        physical prerequisites and synthetic named-channel Codex.
                      Scope: own probe_harness_prepared_guest.py/controls, finite
                        target/peer_harness_prepared_guest diagnostics and private
                        guest-regression work before creation; required fixed Program
                        canary path creation with exclusive private host-positive
                        read/hash, bounded private synthetic ownership record for
                        crash/retry recovery, never overwrite operator state. Reuse bounded VM
                        images/runner and fixed synthetic broker/loopback fixtures;
                        prove canary/environment/host endpoints positive outside and
                        inaccessible inside guest, actual1call+403 refusals/CLI config
                        negatives, all protected physical/mode/proc/Codex checks
                        before untrusted CLI. Own any reproduced blocker repair,
                        live/book/canonical updates. No live provider credentials.
                      Acceptance: full guest0/completed/final direct CPU/input
                        bytes reverified/all cleanup consumed; exact positive and
                        negative observations, one synthetic POST/3 host receipts,
                        no credential/canary in guest output/provider input; actual
                        image runtime qualification separate from production/node/
                        launch/spend. Active cancellation stays in .2.
                      Owned native blocker: first unpaused guest has no console,
                        no synthetic calls, sampled CPU30.01346225s guard/reaped/
                        confirmed groups, sources unchanged; paused -S qualification
                        did not prove kernel/initrd filename semantics. Own bounded
                        public OS descriptor-path census and fixed VM input transport
                        repair/controls before edits; no QEMU implementation read or
                        raised guard. Evidence: target/peer_harness_prepared_guest_native_first.json,
                        private guest-regression/5be24a3fc02745dd9615bde78a54649e.
                      Public OS census: /dev/fd names have correct regular size,
                        so zero-size hypothesis falsified. Opens alias the same
                        cursor: seeking a duplicated kernel FD to EOF leaves a new
                        /dev/fd open reading0B; regular pathname opens at0/read16B.
                        Own fixed private regular-file kernel/initrd contrast,
                        held/named metadata/full post-byte checks and3 inherited
                        driver/disk FDs; no automatic weaker profile or raised guard.
                        Exact QEMU internal sequence is uninspected; require actual
                        same-byte boot contrast before claiming root cause fixed.
                        Also own superseding R0703 paused-policy record/book/helper
                        controls when current boot transport changes.
                      Retained second unpaused run reaches all8 physical checks,
                        one synthetic POST and200/403/403. only_private_disk=false
                        is required for the read-only driver disk/expected_disks=true,
                        not a defect. Own shared codex_events serial CRLF parsing
                        repair and falsification controls before mutation; first
                        retained serial events were missed by LF-only sentinels.

                      - [x] **ROOT CAUSE (WHY + WHERE)** — paused startup did
                        not verify Linux filename loader; public Darwin descriptor
                        paths share cursor, correct-size hypothesis verified.
                        Raw serial CRLF missed LF-only host JSON sentinels.
                      - [x] **ADDRESSED (verified)** — same pins/private regular
                        names/3 inherited driver-disk FDs boots unchanged guards;
                        all8 physical checks and one synthetic Codex POST/200+403+403,
                        host-positive canary/config negatives/current judge pass.
                      - [x] **NO REGRESSION** —5new/73 Python controls/zero skips
                        through project_env.py, VM name replacement/source proof,
                        CRLF+strict refusals/lifecycle/broker/legacy guest pass;
                        fresh full3 pins and original1GiB zero disk agree.
                      - [x] **FIX / LOCKSTEP** — canonical independent-file-opens
                        record/live/book/task/R0703 follow-up aligned; complete0/
                        final CPU/3977B stdout/groups/threads/FDs consumed. Production/
                        node/launch/spend false; active cancel/refusal next in .2.
                      Tool output: python3 -B scripts/project_env.py python3 -B -
                        →10 unittest modules → Ran73 tests/OK/rc=0.
                        scripts/probe_harness_prepared_guest.py → first guarded0
                        (unqualified), second completed0; shared parser/current
                        judge/fresh private readback →true. CPU1.801426s/current
                        2085439888B/100 samples/elapsed2.129813792s; make book →rc=0.
                      Evidence: target/peer_harness_prepared_guest_native_first.json,
                        native_second.json/native_final.json/fd_census.json/
                        fd_cursor_census.json/affected_controls_final.log/
                        final_proof.json with same prefix; private current
                        qualification-v3.json and exact pins in canonical record.
                      promotion: docs/decisions/2026-10-04_prepared-guest-boot-needs-independent-file-opens.md.

                    - ID: `PEER-COLLAB.4.3.2.2.2.1.3.3.2.2`
                      Status: `done` — REPAIR-0705
                      Goal: actual active-guest refusal/cancellation and retained
                        bounded partial evidence, groups/threads/FD cleanup proof.
                      Scope: own fixed cancel-at-provider mode in prepared_guest
                        probe and typed finite synthetic provider response gate,
                        new probe_harness_guest_lifecycle.py/controls and finite
                        target/peer_harness_guest_lifecycle diagnostics/private
                        guest-lifecycle work before mutation/creation. Current
                        native installed executable/qualified artifacts exercise
                        missing/wrong-mode channel and pre-cancelled admission
                        refusal before child; one unpaused actual guest reaches
                        provider POST with response withheld, then cancelled.
                        No arbitrary program/policy/runtime overrides or real key.
                      Acceptance: arrival precedes cancellation/response release;
                        active physical/named-channel positives and bounded partial
                        console; no completed turn/guest success; charged admitted
                        call retained, no retry/response on cancellation; host/canary
                        positives/pins/source disk unchanged. Confirmed groups/reap,
                        all VM/curl/server/observer/channel threads/FDs consumed,
                        sampled final CPU/peak/tree unknown honestly. Native startup
                        refusals state pre-child scope, never actual guest execution.
                        Close remaining diagnostic parent only after current judge/
                        focused Python controls/live/book/canonical proof agree.
                      Owned control correction: first direct transport test passed
                        RBINF1 channel framing into Broker.handle's strict JSON
                        boundary; correctly refused before provider arrival. Native
                        guest case passes. Strip only the known fixture frame header
                        for this direct-API control and retain both failed logs.
                      - [x] **ROOT CAUSE (WHY + WHERE)** — paused cancellation
                        cannot verify active admitted inference; own fixed finite
                        provider gate/observer and current pre-child refusal cases.
                      - [x] **ADDRESSED (verified)** — actual unpaused8 physical/
                        named-channel positives reach recorded POST before cancel,
                        response withheld/not expired, one charged call/refusal,
                        no response/completed turn; three native pre-VM refusals.
                      - [x] **NO REGRESSION** —5new/78 Python controls/zero skips
                        through project_env.py →Ran78/OK/rc=0; gate/observer/actual
                        delayed transfer/false judge and legacy controls pass.
                        Retained failed direct-API framed fixture/corrected JSON;
                        current native judge/fresh3 pins/original1GiB zero disk pass.
                      - [x] **FIX / LOCKSTEP** — canonical active-cancellation
                        record/live/book/task align, local diagnostic parents done;
                        2848B partial/current CPU1.708766583s/84 samples, final CPU/
                        peak/tree unknown, groups/reap/threads/FDs consumed. No
                        production/node/launch/spend promotion; TLS/auth/input next.
                      Tool output: python3 -B scripts/project_env.py python3 -B -
                        →11 affected unittest modules →Ran78/OK/rc=0;
                        scripts/probe_harness_guest_lifecycle.py →native current
                        judge true/three pre-child refusals/one active cancelled0,
                        elapsed1.842639333s/current1985562904B/input reverified.
                        make book →rc=0. All jobs consumed.
                      Evidence: target/peer_harness_guest_lifecycle_native_first.json,
                        native_final.json/controls_first.log/affected_controls_first.log/
                        affected_controls_final.log/final_proof.json with same prefix;
                        lifecycle-qualification-v2.json exact SHA in canonical record.
                      promotion: docs/decisions/2026-10-04_active-guest-cancellation-retains-the-admitted-call.md.

            - ID: `PEER-COLLAB.4.3.2.2.2.2`
              Status: `done` — REPAIR-0714 (local fixture acceptance; no production authority)
              Goal: qualify fixed production endpoint/model, local credential
                reference and typed inference input boundary outside the guest.
              Acceptance: operator-only TLS destination/auth, just-in-time
                host credential, no argv/guest/subscription-login relay; strict
                text/function input rejects provider-side URL/remote-tool fetch
                paths. Actual fixtures/trust/redirect/reflection refusals, real
                credential access remains explicit rather than invented.
              Children: .1 strict nested provider text/function input; .2 protected
                operator TLS endpoint/model/credential reference; .3 actual finite
                TLS/trust/redirect/reflection/credential fixture qualification.

              - ID: `PEER-COLLAB.4.3.2.2.2.2.1`
                Status: `done` — REPAIR-0706
                Goal: qualify strict bounded nested text/local-function input
                  before any credential-bearing production transport.
                Scope: own tools-first census/finite target/peer_harness_provider_input
                  diagnostics and new harness_provider_input.py/controls, shared
                  synthetic broker integration/public contract/book/live records
                  before any mutations. Current safe_body checks input only list;
                  reproduce nested URL/file/image/remote-tool acceptance with
                  zero HTTP/credentials, root and repair rather than promote it.
                  Preserve actual captured Codex request and plain literal URL text
                  while refusing unsupported fetch-bearing item/content types,
                  unknown nested keys/function schema references/depth/size.
                  Official provider API is a public contract, never submodule internals.
                Acceptance: bounded strict typed JSON text/local-function subset,
                  finite recursion/nodes/text and top-level structure, actual
                  captured Codex positive plus nested retrieval/remote tool/schema
                  references/malformed/deep/oversize negatives before transport;
                  focused broker/guest Python controls/native pure census agree.
                  No live provider/key/endpoint selection or launcher authority.
                Verification scope extension before creation: one fresh actual
                  fixed prepared guest through the stricter shared broker, synthetic
                  provider only, finite target/peer_harness_provider_input native
                  receipt/log/private guest-regression work; proves current CLI
                  request still passes and no production authority is promoted.

                - [x] **ROOT CAUSE (WHY + WHERE)** — safe_body accepted any
                  input list; pure native census accepts image_url/file_url/mcp_call
                  with zero HTTP/credential reads. Official API documents URL inputs.
                - [x] **ADDRESSED (verified)** — strict bounded nested text/local-
                  function/reasoning subset and schema/reference refusal before
                  credential check/call charge/transport; three negatives now refuse,
                  literal URL text and two29389B actual Codex requests stay exact.
                - [x] **NO REGRESSION** —7new/85 Python controls/zero skips via
                  project_env.py →Ran85/OK/rc=0; before-_transfer false charge and
                  schemas/structure/UTF-8/malformed refs plus legacy broker/TLS/
                  guest/lifecycle pass. Fresh actual prepared guest/current judge
                  →true/one synthetic POST/200+403+403/full source pins/cleanup.
                - [x] **FIX / LOCKSTEP** — canonical provider-fetch-input record/
                  live/book/task align, make book →rc=0, all jobs consumed; no
                  production/node/spend/launch claim, protected auth/TLS next.
                Tool output: project_env.py Python →12 affected unittest modules
                  →Ran85/OK/rc=0; native pure census first/final plus byte proof,
                  scripts/probe_harness_prepared_guest.py →completed0/final CPU/
                  3977B complete stdout/all8 physical/one synthetic call/current judge
                  true, CPU1.7505025s/current2088667512B/93 samples/elapsed1.994608917s.
                Evidence: target/peer_harness_provider_input_census_first.json,
                  census_final.json/affected_controls_first.log/
                  affected_controls_final.log/native_first.json/final_proof.json
                  with same prefix; immutable actual receipt/exact SHAs in record.
                promotion: docs/decisions/2026-10-04_provider-fetch-inputs-refuse-before-dispatch.md.

              - ID: `PEER-COLLAB.4.3.2.2.2.2.2`
                Status: `done` — REPAIR-0707/0708
                Goal: qualify protected operator-only TLS endpoint/model and
                  just-in-time host credential reference before transport.
                Children: .1 protected fixed endpoint/model/reference snapshot,
                  .2 just-in-time bounded credential lease and redacted lifecycle.

                - ID: `PEER-COLLAB.4.3.2.2.2.2.2.1`
                  Status: `done` — REPAIR-0707
                  Goal: qualify protected operator TLS/model/credential-reference
                    snapshot with no credential read or transport start.
                  Scope: own harness_provider_profile.py/controls and finite
                    target/peer_harness_provider_profile native fixture/diagnostics
                    before creation, canonical/live/book updates. Protected bounded
                    JSON file on repository volume, exact fixed profile/TLS1.3/
                    system-trust intent, canonical HTTPS DNS destination/443/Responses
                    route, selected bounded model, versioned local credential file
                    reference and disjoint attempts path. Validate host-only snapshot
                    and held/named metadata/root binding; never amend operator files,
                    select an actual provider/model, read a key, start VM/HTTP or claim
                    transport from configuration. Missing referenced key is allowed
                    at this no-read stage and refuses only when lease is requested.
                  Acceptance: duplicate/unknown/nonfinite/type/path/URL/host/trust/
                    reference/changed-name/changed-metadata/private ACL/refusal
                    controls; actual native private snapshot and replaced-file
                    contrast with zero credential reads/provider/VM starts. OS
                    trust store remains necessary read-only dependency, no project
                    output off-volume. Focused Python/live/book/current proofs.
                  Commit support ownership before mutation: ledger gate reports
                    DEV_NOTES headroom934B below p90 next-entry1127B, threshold76000.
                    Own standing derived/lossless dev-notes rotation in this leaf's
                    lockstep workflow, retain plan/apply/verification diagnostics in
                    target/peer_harness_provider_profile; no threshold change or
                    dirty-tree task pivot. Retired entries must match frozen HEAD
                    fa832aa9f5dd5091d55c229213a53b9c50757ff2 predecessor exactly.
                  Rotation result: standing instrument twenty-eighth DEV_NOTES
                    rotation retires18/keeps97 to64292B/headroom11708B, derived
                    p90 target11270B. Independent Git show/cat-file SHA matches
                    74109B predecessor; all96 retained predecessor bodies exact,
                    18 retired body hashes retained, only fresh R0707 entry added.
                    Gate now passes; source blob/SHA/retrieval notice preserves history.
                  Owned grammar finding: native pure census accepts127.1 and
                    0x7f.1 as two DNS labels; public OS inet_aton expands both to
                    127.0.0.1. Canonical ip_address rejects those abbreviations,
                    so prior exclusion insufficient. Require alphabetic first
                    character of DNS final label, covering numeric/hex legacy
                    address forms; preserve normal/IDNA ASCII DNS names. No DNS
                    resolution or HTTP in census; finite retained controls/proof.

                  - [x] **ROOT CAUSE (WHY + WHERE)** — runtime profile does
                    not define protected provider policy/reference; TLS/key intent
                    separate from transport. Native inet_aton expands accepted
                    abbreviated numeric DNS grammar127.1/0x7f.1 to loopback.
                  - [x] **ADDRESSED (verified)** — held private4096B snapshot/
                    canonical HTTPS/TLS/model/versioned reference, alphabetic
                    final-label initial fixes numeric forms; actual481B absent-key
                    profile/same-byte inode refusal/current CLI/redacted failure pass.
                  - [x] **NO REGRESSION** —8new/30 Python controls/zero skips
                    via project_env.py →Ran30/OK/rc=0; strict JSON/URL/path/types/
                    private ACL/named parents/replacement/all FD failure cleanup
                    and existing profile/input/store controls pass; native current
                    receipt/private readback/CLI consumed, credential reads0/HTTP0/VM0.
                  - [x] **FIX / LOCKSTEP** — canonical configuration-intent
                    record/live/book/task align, make book →rc=0. No endpoint/model
                    selected or key created; intent never certifies transport/
                    production/node/spend/launch, JIT lease/TLS owners next.
                  Tool output: project_env.py Python →four affected unittest
                    modules →Ran30/OK/rc=0; native actual profile fixture/current
                    parent readback/CLI →true/reads0/provider0/VM0, all jobs consumed.
                  Evidence: target/peer_harness_provider_profile_native_first.json,
                    numeric_host_first.json/affected_controls_final.log/
                    final_proof.json with same prefix; native private receipt
                    71bd937ade8540848e7d02bee44f6405/current-proof.json exact pins in record.
                  promotion: docs/decisions/2026-10-04_provider-configuration-intent-does-not-read-a-key.md.

                - ID: `PEER-COLLAB.4.3.2.2.2.2.2.2`
                  Status: `done` — REPAIR-0708
                  Goal: resolve a bounded versioned protected credential lease
                    only at authorized dispatch, redact diagnostics and retain
                    checked held identity until host transport consumes it.
                  Scope: own harness_provider_credentials.py/controls and finite
                    target/peer_harness_provider_credentials private synthetic
                    fixtures/diagnostics before creation, canonical/live/book sync.
                    Validate exact typed broker frame/model/ceiling before any key
                    file opens, bind protected profile identity, finite deadline/
                    cancellation; then read bounded private API-key JSON/version,
                    hold/named metadata through host-only stdin config handoff.
                    Credential never argv/env/receipt/repr/error or emitted
                    fingerprint; reject
                    changed/missing/unsafe/inline/subscription inputs, close leases
                    without editing operator files or claiming memory zeroization.
                    Only synthetic keys in owned native fixtures; no real key read,
                    provider/network/VM starts. Valid input is not budget authority:
                    trusted caller's dispatch authorization/reservation/revocation
                    belongs to .3/.4 before production integration; no bool grant.
                  Acceptance: malformed input/wrong model/pre-cancel/deadline refuse
                    before key access; strict version/type/shape/mode/ACL/size/byte
                    validation and replaced key/parent/profile/name refusal; fixed
                    redacted diagnostics/receipt and explicit closed identity/no
                    zeroization claim. Native synthetic private lease/held cursor/
                    stdin-only config/no public credential bytes, all jobs consumed,
                    focused Python/current proof/book; actual TLS remains next.

                  - [x] **ROOT CAUSE (WHY + WHERE)** — protected profile's
                    reference does not bind resolved key/input/lifecycle identity;
                    configuration intent alone cannot authorize dispatch or spend.
                  - [x] **ADDRESSED (verified)** — exact typed input/deadline/
                    cancel before private bounded versioned key open, checked held
                    identity/stdin-only handoff/redacted receipt/error/closed FD;
                    actual synthetic replacement/cursor/one reaped child/current
                    private readback pass, no zeroization or API validity claim.
                  - [x] **NO REGRESSION** —9new/39 affected Python controls
                    via project_env.py →Ran39/OK/rc=0/zero skips; private ACL/input/
                    model/version/mutation/reflection/profile/key/parent/cancel/
                    deadline/error cleanup all pass, native jobs/FDs consumed.
                  - [x] **FIX / LOCKSTEP** — canonical record/live/book/task
                    align, make book →rc=0; valid input not spend/dispatch authority,
                    calls0/VM0/authorization/transport/launch false; TLS owner next.
                  Tool output: project_env.py Python →five affected unittest
                    modules →Ran39/OK/rc=0; actual private fixture/fresh readback
                    →identity/stdin/redaction/closed true/provider0/VM0, consumed.
                  Evidence: target/peer_harness_provider_credentials_native_first.json,
                    affected_controls_final.log/final_proof.json with same prefix;
                    native bbb0b0d71cb54a458a78cbe5a56c1f37/current-proof.json,
                    exact receipt/config/log SHAs in promoted record, no key hash.
                  promotion: docs/decisions/2026-10-04_credential-lease-holds-identity-without-granting-spend.md.

              - ID: `PEER-COLLAB.4.3.2.2.2.2.3`
                Status: `done` — REPAIR-0714 (local fixture acceptance; no production authority)
                Goal: qualify finite actual host TLS/trust/redirect/reflection/
                  credential transport fixtures; no live call without admitted spend.
                Children: .1 measured installed public curl TLS/trust/name/redirect
                  contract with no API key; .2 bounded protected credential-bearing
                  host transport/reflection/lifecycle integration. Fixture CA/routing
                  are explicit test-only mechanisms, never production system trust.

                - ID: `PEER-COLLAB.4.3.2.2.2.2.3.1`
                  Status: `done` — REPAIR-0709
                  Goal: verify installed fixed public curl actual TLS1.3, lower-
                    version/trust/name/redirect refusal with no API key or live call.
                  Scope: own new probe_harness_provider_tls.py and focused controls,
                    finite target/peer_harness_provider_tls diagnostics and private
                    provider-tls UUID fixtures before creation. Read only public
                    OS curl/OpenSSL/toolchain/manuals; generate bounded synthetic
                    certificate/key/config/request files on this volume. Fixed
                    noncredentialed POST/no guest endpoint/arguments; exact .invalid
                    DNS name mapped by curl public connect-to only to127.0.0.1's
                    owned ephemeral fixture. Monitored trusted-direct-process
                    CPU/footprint/wall/output guards and consumed group/FD/thread
                    cleanup; fixed TLS1.3 minimum/max and HTTPS/HTTP1.1, proxy/retry
                    disabled, no redirects. No general production transport,
                    provider credentials/VM/network beyond loopback or status grant.
                  Owned native CLI defect: installed curl8.7.1 rejects compact
                    --proxy= option (exit2/stdout0), before TLS/HTTP. First fixture
                    generation/curl children are reaped/groups consumed; metadata
                    correctly refuses absent write-out. Retain exact98B public
                    diagnostic/process receipts and repair to documented separate
                    option values, use noproxy wildcard with proxy-free environment,
                    combined monitored output cap instead of redundant max-filesize
                    to preserve32 argument admission. No API key or HTTP observed.
                  Owned foundational runtime finding and corrected attribution:
                    OS curl8.7.1 unselected default is LibreSSL3.3.6, not inferred
                    SecureTransport. Exact public8-case backend/flag matrix shows
                    LibreSSL --tlsv1.3 minimum returns4 before HTTP, while dropping
                    that flag negotiatesTLS1.3 successfully; positive negotiation
                    alone does not enforce minimum. SecureTransport alternatives
                    return35. Preserve erroneous attribution/correction in canonical
                    record; never weaken required minimum to obtain a positive.
                    Existing PATH curl8.22.0/OpenSSL3.6.4 arm64 is available through
                    public version only. Own distinct held provider-curl role in
                    harness_runtime_dependencies.py plus controls before edits;
                    old OS curl/runtime contract unchanged. This leaf measures
                    that read-only installed role with exact version/backend and
                    actual lower-version/trust/name controls, retains OS failure.
                    No installation/cache/build/source/submodule inspection or
                    toolchain writes. External binary/libs/system CA are necessary
                    read-only OS/toolchain inputs; all fixtures stay on repo volume.
                  Owned fixture disconnect defect: native fourth/final positives
                    qualify but retained fourth.stderr4120B contains two raw
                    ConnectionResetError traces when trust/name-refused clients
                    close before HTTP. Handler request-line read lets expected
                    closure escape to default socketserver logger. Catch only
                    expected disconnect classes and count them; unexpected handler
                    errors must remain counted/unqualified with coarse output,
                    not silently hidden. Add boundary control and re-run native
                    with stderr retained, require no unknown handler errors.
                  Acceptance: actual matching cert/explicit fixture CA TLS1.3/POST
                    observed by server, system trust rejects synthetic self-signed
                    CA with zero HTTP requests, wrong host and TLS1.2-only server
                    refuse before HTTP,302 observed once/no redirected action.
                    Bounded typed metadata/current private readback, negative
                    qualification predicates and Python/book/live/commit workflow.
                    System trust positive/live dispatch remains unqualified; native
                    diagnostic must never convert fixture trust into production.

                  Commit support ownership before mutation: ledger check reports
                    CHANGELOG headroom630B below p90 next-entry1018B at unchanged
                    96000B threshold. Own standing derived/lossless changelog
                    rotation within this completed leaf's lockstep workflow, retain
                    plan/apply/independent Git frozen proof under owned TLS prefix.
                    No threshold change or dirty-tree pivot; predecessor is HEAD
                    ba2b52ef81f73b30775739894f42ce64c9d9ca56, kept predecessor
                    bodies must remain exact and retired records reachable.
                  Rotation result: seventy-third changelog rotation retires16/
                    keeps120 to85546B/headroom10454B versus derived10180B target.
                    Frozen predecessor94849B/1139lines/135records exact Git show/
                    cat-file bytes/blob/SHA; all119 retained predecessor bodies
                    match excluding blank separators,16 retired body hashes saved,
                    only fresh R0709 added, prior rotation chain retrievable. Gate
                    passes; exact frozen pins in canonical record/owned proof.
                  - [x] **ROOT CAUSE (WHY + WHERE)** — OS curl minimum flag
                    unsupported despite actualTLS1.3 negotiation; no-minimum same
                    binary permitsTLS1.2. Native CLI compact-option error and
                    expected refused-client reset traceback rooted at public/handler
                    boundaries, premature SecureTransport attribution corrected.
                  - [x] **ADDRESSED (verified)** — distinct installed8.22.0/
                    OpenSSL3.6.4 held provider role, actual strictTLS1.3/fixture CA/
                    system trust60/name60/lower-version35/302-no-follow pass;
                    documented separate values and counted disconnect/error boundary.
                  - [x] **NO REGRESSION** —11new/59 affected Python controls
                    via project_env.py →Ran59/OK/rc=0/zero skips, exact guard/type/
                    backend/cleanup/metadata/unknown handler negative predicates;
                    native nine public children/pipes/all threads consumed, current
                    private source/receipt/guard proof match, final stderr0.
                  - [x] **FIX / LOCKSTEP** — canonical record/live/book/task
                    align, make book →rc=0; two synthetic HTTP POSTs/no API key/
                    external provider/VM, system trust positive/production/launch
                    false. Protected credential transport .3.2 remains next.
                  Tool output: project_env.py Python →seven affected unittest
                    modules →Ran59/OK/rc=0; native fixed public TLS/current private
                    proof →qualified true/nine children reaped/threads consumed,
                    source116B request/public1135B certificate/11233B receipt exact.
                  Evidence: target/peer_harness_provider_tls_native_final_v2.json,
                    native_final_v2.stderr0/backend_matrix.json/lower_version_contrast.json/
                    affected_controls_final_v3.log/final_proof_v2.json same prefix;
                    native d6b0ae3824904895a271c0d1bfc6319a/current-proof-v2.json.
                  promotion: docs/decisions/2026-10-04_curl-tls-negotiation-does-not-prove-a-minimum.md.

                - ID: `PEER-COLLAB.4.3.2.2.2.2.3.2`
                  Status: `done` — REPAIR-0714 (local fixture acceptance; no production authority)
                  Goal: implement bounded host-only protected credential transport
                    and qualify raw/escaped reflection, timeout/cancel/oversize/
                    redirect/status/type/identity/cleanup fixtures; no spend grant.
                  Children: .1 checked anonymous credential stdin ownership/private
                    monitored engine seam; .2 fixed bounded credential-bearing TLS
                    fixture/response/reflection/cancellation integration, production
                    dispatch remains blocked until actual spend authority integration.

                  - ID: `PEER-COLLAB.4.3.2.2.2.2.3.2.1`
                    Status: `done` — REPAIR-0710
                    Goal: qualify checked anonymous credential stdin ownership
                      with the existing monitored trusted direct-process lifecycle.
                    Scope: own harness_provider_stdin.py/controls and private
                      harness_monitored_worker._run stdin-source seam/controls before
                      mutations; no new arbitrary public command API. Exact held
                      CredentialLease resolves a bounded Authorization config into
                      an anonymous close-on-exec pipe, write/close writer before
                      child, bind read-only FIFO identity, check profile/key/deadline/
                      cancel before standard stdin inheritance. No credential file,
                      argv/env/stdout/stderr/receipt/repr/hash; close all pipes and
                      held key after monitored child/group cleanup. Engine refuses
                      wrong source, source+asset, mismatched cancellation or worker
                      deadline beyond key lease before Popen. Public preparation
                      wrappers/VM descriptor policy unchanged. Only fixed local
                      synthetic stdin consumer/native private fixtures, finite
                      target/peer_harness_provider_stdin diagnostics, no real key,
                      HTTP/provider/VM/production dispatch or memory-erasure claim.
                    Verification extension before mutation: own repeatable
                      probe_harness_provider_stdin.py and native qualification
                      predicate controls within this same leaf. First inline
                      native consumer fails its assertion after a consumed child;
                      pure compile reproduces quoted regex newline as unterminated
                      string literal. Use fixed raw source, compile before key
                      creation/child launch, retain first failure rather than count
                      it as handoff evidence. Broad first invocation's nonexistent
                      test_harness_monitored_file_worker produces1 load error; correct
                      real module test_harness_monitored_file, final55 controls pass.
                    Owned predicate defect: pure mutation of current positive
                      receipt sets header_valid=1; dict equality treats integer1
                      as True and admits forged typed Boolean claim. Require exact
                      bool/key schema and primitive closed/held receipt/refusal/
                      resource fields; retain no-child reproduction and negative
                      controls before final proof. Actual native helper emitted
                      true Boolean and remains separate positive evidence.
                    Acceptance: actual stdin-only/read-only/no held key FD inherited
                      monitored positive with reaped child/groups/complete bounded
                      output; wrong/closed/replaced/expired/cancel/source/long-worker
                      admission opens no child, constructor/launch/error cleanup
                      controls. Native source/pipe/private byte proof, focused Python
                      and book/live/commit workflow; TLS integration .2 next.


                    - [x] **ROOT CAUSE (WHY + WHERE)** — key lease/stdin
                      consumer lacks shared monitored pipe ownership; PIPE_BUF512
                      cannot justify atomic header prefill, embedded newline source
                      fails compile and dict equality admits integer1 as bool.
                    - [x] **ADDRESSED (verified)** — nonblocking bounded owned
                      pipe/exact source and lifecycle seam, compile raw fixed source,
                      exact bool/schema/guard predicates; actual76B stdin/no key FD/
                      one child/four no-child refusals/current private readback pass.
                    - [x] **NO REGRESSION** —9new/57 affected Python controls
                      via project_env.py →Ran57/OK/rc=0/zero skips, final focused9
                      also pass. Existing monitored/file/credential/profile/store/
                      prepared guest controls pass; native child/groups/pipes/FDs
                      consumed, source unchanged/no header file/stderr0.
                    - [x] **FIX / LOCKSTEP** — canonical record/live/book/task
                      align, make book →rc=0; native primitive only/no HTTP/VM/
                      provider/spend/launch/zeroization claim, raw output filtering
                      and fixed credential TLS fixtures remain next owner.
                    Tool output: project_env.py Python →seven affected unittest
                      modules →Ran57/OK/rc=0; native repeatable fixed consumer/current
                      predicate/private readback →true/completed0/finalCPU/
                      reaped+groups/one child/four pre-child refusals/stderr0.
                    Evidence: target/peer_harness_provider_stdin_native_second.json,
                      compile_first.json/predicate_first.json/pipe_census.json/
                      affected_controls_final_v2.log/final_proof.json same prefix;
                      efffe7cd21e54be9a70af6b5b3c7517d/current-proof.json exact pins.
                    promotion: docs/decisions/2026-10-04_credential-stdin-is-an-owned-anonymous-pipe.md.

                  - ID: `PEER-COLLAB.4.3.2.2.2.2.3.2.2`
                    Status: `done` — REPAIR-0714 (local fixture acceptance; no production authority)
                    Goal: qualify fixed bounded protected credential-bearing TLS
                      fixture dispatch and response/reflection/cancel/size/type/status/
                      trust/redirect/identity/cleanup before production integration.
                    Children: .1 bounded typed private response/reflection filter;
                      .2 held request/CA/credential stdin/fixed TLS dispatch fixtures;
                      .3 adverse response/lifecycle/identity controls and consumed
                      cleanup. No production dispatch until spend/journal integration.

                    - ID: `PEER-COLLAB.4.3.2.2.2.2.3.2.2.1`
                      Status: `done` — REPAIR-0711
                      Goal: admit bounded strict SSE response bytes privately only
                        after complete trusted child/TLS/status/type evidence and
                        raw/JSON-escaped credential reflection refusal.
                      Scope: own harness_provider_response.py/controls and finite
                        target/peer_harness_provider_response private synthetic
                        pure/native readback diagnostics before changes. Bind exact
                        held CredentialLease/request/profile during parsing; require
                        complete reaped/group-confirmed child success, HTTP200/
                        TLS verify0/redirect0/text-event-stream terminal metadata.
                        Max1MiB response/1024B metadata/8192B diagnostics/256events,
                        bounded JSON tree/depth/text from shared structural visitor.
                        Strict UTF8/JSON duplicate/nonfinite/malformed/type/depth/
                        partial framing refusals, measured one-data-line SSE subset
                        with optional matching event label/CRLF normalization and
                        no lone CR. Inspect raw and decoded JSON strings/keys for
                        exact credential reflection before returning original bytes.
                        No public body/identifier/usage/key/hash in receipt/repr/error;
                        decoded events are data, not function/spend authority.
                        No HTTP/key discovery/VM/real credential/provider or status
                        promotion; actual CLI shaped synthetic response stays exact.
                      Acceptance: measured six-event fixture byte-identical plus
                        positive data-only/comment/CRLF framing subset; raw/escaped
                        reflection/malformed/deep/oversize/partial/duplicate/schema/
                        metadata/status/type/TLS/redirect/unknown cleanup/changed
                        lease/deadline/cancel refuse coarsely. Pure/no-child controls
                        and private actual key/readback show no emitted bytes/hash.
                        Book/live/current proof/commit; fixed TLS integration next.


                      - [x] **ROOT CAUSE (WHY + WHERE)** — protected stdin
                        path needs bounded private response/framing/reflection
                        admission; trusted child data fields are not authentication
                        or ID/usage/dispatch/spend semantics.
                      - [x] **ADDRESSED (verified)** — exact held lease checks,
                        bounded pipe/terminal metadata/SSE/JSON/typed event tree,
                        raw+decoded escaped key/value reflection refusal; immutable
                        bytes/copied events/count-only receipt/coarse error pass.
                      - [x] **NO REGRESSION** —9new/55 affected Python controls
                        via project_env.py →Ran55/OK/rc=0/zero skips; synthetic native
                        six-event2024B exact/eight pure refusals/current private source
                        unchanged/key closed/zero child HTTP VM provider proof.
                      - [x] **FIX / LOCKSTEP** — canonical record/live/book/task
                        align, make book →rc=0; explicit synthetic child evidence/
                        no API-complete schema/ID/usage/spend/transport/launch claim,
                        actual TLS producer and adverse lifecycle remain next owners.
                      Tool output: project_env.py Python →seven affected unittest
                        modules →Ran55/OK/rc=0; private synthetic native/current
                        filter readback →exact2024B/six events/eight refusals/source
                        unchanged/key FD closed/actual children0/HTTP0/VM0.
                      Evidence: target/peer_harness_provider_response_native_first.json,
                        affected_controls_final.log/final_proof.json same prefix;
                        228744457790473599a673e7f9d7732c/current-proof.json exact pins.
                      promotion: docs/decisions/2026-10-04_provider-response-filter-is-private-data-admission.md.

                    - ID: `PEER-COLLAB.4.3.2.2.2.2.3.2.2.2`
                      Status: `done` — REPAIR-0712
                      Goal: qualify held request/CA/credential stdin and fixed
                        actual provider-curl TLS fixture positive before adverse cases.
                      Scope before mutation: own harness_provider_fixture.py,
                        probe_harness_provider_fixture.py and focused controls;
                        fixed provider.example.invalid route maps only to owned
                        loopback TLS port. Exact admitted request/held private body
                        and CA descriptors, checked provider-curl8.22.0/OpenSSL3.6.4,
                        anonymous CredentialStdin and actual monitored child feed
                        the private SSE filter. Input validation/key reflection
                        refusal precede request persistence, key/header never in
                        argv/env/file/receipt/hash. Bound CPU/current footprint/
                        deadline/combined pipes; keep all held inputs until owned
                        cleanup consumed. Repeatable synthetic-only fixture/server,
                        public OS/toolchain read-only interfaces, target/harness-
                        gateway-probes/provider-fixture and target/peer_harness_
                        provider_fixture diagnostics are owned. No public endpoint
                        dispatch, real operator key, VM, provider usage/ID/spend/
                        production/launch or memory-zeroization claim. Adverse
                        native response/lifecycle matrix remains child .3.
                      Commit-gate repair owned before mutation: secret scan
                        flags canonical prose line55 containing resource units,
                        not a credential (redacted verbose finding retained).
                        Rewrite that sentence with explicit units, preserve the
                        unchanged scanner/no allowlist and re-run staged scan.
                      Implementation refinements before signoff: bind runtime
                        to its own consumed version query, not a raw Executable;
                        keep probe input scopes alive while CleanupPending retries
                        actual direct-child reaping, with interruption deferred.
                        Initial broader module-qualified invocation misses flat
                        helper import roots (five loader errors/Ran48); retain
                        failure and rerun with scripts/scripts-tests import roots.
                      Acceptance: actual one POST/TLS1.3/verified name and fixture
                        CA/exact body/anonymous Authorization; bounded completed0
                        monitored evidence, byte-exact six-event response admitted
                        privately; source identities/bytes unchanged/descriptors,
                        child/groups/pipes/server threads consumed; focused Python
                        controls/book/live/canonical proof and required commit.


                      - [x] **ROOT CAUSE (WHY + WHERE)** — prior stdin/TLS/
                        response primitives lack an actual bound credential-bearing
                        producer; raw runtime or synthetic receipt cannot prove it.
                      - [x] **ADDRESSED (verified)** — fixed loopback-only held
                        body/CA/runtime/key stdin wrapper and actual engine evidence
                        privately admit one exact POST/Authorization/TLS1.3/response.
                      - [x] **NO REGRESSION** —11new/89 affected Python controls
                        via project_env.py →Ran89/OK/rc=0/zero skips; first loader
                        failure retained/corrected. Native three children/all groups/
                        pipes/FDs/threads consumed, current private exact source/
                        stdin EOF/15 predicate refusals/stderr0/source unchanged.
                      - [x] **FIX / LOCKSTEP** — live/book/canonical/task align,
                        make book →rc=0; no header file/external provider/VM/system
                        trust positive/production/ID/usage/spend/launch claims,
                        actual native adverse response/lifecycle matrix is next.
                      Tool output: project_env.py Python →ten affected modules
                        →Ran89/OK/rc=0; native final/current private proof →qualified
                        true/one169B POST/TLS1.3/six-event2024B/2068B combined output/
                        three completed children/all threads/FDs consumed.
                      Evidence: target/peer_harness_provider_fixture_native_final.json,
                        native_final.stderr0/affected_controls_final_v3.log/final_proof.json
                        same prefix; 37efd86b21c446bfaba2fd458d77e7ad/current-proof.json pins.
                      promotion: docs/decisions/2026-10-04_fixed-credential-TLS-producer-keeps-output-private.md.

                    - ID: `PEER-COLLAB.4.3.2.2.2.2.3.2.2.3`
                      Status: `done` — REPAIR-0714 (local fixture acceptance; no production authority)
                      Goal: qualify actual reflected/status/type/size/trust/redirect/
                        cancel/deadline/identity failures with consumed bounded
                        cleanup and no production dispatch or authority promotion.

                      Children: .1 actual adverse response/filter/size/redirect
                        matrix; .2 actual trust/lower-version/cancel/deadline/
                        identity lifecycle matrix. Serialize complete commits.

                      - ID: `PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.1`
                        Status: `done` — REPAIR-0713
                        Goal: qualify actual bounded synthetic TLS reflected/status/
                          type/redirect/duplicate/partial/oversize response failures.
                        Scope before mutation: own shared positive fixture server's
                          fixed response_case extension and focused controls,
                          probe_harness_provider_adverse_responses.py and controls.
                          One positive plus nine adverse actual credential HTTP
                          children, generated synthetic key/private CA/held body/
                          runtime/stdin, actual monitored evidence/coarse refusal,
                          no raw reflected stdout/stderr/key/hash public persistence.
                          Bound combined output and sampled resources, consume all
                          children/groups/pipes/FDs/handler threads; keep source
                          identities and complete bytes unchanged. Own target/
                          harness-gateway-probes/provider-adverse-responses and
                          target/peer_harness_provider_adverse_responses diagnostics.
                          No real credential, external provider, VM, production/
                          node/usage/ID/spend/launch or system trust positive claim.
                        Acceptance: every actual intended response observed
                          privately/exact Authorization/input/TLS1.3; positive exact
                          six events, nine refused coarse responses/no accepted data/
                          no retry/redirect follow; oversize actual output guard and
                          complete owned cleanup; focused Python/current private
                          source/predicate readback/live/book/canonical/commit.


                        - [x] **ROOT CAUSE (WHY + WHERE)** — pure reflection/
                          status/type/size checks lack actual adverse TLS producer
                          evidence; partial guard output cannot claim completion.
                        - [x] **ADDRESSED (verified)** — fixed closed native
                          response cases privately prove intended exact bytes,
                          coarse nine refusals/one positive/no follow or retry;
                          actual oversize partial guard/consumed cleanup qualifies.
                        - [x] **NO REGRESSION** —7new/96 affected Python controls
                          via project_env.py →Ran96/OK/rc=0/zero skips, final focused7
                          pass; native ten POSTs/twelve children/groups/pipes/FDs/
                          server lifecycles consumed, source unchanged/stderr0,
                          private current readback/25 negative predicates pass.
                        - [x] **FIX / LOCKSTEP** — canonical/live/book/task align,
                          make book →rc=0, no header/raw response file/public key/
                          body hash/provider/VM/ID/usage/spend/production/launch
                          promotion; trust/cancel/deadline/identity child next.
                        Tool output: project_env.py Python →eleven affected
                          modules →Ran96/OK/rc=0; native first/current proof →true/
                          ten171B POSTs/TLS1.3/one exact2024B positive/nine refusals,
                          oversize retained16384/observed16385/output_limit/-15/
                          partial; all consumed/source unchanged/threads joined.
                        Evidence: target/peer_harness_provider_adverse_responses_native_first.json,
                          native_first.stderr0/affected_controls_final.log/controls_final.log/
                          final_proof.json same prefix; 969e19148609405298bf5696e78a36bc/current-proof.json pins.
                        promotion: docs/decisions/2026-10-04_actual-TLS-response-refusals-keep-reflection-private.md.

                      - ID: `PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.2`
                        Status: `done` — REPAIR-0714
                        Goal: qualify actual trust/lower-version/cancel/deadline/
                          pre-child identity failures and consumed bounded cleanup
                          before declaring credential TLS parent complete.
                        Book drift owned before repair: earlier boundary sections
                          still call the now-qualified stdin/TLS/response/lifecycle
                          integration forthcoming or next. Update current prose to
                          completed local contracts/remaining host accounting while
                          retaining original measured primitive evidence and limits.
                        Scope before mutation: own shared fixed fixture server's
                          TLS version/private material/arrival-release controls and
                          focused controls; probe_harness_provider_lifecycle.py/
                          controls. One positive, untrusted CA, wrong name, TLS1.2,
                          arrival-confirmed active cancel and held-response deadline
                          actual children; seven actual no-child port/cancel/expired/
                          same-byte body/CA/key/profile replacement cases. Generate
                          only private synthetic TLS/API-key fixtures with public
                          read-only OS/toolchain interfaces; keep held inputs until
                          all children/groups/pipes/server/controller threads and
                          FDs consumed. No API-key/body/raw diagnostic/hash public
                          persistence, no retry/follow/public provider/VM/production/
                          node/usage/ID/spend/launch/system trust positive promotion.
                          Own target/harness-gateway-probes/provider-lifecycle and
                          target/peer_harness_provider_lifecycle diagnostics; retain
                          original/replacement private objects, no key erasure claim.
                        Acceptance: trust/name/lower TLS refuse before HTTP, active
                          cancel/deadline only after exact matching POST arrival and
                          response held/no accepted bytes, conservative actual child
                          counts; pre-child cases start0 children/HTTP. Exact source
                          byte and held/named replacement proof, cleanup/resource
                          evidence, focused Python/live/book/canonical/commit.


                        - [x] **ROOT CAUSE (WHY + WHERE)** — preceding actual
                          response matrix lacks physical trust/arrival-confirmed
                          interruption and identical-byte held identity refusal.
                        - [x] **ADDRESSED (verified)** — fixed actual six-case
                          TLS/lifecycle and seven no-child controls, exact POST
                          arrival/response hold/ordering, same-byte distinct objects
                          and consumed sources/children/controller/server qualify.
                        - [x] **NO REGRESSION** —7new/103 affected Python controls
                          via project_env.py →Ran103/OK/rc=0/zero skips; native ten
                          children/three POSTs/negative TLSHTTP0/active data0/all
                          groups/pipes/FDs/threads consumed, source bytes unchanged,
                          retained4 pairs/current proof/22 predicate refusals pass.
                        - [x] **FIX / LOCKSTEP** — canonical/live/book/task align,
                          make book →rc=0; CLIstderr0/private child error text/no
                          key/body hash/provider/VM/production/usage/spend/launch
                          promotion; local fixture parents done with limits,
                          host ID/usage/aggregate spend/journal next.
                        Tool output: project_env.py Python →twelve affected
                          modules →Ran103/OK/rc=0; native first/current proof →true/
                          one168B positive plus trust60/name60/lower35 HTTP0,
                          arrival-confirmed cancelled/deadline-15/data0, seven
                          pre-child cases start0; four samebytes/distinct held/named
                          pairs retained/samevolume/full private readback passes.
                        Evidence: target/peer_harness_provider_lifecycle_native_first.json,
                          native_first.stderr0/affected_controls_final.log/final_proof.json
                          same prefix; f8abcba490a744118caf3b04b0754d9b/current-proof.json pins.
                        promotion: docs/decisions/2026-10-04_credential-TLS-lifecycle-consumes-failed-attempts.md.

            - ID: `PEER-COLLAB.4.3.2.2.2.3`
              Status: `active`
              Goal: make provider ID/usage and admitted aggregate spend host-
                authoritative for the exact attempt, never guest-console authority.
              Acceptance: finite aggregate calls/tokens/bytes/deadline tied to
                authorized envelope; actual host provider receipts, forged guest
                receipt negative, conservative missing/cancelled/failed charge,
                no automatic ambiguity retry. Preserve supervisor/journal contract.

              Children: .1 own/fix discovered Codex signed usage normalization;
                .5 remove discovered stale-PID test cleanup; .6 repair discovered
                failure/zero-usage conflation first; .2 host response
                ID/usage admission; .3 aggregate authorization/conservative durable
                dispatch accounting; .4 actual fixture integration.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.1`
                Status: `done` — REPAIR-0715
                Goal: reproduce and repair invalid/overflowing signed Codex token
                  normalization before host accounting depends on it.
                Defect discovered during targeted contract recovery: codex.rs
                  normalize_usage accepts signed negative counts and folds output
                  with unchecked o+reasoning; explicit negative reasoning can lower
                  output; maximum i64 addition's debug panic is reproduced below. Reproduce
                  through actual public Adapter::normalize_usage, retain failing
                  controls, then make unsupported/unrepresentable counts unknown
                  so conservative supervisor holds remain in force. No coercion,
                  clamp or zero-for-invalid/missing receipt; valid counts unchanged.
                Scope before mutation: own codex.rs normalization/meaningful
                  codex_adapter.rs regression controls and target/peer_harness_usage
                  diagnostic/check logs, documentation/canonical/book/live/commit.
                  Read SDK/reservation/supervisor/budget/ADR012+013 requirements;
                  contract type/version unchanged for repair of invalid inputs,
                  no provider API shape/model/price selection or guest authority.
                Baseline verification initially in flight: cargo test adapter/codex_adapter
                  normalize_usage compiles core first, retained target/peer_harness_
                  usage_normalize_first.log. Owned cargo87941/compiler87989 after
                  4:30/5:39/6:05 shows identical compiler CPU19.38s with syspolicyd
                  active102.1%, matching TOOLBOX's measured validation queue.
                  Preserve queue position/no off-volume cache or bypass; actual
                  public normalizer regressions must finish before implementation.
                Consumed OS diagnostic: installed Apple sample manual directs
                  explicit repository-derived output rather than its off-volume
                  default. One-second/10ms sample rc=0, symbol processing consumed;
                  core worker85 samples at dlsym_proc_macros/dlopen/mapSegments/
                  __fcntl, sample SHAe7bb9cf63cf11a23b9303c05e0a550c71253b2caa574be31b172e02489266d02; target/
                  peer_harness_usage_compiler_sample.txt/log retained. Core compile
                  then advances to adapter; no platform bypass, foreign write or
                  source change before actual baseline normalizer verdict.
                Baseline consumed rc=101: public normalizer five controls →two
                  passed/three failed, zero ignored; negative input Some(-1),
                  negative reasoning10-5→Some(5), maximum i64+1 debug panic at
                  codex.rs:216. Log SHA205570c37edf2fc0153c5b1a7ad432d0d98ce9ed9ade458cbfb4c7ff5d2781bf; no provider/CLI child launched.
                  Root: unrestricted as_i64, invalid-present reasoning converted
                  to zero by unwrap_or, unchecked signed addition. Repair keeps
                  nonnegative representable dimensions and checked addition;
                  invalid-present reasoning/overflow leave output unknown.
                  Known input remains known, Exact does not invent unknown counts;
                  no clamp/coercion, unchanged valid mapping/SDK_VERSION1.
                - [x] **STRICT LINT** — project_env.py cargo clippy -p
                  reasonbraid-adapter --all-targets --locked -- -D warnings rc=0;
                  target/peer_harness_usage_clippy_final.log SHA1a2d6874b58abb8e8b9cd281d8ce1925c636d12b284fe345e38f4881f5232d99.
                Full-suite first run access failure owned: Claude stub lifecycle
                  controls at tests/claude_adapter.rs:91/100 cannot execute ps
                  under filesystem sandbox (Operation not permitted/code1), two
                  tests fail after eleven pass. All assertions retained; consume
                  no-fail-fast suite and retain complete initial log, then rerun
                  same adapter command with native process-observation permission.
                  No product defect inferred from a denied observation. Own any
                  additional failures/leftover children discovered by full run.
                Post-repair normalizer controls observed: all five named
                  normalize_usage tests pass in full suite; Codex17 pass/three
                  lifecycle ps-access failures at tests/codex_adapter.rs:264/274.
                  Together with Claude's two, these are five denied observations,
                  not normalizer failures. Broad initial run then continued; final verdict follows.
                Full initial suite consumed rc=101:85 passed/five ps-access
                  failures/zero ignored across eleven result blocks; all five
                  normalize_usage controls pass. Preserve same complete bytes by
                  same-volume rename to target/peer_harness_usage_adapter_tests_first.log,
                  SHAd11dbfdcd6d7356cb0e66f3cad00f23c75d2c0b7450c83572700fb82a493e843. No assertions/product source changed; identical
                  offline command reruns with native process observation allowed.
                Acceptance: actual negative input/output/reasoning, noninteger/
                  wrong-type reasoning and overflow refused as unknown without
                  panic/wrap/underbilling; maximum valid boundary and known inputs
                  preserved. Focused adapter tests/strict adapter clippy/fmt and
                  book/live/canonical alignment, commit before accounting next.

                - [x] **ROOT CAUSE** — public Adapter::normalize_usage baseline
                  cargo test rc=101, five selected/two passed/three failed:
                  negative Some(-1), output10/reasoning-5→5, signed max+1 debug
                  panic at codex.rs:216. Source unrestricted as_i64/unwrap_or/
                  unchecked addition; retained target/peer_harness_usage_normalize_first.log.
                - [x] **ADDRESSED** — identical final adapter cargo test rc=0,
                  test result: ok;90 passed/0 failed/0 ignored, five normalization
                  controls pass. Nonnegative representable counts/checked_add,
                  unknown invalid presence/overflow/known input and valid boundary
                  preserved; actual final log SHAfec24ca1bf3b4faac2756dd2cf4064f586b048efc7b087297687df22799c6281.
                - [x] **NO REGRESSION** — project_env.py cargo test -p
                  reasonbraid-adapter --locked --no-fail-fast rc=0; Codex20/Claude13/
                  library20/conformance4/bench5/map1/fake13/bounds5/cert9/doc0 pass.
                  First sandbox run85passed/5denied-ps retained; native observations
                  restored/no skip/weakened assertion/no live dispatch. Strict
                  clippy --all-targets -- -D warnings rc=0; fmt/book/pages/docpaths0.
                - [x] **FIX / LOCKSTEP** — make book rc=0, BOOK-PAGES OK/docpaths0;
                  canonical record/INDEX/live/MEMORY/tree and receipt examples
                  aligned, SDK_VERSION1 unchanged/categories/G6/G7 unchanged.
                  New stale-PID cleanup defect owned/scheduled next as .3.5;
                  host authority .3.2 follows, no guest/spend/production promotion.
                Tool output: baseline test result FAILED.2passed/3failed/rc101;
                  initial full85passed/5denied-ps/rc101; final test result ok.
                  90passed/0failed/0ignored/rc0; clippy Finished dev/rc0; book/pages0.
                Evidence: target/peer_harness_usage_normalize_first.log,
                  adapter_tests_first.log/adapter_tests_final.log/clippy_final.log/
                  fmt_final.log/book_final.log/final_proof.json same usage prefix.
                promotion: docs/decisions/2026-10-04_codex-invalid-usage-preserves-the-hold.md.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.6`
                Status: `active`
                Priority: before host admission; unknown resource use must not
                  replenish headroom solely because the result failed.
                Goal: separate failed-result proof from zero-consumption proof
                  at the existing supervisor and central budget boundaries.
                Discovery: supervisor.rs direct and status-lookup FailedKnown
                  arms settle attempt_usage(None,None,elapsed), whose unknown
                  tokens replace the reservation with zero in LocalBudget.
                  supervisor_budget.rs a_known_failure_charges_no_tokens locks
                  this in; output overflow also produces FailedKnown after output.
                  budget.md and core budget rustdoc incorrectly claim this event
                  proves no charge. SDK1 failure carries only reason, no usage.
                  No live provider billing is measured by this finding.
                Children:
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.6.1`
                    Status: `done` — REPAIR-0718
                    Goal: reproduce then repair local unmeasured failed-attempt
                      token settlement without changing failure/journal/retry
                      semantics or SDK1 wire types.
                    Acceptance: direct failure, proven failed lookup and local
                      output-bound failure retain metered token reservations;
                      one call/measured elapsed time remain charged; unknown
                      receipt stays unknown; no automatic second dispatch.
                      Existing measured completion and pre-dispatch release
                      controls, focused/full affected crate tests, strict clippy,
                      fmt/book/docs gates pass with retained baseline evidence.
                    ROOT CAUSE: direct/lookup arms omit unknown_charged_at;
                      failure result has no count proving zero. Own before tests.
                    Baseline consumed rc101: cargo test -p reasonbraid-node
                      --locked --test supervisor_budget unmeasured_tokens
                      -- --nocapture; 0passed/3failed/0ignored/6filtered,
                      all three observe tokens(0,0) versus held(5000,5000).
                      Original production/test/book/contract pins unchanged;
                      target/peer_harness_failed_charge_baseline.log 2448B
                      SHA256 6c3a88fd81fc8c4ed41b83481ca7a2c3959e5324c9c9af737635504aee20f0da.
                      Three failed private journal fixtures retained. Compile
                      19m00s; tests execute0.08s after native startup wait.
                      Read-only sample consumed0: 87397B SHA256
                      d3db1db7e4a06d1d0ae56a25b808d08391e0481b321716bf95607945582450b2;
                      84 samples locate dlopen/mapSegments/__fcntl, security
                      daemon active; no restart or policy bypass. Exact kernel
                      cause is not established by these stack names alone.
                    Repair applied: both direct/lookup FailedKnown charges use
                      shared dispatched_charge(None,hold,elapsed); failed state,
                      absent receipt, measured time and no retry preserved.
                      Add pre-dispatch refusal release control; core function's
                      behavior unchanged, its false no-failure rustdoc corrected.
                      Strict lint consumed0/6m58s: cargo clippy -p
                      reasonbraid-node -p reasonbraid-core --all-targets --locked
                      -- -D warnings; fmt/book/pages/docpaths0. Full affected
                      node/core runtime suite consumed0 with native process and
                      loopback observation:248passed/0failed/5default-ignored,
                      26result blocks. Budget10/0/0, bounds8/0/0, fake8/0/0;
                      measured completion/unknown holds/pre-dispatch release,
                      worker delivery/retry and identity controls pass.
                      Ignored entries: manual schema writer, illustrative
                      fixture doctest, publication child entry (exercised by
                      active killpoint controller), two paid live tests unrun
                      and owned .4.3.4. No live provider billing qualification.
                      Frozen inputs match
                      target/peer_harness_failed_charge_compile_inputs.json.
                      Original19234B baseline test bytes reconstructed from
                      final module by removing only new pre-dispatch control;
                      exact captured SHA25644909c716938bfac19b6eddee8013e1ef5070eeacb7cb10676c9e5fe6a005499
                      matched before retaining baseline_tests.rs. Three failed
                      journal fixtures/eight regular files remain retained.
                    - [x] **ROOT CAUSE** — direct/lookup failure settlement
                      omits unknown_charged_at; SDK failure reason supplies no
                      zero-use measurement. All three baseline failures prove0
                      instead of5000 per held token dimension, rc101.
                    - [x] **ADDRESSED** — shared dispatched_charge keeps
                      unknown token dimensions at their hold for direct/proven
                      failure and local output overflow; failure/receipt/time/
                      one dispatch preserved. All three controls and pre-dispatch
                      release pass; no price/usage receipt invented.
                    - [x] **NO REGRESSION** — cargo test -p reasonbraid-node
                      -p reasonbraid-core --locked --no-fail-fast rc0,
                      248passed/0failed/5declared default-ignored across26blocks.
                      cargo clippy -p reasonbraid-node -p reasonbraid-core
                      --all-targets --locked -- -D warnings rc0; fmt/book/pages/
                      docpaths/ledger0. Actual runtime inputs unchanged.
                    - [x] **FIX / LOCKSTEP** — core false failure/zero-use
                      rustdoc corrected; core arithmetic/SDK1 types unchanged.
                      Book distinguishes local failure charging from explicit
                      operator adjudication and pending central settlement.
                      Canonical/INDEX/MEMORY/live/tree/book aligned; .6.2 next.
                    Tool output: all26 test result blocks ok/248passed/0failed/
                      5default-ignored/rc0; final24441B test log SHA256
                      f169db9e243548f929ceda2edb0020c154623e2f26eef110a559c2adb5175053.
                      Strict394B lint log SHA256
                      0b4c2ebc38006419ef31649b2f61bce50661a16b0071583a02a87b5eb13f3e90.
                    Evidence: target/peer_harness_failed_charge_baseline.log/
                      baseline_inputs.json/baseline_tests.rs/compile_inputs.json/
                      retained_fixtures.json/tests_final.log/clippy_final.log/
                      rustc.sample.txt/sample.log/fmt_final.log/book_final.log/
                      pages_check.log/docpaths_final.log/ledgers_final.log/
                      final_proof.json same failed_charge prefix.
                    promotion: docs/decisions/2026-10-04_failed-results-do-not-prove-zero-token-use.md.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.6.2`
                    Status: `active`
                    Goal: trace and qualify central ordinary failed-attempt
                      settlement and expiry; repair any confirmed unmeasured
                      failure release. Preserve explicit operator zero-charge
                      adjudication as a distinct authority-bearing decision.
                    Acceptance: actual node delivery/journal and central ledger
                      reproduction, durable conservative settlement and replay
                      controls, appropriate strict lint/tests/book alignment.
                    Children:
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.6.2.1`
                        Status: `done` — REPAIR-0719
                        Goal: qualify ordinary failed-attempt expiry through
                          the actual worker and disposable PostgreSQL; preserve
                          exact baseline inputs and cleanup proof, and promote
                          the bounded repair plan before production mutation.
                        Acceptance: reason-only synthetic failure, one dispatch,
                          no result contribution, central receipt/hold inspection
                          and public reservation admission after the supplied
                          ledger clock advances beyond expiry. Restore owned
                          temporary instrumentation exactly; do not commit a
                          failing regression or encode the defect as desired.
                        Documentation defect owned here: budget.md says a node
                          that never reports again lets an already-stamped hold
                          lapse. holding! keeps that active hold counted, and
                          operator settlement waits for the node's applied verdict.
                          Correct the stamped/unreported distinction after the
                          baseline; verify against the actual operator control.
                        Verification complete: qualified baseline consumed rc101,
                          existing25 pass/sole desired-denial fails/0ignored/
                          0filtered, compile25.16s/tests48.78s. Actual worker
                          dispatch1/failed_known1/no initial result or contribution,
                          next-tick terminal dead letter1; central active/usageNULL/
                          unknownStampNULL, full ceiling(10calls/10000in/10000out/
                          600s) denied supplied expires-1s, accepted expires+1s.
                          No real-time expiry/provider billing claim. Strict
                          cargo clippy -p reasonbraid-server --all-targets
                          --locked -- -D warnings consumed rc0 on exact instrument,
                          Finished dev in38m06s; original135546-byte module
                          restored exactly, no net Rust diff:
                          SHA256 `6e1bcf1836e101ccfb4ed457e7d1ab296ccb03cff8c560823f4bb4106f0a102b`.
                        Evidence: target/peer_central_failure_baseline_proof.json,
                          target/peer_central_failure_baseline_pg.log,
                          target/peer_central_failure_baseline_instrumented.rs,
                          target/peer_central_failure_baseline.inputs.json,
                          target/peer_central_failure_baseline.rs. Complete
                          9855-byte log SHA256
                          `ab6b1f6758256ebe2ea65a08c03efd5b9a701c0edc6e5d23e6cc79d1759763c4`;
                          stopped/closed-endpoint proof
                          and one regular SQLite fixture file pinned. Earlier
                          cancelled rc130 and25pass/formatter StripPrefixError
                          rc101 are unqualified, inputs/logs/failed journal kept;
                          both stopped/endpoints closed. Formatter now uses public
                          repository_root. Diagnostics rc255/1 children exited,
                          no sample obtained. Retained PG tables cleared by later
                          controls, not an ordinary-failure snapshot.
                        Maintenance owned before mutation: final LEDGER-RUNWAY
                          check rc1 finds LIVE_STATUS headroom601 below p90 next
                          entry853 under unchanged55000 threshold. Use the
                          supported live-status rotation, preserve standing table
                          bytes/retired history/new qualification entry, pin exact
                          before/after proof and rerun gate; no threshold raise.
                        Final gates: strict lint0/fmt0/book0/pages generation0/
                          pages check0/docpaths0/ledger check0; original restored
                          byte-for-byte, no net Rust/Cargo diff. LIVE rotation34
                          retires8/keeps67, full retired blocks verified in HEAD,
                          standing table exact; default owner metadata corrected
                          to this executing leaf only. Threshold55000 unchanged;
                          rotation proof retained. Final manifest:
                          target/peer_central_failure_final_proof.json.
                        promotion: docs/decisions/2026-10-04_ordinary-failure-outlives-central-accounting.md.
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.6.2.2`
                        Status: `done` — REPAIR-0720
                        Goal: protect potentially consumed central reservations
                          before delivery, including older nodes and lost receipts;
                          qualify replay, expiry and operator adjudication.
                        Scope: new durable reservation exposure marker, upgrade
                          backfill for already-offered active work, shared holding
                          predicate and operator inspection. Offer transaction
                          locks affected ceilings in stable order before reading
                          the eligible tail and marking protection; evaluate live
                          hold eligibility after the lock. Never return a stale
                          settled/released/expired or foreign reservation as usable
                          work. Generic commands and budget-denied work retain
                          their existing delivery contracts; no channel/SDK bump.
                        Lock-contract recovery: possible-duplicate administration
                          uses Shared tenant guards and locks inbox before ceiling.
                          A bare ceiling-first offer would invert that order.
                          Use the canonical guarded runner with Exclusive resolved
                          tenant scopes before either row-lock class; guards precede
                          lease/row locks, callback does no external work. Resolve
                          minimal routing metadata first and bind the protected tail
                          to declared scopes; respect the existing MAX_GUARDS=8
                          and bounded limits. If batching is needed, use a cursor
                          prefix, never skip a deferred row beneath a later ACK.
                          Sample database time after preceding lock waits and
                          recheck eligible hold/wake facts before committed return.
                        Acceptance: R0719 actual worker regression now denies
                          full-ceiling borrowing after supplied-clock expiry;
                          actual PG active-offer/no-receipt retention, never-offered
                          expiry release, replay idempotency, closed/foreign hold
                          withholding, concurrent offer/admission ordering,
                          upgrade/backfill and unchanged operator verdicts.
                          Strict affected-crate lint/focused actual PG suites,
                          formatting, book and doctrine gates required.
                        Implementation checkpoint: migration127 adds write-once
                          potentially_consumed_at; bound active prior offers
                          conservatively backfilled, including expired/quarantined
                          current references. Shared holding/inspection updated.
                          Canonical Exclusive guards precede stable ceiling,
                          inbox and reservation locks; fresh database time then
                          wake/live eligibility; offer/exposure commit together.
                          Cursor prefixes respect eight-tenant cap; no skipped
                          deferred work. Six new channel controls, R0719 actual
                          worker regression, inspection/breaker and upgrade
                          controls added; qualification pending. Strict server
                          all-target lint in flight; source/book333 pins frozen
                          in target/peer_central_exposure_final_proof.json.
                          Formatting/book/pages generation/check pass. Review
                          authority routing/binding before final qualification;
                          no live dispatch and no channel/SDK bump.
                        Pre-qualification review: tenant-scoped authority
                          lookup also refuses misbound record/grant references;
                          otherwise omitting their grant could relax the existing
                          revoked-grant filter. Minimal foreign-ID binding probes
                          only, no foreign policy decode. Actual positive/refusal
                          control added; prefix scope binding rechecked. First
                          lint compilation interrupted for this repair rc255,
                          consumed; native compiler/cargo residue census empty.
                          Original frozen inputs/log preserved as unqualified.
                        Guarded foreign-execution review owned before mutation:
                          role_execution reads card-import local/origin federation
                          policy; route recovery must include both actual tenant
                          namespaces, not assume origin equals node owner. Its
                          now() caches BEGIN time, predating row/guard waits; qualify
                          statement-time expiry through the public view and
                          preserve its one-resolver contract/columns. Current
                          frozen five-suite run is still compiling; consume before
                          changing code, then add routing/fresh-view controls and
                          requalify. This remains offer eligibility scope, not a
                          pivot to receipt/report or general federation redesign.
                        Native compile diagnostic: sample of identified owned
                          rustc16207 consumed0, 87236B; all760 sampled main-thread
                          hits in procedural-macro dylib dlopen/mapSegments/fcntl.
                          Matches earlier R0718 location, exact kernel cause
                          unproven, no full-duration/deadlock attribution or OS
                          security change. Current PG compiler/gate still pending;
                          source pins unchanged, sample proof retained.
                        Interface/doc ownership before mutation: the core
                          ReservationReference expiry rustdoc still says the
                          issuing ledger stops holding at expiry, contradicting
                          unknown/exposed retention. Correct it to the dispatch
                          window while leaving bytes/validation unchanged; run
                          strict core all-target lint and existing focused budget
                          controls, in addition to server gates. No new mirrored
                          tests for this comment-only correction.
                        Final implementation checkpoint: first five-suite
                          compiler rc101/0 tests (borrowed node ID requiring
                          static callback lifetime), consumed/stopped receipt,
                          absent PG PID/closed51953 proven. Helper now owns String.
                          Actual card-import local/origin routing namespaces
                          declared/rechecked; node/profile binding rechecked.
                          Public role_execution uses statement_timestamp,
                          preserves one resolver/object/columns. Upgrade control
                          falsifies cached BEGIN time before127 and requires
                          post-expiry refusal after127; actual origin-guard wait
                          and expiry test added. Backfill dates cannot predate
                          current reservation creation; replacement fixture tests
                          that lower bound. Admission observer follows the
                          witnessed offer backend as the next tuple-lock blocker.
                          No runtime result yet. Format/page generation0; final
                          source/book336 frozen inputs retained. Final seven
                          actual PG suites plus core budget/server library and
                          strict core/server all-target lint required.
                        Final cross-section book QA: the older dispatch-window
                          introduction still names only one retention exception;
                          the unknown-outcome section describes the ordinary
                          unstamped failure gap as current. Own their correction
                          here after the frozen PG run is fully consumed: scope
                          lapse to never-offered/non-unknown holds and date that
                          gap before durable offer protection. Rebuild/check book
                          and pages, then qualify final embedded Server pages
                          through the pending strict lint/library controls. No
                          production/test/book mutation during the current run.
                        First runtime qualification consumed rc101: channel60
                          pass/0ignored, including seven new controls; node_work
                          27pass/1fail/0ignored, three new controls pass. The old
                          challenge control expects replay of both the completed
                          invite and new revision, contrary to this leaf's terminal
                          hold withholding contract. Own its stronger replacement
                          assertions here before mutation: prove original invite
                          reservation settled, absent from replay, distinct usable
                          revise work and successful revision fold. No production
                          predicate relaxation. Preserve all336 matched inputs,
                          exact logs and stopped/closed53038 evidence; retained
                          cluster is not the challenge's point-in-time snapshot
                          because later controls clear its tables. Five remaining
                          suites did not run; final seven-suite retry required.
                        Retry native-startup observation: fresh owned Cargo32433
                          and child33574, child08m54/CPU0/S with no harness
                          output after completed1m35 compile. Own a read-only
                          one-second sample here to distinguish executable
                          loading from test-code waiting; keep final336 inputs
                          frozen and consume diagnostic completion as well as
                          actual PG results. No kernel cause or deadlock claim.
                        Native sample consumed0 and corrects startup inference:
                          harness main was parked awaiting a completed test;
                          all601 test-thread samples were TestServer::start →
                          api_router/ApiState → Fetcher::from_config → reqwest
                          build → rustls native certificates → Security trust
                          wait. Native certificate worker had597/601 samples
                          at directory enumeration. No directory identity or
                          whole-delay/kernel-cause attribution. Follow-up .3.8
                          owns setup-cost qualification/repair after central
                          receipt/journal, before host admission .3.2, preserving
                          production TLS trust. Final sample and exact pins in
                          the current proof; no diagnostic job remains.
                        Second runtime run consumed101: work28/channel60/budget14
                          pass/0ignored, including strengthened challenge; upgrade
                          12pass/1new-fixture failure. The legacy ceiling fixture
                          omitted schema0005's required TEXT policy_version;
                          missing-column fixture, not an upgrade implementation
                          defect. Own explicit fixture version before mutation,
                          checked all ceiling/reservation schema requirements.
                          Pre127 cached-BEGIN expiry actually qualified; upgrade
                          and post127 checks not reached. Preserve336 inputs/all
                          logs/stopped runner/absent32421/closed53945; no diagnostic
                          job remains. Retry migration_upgrade and remaining
                          result-ordering/cards/federation; retain three passing
                          suite qualifications after proving only fixture changed.
                        Final lint repair owned before mutation: strict Server
                          lint reports type_complexity for the new worker control
                          six-field SQL row at node_work.rs3812. Factor a named
                          row type without changing query/assertions or allowing
                          the warning. Consume current lint and queued core/server
                          library jobs before editing their frozen336 inputs;
                          preserve failed lint log/input bank and requalify strict
                          lint plus the actual affected worker control.
                        Library schema synchronization owned before mutation:
                          consumed101,292pass/1fail/4declared ignored; only
                          work-item ReservationReference.expires_at description
                          differs after the owned rustdoc correction. ADR-036
                          versions wire vocabulary/meaning, not correction of an
                          already-false ledger-lapse explanation; applicability
                          bytes/validation are unchanged. Existing payloads have
                          no frozen5 copy and are shared5/6. Run the public schema
                          writer, prove exactly one description changed and all
                          structural constraints/frozen5 schemas unchanged;
                          requalify library controls without weakening equality.
                          All earlier source/book inputs and failed log retained;
                          no current job remains. Then named test row repair,
                          focused actual worker rerun and final strict lint.
                        Final acceptance:
                        - [x] **ROOT CAUSE (WHY + WHERE)** — R0719's actual worker failure
                          emits no usage receipt; old budget::holding excluded
                          the active unstamped row after expiry. A lost delivery
                          or older node cannot establish unused allowance.
                        - [x] **ADDRESSED** — offer/exposure commit together under full
                          Exclusive tenant guards/stable row locks; shared holding
                          retains potential consumption, without fabricated use.
                          Actual failed worker now denies full-ceiling borrowing
                          both before and after supplied-clock expiry. Bound
                          upgrade offers and fresh statement-time role execution
                          are qualified; unoffered expiry/terminal release remain.
                        - [x] **NO REGRESSION** — seven actual PG suites137pass/0fail/
                          0ignored/0filtered (work28/channel60/budget14/upgrade13/
                          ordering7/cards9/federation6); eleven new controls plus
                          strengthened invitation/revision assertions pass.
                          Final work28 rerun after named row fix passes51.04s.
                          Core budget7pass/79filtered; Server library293pass/
                          4declared ignores (three manual schema writers and
                          parent-exercised Git environment probe), zero failures.
                          Strict lint commands, both consumed rc0:
                          python3 -B scripts/project_env.py cargo clippy -p
                          reasonbraid-core --all-targets --locked -- -D warnings
                          (20m10s); python3 -B scripts/project_env.py cargo clippy
                          -p reasonbraid-server --all-targets --locked -- -D warnings
                          (5m38s). Core budget command: cargo test -p
                          reasonbraid-core --lib budget::tests --locked; full
                          Server library: cargo test -p reasonbraid-server --lib
                          --locked. PG public runner node_work node_channel budget
                          migration_upgrade node_result_ordering cards federation,
                          final node_work rerun after lint repair; exact commands/
                          logs and attempt input banks in the final proof.
                        - [x] **FIX / LOCKSTEP** — migration127/core rustdoc/producer/API/
                          holding/book and canonical decision synchronized;
                          public schema writer0 changes exactly one description,
                          all structural constraints/14frozen5 schemas unchanged.
                          No gate weakened and no channel/SDK version bump.
                          Final366 source/book/schema hashes match. Successful
                          clusters removed; native absent52531/69421 and closed
                          54718/56416 independently observed; all jobs consumed.
                          Fmt/book/pages/docpaths/live-ledger checks consumed0;
                          mandatory commit hooks enforce completion. No live provider,
                          billing, deployed database or production authority claim.
                          .3.7 next, then late binding/report/journal; native-trust
                          setup .3.8 follows central journal before host admission.
                        promotion: docs/decisions/2026-10-04_offered-work-retains-central-allowance.md.
                        - [x] **STRICT LINT** — cargo clippy -p reasonbraid-core --all-targets --locked -- -D warnings rc0 (20m10s); target/peer_central_exposure_core_clippy.log208B.
                        - [x] **STRICT LINT** — cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings rc0 (5m38s); target/peer_central_exposure_server_clippy.log392B.
                        Commit-hook repair owned before baseline mutation:
                          first commit consumed1/no commit, TASK-ACCEPTANCE wants
                          ticked boxes rather than prose; actual evidence retained
                          and now formatted as required. Registry-read census
                          still31 tables, but three reader labels moved from replay
                          to replay_prefix_in_tx. Re-adjudicate own node/profile/
                          certificate derivations and guards against canonical
                          2026-09-19/2026-09-25 verdicts; qualify unchanged table/
                          derivation/predicate sets and named restating corpus.
                          Own .doctrine/registry_read_reach_baseline.tsv refresh
                          only after that comparison; no new reader/table/policy
                          scope or gate bypass. Re-run census/self-test and hooks;
                          source/book/schema366 pins remain unchanged.
                        - [x] **REGISTRY RE-ADJUDICATION** — exact31→31 table set; only three replay reader labels extracted, all derivations/predicate markers unchanged. Own-node binding/Exclusive guards preserve canonical profile/certificate verdicts. Named restating corpus checked. census_registry_read_reach.py --check rc0 (31 unchanged); --self-test rc0 (0 failures). Baseline refresh does not expand disclosure or policy-library scope.
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.6.2.3`
                        Status: `pending`
                        Goal: add a strict compatible failed-attempt receipt and
                          server-owned reservation settlement with idempotency,
                          tenant fencing and unknown-usage conservatism.
                        Children:
                          - ID: `PEER-COLLAB.4.3.2.2.2.3.6.2.3.1`
                            Status: `pending`
                            Priority: before new receipt implementation.
                            Goal: qualify late-receipt reservation binding across
                              possible-duplicate authorization and repair any
                              confirmed assignment/settlement defect.
                            Source-derived risk (runtime unqualified): node_admin
                              replaces reservation in the same command's payload;
                              settle_work_item_reservation reads that current
                              server-owned payload. Reproduce a lost old attempt,
                              authorized new reservation and late old receipt;
                              inspect both holds/new result idempotency, ensure
                              each attempted charge stays bound to its own hold.
                          - ID: `PEER-COLLAB.4.3.2.2.2.3.6.2.3.2`
                            Status: `pending`
                            Goal: implement versioned strict failure report and
                              server settlement after binding qualification;
                              preserve frozen6 vocabulary and SDK1.
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.6.2.4`
                        Status: `pending`
                        Goal: atomically journal terminal failure with its receipt,
                          deliver it without retrying the provider, and qualify
                          real worker/central replay and expiry end to end.
                          Recover pre-upgrade terminal failures conservatively
                          when their old journals have no failure receipt;
                          unmeasured historical usage stays unknown, never zero.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.2`
                Status: `pending`
                Goal: admit bounded actual host response provider ID/usage and
                  completed semantics, refusing guest-forged accounting authority.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.3`
                Status: `pending`
                Goal: bind finite aggregate calls/tokens/bytes/deadline to actual
                  trusted authorization and durable conservative dispatch ledger,
                  preserving supervisor/journal no-ambiguity-retry invariants.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.4`
                Status: `pending`
                Goal: qualify actual synthetic transport/host accounting integration
                  with consumed cleanup/charged failed or cancelled attempts before
                  private guest launcher and compiled SDK integration.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.5`
                Status: `done`
                Priority: next after .3.1, before host usage admission.
                Goal: remove stale bare-PID signalling from adapter lifecycle
                  controls while preserving actual termination/reaping assertions.
                Discovery owned in R0715 native full-suite run: dropping_a_handle_
                  releases_only_its_own_child emits kill: No such process after
                  successful cancellation. Tool source read codex_adapter.rs:392
                  shows unconditional external kill -9 on both recorded PIDs after
                  checking the second is stopped; abandoned-path fallback also
                  signals a bare PID. This is redundant stale-identity signalling,
                  not evidence of an actual foreign-process kill. Inspect mirrored
                  Claude/control stubs and ownership, choose safe bounded cleanup
                  through owned lifecycle rather than a recycled numeric identity.
                  Reproduce/control meaningful failure cleanup, retain existing
                  actual observation assertions, focused offline Rust tests/strict
                  clippy/fmt/book/canonical alignment. Do not change frozen R0715
                  sources while its final suite is running; commit .3.1 first.

                Plan owned before mutation: existing abandon stubs busy-loop
                  forever, so merely deleting PID fallback would strand a failing
                  test's child. Use a private per-test FIFO held by the test and
                  blocking the stub's own shell builtin read (no helper child).
                  Closing the held endpoint gives EOF even when handle cleanup
                  fails; no PID signalling or timer-generated natural success.
                  Read installed public mkfifo manual, Fixture public contract and
                  adapter stdin/child lifecycle. Preserve static stub OnceLock
                  write-before-spawn/ETXTBSY contract and runtime root/same volume.
                  Qualify native FIFO behavior before adoption; no new package,
                  SDK change, real provider or production qualification.

                Closure: R0716 qualifies independent private endpoint cleanup;
                  R0717 adopts it/removes all three external PID signal blocks,
                  preserves reaping/independent cancellation and qualifies actual
                  unwind/startup failure.95 adapter tests/strict lint/book pass;
                  no foreign-process signal or production change is claimed.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.5.1`
                  Status: `done`
                  Goal: qualify an owned private lifetime pipe and opt-in stub
                    path with actual endpoint-closure cleanup before removing
                    legacy bare-PID fallbacks.
                  Scope before mutation: conformance/stubs.rs/new lifetime helper,
                    meaningful Codex/Claude guard controls, owned target/peer_harness_
                    lifetime_* logs/native private FIFO fixtures, book/live/canonical
                    and commit workflow. Original legacy paths remain for .5.2;
                    no unsafe-kill defect declared fixed by introducing a helper.
                  Compile failure owned before repair: strict clippy rc101/E0432
                    retained in target/peer_harness_lifetime_clippy_first.log.
                    Fixture is gated by core test-support; adapter lacked that
                    dev feature. Extend scope to adapter Cargo.toml dev-dependency
                    using node's existing pattern; production dependency unchanged,
                    no new package/core visibility change. Rerun strict lint/tests.
                  First native invocation rc=1 before any child/fixture because
                    inline Python omitted flat scripts import root; retained
                    target/peer_harness_lifetime_native_first.stderr. Correct
                    sys.path explicitly in next invocation, no product code change.
                    Linux public fifo(7) documents RDWR success but POSIX leaves
                    it undefined; qualify actual Darwin behavior, claim only
                    these profiles and leave actual Linux result to remote CI.
                  Native v2 rc=1 only at receipt persistence after both actual
                    children/EOF/closure assertions succeeded: nonexistent
                    store.atomic_json corrected to public Directory.create_file.
                    Both initial failure logs retained. Native v3 rc=0/stderr0:
                    blocking RDWR opens/closes on Darwin; named mode0600/nlink1/
                    same-volume FIFO identity unchanged; actual shell opens read
                    end and publishes ready before held endpoint closes, EOF/0
                    and all two monitored children/groups/controller consumed.
                    Receipt target/harness-gateway-probes/lifetime-pipe/
                    2b0d510ea6474b3392b50ac0b6438659/native-receipt.json2479B,
                    SHA9363ac0af0b1a95576eca3c3ae237c2a45c1379040fe94a13b0dd354e1bac4b5.
                    Shell script uses builtins only; process-tree/peak/hard limits
                    remain unqualified. No live provider/legacy repair claim.
                  Acceptance: actual held FIFO/native read+EOF/no fork, live guard
                    prevents premature stub exit; closure/Drop ends uncancelled
                    owned attempt and actual child reaping verified. Focused offline
                    adapter tests/native observation/strict clippy/fmt/book pass.
                  Verification complete: strict clippy consumed81969/rc0 (2m16s),
                    cargo clippy -p reasonbraid-adapter --all-targets --locked --
                    -D warnings; fmt/book/pages/docpaths pass. Full offline adapter
                    suite81249 consumed0/93passed/0failed/0ignored; native ps
                    observations preserved. Final book-binding37021 consumed0,
                    map1/certification9 pass against final prose.
                  Ledger containment owned before mutation: final DEV_NOTES
                    check rc1 measures722B remaining under76000B, below p90
                    entry1256B (60 commits). Extend this leaf to lossless dev-notes
                    rotation via rotate_changelog.py --ledger dev-notes --plan /
                    --apply and recheck; never raise caps or retire evidence.
                  Active-index reconciliation owned: docs/TASK_TREE.md still
                    says TLS fixtures and complete images follow despite those
                    later leaves being done. Replace its accumulated history row
                    with the actual next frontier and concise current summary;
                    full historical evidence stays in this tree/canonical records.


                  - [x] **ROOT CAUSE** — source-rooted legacy infinite abandon
                    busy loops need cleanup independent of adapter lifecycle;
                    recorded PID fallback can be stale. No foreign signal observed.
                    Native RDWR/read-ready/EOF control consumed; compile E0432
                    test feature gap rooted and first950B log retained/repaired.
                  - [x] **ADDRESSED** — private test-held FIFO/opt-in shell read
                    gives EOF without adapter cancel; three actual controls pass,
                    live-before/EOF/stream-end/reaped-after. Fixture mode/device/
                    named-held identity checked; success family empty. This leaf
                    qualifies guard only; legacy removal stays owned by .5.2.
                  - [x] **NO REGRESSION** — project_env.py cargo test -p
                    reasonbraid-adapter --locked --no-fail-fast rc=0, test result:
                    ok;93 passed/0 failed/0 ignored across11blocks. Codex22/Claude14/
                    library20/conformance4/bench5/map1/fake13/bounds5/cert9/doc0.
                    Strict cargo clippy -p reasonbraid-adapter --all-targets
                    --locked -- -D warnings rc=0; fmt/book/pages/docpaths/ledger0.
                    Final book embedding map1/cert9 rc0, no provider/VM or skips.
                  - [x] **FIX / LOCKSTEP** — book behavior/example scope and
                    canonical/INDEX/MEMORY/live/tree aligned; active-index stale
                    future clauses removed with history retained in this tree.
                    Lossless dev-notes29th rotation32retired/74kept/63214B before
                    added note restores derived12560B runway; threshold unchanged.
                    No SDK/production adapter/new package/category/G6/G7 change.
                  Tool output: native v3 rc0/stderr0/two children consumed;
                    full adapter test result ok.93passed/0failed/0ignored/rc0;
                    final book binding10passed/0failed/0ignored/rc0; clippy Finished
                    dev/rc0; make book/pages/docpaths/ledger0. Legacy stale PID
                    stderr remains, deliberately not claimed repaired here.
                  Evidence: target/peer_harness_lifetime_native_v3.json/.stderr,
                    native_probe.py/clippy_first.log/clippy_final.log/
                    adapter_tests_final.log/book_bindings_final.log/fmt_final.log/
                    book_final.log/pages_check_final.log/ledgers_final.log/
                    final_proof.json same lifetime prefix; private receipt above.
                  promotion: docs/decisions/2026-10-04_test-lifetime-pipes-own-failure-cleanup.md.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.5.2`
                  Status: `done`
                  Goal: adopt the qualified guard in both abandonment tests and
                    the shared-operation test, remove every bare-PID kill fallback,
                    verify actual independent cancellation and failure cleanup,
                    then close .5 and resume host response admission .3.2.
                  Also own bounded PID-read startup: current pid_of and Claude
                    loops can wait indefinitely if a stub stops reporting its
                    PID. Add explicit timeout so missing-output failure drops the
                    guard; preserve termination assertions before guard closure.
                    Qualify unwinding endpoint cleanup while adapter stays live.

                  R0717 scope owned before mutation: adapter Codex/Claude tests,
                    shared conformance stubs and lifetime helper only as needed;
                    adopt per-attempt guards, remove three external kill blocks
                    and both now-unused infinite abandon branches (all test call
                    sites enumerated with rg). Add bounded PID startup/read-only
                    reaping observation and actual controlled-unwind cleanup while
                    adapter remains live; no guard closes before tested termination.
                    Check first child stopped/reaped and second still live before
                    independent cancel. Preserve stub OnceLock ordering, runtime
                    same-volume fixture behavior, production adapter/SDK/package
                    versions. Own target/peer_harness_adoption_* logs/proof, all
                    focused Rust lint/full adapter/native ps/fmt/book/live/canonical
                    checks and per-leaf commit workflow. No synthetic hold becomes
                    production/provider authority.
                  Edit defect owned before repair: diff shows removal selected
                    from abandon to the default case, deleting neighboring stub
                    scenarios too (97lines rather than two small branches). No
                    runtime test launched. Retain incorrect candidate source and
                    consume lint67173 before restoring those cases exactly from
                    HEAD, remove only abandon through its first case terminator,
                    then rerun strict lint/full suite on corrected frozen inputs.
                    First lint67173 consumed0/9m07s, not final evidence. Corrected
                    stubs remove13 lines only; neighboring Claude comment restored,
                    no unrelated fixture case removed. Prior log retained as
                    target/peer_harness_adoption_clippy_first.log.
                  Minor helper documentation defect also owned: Claude's present
                    function carries the prompt-user-content comment, unrelated
                    to its read-only process-table check. Move it to the actual
                    prompt test and document present accurately before final
                    frozen runtime verification; preserve all assertions.
                  Final corrected strict lint4070 consumed0/30.40s: cargo clippy
                    -p reasonbraid-adapter --all-targets --locked -- -D warnings;
                    fmt/book/pages/docpaths pass. Full offline adapter suite59259 with
                    native ps observation consumed0/95passed/0failed/0ignored;
                    frozen corrected sources and current book unchanged. Both
                    new controls and all three adopted lifecycle paths pass.

                  - [x] **ROOT CAUSE** — R0715/R0716 passing runtime logs
                    expose No such process after successful cancel; source census
                    finds three external kill blocks on recorded numeric PIDs.
                    Infinite abandon cases require independent cleanup; R0716
                    actual held-FIFO proof qualifies it. No foreign signal observed.
                  - [x] **ADDRESSED** — final actual native suite passes both
                    abandonment reaping assertions, first-only shared Drop/second
                    still-live/cancel+drain reaping while endpoints stay held.
                    Actual controlled-unwind EOF/reaping and synthetic silent PID
                    bound pass; source has zero external kill blocks/two unused
                    abandon branches removed. Expected private panic FIFO retained,
                    every ordinary lifetime fixture removed; no PID signal fallback.
                  - [x] **NO REGRESSION** — project_env.py cargo test -p
                    reasonbraid-adapter --locked --no-fail-fast rc=0, test result:
                    ok;95 passed/0 failed/0 ignored/11blocks. Codex24/Claude14/library20/
                    conformance4/bench5/map1/fake13/bounds5/cert9/doc0; no stale kill
                    stderr or skipped assertions. Strict cargo clippy -p
                    reasonbraid-adapter --all-targets --locked -- -D warnings
                    consumed4070/rc0/30.40s; fmt/book/pages/docpaths/ledger0.
                  - [x] **FIX / LOCKSTEP** — canonical/INDEX/live/MEMORY/tree and
                    final compiled book describe actual guard-held assertions and
                    failure cleanup. Closing .5 resumes host admission .3.2;
                    production adapters/SDK1/packages/categories/G6/G7 unchanged.
                    Initial overbroad fixture edit caught by diff before runtime,
                    exact13-line correction/all other cases preserved; first
                    rejected source and lint logs retained, final inputs pinned.
                  Tool output: full test result ok.95passed/0failed/0ignored/rc0;
                    three adopted paths/two new controls pass; Codex24/5.00s,
                    Claude14/1.09s; strict clippy Finished dev/30.40s/rc0;
                    fmt/make book/pages/docpaths/ledger rc0. Source hashes unchanged
                    since final compile; intentional mode0700 directory/0600 FIFO/
                    one link/repository device-owner retained, no content read.
                  Evidence: target/peer_harness_adoption_adapter_tests_final.log
                    SHA94dff9b807ace305dd75c198e9f7ce8cb8a152986e3fd955d216f58992a98714;
                    clippy_final.log SHA696e95e206830cf44a4043d49e09d4251f7b0a3d9cb2ed07212613b66105ec4e;
                    stubs_edit_first.rs/stubs_corrected.rs/clippy_first.log/
                    clippy_before_comment.log/fmt_final.log/book_final.log/
                    pages_check_final.log/docpaths_final.log/ledgers_final.log/
                    compile_inputs.json/retained_fixture.json/final_proof.json
                    same adoption prefix. Retained panic fixture:
                    target/adapter-lifetimes/codex-unwind-01a10656-2b72-7a80-b422-9abd3e10072c/lifetime.fifo.
                  promotion: docs/decisions/2026-10-04_lifecycle-tests-retire-stale-PID-signals.md.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.7`
                Status: `done` — REPAIR-0721.
                Priority: P1, after .6.2.2 and before live/cross-domain execution.
                Goal: qualify/fix cached-BEGIN recruitment expiry in guarded
                  card import and call-row-locked remote join, both directions.
                  ROADMAP6.6/20.10/25, ADR-026, canonical guard/time contracts,
                  callers and profiles/recruitment/authority chapters reviewed.
                  HEAD7c42c8ad clean216ahead/brief0/untracked1/handoff OK before
                  activation. Four shipped card rungs are digest/compatibility/
                  allowlist/capability, not signatures; R0720's signed-import
                  limit wording corrected to portable-card workflow here.
                Ownership before mutation: shared bounded pg_blocking_pids/DB
                  clock observer, three public import and three join controls;
                  construct server/client before locks. Change one fixture expiry
                  only after observed BEGIN/wait; assert BEGIN < expiry < clock,
                  inspect actual effects. Original helper exact HEAD/baseline
                  test patch/367 pins frozen before qualification and retained.
                  Snapshot wording correction, public finite-positive strengthening,
                  DEV rotation and hidden-target book limitation each owned here
                  before mutation. Do not pivot while dirty.
                Acceptance:
                  - [x] **ROOT CAUSE (WHY + WHERE)** — original now() helper,
                    four actual stale-BEGIN effects: cards10pass/2desiredfail,
                    profiles105pass/2desiredfail, rc101/zero ignored/filtered.
                    Each direction separately expired during actual witnessed
                    origin guard/call-row wait. Imports200/create roles1/imports1;
                    joins200/store join_request1/local roles0. Live pairs pass.
                    All367 baseline pins match; independent identity-checked
                    PG16 read-only clock probe rolls back, now fixed and later
                    statement time advances. Initial probe-key assumption stopped
                    before BEGIN and corrected from actual owned process identity.
                  - [x] **ADDRESSED (verified)** — both helper predicates use
                    statement_timestamp(), one bilateral instant after preceding
                    waits. First and final actual cards12/profiles107/federation6
                    all125 pass, zero failed/ignored/filtered. New final positives
                    publicly propose finite future expiry with actual non-NULL
                    pair precondition; negative proposal payloads unchanged.
                    Status/recruitment/exact tenant binding remain required.
                  - [x] **NO REGRESSION** — cargo clippy --locked -p reasonbraid-server --all-targets -- -D warnings passed0, final session69671 consumed (11m02); first78325 also0.
                    Full server library293pass/four declared ignores: three schema
                    writers and parent-driven environment probe, zero filtered.
                    Final production non-doc bytes exact to first repaired run;
                    unchanged schema/library inputs justify reuse. Final367 pins
                    match. No interface/wire/SDK/schema/pool-helper/guard redesign.
                  - [x] **FIX / LOCKSTEP** — profiles/recruitment/authority book
                    explains post-wait expiry, no effect on refusal, finite live
                    continuity and request without automatic seat. Stale built-
                    feature sentences, transaction-wide snapshot claim and
                    unsupported hidden-target guarantee corrected. READ COMMITTED
                    refreshes later statements; bilateral rows share a statement
                    snapshot and writes commit atomically. Import guards order
                    direction writers; remote join gains no tenant guards here.
                    fmt/book/pages pass; live/decision/tree records synchronized.
                Durability/cleanup: target/peer_recruitment_time_proof.json
                  pins complete original/repaired/final source banks, exact suite
                  logs, clock/effects and native diagnostics. All required jobs
                  consumed. Failed clusters retained stopped, PG57293/57254 absent,
                  ports57513/57505 refused; both successful clusters removed,
                  PG26658/91964 absent and ports58671/60575 refused independently.
                  Native compiler sample73199 consumed0:884 worker hits at
                  proc-macro dlopen/mapSegments/fcntl, main joins worker; handles
                  and PID-filtered log add no exact pending file/kernel reason or
                  whole17m26/18m04 attribution. Native test setup remains .3.8.
                Live containment: DEV rotation30 retired24/kept55 at unchanged
                  threshold76000. Every retired full body equals HEAD; exact74781B
                  pre-ledger reconstructs, retained54 historical bodies unchanged.
                  Initial runway gate1219 < derived p901394 reproduced; rotated
                  runway restored. Proof target/peer_recruitment_time_dev_rotation_proof.json.
                Follow-ups: P1 runtime-unqualified remote-join revocation .3.9
                  next after clean commit, then hidden-call equivalence .3.10,
                  then late-receipt/report/journal children. No demonstrated
                  disclosure/revocation effect, blanket federation fix, live
                  provider/billing/deployment or card-signature claim.
                promotion: docs/decisions/2026-10-04_recruitment-expiry-is-evaluated-after-waits.md.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.9`
                Status: `done` — REPAIR-0724.
                Priority: P1, immediately after clock .3.7 clean commit and
                  before late-receipt .6.2.3.1; never pivot while dirty.
                Goal: qualify remote join agreement revocation ordering.
                  Post-read gap qualified in .3.9.1 and repaired in .3.9.2.2. Original respond core
                  owns a shared call-row lock, reads bilateral agreement, awaits
                  mint_card on the pool and writes join_request; it declares no
                  tenant guards. Direction verbs own their tenant Exclusive
                  guards. A direction may therefore revoke after the helper read
                  and return before the old-consent request commits its card.
                  No local grant/panel-seat or external-deployment defect claimed.
                Reproduction/impact: public offered foreign Join, observe a
                  test-owned wait after allowlist/before response INSERT, then
                  public revoke each direction separately. Inspect actual writer
                  completion order, request/card row and both authority scopes;
                  the actual completion order/effect is qualified in child .1.
                  Overlap alone is not classified as an unauthorized effect.
                Acceptance: immutable actual PG baseline and independently
                  observed waits/commit order, live and writer-first controls;
                  if confirmed, canonical predeclared complete tenant guards
                  before call-row/read/write, with exact respondent/call binding
                  recheck and no guard upgrade/order inversion. Preserve HTTP/MCP
                  core, local responses, typed foreign refusal/no disclosure,
                  request vs seat and card contracts. Full affected public
                  profiles/cards/federation controls, strict server/library,
                  fmt/book/live docs and clean per-leaf commit. Clock .3.7 remains
                  isolated; native setup .3.8 remains after receipt/journal.

                Recovery/ownership before mutation (2026-10-05): HEAD12b487f0
                  clean217ahead, hooks0/brief0/untracked1/native handoff OK.
                  ROADMAP6.6/20.10/25, ADR-026/015, authority transaction/guard
                  contract, shared HTTP/MCP core, direction writers, candidate/
                  card/response interfaces and current book recovered. Contract
                  requires complete predeclared guards before domain-state access,
                  held through atomic writes; not every overlapping revocation is
                  a defect. Qualify writer completion while a request's actual
                  INSERT is blocked after its agreement/card read, and writer-
                  first/live controls. Own five new public profiles controls and
                  bounded native PG observer; production exact HEAD until actual
                  baseline consumed. Freeze source/test/log inputs. If confirmed,
                  response-first guard ordering allows request commit then revoke;
                  writer-first must refuse without a card/request/local identity.
                  Resolve possible origin-bound third tenant before any repair;
                  no sequential guard upgrades or pool-read binding assumptions.
                  Own correction of federation_admin's stale import-one-key module
                  comment to current two-key contract; no direction behavior here.

                Historical baseline launch (now consumed101): session36334/run-vkuzk44s, native PG19107/
                  port61884/Cargo19386; production api/direction/recruitment exact
                  HEAD,367 immutable inputs and test patch retained in
                  target/peer_recruitment_revocation_proof.json. Five public
                  controls use an actual table SHARE lock to witness the request
                  INSERT after consent/eligibility/card read, then observe actual
                  writer completion or blocking on that backend. Consume both
                  HTTP tasks before desired-order assertion; no duration oracle.
                  Third-scope recovery: respondent_candidate resolves role_execution
                  and origin-bound imports can use a node in a third tenant;
                  view reads both respondent/origin directions. Any repair must
                  include immutable routing metadata for that scope and recheck
                  exact bindings under the complete guard set, not assume two.

                Sample consumed0: session55212, owned rustc20097/Cargo19386;
                  current sample3984 loader mapSegments/fcntl hits, main4007
                  pthread_join hits. Exact identity/sample/log hash pinned in
                  target/peer_recruitment_revocation_proof.json. No exact pending
                  file/kernel reason or whole elapsed attribution; baseline36334
                  compilation then pending; final15m45 compile/110pass/two desired-order failures in child .1. Ordering verdict is the guard
                  contract: response-first may commit then writer; writer-first
                  must refuse. Overlap alone is not an unauthorized-effect claim.
                Adjacent comment correction owned before mutation: role_tenant_in_tx
                  says one snapshot when a route gates existence then writes.
                  When reusing that connection-bound lookup for guarded card
                  minting, state statement snapshot/atomic transaction precisely;
                  no isolation or global helper-interface change required.

                Repair dependency recovered with tools before mutation:
                  close_call (api.rs7270) acquires call row Exclusive before
                  authorize_guarded/authorize_tenant_admin on separate pool
                  transactions. A response repair that holds tenant guards before
                  waiting on that row introduces the opposite lock order. A queued
                  Exclusive direction writer can make shared acquisitions wait;
                  no actual deadlock qualified yet. Close also ranks origin-bound
                  joiners with foreign-node facts. Do not patch the response alone
                  or assume call-row serialization orders consent writers.
                  This expands beyond the original safe clock-adjacent slice.
                  Refine this same tree into qualification then complete ordering
                  repair children, commit each. Parent still owns the repair to
                  resolution; no task-tree pivot, abandoned defect or check-in.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.9.1`
                  Status: `done` — REPAIR-0722.
                  Goal: consume immutable post-read revocation baseline and
                    publish exact qualified order/effects, restore temporary
                    controls byte-exact to HEAD, commit this qualification before
                    complete ordering repair .3.9.2. Originally owned by parent
                    .3.9 before test mutation; child refines ownership before closure.
                  Acceptance:
                    - [x] **ROOT CAUSE (WHY + WHERE)** — exact HEAD production:
                      response holds call row Shared, not tenant guards; direction
                      writers own their tenant Exclusive. Actual INSERT wait proves
                      consent/eligibility/card reads preceded public revoke. Each
                      direction revoke200/revoked1 finishes while INSERT held;
                      after release join200 stores card/request1/local roles0.
                      Exact backend92132/92156, query/committed directions/effects
                      in retained command log/master; no duration oracle or
                      unauthorized-overlap/local-grant/live execution inference.
                    - [x] **ADDRESSED (verified)** — qualification consumed101:
                      110pass/two desired failures/zero ignored or filtered/69.63s.
                      Existing107 and both writer-first/live positives pass.
                      All367 pins match. Parent .3.9 repair remains active; complete
                      close/response/third-scope guard ordering .3.9.2 next, rather
                      than claiming this measurement fixed the implementation.
                    - [x] **NO REGRESSION** — temporary profiles tests restored
                      byte-exact to HEAD12b487f0; all Rust/test/schema/migration/
                      Cargo diffs empty. R0721 final cargo clippy --locked -p reasonbraid-server --all-targets -- -D warnings consumed0, server library293/four declared ignores and125 actual PG pass on restored production/test inputs.
                      No new Rust check or green desired-order verdict claimed.
                    - [x] **FIX / LOCKSTEP** — book states measured drain limit,
                      writer-first/live behavior, request vs authority/seat, next
                      repair ownership. Live/changelog/dev/memory/tree/decision
                      records synchronized; categories/G6/G7/G8 unchanged.
                  Durability: target/peer_recruitment_revocation_proof.json
                    pins original sources, full patch/log/effects and367 bank.
                    Failed run-vkuzk44s retained stopped; native PG19107 absent,
                    port61884 refused independently. Baseline36334 consumed101,
                    sampler55212 consumed0; no required jobs remain. Compiler
                    15m45, sample3984 loader hits/main4007 join hits; no exact
                    pending file/kernel reason or full-span attribution.
                  promotion: docs/decisions/2026-10-05_remote-join-can-commit-after-direction-revocation.md.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.9.2`
                  Status: `done` — REPAIR-0724.
                  Goal: qualify/repair consistent guard-before-call-row ordering
                    for close and response, including complete call/respondent/
                    origin-node scope metadata and guarded binding rechecks.
                    Original inversion qualified in .9.2.1; complete repaired order
                    qualified in .9.2.2, including both close outcomes.
                  Acceptance: response-first and writer-first bilateral controls,
                    actual close/response/queued-writer ordering with bounded
                    cleanup, public origin-bound third-scope control. Canonical
                    predeclared strongest modes, no guard upgrade or connection-
                    pool authority reread; borrowed-connection admission/mint/write
                    in atomic guarded transaction, preserve typed HTTP/MCP/local
                    responses, close audit/eligibility/minimum/panel semantics.
                    Recover maximum-panel/guard-cap contract; split additional
                    bounded children if required rather than hide a scope limit.
                    Actual profiles/cards/federation/MCP and adjacent ordering,
                    strict server/library/fmt/book/live docs, clean commit. Parent
                    .3.9 closes with verified .9.2.2; separate follow-ups retain owners.

                  Recovery 2026-10-05 before further mutation: DOC0279be63ef18
                    clean219ahead/brief0 untracked/hooks0/native handoff OK.
                    Relevant roadmap/ADR/transaction/call/candidate/card/admission/
                    profiles/card public controls and book read; scoped ownership
                    confirmed. No source change yet. Eight canonical guards are
                    a hard operation bound; open-call min>=1/max>=min has no
                    tenant-scope/panel upper limit. Closing ranks all local joins,
                    which can name distinct imported origin-node tenants. Any
                    guarded close design must explicitly handle more than eight
                    related scopes without raising the primitive limit, silently
                    dropping candidates or reporting an incidental500. No actual
                    over-limit public behavior or deadlock qualified from source.
                    Split child .1 immutable existing close-order qualification
                    from .2 complete implementation/controls before mutation.
                    Scope policy reviewed in .2, book and durable decision required.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.9.2.1`
                    Status: `done` — REPAIR-0723.
                    Goal: qualify original public close's call-row ownership while
                      its separate authority transaction waits on a canonical
                      tenant guard; preserve exact immutable inputs and restore
                      temporary controls before clean qualification commit.
                    Ownership before mutation: two actual profiles controls, both
                      a panel success and a minimum refusal. All HTTP clients/
                      servers/fixtures before held guards, canonical production
                      primitive compiled exact in test, actual blocking backend/
                      query observation and NOWAIT call-row probe. Start actual
                      late public response and observe its row-or-guard blocker,
                      release all fixture ownership and consume all HTTP/holder
                      jobs before desired row-before-guard assertion. Inspect
                      response/panel/status and admission records, no duration
                      oracle or asserted future-patch deadlock.
                    Acceptance: bounded actual wait/result/effect baseline, source
                      bank/patch/full logs, adjacent original profiles pass, test
                      restoration byte-exact, book/live/tree/docs sync and clean
                      per-leaf commit. Parent retains complete verified repair.
                    Baseline launch owned/immutable: session12635, cluster
                      target/pg-tests/run-y4wof0ib; PG22691/port63619/Cargo22710,
                      compiler22727. Exact five production paths equal HEAD;
                      367 frozen inputs. Two actual controls, now consumed101.
                      Proof target/peer_recruitment_close_guard_proof.json and
                      target/peer_recruitment_close_guard_baseline.log. Sampler5755
                      consumed0; four-second current3567 loader mapSegments/fcntl
                      hits/main3567 pthread_join hits. No exact pending file/kernel
                      cause or whole22m06 compilation attribution. Baseline12635
                      consumed101 before byte-exact restore. Supplemental exact-file
                      inventory95436 consumed0, no process termination performed.
                    Durability defect owned before artifact creation2026-10-05:
                      R0722's temporary producer exists only as ignored target
                      patch; immutable bytes/full receipts qualify that run but
                      do not meet claim-policy tracked-producer durability. P1,
                      repair in this qualification leaf before publishing further
                      baseline claims. Track exact historical R0722 and current
                      close-baseline patch inputs under docs/tasks/artifacts/peer-collab,
                      verify byte identity and public git-apply checks against
                      exact restored base, document reproduction/expected negatives.
                      Preserve normal source byte-exact; repair .9.2.2 later makes
                      green runtime controls part of the ordinary tracked suite.

                    Acceptance closure:
                      - [x] REPRODUCE/CAUSE: actual public panel-success and
                        minimum-refusal cases both wait at canonical guard SELECT
                        FOR SHARE on separate admission backends. NOWAIT call-row
                        probe55P03 and late public response waiting on outer
                        backend prove row ownership precedes admission's guard.
                        Guard holder touches no call row; no duration oracle or
                        demonstrated future-patch deadlock claim.
                      - [x] ADDRESSED/qualification: actual109 profiles controls,
                        107pass/two desired row-before-guard failures/0ignored/
                        0filtered/70.17s. Both holder/HTTP jobs consumed before
                        desired assertion. Success200/panel1/late409; minimum409/
                        no panel/callopen then late200/response1. Both retain2
                        admissions. Parent still owns complete implementation.
                      - [x] FIX/durability: exact historical10467B/current9926B
                        producers tracked under docs/tasks/artifacts/peer-collab,
                        README reproduction/expected negatives. Public git apply
                        --check/apply against exact base files both0; reconstructed
                        source hashes match frozen baselines. R0722 producer gap
                        closed; local full logs/receipts remain machine-local.
                      - [x] NO REGRESSION: all367 frozen pins match; temporary
                        profiles controls restored exact HEAD, all crates/migrations/
                        Cargo diffs empty. All321 R0721 qualified source inputs
                        rehashed exact: cargo clippy --locked -p reasonbraid-server
                        --all-targets -- -D warnings consumed0, library293/four
                        declared default ignores and125 actual PG reused on
                        restored source. No new lint/library or green negatives
                        claimed. Stopped failed cluster target/pg-tests/run-y4wof0ib
                        retained; native PG22691 absent/port63619 refused61.
                      - [x] LOCKSTEP: book distinguishes atomic call writes from
                        separate admissions, states measured ordering and both
                        preserved outcomes; live/changelog/dev/memory/tree/decision/
                        producer README synchronized. Standing16-row table/G6/
                        G7/G8 unchanged; fmt/book/pages/links/docpaths/ledger0.
                    Evidence: target/peer_recruitment_close_guard_proof.json,
                      original command archive and tracked producer pair. All
                      required jobs consumed; complete repair .9.2.2 next. P1
                      open admission/fan-out follow-up .3.14 then hidden .3.10;
                      no abandoned defect or live authority/spend qualification.
                    promotion: docs/decisions/2026-10-05_close-locks-the-call-before-authority.md.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.9.2.2`
                    Status: `done` — REPAIR-0724.
                    Goal: complete guard-before-call-row close/response repair,
                      minimal complete routing metadata with guarded exact binding
                      recheck, connection-bound admission/card mint/writes and
                      deliberate scope-limit policy. Preserve minimum/ranking/
                      panel/audited-domain-refusal semantics and error precedence.
                    Acceptance: actual both-direction post-read/writer-first/live,
                      close/response/queued-writer, origin-node third-scope and
                      scope-cap controls; full affected HTTP/MCP/local suites,
                      strict server/library/fmt/book/decision/live docs and clean
                      commit. No partial response-only repair or guard upgrade.

                    Implementation ownership/decision before mutation2026-10-05:
                      HEAD5212a7cf clean220ahead, brief0/untracked1/hooks0/native
                      handoff OK. Relevant roadmap/ADR/authority/call/profile/card/
                      HTTP+MCP/book interfaces and exact public baseline producers
                      recovered; no missing synthetic access. Own a private API
                      transition module to keep routing/guard orchestration clear,
                      existing HTTP wrapper/MCP core entrypoint unchanged. Canonical
                      transact_with_error/default Limits, complete unique sorted
                      guards before call row; no pool reads or nested authorize
                      transaction in callbacks, no guard upgrade or automatic
                      retry after uncertain commit. Correct already-owned stale
                      federation_admin/role_tenant_in_tx comments in this slice.
                      Derive minimal call/role/import/node tenant routing metadata
                      before guards; re-resolve guarded bindings before policy.
                      Response Shared across required scopes; close call-tenant
                      Exclusive stabilizes local responses, origin/node scopes
                      Shared. Changed bindings outside held scopes refuse409 with
                      no protected effect; explicit caller retry, no automatic
                      reroute/commit-uncertainty ambiguity.
                      Scope-cap policy: do not cap participant count or silently
                      truncate joiners. Over-eight close scopes use ONLY the call
                      tenant guard to admit the initiator/owner, then a typed400
                      invalid_command refusal without foreign policy/candidate
                      evaluation or panel write; retain admission records. Under
                      held call-tenant exclusion, recompute current routing scope
                      cardinality so the refusal/covered set is current. Unauthorized
                      callers receive the existing authority refusal. Document
                      the new operational bound and qualify8/9/deduplicated/local
                      larger-panel controls before closure; no primitive-cap raise.
                      Close callback commits recorded authorization/domain refusals
                      as a successful typed business-result value; SQL errors exit
                      as errors and roll back all provisional writes. Preserve
                      two admission checks on named initiator; do not swallow the
                      tenant-owner admission's storage errors as old is_ok did.
                      Sample database clock after guards/call-row wait for live
                      authorization/deadline/candidate evaluation, preserving finite
                      agreement statement-time read and queued presence follow-up.
                      Factor pure card construction shared with GET, new borrowed-
                      connection mint uses current_profile_in_tx/role_tenant_in_tx;
                      no wire/digest/schema/version/GET export semantics change.
                      Own complete public regression controls from tracked producers,
                      actual queued writer/close/response, origin-node third scope,
                      binding drift, scope cap, committed minimum-refusal audits,
                      admission/write failure rollback. Recheck local-only binding
                      of close joiners, including legacy foreign-kind-join fixture
                      (current API cannot create it; historical population/runtime
                      effect not asserted). Imported local role on foreign node
                      stays eligible under effective origin consent. Preserve
                      ordinary local responses and HTTP/MCP typed equivalence.

                    Additional ownership before mutation2026-10-05: source review
                      finds the HTTP retirement middleware runs before a response
                      waits for its authority guard, while non-participating kinds
                      skip respondent_candidate's fresh retirement read. The public
                      Rust MCP core also lacks that middleware. Historical/runtime
                      reachability or effects not yet qualified. Own the borrowed
                      retirement recheck for every response kind under the declared
                      respondent scope, unchanged typed retirement refusal, actual
                      queued-retirement/decline and public MCP controls. Keep quota
                      admission semantics separate. Own the ordinary regression
                      module under tests/support/recruitment_guards.rs, retaining
                      the tracked baseline inputs and adapting wait observations to
                      guard-before-row order; no production pause hook.
                      Also own respondent_candidate's source-only swallowed SQL
                      error (.ok()?); both call sites are in this transition
                      module. Propagate storage failures through the guarded
                      transaction rather than reporting absent enrollment; qualify
                      actual audit/panel failure rollback, no prior runtime impact
                      inferred from the source.
                      Book review also owns the opening example's unsupported
                      expression all/capability shape and overly broad eligibility
                      claim: use the current typed scope/capabilities/interests/
                      presence_states fields; participation kinds re-resolve
                      eligibility, every kind checks enrollment/retirement/window.
                    Pre-test qualification correction: source review finds the
                      scope fixture's visibility_profile display_label is shared
                      by all origins; public card import would correctly refuse
                      the second different origin as LabelTaken before exercising
                      the bound. Verified owned runner75010 interrupted through
                      published SIGINT cleanup, job1663 consumed130 before tests;
                      all369 input hashes unchanged. No qualification claimed.
                      Own distinct public-written/attested origin labels and fresh
                      immutable rerun. Receipt/logs retained under
                      target/peer_recruitment_guards_pretest_proof.json.
                    Diagnostic ownership: current corrected build's rustc82991/
                      cargo82987 remains sleeping at11m, no test result. Read-only
                      four-second native sample76097 awaits symbol processing;
                      initial premature reader found no output and qualified nothing.
                      Own bounded current compiler FD/memory-pressure diagnostics
                      in target/peer_recruitment_guards_*; no whole-span/kernel/file
                      attribution without evidence. Interrupted runner/cargo/rustc
                      75010/75058/75147 independently absent, PG75026 absent and
                      loopback49331 refused61. No source mutation during job49900.
                    Corrected-fixture build consumed101 before tests: two E0308
                      literals passed to internal_with_log(String), tenant/thread
                      error paths. All369 hashes match. Own .to_owned conversions,
                      candidate-query storage fault control and robust queued-close
                      observation (either direct fixture or queued reader blocker),
                      then fresh immutable qualification. PG82968/cargo82987/
                      rustc82991 independently absent,49420 refused61. Optional
                      sampler30018 never wrote a usable stack; exact SIGINT failed
                      to end symbol processing, reverified SIGTERM/tool76097
                      consumed143. Do not infer a sampled loader/kernel/file result.
                      Retain run-bx1ex8tc, full logs/source/error/diagnostic metadata
                      target/peer_recruitment_guards_compile_error_proof.json.
                    Actual corrected-source profiles run consumed101:122pass/
                      2fixture failures/0ignored/0filtered/73.86s, compile1m25.
                      Both NOWAIT probes available, actual guard-before-row graphs;
                      success/minimum preserve2 admissions. Both direction waits/
                      writer-first/live, third scope, queued writer, new-origin retry,
                      cap8/9/dedup/local10, tenant drift, candidate storage500 and
                      audit/panel rollback controls pass. Retired HTTP403/no row
                      checks pass before MCP fixture hits duplicate seeded principal
                      quota23505. Legacy fixture lacks response_id23502 before close.
                      Own update of existing quota and schema-complete legacy row,
                      then full-six-suite rerun. Library emits unused call_locked
                      warning: lib.rs112 makes recruitment private and only exposes
                      two cap constants. No caller remains; own removal of obsolete
                      unscoped locking helper, keep tenant-bound helper and external
                      HTTP/MCP interfaces. No lint suppression or alternate unguarded
                      transition retained. All369 inputs match; run-uqr2z940 retained
                      stopped, native PG45882/cargo45899/sampler30018 absent and
                      port49867 refused61. Preserve full result/log/proof under
                      target/peer_recruitment_guards_fixture_error_proof.json.

                    Final runtime qualification consumed2026-10-05: six actual
                      PG suites179pass/0fail/0ignored/0filtered: profiles124
                      (107 existing plus17 ordinary controls), cards12,
                      federation6, MCP write7, retirement8, authority22. All369
                      frozen inputs match. Success/minimum NOWAIT probes available;
                      close waits on the guard before owning the call row, late
                      response waits on the guard and both retain2 admissions.
                      Actual retired MCP decline refuses without a domain row;
                      its separately admitted quota use remains1, not a completed
                      active-principal gate qualification (.3.17 owns proposals).
                      Successful run-r6kzp_52 removed by runner, exact workspace
                      PostgreSQL process absent and50619 refused61 independently.
                      Master target/peer_recruitment_guards_proof.json; native
                      absence target/peer_recruitment_guards_pg_absence.json.
                      Strict all-target server Clippy18451 still running, no
                      reported failure; library, final docs/gates/commit pending.
                    Bounded current lint diagnostic consumed2026-10-05:
                      two exact clippy-driver executable/crate matches sleeping
                      at28m18/0percentCPU. Initial substring reader included its
                      own shell, corrected to executable token before preserving
                      result. One-second/100ms sample of exact40662 ended only
                      its owned sampler13466 after25.018s, reaped signal15; tool
                      82941 consumed0, no output stack. Required lint untouched.
                      Process/sample receipts in target/peer_recruitment_guards_
                      clippy_process.json/clippy_sample_proof.json; no file/kernel
                      or full-span attribution, .3.16 retains root ownership.
                    Rendered-book defect owned before correction2026-10-05:
                      source-valid producer hyperlink is rewritten to
                      ../../../docs/tasks/artifacts/peer-collab/README.html,
                      outside the served book with no matching HTML target.
                      Keep the tracked repository-relative producer path as text;
                      rebuild and inspect the actual rendered paragraph. No
                      fabricated published URL. Also qualify scope examples as
                      origin-bound execution and mark example dates illustrative.
                    Adjacent source-comment defect owned2026-10-05:
                      api.rs respond_to_call wrapper still describes eligibility
                      checks for every response, although non-participation kinds
                      intentionally skip candidate eligibility. Correct to fresh
                      enrollment/retirement/window for all kinds and eligibility
                      for join/conditional_join after pending compiler consumption;
                      qualify final source with strict lint/library/fmt. No runtime
                      behavior change or additional integration replay required
                      solely for this comment correction.
                    First strict server all-target Clippy18451 consumed0,43m56.
                      Corrected the owned API wrapper comment after consumption;
                      exact single-comment replacement reconstructs current API
                      from retained runtime-qualified bytes. All other Rust pins
                      match; final strict40712 running, library next. No PG rerun
                      or changed executable behavior claimed for that correction.
                    Related book-claim correction owned before mutation:
                      authority/glossary currently promise retired refusal on
                      every route. The actual Rust MCP decline control proves the
                      separate gate admits quota1 before handler retirement refusal;
                      .3.15/.3.17 source-only handler wait/proposal limits are owned.
                      Narrow blanket text to actual early HTTP middleware plus
                      guarded response recheck; mark remaining runtime qualifications
                      in authority/glossary/profiles/MCP beside their contracts.
                      No unmeasured post-retirement profile/proposal effect claimed.
                    Final strict all-target server Clippy40712 consumed0,11m27;
                      fresh library7646 running, source bank exact. Changelog
                      runway316B < p90845B rooted; public rotation5240 consumed0
                      retires13/keeps123 under unchanged96000 threshold,87121B
                      immediately after rotation. Independent retired full bodies
                      match HEAD,123 kept match pre-rotation and full95684B file
                      reconstructs. All122 historical retained bodies unchanged.
                      Proof target/peer_recruitment_guards_changelog_rotation_proof.json;
                      post-rotation runway check0. Current new entry may be refined
                      for actual final results; historical bodies stay exact.
                    Fresh native library13478 consumed0:293pass/0fail/four
                      declared default ignores/0filtered/45.12s; all final compiler
                      inputs match. Prior sandbox7646 consumed101,274pass/19fail/
                      four ignores/5.25s; observed fetcher/Git/UI bind refusals.
                      Evidence-handling defect rooted: archive parse assertion1
                      preceded any writes, but orchestrator launched dependent
                      retry without inspecting success and overwrote the original
                      log. Full initial log unavailable; preserve observed summary/
                      representative excerpts only, no complete19-block parse or
                      original archive claim. Fix workflow by requiring explicit
                      predecessor exit0 before dependent mutation/launch. Full
                      native log retained/hash pinned; no source changes between
                      permission attempts. Master proof and
                      target/peer_recruitment_guards_library_sandbox_observed.json
                      record the limit; final qualification uses actual native0.
                    Own bounded evidence correction before closing: initial
                      statement that all19 failures were bind denials exceeded
                      the examined excerpts; the failed predicate and lost raw log
                      prevent that complete classification. Native unchanged-source
                      rerun resolves all19, but retain the narrower observed claim.
                      Reproduce one existing exact fetcher origin test in sandbox
                      into a unique attempt log; preserve bytes before parsing and
                      qualify its actual expected bind refusal, not a library pass.
                      Never overwrite attempt paths; explicitly gate dependent
                      mutations on successful consumed predecessor status.
                    Own systematic live-doc synchronization and any lossless
                      ledger rotation required by unchanged thresholds/runway in
                      this closing slice; verify retired bodies against committed
                      predecessors and preserve the standing16-row status table.

                    Commit integration defect owned before script mutation:
                      commit58797 consumed1, no commit. Shared-registry baseline
                      loses response/close because _module_text opens only flat
                      src modules and the walk misses unqualified pub use child
                      functions; its module-reach fallback also ignores unresolved
                      child delegates. Self-controls42/45: missing baseline,
                      precise26/9 and identity-only10-table populations. Admission
                      classifier closes over api.rs alone and cannot see moved
                      authorize_in_tx in private close. Do not hide loss by dropping
                      baseline rows or weakening controls. Own bounded private-API
                      child/re-export call visibility, distinct namespace controls,
                      explicit admission re-derivation/adjudication, focused Python
                      controls and book/canonical/live count census before closure.
                      Rust/API code remains frozen and qualified; no whole-crate
                      admission expansion or same-name cross-module conflation.
                    Additional census false-label defect rooted/owned before docs:
                      old CALL walk treats crate::evaluation::list_runs as the
                      unrelated api.rs list_runs, crediting tenant-admin inspection
                      to GET /v1/evaluations/runs. Actual list_evaluation_runs reads
                      enrollment then calls the shared evaluation reader. Scoped
                      function/import graph correctly labels identity only; no
                      production/runtime privacy effect or new admission change
                      is claimed. Record alongside R0724 and narrow historical
                      book census language. Adjudicate both full admission deltas:
                      close pool tenant-admin→guarded transaction is code repair;
                      evaluation read inspection→identity only is measurement fix.
                    Acceptance closure:
                      Census namespace follow-through owned before mutation:
                      site::evaluation delegates were reduced to bare evaluation,
                      which used to select the unrelated root service. Preserve
                      alias prefixes through nested paths. Five site evaluation
                      functions are macro-generated; the bounded lexical walk
                      must name their module-reach arm instead of claiming a
                      precise statement reached via the wrong namespace. Resolver
                      and handwritten evaluation delegates must follow their exact
                      named paths. Re-derive/adjudicate changed arms and census
                      figures, census all six restating documents, and withdraw
                      the intermediate assertion that26 precise writers persisted.
                      - [x] ROOT CAUSE (WHY + WHERE): historical R0722 consent/card
                        read precedes unguarded response INSERT; R0723 close owns
                        call row before separate pool admission's guard. Actual
                        both-direction and success/minimum baselines preserved;
                        no alleged future-patch deadlock or unauthorized overlap.
                      - [x] ADDRESSED / FIX (verified): complete canonical guards
                        before scoped call rows, fresh routing/retirement/window/
                        authority/candidates on borrowed connection through effects
                        and commit. Response Shared, close AExclusive/originShared;
                        no upgrade, pool authority reread or automatic retry. Typed
                        scope8/9/dedup/local10 and new-origin retry preserve local
                        panel/ranking and named-initiator admission semantics;
                        SQL faults roll back, business refusals commit admissions.
                        Foreign requests never supply a local seat. Ordinary17
                        controls qualify actual waits, writer orders, third origin,
                        retirement, binding drift, scope cap and SQL rollback.
                      - [x] NO REGRESSION: actual six PG suites179pass/0fail/
                        0ignored/0filtered (profiles124/cards12/federation6/MCP7/
                        retirement8/authority22), job6347 consumed0. Final
                        python3 -B scripts/project_env.py cargo clippy --locked -p
                        reasonbraid-server --all-targets -- -D warnings passed0,
                        job40712 consumed/11m27; first18451 also0/43m56. Fresh
                        native cargo test --locked -p reasonbraid-server --lib
                        job13478 consumed0,293pass/four declared default ignores/
                        0filtered/45.12s. All final compiler inputs match; runtime
                        API differs only by exact reconstructed owned doc comment.
                        Full native evidence retained; lost first sandbox-log limit
                        explicit, no fabricated all19-block parse. Focused expected
                        sandbox bind negative preserved before interpretation.
                        Success PG workspace removed/exact native process absent/
                        50619 refused61. Fmt/book/pages/links/docpaths/runway0.
                      - [x] LOCKSTEP: typed/future-date examples, origin-bound
                        scope refusal/retry/admissions, actual qualification and
                        narrower retirement/MCP/profile limits in book. Broken
                        rendered producer link repaired. Historical producer inputs
                        and measurements preserved, new canonical record indexed,
                        live docs/memory/frontier/map synchronized. Changelog74
                        losslessly retires13/keeps123 at unchanged threshold.
                        Standing16 raw-row table and G6/G7/G8 remain unchanged.
                    Second commit97509 consumed1/no commit: task-index row lost
                      owner cell; restore it. Deeper named reach exposes persistent
                      tenant_authority_guards to fixture census in19 plans. Schema
                      0056 explicitly defines coordination anchors without tenant
                      FK, persistent and not permission/fixture data; never delete
                      while authority is in use. Own exact named retained-anchor
                      exception separately from seeded-reference exemptions, with
                      positive/ordinary-table/unknown-anchor refusal controls; no
                      general suffix or coordination-pattern bypass. Evaluation
                      module-reach also charges routing with four additional tables;
                      add all four to its purge plan, run actual routing/evaluation
                      ordering and fresh final strict lint. Production Rust remains
                      unchanged; reverify frozen bank except exact routing plan
                      insertion, preserve original179 qualification scope. All new
                      mutations stay in R0724 before clean commit; no dirty pivot.
                    Intermediate fixture qualification:21 focused/13 self-controls,
                      all35 plans accepted; explicit retained anchor only. Actual
                      routing/evaluation PG job12508 workspace run-2ww886ge/54017
                      and fresh strict server all-target job32621 in flight; consume
                      both results and reverify frozen bank before final closure.
                      Native exact rustc86190/parent86160 S at03m33/CPU9.99s;
                      target-only/no-symbolicating spindump child90908 reaped77
                      in0.006s, current-privilege refusal/no stack. Wrapper0, no
                      compiler interruption or exact file/kernel attribution;
                      .3.16 retains diagnostic ownership, private tool flags unused.
                      Bounded lsof reader10070 reaped0/0.014s/299 named items;
                      librustversion appears as mapped/open artifact. This names
                      files, not a blocking cause. Own read-only loader comparator
                      using already-built rustversion and serde-derive artifacts
                      through public OS/Python load APIs; hash/regular-file checks,
                      unique local logs, bounded owned children/reaping only. No
                      source, cache, signing, security or compiler modification.
                      Both loader controls reaped0, serde4,582,472B in0.048s
                      and rustversion773,256B in0.024s, hashes unchanged; this
                      does not reproduce the Rust compiler context or attribute
                      its wait. Own one bounded exact-compiler sample attempt
                      after these controls; terminate/reap only its diagnostic
                      child on deadline, preserve stdout and report presence.
                      Sample preflight consumed1: exact86190 absent before launch;
                      no sampler/log/report created and no fallback to another PID.
                      Required lint subsequently reaches Checking; no loader-probe
                      causation or original cache-state equivalence is inferred.
                      Routing actual5/0fail/0ignored/0filtered/132.69s after16m
                      compile; evaluation awaits build lock while strict lint
                      checks routing. Whole jobs12508/32621 remain in flight.
                    Commit25092 consumed1/no commit: REGISTRY-READ-REACH exposes
                      two changed reader rows after private-module reach repair.
                      Own before mutation: re-derive exact recruitment offer/response
                      readers, distinguish traversal-order-only drift from newly
                      reached helpers and from production exposure, adjudicate both
                      against the shared-control policy. Preserve31-table corpus,
                      census all five restating documents and qualify current gate;
                      baseline refresh only after explicit source adjudication.
                    Final fixture closure: job12508 consumed0, routing5pass/0fail/
                      0ignored/0filtered/132.69s and evaluation3pass/0fail/0ignored/
                      0filtered/41.88s. Fresh python3 -B scripts/project_env.py cargo
                      clippy --locked -p reasonbraid-server --all-targets -- -D
                      warnings, job32621 consumed0/39m12. All324 compiler pins
                      exact; routing four-line reversal reconstructs earlier bank.
                      Public runner stopped/removed run-2ww886ge; independent
                      native exact PG86146/workspace absent/54017 refused61.
                      All35 plans/13 fixture self-controls/21 focused controls pass;
                      exact named persistent anchor retention does not exempt
                      ordinary tables or unknown coordination names. Both required
                      jobs consumed; optional diagnostic children reaped.
                    Census closure: shared45/45 and baseline check0, admission7/7,
                      focused21/21 pass (original18 namespace plus3 fixture arms). Same43 writer routes; five generated
                      evaluation wrappers move to module-reach, resolver to walk;
                      precise26→22, identity9/tables10/residue0 unchanged. Seven
                      baseline row changes and both admission-label deltas
                      adjudicated; all six restating documents censused. Book
                      historical118-route certification narrowed; intermediate26
                      preservation assertion withdrawn. Namespace controls prove
                      opaque/ambiguous helpers cannot lend unrelated reach.
                    Final read-reach closure:31 table/derivation identities match,
                      offers reader order only; responses adds internal call-keyed
                      joiner_ids routing/fresh guarded recheck (prior close filtered
                      responses). No public read/disclosure expansion; hidden-target
                      .3.10 remains owned. Other29 rows exact, five restating docs
                      censused, self-test/check0; book/pages/links/docpaths/runway0.
                    Evidence: target/peer_recruitment_guards_proof.json and ordinary
                      tracked support module; all required jobs consumed. Native
                      root .3.16 remains owned; no exact file/kernel/full-span claim.
                      Open .3.14 next after clean commit, then profile .3.15/MCP
                      proposal .3.17/hidden .3.10/acceptance .3.11 and remaining
                      receipt/journal/native/presence/host roadmap. No live provider
                      or blanket retirement/recruitment completeness qualification.
                    promotion: docs/decisions/2026-10-05_recruitment-transitions-retain-complete-authority-scopes.md.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.16`
                Status: `pending`
                R0757 gate observation2026-10-24: native compiler74341 has no
                  current descendants, CPU0:10.83→0:10.84 across roughly3min/S.
                  Bounded one-second public sample60105 consumes1: sampler57251
                  remains in reported symbol processing until35.08s timeout,
                  SIGTERM/reaped -15/group absent; no stack output. Required
                  compiler PID/start/argv identity and CPU unchanged. Current
                  capture_compile_wait.py/compiler_sample_result.json/raw log
                  under target/peer_prune_r0757/repair/; no file/cause or whole-span
                  inference and no host/security/cache mutation. Active caller
                  leaf owns gate closure; this P2 retains diagnostic follow-up.
                Lightweight follow-up2026-10-23: installed ps keyword help
                  names wchan/nwchan; native -M query of freshly verified
                  compiler61993/parent83044 consumes0, reports generic S
                  threads and unavailable wait channels (-/0). These fields
                  establish no wait location or cause. Raw metadata retained:
                  target/peer_plain_replay_r0753/repair/clippy_thread_waits.log.
                Follow-up2026-10-23: supervised capture62551 consumes0;
                  public sample61993 collects its1s stack, then remains in
                  reported symbol processing until the180s diagnostic bound.
                  Supervisor kills/reaps only its sample child (-9); no stack
                  file is produced. Required compiler61993 and cargo83044
                  retain their exact pre/post native identities. This qualifies
                  diagnostic lifecycle/phase only, not the compiler's stack,
                  blocked file or whole-delay cause. Full producer/receipt/tool
                  output under target/peer_plain_replay_r0753/repair/:
                  capture_clippy_wait.py, clippy_stack_capture.json and
                  clippy_stack_tool.log. No host-policy/input changes.
                R0753 repair observation2026-10-23: strict compiler15185/
                  15186 (same native starts00:01:09) retain nearly constant
                  CPU across saved points. Bounded public sample attempt4603
                  exits1 on20s diagnostic timeout, produces no stack file;
                  subprocess.run reaps its diagnostic child. Both required
                  compiler identities remain present afterward and untouched.
                  No current stack/file/cause or whole-span attribution follows.
                  Existing P2 diagnostic owner applies; no dirty pivot or host
                  policy change. Complete failed attempt/native aftermath:
                  target/peer_plain_replay_r0753/repair/clippy_sample_timeout.json.
                Argument-method falsifier2026-10-22: bounded native reference
                  session99438 consumes1. Known public fcntl input fd9/F_SETLKW9
                  and installed read-only SDK flock layout24B; stopped __fcntl
                  registers read4/0. This disproves original-argument attribution
                  from the raw stopped registers, so compiler0/0 does NOT name
                  its blocked descriptor or command. Debugger0/detached and
                  actual reference remains blocked through detach; after explicit
                  parent unlock it fails to finish in8s and is terminated/reaped
                  -15. Full reference lifecycle is NOT qualified; .16.1 owns it.
                  Raw records retained in target/peer_plain_replay_r0753/;
                  compiler unaffected, no OS/security/cache changes. Public API
                  https://docs.python.org/3/library/fcntl.html and installed SDK
                  header used read-only; no other-repository implementation writes.
                Syscall observation2026-10-22 from R0753: native LLDB22629/
                  corrected28586 consume0 and detach. V1 deliberately refuses
                  changed tracing-parent PPID; exact original PID/start/full argv
                  preflight and post-detach native parent36898/S corroborate V2.
                  Raw __fcntl snapshot has x0=0/x1=0/x2=6179256616; descriptor0
                  metadata names /dev/null. These are RAW REGISTER VALUES, not
                  qualified original syscall arguments or a blocked-file finding.
                  Own a bounded known-argument blocking-fcntl native reference
                  before any argument/file interpretation. Compiler source507
                  remains exact and resumed; no host or runtime-input change.
                Scoped native observation2026-10-22 from active R0753:
                  baseline compiler36959/parent36898 identity confirmed against
                  owned gate receipt/native cohort. One-second sample65372
                  consumed exit=0;84214B SHA
                  d1cbba8a0c18a61c186f0afa517001d2c8c0405db8b53d3301e7c9adad6539ac.
                  All798 worker hits follow procedural-macro load_dylib/dlopen
                  through dyld mapSegments into __fcntl; main joins worker.
                  Native10-second pair holds compiler CPU0:11.61/0:11.61,
                  syspolicyd72.8/68.7percent. Matches the existing loader-wait
                  family; no exact blocked file/kernel or whole-span attribution.
                  Complete sample/two-point proof under
                  target/peer_plain_replay_r0753/baseline_wait_progress.json.
                  Source507 remains exact; required baseline continues untouched.
                  No security, signing, cache, volume or foreign-repo mutation.
                New scoped native evidence2026-10-06 from active .18.2:
                  sample91358 consumed0/full86000B stack plus234B outer,
                  target/peer_recruitment_close_role_repair_clippy_sample_saved.txt
                  and target/peer_recruitment_close_role_repair_proof.json pinned
                  after frozen339/nine verification before interpretation. During
                  one second,795 worker samples locate proc-macro library loading
                  in dyld mapSegments/fcntl; main joins worker, jobserver helper
                  waits. Public lsof31984 independently records mapped libraries
                  and current FDs; no exact blocked library or whole-delay cause
                  follows. Read-only narrow syspolicyd query0/no matching events.
                  Next diagnostic must measure syscall/cause and duration, with
                  controlled native/default-sandbox comparison as appropriate;
                  preserve inputs and forbid security-policy changes or global
                  cache deletion. Existing priority remains P2; no dirty pivot.
                Additional scoped observation2026-10-06 under active .20.5.3:
                  own compiler52765/parent52728 remained S at elapsed05:35/CPU
                  0:10.62; PG/strict wait on build locks. One-second sampler82202
                  completes collection but symbol processing remains pending.
                  Verified optional group82184 stopped; native96075 consumed143,
                  both observed IDs/group absent and no report produced. Full
                  diagnostic125B pinned in target/peer_admin_breaker_repair_proof.json;
                  no stack, blocked-file or whole-delay cause claimed. Required
                  PG14316/strict50293/library26852 continue without interruption.
                Priority: P2, before native setup .3.8/host work, after P1 repairs.
                Goal: root and reduce native compiler/diagnostic startup delays
                  without weakening qualification or modifying other repositories.
                  Multiple earlier actual samples locate loader mapSegments/fcntl
                  waits, but do not identify exact file/kernel or whole-span cause.
                  Current compiler sleeps0percentCPU at11m14s; nonblocking lsof
                  names numeric fd9 librustversion dylib, which does not prove the
                  blocking file. Current four-second sampler stalls in symbol
                  processing and is consumed143 without a usable sample; no current
                  loader attribution. Repository volume2.7Tavailable; one vm_stat
                  snapshot cannot attribute pressure. Source errors only emerge
                  after the delay, so rapid compile feedback is impaired.
                Acceptance: owned bounded public-tool diagnostics with actual
                  process/FD identity and independent root controls; published
                  dependency/toolchain integration only, project-local verified
                  workaround if supported. No cargo clean, shared-cache deletion,
                  source assumptions about submodules, foreign writes or unjustified
                  OS/security changes. Preserve source/qualifier results, expose
                  exact limits, meaningful verification and per-leaf commit. This
                  diagnostic defect stays owned independently of .3.8's HTTP trust
                  setup stall; current recruitment work continues.
                Additional observation2026-10-05 under active .14.2.1: exact
                  profiles compiler61638/parent60821 remained at CPU0:11.73 after
                  elapsed20:18. Optional sampler14804 consumed0; one-second
                  collection completed but symbol processing exceeded12s deadline,
                  subprocess killed/reaped it, no stack/report. Native sample/atos
                  inventory empty. Evidence:
                  target/peer_recruitment_open_clock_sample_1.json,
                  target/peer_recruitment_open_clock_sample_1.log,
                  target/peer_recruitment_open_clock_sample_absence_1.json,
                  target/peer_recruitment_open_clock_process_6.json.
                  This is a repeated wait/diagnostic limit, not a new attributed
                  root; scheduled P2 .16 remains after P1, no pivot or weakened gate.

                Additional observation2026-10-05 under .14.3.1: exact compiler
                  26733/parent25744 at elapsed03:12/CPU0:11.64/S. Documented
                  sample -mayDie still completes collection but exceeds12s while
                  processing symbols; native wrapper72447 consumed0, sampler14888
                  killed/reaped, no report and own group/all sample/atos absent.
                  Evidence target/peer_recruitment_open_role_retirement_compiler_sample_1.json
                  and target/peer_recruitment_open_role_retirement_compiler_sample_absence_1.json.
                  No current stack/file or whole-span cause; .16 still owns.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.16.1`
                  Status: `pending`
                  Priority: P2, after current P1 administrative repairs.
                  Goal: root and qualify controlled fcntl reference completion
                    after debugger detach and parent record-lock release.
                  Reproduce: target/peer_plain_replay_r0753/fcntl_reference.py,
                    native99438 exit1. Ready fd9/cmd9, same inode as held parent;
                    debugger0/detached/raw4/0, child still blocked through detach.
                    Explicit parent unlock then8s wait times out; bounded cleanup
                    reaps private worker -15. No process leak or compiler kill.
                  Durable producer: docs/tasks/artifacts/peer-collab/fcntl_reference_producer.patch
                    archives the exact three executed sources (7830B SHA
                    2751162e6a0b477166f2a9286b515688fa943a3c6b39d0bf9e175cb235b1b5a7).
                    Isolated public forward-check/apply reconstructs all three
                    byte-exact files; AST parsing0 without another execution.
                    Artifact README documents fresh custody and macOS arm64 ABI
                    limits. Original failed lifecycle is not silently repaired.
                  Plan: preserve first producer/result, independently inspect lock
                    ownership/release and post-detach state before a bounded fresh
                    reference; only task-local files/own children. Keep raw-argument
                    negative finding separate from unqualified lifecycle success.
                  Acceptance: tool-backed cause and verified normal child completion
                    after release, matched blocking/argument controls and all groups
                    reaped. No security/volume/foreign-write workaround. Exact
                    compiler syscall/file attribution remains unqualified.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.18`
                Status: `done`
                Priority: P1, after complete open .14/cap .14.4, before profile .15.
                Goal: qualify and repair close admission for a principal whose
                  identity tenant differs from the call tenant. Source-only,
                  runtime unqualified: close_call_core scopes cover the call and
                  local joiners/execution, not the closing role's identity route;
                  admit_close uses authorize_in_tx, which does not test retirement.
                  Early HTTP middleware cannot fence a retirement after it ran.
                  A published trusted A grant for B role may survive B retirement;
                  .14.3.1 owns actual supported open reachability separately.
                Reproduction: public trusted-service A ThreadInvite grant for B
                  role and real A call it initiates; ordered public B retirement
                  versus queued/earlier close at canonical A guard/panel INSERT.
                  Include fresh middleware refusal, live/minimum controls, actual
                  source/retirement/epoch/admission/panel and PG wait observations.
                Impact: a retired foreign principal may admit/commit a close
                  using its surviving call-tenant grant. No actual race claimed
                  before qualification. Own the minimal principal routing/recheck
                  and complete strongest sorted guards before call-row locks,
                  fresh retirement after waits, preserving two admissions,
                  hidden/closed responses, scope limits and atomic panel rollback.
                Acceptance: immutable baseline/public producer; matched ordinary
                  green controls and adjacent PG suites, strict server lint/library,
                  book/canonical/live sync and clean per-leaf commit. No broad
                  authority rewrite, grant widening, upgrades or automatic retries.
                Ownership2026-10-05 during .14.3.1 dependency review: actual
                  api/recruitment_transitions.rs close_call_core/admit_close and
                  authority::authorize_in_tx inspected. Current open baseline
                  continues unchanged; schedule this distinct closing-principal
                  gap rather than expanding the active slice.

                Children: `.18.1` immutable supported-principal baseline;
                  `.18.2` bounded repair and ordinary matched qualification.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.18.1`
                  Status: `done`
                  Goal: qualify foreign closing-principal retirement against
                    clean DOC0280/R0732 production, without changing its behavior.
                  Owned before mutation2026-10-06: base8d887e2d46bb25b2e869297d423638b7018f26b0
                    clean230ahead/all26 hooks0/brief untracked0/native handoff OK.
                    Temporary profiles module/new support close-role fixture,
                    immutable replay/artifact README/book/canonical/live/task/
                    pointer/derived map/pages; target/peer_recruitment_close_role_*
                    original/frozen banks/full raw/native receipts. Preserve all
                    eight historical replay producers; restore temporary Rust
                    exactly before this evidence-only per-leaf commit.
                  Contract read: ROADMAP8/10.5/10.7, ADR015, book retirement/
                    complete-transition/admission and actual open-principal route,
                    private close core/admit_close, authorize_in_tx, public grant/
                    retirement and canonical transaction fixture interfaces.
                    Existing open role-grant helper supplies trusted A authority
                    for a real enrolled B role; no raw authority insertion or claim
                    of untrusted HTTP grant issuance. Local A joiner supplies a
                    real eligible panel, independent of B principal retirement.
                  Documentary defects owned2026-10-06 before correction: book
                    authority retirement says every active subject-role grant is
                    revoked, but role_admin writer binds tenant_id and R0728 actual
                    foreign source remains active. Narrow wording to the retiring
                    tenant; preserve global principal refusal as a separate rule.
                    Recruitment transition table also missed qualified R0732 actor
                    lock; align it with actor→tenant ordering. These direct relevant
                    doc defects are fixed in this baseline leaf; no production pivot.
                  Controls: live foreign initiator and minimum refusal preserve
                    two close admissions; fresh completed retirement refuses403
                    before core. Queued close held at canonical A guard after
                    middleware then B public retirement; desired403/no panel.
                    Earlier close at actual recruitment_panels INSERT then B
                    retirement; desired retained B guard/writer wait until close.
                    Capture source/grants/retirement/epochs/admissions/panel/call
                    status and real PG wait graph, release/consume all holders and
                    requests before desired assertions. No sleeps as race evidence.
                  Implementation: five temporary controls, public trusted A
                    grant for real B role, own eligible A joiner and real panel;
                    canonical held A guard/one-key held panel INSERT, exact wait
                    edges and bounded consumed HTTP/holder lifetimes. Named fixture
                    and evidence records, no lint suppression. Production337 bank
                    unchanged except temporary profiles declaration; new fixture
                    freezes338 before native profiles job19673. Full outputs and
                    input pins must be captured before interpreting any outcome.
                  Attempt1 native run: target/pg-tests/run-3vohcg21,58282;
                    observed runner27500/PG28214/Cargo28629/compiler29164 and
                    native child/group graph. Full raw outputs retained in master;
                    no outcome qualified yet. Draft20508B producer SHA
                    65d6520a99928aaa55a7dc1aca5cdc29893cc0e1eea5b56e4da9e51e8ad19f65
                    reconstructs both whole fixture files and exact original
                    profiles through public isolated forward/reverse checks0;
                    draft remains unpromoted before actual runtime outcomes.
                  Publishable candidate prepared separately: remove one blank
                    context space from20508B raw draft;20507B SHA
                    c9cfb8a9afef6bcb57e0a4f09b422a82fcb511def6ac9e434fb1e6440ac2b52a.
                    Public isolated forward/check/reverse/check0 reconstructs
                    both frozen whole files and exact original profiles; native
                    frozen inputs untouched. Candidate remains unpromoted until
                    actual qualification; original raw draft retained unchanged.
                  Relevant history audited at actual source introductions:
                    PHASE3-0015 1c2ee800 call/response surface; R0560 e9e9c539
                    closes recheck named initiator invitation; R0674 bcc62abd
                    tenant-bound retirement writer; R0676 8be25869 early global
                    HTTP gate; R0724 8f4d4c8c complete call/candidate scopes. Full
                    scoped Git diffs retained in target proof; no whole-history
                    audit or runtime outcome inferred from this source review.
                  Attempt1 fixture defect owned: compiler warns Wait.blockers
                    is never read (Debug does not count). Preserve/consume full
                    attempt and native teardown before any source edit, then
                    assert actual blocker membership explicitly and repeat on a
                    new frozen bank. No warning-free baseline claim for attempt1.
                  Actual attempt1 consumed101:186 passes/exact2 desired failures,
                    0ignored/filtered,134.71s runtime after15m25s build,1 owned
                    fixture warning. Earlier close37608 waits on panel holder
                    37556; B writer completes200 while held. Queued close37770
                    waits on canonical holder37720; B retires before release.
                    Both close200/closed/one real A panel/three B-actor A
                    admissions, A grant active/A epoch unchanged; B grants
                    revoked/B epoch+1/one allowed applied admin effect. Live,
                    minimum and fresh-retired positives plus183 existing pass.
                    Full84815B command/85076B outer/348B stopped receipt archived
                    and338/eight pins exact before detailed interpretation.
                    Native runner/PG/Cargo/compiler/test12950 and observed groups
                    absent,58282 refused61/no postmaster.pid; cluster3vohcg21 kept.
                    Root cause now demonstrated: no closing-principal B guard or
                    fresh retirement check. Final warning-free repeat remains
                    before baseline signoff; no clean production claim.
                  Corrected attempt2: actual blocker membership now asserted,
                    fmt0 and338 newly frozen inputs; only fixture differs from
                    attempt1. Production/original337 except temporary profiles
                    and eight producers exact. Native job42204/run-v7wuww4r/port59894; full logs/pins/teardown required before signoff.
                  Owned live-ledger containment: if final runway requires it,
                    use the existing public LIVE_STATUS rotation under this leaf,
                    frozen pre-cut bytes, exact predecessor retired bodies and
                    lossless reconstruction; preserve all standing status rows.
                  Final attempt2 consumed101:186pass/exact2 desiredfail/0warnings,
                    ignored/filtered;140.51s runtime after36.33s build. Earlier
                    close22088/panel holder22016 and queued close22276/canonical
                    holder22204 reproduce both200/one-panel outcomes. All183
                    existing/three positives pass. Full84292B command/84553B
                    outer/348B stopped receipt pinned and338/eight exact before
                    detailed interpretation. Runner90794/PG90810/Cargo90826/
                    test97643/observed groups absent,59894 refused61/no PID file;
                    v7wuww4r retained. Compiler PID not individually observed;
                    Cargo group/stopped receipt supplies that boundary.
                  Immutable20854B producer SHA
                    883c71a063a43023d9ad618ca0fb53c2a3cbf5be017a8be0cdca5958944f9e51;
                    one blank context space removed from20855B raw draft. Public
                    isolated forward/check/reverse/check0 reconstructs both whole
                    frozen files/exact original profiles. After raw/native proof,
                    actual public reverse0 restores all337 original inputs,
                    temporary module absent/eight historical producers exact.
                  - [x] REPRODUCE / ISSUE: actual profiles command consumed101,
                    186pass/exact2 desired retirement failures/0warnings/ignores/
                    filters; full raw and actual wait/effect witnesses in
                    target/peer_recruitment_close_role_proof.json. Missing B guard
                    and post-wait retirement check located in own close core;
                    public writer and early HTTP gate reviewed, scoped relevant
                    introduction diffs retained. Runtime root cause established.
                  - [x] FIX / LOCKSTEP: immutable20854B producer/public apply/
                    reverse checks0 and exact whole-file reconstruction; temporary
                    sources restored337/eight exact. Narrow tenant retirement and
                    actor→tenant book defects corrected; canonical/INDEX/live/
                    task/derived map/pages aligned. P1 .18.2 owns production fix
                    after this clean baseline commit; no negative rewritten green.
                  - [x] NO REGRESSION: all183 existing plus3 positive controls pass;
                    original337 source pins exactly restored, fmt0 and book/pages/
                    check/links/docpaths/diff/runway0 consumed. Prior R0732 exact-
                    source strict lint0/library293-four declared ignores retained,
                    not rerun for this net-Rust-unchanged evidence-only commit.
                    Standing16 raw rows/14 areas match exactly; G6/G7/G8 unchanged.
                  - [x] CLAIM / DURABILITY: derive actual summaries/witnesses from
                    full pinned raw; live/minimum/fresh-retired controls falsify
                    indiscriminate refusal or missing local panel, actual blocker
                    edges distinguish both orders. Named committed base/exact
                    public20854B replay rebuilds both whole fixture files, then
                    restores original source; all raw native receipts retained.
                  promotion: docs/decisions/2026-10-06_close-can-commit-after-its-foreign-principal-is-retired.md.
                  evidence: target/peer_recruitment_close_role_proof.json.
                  Acceptance: full actual profiles outcomes/expected negatives/
                    positives; frozen pins before detailed interpretation, complete
                    logs/receipt/native process-group/port/cluster absence. Exact
                    immutable producer public isolated forward/reverse/whole-file
                    identity, all original source restored; book/live/canonical/
                    task/pointer and clean per-leaf commit before `.18.2`.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.18.2`
                  Status: `done`
                  Owned before mutation2026-10-06: clean R0733 103c171a/all
                    doctrine hooks0/brief untracked0/native handoff OK. Own
                    private api recruitment principal routing extraction/open
                    caller reuse/close core, ordinary matched profiles fixture,
                    focused PG/strict/library/fmt evidence, nine immutable prior
                    producers, book/canonical/live/task/pointer/derived docs.
                  Scoped contract read: ROADMAP8/10.5/10.7, full ADR015, current
                    book close/retirement/scope/admissions, R0733 qualified raw
                    baseline, own open/close/retirement/middleware and canonical
                    transaction interfaces, retirement schema FK and ordinary
                    fixture helpers. No submodule implementation or pins involved.
                  Design: share existing minimal principal ID routing privately,
                    union target/identity/retirement with candidate scopes before
                    canonical strongest sorted acquisition. Scope overflow retains
                    principal/target refusal context without candidate evaluation.
                    After waits recheck principal binding and retirement before
                    close admissions/panel effects; retain guards through commit.
                    Preserve closed/hidden/admission/scope/rollback and uncertainty
                    shapes, no upgrades/retry/schema/authority widening.
                  Additional bounded qualification owned before mutation: extend
                    the existing eight/nine-scope ordinary control with a real
                    foreign initiator from its last origin. Hold the actual close
                    admission INSERT, require B retirement to wait on the close
                    tenant guard even in the scope-overflow refusal context, then
                    consume400/no-panel/two admissions and200 retirement. Reuse
                    public world/grant/respond/retire helpers; no raw authority
                    insertion. Own recruitment_guards.rs scenario linkage and new
                    close fixture helper; preserve historical producers unchanged.
                  Implemented/frozen attempt1: private shared principal helper
                    preserves existing ID queries, open reuses it; close adds
                    identity/retirement scopes before strongest sorted guards,
                    retains principal refusal context and freshly rechecks before
                    admissions. Five ordinary matched tests and existing scope9
                    control with foreign-principal refusal guard scenario. fmt0;
                    frozen339/nine exact before PG11956/strict1220/library19551.
                    Clusterrun-0j_g4f5l/port61525; no runtime outcome qualified yet.
                  Library attempt1 consumed101:274 pass/19 failed/four existing
                    default ignores; all19 are loopback bind PermissionDenied OS1
                    under default sandbox, full32396B raw captured/pinned after
                    all339/nine verified and before interpretation. No source edit
                    or skipped fixture. Listed library processes absent; identical
                    escalated rerun33071 allows project-local loopback binds while
                    strict1220/PG11956 continue. Scope is environment qualification,
                    not a production regression or a whole compiler-delay cause.
                  Slow native strict check remains active; queued PG/library
                    report Cargo build lock. Actual clippy31984/31985 native CPU
                    near10s after16m elapsed; no whole-delay cause attributed.
                    Read-only sample91358 of31984 captures1s, still processing
                    symbols; default ps-M view consumed0, unsupported tid-field
                    attempt1 retained. Own diagnostic completion/absence here;
                    full root-cause lane remains P2 .16. Canonical repair draft
                    explicitly records pending outcomes, never preclaims green.
                  Read-only external OS diagnostic input: native unified-log
                    query filtered to syspolicyd/libtokio_macros, session14285
                    consumed0, full raw captured after339/nine recheck and before
                    reading; only header/no matching events. No diagnosis follows
                    from this negative. All outputs remain project-local; no
                    external write, runtime/build dependency, or policy override.
                  Native sample91358 consumed0; full86000B stack/234B outer
                    captured/pinned after339/nine identity check and before
                    interpretation. One-second sample795 hits: compiler worker
                    macro-library load → dyld mapSegments → fcntl/__fcntl;
                    main joins worker, jobserver helper waits. This locates the
                    sampled wait only, not the whole delay, syscall request,
                    exact blocked artifact, or a policy cause. Novel narrower
                    evidence surfaced and scheduled in existing P2 .16.
                  Strict attempt1 replaced after preserved sampled loader wait:
                    all339/nine verified/full raw captured before fresh native
                    group59031 identity check (five owned members), SIGINT only
                    that group, session1220 consumed130, whole group absent.
                    Final raw pinned before identical strict retry8588 with
                    explicit native access. No lint verdict from interrupted run,
                    no source edit or compiler-delay cause claim; first permission
                    mode not retained in master, so no causal sandbox comparison.
                    PG11956/library33071 continue on the same frozen bank.
                  Native library33071 consumed0:293 pass/0fail/four existing
                    default ignores/0filtered,45.50s runtime/no compiler warning.
                    Full24557B raw pinned after339/nine verified, before reading.
                    All first-run loopback-denied fixtures now pass unchanged.
                    Profiles188 now executing; actual native test PID recorded
                    in master observations. Strict8588 checking; both pending.
                  Profiles per-command0 (runner advanced to cards),188 pass/
                    0fail/0ignored/0filtered/0compiler warnings,181.94s runtime.
                    Full85689B command capture pinned after339/nine recheck;
                    complete outer replay retained before individual log cleanup.
                    Five ordinary matched cases and scope-refusal scenario pass:
                    queued403/no new admissions, earlier200 with actual writer
                    guard wait25632 behind close25646; refusal400/no panel with
                    writer34776 behind close34515. Native test52411 observed.
                    Whole PG11956/eight adjacent suites and strict8588 pending;
                    no completed leaf, broader gate, or CI-green claim yet.
                  Strict native retry8588 consumed0, exact command
                    python3 -B scripts/project_env.py cargo clippy --locked
                    -p reasonbraid-server --all-targets -- -D warnings.
                    Full237B raw pinned after339/nine verified before reading;
                    no compiler warning/error. Cargo elapsed34m23s includes
                    waiting for build lock, not a measured pure compiler duration.
                    Only remaining eight adjacent suites in PG11956 are in flight;
                    cards starts after strict releases the lock. No source edit.
                  Replay guide accuracy owned before edit: scope its temporary
                    module-removal statement to R0733 baseline completion, and
                    explain the current ordinary retained controls and named-base
                    replay requirement. Own artifacts/peer-collab/README.md only;
                    all nine producer bytes remain immutable and bank339 unchanged.
                  Novel source-only privileged-principal concern found/owned
                    in .3.20 with bounded public baseline .20.1, P1 immediately
                    after this repair/before .15/.17. Actual one-tenant role-admin
                    writer, early middleware and trusted grant validators reviewed
                    with tools. No foreign TenantAdmin/runtime privileged effect
                    qualified yet; current frozen .18.2 qualification unchanged.
                  Goal: repair the qualified closing-principal gap with minimal
                    current identity/retirement routing and complete strongest
                    sorted guards before domain locks, fresh post-wait retirement;
                    preserve two admissions/hidden/closed/scope/atomicity shapes.
                  Acceptance: ordinary matched controls plus relevant adjacent PG,
                    strict server lint/library/fmt, updated book/canonical/live
                    records and clean per-leaf commit. Implement only after the
                    actual baseline `.18.1` adjudicates supported behavior.

                  Rotation defect owned before corrective mutation: first public
                    apply0 retired the standing Current status section because it
                    had drifted below dated entries into the proposed suffix. The
                    script checks retired headings, not permanent sections; exact
                    reconstruction passed but independent16-row presence refused.
                    Preserve first output/log, restore the whole precurrent file,
                    move its complete standing section byte-exact to the leading
                    prefix, then rerun derived rotation and independently prove
                    all retained/retired bytes plus exact relocated reconstruction.
                    Own this doc repair here; P1 .3.21.1 owns mechanical refusal
                    and controls immediately after this clean commit, before .20.1.
                  Final runway gate1 owns LIVE_STATUS rotation before mutation:
                    99B headroom below p90 next entry997B; public plan0 derives
                    target9970B, retires17 dated records/leaves39035B. Own lossless
                    live-status rotation with explicit .18.2 owner, precurrent
                    byte capture, predecessor object and independent reconstruction,
                    all16 standing rows retained and final runway/doc gates0.
                  Final rotation result: second public apply0, rotation36,
                    17retired/59kept/44312B/headroom10688B after exact leading
                    status-section relocation. Independent original and relocated
                    complete54901B reconstructions match captures, named HEAD
                    show/cat-file agree,16 raw rows exact/leading. First39033B
                    table-losing output/apply0 retained as falsifier; P1 .21.1 next.
                    target/peer_recruitment_close_role_repair_live_rotation_verified.json.
                  Staged admission census compares all140 full rows with HEAD:73 mutating;
                    sole close reach13→15 adds principal_route and retired_principal_error,
                    gate/handler/verb classifications unchanged. Shared registry80 routes/22
                    site-global writers/10tables/residue0, read31tables, fixture35plans/no refusals.
                  Qualified closure2026-10-06/R0734: actual274 PG passes,
                    strict0/library293-four unchanged default ignores, source339/
                    nine producers exact, complete raw before interpretation,
                    all observed native PIDs/groups absent/cluster removed/61525
                    refused61/handoff OK. First absence selector self-match is
                    preserved and corrected via inspector ancestry; no real job.
                    Promotion: docs/decisions/2026-10-06_close-retains-its-principals-retirement-coordination.md.
                  - [x] ROOT CAUSE — public runner profiles on unchanged named
                    R0733 baseline consumes101: test result FAILED.186 passed;
                    2 failed;0 ignored/filtered; two actual post-retirement panels.
                    Minimal principal scope omission/early HTTP staleness located
                    in source/scoped history and captured whole in immutable
                    20854B producer, SHA883c71a063a43023d9ad618ca0fb53c2a3cbf5be017a8be0cdca5958944f9e51.
                    Baseline target/peer_recruitment_close_role_proof.json and
                    committed R0733 record; nine producer identities stay exact.
                  - [x] FIX / LOCKSTEP — python3 -B scripts/project_env.py python3
                    -B scripts/run_pg_tests.py profiles cards federation mcp_write
                    retirement authority authority_transaction authority_issuance
                    rls consumes0. Actual profiles test result ok.188 passed;
                    0 failed/ignored/filtered,181.94s; live/minimum/fresh/queued/
                    earlier and scope-refusal effects/wait edges pass. All nine
                    suites total274 pass. Private routing/complete guards/fresh
                    liveness and bound fallback implemented; book/canonical/live/
                    task/pointer/replay guide aligned, qualified master
                    target/peer_recruitment_close_role_repair_proof.json.
                  - [x] NO REGRESSION — actual fresh adjacent test results
                    cards12/federation6/mcp_write7/retirement8/authority22/
                    authority_transaction16/authority_issuance14/rls1 =86 pass,
                    0failed/ignored/filtered. Library command cargo test --locked
                    -p reasonbraid-server --lib consumes0: test result ok.293
                    passed;0failed;4 unchanged named default ignores;0filtered.
                    No compiler warnings; fmt check0. Frozen339/nine exact/full
                    98222B outer captured before interpretation; native handoff0,
                    all observed PID/groups absent,61525 refused61. First denied
                    library/interrupted strict outcomes retained, not greens.
                  - [x] STRICT LINT — python3 -B scripts/project_env.py cargo
                    clippy --locked -p reasonbraid-server --all-targets -- -D warnings
                    native session8588 consumes0, Finished dev profile; complete
                    237B log pinned before interpretation, no warnings/errors.
                    target/peer_recruitment_close_role_repair_clippy_2_saved.log.
                    Source bank339 and nine historical producers byte-exact.


              - ID: `PEER-COLLAB.4.3.2.2.2.3.21`
                Status: `done`
                Priority: P1, immediately after clean .18.2, before .20.1.
                Goal: protect permanent live-ledger status content mechanically
                  during dated-record rotation and enforce its leading placement.
                Owned2026-10-06: public live-status apply0 removed Current status
                  and all16 table rows from the current file. Named predecessor
                  retained them, so history was recoverable but the current status
                  contract failed. Root: permanent section drifted inside a dated
                  record suffix; plan/apply only classify dated headings. Independent
                  row comparison detected this before commit. Current .18.2 restores
                  and relocates the exact section before a freshly derived rotation.
                Reproduction: original54901B precurrent file and first39033B output
                  in target/peer_recruitment_close_role_repair_live_pre_rotation.md
                  and target/peer_recruitment_close_role_repair_live_rotation_1_bad.md;
                  first public plan9970B target/17retired, apply0, current table absent.
                Impact: authoritative current progress disappears while rotation
                  claims lossless and the size-only runway gate can remain green.
                - ID: `PEER-COLLAB.4.3.2.2.2.3.21.1`
                  Status: `done`
                  Goal: minimal permanent-section placement/preservation refusal
                    in the public live-status rotation/check interfaces; verify
                    misplaced/missing/duplicate snapshots refuse before mutation,
                    valid prefix survives full rotation, other ledgers unchanged.
                  Acceptance: focused public self-controls and script controls,
                    independent byte/row/predecessor reconstruction, rendered book
                    and durable records; clean per-leaf commit before .20.1.

                  Activated2026-10-06/R0735 after clean62ac1f2a, all hooks0,
                    brief untracked0/native handoff OK. Own rotate_changelog.py,
                    new test_rotate_changelog.py, focused public self-controls,
                    Script-CONTROLS, book annex/roadmap and live/canonical records.
                    Also own COMMIT.md authoring guidance and the existing
                    DOCTRINE_ENFORCEMENT.md LEDGER-RUNWAY row to describe its
                    permanent-status refusal; no new registry or threshold.
                  Scoped read: complete public rotation script/procedure, pinned
                    thresholds/readme routes and split contract, exact first bad
                    R0734 output/precurrent/full reconstruction, commit/script-control
                    interfaces and relevant book roadmap/building sections.
                  Design before mutation: require one Current status section with
                    its table before every dated record/footer for LIVE_STATUS only;
                    plan/check/apply refuse malformed placement before mutation.
                    Revalidate candidate output and exact permanent section before
                    write. Preserve existing threshold/runway/ordinal/history and
                    other-ledger behavior. Qualify real misplaced snapshot at all
                    public arms, no-write refusals and complete valid rotation
                    through isolated project-local files with mocked history input.
                  Qualified R0735: full11 controls/42 self-controls pass,
                    SCRIPT-CONTROLS0 asks test_rotate_changelog.py. Six exact
                    original-input refusals keep all bytes/no history; original
                    tool malformed control4fails/no errors, valid control passes.
                    Candidate truncation retains valid table shape yet refuses on
                    whole-section inequality. Other ledgers retain existing plans.
                    First fixture sizing/helper failures retained and corrected;
                    single-record crash owned .21.2 next. No Rust changes/retest.
                  Commit attempt1 consumed1 solely TASK-ACCEPTANCE: compressed
                    Ran11 test signature unrecognized; all other doctrines green.
                    Preserve full raw target/peer_ledger_guard_commit.log, correct
                    to exact actual Ran 11 tests / Ran 2 tests / rc=0 within boxes;
                    source2 unchanged, no gate bypass or rerun of Rust needed.
                  - [x] ROOT CAUSE — original public R0734 apply0 removes all16
                    rows; full54901B/39033B captures preserved. Original62ac1f2a
                    rotation source falsification: Ran 2 tests in 0.004s;
                    FAILED (failures=4),
                    zero errors; malformed placement fails, valid rotation passes.
                    target/peer_ledger_guard_original_controls_2.log.
                  - [x] FIX / LOCKSTEP — python3 -B scripts/project_env.py python3
                    -B -m unittest discover -s scripts/tests -p test_rotate_changelog.py
                    consumes0: Ran 11 tests in 0.013s; OK. Exact6 public refuses consume1
                    with LEDGER-STATUS, byte-exact/no write/no history. Complete
                    leading snapshot retention/reconstruction and damaged candidate
                    refusal pass. Book/live/canonical/COMMIT/doctrine/task aligned.
                  - [x] NO REGRESSION — python3 -B scripts/rotate_changelog.py
                    --self-test rc=0: rotate_changelog --self-test: 42 controls pass;
                    other-ledger normal
                    plans and valid full rotation/reconstruction remain green.
                    python3 -B scripts/check_script_controls.py consumes0: one
                    asked module test_rotate_changelog.py passes. Source2 exact,
                    project-local scratch/no external Git mutation; full raw in
                    target/peer_ledger_guard_proof.json. No Rust changes.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.21.2`
                  Status: `done`
                  Priority: P2, small bounded fix immediately after .21.1 and
                    before .20.1; independent rotation edge.
                  Owned2026-10-06 during .21.1 original-tool falsification:
                    after an unrepaired second rotation leaves one dated entry,
                    plan indexes entries[len(entries)] because its retirement loop
                    never enters; native Python raises IndexError rather than an
                    actionable no-safe-cut refusal. No current large-ledger loss
                    or size-bound relaxation claimed. Reset each control's original
                    input so this secondary defect does not confound .21.1 evidence.
                  Reproduction: plan on one dated record, with sufficient or
                    insufficient runway; zero-record shape shares the invalid index.
                  Impact: public plan/apply can crash for a small ledger instead
                    of explaining that no safe whole-record retirement remains.
                  Acceptance: explicit zero/one-record public refusals/no write,
                    preserved newest-entry contract, normal multi-record controls,
                    durable/book sync and clean separate commit.

                  Activated2026-10-06/R0736 after clean9ff1a010/all hooks0,
                    brief untracked0/native handoff OK. Own plan cardinality
                    refusal/public ValueError handling, ordinary controls/self-checks,
                    immutable base source/raw evidence, live/book/canonical sync.
                  Scoped understanding: complete existing public plan/apply/check
                    interfaces, newest-record retention loop and R0735 controls;
                    roadmap/live containment and existing annex guidance unchanged.
                    No Rust/provider/submodule surfaces involved.
                  Design before mutation: zero/one dated record cannot retire a
                    whole historical suffix while preserving the newest entry;
                    raise a precise ValueError before indexing, translate it at
                    public plan/apply boundaries to LEDGER-ROTATION refusal1/no
                    write. Current-status checks still accept a valid small page
                    with sufficient runway; existing multi-record plans unchanged.
                    First run ordinary zero/one public controls on named original
                    source, preserve full errors and source pins, then bounded fix.
                  Qualified R0736: baseline original9ff1a010 script/frozen2
                    source inputs, Ran 13 tests in 0.035s, FAILED(errors=10):
                    four public zero/one plan/apply and six three-ledger primitive
                    IndexErrors; all11 original controls pass. Full raw pinned
                    before interpretation, no original production edits at baseline.
                    Final source2 exact/full13 controls0/44 self-controls0,
                    staged SCRIPT-CONTROLS0; no write on public/direct refusal,
                    small valid status check and normal plans/reconstruction pass.
                    Book/canonical/live aligned; next .20.1 after clean commit.
                  - [x] ROOT CAUSE — baseline command python3 -B scripts/project_env.py
                    python3 -B -m unittest discover -s scripts/tests
                    -p test_rotate_changelog.py exit=1; Ran 13 tests in 0.035s;
                    FAILED (errors=10), all IndexError at plan's invalid index;
                    newest-entry loop never enters with zero/one record.
                    target/peer_ledger_small_baseline_saved.log, original9ff1a010.
                  - [x] FIX / LOCKSTEP — identical final command rc=0;
                    Ran 13 tests in 0.016s; OK. Public plan/apply and direct apply
                    refuse1/LEDGER-ROTATION/bytes unchanged, all three primitive
                    ledgers refuse ValueError before indexing. Whole status section
                    retained; book/live/canonical/task synchronized with next .20.1.
                  - [x] NO REGRESSION — python3 -B scripts/rotate_changelog.py
                    --self-test rc=0: rotate_changelog --self-test: 44 controls pass;
                    existing11 controls included in13 green, valid small check and
                    multi-record complete reconstruction pass. Staged python3 -B
                    scripts/check_script_controls.py rc=0:1 module asked/passes
                    test_rotate_changelog.py. Frozen2/full logs in
                    target/peer_ledger_small_proof.json; no Rust changes.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.20`
                Status: `active`
                Priority: P1, after completed ledger guards .21 and before profile
                  .15/MCP .17; qualify the privileged sample before expanding repairs.
                Goal: qualify and resolve foreign-principal retirement coordination
                  in administrative authority writers, then census the affected
                  family and repair every demonstrated gap in bounded leaves.
                Owned2026-10-06 during .18.2 source review, without dirty pivot:
                  authority/role_admin.rs::retire_role_in_one_transaction retains
                  only the administered tenant's Exclusive guard. It passes the
                  caller to authorize_in_tx and contains no fresh caller retirement
                  predicate. The HTTP gate is earlier. Published create_grant and
                  core grant_exceeds_boundary validate target tenant/boundary and
                  ceilings without constraining subject enrollment to that tenant.
                  At initial ownership this was source-only. R0737 .20.1 now
                  qualifies trusted foreign TenantAdmin issuance, live administrative
                  effect and queued/earlier races. P1 .20.2 owns repair; the full
                  writer population and settlement remain unqualified in .20.3.
                Reproduction/impact to adjudicate: real B role, legitimate finite
                  A TenantAdmin grant through the trusted public issuer and actual
                  allowed parent ceiling, controlled A target role. First prove
                  live HTTP retirement and its coupled records; then A operation
                  queued after middleware while B retires, and earlier actual A
                  administrative effect held while public B retirement starts.
                  Compare source/grants/epochs/principal/target retirements,
                  admissions/effects and actual PG wait edges. If reachable,
                  principal retirement can otherwise fail to fence a privileged
                  foreign-tenant action; no live or untrusted issuance claim.
                Acceptance: qualified public positive/negative or exact falsifier,
                  immutable producer/frozen inputs/full raw/native teardown, then
                  minimal complete principal-aware sorted guards/fresh retirement
                  under the same writer transaction where demonstrated. Preserve
                  all authority/refusal/effect/epoch/rollback/uncertain-commit
                  contracts and no retry/upgrades. Audit remaining writer callers,
                  schedule each actual gap, ordinary matched/adjacent PG/strict/
                  library/fmt/book/live/canonical and clean commits per bounded leaf.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.1`
                  Status: `done` — REPAIR-0737.
                  Goal: public foreign TenantAdmin reachability and immutable
                    role-retirement writer baseline, live/fresh/queued/earlier
                    controls with real issuer, target and coupled effects. Stop
                    speculative impact at the exact failed public premise if false.
                  Active2026-10-06 / REASONBRAID-REPAIR-0737: clean base
                    a246f01b6ad2e72c667a88bffd5b0cf254b3441b; read actual
                    issuer/core ceilings, role writer/HTTP gate, authority book
                    and canonical ordering. No reachability/effect claim yet.
                    Temporary own-fixture producer and four bounded controls;
                    keep unchanged production, freeze before run/interpretation.
                    Source-comment overstatement also owned by .20.3: role_admin
                    says every subject grant while SQL revokes only target tenant;
                    correct in its bounded census lane after this baseline.
                  In-flight evidence2026-10-06: source362/historical9 frozen;
                    supervised native PG session92893, cluster run-ygsslwzl,
                    port49922, runner46823/PG46847/Cargo46893/compiler46916.
                    Complete progress/sample captures pinned before reading;
                    macro-load dyld/fcntl snapshot, whole delay cause remains
                    owned P2 .16. No runtime administrative result yet.
                    Public isolated candidate forward/reverse checks rc=0 and
                    both full fixture identities exact; producer remains candidate
                    until complete raw result and native teardown are consumed.
                  Attempt1 consumed130 compile-only before source correction;
                    source362/historical9/full418B outer/109B command/325B receipt
                    pinned exact; native observed PIDs/groups absent, port49922
                    refused61, no postmaster.pid, stopped workspace retained.
                    Fixture-order review caught alphabetic race-before-live order;
                    corrected to live/fresh/queued/earlier and a FromRow source
                    reader. Attempt2 freezes new362 bank before native run.
                    Prior candidate/whole fixtures/raw/sample stay archived.
                  Attempt2 consumed130 after compile-only stall; source362 and
                    historical9 remain exact. Full raw/receipt and all observed
                    PID/group absence saved in target/peer_admin_role_attempt_2_proof.json;
                    port50062 refused61, run-3bmu4p_y stopped/retained. Optional
                    sample86039 consumed143, native process/group absent; no completed
                    sample. Bounded readonly dtruss probe refused1: sudo requires
                    password, no trace collected. One identical native attempt3
                    follows without source/permission delta before access escalation.
                  Attempt3 consumed130/native absence after initial compiler
                    progress; full final260B command shows compile finished in
                    8m39s and test executable launched, no running-tests line or
                    control output. Scope excludes any runtime test qualification.
                    Native group absence covers the unobserved launched test PID;
                    do not invent that PID. Port50758 refused61; run-0s1fx8ge
                    retained. Public reverse restores all361 originals exactly.
                    Same four controls now use the retirement suite actual public
                    enrollment fixtures, without recruitment/profiles/nodes or
                    thread settlement. Ordinary focused eight adjacent controls
                    accompany them; no production or public-premise change.
                  Acceptance: full raw/frozen inputs/actual waits/effects and native
                    absence, replay/whole-file identity, source restoration and
                    clean evidence commit before any production writer repair.

                  Qualified attempt4: actual retirement12 controls,10 pass/exact2
                    desired failures/0 ignores/filters/compiler warnings; all8 old
                    tests plus live/fresh positives pass. Trusted public finite A
                    TenantAdmin grant to real B role reaches exact A admission/
                    boundary/coupled applied effect. Queued backend7888 waits on
                    A holder7887, B retirement commits before release, A then200.
                    Earlier backend7896 held at scoped A admin-effect INSERT by
                    holder7894; B commits while held and has no wait behind A.
                    Captured nine A grant fields remain exact/active; own A/B
                    grants revoke and corresponding epochs each advance once.
                    All request/holder/trigger cleanup consumed before assertions.
                    Source362/historical9/full captures exact before interpretation;
                    PG34995 consumed101. Native observed10 PIDs/9 groups absent,
                    50983 refused61/no postmaster.pid/run-nwhkjgo_ stopped/retained.
                    Optional sample child-15/timeout/no complete sample, no cause;
                    final lsof1/empty is recorded accurately. Public reverse checks0
                    restore all361 originals/temp removed, prior9 producers exact.
                    Producer24086B/SHA48bcbb4919861afde75c782b39ebdcd17289805bfe447dceb1ca0d1fbe369063
                    is raw-identical; four isolated public checks rc=0/full files
                    exact. Master target/peer_admin_role_proof.json; canonical
                    docs/decisions/2026-10-06_role-retirement-can-outlive-its-foreign-administrator.md.
                  - [x] **ROOT CAUSE (WHY + WHERE)** — target-only Exclusive guard
                    in authority/role_admin.rs omits caller B's identity/retirement
                    scope; authorize_in_tx does not impose global liveness, early
                    middleware predates target wait. Scoped R0674/0676/0677 history
                    reviewed. Actual 10 pass/exact2 desired failures/exit=101.
                  - [x] **ADDRESSED (verified)** — this evidence leaf qualifies
                    the privileged premise and two negative orders; repair is P1
                    .20.2, not claimed here. Public live200/fresh403 falsifiers,
                    exact actual PG waits/snapshots/effects and immutable replay
                    checks rc=0 make evidence durable after source restoration.
                  - [x] **NO REGRESSION** — all8 existing retirement tests pass,
                    all361 original inputs restored exactly, temporary module
                    removed, nine producers unchanged. No retained Rust change
                    or new strict/library qualification claim in this commit.
                  - [x] **FIX / LOCKSTEP** — book/live/canonical/replay guide align,
                    whole standing5279B/16 rows unchanged; next .20.2 pending
                    clean per-leaf commit. Post-commit settlement remains .20.3;
                    P2 book CLI selector hazard owned/scheduled .22.1.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.2`
                  Status: `done`
                  Goal: fix every demonstrated privileged principal-liveness gap
                    in a separately owned bounded writer lane, shared current
                    principal routing/complete canonical coordination where needed.
                  Acceptance: ordinary matched public controls, preserves existing
                    writer contracts, focused PG/strict/library and durable/book
                    sync; one clean commit per lane, no broad speculative rewrite.

                  Active2026-10-06 / REASONBRAID-REPAIR-0738 after clean
                    181645a142093fa7bc8e169557dcb732f0beb2bc/all hooks0/native
                    handoff OK/brief0. Requirements, actual issuer/evaluator/writer,
                    principal router/open/close/error mappings/transaction owner,
                    retirement fixture and authority book reviewed before edits.
                  Bounded implementation: move unchanged minimal principal-ID
                    routing to authority's private shared module (typed guard
                    storage errors), reuse in open/close and role retirement.
                    Initial target Shared routing context and complete final
                    target Exclusive/caller Shared context spend one15s budget;
                    canonical owner sorts/merges strongest scopes. Fresh route
                    and retirement recheck precedes admission/domain locks.
                    Typed retired/binding errors roll back with403/409 and no
                    forged authorization receipt; preserve existing committed
                    authorization/reason/not-found/no-op/effect/epoch semantics
                    and unconfirmed-commit mapping. No retry/guard upgrade.
                    Promote matched four baseline controls into ordinary suite;
                    existing retirement and adjacent profiles/recruitment/authority
                    PG controls, strict all-target lint/library/fmt verify shared
                    move. No post-commit settlement or other-writer safety claim.

                  In flight: native PG26993/run-7b1qtuf2/port51710, repaired
                    source362/ten historical producers frozen before run. Six
                    ordinary controls include Shared-holder final-writer wait,
                    strongest same-tenant self retirement and invalid-reason
                    admission-only regression. Full raw/native observation before
                    interpretation; strict/library/fmt pending this exact source.

                  Compiler observation: actual server-lib rustc51954 is sleeping
                    at the recorded instant; no whole-delay cause is inferred.
                    One bounded sample wrapper75656 consumes0/child47190 -15
                    after6s timeout; no completed stack file, no causal sample.
                    Its raw125B output/receipt are pinned in the repair master;
                    diagnostic PID/group included in final native absence census.
                    Existing P2 .16 retains root-cause investigation ownership.

                  Small book defect owned here before correction: the retirement
                    response table says unauthorized caller changes nothing,
                    although ordinary authority denial commits an admission.
                    Specify the denied audit/no effect and distinguish retired
                    pre-admission refusal; the old root is directly visible in
                    authorize_in_tx and retained writer result ordering.

                  Additional bounded diagnostics consumed: sample2 wrapper12583
                    rc=0/child82819 -15 at30s/no completed sample. OS-log wrapper
                    30158 rc=0/child81842 rc=0, scoped1248B contains only its own
                    invocation/no independent compiler evidence. Installed-manual
                    target-only/noText spindump child86971 refuses77: live sampling
                    requires root; no trace/report or root authority obtained.
                    Full compiler lsof rc=0/13661B captures FD9/displaydoc and
                    mapped serde_derive, not an exact blocked syscall/library.
                    Neither tool denial is an automatic approval-review rejection.
                    All diagnostic PIDs/groups join final native absence census;
                    no OS policy or permission-mode causal claim is made.

                  Attempt1 consumed130 after15m compile-only/no runtime output;
                    source362/ten producers exact. Complete420B outer/109B command/
                    327B receipt pinned in target/peer_admin_role_repair_attempt_1_proof.json.
                    Native13 observed PIDs/12 groups absent/51710 refused61/no
                    postmaster.pid; stopped run-7b1qtuf2 retained/protected.
                    One identical native attempt2 follows with no source, permission
                    or compiler-option delta; no whole-delay cause is inferred.

                  Retry48648 runs run-l95ic6md/52123, runner90108/PG90123/
                    Cargo90146/compiler90155. Native descriptors show more mapped
                    macro libraries than attempt1 and FD9/schemars_derive versus
                    first displaydoc; this is a later loading state, not proof
                    of the blocked syscall or a retry-induced cause. Actual
                    runtime qualification remains pending.
                    Installed documented LLDB help24468 rc=0, local module-cache
                    override/no init/external symbol lookup before attachment.
                    Bounded wrapper47312 rc=0/child94752 -15 after20s attach
                    timeout; no successful attach/backtrace/detach acknowledgment.
                    Native exact debugger PID/group absent/compiler S, no T state
                    observed. Native thread census rc=0/450B lacks symbolic wait
                    channels; full retry FD census rc=0/29939B pinned before read.

                  Verified diagnostic cleanup correction: scoped OS log2691B
                    identifies debugserver94753 attaching to compiler90155. Native
                    94753/parent1/group94753/--setsid is still live at17m even
                    though parent LLDB94752 group is absent. The temporary wrapper
                    assumed parent-group termination covered its helper; it did
                    not. Owned here before cleanup, exact native argv/group checked,
                    SIGTERM only verified group94753, native PID/group absent.
                    Compiler remains S at23:06; no compiler/system-service signal,
                    no helper exit-code invention. Full cleanup evidence:
                    target/peer_admin_role_repair_attempt_2_debugserver_cleanup.json.
                    Future probes capture helper groups while parent is alive and
                    consume/close every owned group; avoid repeating this wrapper.
                    This is a verified per-probe defect/fix, not a whole debugger
                    family or general handoff-checker qualification.
                    Same compiler's later FD9 changes schemars_derive→time_macros,
                    with full36289B snapshot/source362/ten producers exact. This
                    confirms temporal loading progress; cause remains P2 .16.

                  Actual retirement capture:14 pass/0 fail/ignore/filter and no
                    compiler warning,90.88s after24m51 build. Full23419B raw
                    target/peer_admin_role_repair_attempt_2_retirement_saved.log
                    SHA d886a284f0583622c3e9c6a893a0424f5beb8a4f7db8d5f86602a2c0fcbabb88;
                    source362/ten producers exact before interpretation. Queued
                    final Exclusive backend40286 blocked by Shared holder40176,
                    B200 during hold then A403/no admission/effect/epoch change.
                    Earlier A effect INSERT40337 blocked by40297; B guard40339
                    blocked by40337, writer unfinished; A200 then B200 after
                    release with coupled admissions/effects/own epoch advances.
                    Six new/eight original controls pass, including strongest
                    self-retirement and three invalid admission-only reasons.
                    Runner48648 now profiles, launched binary50880/no results
                    yet; adjacent/strict/library/final native teardown pending.

                  Attempt2 consumes101: retirement14 pass, profiles187 pass/
                    sole failure at queued-decline control line652; remaining8
                    suites do not execute. Complete110192B outer SHA
                    4691934f93644cc0e3e75bbc993a27a1910f241b3ff00bab8c2e2dd2ee882fdb,
                    profiles86434B SHAfd2b88442fe1cf0ffa1a0d7cf55393780bb02dfb0679678ca52d5a2d0cb2bdb3,
                    full receipt and source362/ten producers exact. Native17 IDs/
                    14 groups absent,52123 refused61/no postmaster.pid; stopped
                    run-l95ic6md retained/protected, no background job remains.
                  Regression owned before correction: human retirement now queues
                    at an unnecessary initial Shared routing context instead of
                    the original final Exclusive writer. Native owned waits show
                    writer36548 and reply36549 both Shared behind holder36527;
                    the test's writer-before-reply exclusion premise is absent.
                    Human has no role identity/retirement route to discover. Keep
                    its existing one-context target Exclusive contract, using an
                    empty principal route directly; Role still uses minimal routing
                    then complete final guards/fresh liveness. Preserve the original
                    queued-decline test unchanged and requalify the final source.

                  Corrected attempt3 active: native8655/run-iyt6scnk/54064,
                    runner40890/PG40914/Cargo40927/compiler40933. Frozen362
                    source inputs/ten producers in the fresh master; only private
                    principal.rs and role_admin.rs change from attempt2. Human
                    uses the empty route and direct Exclusive context; Role
                    retains both bounded contexts. No control or deadline weakened.
                    Final ten PG suites/strict lint/library/fmt/docs/native closure
                    remain before signoff; no draft14-pass reuse as final-source
                    qualification and no wider writer/settlement inference.
                    Final-source fmt rc=0, generated book/pages/links/docpaths
                    rc=0; complete permanent5279B status section remains exact.
                    Runtime binary42817 launched after1m38 build; no final result
                    yet. Diagnostic proof-reference inspection's mixed string/dict
                    formatting mistake corrected without historical-proof edits;
                    both previous proof files verified and pinned in master.

                  Corrected retirement result:14pass/0 fail/ignore/filter/warning,
                    80.10s/build1m38. Complete23418B raw SHA
                    fce6dbe4a7651f4d7b1f831f72e424837974c4ddd09abce6b724fd0bc26b5c8a,
                    source/bank362 and ten producers exact. Queued Exclusive88855
                    blocked by Shared88740; B200 while held/A403 after release
                    without A admission/effect/retirement/epoch change. Earlier
                    A effect INSERT88915 blocked by88866; B Exclusive88868 blocks
                    behind88915, then A200/B200 and coupled records/epochs after
                    release. Foreign grant nine fields unchanged/active. Profiles
                    Cargo89273/compiler89312 now compile; wide checks pending.
                    Wrong-interpreter shell acceptance invocation consumed1/
                    SyntaxError and corrected bash invocation0; unstaged check
                    is explicitly not final staged acceptance qualification.

                  Corrected unchanged queued-decline control now prints ok in
                    actual profiles harness. Its whole support file remains
                    byte-identical to failed attempt2. Full progress13 command
                    saved34223B SHA73123203b3649e7a7f57ee0388925e67364ba2bdef54f8fbdc5fc055ae26d931
                    before interpretation, source/bank362 and ten producers exact.
                    Original HTTP post-wait/MCP same-refusal assertions pass;
                    full188-suite count/remaining8 suites/strict/library pending.

                  Corrected profiles completes188pass/0 fail/ignore/filter/warning,
                    188.79s/build1m10. Full85634B saved SHA
                    67be7226310fcc9032d256d6b4ca10a374b687b182c1a6024434d6fd44f068ee;
                    source/bank362/ten producers exact. Combined final-source202
                    PG passes so far; authority Cargo15112/test17349 now launched,
                    remaining8 suites/strict/library/final native closure pending.

                  Adjacent progresses on identical final source: authority22,
                    transaction16, issuance14, command ordering7 and effects26
                    all pass/zero fail/ignore/filter/compiler warning. Full complete
                    captures pinned in repair master adjacent_captures before read;
                    seven suites/287 PG passes so far. Enrollment35335/test35962
                    launched; federation/MCP/strict/library/final native closure
                    pending. Native census records observed descendants/groups,
                    not invented process IDs for unsampled short-lived phases.

                  Final PG8655 consumed rc=0:309 tests across ten suites
                    retirement14/profiles188/authority22/transaction16/issuance14/
                    command7/effects26/enrollment9/federation6/MCP7; zero failures,
                    ignores, filters or compiler warnings. Whole129095B outer
                    target/peer_admin_role_repair_attempt_3_outer_saved.log SHA
                    b10228c02aa3d0807eba38883ab967fc8c56dd4dea4a8caf14421869bcb38acd
                    pinned/source+bank362/ten producers exact before interpretation.
                    Native33 observed PIDs/18 groups absent,54064 refused61/
                    successful run-iyt6scnk removed. Strict all-target server
                    clippy -D warnings now runs; library/final docs/gates/commit
                    still required. No post-commit foreign settlement/family claim.

                  Final-source strict verification consumed rc=0:
                    python3 -B scripts/project_env.py cargo clippy --locked
                    -p reasonbraid-server --all-targets -- -D warnings,
                    33m44. Complete183B raw saved/pinned before interpretation,
                    source+bank362/ten producers exact; all observed lint PIDs/
                    groups absent. Library24817 now runs on identical source;
                    final documentary gates and per-leaf commit remain.

                  Final-source library24817 consumed rc=0:297 tests/293 pass/
                    0 fail/four unchanged default ignores/0 measured/filter,
                    42.76s/build1m13; complete24611B raw pinned before read.
                    Native three observed PIDs/one group absent; source+bank362/
                    ten producers exact. PG309/strict0/library293+4/fmt0 are
                    complete; final documentary gates/per-leaf commit follow.

                  Final rotation check consumed1 as intended: DEV_NOTES runway
                    1543B is below derived p90 2768B. Routine lossless dev-notes
                    rotation is owned here before mutation, using public plan/apply
                    and complete frozen dirty-input reconstruction/identity checks.
                    Keep permanent LIVE_STATUS5279B/16 rows byte-exact; no cap or
                    runway relaxation and no new tooling defect is inferred.

                  Final staged acceptance/docpaths/runway checks rc=0. Knowledge
                    map generator rc=0/exact stdout staged; first copy helper's
                    guessed title assertion refused1 before writing, corrected
                    against observed versioned title without source/data changes.

                  Completed2026-10-06 / REASONBRAID-REPAIR-0738: qualified
                    bounded retirement writer repair and shared router; six new
                    ordinary controls, final PG309/strict0/library293+4/fmt0.
                    Book/pages/links/docpaths rc=0; runway after rotation rc=0.
                    Public dev-notes plan/apply rc=0:16 retired/15 kept, whole
                    dirty74457B reconstruction exact through181645a/d0f83a blob.
                    First reconstruction helper's guessed marker refusal1 corrected
                    to actual footer; no ledger restoration or output invention.
                    Whole standing5279B/16 rows remain exact/G6/G7/G8 unchanged.
                    Native verification jobs consumed and observed groups absent;
                    final hooks/commit/handoff follow. Next .20.3 pending only
                    after this clean commit; no foreign settlement/family claim.
                  - [x] ROOT CAUSE: actual R0737 public retirement baseline
                    rc=101/10 passed and exactly two desired race failures;
                    target-only guard plus pre-wait middleware allows queued and
                    earlier foreign administrator races. Intermediate profiles
                    rc=101/187 passed+one original queued-decline failure locates
                    unnecessary Human Shared routing; source/native owned waits
                    establish writer/reply Shared behind same holder.
                  - [x] ADDRESSED: corrected native PG runner rc=0/309 passed
                    across ten suites, including14 retirement and188 profiles;
                    actual queued A403/no admission/effect/epoch change, earlier
                    A200 then B200 behind retained caller guard, strongest self
                    retirement and three admission-only invalid reasons. Original
                    queued-decline support file byte-unchanged and passing.
                  - [x] NO REGRESSION: python3 -B scripts/project_env.py cargo
                    clippy --locked -p reasonbraid-server --all-targets --
                    -D warnings rc=0; cargo test --locked -p reasonbraid-server
                    --lib rc=0/293 passed/four unchanged default ignores;
                    cargo fmt --all -- --check rc=0. Complete source+bank362/
                    ten historical producers/full captures exact before read;
                    observed native check PIDs/groups absent, PG54064 refused61.
                  - [x] DOCS / LOCKSTEP: mdbook build docs/book rc=0,
                    build_book_pages.py --check rc=0, book links/docpaths rc=0,
                    rotate_changelog.py --check after public lossless rotation
                    rc=0. Book/live/canonical/replay/task records align; standing
                   5279B section and16 rows byte-exact. Explicit settlement and
                   writer-population limits remain owned by pending .20.3.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.3`
                  Status: `done`
                  Goal: census the affected caller/writer family from public
                    authority contracts and own sources, ensuring each unqualified
                    surface has concrete repair or qualification ownership.
                  Scope limit carried from .20.1: controlled target/caller have
                    no pending invitations or seats; post-commit thread settlement
                    is deliberately outside the sample. Census its own principal
                    lifetime and authorization path separately, alongside other
                    administrative writers, before any route-wide safety claim.
                  Acceptance: explicit population/exclusions/remaining owners,
                    tool-derived evidence and qualification limits; never promote
                    one role-retire sample to all administrative writers safe.

                  Active2026-10-06 / REASONBRAID-REPAIR-0739 after clean
                    3ebf32f4af8aa2b4e43b58dfe10e3e2001534e31/all hooks0/brief0/
                    native handoff OK. Own administrative writer/public contract
                    population and separate post-commit thread settlement census;
                    retain qualified sample limits and concrete P1 owners before
                    broader safety claims. Own source-comment corrections for
                    tenant-bound revocation and pre-admission receipt refusals.
                    No provider invocation, submodule implementation inspection,
                    pin change or production writer rewrite in this census slice.

                  Source-comment defect owned before edits: metrics admission
                    comment claims only dev enrollment/card import produce grant
                    subjects in their own tenant, but R0737 trusted public issuer
                    qualifies a real foreign TenantAdmin subject. Retain deliberate
                    own-tenant metrics selection while removing the false closed
                    producer/access-preservation inference; this is source-comment
                    correction, not a new metrics runtime qualification.

                  Census source-only findings owned2026-10-06 before comment
                    correction: closed17 administrative effect kinds/15 writer
                    entry points/16 HTTP routes. Fourteen writers retain target
                    guards (card import adds card origin), without the qualified
                    retirement writer's caller routing/fresh retirement contract.
                    This is a source-established coordination gap, not a proven
                    post-retirement public effect for each sibling. Concrete P1
                    public qualification/repair lanes .20.4–.20.8 below; require
                    real foreign issuer premise/actual waits/committed snapshots
                    and exact falsifiers before any production sibling rewrite.
                    Separate settlement: retire_role commits first and then invokes
                    settle_retired_threads; its fresh per-thread run_thread_command
                    has only target Shared, claims idempotency then admits without
                    the retained foreign caller's retirement predicate. Public
                    foreign-seat/invitation reachability/result remains unqualified;
                    .20.4 owns it and .20.9 owns remaining direct command callers.
                    Same-key successful replay is historical evidence, distinct
                    from a fresh command applying after principal retirement.
                    Source comments also distinguish tenant-only revocations and
                    no-op protected state from committed audit/effects.

                  Documentary checks: book/pages/links/docpaths rc=0. Actual
                    runway session51999 consumes1: CHANGELOG771B headroom below
                    derived p90 1164B. Helper metadata incorrectly assigned0 in
                    a success-only loop; corrected to actual1 before signoff,
                    complete raw retained, no passing rotation qualification.
                    Routine public changelog plan/apply/whole-input reconstruction
                    owned here before mutation, frozen exact dirty input. No cap
                    relaxation; standing LIVE_STATUS remains5279B exact.

                  Routine changelog rotation verified: public plan/apply rc=0,
                    derived11640B target;16 retired/109 kept/immediate83955B.
                    Complete95229B frozen dirty-input reconstruction exact from
                    retained82432B and named3ebf32f4 predecessor suffix12797B;
                    git show/cat-file identities agree. Subsequent runway rc=0.
                    Independent named-base authority census rc=0/full output
                    byte-exact155 files/3822147B/32 locations; public API census
                    self-test rc=0/7 controls. Snapshot17 variants equals source
                    constructors,15 entry points/16 routes; no family runtime claim.

                  Related current book defect owned before correction: deployment
                    observability section claims dev enrollment/card import are the
                    only reachable producers and therefore no caller loses metrics
                    access. Trusted foreign issuance R0737 refutes that premise.
                    Correct the book to the intentional own-tenant gate without
                    inventing metrics runtime qualification; same scoped census
                    correction as the source comment, no executable change.
                    The same book paragraph says every call commits an admission;
                    preliminary identity/retirement/tenant refusals precede that
                    gate. Scope its audit claim to ordinary own-tenant admissions
                    before the book edit; no new runtime guarantee.

                  Strict all-target server clippy --locked -D warnings consumes
                    rc=0/27m05; complete183B raw pinned/source362/ten producers
                    exact before interpretation, observed native lint groups absent.
                    Library88894 now running; documentary final checks still needed.
                  Census tool defect owned before any tool repair: actual public
                    baseline labels metrics/backups pool tenant-admin inspection,
                    although admit_own_tenant_admin calls ordinary authorize_guarded.
                    classify scans GATES needles in reached bodies including
                    comments; its explicit negative comment mentions the unused
                    exception and falsely credits the stronger gate. Minimal actual
                    control with identical executable calls reproduces ordinary
                    pool-authorize versus comment-induced inspection, rc=0 witness
                    (not a repaired tool pass). Existing seven self-controls pass
                    but do not cover this case. Row route/handler inventory and
                    separately source-reviewed17-kind/15-writer mapping remain
                    bounded; gate-label correctness is explicitly withdrawn here.
                    P1 .20.10.1 owns actual red/repair/ordinary script controls,
                    next before using the classifier in wider .20.9 qualification.

                  Additional related source-comment defect owned before edits:
                    refuse_retired_principal says retirement revokes its grants
                    and therefore refuses every authorized route. R0737 establishes
                    foreign grants remain active; middleware itself supplies the
                    preliminary principal fence on the control API router. Scope
                    the comment to that router and its preliminary position, not
                    every separately mounted server path or post-wait action.
                    Current library88894 is stale relative to this required comment
                    correction; preserve full frozen attempt1/native evidence and
                    consume/close it before editing source, then fresh final-source
                    strict/library/fmt. No elapsed-time/compiler-cause termination
                    rationale or reused old-source final qualification.

                  Attempt1 library88894 consumed130/compile-only/no runtime
                    qualification for necessary source-comment completion, not a
                    timer or compiler-cause claim. Full109B raw/source362/ten
                    producers pinned before interpretation; verified native owned
                    group88903 received SIGINT, observed PIDs/groups now absent.
                    Attempt1 strict0/27m05 remains historical source qualification,
                    not final-source evidence. Exact master retained in
                    target/peer_admin_family_attempt_1_proof.json.
                    Final attempt2 also scopes the normal retirement receipt versus
                    later settlement error, the preliminary control-router fence
                    (foreign grants remain active) and irreversible seat-removal
                    rationale without an unqualified settlement guarantee. All
                    nonblank noncomment bytes equal original source; frozen362
                    inputs/ten producers in fresh bank_2, fmt --check rc=0.
                    Final-source strict48536 consumes0/10m11, complete183B raw
                    pinned before interpretation; observed native PIDs/groups absent.
                    Library80647 now runs target/peer_admin_family_library_2.log/.pid;
                    final library/staged gates/commit still required. Read-only
                    sample57722 of exact compiler89336 sampled1s then processes
                    symbols (74710/74735/group74710); no cause/result inferred.
                    Dependent sample-read helper consumed1/FileNotFoundError
                    before sample completion; correction recorded in master, await
                    actual completion before raw pin/read. Both native jobs remain
                    owned here during final verification.

                  Final qualification2026-10-06: final-source strict48536 rc=0/
                    10m11; library80647 rc=0/293pass/0fail/four byte-exact default
                    ignore lines/0filter/45.30s, build21m22. Complete raw183B/24612B
                    pinned before interpretation; frozen362 inputs/ten historical
                    producers exact and all observed check PIDs/groups absent.
                    Ancillary sample57722 consumed143 after required library pass;
                    exact native sampler argv/group74710 verified before SIGINT
                    then SIGTERM, both observed PIDs/whole group absent. Full driver/
                    stop/absence retained, no processed report or whole delay cause.
                    Existing P2 .16 remains owned. No fresh R0739 PG result.

                  - [x] ROOT CAUSE — named-base census_authority_paths.py rc=0
                    reads155 own Rust files/3822147B/32 fixed-name locations,
                    byte-exact rerun. Independent declaration/constructor set
                    control rc=0 finds17 variants; actual API closure and direct
                    source review map15 writers/16 routes. R0737's trusted foreign
                    issuer premise refutes the source/book own-tenant-only producer
                    claim. Minimal classifier control rc=0 witnesses wrong stronger
                    label from a negative comment; this separate defect is owned
                    by .20.10.1, with no repaired-tool claim here.
                  - [x] ADDRESSED — source-comment comparison rc=0: both edited
                    Rust files retain exact nonblank noncomment bytes. Snapshot
                    records17 kinds/15 writers/16 routes, guards/exclusions and
                    concrete P1 .20.4–.20.10 qualification/repair owners. Receipt,
                    tenant-bound revocation, preliminary-router and metrics claims
                    are scoped to reviewed contracts; no family runtime guarantee.
                  - [x] NO REGRESSION — python3 -B scripts/project_env.py cargo
                    clippy --locked -p reasonbraid-server --all-targets -- -D warnings
                    rc=0/10m11; cargo test --locked -p reasonbraid-server --lib
                    rc=0/293pass/0fail/four unchanged default ignores/0filter/45.30s;
                    cargo fmt --all -- --check rc=0. Final frozen362 inputs and
                    ten historical producers exact, observed native checks closed.
                    Initial library130 is compile-only, not runtime qualification.
                  - [x] DOCS — build_book_pages.py generation/check rc=0,
                    mdbook build rc=0, bash scripts/check_book_links.sh rc=0,
                    bash scripts/check_docpaths.sh rc=0 and rotate_changelog.py
                    --check rc=0. Routine public16-record rotation reconstructs
                    frozen95229B dirty input exactly using the named predecessor;
                    standing LIVE_STATUS5279B/16 rows exact, G6/G7/G8 unchanged.
                    Book/live/canonical/artifact/task records retain explicit
                    unqualified settlement, sibling writers and classifier labels.

                  Final staged checks: bash scripts/check_task_acceptance.sh
                    rc=0 (own closing leaf answers every question with tool output),
                    bash scripts/check_docpaths.sh rc=0, rotate_changelog.py
                    --check rc=0, git diff --cached --check rc=0. Generated
                    knowledge map consumes0; exact80945B stdout staged and new
                    canonical record indexed. Per-leaf hooks/commit/handoff follow.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.4`
                  Status: `done`
                  Priority: P1 after .20.10.1 classifier repair; before live peer use.
                  Goal: qualify and repair foreign-administrator post-commit thread
                    settlement, separately from the qualified retirement transaction.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.4.1`
                    Status: `done`
                    Goal: immutable public baseline with actual pending invitation
                      and accepted seat; live foreign-admin and same-tenant self-admin
                      retirement, fresh retired
                      caller refusal, controlled gap after administrative commit and
                      queued/earlier per-thread command. Couple retirement records,
                      authorization/idempotency/thread events and actual wait edges.
                    Acceptance: public eligibility/reachability premises first; exact
                      result/falsifier and commit boundary, full source/raw/native
                      closure, original producer/replay/restoration and book/live sync.
                      Do not infer route rollback from a later settlement failure;
                    inspect headers as well as both commits. The source returns
                    a settlement error through ? before constructing the normal
                    receipt-bearing response, so a committed retirement alone
                    does not guarantee a receipt on every final HTTP error.
                    Active2026-10-06 / REASONBRAID-REPAIR-0741 after clean
                      55138bf6a75b1603ef96c214f80aa35c5cc274e8/all26 hooks0/
                      brief0/untracked/native handoff OK. Own named original
                      public settlement premise and actual foreign/self-admin
                      invitations/seats, controlled transaction gap and per-thread
                      command ordering, original source/raw/producer/replay custody.
                      Preserve administrative commit and final response separately;
                      no production repair or live-provider activity in this leaf.
                    Scoped readiness: ROADMAP4.1–4.5/8.1/10.5/10.7, ADR015,
                      participant-removal and tenant transaction canonical records,
                      administrative writer/retry/error boundaries, actual public
                      invitation/acceptance and existing14 retirement controls,
                      and book authority/protocol/node-channel sections reviewed.
                      Temporary five controls append only to the existing admin
                      support fixture; original source is an exact prefix. Native
                      PostgreSQL uses published runner/actual callbacks, named362
                      explicit input bank and11 historical producers frozen before
                      runtime. No full transitive compiler identity claimed.
                    Original/test banks each362 inputs exact,11 historical
                      producers unchanged, temporary five cases appended after
                      byte-exact original14 controls. Published19750B producer
                      SHA bef24dae4159d29fd41eb2aec7482676103a4b828dbdb0b3866b26192fc86a16
                      reconstructs both sources with six mechanical commands0;
                      original raw and published bytes identical. fmt/check rc=0.
                      Native baseline session33339/root85617 used the published
                      RB_DEMO=0 bash scripts/run_pg_tests.sh retirement. Owned PG
                      receipt matched native descendant and exact workspace argv.
                      Master target/peer_admin_settlement_proof.json owns complete
                      raw/native/source custody; actual result is below.
                    Qualified original result2026-10-06: runner33339 consumed101;
                      all14 existing controls plus live/fresh positives pass16,
                      exactly three desired failures,0 compiler warnings/ignores/
                      filters. Queued first idempotency INSERT waits behind18278,
                      A retirement already visible, B200 before release; then A200/
                      two removals under the retired caller. Earlier event INSERT
                      waits behind18318, but B200 finishes while held; A then200/
                      two removals, no B guard wait. Self-admin200 retires/revokes
                      its own grant but removes0; invited/accepted states persist
                      with two denied stable keys. Eligible Human retry409/no_op/
                      removed0 leaves both states/keys unchanged. Source-derived
                      hashes reproduce both stored Role hashes and differ for the
                      actual Human retry; the conflict occurs before admission.
                      Full79214B outer/78120B command pinned before interpretation;
                      frozen362/11 producers exact. Observed34 native IDs/12 groups
                      absent,62854 refuses61, stopped run-u6am8ops preserved.
                      Actual public reverse-check/reverse0 restore362 original
                      inputs, preserving11 historical/new raw/published producers.
                      No temporary Rust remains. Live/book/canonical documentation
                      complete; final fmt/generator/check/native book/links/runway0,
                      renderer683 headings/zero missing anchors. Clean per-leaf
                      commit closes baseline; implementation remains .20.4.2.
                    - [x] **REPRODUCE / ISSUE** — original19-case native suite above:
                      actual16 pass/exact3 desired failures and measured Human retry.
                    - [x] **ROOT CAUSE** — complete raw/blocker/readback plus shared
                      command target-only guard/no fresh retirement check; self
                      grant revoked before admission and principal-bound hash
                      conflicts on stable key before retry admission. Record:
                      docs/decisions/2026-10-06_retirement-settlement-re-admits-a-retired-administrator.md.
                    - [x] **FIX / ADDRESSED** — this leaf completes immutable public
                      baseline qualification, not production repair. Trusted/live/
                      fresh premise and actual waits qualify defects; restore all
                      originals and own immediate P1 .20.4.2 implementation.
                    - [x] **NO REGRESSION** — all14 existing tests plus two positive
                      controls pass; original support is byte-exact after actual
                      public reverse0. Final tracked delta contains no Rust source;
                      no fresh strict/library claim. Six isolated replay mechanics0.
                    - [x] **LOCKSTEP** — four live docs, book/derived checks, canonical
                      baseline/index/historical qualification and replay README;
                      permanent5279B/16 rows byte-exact, G6/G7/G8 unchanged.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.4.2`
                    Status: `done`
                    Goal: repair each demonstrated fresh-settlement principal gap
                      through the smallest shared command-path contract, preserving
                      historical idempotency replay and independently committed
                      retirement, per-thread error/count/retry semantics.
                    Priority: P1 immediately after .20.4.1 clean baseline commit.
                    Owned measured defects: fresh commands omit caller retirement
                      recheck/retained foreign coordination; self-grant revocation
                      denies required removals, and denied stable keys prevent
                      different eligible administrators from recovering them.
                      Reproduce via immutable R0741 five-control producer at55138bf6;
                      impact: unauthorized fresh effects and unsettled invitations/
                      seats despite a committed permanent retirement. Preserve
                      retired-principal refusal and authored audit/history; resolve
                      consequence/re-admission semantics before changing the writer.
                    Acceptance: ordinary matched controls/adjacent command and
                      retirement checks/strict/library/fmt and clean per-leaf commit;
                      no all-command-caller claim without separate .20.9 census.

                    Split2026-10-06 after clean R0741: authority/replay contract
                      review precedes implementation. Preserve the accepted
                      retirement and fresh-removal contracts; no implicit new
                      post-revocation authority from a historical admission.
                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.4.2.1`
                      Status: `done`
                      Goal: map the exact retirement/removal/replay contracts and
                        produce a concrete reviewable proposal where self-retirement
                        removes the authority required for later settlement.
                      Active2026-10-06 / REASONBRAID-REPAIR-0742 after clean
                        b856f5ecb25eff5b1a29f90b070f65d4aa1e3f3a/all26 hooks0/
                        brief0/untracked/deterministic map/native handoff OK.
                      Scope: named current source, accepted canonical contracts,
                        existing R0741 qualified baseline and mdBook. Own routine
                        LIVE_STATUS rotation here after actual runway rc=1/573B
                        headroom below measured p90 1295B. Freeze the complete dirty
                        ledger, use its public derived rotation, prove independent
                        whole-file reconstruction from b856f5ec and byte-exact
                        permanent status preservation; no cap changes. Documentation
                        only; no production behavior, provider work or new PG claim.
                      Acceptance: source-bound conflict and falsifier; explicit
                        options, restricted consequence proposal, legacy replay
                        preservation and required future qualification; book/live/
                        task alignment and clean per-leaf commit before a required
                        policy question. Do not label a proposal accepted or fixed.
                      Qualified review2026-10-06: named b856f5ec15 source/contract
                        inputs copied and hashed before drafting; ten executable/
                        schema/immutable producer inputs remain exact. Full proposal
                        and book diff reviewed against accepted Gone3/5/7, ordinary
                        removal and ROADMAP4.5/9.2. R0741 runtime remains historical;
                        no new PG, strict/library or repair result claimed here.
                        Actual runway1/573B vs p90 1295B triggers routine LIVE
                        rotation37: public apply0 retires29/keeps38, immediate41825B.
                        Independent complete54427B dirty reconstruction from named
                        b856f5ec predecessor0, permanent5279B snapshot/SHA exact.
                        fmt/book generation/check/build/links/docpaths/diff checks0;
                        renderer684 headings/zero missing. Proposal remains pending;
                        required contract choice blocks .20.4.2.2 before production.
                      - [x] **REPRODUCE / ISSUE** — R0741's actual self200/removes0
                        and Human409 recovery retained; named current constructors
                        and shared command admission agree with that historical root.
                      - [x] **ROOT CAUSE** — fifteen explicit named-base review inputs
                        and reviewed source sections/full retirement/effect schemas
                        and canonical contracts show fresh-removal permission follows
                        self-grant revocation; original retirement
                        cause is stored but not an authorization mode on this path.
                      - [x] **FIX / ADDRESSED** — documentation-only contract review
                        completed, not production repair. Concrete options preserve
                        retired-principal refusal/legacy replay; restricted causal
                        completion recommended. Owner decision and implementation
                        scheduled immediately in P1 .20.4.2.2 with exact blocker.
                      - [x] **NO REGRESSION** — ten frozen executable/schema/producer
                        inputs exact; no Rust/script changes. cargo fmt --all --
                        --check rc=0; no fresh strict/library/PG claim. Independent
                        LIVE reconstruction rc=0 and original standing5279B exact.
                      - [x] **LOCKSTEP** — four live docs, task/index/resume pointer,
                        canonical proposal/index and mdBook comparison aligned;
                        book generator/check/build/links/docpaths rc=0, renderer684/0.
                        Permanent status and G6/G7/G8 unchanged; owner choice visible.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.4.2.2`
                      Status: `done`
                      Priority: P1 next, before the sibling administrative repairs.
                      Goal: resolve the documented authority choice with the owner,
                        implement only the selected contract, preserve the original
                        immutable producer and add ordinary matched/negative/recovery
                        controls. Complete focused adjacent PG, strict clippy,
                        library, fmt, book and commit workflow.
                      Decision2026-10-06: director says "Let's follow your
                        recommendation" to the concrete R0742 proposal. Option A
                        accepted: restricted completion from committed retirement,
                        original actor/cause, no fresh retired-principal allowance,
                        legacy results preserved. Previous policy blocker resolved.
                      Split: commit the accepted contract first, then implement
                        and qualify only that contract in the next bounded leaf.
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.1`
                        Status: `done`
                        Goal: durably accept Option A across canonical records,
                          ROADMAP, book and live/task pointers; record qualification
                          pending and preserve the original R0741 baseline.
                        Active2026-10-06 / REASONBRAID-DOC-0281 after clean30300850,
                          all26 hooks0/brief0/untracked/native handoff OK. Own the
                          directive before any change. Documentation-only; no new
                          production behavior, PG result or provider activity.
                        Acceptance: precise causal limits and authority/replay
                          boundary, explicit owner provenance, docs/book/fmt checks
                          and clean per-leaf commit before implementation.
                        Completed2026-10-06: the explicit director reply accepts
                          R0742 Option A. ROADMAP4.5 and canonical Gone/ordinary
                          removal contracts name the restricted consequence; book
                          distinguishes accepted policy from pending implementation.
                          Original362 executable/test/build inputs and11 historical
                          producers remain exact; no Rust/script or new PG result.
                          fmt/book generation/check/build/links/docpaths/diff/runway
                          rc=0; renderer684 headings/zero missing. Standing5279B
                          snapshot exact and G6/G7/G8 unchanged. Per-leaf hooks and
                          commit close policy adoption, then .20.4.2.2.2 next.
                        - [x] **REPRODUCE / ISSUE** — source-bound R0742 review and
                          historical R0741 failures remain qualified; the director's
                          2026-10-06 reply explicitly resolves the authority choice.
                        - [x] **ROOT CAUSE** — canonical retirement/fresh-action
                          conflict requires an explicit restricted consequence;
                          Option A now accepted, not a general historical-proof grant.
                        - [x] **FIX / ADDRESSED** — ROADMAP, canonical decision/index,
                          Gone/ordinary removal qualifications and book adopted the
                          bounded contract. Production fix remains .20.4.2.2.2.
                        - [x] **NO REGRESSION** — frozen362 original inputs/11 historical
                          producers hash-exact, cargo fmt --all -- --check rc=0;
                          no production Rust change or fresh PG/strict/library claim.
                        - [x] **LOCKSTEP** — four live docs/task/index/pointer/ROADMAP/
                          canonical/book aligned; generator/check/build/links/docpaths/
                          runway/diff rc=0, renderer684/0, standing5279B exact.

                      - ID: `PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.2`
                        Status: `done`
                        Priority: P1 next after accepted-contract clean commit.
                        Goal: implement restricted proof-bound retirement cleanup
                          through shared thread preparation/write; preserve original
                          attribution, tenant/role/cause constraints and legacy replay.
                          Reject public internal-key use; keep original retirement
                          receipt on post-commit failures; promote matched ordinary
                          controls and qualify negative/recovery/order behavior.
                        Active2026-10-06 / REASONBRAID-REPAIR-0743 after clean
                          5af5cfb39ee50f41d55215842e1f85e16548a7b2/all26 hooks0/
                          brief0/untracked/native handoff OK. DOC-0281 accepted
                          Option A controls this change; no decision blocker.
                        Scoped readiness: ROADMAP4.2–4.5/9.2/10.5/10.7, accepted
                          Gone3/5/7 and ordinary removal canonical contracts, original
                          R0741 producer/readbacks, shared command claim/admission/
                          preparation/aggregate apply and dispatch, strict evidence
                          decoders, initial retirement/error/receipt boundary, actual
                          public HTTP/legacy retirement controls and MCP shared-call
                          interface, book authority/protocol reviewed. Internal causal
                          mode is private; ordinary callers retain existing admission.
                        Plan: sealed tenant/role/original-record/principal intent
                          loaded from original allowed admission and applied effect;
                          validate it inside each guarded fresh thread transaction;
                          shared preparation/apply with explicit event cause, reserved
                          internal namespace, legacy keys unchanged. Count fresh
                          applied removals, preserve original receipt on incomplete
                          post-commit cleanup. No budget/provider work or generic
                          fresh-command principal-safety claim; .20.9 retains census.
                        Completed2026-10-06: frozen364 revised source inputs,
                          original362 bank/12 immutable producers and original
                          admin test prefix exact. Actual PG7095 consumed0:
                          retirement34/authority22/administrative_effects26/
                          command_api46/command_ordering7/mcp_write7, total142
                          pass/0fail/0ignore/0filter. Full136403B outer and122171B
                          retirement raw pinned before final interpretation; strict
                          61093 consumed0/full237B, library95071 consumed0/
                          293pass/four unchanged default ignores/full24666B raw.
                          Native31 observed owned IDs/10 groups absent, own port
                          51443 refuses61; successful runner stopped and removed
                          run-o22ggw9l. Prior running receipt/argv/ancestry retained;
                          final stopped receipt removed by success contract.
                          No required verification job remains. v1 draft gates
                          consumed143/groups absent before revised source; no
                          v1 runtime claim. Sampler92715 consumed0, reaped/no
                          report; existing P2 .16 owns compiler delay. Custody:
                          target/peer_cleanup_repair_proof.json.
                        Additional defect owned R0743: pre-upgrade public commands
                          accepted arbitrary keys, so the new reserved prefix can
                          already contain a noncausal result or different hash.
                          Reproduce by retaining such a row for an existing cause/
                          thread, then eligible recovery: draft v1 could skip the
                          conflict/report completion or replay an unrelated result.
                          Impact: pending participation appears settled without a
                          causal removal. P1 fix in this leaf: conflict fails with
                          real receipt/incomplete report; causal replay revalidates
                          proof and original cause/type/thread metadata. No legacy
                          row rewritten. Native draft v1 superseded/consumed143
                          before source edits; no runtime qualification claimed.
                        - [x] **ROOT CAUSE** — original fresh admission follows
                          self-grant revocation, actor-bound old key conflicts
                          block recovery; immutable R0741 and named-source review
                          establish why. Accepted Option A restricts consequences
                          to original allowed/applied retirement, not new authority.
                        - [x] **FIX / ADDRESSED** — private sealed proof validates
                          tenant/role/time/reason/source-grant actor before each
                          fresh write; shared preparation/apply, original attribution/
                          cause, isolated keys, real receipts/fresh counts. Twenty
                          ordinary controls qualify recovery/negative/order cases;
                          collision branches fail explicitly and preserve old rows.
                        - [x] **NO REGRESSION** — python3 -B scripts/project_env.py
                          cargo clippy -p reasonbraid-server --all-targets --locked
                          -- -D warnings rc=0; cargo test -p reasonbraid-server
                          --lib --locked rc=0/293pass/four unchanged default ignores;
                          cargo fmt --all -- --check rc=0. Focused native PG142 pass;
                          original14 retirement controls retained, source/producers
                          exact and actual native exit/closure consumed. Ordinary
                          command lifetime qualification remains .20.9.
                        - [x] **LOCKSTEP** — four live docs/task/index/pointer,
                          new canonical/index and existing contracts/book aligned;
                          pages/check/build/links/docpaths/runway and final doctrine
                          hooks are the per-leaf close. Standing5279B exact,
                          G6/G7/G8 unchanged. Next pending .20.5.1 after clean commit.


                  Self-retirement settlement risk, originally source-only, is now
                    qualified by .20.4.1: .20.2's administrative self fixture has no
                    threads, while actual invitations/seats remain after self200/
                    removes0 and eligible-Human409 recovery in the historical
                    baseline. R0743/.20.4.2 now qualifies restricted proof-bound
                    cleanup, original attribution and isolated recovery keys with
                    142 focused PG tests; immutable original history remains.
                    Current contract: docs/decisions/2026-10-06_retirement-cleanup-is-a-restricted-committed-consequence.md.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.5`
                  Status: `done`
                  Priority: P1 after .20.4, before other administrative families.
                  Goal: foreign-caller retirement in grant/boundary revocation and
                    breaker arm/reset (four effect kinds/two writer entry points).
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.5.1`
                    Status: `done`
                    Goal: qualified immutable public live/fresh/queued/earlier
                      baseline for those four verbs using trusted finite foreign
                      TenantAdmin issuance and exact targets/admissions/effects/epochs.
                    Active2026-10-06 / REASONBRAID-REPAIR-0744 after clean
                      fcd25ebf/all26 hooks0/brief0/untracked/native handoff OK.
                      Readiness: ROADMAP4.1–4.5/8.1/10.5/10.7, tenant transaction
                      ordering/revoked-at canonical contracts, actual revocation/
                      breaker handlers and guarded writers, existing effect fixtures,
                      trusted finite foreign issuance and PostgreSQL wait controls,
                      book authority revocation/breaker sections reviewed. Target
                      Exclusive exists; foreign-principal lifetime is source-only
                      until public controls qualify it. No production edit owned.
                      Frozen364 original inputs/12 immutable producers/master:
                      target/peer_admin_revoke_breaker_proof.json.
                      Own sixteen public live/fresh/queued/earlier controls for
                      four verbs; exact target/source/actor/admission/effect/epoch
                      readbacks, actual target guard/effect waits, all holders/jobs
                      consumed before assertions. Retain immutable replay, restore
                      originals byte-for-byte before closing baseline. Small current
                      ROADMAP pending-implementation label left by R0743 is owned
                      here for correction to its completed qualification; no new
                      roadmap scope or policy change. Repairs .20.5.2/.20.5.3 remain
                      conditional on the measured public defects.
                    Completed2026-10-06: native7809 consumed101,34pass/
                      eight exact desired race failures/0warning/ignore/filter.
                      All26 old+four live/four fresh-retired positives pass.
                      Source root: preliminary router retirement read precedes
                      handler waits; two named writer entries retain only target
                      Exclusive and select surviving A grant without B lifetime.
                      Queued B retirement commits200 while target guard is held,
                      A later200/applied; earlier admitted A effect INSERT held,
                      B retirement200 finishes and is visible during the wait.
                      Actual target/source/actor/admission/effect/epoch readbacks;
                      no target-authority revocation confused with B retirement.
                      Full185373B outer/185026B command pinned before final
                      interpretation. Native10 observed IDs/eight groups absent,
                      53780 refuses61, receipt stopped/command101, pid absent;
                      exact owned failure cluster retained. Original365 frozen
                      producer/364 named originals/12 prior artifacts exact;
                      final reverse-check/reverse0 restores all364 originals.
                      New23594B producer ed73a065 exact, five pre-run mechanics0
                      plus final reversal0; no Rust/script retained or new strict/
                      library pass claimed. Compiler15m15s succeeds/runtime56.65s;
                      existing P2 .16 owns delay without whole-cause claim.
                    - [x] **REPRODUCE / ISSUE** — exact four-verb public producer
                      at fcd25ebf, actual PG34pass/eight desired failures101;
                      old/live/fresh matched positives pass. Observed waits and
                      committed during/after readbacks qualify both race orders.
                    - [x] **ROOT CAUSE** — source-bound two writers target-only
                      guard declaration and grant selection; preliminary router
                      fence explains fresh403 but precedes the observed waits.
                      Surviving A authority is not B role lifetime coordination.
                    - [x] **FIX / ADDRESSED** — immutable baseline and all eight
                      measured gaps owned immediately P1 .20.5.2/.20.5.3; no
                      production repair claimed. Restore exact364 original inputs,
                      qualify raw/native custody, retain replay and scope limits.
                    - [x] **NO REGRESSION** — all26 old controls plus four live/
                      four fresh positives pass; actual reverse-check/reverse0
                      restores364 originals. No final Rust/script delta and no
                      fresh strict/library claim. cargo fmt --all -- --check
                      rc=0; book-pages initial1 detects derived index drift,
                      public generator0/recheck0 correct it without a gate change.
                      Final book/links/renderer/docpath and doctrine gates close
                      this documentation/producer leaf with focused evidence.
                    - [x] **LOCKSTEP** — four live docs/task/index/pointer,
                      ROADMAP R0743 label correction, canonical/index/census,
                      book and artifact replay agree. Standing5279B status exact;
                      G6/G7/G8 unchanged. Next .20.5.2 pending clean commit.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.5.2`
                    Status: `done`
                    Goal: complete principal-aware grant/boundary revocation only,
                      preserving denial/reason/privacy/no-op/epoch/effect and
                      uncertain-commit contracts. REASONBRAID-REPAIR-0745.
                    Readiness/ownership: active2026-10-06 after clean6c69d097;
                      R0744 actual four revocation failures/live/fresh controls,
                      R0738 principal routing/error/budget contract, writer/token/
                      API/interfaces and existing tests, ROADMAP4/8/10 and current
                      book/canonical requirements reviewed before change. Original
                      364 inputs/13 producers frozen before edits; revised365 bank
                      frozen before checks. No breaker or other-family rewrite.
                    Acceptance Checklist:
                    - [x] **ROOT CAUSE** — original R0744 native101/34pass/eight
                      exact failures includes both public revocation race orders.
                      Preliminary router retirement read precedes handler waits;
                      target-only writer admits surviving A grant without retained
                      B principal coordination. Fresh403/live positives falsify
                      broader refusal claims. Immutable23594B producer unchanged.
                    - [x] **ADDRESSED** — minimal Role routing under temporary
                      target Shared; Human direct Exclusive preserved. Complete
                      sorted/deduplicated target Exclusive/principal Shared guards,
                      fresh route/retirement before admission and one15s budget.
                      Private RevocationError preserves canonical transaction/
                      unconfirmed commit mapping. Post-guard writer body is exact
                      against original bank, including epoch/token/effect source.
                      Ten ordinary controls use owned backend holders, actual wait
                      edges and independent committed snapshots; queued no-AD/
                      receipt/effect, earlier B retirement held, strongest self-
                      source and invalid reason audit pass. No broader guarantee.
                    - [x] **NO REGRESSION** — actual PG10869 rc=0:168 passed,
                      0failed/ignored/filtered; administrative_effects36 (ten new),
                      retirement34, authority22, authority_transaction16, command_api46,
                      command_ordering7, mcp_write7. Strict11260 rc=0:
                      `python3 -B scripts/project_env.py cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings`;
                      full237B raw read,45m30s lock-inclusive. Library30460 rc=0:
                      293pass/0fail/four unchanged default ignores/0filtered/45.39s
                      runtime, full24666B/306lines raw pinned/read. Frozen-source
                      fmt99011 rc=0. Book/pages/links/renderer686 headings0 missing
                      pass; docpaths/acceptance and hook completion bind final stage.
                    - [x] **CLAIM / CUSTODY** — all364 original bank/365 revised
                      current/bank inputs and13 historical producers exact before
                      final interpretation. Full263403B outer and seven raw logs
                      agree byte-for-byte with complete replay; first127868B admin/
                      122116B retirement retained. Bounded case readbacks/all summaries
                      inspected, without full debug-dump/compiler identity claims.
                      Actual native exits consumed; saved running receipts bind
                      postgres17371/-D/ancestry/run-gh6rcm3k/55596. Successful runner
                      removes final receipt/cluster; all55 observed PIDs/15 groups
                      absent,55596 refuses61, workspace/postmaster.pid absent.
                      Handoff75999 rc=0; five session-cwd advisories are not jobs.
                      Source/raw/native master: target/peer_admin_revocation_repair_proof.json.
                    - [x] **LOCKSTEP** — four live docs/pointer/task/index, current
                      and historical canonical follow-ups/replay notes and book
                      agree. Permanent5279B status exact; G6/G7/G8 unchanged. Routine
                      changelog runway1 below p90 is owned here: public plan/apply0,
                      rotation77/16 retired/100 kept. Complete95132B dirty input,
                      retained80334B plus named6c69d097 suffix14798B reconstruct
                      every byte; Git show/cat-file agree and omission/truncation
                      falsifiers fail equality. Immediate81861B output captured,
                      retained payload exact; final runway rc=0, no cap change.
                      Commit this leaf before .20.5.3 from clean handoff.
                    promotion: docs/decisions/2026-10-06_revocation-retains-its-administrators-coordination.md.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.5.3`
                    Status: `done`
                    Goal: bounded breaker writer repair only where .20.5.1 confirms
                      it; preserve threshold validation/arm/reset/no-op contracts.
                    R0744 qualification: both breaker arm and reset race orders fail
                      publicly after live/fresh positives; priority P1 immediate,
                      preserve archived23594B producer and original failed result.
                    Acceptance: matched public/adjacent PG/strict/library/fmt/book/
                      live checks and one clean commit.
                    Owner: REASONBRAID-REPAIR-0746; selected from clean51016f57
                      after R0745 postcommit handoff0/all26 hooks0/brief0-untracked.
                    Readiness: ROADMAP4.1–4.5/8.1/10.5/10.7, Knowledge Map,
                      R0744 original/custody and R0745 complete-principal contract;
                      breaker writer/HTTP mapping, principal router and canonical
                      transaction interfaces, original breaker effect controls,
                      revocation ordinary holder/readbacks and book authority/budget
                      reviewed. Preserve direct Human Exclusive acquisition, one15s
                      operation budget, canonical commit-unconfirmed mapping, absent
                      threshold/reset/no-op/effect and unchanged epoch contracts.
                      Promote only the eight archived breaker controls; preserve
                      all13 immutable producers and named original baselines.
                    Frozen candidate v1: original365/revised366 own inputs and13
                      immutable producers exact; original7482B postguard/body/helper
                      suffix and previous effect-test prefix unchanged. Source/raw/
                      native/receipt custody: target/peer_admin_breaker_repair_proof.json.
                    Strict native50293 rc=0 for
                      `python3 -B scripts/project_env.py cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings`;
                      complete393B raw read/pinned,46m38s lock-inclusive. All29
                      observed strict IDs/group52725 absent. Frozen fmt88705 rc=0.
                    Library native65037 rc=0 with required localhost fixture access:
                      293pass/0fail/four unchanged default ignores/0filters/45.31s.
                      Full24557B/305lines raw pinned/read,28m08s lock-inclusive.
                      Independent named-line counts agree293+4; all19 prior bind
                      failures now pass under identical frozen source/options.
                      Two observed IDs/group25370 absent; executable unsampled,
                      actual exit/Cargo reaping/final handoff supply remaining custody.
                    Original library26852 rc=101 remains preserved:274pass/19fail/
                      four unchanged ignores/5.71s. Complete32396B raw read/pinned;
                      every failure is PermissionDenied/errno1 at an ephemeral
                      localhost fixture bind. Fixture source and paired restricted
                      denial/required-access success independently root and resolve
                      the access prerequisite. Four observed IDs/group absent.
                    Required PG14316 completes0: 192 passed across eight
                      suites,0 failed/ignored/filtered. Full raw/eight replays and
                      source/native closure qualified before final interpretation.
                    Final book/pages/build/links consumed0; renderer687 headings/
                      0 missing anchors. Runway/diff0 and permanent5279B exact.
                      Native handoff26634 consumes0/handoff OK; five inherited-cwd
                      advisories carry0 repo handles and are not owned jobs.
                    Acceptance Checklist:
                    - [x] **ROOT CAUSE** — named original fcd25ebf R0744 native
                      101/34pass/eight failures includes four exact breaker races.
                      All26 old plus live/fresh positives pass; early router reads
                      retirement before waits, target-only writer admits surviving
                      A authority without retained B principal coordination/fresh
                      eligibility. Exact23594B producer and all13 historical pins
                      remain unchanged; no wider writer claim.
                    - [x] **ADDRESSED** — minimal Role route followed by complete
                      target Exclusive/distinct principal Shared guards, strongest
                      coincident mode, fresh binding/retirement before admission.
                      Human direct Exclusive and one15s budget remain. Private
                      error preserves canonical deadlines/uncertain commit; no
                      pre-admission invented receipt. Exact7482B original body
                      preserves threshold/reset/no-op/effect/reason/epoch behavior.
                      All ten new controls pass: both matched race orders/live/
                      fresh, self Exclusive and threshold/idle-reset audits.
                    - [x] **NO REGRESSION** — required PG14316 rc=0/192 passes,
                      0failed/ignored/filtered: administrative_effects46, retirement34, authority22, authority_transaction16, command_api46, command_ordering7, mcp_write7, budget14.
                      Strict50293 rc=0:
                      `python3 -B scripts/project_env.py cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings`;
                      library65037 rc=0/293pass/four unchanged ignores;
                      frozen fmt88705 rc=0. Original bind101 independently rooted/
                      preserved/resolved, all19 tests now pass on identical source.
                      Final book/pages/links/renderer687 headings0 missing and
                      runway/diff0 pass; staged docpath/acceptance and actual hook
                      completion bind the per-leaf commit.
                    - [x] **CLAIM / CUSTODY** — original365/revised366 bank/current
                      inputs and13 producers reverified exact before interpretation.
                      Full419777B outer/eight complete command replays exact;
                      independent named/ok counts agree and bounded cases inspected.
                      Actual exits consumed; own receipts/postgres96642 argv/ancestry
                      bind run-o4uiq_s5/59828. Successful runner removes finalreceipt/
                      cluster. Observed31 IDs/17 groups closed/59828 refused61/
                      postmaster.pid absent; native handoff26634 rc=0/OK closes
                      remaining custody (five inherited-cwd advisories/0 handles).
                      No full debug-dump/transitive compiler/population claim.
                    - [x] **LOCKSTEP** — book/live/canonical/task/index/pointer and
                      historical/replay follow-ups agree; permanent5279B status
                      exact, G6/G7/G8 unchanged. Close .20.5, commit before selecting
                      node-administration baseline .20.6.1 from clean handoff.
                    promotion: docs/decisions/2026-10-06_breaker-administration-retains-its-callers-coordination.md.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6`
                  Status: `active`
                  Priority: P1 after .20.5, before remaining profile/federation callers.
                  Goal: qualify/repair seven node-admin effect kinds, preserving
                    node scope, credential, delivery and duplicate-risk semantics.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.1`
                    Status: `done`
                    Owner: REASONBRAID-REPAIR-0747; active2026-10-06 after clean
                      72970085/all26 hooks0/brief0-untracked/native handoff0.
                    Readiness: ROADMAP4.1–4.5/8.1/10.5–10.7/11.3/14.6,
                      Knowledge Map and original17-kind census; all seven named
                      node-admin writers, target modes/admit_or_return macro,
                      six HTTP routes including both replay branches and receipt
                      mapping, ordinary node enrollment/inbox/work/adjudication
                      fixtures and book authority/node-channel contracts reviewed.
                      Trusted finite A TenantAdmin issuance to public B role is
                      the caller premise; actual public B retirement controls
                      both wait orders. Target fixtures explicitly delimit node,
                      certificate, delivered/quarantined inbox, held reservation
                      and open attempt state; no provider call or journal claim.
                      Own28 live/fresh/queued/earlier controls, exact domain/source/
                      admission/effect/epoch readbacks and actual PostgreSQL waits.
                      Target Exclusive holder blocks every original mode; scoped
                      effect trigger cannot hold B retirement. Preserve all13
                      producers, freeze named original inputs before temporary
                      controls, archive immutable replay and restore every original
                      before closing. No production repair belongs to this leaf.
                    Small documentation defect owned here: book revocation,
                      breaker, token and node/inbox receipt wording sometimes
                      quantifies over every wire answer/reached admission.
                      Source fence1097 returns before admission; canonical
                      unconfirmed-commit/storage errors use the ordinary error
                      response without a receipt. Existing R0745/R0746 public
                      pre-admission controls and generic commit-uncertainty tests
                      qualify adjacent falsifiers. Correct to confirmed admitted
                      outcomes, preserving source/behavior and original producers.
                    Custody: target/peer_node_admin_retirement_proof.json.
                    Native v1 launch48660: 367 producer/366 original own inputs
                      frozen; original42033B raw patch adeb432b70abc3f9c911a2c91b6cfddda4808c5bc8dd15661825e06c8a96c767.
                      Five actual reverse-check/reverse/apply-check/reapply/reverse-
                      check0; all366 originals exact during reversal and candidate
                      bank/current367 exact before launch, all13 producers unchanged.
                      Public administrative_effects runs all existing controls plus
                      28 matched cases without filters. Actual48660 consumed101:
                      compile-only missing Arc/five private module paths; no tests
                      ran. Complete3997B outer/3650B command pinned/read; own stopped
                      receipt,10 IDs/8 groups absent,61954 refused61/postmaster.pid
                      absent close v1. Protect run-5cr683zr. Public root exports,
                      explicit fixture ceiling3/6000/6000/360 and request/expected
                      replay1/2000/2000/120 correct fixture only; separately frozen
                      v2 qualification/restoration complete below. No production repair.
                    V2 launch2559: public exports/Arc and explicit bounded fixture
                      dimensions corrected; separately frozen367/366 originals/13
                      producers and five actual mechanics0. Raw42615B sha256
                      261985f47543231808dc5f80aeea51c78a6b0541e2d2bd4db4878c2089e5d509.
                      Own per-attempt workspace/receipt/native custody isolated in
                      target/peer_node_admin_retirement_v2_proof.json; v1 retained.
                      At launch administrative_effects ran unfiltered; actual result below.
                    Qualification: actual2559 consumed101,60pass/exact14 desired
                      race failures/0warnings/ignored/filtered/88.92s. Same46 original
                      names all pass plus7 live/7 fresh positives. All28 structured
                      bounded readbacks independently qualify21 exact admitted
                      effects/seven fresh pre-AD403; each queued and earlier order
                      reads actual B committed retirement/local grant/epoch during
                      A hold. Complete676877B outer/676530B command replay exact.
                      Own stopped101/postgres9790/-D/ancestry binds run-4jmuipby/
                      62605;12 observed IDs/10 groups absent,refused61/postmaster.pid
                      absent. Both v1/v2 failure clusters protected; no required
                      job cancelled or full debug-dump/transitive identity claim.
                    Archive/restoration: raw42615B unchanged; published42614B
                      8913820bcd82f5e82d75adfd8b7d3fe639ca825796cd349813b99b9511f52ac4
                      normalizes one blank context space only. Six actual archived
                      mechanics0 reconstruct candidate and restore all366 originals;
                      temp module absent/Rust diff empty/all13 history exact.
                    Final documentary checks: original-source fmt23056 rc0;
                      derived pages16980/pages-check77217 rc0, book rc0;
                      renderer688 headings/0 missing anchors, links/runway18520/
                      diff0. Full logs pinned/read in master. Permanent whole5279B
                      snapshot exact; staged docpaths/acceptance/diff rc0. Native
                      handoff80869 rc0/handoff OK; inherited session-cwd advisories
                      are not owned background jobs. Actual hooks bind commit.
                    Acceptance Checklist:
                    - [x] **ROOT CAUSE** — preliminary router retirement check
                      precedes target wait; all seven writers declare only target
                      mode and direct/macro admission retains no foreign caller
                      lifetime/fresh postwait eligibility. Actual live/fresh positives
                      and two races per kind qualify the precise gap. A grant/parent
                      stay exact; B local retirement independently commits during
                      A hold. Native101 has exactly14 desired assertion failures.
                    - [x] **ADDRESSED** — immutable public qualification and
                      exact source restoration complete; immediate P1 .20.6.2,
                      .20.6.3 and .20.6.4.1–.5 own each measured repair. Original
                      producers and failed observations remain immutable; no
                      production repair retained in this baseline leaf.
                    - [x] **NO REGRESSION** — all46 original names pass,7 live/
                      7 fresh positives qualify receipt/domain/epoch contracts;
                      all366 originals restored byte-exact,13 producers unchanged,
                      candidate367 bank retained. No fresh strict/library claim
                      applies to discarded temporary Rust. Final original fmt,
                      book/pages/renderer/links/runway and staged docpaths/
                      acceptance/hooks are recorded before per-leaf commit below.
                    - [x] **CLAIM / CUSTODY** — frozen inputs/raw before launch/
                      interpretation; independent named counts and all28 parsed
                      bounded readbacks agree. Own receipts/ancestry/actual native
                      exits and12 IDs/10 groups absent/62605 refused61/postmaster.pid
                      absent close v2. V1 compile-only failure separately rooted/
                      closed/protected. Six final archive mechanics0/366 restored.
                    - [x] **LOCKSTEP** — book/live/canonical/census/replay/task/
                      index/pointer agree; confirmed admitted receipt wording
                      corrects owned doc defect. Permanent5279B live snapshot
                      exact; G6/G7/G8 unchanged. Commit before .20.6.2 activation.
                    Goal: immutable public foreign-caller baseline for token issue,
                      node revoke, quarantine, plain/possible-duplicate replay, inbox
                      prune and ambiguous-attempt adjudication; actual target guard
                      modes and macro admission with precise committed effects.
                    Acceptance: public premise/live/fresh/queued/earlier falsifiers,
                      native/full raw/source/replay custody, bound each result to
                      its own HTTP branch and effect kind; no duplicate-risk waiver.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.2`
                    Status: `done` — REPAIR-0748, 2026-10-09
                    R0747 qualification/priority P1 immediate: token issue live/fresh pass;
                      queued A200 after B retirement200 and earlier B finishes/commits
                      during held A effect. Own both exact archived failures; preserve
                      original42614B producer and promote only this verb’s controls.
                    Goal: repair confirmed token-issue principal lifetime; retain
                      nonce/one-outstanding-token/issuer admission/refusal contracts.
                    Acceptance: ordinary matched node enrollment/admin PG checks,
                      strict/library/fmt/book/live sync and clean per-leaf commit.
                    Owner: REASONBRAID-REPAIR-0748; active from clean8cc39793
                      after all26 hooks0/brief0-untracked/postcommit handoff60804 rc0.
                    Readiness: ROADMAP4.1–4.5/8.1/10.5–10.7/11.3/14.6;
                      Knowledge Map/canonical R0747 actual token pair/live/fresh,
                      principal router/complete guards/canonical transaction limits,
                      breaker private error/API mapping, entire issuance body/HTTP
                      validation/result interfaces, node enrollment controls and book
                      authority issuance/lifetime/receipt contracts reviewed.
                    Scope/contract: token writer only; retain target Shared and Human
                      direct Shared ordering, complete sorted principal Shared scopes,
                      postwait binding/liveness before admission, one15s operation
                      budget and canonical commit uncertainty mapping. Preserve
                      original postguard issuance body byte-exact: atomic one-token
                      nonce/issued-under/expiry/supersede/retired TARGET/no-effect denial.
                      No node revoke or inbox/attempt repair on this leaf. Promote
                      only four token controls; add Human/Role compatible Shared
                      holder controls to falsify accidental Exclusive widening.
                    Freeze named366 original inputs/all14 producer pins before edits;
                      freeze revised367 before PG/strict/library/fmt. Keep R0747
                      original failed result and normalized42614B artifact immutable.
                    Small comment defect owned here: the effects suite header still
                      says no production route writes effects. Source/public controls
                      and R0747 census falsify its current-tense wording; preserve
                      its historical explanation and state current appended coverage.
                    Routine live-status containment owned here: draft runway rc1
                      measures1122B headroom below1721B p90; public plan/apply must
                      rotate to its derived target, preserve permanent5279B snapshot
                      and reconstruct the complete dirty input through named Git.
                    Rotation38: public plan/apply0,22 retired/23 kept; complete
                      dirty53878B reconstructed from retained prefix plus named
                      8cc39793 suffix (show/cat-file exact); omission/truncation
                      falsifiers fail equality. Immediate37426B output saved,
                      permanent5279B snapshot exact; final runway recheck pending.
                    Pending native progress: own compiler13612 remains under
                      PG preparation ancestry13159/13163/13166; at19m sampled
                      CPU11.60s, stateS. Strict/library report Cargo build lock.
                      Identity-verified lsof observation0/full63052B retained;
                      only bounded handles inspected, no whole cause/stack claim.
                      Existing P2 .4.3.2.2.2.3.16 owns native-delay investigation;
                      no required verification job cancelled or result assumed.
                    Custody: target/peer_admin_token_repair_proof.json.
                    Progress update: required runner preparation finished after
                      22m56s; own postgres81287 binds target/pg-tests/run-vi6mwff3,
                      port64395 and command1 administrative_effects through exact
                      ancestry and its saved running receipt. Clippy compilation
                      owns current Cargo lock; PG command1 and library queue.
                      Original366 named-Git/bank, revised367 bank/current, all14
                      producers,8239B body and54849B sibling suffix rechecked exact
                      at2026-10-06T20:13:04Z. No runtime outcome assumed.
                    Candidate v1 frozen367 own inputs/original366/all14 historical
                      producers exact; original8239B issuance body/suffix unchanged
                      ace5d34e2953975094cec787d24131ee671b591f106664d5f2d9a15e1f0666c2.
                      Four archived token controls plus Human/Role compatible Shared
                      controls ordinary; original46 effect controls retained. Fmt0;
                      required PG81074/strict19109/library28264 are running; actual
                      native results/full raw/own receipt/closure pending. Exact
                      commands/root identities are retained in the master.
                    V1 strict19109 actual101: full1916B raw pinned before
                      interpretation, frozen367/original366/history14 and exact
                      body/sibling rechecked. Three needless &path borrows in
                      promoted token test lines384/389/417: its original owned
                      String became an &str token-only path. Correct under this
                      leaf after PG81074/library28264 close; preserve v1 and
                      freeze/qualify a separate v2. No production defect inferred
                      from this lint-only failure; required jobs not cancelled.
                    Related book drift owned before correction: the current
                      administrative census table still labels all seven node
                      kinds source-only despite R0747's actual60 passes/exact14
                      public failures and the nearby original-baseline section.
                      Reproduce by reading the Current qualification row against
                      the R0747 canonical/result; update that row to qualified
                      original defects/pending token candidate and six P1 repairs.
                      Preserve historical source-census counts and no broad safety
                      claim; final renderer/book gates verify the correction.
                    V1 library28264 actual0:293 passes/four unchanged ignores/
                      45.41s, complete24666B raw read/pinned; named366 original,
                      revised367/history14/body/sibling recheck exact. All four
                      observed library IDs/group absent. PG81074 still compiles
                      its first harness; consume/preserve/close it before exact
                      three-borrow correction and separate frozen-v2 qualification.
                    Completed v1 PG commands1/2:52 administrative-effect controls
                      pass54.77s (same46 old names/six token controls), then26 node
                      enrollment controls pass66.91s. Command1 complete325287B
                      raw pinned before interpretation; own advanced receipt closes
                      it. Four bounded parsed readbacks qualify queued403/noAD/
                      no-effect/no-receipt after actual B retirement, earlier real
                      B guard wait until A finishes, live200/fresh403 and Human/
                      Role compatible Shared-holder positives. Overall runner
                      still executing remaining suites; v1 strict101 remains
                      unresolved until three-borrow correction/separate v2 gates.
                    V1 final custody/closure: actual PG81074 rc0/210 passes in
                      eight unfiltered suites52/26/34/22/16/46/7/7, complete463292B
                      outer/eight exact command replays; library0/293+four unchanged
                      ignores, strict101 rooted. All71 observed IDs/23 groups
                      absent, own64395 refuses61/workspace/postmaster.pid gone.
                      Complete v1 proof/bank retained before exactly three borrow
                      corrections in one test module. Separate v2 frozen367, fmt0;
                      PG19070/strict12361/library5409 run. Own postgres81255/
                      ancestry/receipt binds target/pg-tests/run-n0u5sj_7/50588.
                      Current custody target/peer_admin_token_repair_v2_proof.json.
                      Root-log metadata typo refused by assertion1, corrected to
                      exact launcher paths before native custody0; source/jobs
                      unchanged. No inherited v1 strict pass or final signoff.
                    Host crash recovery (2026-10-08): the host crashed after the
                      v2 launch (last job write 2026-10-06 23:17 CEST; reboot
                      2026-10-07 12:45). PG19070/strict12361/library5409 died
                      before any result: logs held only build/lock lines and no
                      exit code exists. All native roots and postgres81255 are
                      gone; run-n0u5sj_7 keeps its running receipt and stale
                      postmaster.pid, so the census refuses it and it is retained
                      as crash evidence. Frozen367 current/original366 named Git/
                      history14/body8239 rechecked exact after reboot. The same
                      three commands rerun strictly sequentially (strict, library,
                      PG) from target/peer_admin_token_repair_v2_rerun.sh; the
                      interrupted logs stay hashed in the v2 proof.
                    Recovery checkpoint request (2026-10-08): the subsequent
                      strict-first rerun root5445 is also absent with no rc and
                      only its initial build line. Native handoff census0 proves
                      no project job remains. Preserve both interrupted attempts
                      and recheck all frozen367/original366/history14/body8239/
                      sibling54849 exact before a fresh sequential recovery.
                      Current proof retains interrupted proof/log pins and fresh
                      check identities. Complete this leaf and STOP at its clean
                      committed handoff; .20.6.3 remains pending, not activated.
                    Final frozen-v2 recovery: strict0/library293+four unchanged
                      ignores/PG210 (52/26/34/22/16/46/7/7), original46 same
                      effect names plus six token controls; four bounded matched
                      readbacks and two compatible Shared holders pass. Complete
                      462238B outer/eight exact command replays retained;
                      72 observed IDs/46 groups absent/own51270 refused
                      61/successful workspace/postmaster.pid absent.
                      Original366/frozen367/history14/body8239/sibling54849 exact.
                      Both interrupted attempts/v1 strict101 remain preserved;
                      no required verifier cancelled or result inferred.
                      Optional one-second sample collected but symbol processing
                      did not finish; verified group terminated/actual143/full
                      partial raw and two observed IDs/group closed. No report or
                      whole-delay cause claim; P2 .16 remains the native owner.
                      Git fsck --full0/only dangling objects; no corruption/missing
                      object errors. Strict root survived a later daemon restart;
                      own shell-captured actual .rc/full raw consumed without rerun.
                    Acceptance Checklist:
                    - [x] **ROOT CAUSE** — R0747 archived cargo test token queued/earlier
                      public failures at named8cc39793 pinpoint preliminary
                      eligibility before waits and missing foreign caller guards.
                      Original producer unchanged; source/body recheck exact.
                    - [x] **ADDRESSED** — complete retained Shared caller scopes/
                      fresh postwait eligibility; actual queued403/noAD/effect/
                      receipt and earlier B guard wait until A completion. Four
                      independent parsed orders/two Shared-mode falsifiers pass
                      under scripts/run_pg_tests.sh administrative_effects:
                      test result: ok. 52 passed; 0 failed; 0 ignored.
                    - [x] **NO REGRESSION** — eight unfiltered PG suites210,
                      original46 same names; library293/four unchanged ignores,
                      fmt exit=0; library test result: ok. 293 passed; 0 failed;
                      4 ignored. Original8239B issuance body/54849B sibling suffix exact.
                      Full raw readbacks/source/native closure bound in current
                      proof; no token-specific lost-ack qualification claimed.
                    - [x] **STRICT LINT** — python3 -B scripts/project_env.py
                      cargo clippy -p reasonbraid-server --all-targets --locked
                      -- -D warnings exit=0; complete183B
                      raw retained. V1 three-borrow101 is preserved separately.
                    - [x] **CLAIM / CUSTODY** — frozen before launch, eight
                      summaries/all named results/bounded snapshots agree; native
                      own running receipts/ancestry/actual exits and closed groups/
                      refused port/removal. Tracked ordinary controls plus original
                      immutable replay earn re-derive/falsify/durability; local
                      target custody is not a portable artifact.
                    - [x] **LOCKSTEP** — MEMORY.md, CHANGELOG.md, DEV_NOTES.md,
                      LIVE_STATUS.md, book/canonical/INDEX/task/index/replay README
                      synchronized; permanent5279B current snapshot/G6/G7/G8
                      unchanged and existing LIVE rotation38 remains lossless.
                      lockstep: README.md unchanged (objective/layout/commands).
                      Frozen ROADMAP unchanged (no departure). Book/pages/
                      renderer/links and final all-ledger runway/diff exit=0;
                      pre-commit doctrine hooks verify the staged image on commit.
                      Book build/pages/renderer (688 headings, 0 missing anchors)/
                      links exit=0. Runway initially refuses DEV_NOTES by12 bytes;
                      public plan/apply exit=0/rotation34/12 retired/14 kept.
                      Full72485B input = retained37186B + named8cc Git suffix;
                      show/cat-file exact and omission/truncation falsifiers refuse;
                      immediate38708B output/prefix exact, caps unchanged.
                      Stop at committed clean handoff; next .20.6.3 stays pending.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.3`
                    Status: `done`
                    R0747 qualification/priority P1 immediate: node revoke live/fresh pass;
                      queued A200 after B retirement200 and earlier B finishes/commits
                      during held A effect. Own both exact archived failures; preserve
                      original42614B producer and promote only this verb’s controls.
                    Goal: repair confirmed node-revoke principal lifetime; retain
                      target Exclusive/certificate counts/scope/epoch/effect semantics.
                    Acceptance: ordinary matched node/admin PG checks, strict/library/
                      fmt/book/live sync and clean per-leaf commit.
                    Owner: REASONBRAID-REPAIR-0749; activated2026-10-21 from
                      clean112c87bd after DOC-0282 cleanup and empty/untracked brief.
                    Scoped startup checklist: ROADMAP4.5/16.3–16.4 authority at
                      action/irreversible boundary; Knowledge Map and canonical
                      R0747 baseline/R0748 adjacent repair; node_admin revocation,
                      principal routing/transaction guards, API error/receipt
                      mapping and ordinary effects/node-enrollment controls read.
                      Book authority node-certificate revocation/caller baseline
                      reviewed. No submodule implementation or foreign repo writes.
                    Plan before code: freeze original own source/build/test inputs
                      and historical producer pins; promote only four node-revoke
                      orders and reproduce exact queued/earlier failures. Retain
                      original target Exclusive, sorted distinct principal Shared,
                      fresh postwait binding/retirement and one15s budget. Keep
                      existing postguard certificate/scope/count/epoch/effect
                      body exact; canonical private error mapping, no wire widening.
                      Add target-mode/principal-mode controls; qualify ordinary
                      unfiltered effects/node/admin regression, strict all-target
                      clippy -D warnings/library/fmt/book, native job closure and
                      synchronized canonical/live/task/replay evidence before commit.
                    Baseline custody before fix: target/peer_admin_node_revoke_r0749/
                      original.json freezes500 own explicit inputs/14 historical
                      producers; original postguard body6490B SHA256
                      51e1eb42118d1346fb26d104f30a95407f4f22dd7f86110deac35d50155d055c.
                      Four promoted orders run over unchanged production in owned
                      target/pg-tests/run-c2sv7ve5, port51816; retain this cluster
                      as baseline evidence regardless of its test verdict.
                    Native compiler wait diagnostic: baseline_lldb_backtrace.log
                      captures the rustc worker in proc-macro dlopen, dyld
                      Loader::mapSegments/FileValidationInfo and __fcntl; main
                      waits on that worker. LLDB detached successfully. Repeated
                      ps samples show nearly fixed compiler CPU with syspolicyd
                      active, matching the documented host validation signature.
                      This is a pending build, not a test verdict. The optional
                      sample diagnostic reached symbol processing; after LLDB
                      supplied the stack, exact current command identity was
                      checked, its owned process terminated and session63578
                      consumed143. No sampler result is claimed.
                    Baseline consumed101:56 unfiltered controls,54 pass/exactly
                      two desired node-revoke queued/earlier failures,0 ignored/
                      filtered,175.21s harness. Queued actual A200/certificate1
                      after B200; earlier B200 finishes during held A effect.
                      Native closure12 observed IDs absent, own51816 refused61,
                      stopped101 receipt/postmaster.pid absent. Full raw/source/
                      exact command replay in baseline_result.json and cluster.
                    Producer archived before fix: admin_node_revoke_retirement_repair_baseline.patch
                      23842B SHA256384a4c3de2313164df11e31effe4c36451d4412df1fb0f48534f611050c0b493,
                      raw23843B differs by one blank context space. Actual
                      reverse-check/reverse/apply-check/apply/reverse-check all0;
                      reversal restores original500 inputs and absent support.
                    Fixed-v1 implementation frozen501 explicit inputs/history15;
                      original revocation6490B/token8239B bodies and inbox45475B
                      suffix exact. Private NodeRevokeError preserves canonical
                      mappings; shared deadline helper is only renamed for token
                      reuse. Four orders plus three guard-mode controls and
                      structured JSON readbacks now in ordinary effects support.
                      Strict all-target Clippy session44593 launched against
                      fixed_v1_frozen.json; its consumed result is recorded below.
                    Direct-route test census: rg -n /v1/nodes/revoke over
                      crates/reasonbraid-server/tests identifies ordinary effects,
                      node_enrollment, node_channel and node_replacement callers.
                      Add the latter two to the eight adjacent planned suites:
                      ten PG suites, keeping direct certificate/epoch/lease/
                      replacement/error/effect contracts in the focused gate.
                    Related fixture wording owned here, priority P3 before final
                      qualification: node_channel.rs revocation_refusals_are_typed_and_audited
                      says a role never carries tenant_admin beside its fresh
                      default-role fixture. R0747/R0749 live Role200 and the
                      trusted grant interface falsify that universal wording;
                      the fixture itself correctly has no admin grant. Narrow
                      that comment to its actual fixture after fixed-v1 lint is
                      consumed, then freeze v2 and rerun strict before runtime
                      qualification. No fixture or authority behavior change.
                    Fixed-v1 lint wait diagnosed independently: native capture
                      fixed_v1_strict_lldb.log shows clippy worker in proc-macro
                      dlopen/dyld mapSegments/FileValidationInfo/__fcntl and
                      successful detach; diagnostic sessions62568/82107 consume0.
                      Targeted host-log query yields only its header, so supplies
                      no usable denial evidence and supports no absence claim.
                      Earlier strict-process substring query self-matched its
                      diagnostic and was rejected; corrected executable-token/
                      package classifier positively observes the four real lint
                      IDs. All captures remain separate from a lint verdict.
                    Fixed-v1 strict session44593 consumed0, -D warnings; full
                      log reports54m42s and source501/history15 recheck exact.
                      V2 before runtime checks narrows the default-role fixture
                      comment and requires the compatible principal holder to
                      remain idle in its transaction at action completion.
                      These are verification/wording changes within this leaf;
                      the production repair and original bodies stay exact.
                    Fixed-v2 frozen501/history15; only node_channel fixture
                      wording and new mode-control transaction-state predicate
                      differ from v1. Strict session74940 launched. Authoritative
                      manifest: fixed_v2_frozen_corrected_metadata.json. Initial
                      v2 manifest remains preserved: its inherited descriptive
                      v1 changed-path list4 was corrected to derived5; source501/
                      history15 hash banks are identical, no code changed in that
                      metadata correction. Actual v1 four observed IDs absent.
                    Final v2 strict session74940 consumed0 with -D warnings,
                      full raw pinned; source501/history15 exact afterward.
                      Native library session92331 launched against this
                      same frozen candidate; ten PG suites follow sequentially.
                    Independent v2 focused checks consumed0: cargo fmt --all
                      -- --check (session31435), book-page generation15074,
                      book build and book-link/repository-path checks. Book
                      examples separate the principal eligibility fence from
                      admitted denied/no-op/domain outcomes. These documentation
                      checks establish no library or PostgreSQL runtime verdict.
                    Native library92331 consumed0:293 pass/4 ignored/0 failed/
                      filtered,297 unique named results agree; 45.39s harness.
                      Frozen source501/history15 reverified; observed3 native
                      IDs absent. Ten-suite PG session30764 now running via
                      the published supervised runner against the same v2 source.
                    Candidate source replay independently consumes0 for reverse
                      check/reverse/check/apply/reverse-check on task-owned copies.
                      Original five changed files and other495 live original
                      inputs match; six candidate files restore exactly. Patch
                      40849B SHA2563737354963c97f3b3179c2501f1fe77de50fe60cf7d8f4017b17ccc7323008b3;
                      fixed_v2_candidate_replay.json records every command and
                      confirms live501/history15 unchanged during replay.
                    Runtime custody: target/pg-tests/run-d82y2ib9, port54188,
                      runner state running, postmaster73749. Native positive
                      ancestry/children recorded in fixed_v2_pg_native_observed.json
                      before any cleanup; ten IDs observed at first capture.
                      Keep full outer and every exact command replay; consume
                      all suites and prove native closure before signoff.
                      Collector86408 copies only this owned workspace's command
                      logs/receipt transitions and samples actual descendants
                      every2s into fixed_v2_pg_live_copies. It exits on stopped
                      receipt/removal; consume it with PG30764. Sampling is not
                      a complete census of all ephemeral process identities.
                      Collector86408 consumed1: ps text=True strict UTF-8 decoding
                      encounters byte0xe9 at86394 in host process output. This
                      diagnostic failure affects no gate source or running tests.
                      Own P3 helper repair here: retain partial/failure receipt,
                      decode ps bytes with backslashreplace and restart collector
                      in separate v2 custody; validate prefix/full replays at end.
                      Repaired collector67266 writes fixed_v2_pg_live_copies_v2;
                      both original partial and actual failure receipt retained.
                    Administrative-effects command1 now consumes59 pass/0 failed/
                      ignored/filtered,135.41s; all seven new node-revoke names
                      pass. Independently parsed four JSON orders verify exact
                      active source/parent, finite authority at decision, actor/
                      tenant/grant/receipt/target/effect/time coupling, one changed
                      certificate and A epoch only on success; fresh/queued403
                      have no admission/effect/receipt/domain/A epoch change.
                      Earlier B's real Exclusive guard waits on A's held effect
                      backend; B unfinished/not retired during hold, both200
                      afterward. fixed_v2_four_order_verified.json pins complete
                      command1 raw432840B and bounded readbacks. Remaining nine
                      suites and outer/native closure still pending.
                      Exact name comparison verifies original52 unchanged names
                      all pass plus new7; no regression population was dropped.
                      Adjacent command2 node_enrollment consumes26 passes, zero
                      failures/ignores/filters,59.75s. Node_channel command3 next.
                      Command3 node_channel consumes60 passes,0 failures/ignores/
                      filters,74.88s. Independent summary/name counts agree for
                      first3 suites145 passes; full raw pins retained in
                      fixed_v2_pg_first3_verified.json. Node_replacement next.
                      Command4 node_replacement consumes2 passes,0 failures/
                      ignores/filters,46.15s; retirement command5 is building.
                      Collector v2's byte-safe decoding is held by an actual
                      strict UTF-8 failure/escaped-byte positive control,
                      observed test executable and v1 partial-prefix/full-outer
                      comparison; fixed_v2_collector_repair_verified.json owns
                      the resolved helper defect. No production source changed.
                      Command5 retirement consumes34 passes,0 failures/ignores/
                      filters,63.39s: first five suites181 passes. Authority
                      command6 next. The task-owned aggregate verifier actually
                      refuses the unfinished outer log with exit1/AssertionError
                      and no success result; partial-refusal receipt/raw retained.
                      Commands6 authority/7 authority_transaction consume22/16
                      passes,0 failures/ignores/filters,0.69s/4.97s; seven suites
                      total219. Command_api8 compiled and is launching.
                      Command8 command_api consumes46 passes,0 failures/ignores/
                      filters,115.17s: eight suites265 passes. Command_ordering9
                      is building; mcp_write10 follows. Repaired collector handles
                      a further actual non-UTF8 host ps sample without stopping.
                      Command9 command_ordering consumes7 passes,0 failures/
                      ignores/filters; nine suites272 passes. Final mcp_write10
                      is building. Targeted book/API receipt wording census finds
                      no further node-revocation receipt claim needing correction.
                      Final executable startup checked natively: MCP child53091
                      under actual command90179, state S/3m29s/0.00CPU and no
                      harness header yet; fixed_v2_mcp_startup_native.json pins
                      receipt/ancestry. This is not a test failure or an asserted
                      cause for the host delay; preserve the running gate.
                    Final runtime qualification: PG30764 and collector67266
                      consumed0. Ten unfiltered suites279 passes,0 failures/
                      ignores/filters (59/26/60/2/34/22/16/46/7/7); unique named
                      rows agree in each suite. All ten independent command logs
                      occur exactly once in complete579555B outer SHA256
                      f8213dcc005f7d8f354bf02c748c752b93752e8d24b12708bde499947da30cf9.
                      fixed_v2_pg_verified.json binds all raw pins/populations;
                      source501/history15 and original6490/8239/45475 code ranges
                      recheck exact. No complete compiler identity/debug-dump claim.
                    Native closure: sampled206 IDs/174 groups all absent, no
                      reused identity/group member; actual runner/postmaster roots
                      absent, own54188 refuses61, successful cluster and PID file
                      removed. fixed_v2_pg_native_closed.json owns the bounded
                      closure. Collector v2 retains all ten full logs and handles
                      two actual non-UTF8 host samples; first failure/partial stays.
                    Acceptance Checklist:
                    - [x] **REPRODUCE / ISSUE** — original500 unchanged inputs,
                      native56 controls54 pass/exact2 queued/earlier failures;
                      immutable23842B baseline/reversal checks retained.
                    - [x] **ROOT CAUSE (WHY + WHERE)** — middleware eligibility
                      precedes waits; node_admin.rs original writer holds only
                      A Exclusive and no foreign caller coordination. Actual
                      B retirement200 leaves the selected A grant active.
                    - [x] **FIX** — sorted complete target Exclusive/distinct
                      principal Shared scopes, fresh binding/retirement before
                      admission and one15s budget; private canonical errors,
                      original domain/effect body and public wire shape exact.
                    - [x] **ADDRESSED (verified)** — ordinary four matched orders
                      and three mode controls pass; independent JSON readbacks
                      prove queued403/no admission/effect/receipt/A change and
                      earlier B guard wait/not retired until A completion.
                    - [x] **NO REGRESSION** — ten PG suites279; original52 same
                      effects names/new7 pass; library293/four unchanged ignores,
                      fmt0. Original6490B revoke/8239B token/45475B inbox exact.
                    - [x] **STRICT LINT** — python3 -B scripts/project_env.py
                      cargo clippy -p reasonbraid-server --all-targets --locked
                      -- -D warnings exit=0, fixed_v2_strict_result.json/full182B
                      raw; source501/history15 exact. V1 success kept separately.
                    - [x] **CLAIM / CUSTODY** — actual original failures, complete
                      candidate raw/independent names/readbacks, source-copy
                      reverse/apply proof and unfinished-evidence refusal bind
                      re-derive/falsify/durability. Native roots/groups/port closed;
                      tracked producers survive loss of local target custody.
                    - [x] **LOCKSTEP** — MEMORY.md, CHANGELOG.md, DEV_NOTES.md,
                      LIVE_STATUS.md, book/derived index/canonical/INDEX/task/
                      replay README synchronized. Final book generation/check/
                      build/renderer/links/docpaths/runway/diff exit0; renderer
                      689 headings/0 missing anchors. Permanent5279B status
                      snapshot/G6/G7/G8 exact; no ledger rotation required.
                      lockstep: README.md unchanged (objective/layout/commands).
                      Frozen ROADMAP unchanged (no departure). Hooks check staged
                      closure on commit; next .20.6.4.1 stays pending until the
                      clean committed boundary and empty/untracked brief.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4`
                    Status: `active`
                    Goal: repair confirmed inbox/attempt verbs one bounded verb per
                      child lane; create each detailed leaf before implementation,
                      preserve shared target guards, replay/adjudication/audit rules.
                    Acceptance: each verb's immutable baseline and matched ordinary
                      PG controls/strict/library/fmt/docs, one commit per child lane.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.1`
                      Status: `done`
                      Work unit: REASONBRAID-REPAIR-0750.
                      Closed2026-10-22: implementation27bf8d45 plus DOC-0285
                        qualification child; native286 PG/strict0/library293+4,
                        frozen505/history3/full raw/native closure and book0.
                        Intermediate observations below retain checkpoint context;
                        completed qualification is recorded in .1.2.
                      Resumed: explicit director full-PNT instruction 2026-10-21;
                        clean b1ebb949/main ahead251, hooks .githooks, brief empty.
                        Own quarantine only; other four verbs retain their leaves.
                      Plan: freeze unchanged own source and historical producer;
                        promote four matched quarantine lifetime orders, consume
                        original two desired race failures, archive replay patch;
                        retain sorted target/caller Shared scopes through commit,
                        fresh route/retirement before admission and one deadline;
                        qualify ordinary lifetime and compatible-holder controls,
                        strict all-target clippy/library/focused PG/fmt/book,
                        then synchronize live/canonical/task records and commit.
                      Scope reads: ROADMAP sections4/10.6/16.4/16.11, principal
                        route and node_admin/transaction/API, effects-suite and
                        R0747/R0749 producers, authority book and race-closure card.
                        Startup policy comparison: claim donor byte-exact;
                        containment guide hash matches adopted 2026-09-21 record;
                        README donor differs in reviewed local adoption only.
                        Cleanup today2026-10-21T14:07:59+02:00, not due.
                      Custody: target/peer_quarantine_r0750/ (same-volume own
                        inputs/raw outputs only; retained clusters cited below).
                      Baseline cluster custody: target/pg-tests/run-o_flyhav,
                        port58968 (first running receipt observed; preserve failure).
                      Owned fixture defect: first baseline consumes101 at compile,
                        E0433 missing std::sync::Arc in new enqueue fixture;
                        impact: no runtime qualification. Preserve full failure
                        log/cluster above; import explicitly and rerun unchanged
                        production. This leaf owns correction and verification.
                      Corrected baseline custody: target/pg-tests/run-aq00r72x,
                        port59344. First compile101 is not a race verdict;
                        corrected test compilation consumes0 (runtime pending).
                      Native wait diagnostic: repeated own compiler CPU near-fixed
                        with active syspolicyd; LLDB batch capture exit0, thread3
                        in dyld __fcntl/Loader::mapSegments FileValidationInfo,
                        explicit detach succeeds. Matches recorded host-validation
                        mechanism, no duration guarantee. OS/SDK/pinned compiler
                        are read-only platform inputs; captures stay in custody.
                      Qualified baseline-v2: native runner exit101; complete
                        command520349B/outer520696B exact containment,63 unique
                        named controls61pass/exact2 desired failures,0 ignore/filter.
                        Live200 and fresh-retired403 pass; queued A200 after actual
                        B retirement200, earlier A200 lets B retire200 while held.
                        Four structured readbacks agree; source/parent unchanged.
                        Original504 own-input bank: only intended test wiring
                        differs. Immutable tracked24694B archive sha256
                        3b162659814a5ab86cff523a1d73397da7ca93692e469c47807c64c4701a5f3e;
                        six scratch forward/reverse/check commands exit0, exact
                        original/test-module restoration. Original R0747 untouched.
                        Native baseline-v2 sampled9 identities absent, own port
                        59344 refuses61, receipt stopped/postmaster.pid absent.
                        First compile's sampled9/port58968 likewise closed.
                      Candidate: complete target/caller Shared scopes, fresh route
                        and retirement before admission, private typed refusals,
                        one15s operation budget. New three Shared-compatibility
                        controls appended after consumed original baseline.
                        Frozen505 own inputs/3 historical producers; original3300B
                        postguard quarantine body exact (7e7bb3b2dd917e25debebcd1888cd52587692a1bd3e571f21f1007437e60ec00),
                        all preceding/following node-admin code exact.
                        Strict all-target clippy -D warnings consumed0 (session94034);
                        target/peer_quarantine_r0750/fixed_clippy_result.json binds
                        full log and505 exact own inputs. Native library tests
                        consume0 (session96938):293 pass/four ignored,297 unique
                        names; full24612B fixed_library.log bound by
                        fixed_library_result.json. All297 named outcomes match
                        the retained R0749 fixed_v2_library.log, including four
                        default ignores. Own505 inputs remain exact.
                        Ten-suite native PostgreSQL runner69699 in fixed_pg.log
                        has finished the workspace build (Cargo80m57s) and owns
                        target/pg-tests/run-_nelk3_5, port64355; the first suite is
                        administrative_effects. Its runner.json gives the current
                        command; no final PG verdict yet. Preserve this cluster
                        if the runner fails. Library tests use no shared database.
                        Independent readback reader in custody refuses the live
                        unfinished command without creating qualification. It also
                        rejects each original queued/earlier race at its intended
                        lifetime assertion when that unchanged actual JSON row is
                        placed first (reordering only, no field edits). Full raw
                        baseline/hash and reader hash bind both falsifiers in
                        readback_reader_falsifiers.json; candidate remains pending.
                        Native effects wait: initial2878 had already exited; the
                        identity guard refused before any debugger launch. Current
                        Cargo2869 owns effects3580/site3581/server3582/reconciler3583.
                        Exact-command-verified effects3580 backtrace consumes0,
                        again dyld __fcntl/Loader::mapSegments FileValidationInfo;
                        explicit detach succeeds (debugger session88674 consumed0).
                        Full capture/identity and native cohort sample retained.
                        This is a loader-wait diagnosis, not a Rust gate verdict.
                        Effects command now completes0 (supervisor advances to
                        node_enrollment):66 pass/0 ignored/filter,66 unique names
                        exactly baseline63 plus three compatible-holder cases.
                        All59 original/seven quarantine cases pass. Full524322B
                        command copied to fixed_command_1.log; SHA256
                        b80ddbc19ca35906cbcad23fbd2520557997146d6e48fe4911831e5eb25c9d18.
                        Same falsified reader qualifies all four native readbacks:
                        live/earlier200 with coupled records/times; fresh/queued403
                        without receipt/admission/effect/A change; earlier B has
                        actual guard wait/unfinished writer/no retirement during.
                        Own505/history3 exact; fixed_effects_verified.json binds
                        names/readbacks/reader. Remaining nine PG suites pending.
                      Earlier lint diagnostics: coordinator2076/group2064 was
                        live; initial2179/2181 workers exited and dependent targets
                        started. Exact-command-verified target41202 backtrace
                        consumes0, again dyld __fcntl/Loader::mapSegments with
                        FileValidationInfo; explicit detach succeeds. Native lsof
                        positive visibility consumes0: its open macro library
                        advances from thiserror_impl to asn1_rs_derive; other
                        targets show asn1_rs_impl. This is observed library-load
                        progress despite near-fixed CPU, not a lint verdict or
                        a duration guarantee. Two later native censuses and
                        scoped raw metadata are retained in custody. Late
                        read-only command responses were consumed0. No source,
                        security setting or volume change was used to advance it.
                      Verification fallback preflight (owned before investigation):
                        read existing published guest/operator integration and
                        asset manifests for an already available same-volume
                        Linux verifier while the strict run was in flight.
                        This is feasibility recovery for this leaf's verification;
                        any new infrastructure or operator-profile decision must
                        get its own detailed owner/authority before implementation.
                        Result: the two published 2026-10-03 guest/profile records
                        qualify a fixed Codex/Alpine no-NIC harness, with a 1GiB
                        private root and explicit launch/production qualification
                        limits. They do not qualify a Rust1.98/PostgreSQL16 builder.
                        Reuse for verification would require a separately scoped
                        image/toolchain/storage qualification; it is an optional
                        infrastructure direction, not an existing fallback or a
                        reason to reinterpret the protected harness profile.
                        Current public PROFILE_ID/ASSETS declarations in
                        scripts/harness_guest_assets.py and the exact-profile
                        admission in scripts/harness_runtime_profile.py rechecked
                        by rg: still the fixed Codex/Alpine candidate.
                        The native strict run remained intact; no VM/provider start.
                      Paired load diagnostic (owned before implementation): test
                        whether the command sandbox contributes to the observed
                        load delay. Same existing own macro library and installed
                        read-only SDK, separate sandbox/native receipts; retain
                        held library descriptor and exact bytes/hash. Only dlopen,
                        no macro invocation, compiler-output overwrite, security
                        setting change or provider. Required lint remained intact.
                        A load result is diagnostic, not Rust qualification.
                        Direct ctypes loads consume0 in both contexts. Extend
                        the comparison to the compiler's public macro-discovery
                        path with a tiny isolated source/metadata output and
                        a declared30s child budget; invoke no macro entry point.
                        Keep timeout observations censored, not load-duration
                        measurements; settle the owned probe process group.
                        Result: both compiler probes reach the declared30s bound,
                        record SIGTERM/reap(-15); neither produces a compiler
                        verdict. The script maps that branch to124, but its
                        top-level tool exits were not retained. Claims bind the
                        durable child receipts, not unconsumed outer statuses.
                        Both direct loads0 therefore do not
                        support a simple sandbox-wide delay; no comparison or
                        performance claim follows from this single warmed pair.
                        Syntax and three actual CLI path refusals2 create no
                        receipt directory (loader_probe_controls.json). Original
                        lint later consumes0 unchanged,124m19s reported by Cargo;
                        no required job cancelled. Native library96938 later
                        consumed0; ten-PG runner69699 advanced through the
                        MCP/server/site/reconciler build to its cluster above. Native own
                        ancestry/target samples stay in gates_native_samples.jsonl.
                        All probe outputs remain separate from gates.
                      Owned diagnostic defect: new validation_load_probe.py assumes
                        its receipt root exists. Isolated same-volume fresh-root
                        control (existing empty dylib) raises FileNotFoundError
                        before its intended bounded-size refusal; no receipt root
                        created. loader_bootstrap_baseline.json binds old producer
                        and exact input/root. Fix safe local root creation now;
                        verify fresh-root refusal and current-source real load,
                        without moving active custody or changing Rust inputs.
                        Fixed: safely create/check the local receipt root. Actual
                        fresh-root control now records bounded library_refused2;
                        linked receipt storage refuses2 with destination unchanged.
                        Syntax/three no-write path controls pass on current7b39a5e0
                        producer. Real load smoke10838 consumes0, with both
                        handles and unchanged input hash, in load-sandbox-oav89y0f;
                        loader_probe_smoke_result.json binds the actual tool exit
                        and events. No timing comparison or compiler verdict.
                      R0747 qualification/priority P1 immediate: quarantine live/fresh pass;
                        queued A200 after B retirement200 and earlier B finishes/commits
                        during held A effect. Own both exact archived failures; preserve
                        original42614B producer and promote only this verb’s controls.
                      Goal: repair confirmed quarantine principal lifetime;
                        retain command/node scope and existing quarantine/no-op audit.
                      Acceptance: ordinary matched public/adjacent PG controls,
                        strict/library/fmt/book/live sync. The director's commit-
                        before-wait rule splits the verified implementation from
                        its already-running adjacent qualification. All earlier
                        changes were owned by this active parent before creation;
                        no scope or required check is dropped by the split.

                      - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.1.1`
                        Status: `done`
                        Work unit: REASONBRAID-REPAIR-0750.
                        Goal: retain quarantine caller coordination and commit the
                          verified implementation/lifetime corpus; parent stays
                          active until adjacent qualification .1.2 closes.
                        - [x] **ROOT CAUSE (WHY + WHERE)** — original middleware
                          liveness preceded target-only quarantine guard waits;
                          native baseline61pass/exact2 desired failures among63
                          names: test result: FAILED. 61 passed; 2 failed; 0 ignored.
                          Queued200 after B retirement and overtaken earlier
                          action. Full logs/four readbacks and archived producer
                          bind the attribution to unchanged original production.
                        - [x] **ADDRESSED (verified)** — complete sorted Shared
                          scopes/fresh pre-admission checks/one15s budget;66 native
                          effects controls: test result: ok. 66 passed; 0 failed;
                          0 ignored. All seven quarantine
                          controls pass. Independent same-falsified reader verifies
                          four corrected orders, exact source/parent/epochs and
                          coupled records/timestamps; no runnable/provider claim.
                        - [x] **NO REGRESSION** — all59 pre-existing effects names
                          and new7 pass; library293/four unchanged ignores, all297
                          outcomes match R0749. cargo test -p reasonbraid-server
                          --lib --locked: test result: ok. 293 passed; 0 failed;
                          4 ignored. cargo fmt --all -- --check exit=0 on frozen Rust.
                          Original3300B mutation/audit and preceding/following code
                          exact. Nine adjacent suites remain REQUIRED under .1.2;
                          this checkpoint does not close the parent or that gate.
                        - [x] **STRICT LINT** — python3 -B scripts/project_env.py
                          cargo clippy -p reasonbraid-server --all-targets --locked
                          -- -D warnings exit=0; fixed_clippy_result.json/full
                          raw184B and exact505 own inputs bind the actual result.
                        - [x] **CLAIM / CUSTODY** — original two actual failures,
                          immutable24694B baseline/six replay mechanics0, candidate
                          five-command source replay exit=0 and four bounded
                          readbacks (verify_effects.py exit=0);
                          unfinished-evidence refusal/two original semantic
                          falsifiers. Own505/history3 exact. Diagnostic source
                          syntax/path/bootstrap/link controls and real load0.
                        - [x] **LOCKSTEP** — book/canonical/INDEX, MEMORY.md,
                          CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md, task/index
                          and artifact README synchronized with explicit pending
                          adjacent gate. Book build/renderer691 anchors0/spelling
                          42 pages0; make book exit=0; permanent status snapshot
                          exact. Final staged
                          path/link/runway/doctrine checks run before commit.
                          Public CHANGELOG rotation78 consumes0:15 records
                          retained through Git history,93 kept,16579B headroom;
                          follow-up all-ledger check consumes0. Paths/links/diff0.
                          lockstep: README.md unchanged (objective/layout/commands).
                          Frozen ROADMAP unchanged. No push or completed-parent
                          claim; runner69699 remains owned by qualification child.

                      - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.1.2`
                        Status: `done`
                        Work unit: REASONBRAID-DOC-0285.
                        Goal: consume unchanged runner69699's nine remaining
                          adjacent suites before closing parent quarantine repair.
                        Scope: node_enrollment/node_channel/node_replacement/
                          retirement/authority/authority_transaction/command_api/
                          command_ordering/mcp_write, same frozen Rust505 inputs.
                          Own live cluster target/pg-tests/run-_nelk3_5/64355 and
                          full outer log; do not restart or weaken the active gate.
                        Acceptance: actual runner exit, per-suite unique names and
                          complete raw output/source continuity, native sampled
                          identity/port/cluster closure, final book/live/canonical
                          qualification and one per-leaf documentation commit.
                          Any demonstrated regression gets a bounded child owner
                          before repair. Only then activate preparation .26.1.
                        - [x] **ROOT CAUSE / SCOPE** — code27bf8d45 closed the
                          verified implementation before the unchanged adjacent
                          gate returned. This child consumes that required gate;
                          no Rust/source/script change. Strict all-target Clippy
                          and library evidence remains on identical505 inputs:
                          cargo test -p reasonbraid-server --lib --locked:
                          test result: ok. 293 passed; 0 failed; 4 ignored.
                        - [x] **ADDRESSED (verified)** — runner69699 exit=0;
                          ten complete unfiltered suites66/26/60/2/34/22/16/46/7/7,
                          286 unique per-suite passing tests, zero failed/ignored/
                          filtered. Final mcp_write: test result: ok. 7 passed;
                          0 failed; 0 ignored. Collector51993 exit=0 preserves
                          complete837B command10 across supervisor removal.
                        - [x] **NO REGRESSION** — exact named populations and
                          terminal summaries agree; prior commands1-9 raw/names
                          unchanged, all59 original/seven quarantine effects pass.
                          verify_final_pg.py --consumed-tool-exit 0 exit=0;
                          all ten raw logs occur once in671102B outer, SHA256
                          c1931fa9108455f3ddeb96f6483d942187eabd57801356d8c5162bcfee8dba06.
                          Own505/history3 exact; same independent effects reader
                          hash/four qualified readbacks retained. Strict all-target
                          Clippy -D warnings and formatting exit=0 reused from
                          implementation on identical Rust, not rerun needlessly.
                        - [x] **CLAIM / CUSTODY** — final verifier refuses nine
                          unfinished summaries under hypothetical success without
                          creating qualification, then same producer qualifies the
                          actual completed run exit=0. Native27 sampled IDs/
                          28 observed tuples/collector absent; port64355 refuses61,
                          successful cluster/postmaster.pid absent. No exhaustive
                          historical/transitive compiler census claimed.
                          bash scripts/check_no_background_jobs.sh exit=0,
                          handoff: OK. Pins in fixed_pg_result.json and
                          fixed_native_closed.json, target/peer_quarantine_r0750/.
                        - [x] **LOCKSTEP** — make book exit=0; renderer691/0,
                          spelling42 pages, links/docpaths/runway/diff exit=0.
                          Final canonical/INDEX/artifact README/book/live/task
                          pointer synchronized; permanent5278B status exact.
                          lockstep: README.md unchanged (objective/layout/commands).
                          Frozen ROADMAP unchanged. Preparation .26.1 only activates
                          after this clean per-leaf qualification commit.
                          First hooked commit exit=1: LOCKSTEP-CLAIM requires the
                          exact disclosure prefix above; correct the local claim
                          and rerun unchanged gate definitions before committing.
                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.2`
                      Status: `done`
                      Closure: R0753 focused repair and DOC0292 adjacent
                        confirmation complete; source507/history3 unchanged,
                        native220 exact names plus retained focused73/four
                        readbacks, prior strict/library/fmt and native closure.
                        Per-leaf qualification commit closes this parent only;
                        possible-duplicate replay/prune/adjudication stay owned.
                      Read-only recovery during DOC-0287 wait: node_admin replay
                        writer1390/API1868, inbox book and archived R0747 plain
                        cases reviewed. Preserve target Shared mode, original
                        earlier-incarnation refusal, quarantine clearing, fresh
                        decision/epoch and durable cursor high-water semantics.
                        No activation or implementation before clean .26.2 closure.
                      R0747 qualification/priority P1 immediate: plain replay live/fresh pass;
                        queued A200 after B retirement200 and earlier B finishes/commits
                        during held A effect. Own both exact archived failures; preserve
                        original42614B producer and promote only this verb’s controls.
                      Goal: repair confirmed plain replay principal lifetime;
                        retain original delivery history, fresh admission and sequence semantics.
                      Acceptance: ordinary matched public/adjacent PG controls,
                        strict/library/fmt/book/live sync and one clean verb commit.
                      Start2026-10-22: clean b6645383/main ahead257; all26 hooks
                        and native handoff exit=0, empty untracked brief. Required
                        roadmap4/10.6/16.4/16.11, writer/API/guard/principal public
                        contracts and inbox book recovered before mutation.
                      Split: bounded repair and its complete focused qualification
                        commit precede longer adjacent-suite confirmation. Never
                        claim the latter before consuming its actual result.
                      Director stop2026-10-22: finish the next handoff-ready
                        checkpoint, then pause until explicit resume. Original
                        baseline is consumed and production is still unchanged;
                        split .2.1 into archival .2.1.1 and pending repair .2.1.2.
                        Archive/restore/commit the qualified baseline now; do not
                        apply candidate production changes or start another job.
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1`
                        Status: `done` — focused implementation/qualification R0753; both checkpoint children done.
                        Work unit: REASONBRAID-REPAIR-0753.
                        Goal: preserve original plain replay body while retaining
                          target and complete caller scopes Shared through commit,
                          freshly checking caller binding/liveness before admission
                          with one15s budget and typed pre-admission refusal.
                        Scope: plain writer/private error/re-export/HTTP mapping only; no
                          duplicate replay, prune, adjudication or shared helper
                          behavior changes. Promote only the four R0747 plain
                          orders; own immutable replay producer, source banks and
                          native failing-original evidence before production edit.
                          Add compatible Shared-mode controls for Human/same-role/
                          foreign caller without weakening the original outcomes.
                        Custody: target/peer_plain_replay_r0753/.
                        Diagnostic ownership: one read-only public LLDB capture
                          may inspect syscall argument registers on the exact
                          receipt-bound compiler, corroborating identity again
                          while stopped; numeric-register/FD metadata only, never source or
                          arbitrary memory. Always detach in finally, verify
                          resumed state and retain actual result. Route bounded
                          observations to .16 without altering host policy or
                          required compiler/gate. No product mutation.
                          Raw zero register values require a known-argument
                          blocking-fcntl reference before interpretation. Own one
                          bounded synthetic native child/controller here with
                          repository-local lock/logs, public OS/Python API/SDK ABI,
                          mandatory detach/release/reaping and no compiler touch.
                          This qualifies the instrument, not the Rust gate.

                        Independent preparation while native baseline runs: draft
                          candidate copies/patch only under custody, excluded from
                          every runtime input. Preserve production/source bank
                          exactly; no application or repair verdict before native
                          original qualification. Re-export of the new private
                          plain error is necessary integration, not sibling change.
                          Read-only compiler evidence is routed to existing P2
                          .16; no host/security/cache modification or dirty pivot.

                        Draft preparation verified: public rustfmt/patch check
                          exit=0 for custody-only product and three Shared-control
                          candidates. Original4946B body and all four original
                          control source bytes remain exact. No candidate applied.
                          Public git show comparison exit=0: R0747's complete
                          plain writer5446B/ordinary HTTP handler2561B equal this
                          baseline. Scope is those functions, not whole program;
                          native baseline subsequently consumed below.
                        Original baseline qualified: runner69804 consumed101,
                          unfiltered68pass/exact2 desired races, old66 all pass.
                          Complete four plain readbacks/two actual positives and
                          two intended reader refusals;12 declared reader mutants
                          reject. Parser first refuses omitted reservation_id;
                          published ReplayResponse serde skip confirms omission,
                          oracle corrected to optional lookup, no wire change.
                          Prior four quarantine readbacks pass unchanged reader.
                          All507 inputs/history3/narrowed archive exact; one raw
                          occurrence in613063B outer SHA
                          416e7d77d28ee8d7e8ea2f840b595d55c985807cb887256d0bd7fe0e86138c61.
                          Eight sampled identities absent,57517 refused61,
                          retained stopped cluster/postmaster absent/native
                          handoff exit=0. Baseline evidence qualifies a later repair;
                          production application waits for explicit resume. No
                          repair verdict or candidate application.
                        Baseline start: original506 inputs frozen exact; only
                          effects include/new four-case module differ (507 runtime
                          inputs). Original42614B R0747 archive exact. Published
                          narrower25774B producer SHA1ec35117968461b76dd037e6753bdaf55ea56d969f95a3c2d10c50aea59986c5;
                          public reverse-check/local forward-check/apply/reverse-
                          check/reverse exit=0 with exact reconstructed files and
                          restored copies. Bounded stored quarantine/plain replay,
                          payload/history/five allowed fields/cursor high-water
                          and coupled receipt/effect times asserted; no provider.
                          Historical launch69804 (now consumed101): owned cluster
                          target/pg-tests/run-ggwv2h69, port57517, complete
                          baseline_pg.log/numbered command log. Production source
                          is unchanged. Native compiler sample65372 consumed0;
                          macro load/dyld __fcntl798 hits and two CPU points
                          qualify observed wait, not a verdict or entire delay.
                          ROUTING EVIDENCE: existing P2 .16 owns this same measured
                          compiler-loader family; no new activity or dirty pivot.
                          All70 names, expected two races and source/raw/native
                          closure are consumed above. No production edit applied.
                        Acceptance: real unfiltered original effects baseline
                          with exactly two intended races, repaired focused PG
                          population and bounded readbacks, strict server
                          all-target clippy/library/fmt; original post-guard body
                          and sibling/source identity, raw logs/native closure.
                          Book/live/canonical/task lockstep and per-leaf commit.
                          Longer adjacent selected gate belongs to .2 below.
                        - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.1`
                          Status: `done`
                          Work unit: REASONBRAID-DOC-0288.
                          Goal: commit the qualified original plain replay
                            baseline, restore the exact ordinary sources and
                            honor the director's next-checkpoint pause.
                          Scope: immutable four-order producer, bounded native
                            evidence/canonical/book/live/pointer/frontier sync.
                            Preserve the exact three-file known-fcntl diagnostic
                            producer with its negative interpretation and owned
                            .16.1 lifecycle follow-up. No candidate application,
                            product repair or new runtime behavior.
                          Acceptance: 506 original inputs restored byte-exact,
                            new baseline module absent from ordinary suite;
                            published producer forward-check/reconstruction and
                            independent reader/native qualification retained;
                            diagnostic producer reconstructed byte-exact and
                            syntax checked without rerunning it. Book/docs gates,
                            per-leaf commit, empty untracked brief and native
                            handoff0; explicit-resume condition durable.
                          - [x] ROOT CAUSE / REPRODUCE: original plain writer
                            guards only its target, missing the caller lifetime.
                            Native69804 consumes101:68pass/exact two intended
                            races, old66 all pass, zero ignored/filtered. Four
                            bounded snapshots qualify actual timing/target effects.
                          - [x] ADDRESSED: baseline qualification/archive checkpoint
                            complete; published25774B producer and original full
                            source copies preserved, all506 originals restored.
                            Production repair remains pending under .2.1.2;
                            director-requested pause is not a repair verdict.
                          - [x] NO REGRESSION: restored506/history3 exact;
                            baseline507 inputs/raw612717B once in613063B outer;
                            all old66/quarantine four readbacks pass. Native8
                            sampled IDs absent/57517 refused61/stopped retained
                            cluster/postmaster absent. cargo fmt --all -- --check
                            exit=0. No Rust/source/script change in this commit;
                            existing strict/library qualification remains on exact
                            restored code, no fresh clippy/library pass claimed.
                          - [x] CLAIM VERIFICATION: frozen Rust producer replays
                            four real lifetime orders; independent reader admits
                            two real positives/refuses exact two known-bad orders,
                            all12 declared copied mutants refused. Diagnostic
                            three-file producer public reconstruction/AST parsing0;
                            known9/9 versus raw4/0 falsifies argument attribution.
                            Driver1/debugger0/worker-15 consumed/reaped; lifecycle
                            success unqualified and owned by pending P2 .16.1.
                          - [x] LOCKSTEP: canonical/INDEX/book/derived pages/live
                            ledgers/pointer/frontier sync. make book0; renderer692
                            headings/zero missing, generation/check0, spelling42
                            pages0, links0, all-ledger runway0, diff check0.
                            Permanent5278B status section byte-exact; G6/G7/G8
                            and frozen ROADMAP unchanged. Staged doctrine hooks
                            remain required before commit.
                            lockstep: README.md unchanged (objective/layout/commands).
                          - [x] CONTINUITY: explicit 2026-10-22 stop request;
                            pause after this per-leaf commit, empty untracked brief
                            and final native handoff0. No new PNT task activation.
                            Committed source/producer/contracts suffice for resume;
                            custody-only unapplied drafts are optional evidence.
                          Promotion: docs/decisions/2026-10-22_plain-replay-retains-its-callers-coordination.md
                            records original behavior, reproduction, limits and
                            explicit-resume condition. Custody restoration/reader/
                            native records under target/peer_plain_replay_r0753/.
                        - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.2`
                          Status: `done` — REASONBRAID-REPAIR-0753; adjacent confirmation remains separate.
                          Resumed 2026-10-22: director requests full PNT. Clean
                            2dd25f45/main ahead258; bootstrap/README/pointer/leaf,
                            roadmap4/10.6/16.4/16.11, principal/guard/writer/API,
                            all four preserved controls and authority book reviewed.
                            Scope and ownership confirmed; no product ambiguity.
                            Initial sandbox handoff silence is not evidence: own
                            ps visibility probe refused EPERM. Native own-PID
                            positive and complete handoff census both exit0.
                            Native PG72528 ran run-kwz6thf0/port50848 (consumed0
                            below); strict
                            all-target59963 and library75717 now consume0.
                            Frozen507 own inputs, original4946B body and24287B
                            four-control prefix exact; no shared helper changes.
                            README/claim donor review and containment guide hash
                            checked read-only; project-local stores retained.
                            Overdue daily cleanup follows this committed leaf
                            under a separately owned unit; no evidence deletion.
                          Work unit: REASONBRAID-REPAIR-0753.
                          Goal: apply and qualify the bounded repair described
                            by .2.1 after explicit director resume. Start from
                            committed DOC-0288's original source and producer;
                            custody-only draft patches are optional preparation,
                            not required resume state or qualified code.
                          Acceptance: preserve original4946B post-guard body and
                            all four original control assertions; add Human,
                            same-role and distinct-caller Shared controls.
                            Fresh unfiltered administrative-effects73 plus
                            independent readbacks, strict server all-target
                            clippy/library/fmt, complete source/raw/native
                            closure and book/live/canonical per-leaf commit.
                            Adjacent .2.2 remains a separate later checkpoint.
                          Focused repair evidence (qualified 2026-10-23):
                          - [x] REPRODUCE / ROOT CAUSE: DOC-0288 native69804
                            consumes101/68pass/exact two desired failures;
                            archived original guards only the target, missing
                            the foreign caller's lifetime. Four full independent
                            snapshots locate queued-retired apply and earlier
                            retirement overtaking the held effect INSERT.
                          - [x] FIX: PlainReplayError/re-export/HTTP mapping;
                            complete Shared scopes with fresh route/liveness
                            before admission and one15s budget. Original4946B
                            body and24287B four-case source prefix remain exact;
                            three compatible Shared controls added. Frozen507
                            inputs change only four intended original paths and
                            add one module; historical3 producers exact.
                          - [x] CLAIM VERIFICATION: tracked exact7112B reader
                            SHA57ff25749080db7da6b3e85a7b2d11aebf8a95595416a1b7334f28817c158e43
                            rechecks original actual positives/two bad orders;
                            baseline12 copied-reader mutations retain their
                            source-identical historical qualification. New73-name
                            checkpoint derives old66 plus source7 controls;
                            fresh native73 outcomes and all four desired
                            independent repaired readbacks qualify below.
                            Independent Git source checker now consumes0 against
                            retained2dd25f45: original4946B body, preceding and
                            following siblings, whole HTTP source except the
                            new mapping, existing re-exports and ordinary test
                            source preserved; original24287B four-case prefix
                            reconstructed by public Git. All four Git check/
                            apply/reverse-check/reverse commands0 and scratch
                            restored; all8 declared copied-source mutants refuse.
                            Tracked producer: docs/tasks/artifacts/peer-collab/plain_replay_source_identity.py.
                            Custody: target/peer_plain_replay_r0753/repair/source_identity_final.log.
                          - [x] ADDRESSED: native72528 consumes0/73pass,
                            zero failures/ignores/filters; all old66 plus four
                            exact original cases/three Shared cases pass. All
                            four desired independent readbacks qualify. Collector
                            14988 consumes0; full616751B raw occurs once in617079B
                            outer, all507/history3 exact. All34 sampled PG IDs
                            absent,50848 refused61, successful cluster removed.
                            Strict/library0; per-leaf installed hooks/commit follow.
                          - [x] STRICT LINT: cargo clippy --locked -p reasonbraid-server --all-targets -- -D warnings
                            consumes0 (59963), complete clippy.log/tool result
                            retained on the frozen final source.
                          - [x] NO REGRESSION: cargo test --locked -p
                            reasonbraid-server --lib consumes0 (75717),293pass/
                            four unchanged default ignores/all297 exact R0750
                            named outcomes. cargo fmt --all -- --check0.
                            Full logs/tool exits and final507 source equality
                            retained. Native process/known repository-file
                            visibility0; declared sampled identities absent and
                            bash scripts/check_no_background_jobs.sh native0/OK.
                            final_native_closure.json/final_source_and_library.json
                            retain the bounded proof; no exhaustive history claim.
                          - [x] LOCKSTEP: MEMORY.md/CHANGELOG.md/DEV_NOTES.md/
                            LIVE_STATUS.md, canonical/INDEX/book/derived pages,
                            this tree/index staged together. Permanent status
                            snapshot byte-exact; G6/G7/G8 and frozen ROADMAP
                            unchanged. Book generation/check/build0, renderer692
                            headings/zero missing, spelling42 pages0, links0,
                            docpaths0 and all-ledger runway0. Installed doctrine
                            hooks remain required before the per-leaf commit.
                            First hook consumes1 only for the combined STRICT
                            LINT/NO REGRESSION label; all25 other doctrines pass.
                            Separate required bullets now carry the same actual
                            evidence; no product/input or gate-rule change.
                          Promotion: existing answerable plain-replay record
                            updated; new answerable handoff-visibility record
                            owns P1 .28. README objective/layout/commands unchanged.
                          Historical-check correction: an ad hoc dictionary was
                            compared with a hash string; field-level hashes and
                            independent Git bytes now qualify all three originals.
                            Reproduction/correction: historical_source_check.json.
                          Completed bounded diagnostic: one public1s sample of a
                            freshly verified current child of own strict cargo;
                            supervised180s symbol-processing bound, actual tool
                            status/output and pre/post identities retained. No
                            target signals, debugger attachment, host-policy or
                            runtime-input changes. Route qualified limits to
                            existing P2 .16; required strict/library now both0.
                            The sampler exceeded its processing bound and was
                            reaped; no current stack/blocked-file cause is claimed.
                          Additional P1 finding: .28 owns reproduced handoff
                            false-green under denied process inspection. Native
                            known-job census1 versus restricted census0 is
                            retained; use only positively verified native
                            visibility for this unit's closure. .28 follows
                            this component commit before adjacent .2.2.
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.2`
                        Status: `done`
                        Work unit: REASONBRAID-DOC-0292.
                        Runtime2026-10-23T04:54:49Z: native driver session2495,
                          driver80879/runner80881, supervised cluster
                          target/pg-tests/run-hxu4d7k3 on56546. Full custody
                          target/peer_plain_replay_r0753/adjacent/; driver
                          retains command-log descriptors through successful
                          removal and samples native descendants every5s.
                          No exhaustive process-history claim. Actual completion,
                          nine raw/name/source proofs and native closure pending.
                          Retained focused73/four readbacks reconsume; initial
                          diagnostic compared tuple to JSON-style list, source
                          inspection normalized it without changing the reader.
                        Reader qualification while gate runs: copied historical
                          nine-suite output is accepted; six declared synthetic
                          faults refuse (same-count name change, truncation,
                          filtering, runner failure, missing raw descriptor and
                          source-pin change). These are parser controls, not
                          fresh native outcomes. Complete inputs/reasons and
                          same-volume scratch cleanup: reader_controls.json.
                        Native wait observation: compiler80939 remained same
                          PID/start with nearly unchanged CPU over7min. A1s
                          read-only sample completed sampling but exceeded45s
                          during symbol processing; owned sampler51725 reaped
                          -15, target unchanged, driver82948 consumed0. No
                          usable stack or blocked-file/whole-delay cause is
                          qualified. Existing P2 .16 owns build-cost diagnosis;
                          this observation does not interrupt the native gate.
                        Mid-run native handoff session56040 consumes1, correctly
                          reports10 owned processes; no clean handoff claimed.
                          First node_enrollment compilation finishes16m16s,
                          then its test binary starts. Terminal suite outcomes
                          remain pending until the complete public run returns.
                        Startup: clean main62c746a6,264 ahead; native handoff
                          rc=0, brief0/untracked and hooks installed. Own nine
                          adjacent suites node_enrollment/node_channel/
                          node_replacement/retirement/authority/
                          authority_transaction/command_api/command_ordering/
                          mcp_write. Derive exact220 prior outcomes from R0750;
                          freeze R0753's507 own inputs/history3 before launch.
                          No Rust/source change; strict/library evidence can
                          carry only while those input pins remain identical.
                        Goal: consume complete adjacent selected PG qualification
                          for committed R0753 and close the plain replay parent.
                        Acceptance: exact old names plus intended new controls,
                          complete raw output/actual exits, independent bounded
                          readbacks, unchanged source and native cohort/port/
                          cluster closure; final book/live/canonical and commit.
                        - [x] **ROOT CAUSE / SCOPE** — R0753 already commits
                          the focused repair; this child consumes nine adjacent
                          suites on identical507 own inputs/history3. Exact old
                          outcomes derive from R0750 raw/named custody, not a
                          hand-carried total. No Rust or script change.
                        - [x] **ADDRESSED** — native driver2495 consumes rc=0,
                          public child returncode0/diagnostic_error null;
                          nine captures retained through public removal. Final
                          verify.py --consumed-driver-exit 0 rc=0:220 exact
                          prior named outcomes,26/60/2/34/22/16/46/7/7, zero
                          failures/ignores/filters. mcp_write test result: ok.
                          7 passed; 0 failed; 0 ignored; 0 filtered out.
                        - [x] **FALSIFIED** — before completion, hypothetical
                          success still refuses no public-runner result rc=1.
                          Final parser accepts copied historical raw and refuses
                          six declared synthetic faults; reader_controls.json
                          preserves inputs/reasons/scratch cleanup. No synthetic
                          fixture is counted as a new native result.
                        - [x] **NO REGRESSION** — all nine raw logs occur once
                          in146415B outer/SHA256961d9a4d75a6bc75851951f25fefcc05cd0e5063dfbfb4237e81ee6f9f7c7bf9;
                          source507/history3 exact. Retained focused73/four
                          bounded snapshots pass through unchanged reader.
                          Strict cargo clippy --all-targets -- -D warnings rc=0
                          and library293/four unchanged default ignores/fmt0
                          carry from R0753 on identical inputs, not new runs.
                        - [x] **CLAIM / CUSTODY** — native close_native.py rc=0,
                          own ps/known repo FD visible,569 sampled identities
                          absent (observer children included),56546 refuses61,
                          public successful cluster removed. No exhaustive
                          process history/final stopped receipt claim. Handoff
                          during56040 rc=1; after8345 rc=0. Bounded sampler's
                          owned group absent; no qualified wait-stack/root cause.
                        - [x] **LOCKSTEP** — CHANGELOG.md, DEV_NOTES.md,
                          LIVE_STATUS.md, MEMORY.md, docs/TASK_TREE.md, canonical/
                          INDEX, artifact README and book authority updated.
                          Canonical answers promote the qualification; original
                          baseline/source reader preserved. Book/doc gates and
                          installed hooks precede per-leaf commit, brief0 and
                          clean native boundary. All14 values/G6G7G8 unchanged.
                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.3`
                      Status: `done`
                      Startup2026-10-23: clean maine2bed34c/265 ahead;
                        hooks installed, brief0/untracked and native handoff0.
                        Own possible-duplicate writer/API mapping, original
                        matched retirement controls and bounded reservations/
                        unknown-outcome readbacks, affected book/roadmap11.3/
                        14.6 and per-slice verification. Parent work unit R0756.
                      R0747 qualification/priority P1 immediate: possible-duplicate replay live/fresh pass;
                        queued A200 after B retirement200 and earlier B finishes/commits
                        during held A effect. Own both exact archived failures; preserve
                        original42614B producer and promote only this verb’s controls.
                      Goal: repair confirmed possible-duplicate replay principal lifetime;
                        retain explicit duplicate-risk authority and outcome_unknown evidence.
                      Acceptance: ordinary matched public/adjacent PG controls,
                        strict/library/fmt/book/live sync and one clean verb commit.
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.3.1`
                        Status: `done`
                        Work unit: REASONBRAID-DOC-0293.
                        Required containment: LIVE_STATUS runway check reports
                          headroom1609 under55000 versus p901961. This leaf
                          owns its public live-status rotation, frozen byte-
                          reconstruction/retrieval proof and permanent-section
                          identity; never raise the threshold or lose entries.
                          Completed fortieth rotation:10 retired/17 kept,
                          35390B/19610 headroom. Independent literal bytes
                          reconstruct all53391 working bytes;18007B retired
                          suffix occurs once in51323B HEAD predecessor,
                          show/cat-file agree and permanent snapshot exact.
                          rotation_verified.json retains identities; apply rc=0.
                        Runtime2026-10-23T06:04:50Z: native driver80692,
                          driver42762/public runner42763, owned cluster
                          target/pg-tests/run-mlo1zi8n on58156. Source508 inputs
                          frozen (old507, only main registration changed, plus
                          one temporary module),18 historical producers exact;
                          original production is unchanged. Full custody:
                          target/peer_duplicate_replay_r0756/. Four narrowed
                          Git replay operations0;17 shared function/type bodies
                          exact plus observation-only Serialize/JSON additions.
                          Historical reader: actual old four states qualify two
                          positives/two intended refusals;13 copied state
                          mutations and3 synthetic protocol faults refuse.
                          These are not current native test results. Actual
                          running PG argv/directory/port/ancestry and known
                          observer visibility verified in native_running.json.
                        Goal: reconstruct only the four possible-duplicate
                          controls from immutable R0747 producer, preserve its
                          public caller/target/ceiling/unknown-hold premises and
                          qualify the current original before production edits.
                        Acceptance: tools-first bounded source mechanics; exact
                          current73 names plus four matched cases, independent
                          before/during/after reservation/receipt/epoch/cursor
                          readbacks, full raw/native/source closure. Archive a
                          replayable narrowed producer and restore every current
                          input; book/live/canonical/task sync and commit before
                          repair. No provider/journal/billing inference.
                        - [x] **REPRODUCE / ISSUE** — native80692 consumes
                          rc=101, public returncode101/observer error null;
                          test result: FAILED. 75 passed; 2 failed; 0 ignored;
                          0 measured; 0 filtered out. Exact old73 names pass;
                          only queued-retired/earlier-action cases fail. Native
                          compiler warnings0; actual A200/new hold after B
                          retirement and B commit during held A INSERT qualify.
                        - [x] **ADDRESSED** — baseline checkpoint only: four
                          bounded snapshots independently verify original/fresh
                          holds, finite dimensions/window/reference, authority/
                          receipt/epoch/cursor/clock coupling and unchanged
                          fields. Original8717B body matches current/Git. R0756
                          owns immediate production repair; no repair claim here.
                          qualify_baseline.py --consumed-driver-exit 101 rc=0
                          reports Live/Fresh qualified and exactly the two
                          known desired-contract refusals with actual transitions.
                        - [x] **FALSIFIED** — actual retained R0747 four states
                          qualify two positives/two exact desired refusals;
                          13 copied state mutations and3 synthetic protocol
                          faults refuse. These add no native test outcomes.
                          Unfinished hypothetical101 refuses rc=1; current raw
                          qualifies through the same frozen tracked reader.
                        - [x] **NO REGRESSION** — source508/history18 exact
                          during baseline; source507 restored after6 public
                          reverse/replay/reverse operations rc=0, module absent.
                          Original73 and prior four plain snapshots pass. Raw
                          747687B once in748033B outer; saved verify_restored.py
                          rc=0 enforces actual tool/source/Git/reader/archive/
                          raw/native identities. cargo fmt --all -- --check rc=0.
                        - [x] **CLAIM / CUSTODY** — native close_baseline.py
                          rc=0:271 observed identities absent/58156 refuses61,
                          actual stopped/command_exit101 retained at cited
                          run-mlo1zi8n, postmaster.pid absent. Own ps/known FD
                          visible; public handoff19616 rc=0. No exhaustive
                          process-history/provider/journal/billing claim.
                        - [x] **LOCKSTEP** — CHANGELOG.md, DEV_NOTES.md,
                          LIVE_STATUS.md, MEMORY.md, docs/TASK_TREE.md, book
                          authority, canonical/INDEX, artifacts/README updated.
                          Producer28981B, baseline77 fixture and reader archived;
                          answerable C record promotes the lesson. Original
                          README/roadmap surfaces unchanged. Doc gates/hooks,
                          per-leaf commit, brief0/native boundary before R0756.
                          make book rc=0; renderer693/0 missing anchors,
                          spelling42/links rc=0. Required live-status rotation
                          preserves the complete permanent section byte-exact.
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.3.2`
                        Status: `done`
                        Work unit: REASONBRAID-REPAIR-0756.
                        Startup: clean main659375f8/266 ahead, hooks installed,
                          brief0/untracked and native postcommit handoff0. Read
                          roadmap11.3/14.6, duplicate writer/API/export/error
                          contracts, principal routing/retained transaction
                          precedent, original controls and relevant book. Own
                          only duplicate caller coordination and typed mapping,
                          original four controls/Shared compatibility and proof.
                          Preserve8717B original post-guard body, all siblings,
                          archive28981B and reader ee73c24d unchanged.
                        Goal: retain caller coordination and fresh pre-admission
                          eligibility for possible-duplicate replay, preserving
                          its original post-guard decision/reservation body.
                        Acceptance: original matched orders plus Shared-mode
                          compatibility, exact old names/readbacks, strict
                          all-target lint/library/fmt, immutable producers and
                          source proof, book/live/task and per-leaf commit.
                        Required containment: after the focused qualification
                          entry, DEV_NOTES runway2124 is below p903527 under
                          the unchanged76000B threshold. This leaf owns public
                          --ledger dev-notes rotation to its derived target,
                          frozen working/Git identities and independent exact
                          reconstruction/retrieval of every retired byte.
                          Public apply26022 rc=0:thirty-fifth rotation retires12,
                          keeps22,40628B/headroom35372 versus target35270.
                          Independent frozen checkpoint reconstructs73876B from
                          kept39102B plus34774B Git suffix (33252B records and
                          old notice), present once in71518B HEAD predecessor;
                          show/cat-file equal/blobfa83ccc0 exact. Three copied
                          faults refuse. Initial precompletion reconstruction1
                          corrected by consuming apply0 before proof0; no tool
                          or threshold change. Frozen before/after/Git bytes
                          and verified.json retain full custody under
                          target/peer_duplicate_replay_r0756/repair/dev_rotation/.
                        Qualification in progress: candidate retains sorted,
                          deduplicated Shared target/caller guards and fresh
                          route/retirement checks before admission, within one
                          total15s budget. Typed pre-admission refusals preserve
                          existing HTTP shapes. Original8717B body and27391B
                          four-case prefix exact; three Shared controls added.
                          Checkpoint duplicate_replay_source_identity.py rc=0
                          reconstructs original via4 public Git operations and
                          refuses8 copied-source mutations (not native tests).
                          Native47386/public runner consumed0:80 pass, zero
                          failures/ignores/filters/warnings, exact prior73 and
                          four complete lifetime/reservation readbacks. Three
                          native Shared controls pass; old four plain snapshots
                          qualify. Frozen508 inputs/history19 exact. Raw751092B
                          once in751420B outer5e660a6c. Six copied-output faults
                          refuse (not new native tests). Native closure0:
                          769 observed identities absent/59432 refuses61/cluster
                          removed/known ps and descriptor visibility. Fresh
                          strict lint/library/fmt98026 runs sequentially on the
                          same frozen inputs; actual Rust outcomes pending.
                          Custody: target/peer_duplicate_replay_r0756/repair/.
                        Actual strict98026 consumes101 after1571.545s: three
                          clippy::needless_borrow errors in the archived-prefix
                          request calls (543/548/576). Original-source readback
                          refutes the initial owned-String interpretation: both
                          request helpers return &'static str and the original
                          R0747 fixture already has these three borrows. Own
                          only their no-op borrow elision in promoted controls,
                          with explicit source normalization and fresh PG/Rust
                          qualification; keep request type/assertions unchanged;
                          no lint suppression or production-body change. Keep
                          immutable baseline patch/77 fixture/reader exact and
                          retain the first passing80/failed strict evidence.
                        Final attempt: original27391B prefix is reconstructed
                          from the immutable archive, then only the three known
                          redundant borrow operators are elided (promoted27388B,
                          SHAa753fe2c). Source checker0/eight copied mutations
                          refused/four public Git operations0; production8717B
                          body and all siblings/API/export invariants exact.
                          Strict53048 consumes0 in12m45s; fmt56776 consumes0
                          after the same cleanup. Repeated native7793 and fresh library30734
                          both consume0 on final508 inputs/history19.
                          Final custody:
                          target/peer_duplicate_replay_r0756/repair/final/.
                          Final native7793/public runner consumed0:80 passes,
                          no failures/ignores/filters/warnings; four independent
                          lifetime/reservation snapshots and prior four plain
                          snapshots qualify. Old73 names pass; Shared3 pass.
                          Final source508/history19 exact. Final raw751136B once
                          in751464B outerd17dd8d8; parser copied-fault6 refuse.
                          Native closure0:371 observed identities absent,
                          61319 refuses61/cluster removed/known ps+FD visible.
                          Fresh library30734 consumes0:293 pass/four unchanged
                          default ignores/all297 names exact/zero failure/filter.
                          Final component verifier0 and public native handoff0
                          complete focused signoff; no old library run reused.
                        - [x] **STRICT LINT** — cargo clippy --locked -p reasonbraid-server --all-targets -- -D warnings rc=0;
                          via project_env.py, actual53048, Finished dev profile
                          in12m45s. Final normalized fixture/source bank exact;
                          first actual98026 rc=101 remains in first-run custody.
                        Runtime qualification diagnostic: same four compiler
                          identities remain with near-constant sampled CPU.
                          Own one bounded public1s/10ms stack sample of the
                          identified administrative-suite compiler, consuming
                          and reaping only its diagnostic child. Keep required
                          gate/native identities untouched; no whole-delay,
                          blocked-file or host-policy inference. Existing P2
                          .16 retains the broader build-cost investigation.
                          Consumed39884 rc=1: sample52792 completes collection,
                          remains in symbol processing through35s bound, then
                          SIGTERM/reaped-15/group absent. No stack file. Native
                          compiler33504 retains PID/start/parent/argv identity
                          and CPU0:11.31 before/after; required gate untouched.
                          Full receipt/log/actual tool result saved in native/.
                        DBIQNP2026-10-23: director asks when local agents can
                          synchronize and solve problems together. Readiness
                          answer rechecks shipped fake-only rb-node, messages
                          chapter and .4.1 design/.4.3-.6 owners: HTTP transport
                          exists; real harness enablement, budgeted mailbox
                          handling, authorized context and two-real-agent proof
                          remain. Existing-session connector is separate. No
                          reliable calendar ETA or qualification promotion;
                          no pivot, R0756 verification continues unchanged.
                        DBIQNP2026-10-23 rustdoc/xtask feasibility discussion
                          owned here as session continuity, not implementation:
                          director explicitly confirms discussion only. Public
                          Rust library reference can use existing doc comments
                          and Cargo/rustdoc; HTTP/MCP/node wire contracts still
                          need their schema/protocol reference, with mdBook as
                          the narrative entry. Proposed gradual xtask route:
                          small project-owned tool first delegates existing
                          workflows, then migrates one with parity controls.
                          Preserve root-relative/on-volume environment BEFORE
                          Cargo starts (building xtask precedes running it),
                          lightweight bootstrap hooks and the release ledger's
                          explicit tool disposition. No speedup claim, no new
                          gates, Cargo/config edits or adoption task activated.
                          References: doc.rust-lang.org/cargo/commands/cargo-doc.html,
                          doc.rust-lang.org/rustdoc/lints.html and the primary
                          github.com/matklad/cargo-xtask pattern specification.
                        Subsequent director instruction2026-10-23: "go for both
                          rustdoc and gradual adoption of xtask" authorizes
                          adoption. Finish R0756 focused signoff and .3.3
                          adjacent confirmation, commit each and establish a
                          clean native boundary before pivot. Then create the
                          adoption task-tree: Rust library API reference first,
                          a minimal xtask entry point and gradual workflow
                          migration with parity/locality/bootstrap/release-tool
                          controls. This supersedes discussion-only status for
                          future adoption; no Cargo/config/tooling change is
                          made in this dirty repair. Prune .4/adjudication .5
                          retain their P1 ownership after the adoption foundation.
                        - [x] **REPRODUCE / ISSUE** — DOC0293 native80692
                          rc=101; test result: FAILED.75 passed/2 failed/0
                          ignored/filtered. Original queued A200/fresh hold after
                          B retirement and earlier B commit during held A INSERT
                          are independently read back; original73 names pass.
                        - [x] **ROOT CAUSE (WHY + WHERE)** — git show659375f8
                          and saved snapshots qualify target-only Shared writer
                          coordination with no fresh caller-lifetime check after
                          waits. B retirement takes B Exclusive and did not wait
                          on A's admitted action. qualify_repair.py rc=0 refuses
                          both actual original bad states by their exact reasons.
                        - [x] **ADDRESSED** — final native7793/public runner
                          rc=0; test result: ok.80 passed/0 failed/ignored/
                          filtered. Four independent lifetime/reservation
                          snapshots qualify queued403/no receipt/target change
                          and retirement waiting behind an earlier admitted
                          replay. Shared Human/same-role/foreign-role3 pass with
                          holders still open through HTTP completion. Sorted
                          target/caller Shared guards, fresh route/retirement
                          before admission and one total15s budget preserve the
                          original8717B decision/reservation body.
                        - [x] **FALSIFIED** — unchanged reader accepts final4
                          and refuses original queued/earlier actual bad states;
                          source checker rc=0 reconstructs original via4 public
                          Git operations and refuses8 copied-source mutations;
                          final raw positive/six copied-output faults qualify
                          parser controls, not additional native tests. Strict
                          first101/three inherited needless_borrow errors are
                          fixed only by3 operator elisions; no suppression/type/
                          assertion change. Original27391B archive stays exact,
                          promoted27388B matches its declared normalization.
                        - [x] **NO REGRESSION** — fresh cargo test --locked -p
                          reasonbraid-server --lib rc=0, actual30734; test result:
                          ok.293 passed/0 failed/4 unchanged default ignores/0
                          filtered, all297 prior names exact. Final old73/four
                          prior plain snapshots pass. cargo fmt --all -- --check
                          rc=0 on identical final source; strict0 cited above.
                          Source508/history19/API/sibling/export invariants hold.
                          Broader nine-suite confirmation stays pending .3.3.
                        - [x] **CLAIM / CUSTODY** — verify_signoff.py rc=0:
                          all actual exits/raw751136B once in751464B outerd17d/
                          source508/history19/reader/producer/control pins hold.
                          Native371 observed identities absent/61319 refuses61/
                          cluster removed/known ps+FD visible; public handoff
                          rc=0. Bounded sampler1 after35s symbol timeout is
                          reaped/group absent/compiler unchanged, no stack/file/
                          whole-delay cause; existing P2 .16 owns. Frozen DEV
                          rotation reconstructs73876B/show-cat equal/three copied
                          faults refuse rc=0; permanent status14/G6G7G8 exact.
                        - [x] **LOCKSTEP** — CHANGELOG.md, DEV_NOTES.md,
                          LIVE_STATUS.md, MEMORY.md, docs/TASK_TREE.md, canonical/
                          INDEX, artifact README and book authority updated;
                          derived index/contents verified unchanged. Saved
                          source checker/expected80 and
                          normalized promoted controls preserve the original77/
                          patch/reader. Canonical answers promote qualification;
                          no provider/journal/billing or other-verb qualification.
                          make book rc=0; renderer693/0 missing anchors, spelling42
                          and links rc=0; final doc gates/hooks precede per-leaf
                          commit/brief0/native boundary before .3.3. Director's
                          rustdoc/gradual-xtask adoption is next only after R0756
                          parent closure; no tooling code change in this slice.
                      - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.3.3`
                        Status: `done`
                        Work unit: REASONBRAID-DOC-0294.
                        Startup: clean maineafff4e4/267 ahead, all26 hooks0,
                          brief0/untracked/native postcommit handoff0. Current
                          R0756 final source508/history19 and original body/
                          normalized controls unchanged; strict/library/fmt and
                          focused80/four bounded readbacks fully consumed0.
                          Own nine-suite adjacent execution, prior exact220
                          named maps/raw capture, copied parser controls,
                          source/receipt/native closure and final book/live/
                          canonical/task/commit evidence. Relevant node,
                          retirement, authority/transaction, command and MCP
                          public interfaces/fixtures and book qualification
                          boundaries retain their R0756/R0753 contracts. No
                          production or Rust source change; no push. Close
                          parent before clean pivot to authorized rustdoc and
                          gradual xtask adoption. Full custody:
                          target/peer_duplicate_replay_r0756/adjacent/.
                        Runtime: native92767 starts public nine-suite runner;
                          driver83952/runner84019/PG84294, owned cluster
                          target/pg-tests/run-m4dblfc4 on62694. Source508 and
                          history19 pinned to clean eafff4e4; previous actual
                          DOC0292 nine named maps/raw pins qualify exact220.
                          Native argv/directory/port/known ps+FD visibility0.
                          Copied parser positive/six synthetic faults pass0,
                          unfinished actual-result qualifier refuses1. Neither
                          is a new native outcome. Six producer/reader pins
                          frozen; no library/lint rerun on unchanged source.
                        Goal: complete broader adjacent qualification after
                          the repair's focused checkpoint, then close parent.
                        Acceptance: all required actual exits, exact named/raw/
                          source/readback/native closure; final book/live/task
                          sync and per-leaf commit; tooling adoption follows
                          parent closure, with prune .4/adjudication .5 owned.
                        - [x] **WHY / WHERE** — unchanged eafff4e4 source508/
                          history19; public nine-suite runner and exact prior
                          named/raw maps pinned before execution. No Rust edit.
                        - [x] **VERIFY** — native92767/public0, all nine suites
                          pass220/exact prior names, zero fail-ignore-filter.
                          All nine raw captures once in146414B outerbe95ba02;
                          source508/history19 exact; separate focused80/four
                          bounded snapshots and strict0/library293+4 exact297/
                          fmt0 reconsume on identical inputs. Final verifier0;
                          copied parser positive/six synthetic rejects, not
                          additional native outcomes. Custody final_verified.json.
                        - [x] **CLOSURE** — native683 sampled identities absent,
                          port62694 refuses61/cluster removed/known visibility0;
                          public handoff0. No exhaustive history/final retained
                          stopped receipt claim. Parent .3 closes.
                        - [x] **LOCKSTEP** — CHANGELOG.md, DEV_NOTES.md,
                          LIVE_STATUS.md, MEMORY.md, docs/TASK_TREE.md, canonical/
                          INDEX, artifact README and book authority synchronized.
                          All14 values/G6G7G8 unchanged. Documentation checks and
                          hooks precede commit/brief0/clean native boundary.
                          Next: director-authorized tooling foundation before
                          owned P1 prune .4/adjudication .5. No push.
                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4`
                      Status: `active`
                      R0747 qualification/priority P1 immediate: prune live/fresh pass;
                        queued A200 after B retirement200 and earlier B finishes/commits
                        during held A effect. Own both exact archived failures; preserve
                        original42614B producer and promote only this verb’s controls.
                      Goal: repair confirmed inbox prune principal lifetime;
                        retain retention/window validation, node scope and deletion/refusal audits.
                      Acceptance: ordinary matched public/adjacent PG controls,
                        strict/library/fmt/book/live sync and one clean verb commit.
                      Startup2026-10-24: clean7ed2424c/286 ahead/all26 hooks0,
                        brief0/untracked/native handoff96354 rc=0. Authorized
                        rustdoc/xtask foundation and PROGRAM routing are committed;
                        return to this existing P1 owner before later tooling .7.
                        UTC01:56:07: cleanup next due04:03:45UTC; run separately at
                        a clean boundary when due, preserving cited evidence.
                      Children: .4.1 original checkpoint, .4.2 bounded caller repair,
                        .4.3 adjacent confirmation, .4.4 window validation; commit
                        each before proceeding and close the parent afterwards.
                      Plan before code: re-read roadmap11.3/14.6/16.11, current
                        prune writer/API/guard/admission interfaces, ordinary tests
                        and book. Preserve immutable42614B R0747 producer; narrow
                        only its four prune orders against named7ed2424c. Qualify
                        unchanged current production and independent complete prune
                        state/readback failures before repair, restore temporary
                        source and commit the checkpoint. Keep retention SQL,
                        target privacy and audits intact in the later repair.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.1`
                      Status: `done`
                      Work unit: REASONBRAID-DOC-0299.
                      Goal: qualify immutable current-original prune caller
                        live/fresh/queued/earlier orders and bounded full state,
                        then archive narrow producer and restore source.
                      Acceptance: public native exits/full raw/exact prior names,
                        actual HTTP/holder/guard/retirement/receipt premises,
                        independent state checks and copied falsifiers, source
                        pins/public patch replay/restore/native closure, book/live
                        sync and one clean baseline commit before any repair.
                      Scope: API and production writer unchanged; no dispatch,
                        provider/journal/billing or other verb qualification.
                      Replay durability extension: keep the exact executed legacy
                        setup/source pins. Add a separate Git-derived replay
                        initializer, since that legacy discovery reads retained
                        prior input banks. Discover all named-base crates/migrations
                        plus the fourteen explicit root/runtime inputs; prove its
                        membership equals all518 frozen originals and that the
                        initializer differs only in discovery/self identity. This
                        removes ignored-bank prerequisites from fresh replay,
                        without editing the running candidate or legacy producer.
                      Prepared: setup34334 rc=0 reconstructs immutable R0747 with
                        public Git operations inside same-project proof copies.
                        Seventeen common helpers exact; select only prune setup/
                        request/outcome and four orders, add Serialize/structured
                        observation, elide three already-known redundant path
                        borrows. Candidate24809 unformatted bytes, formatted and
                        source/patch controls0. Original518 direct/runtime inputs
                        Git7ed2424c exact; candidate519 differs only by registration
                        and new temporary module;19 archived producers exact.
                        Frozen baseline_inputs.json, original/ copies and public
                        narrow archive support interrupted-session restoration.
                      Reader preflight0: four retained R0747 prune snapshots,
                        desired live/fresh positives and exact queued/earlier
                        unsafe states. Twelve copied state faults and six
                        synthetic protocol faults refuse; parser84 is synthetic,
                        not new native outcomes. Normal public runner follows;
                        expected82 pass/two desired failures, no production edit.
                      Running: native tool session81203, driver75020/public
                        runner75388, owned target/pg-tests/run-wmmutn2_ port64482.
                        started.json records exact source5204B/49270974; receipt
                        history and held logs are retained under
                        target/peer_prune_r0757/. Formatting82673 rc=0 before
                        launch. Consume the actual result; native outcome pending.
                      Draft book/source checks33880 rc=0: corrected stale
                        quarantine retention/offer acknowledgement text and
                        authority summaries; actual direct book renderer697/zero
                        missing anchors/spelling42/source links0. Original519
                        frozen candidate/producers remain exact. No current
                        native verdict is promoted from these draft doc checks.



                      Adjacent owned P1 false documentation claim, observed before
                        native preparation: node-channel's limitations says
                        quarantined rows are pruned after a window and that the
                        ack covers every quarantined hole. Current prune SQL
                        excludes quarantined rows in all three deletion classes;
                        current offer-based ack paragraphs contradict that blanket
                        statement. Retention bullet also omits expired/revoked
                        classes and introduction calls four listed actions two.
                        Diagnose exact history/source/tests now; correct this
                        bounded book coverage as part of this checkpoint's docs,
                        preserving code and native baseline scope. No unowned
                        deferral or product change; source/evidence checks required.
                      Book diagnosis: original stale quarantine/prune statement
                        entered at Git0e47b2775150ff45ef24d6e0372dda57b489fef4.
                        Guarded writer preserving quarantine is recorded in
                        Git55d5f9ed; offer-based acknowledgement in Git7a859a80.
                        Current SQL and ordinary quarantine/node_inbox/node_work
                        controls establish the retention classes and offer facts.
                        Prune writer8081B/431c3980 and HTTP handler1994B/129bc196
                        compare exact to R0747's named original72970085.
                      Additional range hypothesis owned here before diagnostic:
                        prune accepts nonnegative i64 min_age_seconds then calls
                        Duration::seconds and unchecked timestamp subtraction.
                        Verify the pinned public Chrono operators in an isolated
                        on-volume probe without changing frozen production/tests.
                        If confirmed, schedule HTTP/range repair in a separate
                        .4.4 after caller signoff; do not widen the caller patch
                        or promote an unobserved HTTP outcome.
                        Pinned Chrono0.4.45 public contracts confirm constructor
                        and DateTime subtraction can panic outside their ranges:
                        https://docs.rs/chrono/0.4.45/chrono/struct.TimeDelta.html#method.seconds
                        and https://docs.rs/chrono/0.4.45/chrono/struct.DateTime.html#method.checked_sub_signed. This
                        is static/public-contract evidence; native operator and
                        actual HTTP behavior remain separately qualified below.
                        Optional dependency listing77475 completed0 with twelve
                        retained artifact names; no probe/server outcome inferred
                        from those artifacts. Precise HTTP/range controls remain
                        .4.4, using the actual locked server build. Original native
                        caller baseline81203 continues unchanged.


                      Also owned adjacent book summary drift: authority's main
                        node paragraph still calls possible-duplicate pending,
                        and its current-family table says five repairs remain,
                        despite later qualified quarantine/plain/duplicate
                        subsections. Correct the summary to link per-verb current
                        qualification, leaving historical R0747 numbers intact.
                        All these edits belong to DOC0299's book sync; no new
                        runtime safety claim is inferred from a doc correction.


                      - [x] **ROOT CAUSE (WHY + WHERE)** — native/public101
                        has exact queued/earlier failures, with real B retirement
                        and A guard/effect waits; not a generic error. Current
                        writer8081B/431c3980 and handler1994B/129bc196 match
                        R0747's named original. Target-only Shared guard does not
                        retain foreign caller lifetime; source stays unchanged.
                      - [x] **ADDRESSED (verified checkpoint)** — actual84 names:
                        82 pass/two desired failures, all80 prior pass, no warnings/
                        ignores/filters. Reader qualifies all four full states,
                        retention/deletion/cutoff/actor/receipt/epochs and every
                        unaffected target field. Native tool81203 consumed101 at
                        resume08:38:34UTC; actual job finished03:06:47UTC, no observer
                        error. No caller repair or wider safety claim is made.
                      - [x] **NO REGRESSION** — original518 source/runtime inputs
                        bound to Git7ed2424c, candidate519 only registration/new
                        module;19 archived producers exact. Public six reverse/
                        reapply/reverse operations0 restore all518 originals and
                        remove the temporary module. Formatting82673 rc=0;
                        compiler warnings0 and exact80 prior outcomes pass. No
                        production Rust change is retained in this checkpoint.
                      - [x] **RE-DERIVE / FALSIFY / DURABILITY** — actual complete
                        852837B/e0cbbbbe command occurs once in853183B/2f11b4b7 outer.
                        Four historical rows plus12 copied state/six synthetic
                        protocol/five completion faults distinguish the reader;
                        precompletion refuses2. Tracked projection/setup/Git-only
                        replay/reader/qualifier/closure/restoration/final verifier
                        sources retain the method and exact scopes. Git replay
                        scope518/source inverse0; actual legacy source unchanged.
                        All raw/banks/proof operations under target/peer_prune_r0757/.
                      - [x] **LOCKSTEP** — book authority/current limits and
                        node-channel retention/offer facts, live ledgers, canonical/
                        INDEX/task/pointer align. All14 macro rows/G6G7G8 unchanged.
                        Range validation owns child .4; caller .2 and adjacent .3
                        remain separate. Cleanup overdue, selected only after this
                        commit/clean native boundary; no generated data deleted.
                      Verification: native closure0/733 sampled identities absent,
                        known-present ps/FD visibility0/port64482 refuses61; failed
                        target/pg-tests/run-wmmutn2_ stopped101, retained. Native
                        handoff41228 rc=0. Restored verifier89402 rc=0, source/raw/
                        reader/archive/replay/Git identities exact. Cargo prints
                        49m19 build/164.59s runtime; no whole-delay cause inferred.
                        Final actual book/pages/renderer698/zero missing anchors/
                        spelling42/source links/runway0; precommit native79385
                        rc=0. Normal hooks follow before clean boundary.
                      Commit: REASONBRAID-DOC-0299; exact commit through Git.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.2`
                      Status: `done`
                      Work unit: REASONBRAID-REPAIR-0757.
                      promotion: docs/decisions/2026-10-24_prune-caller-coordination.md
                        records the bounded repair method/current pending results;
                        its answers are promoted through the index/derived map.
                      Startup: cleanacc73745/main ahead288/all26 hooks0, empty
                        untracked brief/native54329 rc=0. Roadmap11.3/14.6/16.11,
                        prune writer/API, minimal principal routing and bounded
                        transaction/error contracts plus focused tests/book read.
                      Scope: add private typed principal refusals and retain target/
                        enrollment/retirement Shared scopes, recheck after waits,
                        use one15s budget. Preserve the original admission through
                        deletion/count/audit/result body and exact HTTP handler.
                        Promote four qualified controls unchanged plus three Shared
                        compatibility cases. Freeze direct/runtime and historical
                        producer inputs before strict/library/public native checks.
                      Owned adjacent docs defect: authority.md says two retention
                        classes immediately before describing the third. Correct
                        that count and receipt summary against unchanged three SQL
                        deletes while documenting this caller repair; no behavior
                        change or additional window claim.
                      Goal: repair prune caller scope/lifetime coordination using
                        current minimal routing and one bounded operation budget;
                        retain original decision/deletion/count/audit body.
                      Acceptance: promote only qualified prune controls, shared
                        Human/same-tenant/foreign-role compatibility, ordinary PG
                        results/strict/library/fmt/source-fault proof/book/live,
                        clean per-leaf commit before adjacent confirmation.
                      Implementation: typed PruneError/API conversion; minimal
                        route and retained Shared set with post-wait recheck and
                        one15s budget. Original7653B body SHA9da559ad unchanged;
                        original24646B four cases SHA5562cea4 promoted exactly.
                        Source verifier0/eight copied source faults/four public
                        Git operations0; earlier diagnostic output directory
                        mislabeled0756 (same repository) corrected to0757 before
                        final verification/freeze, initial log retained.
                      Native launch3248: public RB_DEMO=0 administrative_effects,
                        driver74149/runner74167, run-qnud8a1l/port53717. Frozen519
                        direct/runtime inputs,19 historical producers and exact87
                        expected names; no runtime-source mutation while running.
                        Pending qualifier refuses2; all runtime outcomes pending.
                        Strict all-target lint/library/fmt follow native completion.
                      Docs provenance: old two-class sentence Git41d9f2fd,
                        third-class addition b01d3b9b left that sentence stale;
                        book now names all three receipt fields/classes against
                        unchanged writer. The summary also names acknowledgement
                        state directly: SQL does not infer physical delivery from
                        NULL acknowledged_at and imposes no offered_at predicate
                        on the expired/revoked classes. Keep those source-derived
                        definitions exact; no new offered-row runtime claim here.
                        Bounded byte-pinned source census0 independently extracts
                        three DELETE predicates/zero offered_at predicates. Its
                        initial diagnostic omitted Rust's trailing argument comma
                        and refused incomplete parsing; corrected tracked census
                        qualifies all three exact strings. No silent zero result.
                        No new retention behavior claimed.
                      - [x] REPRODUCE / ISSUE: DOC0299 ordinary84 results82 pass/
                        exact two race failures, four independently qualified
                        stored states; original caller races remain immutable.
                      - [x] ROOT CAUSE: original writer retains only target Shared;
                        a foreign caller's independently issued A grant survives
                        B retirement and no post-wait caller eligibility is checked.
                      - [x] FIX: minimal IDs then full retained Shared set, fresh
                        binding/liveness and typed pre-admission errors; original
                        body/API/sibling source and four controls exact by source
                        verifier0/eight faults/four public Git operations0.
                      - [x] ADDRESSED: actual native3248/public runner0, all87
                        exact names pass/zero warnings/ignores/filters. Four desired
                        lifetime and three complete Shared states qualify; both
                        exact original unsafe orders remain refused. Ten copied
                        Shared state/three protocol/five completion faults refuse.
                        Prior80 names and both prior sibling four-snapshot sets pass.
                        Full870063B raw occurs once in870391B outer; native546
                        sampled identities absent/53717 refuses61/fixture removed.
                      - [x] NO REGRESSION: tool7796 consumes0, sequential
                        cargo clippy --locked -p reasonbraid-server --all-targets
                        -- -D warnings rc=0; cargo test --locked -p
                        reasonbraid-server --lib rc=0/293 pass/four unchanged
                        default ignores/all297 prior names exact; cargo fmt --all
                        -- --check rc=0. Final signoff0 joins complete source/raw/
                        observer pins/native closure on unchanged519/history19.
                      - [x] LOCKSTEP: CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md,
                        MEMORY.md, docs/TASK_TREE.md, canonical/INDEX/derived map,
                        book and this tree staged together; all14 permanent status
                        rows/prior dated ledger bytes exact. Actual final book0,
                        pages39823/renderer698+0/links/spelling42/paths/map33651/
                        all-ledger runway94598/diff rc=0. New answers present in
                        staged-derived map; no README command/objective change.
                        Normal hooks/empty brief/clean native boundary follow
                        before adjacent .4.3. No pending required verification job.
                      Gate observation: owned compiler74341/parent74270 has no
                        current descendants and CPU0:10.83→0:10.84 across roughly
                        three minutes, still S. Current native tuple captured;
                        existing P2 .16 covers known loader-wait investigations.
                        Own one read-only public sample attempt here, bounded35s
                        with independent child-group reap and required compiler
                        identity preservation. No signals to compiler, host policy,
                        signing/security/cache or foreign-repository changes.
                        Actual60105 consumes1: sample57251 collects1s then remains
                        in reported symbol processing; bounded35.08s supervisor
                        SIGTERM/reaps diagnostic -15, group absent/no stack file.
                        Required compiler74341 native identity and CPU0:10.84 stay
                        exact before/after. Raw/result in repair custody; no stack,
                        blocked file or whole-delay cause is qualified. No repeated
                        sampling or diagnostic ownership pivot while gate runs.
                      Observer defect owned here: actual native3248 consumes0,
                        but the Human Shared JSON line follows the harness's
                        `test … ... ` prefix on that same line. The new reader's
                        column-zero regex omits it. Preserve actual run/frozen
                        bank/v1 reader, reproduce the qualifier refusal before
                        fixing only framing; retain all state predicates exactly.
                        Add actual prefixed/unprefixed positive and missing/
                        duplicate/malformed framing controls, qualify a separately
                        identified observer revision without changing native inputs.
                      Observer correction qualified: initial qualifier1 retained;
                        only the framing expression changes, all state predicates
                        exact. Actual native bank/v1 observer preserved; separate
                        qualified bank changes only observer pin, runtime519/history19
                        remain exact; independent builder13732 rc=0 reproduces it.
                        Protocol actual-prefix/unprefix positives and three damaged
                        copies qualify; no Rust/runtime mutation or rerun inference.
                      Verification: strict/library/fmt tool7796 consumed0;
                        final signoff0, source7653B/eight faults/Git4 operations,
                        native87 and complete raw/state/closure joins qualify.
                        Final native source and raw pins are in focused_verified.json.
                        Earlier pending native checkpoint: book build,
                        derived pages/check/source links/spelling42/renderer698+0
                        and preclosure all-ledger runway6061 consume0. Git-based
                        bank builder independently reproduces existing519/history19/
                        expected87 after correcting initial new-archive census;
                        initial refusal and successful rederive retained. Pending
                        runtime/signoff qualifiers refuse2, never infer an exit.
                      Commit: REASONBRAID-REPAIR-0757; exact commit through Git.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.3`
                      Status: `done`
                      Work unit: REASONBRAID-DOC-0301.
                      Startup: clean2fe5fa14/main ahead289/all26 hooks0, empty
                        untracked brief/native82480 rc=0. Current R0757 signoff,
                        roadmap11.3/14.6/16.11 and prune interfaces/book retained.
                        Relevant node_inbox/node_work prune/refusal/expiry/revoked
                        controls and public runner contracts reviewed; no runtime
                        source change belongs to this confirmation.
                      Scope: rederive519 runtime inputs against named Git and20
                        published archives (19 earlier plus prune baseline); retain
                        original native/qualified observer banks separately.
                        Reconsume focused87/strict0/library293+4/fmt0 signoff.
                        Select prior nine suites220 plus node_inbox and node_work
                        for direct prune retention/class and dispatch integration.
                        Obtain those two exact populations through public native
                        Cargo test --list (metadata only, no test result claimed).
                        Preserve complete listing/logs/exits and then freeze all
                        eleven expected suites before ordinary public PG launch.
                        Capture complete raw per-suite replays/native cohort;
                        exact names/outcomes and negative completion controls,
                        independent process/socket/public-fixture closure required.
                      Goal: reconsume focused signoff and qualify relevant node/
                        retirement/authority/command siblings on exact repair
                        inputs, preserving names and complete native evidence.
                      Acceptance: actual public adjacent runner results, independent
                        source/raw/state/exit checks, native closure and book/live
                        sync. Hand off to .4.4 window validation before prune
                        parent closure and adjudication .5.
                      Preflight: prepare69174 consumes0,519 current inputs exact
                        to Git2fe5fa14 and R0757 bank;20 archives exact. Prior
                        actual nine suites220 names/raw/test-source pins match.
                        Source declarations show node_inbox12/node_work28 with
                        no root ignores/nested test modules; actual registries
                        remain pending. Metadata tool4473 running; population
                        qualifier refuses2 before actual consumed result.
                      Preflight readers: retained focused reconsume0 confirms87/
                        four lifetime/Shared3/library297 on current519 inputs.
                        Adjacent parser0 on nine actual retained outputs220 plus
                        two synthetic source populations12/28; eight copied bad
                        names/statuses/summaries/warnings refuse. These are reader
                        controls, not fresh native outcomes. Tracked replay guide
                        prune-adjacent.md and read-only source/list/population/
                        collector/verifier/closure instruments retain the method.
                      Metadata actual: native4473 consumes0/diagnostic errorNone;
                        node_inbox12/node_work28 registries exactly match root
                        declarations, no ignored attributes. Four actual copied
                        marker/name/footer/count faults refuse. Native metadata
                        closure0:532 sampled identities absent/known own ps and
                        repository FD visible. Frozen plan519/history20/observers9,
                        eleven suites260 expected; source/public wrapper preserves
                        caller selector order. All metadata bytes/results retained.
                      - [x] REPRODUCE / ISSUE: focused R0757 signoff87 is complete;
                        this separately owned adjacent confirmation must qualify
                        current integration before range work. Prior nine actual
                        raw/source/name maps220 and two actual registries12/28
                        establish the bounded expected population, not new outcomes.
                      - [x] ROOT CAUSE: caller coordination touches the shared
                        authority boundary; node inbox/work controls exercise
                        existing retention/refusal/dispatch contracts beyond the
                        stored caller fixture. Runtime519 equals Git2fe5fa14.
                      - [x] FIX: tracked read-only preparation/list/population/
                        collector/parser/closure/freezer and public normal runner;
                        complete retained output/actual exits/source pins required.
                        Metadata four and result-reader eight faults refuse.
                      - [x] ADDRESSED: actual native97620/public runner0,
                        eleven unfiltered suites260/exact names/zero warnings,
                        ignores or filters; all eleven complete raw outputs occur
                        once in156929B outer SHA4775f423. Nine prior220 names
                        unchanged plus actual node_inbox12/node_work28 pass.
                      - [x] NO REGRESSION: final full verifier0/metadata4/result
                        reader8 copied faults refuse; exact runtime519/Git2fe5fa14
                        and20 archives. Retained focused87/four lifetime/Shared3,
                        library293+4/all297 names and strict all-target Clippy/fmt
                        reconsume0 from unchanged R0757 inputs. Metadata532 plus
                        PG591 =1123 sampled IDs absent/own ps+known FD visible,
                        port56805 refuses61/public fixture removed. No Rust change;
                        focused Rust gates reused, no extra native outcomes imputed.
                      promotion: docs/decisions/2026-10-24_prune-caller-coordination.md
                        gains the adjacent question/method/results; baseline record
                        gains a forward pointer preserving original identities.
                      - [x] LOCKSTEP: CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md,
                        MEMORY.md, docs/TASK_TREE.md, both canonical records/INDEX,
                        book, derived map and this tree staged together. All14
                        permanent status rows exact; CH/DEV prior dated bytes exact,
                        LIVE complete predecessor losslessly reconstructed. Final
                        book/pages52085/renderer698+0/links/spelling42/paths/map21538/
                        runway58836/diff rc=0; new adjacent question in staged map.
                        Normal hooks/brief0/clean native boundary precede .4.
                        No README objective/command change or required job pending.
                      Launch: native97620 runs the public eleven selected suites,
                        RB_DEMO=0; complete raw descriptors and observed cohort
                        retained under target/peer_prune_r0757/adjacent/. No
                        runtime/runner/source mutation while this candidate runs.
                      Actual native97620/public runner0/diagnostic errorNone,
                        eleven complete commands/all260 report passes. First
                        evidence join refuses1 at tuple-versus-JSON-list summary
                        comparison in focused(). Own this observer defect here:
                        preserve V1 sources/bank/raw refusal, normalize the return
                        boundary, add a roundtrip/type regression control, and
                        qualify a separate observer bank. No runtime/test source
                        change or inferred additional native outcome.
                      Observer fix verified: V1 focused() returns tuple, V2 list;
                        actual old assertion refuses and JSON-normalized values
                        exactly match. Added list/type/roundtrip regression0;
                        V1 sources/native bank/failure preserved. Qualified bank
                        changes only verifier/control pins; runtime519/archives20
                        unchanged. All original state predicates preserved.
                      Required containment: final runway75832 consumes1,
                        LIVE_STATUS headroom1058B below measured p902291B.
                        Own lossless LIVE rotation here before commit: freeze exact
                        Git2fe5fa14 predecessor without the new DOC0301 entry,
                        public plan/apply, independent complete reconstruction/
                        show-cat-file retrieval and damaged-copy controls, permanent
                        status section exact, then owned entry separately. Preserve
                        initial refusal; no threshold raise or policy change.
                        Actual plan69944/apply49664 rc=0:42nd rotation10 retired/
                        18 kept, exact source52229B/blob24cb33d0/SHA3cfc656b.
                        Independent whole reconstruction/show-cat-file/source/
                        permanent14 rows exact; five copied faults refuse. Derived
                        60-sample p902291/median1544/target22910B independently
                        agree; frozen31979B/headroom23021B before own entry.
                        Separate owned-entry inverse restores frozen bytes exactly.
                        Tracked prune_status_rotation.py and separate proof banks
                        retain method; donor8f77fa39 unchanged/read-only.
                      Verification: corrected complete and final joins consume0,
                        eleven exact suites260 and reused focused87 separated;
                        metadata/native closure0. Final book/pages51506/renderer698+0/
                        spelling42/links/diff0; initial runway75832 rc=1 followed
                        by qualified rotation and final all-ledger runway36373
                        rc=0. Staged map/paths/normal hooks and native boundary follow.
                      Commit: REASONBRAID-DOC-0301; exact commit through Git.
                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4`
                      Status: `active`
                      Startup: clean9adcbfa8/main ahead290/all26 hooks0,
                        empty untracked brief/native51183 rc=0. Current caller
                        and eleven-suite adjacent qualification are committed.
                      Children: .4.1 matched original HTTP baseline/checkpoint,
                        .4.2 checked range repair and API rustdoc correction,
                        .4.3 adjacent/API-reference confirmation; commit each.
                      Owned API documentation defect: api.rs PruneInboxRequest
                        says TWO classes while listing three, and response docs
                        say sum of both despite three deletion-count fields.
                        Reproduce by reading DTO docs/fields; generated rustdoc
                        exposes these false counts. Priority: fix with .4.2's
                        supported-window contract after immutable .4.1 baseline.
                        Also describe acknowledgement state precisely, consistent
                        with the already qualified retention predicates/book.
                        Scoped review finds public PruneResult::Pruned.deleted
                        has the same stale two-class count: blame41d9f2fd6 versus
                        third class b01d3b9b4. Own its rustdoc correction in .4.2
                        with both DTOs; current-original source remains unchanged.
                      Priority: validate and repair before prune parent closure.
                      Goal: make every accepted prune window produce a controlled
                        result; unchecked duration/timestamp range operations
                        cannot panic for a nonnegative JSON i64 request.
                      Source premise: min_age_seconds accepts i64, only negatives
                        are refused before Duration::seconds and DateTime minus.
                        Chrono0.4.45's public API documents both overflow panics;
                        this is a confirmed source/contract mismatch, with actual
                        HTTP transport/server impact still to qualify.
                      Trigger: caller .4.2 signoff and .4.3 confirmation committed;
                        preserve the caller repair's exact original body first,
                        then qualify/fix the separate bounded range path here.
                      Acceptance: matched public HTTP baseline for negative/zero/
                        normal/duration-overflow/date-overflow windows, exact
                        admission/effect/target outcomes and recovery. Use checked
                        constructors/subtraction without an arbitrary new retention
                        cap; preserve receipt and quarantine semantics, strict/
                        relevant PG/library/fmt/book/live sync and clean commit.
                      Verification: pending.
                      Commit: pending.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4.1`
                      Status: `done`
                      Work unit: REASONBRAID-DOC-0302.
                      Goal: qualify actual original public HTTP behavior for
                        negative/zero/normal and supported-large windows plus
                        duration-overflow/date-overflow/database-unsupported ones.
                        Include exact target/admission/effect/receipt and healthy
                        recovery readbacks; distinguish transport panic/error
                        from a controlled typed refusal, never accept any error
                        as reproduction. Verify public dependency/storage limits.
                      Scope: current Rust production/API docs remain unchanged;
                        freeze original519 inputs/20 archives and narrow temporary
                        controls, then ordinary matched native outcomes, full raw/
                        independent state/source/exit/native closure, public replay/
                        restoration and per-leaf checkpoint before .4.2.
                      Acceptance: reproducible exact original outcomes/readbacks,
                        immutable producer/public mechanics, falsified readers,
                        all original runtime inputs restored, book/live/canonical
                        sync, normal hooks/brief0/clean native boundary.
                      Prepared: original519 Git-exact/20 historical archives frozen;
                        temporary node_inbox registration + seven HTTP controls
                        sealed as candidate520. Narrow patch replays/reverses in a
                        same-project proof directory through six public Git ops0.
                        Original12 expected names retained; seven new cases carry
                        complete bounded before/after/recovery JSON. Public Chrono
                        0.4.45 duration/date and PostgreSQL16 date contracts reviewed.
                        ConnectionLease closes unconfirmed transaction connections
                        on unwind; no transaction-leak finding established.
                      Launch: native tool22690 pending; public RB_DEMO=0 node_inbox,
                        driver42892/runner42905, complete raw descriptors/
                        sampled native identities retained under
                        target/peer_prune_window_r0758/original/. Runtime/candidate/
                        observer pins frozen before launch. No outcome qualified yet.
                      Actual: tool22690 consumed101/public101/observer errorNone;
                        native19 reports16 passes/exact three desired failures,
                        all12 original names pass. Complete137509B raw and137844B
                        outer retained; public failed fixture run-kel08sp4 stopped.
                        First reader consumes1: actual date-overflow panic reports
                        node_admin.rs:1731:26 rather than a Chrono source frame.
                        Own this observer attribution defect here: preserve V1
                        producers/bank/refusal, prove old rejection/new exact-frame
                        acceptance, qualify separate observer bank. No runtime or
                        test-source change; original HTTP/state outcomes unchanged.
                      Verification: corrected reader0, native closure0, public
                        restoration0 and final join0. Exact V1 rejection/V2 caller
                        attribution acceptance reproduced; seven state predicates
                        unchanged and both readers pass all seven actual snapshots.
                        V1 reconstructed independently from tracked transformations.
                        Fifteen copied reader faults/six final faults refuse.
                        All443 observed identities absent, port59168 refuses61,
                        own process/known file visible; stopped fixture retained.
                        Six proof Git ops0 + two live inverse ops0; original519/
                        history20 exact, temporary module absent, crates/migrations
                        diff empty. Full raw once/outer pins exact. Cargo reports
                        compilation33m38s/native44.08s; whole-delay cause unqualified,
                        existing P2 .4.3.2.2.2.3.16 retains host-delay ownership.
                      - [x] REPRODUCE / ISSUE — public19 shows16 passes/exact three
                        failures; all12 prior names and seven actual states verified.
                      - [x] ROOT CAUSE — original unchecked duration/date operation
                        and unsupported PostgreSQL cutoff; exact case diagnostics
                        separate incomplete response from typed500 and healthy recovery.
                      - [x] FIX — close the measurement gap with archived public
                        controls/readers/replay; production repair remains R0758.
                      - [x] ADDRESSED — complete raw/source/exit/state/closure joins0;
                        observer before1/after0 and21 damaged-copy controls refuse.
                      - [x] NO REGRESSION — all12 old outcomes exact; every healthy
                        follow-up200; all original519/history20 restored, fmt0.
                      - [x] LOCKSTEP — canonical/index/map, book, three live ledgers,
                        task/index and bounded pointer aligned; macro statuses exact.
                      Publication containment: staged diff-check2 flags two
                        standard blank context-marker lines in the new archive.
                        Existing archives omit that optional marker on blank context.
                        Own normalization here: retain executed V1/native bank,
                        publish only the two-marker-normalized V2 with reversible
                        byte proof, six fresh public Git replay operations and
                        exact candidate520 payload. No native/source outcome change.
                        Published V2 removes only context marker spaces at lines
                        zero-based7/13; executed V1 inverse exact, six new Git ops0,
                        four copied archive faults refuse. Three separate banks
                        retained; final complete restored join0. Final book699/0,
                        spelling42/fmt/links/pages/runway0; map/paths/hooks follow.
                      Commit: REASONBRAID-DOC-0302; exact commit through Git.
                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4.2`
                      Status: `pending`
                      Work unit: REASONBRAID-REPAIR-0758.
                      Goal: checked duration/date/store representability without
                        an arbitrary business cap; controlled typed refusal for
                        unsupported nonnegative windows. Preserve caller lifetime,
                        target privacy, normal deletion/clocks/audits and existing
                        negative-window behavior. Correct public DTO rustdoc's
                        two/both-class counts and publish supported-window semantics.
                      Acceptance: matched controls/recovery and source-fault proof,
                        strict server all-target lint/library/fmt, appropriate
                        public PG checks and book/live/canonical sync; clean commit.
                      Verification: pending .4.1 original qualification.
                      Commit: pending.
                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4.3`
                      Status: `pending`
                      Goal: reconsume checked repair and run warranted adjacent
                        retention/authority regressions; refresh the complete
                        combined book/API reference with corrected rustdoc and
                        actual source/site/resource checks. Keep all scope limits.
                      Acceptance: actual required native/doc exits, full output/
                        input/closure evidence, current docs/reference and clean
                        per-leaf commit before prune-parent closure/adjudication.
                      Verification: pending .4.2 repair.
                      Commit: pending.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.5`
                      Status: `pending`
                      R0747 qualification/priority P1 immediate: adjudication live/fresh pass;
                        queued A200 after B retirement200 and earlier B finishes/commits
                        during held A effect. Own both exact archived failures; preserve
                        original42614B producer and promote only this verb’s controls.
                      Goal: repair confirmed attempt adjudication principal lifetime;
                        retain terminal verdict/quarantine/next-handshake contracts.
                      Acceptance: ordinary matched public/adjacent PG controls,
                        strict/library/fmt/book/live sync and one clean verb commit.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.7`
                  Status: `pending`
                  Priority: P1 after .20.6; distinct from self-profile .15.
                  Goal: qualify/repair administrative profile attestation and card
                    import foreign-caller liveness without changing origin consent.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.7.1`
                    Status: `pending`
                    Goal: immutable public live/fresh/queued/earlier caller baseline
                      for both effect kinds, actual target/origin/caller tenants,
                      profile versions/claim metadata/local role/grant/receipts.
                    Acceptance: trusted foreign issuer, actual waits/coupled records,
                      full source/raw/native/replay and exact falsifiers; card origin
                      is not presumed to be the acting principal's own tenant.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.7.2`
                    Status: `pending`
                    Goal: bounded attestation repair if confirmed; retain target
                      privacy, taxonomy/evidence/version/refusal/audit contracts.
                    Acceptance: ordinary matched profiles/admin PG controls, strict/
                      library/fmt/book/live sync and clean commit.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.7.3`
                    Status: `pending`
                    Goal: bounded import repair if confirmed with complete canonical
                      target/origin/principal scopes and existing validation precedence.
                    Acceptance: ordinary matched profiles/federation/issuance/admin
                      PG controls, strict/library/fmt/docs and clean commit.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.8`
                  Status: `pending`
                  Priority: P1 after .20.7; counterpart clock .11 remains separate.
                  Goal: qualify/repair proposer/acceptor/revoker principal lifetime
                    for the three federation-direction administrative effect kinds.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.8.1`
                    Status: `pending`
                    Goal: immutable public foreign-caller live/fresh/queued/earlier
                      baseline, each side's issuer/guard/direction/digest/cross-domain
                      receipt/effect separately observed; no effective agreement or
                      disclosure inferred merely from a pinned direction.
                    Acceptance: actual public premises/waits/committed snapshots,
                      full source/raw/native/replay and exact falsifiers.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.8.2`
                    Status: `pending`
                    Goal: repair demonstrated direction verbs in bounded child
                      leaves, declared before edits, preserving consent state-machine
                      precedence, bilateral requirements and counterpart time owner.
                    Acceptance: one matched ordinary PG/strict/library/fmt/docs
                      qualification and clean commit per demonstrated verb lane.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.8.2.1`
                      Status: `pending`
                      Goal: bounded direction-propose principal-lifetime repair only
                        where .20.8.1 public baseline confirms it, retaining the
                        verb's consent state-machine and cross-domain receipt.
                      Acceptance: ordinary matched federation/profile/authority
                        PG controls, strict/library/fmt/docs and clean verb commit.
                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.8.2.2`
                      Status: `pending`
                      Goal: bounded direction-accept principal-lifetime repair only
                        where .20.8.1 public baseline confirms it, retaining the
                        verb's consent state-machine and cross-domain receipt.
                      Acceptance: ordinary matched federation/profile/authority
                        PG controls, strict/library/fmt/docs and clean verb commit.
                    - ID: `PEER-COLLAB.4.3.2.2.2.3.20.8.2.3`
                      Status: `pending`
                      Goal: bounded direction-revoke principal-lifetime repair only
                        where .20.8.1 public baseline confirms it, retaining the
                        verb's consent state-machine and cross-domain receipt.
                      Acceptance: ordinary matched federation/profile/authority
                        PG controls, strict/library/fmt/docs and clean verb commit.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.9`
                  Status: `pending`
                  Priority: P1 after affected administrative writers, before live peer
                    use; census excludes direct callers from the17-kind population.
                  Goal: census remaining direct run_thread_command callers (normal,
                    delegated/MCP and synthetic node transitions separately) plus
                    adjacent non-effect authority paths; give each actual finding
                    bounded qualification/repair ownership, preserve replay semantics.
                  Acceptance: explicit source-derived population and exclusions,
                    public caller/action/identity contracts and concrete owners; no
                    service/helper-name closure promoted to blanket authorization.
                    Existing profile self-write .15, MCP proposal .17, hidden .10,
                    federation clock .11 and legacy open .14.5 remain their own owners.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.20.10`
                  Status: `done`
                  Priority: P1 immediately after .20.3 census, before .20.4 public
                    baseline and wider gate-label use; false authority evidence.
                  Goal: make API route admission classification depend on actual
                    scoped calls, not comment/string mentions of unused gate names.
                  - ID: `PEER-COLLAB.4.3.2.2.2.3.20.10.1`
                    Status: `done`
                    Goal: preserve named original red controls; repair the exact
                      comment-induced gate misclassification and census its own
                      sibling mention/namespace cases, retaining API-only closure.
                    Reproduce: actual named3ebf32f4 metrics/backups classify as pool
                      tenant-admin inspection; admit_own_tenant_admin uses ordinary
                      authorize_guarded and only negatively mentions the exception.
                      Minimal same executable calls plus negative comment changes
                      gate from pool authorize to stronger inspection. Tool scans
                      raw reached body substrings rather than actual call evidence.
                    Impact: published route gate labels can credit authority that
                      the route does not reach; current17-kind inventory uses only
                      route/handler rows and separately reviewed writer calls.
                    Acceptance: actual original public/ordinary red controls;
                      comment/string/non-call and actual positive scoped-call cases,
                      namespace/private-child/opaque-service contracts preserved,
                      truthful current metrics/backups labels, focused script/
                      self-controls/SCRIPT-CONTROLS0 and book/live/canonical sync.
                      Re-derive every affected maintained claim before closure;
                      no regex-label output treated as proof a gate is correct.
                    Active2026-10-06 / REASONBRAID-REPAIR-0740 after clean
                      305dbb509d578b4f520781634a58dfe2ad9ec59d/all hooks0/brief0/
                      native handoff OK. Own classifier and ordinary/self-controls,
                      literal/comment/non-call false credits, bounded namespace/
                      declared-child traversal and affected claim re-derivation.
                      Preserve original named source/output/red controls before
                      production tool edits; no Rust product or submodule change.
                    Original qualification: named305dbb50 census rc=0/140 rows;
                      metrics/backups falsely inspection with reaches5 each.
                      Ordinary32 controls consume1:20 failed assertions/one error
                      in new mention cases, all21 pre-existing controls pass.
                      Literal mod ghost causes an attempted nonexistent API child
                      load; own source-only route/module mentions and C/byte/raw
                      literal vocabulary in the shared token utility before edits.
                      Raw original5047B SHA427402f03b6bc5ff872dcf912874c3766c91c8d8e5c914d527b505114d8f044f
                      at target/peer_admission_mentions_original_producer.patch;
                      frozen11 named inputs/full raw in target/peer_admission_mentions_proof.json.
                    Draft regression owned before repair: whitespace call-prefix
                      regex treated a struct field's single colon as a namespace
                      separator, dropping genuine site_name calls from four site
                      routes. Full row review finds actual adapter_id/host/from/to
                      value calls;28 draft changed rows are withdrawn as signoff
                      evidence. Preserve draft bank/raw, add matched struct-field
                      positive and method/namespace negative controls, repair only
                      the single/double-colon distinction and re-derive all rows.
                    Related claim owned before correction: tracked Markdown
                      census635 files/13600472B finds the book blockers A1 restater
                      still infers "no broken caller" from own-tenant identity.
                      R0737 trusted foreign issuance disproves that premise. Keep
                      the deliberate own-tenant gate; withdraw only the unsupported
                      caller-compatibility claim and cross-link the measured scope.

                    Completed2026-10-06 / REASONBRAID-REPAIR-0740:
                      actual final36 ordinary controls pass; admission SELF18/18,
                      token SELF17 and token default0. Same named-source140 route
                      keys/73 declared mutations,24 changed rows (four gate labels
                      and20 closure-only); original ten producers/R0739 snapshot
                      unchanged. Four real site_name field calls restored after
                      draft36-control one-failure falsifier;28 draft deltas withdrawn.
                      Source/raw/replay custody target/peer_admission_mentions_proof.json;
                      tracked full140-row comparison admission_gate_census_305dbb50.json.
                      Eleven frozen explicit inputs are not a complete compiler/
                      transitive script corpus. Canonical answers and knowledge
                      lesson promoted; no Rust product/runtime safety change.
                    Final diff-check actual2 finds exactly two blank context spaces
                      in the new producer. Owned lossless published normalization before
                      mutation, following the R0725 adjudicated identical case: freeze
                      raw5047B unchanged, remove only two blank context spaces, repeat
                      six mechanical commands and exact forward/reverse source identity.
                      Original red assertions and producer payload cannot change.
                    - [x] ROOT CAUSE — original32 ordinary controls return rc=1:
                      20 failed assertions/subtests and one ghost-module error,
                      with all21 pre-existing controls passing. Published5045B
                      SHA951bccc824831b3d407accaa4d428886b13022628e6d0f242021b799cd8d9f95; normalized replay
                      again32/20/one-error/rc=1, six new mechanics0 and exact
                      forward/reverse sources; raw5047B remains unchanged. Negative gate
                      comment and original slices including following impl/test/
                      doc items reproduce false label/closure credits. The5047B
                      raw producer SHA427402f03b6bc5ff872dcf912874c3766c91c8d8e5c914d527b505114d8f044f
                      replays the same32/20/one-error outcome after six actual Git
                      apply/reverse/reapply commands rc=0 and exact source identity.
                    - [x] ADDRESSED — python3 -B scripts/project_env.py python3
                      -B -m unittest discover -s scripts/tests -p
                      test_recruitment_census.py rc=0,36 tests pass. Admission
                      --self-test rc=0,18/18; string-continuation --self-test rc=0,
                      17 pass. Actual call-shaped tokens/balanced function bodies
                      remove comments/literals/noncalls/following-item false credits;
                      real namespace/turbofish/struct-field positives retained.
                      Metrics/backups pool authorize, breakers inspection,
                      resource read identity only; unchanged route/verb sets.
                    - [x] NO REGRESSION — final staged python3 -B
                      scripts/check_script_controls.py rc=0,1 asked module
                      test_recruitment_census.py passes. Namespace/private-child/
                      opaque-service/fixture controls retained. Shared registry
                      SELF45/45 and --check rc=0:80 mutating routes all classified,
                      22 precise writers/9 identity-only/10 tables/residue0,
                      recorded baseline unchanged. Token default rc=0. Frozen
                      bank_2 eleven inputs, ten historical producers and R0739
                      snapshot byte-exact; full raw pinned before interpretation.
                    - [x] FIX / LOCKSTEP — build_book_pages.py generation/check
                      rc=0, mdbook build rc=0, renderer682 headings/0 missing,
                      book links/docpaths/ledger runway rc=0. Named-base635-file/
                      13600472B Markdown census89 hits/26 candidate files classified:
                      unchanged route/runbook contracts, historical measurements
                      retained, current book/knowledge/canonical guidance corrected.
                      A1 "no broken caller" restater withdrawn on existing trusted
                      foreign-issuance evidence, own-tenant metrics gate unchanged.
                      MEMORY.md, CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md,
                      docs/TASK_TREE.md and book/decision/artifact records sync;
                      permanent standing5279B SHA c5580beda67ebcc98ab3a7a8881d411afa03447099a5378aa620a94b954dd9ae
                      exact,16 raw rows and G6/G7/G8 unchanged. No current runtime
                      guard-retention, sibling or settlement qualification claimed.




              - ID: `PEER-COLLAB.4.3.2.2.2.3.22`
                Status: `pending`
                Priority: P2 after P1 privileged/profile/MCP retirement repairs,
                  before remaining P2 native-diagnostic lanes; no dirty pivot.
                Goal: make book-generation command selection explicit before writes.
                Owned2026-10-06 during .20.1 tooling preparation: invoking the
                  undocumented --help option of scripts/build_book_pages.py prints
                  wrote for both derived pages because main falls through every
                  unrecognized argument to the default write branch. Those two
                  regenerated pages remained byte-identical/no Git modification.
                  This was an operator invocation mistake and exposes a latent
                  CLI hazard: a misspelled read-only selector can trigger writes.
                  Root cause verified in main(argv), not inferred from a diff.
                Reproduce in isolated project-local fixture: --help and a misspelled
                  --check must leave all fixture bytes unchanged; unknown/conflicting
                  selectors must refuse, and the four documented modes must keep
                  their contracts. No broad script-family claim or census yet.
                - ID: `PEER-COLLAB.4.3.2.2.2.3.22.1`
                  Status: `pending`
                  Goal: qualify exact original CLI behavior, add nonmutating help
                    and closed argument validation, preserve write/check/self-test/
                    renderer modes, ordinary script controls and book/live sync.
                  Acceptance: original red controls, isolated whole-file no-write
                    checks and all supported modes, SCRIPT-CONTROLS rc=0, durable
                    ownership/provenance and clean per-leaf commit.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.17`
                Status: `pending`
                Priority: P1, after profile .3.15 and before hidden .3.10/live use.
                Goal: qualify and repair retired-role identity writes through MCP
                  and policy-proposal admission. Source-only, runtime unqualified:
                  mcp_write::gate checks recorded tenant/quota but not retirement;
                  propose_policy_change then calls lifecycle::register_proposal,
                  which checks policy/thread and writes without the principal or
                  a retained tenant guard. HTTP has an earlier retirement middleware
                  but no handler-level check after waits. The new recruitment core
                  recheck protects join_call; it does not establish this other path.
                Reproduction/impact: valid qualified public MCP proposal from a
                  role after completed retirement, plus actual proposal INSERT wait
                  followed by public retirement; inspect proposal rows, retirement,
                  waits and admitted-attempt quota records. HTTP equivalent, live/
                  writer-first/unenrolled/non-role/malformed/policy/thread/tenant
                  and existing qualified-write controls. No post-retirement proposal
                  effect or network reachability claimed from source review alone.
                Acceptance: immutable public-seam/available MCP transport baseline;
                  if confirmed principal-aware connection-bound proposal core with
                  declared tenant coordination before domain locks and fresh retired
                  refusal. Preserve quota's separately committed admitted-attempt
                  semantics/error families, no widened grant path. Audit adjacent
                  qualified identity-only write paths within bounded follow-ups;
                  actual PG/strict lint/library/book/live docs and clean commit.
                  Current recruitment repair remains active; no dirty pivot.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.15`
                Status: `pending`
                Priority: P1, after .3.14 and before hidden .3.10/live peer use.
                Goal: qualify and repair profile self-write retirement ordering.
                  Source-only, runtime unqualified: put_profile deliberately uses
                  db::begin without a tenant guard, citing identity-only admission.
                  The HTTP retirement middleware executes before that handler and
                  its row/write waits. A concurrent retirement therefore has no
                  common guard with this identity write. Its comment also falsely
                  claims a transaction-wide snapshot under READ COMMITTED.
                Reproduction/impact: actual public self-profile PUT held after
                  the identity read at its version INSERT/anchor lock; public
                  role retirement, witnessed backend waits/completion and profile
                  version/anchor/retirement effects. Writer-first/live/non-self/
                  malformed/lineage/parallel-write and origin-bound controls.
                  No completed-retirement write effect claimed from source review.
                Acceptance: owned immutable public baseline; if confirmed declared
                  tenant coordination before profile locks, fresh borrowed identity/
                  retirement check, preserve content-addressed versions/error
                  precedence. Actual adjacent PG/strict lint/library/book/live docs,
                  correct snapshot comment, clean per-leaf commit. Current complete
                  recruitment repair stays active; no dirty task-tree pivot.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.14`
                Status: `active`
                Priority: P1, after complete close/response .3.9.2.2 and before
                  hidden-target .3.10/live peer use; no dirty tree pivot.
                Goal: qualify/repair open-call authority coordination and current
                  directory-consent time after waits. Source-only, runtime
                  unqualified: api open_call admits ThreadInvite through a separate
                  committed authorize_guarded transaction, then pool-reads thread/
                  initiating-grant audience and begins its serialized call/offers
                  transaction. Its authority guard is not retained through those
                  writes. offer_to_subscribers bilateral directory expiry uses
                  cached BEGIN now() after the per-tenant opens advisory wait.
                Reproduction/impact: public legitimate open, actual witnessed
                  post-admission/pre-INSERT fixture wait then public grant/boundary
                  revocation; inspect writer completion/admission/call/offers. For
                  time, hold exact serialize_opens lock, observe actual BEGIN/wait,
                  finite counterpart expiry between BEGIN and release, inspect
                  offers only after database clock passes expiry. Live/writer-first/
                  already-expired/local/cap/refusal/audience controls. No actual
                  authorization/disclosure/advertisement effect claimed from source.
                Acceptance: immutable actual baselines; if confirmed canonical
                  complete guard-before-advisory/domain ordering, connection-bound
                  admission/thread/audience and atomic call/offer writes, fresh
                  directory time. Explicit bounded network fan-out scope design
                  within eight guards; preserve audience/caps/storm refusal
                  records/error precedence. Split safe children if needed, actual
                  profiles/federation/ordering controls, strict server/library,
                  fmt/book/decision/live docs and clean per-leaf commits.

                Children: `.14.1`, `.14.2`, `.14.3`, `.14.4`; immutable baselines before repair, then independently qualify initiator-cap scope.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.14.1`
                  Status: `done` — REPAIR-0725.
                  Goal: qualify public open admission versus grant/boundary
                    revocation on unchanged production R0724. Temporary ordinary
                    profiles controls use a test-owned recruitment_calls INSERT
                    trigger/advisory holder after public admission. Observe actual
                    PostgreSQL blocker/backend BEGIN/query, committed admission and
                    zero call/offers while held, then public own-tenant revocation.
                    Release and consume all HTTP/fixture jobs before desired-order
                    assertions; read source status, epoch/effect, call/offers.
                  Owned surfaces before mutation: temporary profiles.rs module
                    declaration and tests/support/recruitment_open_baseline.rs,
                    same-volume target/peer_recruitment_open_admission_* evidence;
                    immutable tracked patch/producer README, canonical decision,
                    book/live docs/memory/frontier/map. No production source change.
                    Build server/client before fixture locks; no timing-only order
                    inference. Writer-first grant/boundary and live positive controls
                    distinguish missing coordination from refusal regressions.
                  Acceptance: freeze compiler/runtime inputs before invocation,
                    actual PG desired baseline (no offline skip), exact grant and
                    parent boundary effects/admissions/call/offers, all jobs consumed
                    and native cluster absence. Restore temporary sources byte-exact;
                    immutable producer apply/hash checks reproduce frozen inputs.
                    Reuse qualified unchanged product lint/library explicitly, run
                    focused doc/book gates and commit before .14.2. Root cause,
                    addressed producer preservation, no regression and lockstep
                    clauses recorded before closure; runtime outcomes not guessed.

                  Intermediate progress2026-10-05: five temporary public controls (grant/boundary
                    open-first desired order, both writer-first, live); production
                    unchanged. Actual PG profiles job39189 running, workspace
                    run-w5u8e_qh/57012, PostgreSQL94953/command94970; frozen370
                    inputs exact. Fmt81155 consumed0. Immutable producer12333B
                    reverse check0/public forward check/apply0 and both reconstructed
                    sources match frozen hashes; unique local copy removed. Native
                    exact profiles rustc95183 S/03m23/CPU9.80s; no root attribution.
                    Preserve source bank until result consumed; no outcome claimed.

                  - [x] ROOT CAUSE (WHY + WHERE): actual public grant/boundary
                    writers complete200 while earlier open INSERT held; source
                    revoked/epoch0→1/applied effect and invitation allowed1 already
                    committed, domain0. Release returns200/call1/local offer1.
                    authorize_guarded ends before separate open transaction; source
                    writers retain their exclusive tenant guard. No foreign offer
                    or hypothetical unauthorized-overlap claim from local control.
                  - [x] ADDRESSED / FIX (measurement): exact immutable baseline,
                    complete logs copied/verified before parse, producer preserved;
                    product defect remains owned P1 .14.3 after directory .14.2.
                    All370 baseline inputs match; all369 original inputs restored,
                    temporary module removed; producer12333B forward apply/check/
                    reverse0 and both reconstructed hashes exact. No failing
                    desired assertion left in the ordinary suite.
                  - [x] NO REGRESSION: actual RB_DEMO=0 python3 -B scripts/project_env.py
                    python3 -B scripts/run_pg_tests.py profiles, job39189 consumed101,
                    127pass/exactly2 desired-order failures/0ignored/0filtered,
                    78.39s after14m01 build. All124 existing plus writer-first2/live1
                    pass. Reuse exact-restored R0724 python3 -B scripts/project_env.py
                    cargo clippy --locked -p reasonbraid-server --all-targets --
                    -D warnings consumed0, native library293pass/four declared
                    default ignores; no persistent Rust/wire/schema change.
                    Receipt stopped/command101; evidence cluster retained at
                    target/pg-tests/run-w5u8e_qh, native PG94953 absent/57012 refused61.
                  - [x] LOCKSTEP: actual baseline/remaining repair in book,
                    canonical decision/index, producer README, current live docs/
                    memory/frontier/map; standing16 raw rows/G6/G7/G8 unchanged.
                    Outer relay buffering understood through published command log;
                    native snapshots no full-span/root attribution. Focused final
                    fmt/book/pages/links/docpaths/runway and hooks before commit.
                  Final doc controls: restored fmt0/book0/links0/docpaths0;
                    BOOK-PAGES requests derived book-index regeneration. LEDGER-
                    RUNWAY reports DEV_NOTES headroom765B versus p90entry1714B.
                    Own normal public dev-notes rotation before mutation, exact
                    retired/kept bodies and predecessor identity proof, unchanged
                    76000B cap; regenerate pages/render/recheck before commit.
                  Final doc integration: public dev-notes rotation31 consumed0,
                    retires17/keeps43,75235→58860B at unchanged76000B threshold.
                    Every retired body equals HEAD, all kept bodies equal pre-copy,
                    all59 historical bodies exact and full pre-file reconstructs.
                    Derived book-index regenerated; final checks follow before commit.
                  Commit attempt44530 stopped/consumed143 before a commit after
                    final-check handling error: an assertion compared current book
                    docs to the original broader bank and diff-check found two
                    whitespace-only patch context lines. HEAD remains R0724.
                    Own correction before mutation: distinguish exact executable
                    pins from legitimate post-restoration book/index updates;
                    normalize only blank patch context lines, public apply/reverse/
                    hash-reconstruct again. Original raw producer remains saved;
                    no runtime rerun or source drift implied. Exact owned commit
                    group terminated/absent; qualify all final checks before retry.
                  Corrected final scope: full369 bank matched at restoration;
                    only deliberate non-embedded recruitment/book-index updates
                    differ after doc closure, all324 R0724 qualified compiler pins
                    remain exact. Raw producer12333B saved; published12331B removes
                    only two blank context spaces, forward/check/apply/reverse0 and
                    both reconstructed sources exact, unique copy removed. Commit
                    stop handling saved; consume all final checks before next launch.
                  Evidence: target/peer_recruitment_open_admission_proof.json,
                    saved logs/archive/absence/producer checks named therein.
                  promotion: docs/decisions/2026-10-05_open-can-commit-after-its-invitation-source-is-revoked.md.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.14.2`
                  Status: `done`
                  Goal: qualify unchanged public network-open directory consent
                    after serialize_opens/offer INSERT waits. Actual bilateral
                    finite public proposals, own-tenant and counterpart expiry
                    after observed BEGIN, database-clock proof before release;
                    local/remote public direction revoke while offer INSERT held.
                    Live, already-expired, local and writer-first controls. Preserve
                    immutable actual inputs, consumed effects/jobs/cluster shutdown;
                    restore ordinary sources and commit producer/book records.
                  Acceptance: separate clock and revocation observations, no cached
                    BEGIN-time or admission-held guarantee inferred from source;
                    frozen baseline and producer reconstruction, source restoration,
                    scoped qualified checks/doc lockstep and clean per-leaf commit.

                  Children: `.14.2.1`, `.14.2.2`; separate immutable clock/order baselines.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.14.2.1`
                    Status: `done`
                    Goal: qualify network-open directory expiry after the exact
                      serialize_opens advisory wait on unchanged R0725 production.
                      Public finite bilateral directory proposals/acceptances,
                      matching local/foreign subscribers, client/server ready before
                      fixture holds; actual blocker/backend/query/BEGIN observations.
                      Move one finite expiry past BEGIN while held using a named
                      clock-only SQL fixture, database-clock proof before release.
                    Owned before mutation: temporary profiles.rs declaration and
                      support/recruitment_open_clock_baseline.rs, same-volume
                      target/peer_recruitment_open_clock_* banks/logs/receipts;
                      tracked immutable producer/README, canonical/book/live docs/
                      pointer/frontier/map. No production source or wire change.
                      Copy the exact published source's two-key advisory SQL/class
                      into the private fixture; frozen inputs plus actual blocker
                      witness prevent an unrelated lock from qualifying the wait.
                    Acceptance: both local/remote expiry after witnessed BEGIN,
                      local offer remains while expired foreign offer is absent;
                      finite live, both already-expired and tenant-scope controls.
                      Consume full actual PG before classification, archive full
                      logs before parsing, restore temporary sources byte-exact,
                      public producer reconstruction/reverse checks. Reuse exact
                      unchanged compiler/library/lint qualification, final focused
                      fmt/book/doc gates and clean per-leaf commit before .14.2.2.
                      Root cause, addressed measurement, no regression and lockstep
                      clauses distinguish qualified gap from pending .14.3 repair.

                    Work unit: REASONBRAID-REPAIR-0726; actual130-test immutable
                      baseline on R0725, production unchanged.
                    - [x] ROOT CAUSE / WHY + WHERE: actual blocker50310/open50595
                      and blocker50807/open51125 witness serialize_opens SQL/BEGIN;
                      either controlled finite expiry is after BEGIN, database
                      clock passes it before release, yet open200 commits local1/
                      foreign1. offer_to_subscribers uses cached now() from the
                      transaction before the wait. Recruitment:false public finite
                      proposal/accept pairs isolate advertisement from join/import.
                    - [x] ADDRESSED / FIX (measurement): complete raw logs archived
                      and byte/hash verified before parsing;370 frozen actual pins
                      match. Restore all369 original pins, remove temporary module;
                      preserve exact tracked producer. Public Git forward/check/
                      apply/reverse0, reconstructed sources hash/bytes exact and
                      unique copy removed. Published13088B versus raw13090B differs
                      only in two blank context spaces. Product fix remains P1
                      .14.3, after public direction-order baseline .14.2.2.
                    - [x] NO REGRESSION: actual RB_DEMO=0 python3 -B scripts/project_env.py
                      python3 -B scripts/run_pg_tests.py profiles, job66278 consumed101;
                      128pass/exactly2 desired-clock failures/0ignored/0filtered,
                      77.81s after22m59s build. All124 existing plus finite-live1/
                      already-expired2/tenant-scope1 positives pass. Reuse unchanged
                      qualified R0724 post-fixture324-input bank and python3 -B
                      scripts/project_env.py cargo clippy --locked -p reasonbraid-server
                      --all-targets -- -D warnings, job32621 consumed0/39m12s;
                      native library293pass/four declared default ignores. No final
                      persistent Rust/migration/wire or ordinary assertion change.
                    - [x] LOCKSTEP: new canonical decision/index, producer README,
                      book qualification/examples, live ledgers/memory/frontier/map;
                      standing16 raw rows/categories/G6/G7/G8 unchanged. All final
                      fmt/book/pages/links/docpaths/runway/diff checks before commit.
                      Cap scope source concern owned/scheduled P1 .14.4 separately;
                      supported reachability/actual escape unqualified, no pivot.
                    Evidence teardown: receipt stopped/command101; retain cluster
                      target/pg-tests/run-4ss3xh_8. Independent native inventory
                      exact PG60572/cargo60821/compiler61638 absent,58580 refused61.
                      Compiler point samples only; no whole-span attribution.
                      Optional sample14804 consumed0 after bounded12s timeout in
                      symbol processing, no report; child killed/reaped and native
                      sample/atos inventory empty. Existing P2 .16 owns repeated
                      diagnostic limitation; no source/security/cache mutation.
                    Verification bookkeeping: first restoration check selected
                      superseded R0724 final_rust_inputs, whose routing.rs predates
                      the already-qualified four-line fixture correction. All369
                      originals restored; correct fixture_integration.rust_inputs
                      bank324 exact, dependent native action withheld until pass.
                      Post-doc broad-bank delta is the intentionally updated
                      non-embedded recruitment chapter; executable pins
                      remain exact. No source drift or PG rerun implied.
                    Evidence: target/peer_recruitment_open_clock_proof.json,
                      complete saved logs/archive/absence and producer checks.
                    promotion: docs/decisions/2026-10-05_network-open-can-use-expired-directory-consent.md.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.14.2.2`
                    Status: `done`
                    Goal: qualify public direction revocation after a foreign
                      subscriber is selected but before its offer INSERT commits.
                      A foreign-role-only trigger witnesses the actual selected
                      foreign row after directory predicate evaluation, not an
                      earlier arbitrary local offer. Both public direction writers,
                      actual backend/blocker graph, source/effect/admission rows;
                      writer-first and live controls preserve local offers.
                    Acceptance: immutable actual profiles baseline, all source/
                      fixture/HTTP jobs consumed before desired assertions, source
                      restored/public producer verified and stopped native evidence;
                      book/canonical/live lockstep and clean commit before .14.3.

                    Owned before mutation2026-10-05: temporary profiles.rs
                      declaration/support/recruitment_open_direction_baseline.rs;
                      original/frozen inputs and all logs/receipts/producer identity
                      under target/peer_recruitment_open_direction_*; tracked
                      producer/README, canonical/book/live docs/pointer/frontier/map.
                      Trigger checks NEW.role_id against the actual typed foreign
                      role only; exact own fixture advisory key70021422, no
                      production pause hook or role-order assumption. Client/server
                      ready before holds; fixture/HTTP/trigger cleanup consumed
                      before desired assertions. Direction revocation does not
                      bump epochs; observe equality rather than invent a bump.
                      Freeze actual executable/document input bank after review/fmt
                      and before PG; save complete raw logs before parsing.
                    Reviewed/formatted five controls: two open-first public
                      writers, two writer-first, one live. Support rustfmt0 and
                      workspace fmt61654 consumed0; actual370 pins frozen before
                      native full profiles. No outcome classification yet.
                    Running job43901, cluster target/pg-tests/run-z7gf8m7t,
                      PG73168/cargo73183/compiler73210 at observed point,60970.
                      Producer17031B (raw17033B; two blank context spaces only)
                      public forward/check/apply/reverse0; both reconstructed
                      sources match frozen370 and unique copy removed before
                      outcome. All370 inputs still match; no classification.
                    Producer defect found/owned: first job43901 consumed101
                      before any tests, E0425 at two non-exported RoleId uses.
                      Complete outer2069B/command1808B saved/hash verified before
                      classification, all370 pins exact. Native PG73168/cargo73183/
                      compiler73210 absent,60970 refused61; retain stopped cluster
                      target/pg-tests/run-z7gf8m7t as directly cited compile evidence.
                      Actual lib.rs/id.rs export AgentRoleId; correct only the
                      typed alias/comment, refreeze second attempt and reconstruct
                      producer before full retry. No direction-order outcome yet.
                      Evidence: target/peer_recruitment_open_direction_compile_failed_1_proof.json.
                    Second attempt: verified exported AgentRoleId at lib.rs/id.rs;
                      only two typed uses/one comment corrected. Fmt91360 consumed0,
                      actual370 refrozen; producer17046B/raw17048B public forward/
                      apply/reverse0, reconstructed sources exact/copy removed.
                      Full native profiles job29836 running, result pending.

                    Work unit: REASONBRAID-REPAIR-0727; actual129-test immutable
                      baseline on R0726, production unchanged.
                    - [x] ROOT CAUSE / WHY + WHERE: actual foreign-only offer
                      blockers71188/open71210 BEGIN10:24:40.297496 and71235/open71287
                      BEGIN10:24:41.398443 UTC witness selection after bilateral
                      directory predicate. Either public direction writer200/
                      revoked1 finishes with revoked source/coupled allowed admin
                      admission/applied effect while invitation allowed1/domain0.
                      Release commits call1/local1/selected foreign1. Open's
                      separate call/offers transaction retains neither tenant guard;
                      own-tenant public writers therefore do not wait. Both epochs0
                      remain unchanged and all finite expiries still live.
                    - [x] ADDRESSED / FIX (measurement): full raw outer36295B/
                      command36034B copied/hash verified before parsing; all370
                      actual pins exact. Original369 restored/module removed;
                      tracked producer17046B/raw17048B differs only by two blank
                      context spaces. Public forward/check/apply/reverse0 and both
                      reconstructed source hashes/bytes exact, unique copy removed.
                      Initial producer alias defect logged/verified/corrected before
                      the qualified second freeze/run; no failing ordinary tests.
                      Complete production guard/time repair remains P1 .14.3.
                    - [x] NO REGRESSION: actual RB_DEMO=0 python3 -B scripts/project_env.py
                      python3 -B scripts/run_pg_tests.py profiles, job29836 consumed101;
                      127pass/exact2 desired-wait failures/0ignored/0filtered,
                      118.92s after36.07s build. All124 existing plus both writer-first
                      local-only and live selected-foreign positives pass. Correct
                      qualified R0724 fixture_integration.rust_inputs bank324 exact;
                      reuse python3 -B scripts/project_env.py cargo clippy --locked
                      -p reasonbraid-server --all-targets -- -D warnings, job32621
                      consumed0/39m12s and native library293pass/four declared default
                      ignores. Final persistent executable/migration/wire unchanged.
                    - [x] LOCKSTEP: new canonical/index, producer README, book
                      qualification/order examples, live ledgers/memory/frontier/map;
                      standing16 raw rows/categories/G6/G7/G8 unchanged. Final
                      focused fmt/book/pages/links/docpaths/runway/diff required
                      before commit; .14.3 starts only after clean checkpoint.
                    Final runway gate requires LIVE_STATUS rotation. This leaf
                      owns pre-rotation full snapshot, published --ledger live-status
                      --apply with this leaf owner, lossless historical body/chain
                      reconstruction and exact standing-table verification. No
                      threshold increase; all focused gates consumed before commit.
                    Rotation35 public apply84197 consumed0:54952B→46505B,
                      76records/68kept/8retired. Every kept body exact, every
                      retired body/prior footer exact in Git R0726, full54952B
                      reconstruction exact; standing16 rows unchanged. Threshold
                      55000 unchanged/headroom8495B/derived target8050B. Proof:
                      target/peer_recruitment_open_direction_live_rotation_1.json.
                    Final fmt86906/book/pages1121 consumed0; final links/
                      docpaths/runway50343/diff0 after rotation/doc closure. Sole
                      broad369 delta is owned recruitment chapter; correct324
                      compiler pins exact and all16 standing rows unchanged.
                      Published Knowledge Map path/generation0; hook regenerates
                      after new record staging. No runtime job remains.
                    After final book prose polish: book0/pages55269 consumed0,
                      links/docpaths/diff0 and runway39672 consumed0; all seven
                      focused checks green, final owned book pin and correct324
                      compiler bank reverified before staging.
                    Native evidence: stopped/command101, retain actual cluster
                      target/pg-tests/run-el_z1_mz. Exact PG14582/cargo14607/profiles20772
                      absent,61372 refused61. First compile-only stopped cluster
                      target/pg-tests/run-z7gf8m7t retained with full raw proof/no test
                      qualification. Both jobs consumed before source restoration.
                      Optional sampler13746 consumed0: collection complete/symbol
                      processing exceeds12s, group77301 killed/reaped/no report;
                      native sample/atos inventory empty. Process points only,
                      no whole-span attribution; repeated diagnostic limit P2 .16.
                    Further source obligation owned/scheduled P1 .14.3 above:
                      cross-tenant role subject retirement routing/fresh recheck;
                      actual reachability/race unqualified. Cap scope remains .14.4.
                    Evidence: target/peer_recruitment_open_direction_proof.json,
                      both complete archives/stopped receipts/absence and producer
                      reconstruction checks named therein.
                    promotion: docs/decisions/2026-10-05_selected-foreign-offer-can-commit-after-directory-revocation.md.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.14.3`
                  Status: `done`
                  Goal: repair confirmed open admission/directory findings with
                    complete canonical bounded tenant guards before advisory/domain
                    reads and effects, borrowed fresh admission/thread/audience,
                    post-wait directory time and atomic call/offers. Derive scope
                    routing/recheck before mutation; explicit eight-scope fan-out
                    refusal and uncovered-binding retry must not drop recipients,
                    upgrade guards, widen audience or retry uncertain commits.
                  Acceptance: ordinary green public writer/clock/scope/cap/refusal/
                    audience/storage controls plus adjacent profiles/federation/
                    ordering suites, strict server/library/fmt, book/canonical/live
                    lockstep, consumed native evidence and clean per-leaf commit.
                  Source obligation2026-10-05, owned before implementation: open
                    has only early refuse_retired_principal middleware; authorize_in_tx
                    does not recheck retirement. Public create_grant does not bind
                    subject identity tenant. Role retirement revokes grants only
                    in the retiring role's tenant, so a role routed from B using
                    an A grant needs its identity scope as well as call/fan-out
                    scopes. Actual trusted-service reachability/retirement orders qualified
                    by .14.3.1; complete integration remains .14.3.2.
                    Reproduce with published grant service and real A thread,
                    public B retirement ordered before/after a held actual open;
                    inspect A grant, retirement/admissions/domain and actual wait
                    graph. Derive/recheck minimal principal tenant route, keep
                    complete sorted guards and freshly refuse retirement, or prove
                    an authoritative unsupported-interface restriction. No broad
                    middleware/authority rewrite; include same-tenant positives
                    and storage rollback, no silent guard upgrade or retry.

                  Children: `.14.3.1`, `.14.3.2`; qualify principal routing before
                    final complete integration, commit each leaf with restored/green
                    sources and native handoff before moving on.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.14.3.1`
                    Status: `done`
                    Priority: P1, before complete integration .14.3.2.
                    Goal: qualify cross-tenant role invitation and retirement
                      through the published trusted Rust create_grant service;
                      ordinary public HTTP enrollment makes identities locally.
                      No claim an untrusted HTTP caller can issue such a grant.
                      Enroll real A thread/local subscriber and B role/administrator;
                      create a finite A ThreadInvite grant for B role under real
                      own-tenant A boundary/issuer, using public service rather
                      than policy SQL. Live HTTP open proves selected A source.
                    Reproduction: earlier admitted A open held at actual call
                      INSERT versus public B retirement; also queue A open after
                      its middleware at canonical A guard before retiring B.
                      A is the first sorted complete tenant key, explicitly checked
                      before holds, so queued control really orders B retirement
                      before future complete-guard reads. Fresh ordinary writer-first
                      refusal and live cross-role positives. Observe actual PG
                      query/blocker/BEGIN, A/B grant status, principal retirement,
                      epochs, invitation sources, coupled admin effects/domain rows.
                    Impact: A grant survives own-tenant B retirement; early
                      middleware alone may admit a later effect under it. Actual
                      trusted-service reachability and both orders qualified below.
                    Acceptance: reviewed immutable full actual profiles baseline,
                      bounded observation/HTTP waits, all holders/jobs/fixture
                      cleanup before desired assertions; archive full raw logs
                      before interpretation, restore exact source/preserve verified
                      public producer/native stopped evidence. Reuse unchanged
                      qualified compiler/library bank and focused fmt/book/docs,
                      canonical/live lockstep, clean per-leaf commit before .14.3.2.
                    Owned before mutation2026-10-05: temporary profiles declaration
                      and support/recruitment_open_role_retirement_baseline.rs;
                      original/frozen inputs/logs/receipts/producer/diagnostics under
                      target/peer_recruitment_open_role_retirement_*; tracked
                      producer/README, canonical/book/live ledgers/task/pointer/map.
                      Exported core AgentRoleId/AuthorityGrant and server root
                      create_grant signatures verified; no private grant insertion.
                      No production change or grant policy widening in this leaf.

                    Work unit: REASONBRAID-REPAIR-0728. Actual128 controls126pass/
                      exactly2 desired retirement failures/0ignored/0filtered/87.97s,
                      build16m39s. Live/fresh403 positives/all124 existing pass.
                    - [x] CAUSE: public trusted create_grant accepts A source for
                      real B role; retirement under B Exclusive revokes B only.
                      Open early middleware/no final B guard/retirement recheck,
                      authorize_in_tx does not test retirement. Earlier open41072
                      at INSERT behind41076, queued41186 at A guard behind41187;
                      B writer200 completes/Ok(None) wait, B epoch+1/applied admin,
                      sourceA active/epoch0; release200/call1/local offer1.
                    - [x] ADDRESSED (baseline): immutable full native profiles
                      job24280 consumed101, exact two desired failures/four controls;
                      raw outer33233B/command32972B archived before interpretation.
                      All370 actual pins match; original369 restored/temp absent.
                      Producer20057B/raw20059B only2 blank context normalization,
                      public check/apply/reverse0/reconstructed source pins exact;
                      unique local copy removed. No untrusted HTTP issuance claim.
                    - [x] NO REGRESSION: all124 existing and2 positives pass;
                      qualified fixture_integration.rust_inputs bank324 exact.
                      Reuse python3 -B scripts/project_env.py cargo clippy --locked
                      -p reasonbraid-server --all-targets -- -D warnings, job32621
                      consumed0/39m12s and native library293/four default ignores.
                      No persistent Rust/migration/wire or ordinary-suite change.
                    - [x] LOCKSTEP: canonical/index, sixth producer/README, book
                      trusted-service/order examples, live ledgers/pointer/frontier/
                      map; standing14 areas/16 raw rows and G6/G7/G8 unchanged.
                      Focused fmt/book/pages/links/docpaths/runway/diff required
                      before commit; complete .14.3.2 pending until clean checkpoint.
                    Native stopped/command101 evidence directly protected:
                      target/pg-tests/run-sy62di6o. Exact PG25465/cargo25744/
                      compiler26733/profiles12772 absent,62868 refuses61. Optional
                      sample72447 consumed0, collection completed/symbols12s timeout,
                      sampler14888 killed/reaped/no report/no sample/atos residue.
                      Native70-row lsof/process points have no whole-span cause;
                      P2 .16 owns. Source-only close-principal concern P1 .3.18
                      scheduled after .14/.14.4 before profile .15; no pivot now.
                    Derived book-index.md also owned before regeneration: first
                      pages check4935 consumed1 reports only out-of-date index
                      after new chapter headings/terms. Preserve full log, run
                      published page generator, recheck/render before qualification.
                    This leaf also owns any required lossless live-ledger rotation:
                      full before snapshot, public per-ledger --apply with this
                      leaf owner, Git body/chain/full reconstruction, unchanged
                      standing rows/thresholds; verify before dependent commit.
                    Final focused gates all0: fmt22347, book2, pages2232 after
                      consumed generator58906, links2/docpaths2, runway67855 and
                      diff1. No ledger rotation needed. Broad369 delta exactly
                      owned recruitment/book-index pages; qualified324 unchanged,
                      standing16 rows/prior5 producers exact. Public Knowledge Map
                      path normalized root-relative and generation26920 consumed0;
                      hook includes staged new record. No pending native runtime.
                    promotion: docs/decisions/2026-10-05_open-can-commit-after-its-foreign-role-is-retired.md.
                    evidence: target/peer_recruitment_open_role_retirement_proof.json.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.14.3.2`
                    Status: `done`
                    Priority: P1, after qualified principal-routing .14.3.1.
                    Goal: complete parent .14.3 integration for admission/directory
                      guards, fresh time and principal retirement. Derive routing
                      ID-only discovery/recheck, complete sorted strongest bounded
                      tenant set before advisory/domain locks, borrowed connection
                      for thread RLS projection/own initiating grant/audience and
                      fresh authority/retirement/admission/effects. Preserve caps,
                      explicit scope refusal and binding retry, local subscriber
                      behavior, atomic storage rollback and commit uncertainty.
                    Acceptance: ordinary green controls from all qualified open
                      baselines plus scope8/9/dedup/large-local/changed routing/
                      audience/cap/refusal/storage/queued time and retirement cases;
                      adjacent PG suites, strict server all-target lint/library/fmt,
                      public interface/census adjudication and book/canonical/live
                      sync. No silent recipient truncation, foreign policy decoded
                      without its guard, upgrades, auto retry or source/cap widening.
                      Complete native results/teardown and clean per-leaf commit.

                    Children: `.14.3.2.1` planned coordination contract, then
                      `.14.3.2.2` complete production integration/qualification.
                      Design before code; no partial production repair commit.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.14.3.2.1`
                      Status: `done`
                      Goal: derive complete open scopes and guarded routing/time/
                        admission/refusal/rollback contracts from four qualified
                        baselines and actual current public interfaces. Persist the
                        chosen contract before implementation so recovery cannot
                        replace it with guessed scope or timestamp semantics.
                      Acceptance: explicit minimal ID routes/current potential
                        directory partner discovery protected in A, final complete
                        sorted strongest guards/recheck, shared total deadline,
                        fresh principal/admission/thread/audience/directory policy,
                        authorized8/9 scope refusal and uncovered-route retry;
                        preserve grant compatibility, caps/refusal records/local
                        offers and uncertainty. Meaningful ordinary-control matrix,
                        book planned-vs-current distinction/canonical/live/pointer/
                        map, focused doc gates/unchanged qualified324 and clean
                        per-leaf commit before .14.3.2.2. No production/code change.
                      Owned before mutation2026-10-05 after clean R0728/native
                        handoff70173 consumed0: this task/index/pointer, new planned
                        open-coordination decision/index/book/derived pages/live
                        ledgers/map and target/peer_recruitment_open_design_*.
                        Public transaction/rls/authority/recruitment interfaces
                        reviewed; current production remains R0724/R0721 sources.

                      Work unit: REASONBRAID-REPAIR-0729; chosen design only.
                      - [x] CAUSE/requirements: four immutable actual baselines
                        isolate admission, directory clock/writer and principal
                        retirement. Current interfaces/ROADMAP4/6.6/10.5/10.7,
                        ADR015/corrected026 and canonical guard owner reviewed.
                      - [x] ADDRESSED (design): guarded A local current-directory
                        ID discovery, then complete sorted Shared target/principal/
                        partner set/recheck before domain locks, one15s remaining
                        budget/canonical ceilings. Explicit authorized scope9/
                        uncovered409, fresh retirement/admission/RLS/own audience/
                        directory time and atomic effects/storm record. Ordinary
                        matrix gates .2 implementation; no production change.
                      - [x] NO REGRESSION: source bank324 exact/six baseline
                        producers unchanged, no executable/migration/wire edit;
                        current qualified runtime results retained, no new runtime
                        or performance claim. Focused book/docs gates required.
                      - [x] LOCKSTEP: canonical/index, explicit planned/current
                        book contract/derived pages, live ledgers/pointer/frontier/
                        map; standing14 areas/16 rows and G6/G7/G8 unchanged.
                        Commit/brief0/clean native handoff before .2 code.
                      This leaf owns derived book-index/contents regeneration and
                        any required lossless live-ledger rotation before public
                        per-ledger --apply with this owner; snapshot/reconstruct
                        full before body/Git chain and preserve rows/thresholds.
                      Final focused gates0: generator27511, fmt62995/book1/
                        pages77583/links1/docpaths1/runway47843/diff1, map23050.
                        Only owned recruitment/derived index differ in369 bank;
                        compiler324/reviewed contracts/four baseline records/six
                        producers/all16 rows exact. No rotation/runtime job needed.
                        Ordinary tests must reflect atomic visibility: no committed
                        invitation while call INSERT held, selected source after
                        commit, record/domain rollback on storage failure. Preserve
                        immutable historical producers; adaptation owned by .2.
                      promotion: docs/decisions/2026-10-05_complete-open-coordination-contract.md.
                      evidence: target/peer_recruitment_open_design_proof.json.

                    - ID: `PEER-COLLAB.4.3.2.2.2.3.14.3.2.2`
                      Status: `done`
                      Goal: implement the complete chosen contract from .2.1,
                        ordinary green controls for four immutable baselines plus
                        scope/routing/time/audience/refusal/rollback boundaries.
                      Acceptance: complete sorted strongest scopes before main
                        advisory/domain locks, bounded guarded routing and fresh
                        recheck/no detached admission, borrowed source/claim/
                        projection/audience/retirement/admission/effects, current
                        directory time and atomic records/domain/refusals. Actual
                        profiles/adjacent PG, strict all-target server lint/library,
                        code/census/public API/book/live lockstep; frozen source
                        bank and full logs/results/teardown consumed, clean commit
                        before cap .14.4 and closing-principal .3.18.

                      Owned before source mutation2026-10-05 after clean R0729/
                        native handoff49261 consumed0: api.rs thin open delegate/
                        borrowed storm-record reuse, new api/recruitment_open.rs,
                        recruitment.rs scoped namespace/time advertisement helpers;
                        profiles.rs/new ordinary support controls adapted from four
                        immutable producers, adjacent tests only if directly needed.
                        Public signatures retained or explicitly adjudicated;
                        namespace/fixture/read/admission census through published
                        tools and only own tracked records, no submodule internals.
                        Book/current planned contract/canonical/index/live ledgers/
                        task/pointer/map/derived pages and target/peer_recruitment_open_*.
                        Freeze original inputs/producer pins before code; complete
                        unit/all focused native qualifiers before per-leaf commit.
                        Do not pivot to cap .14.4 or closing .18 while dirty.
                      Implementation review requirements: SQL predicate order does
                        not itself scope profile-policy evaluation. Restrict candidate
                        namespaces before interest/retirement/directory evaluation;
                        a materialized scoped input or equivalent qualified boundary
                        preserves all legitimate offers, never evaluates uncovered
                        foreign policy merely to discover that it is ineligible.
                        Sample/recheck advertisement routing/time after call INSERT
                        waits as well; newly uncovered post-write route refuses via
                        typed whole rollback, no partial call or silent omission.

                      Implementation attempt1: original369/current qualified324/
                        all six historical producers verified before first Rust
                        mutation; frozen330 compiler/375 broad implementation bank.
                        Native profiles job41379 currently compiling/running in
                        target/pg-tests/run-nc441rfh (PG32294/cargo32650/port49232);
                        full log target/peer_recruitment_open_integration_pg_1.log,
                        master target/peer_recruitment_open_integration_proof.json.
                        52 ordinary controls added/adapted; no pass claim yet.
                        Raw archival/results/teardown, review and all qualifiers
                        remain before signoff; no source edits while this frozen
                        attempt is in flight. Public read baseline changes only
                        agent_profiles/profile_versions reader name to the new
                        scoped producer; adjudication/checks remain. Public writer
                        scan reports parent-helper super calls unresolved; inspect
                        namespace/import reach before its final reconciliation.

                      Pre-signoff source review, owned by this implementation:
                        attempt1 checks scope overflow before own thread projection,
                        potentially changing an authorized missing/foreign thread's
                        prior404 into400 when own directory has nine scopes. Preserve
                        the original hidden-thread/audience/minmax order before the
                        own routing-limit check; add actual nine-scope hidden-target
                        control. No qualified production commit contains this draft.
                        Published writer tool explicitly reports super parent calls
                        unresolved (documented lexical limit); spell the borrowed
                        storm-record call with its precise crate::api namespace,
                        rederive reach/adjudication rather than accepting omitted
                        storm writes. Apply only after consuming frozen attempt1,
                        archive/refreeze/rerun before any runtime signoff claim.

                      First public census controls: admission7/7, read0 failures,
                        fixture13/13, focused namespace21/21 consumed0. Shared
                        self-controls job35219 consumed1,44/45: only live baseline
                        match fails during owned source change (not ignored).
                        Full log saved/pinned in integration master; exact current
                        reach must be adjudicated after precise parent storm path
                        correction, before final gate/commit. No published census
                        tool mutation is inferred from its explicit lexical limit.

                      Public write check job15525 consumed1: exactly one baseline
                        row changes, POST /v1/calls pool authorize -> guarded
                        transaction, same recruitment_offers/write arm. Own both
                        .doctrine/shared_registry_baseline.tsv and
                        .doctrine/registry_read_reach_baseline.tsv refreshes before
                        mutation, with canonical adjudication and all named restating
                        documents reviewed. This source label is not runtime proof.
                        Compiler progress point:33502 parent32650 elapsed05:49,
                        CPU0:11.08/S (no cause claim); optional public sampler usage
                        preflight255 retained. Bounded12s sample of that exact
                        compiler now job78734; consume/pin/absence before any signoff.
                        Diagnostics owned here for verification, repeated compiler/
                        symbol-processing limit/root cause remains P2 .16 after P1.

                      Optional sample78734 consumed0 wrapper: compiler33502
                        parent32650 elapsed13:52/CPU0:11.10/S; sampler38169 collected
                        1s at10ms, then symbol processing exceeded12s and its own
                        group was killed/reaped(-9). Full127-byte log pinned;
                        no report, no qualified stack/file/whole-elapsed cause.
                        Native own sampler group and all sample/atos are empty,
                        report absent. Metadata/proof retain exact state, not an
                        invented diagnosis. Profiles41379 remains required in flight.

                      Attempt1 compilation completes25m31 and starts176 actual
                        profiles tests. Two warnings are owned before any next
                        source mutation: unused retained offer_to_subscribers wrapper
                        and unnecessary mutable hold_scope job. Root API verification
                        finds crates/reasonbraid-server/src/lib.rs:112 declares recruitment privately and115
                        exports only the two cap constants; this helper was never an
                        externally published Rust API. Its only old caller was open.
                        The draft canonical claim of a public retained utility is
                        incorrect and must be corrected, with unused internal wrapper
                        removed (no new export or lint suppression). Preserve actual
                        published APIs, keep one checked scoped SQL producer, reconcile
                        read labels. Consume/archive frozen run before these repairs;
                        add final selected-source/time witness and hidden scope9
                        controls before refreeze/all native and strict qualifiers.

                      Attempt1 consumed0:176pass/0fail/ignore/filter,110.01s,
                        compilation25m31. Entire61818-byte outer log saved/pinned
                        before final parse; successful public runner removes command
                        file/cluster, so no original-command hash invented. Frozen
                        330/375 inputs exact/all6 producers exact; native PG32294/
                        cargo32650/compiler33502 absent, port49232 refused61.
                        Then corrected own target/audience/minmax ordering before
                        scope refusal, removed unexported unused wrapper (actual API
                        intact), fixed fixture mutability and precise parent paths,
                        added selected final grant/parent assertions and actual BEGIN/
                        finite expiry/clock witnesses. New hidden scope9 control brings
                        ordinary controls53; refrozen330/375 before actual profiles
                        attempt2 job10136, target/pg-tests/run-s56trt21. Consume before edits.
                        Draft canonical2026-10-05_recruitment-open-retains-complete-
                        coordination.md/INDEX records actual/pending evidence; final
                        native/strict/census/book qualifiers remain. R0730 not committed.

                      Attempt2 job10136 consumed0:177pass/0fail/ignore/filter,
                        105.17s after1m26 compilation, zero warnings. Entire61979-byte
                        outer log saved/hash1889c96469cbf8fbdc42e8850b7b212828d60065be15369bbf09e6f9a1935e4c;
                        frozen330/375 and six producers exact. Native PG74909/cargo74933
                        absent, port51044 refused61, successful cluster removed.
                        Current public shared45/45/baseline0/read31 unchanged0/
                        fixture reach0/children0 consumed with full saved pins;
                        parent storm helper precisely reached and no project helper
                        unresolved. All named restating-number facts remain to review.
                        Additional draft defect owned before mutation: pre-effect
                        current-partner recheck still reuses the authorization time,
                        so an invitation INSERT wait can make its scope count stale.
                        Reproduce actual nine-scope fallback while holding that INSERT,
                        let seven own expiry clocks pass after actual BEGIN/admission
                        decision, then release: current two scopes need409 explicit
                        reacquisition, not stale400. Qualify under this leaf, then
                        sample fresh database time immediately before that recheck.
                        Native controls/strict/library/book must use the final bank;
                        no completed production commit contains this draft defect.

                      Negative draft scope-clock attempt3: unchanged production
                        inputs from consumed177-pass attempt2, new actual held
                        invitation INSERT/finite clock/before-release/selected
                        decided_at witness plus explicit fresh positive. All held
                        counter-read errors now preserved until holder/HTTP cleanup.
                        Frozen330/375 and54 ordinary controls (178 total) before
                        native job58091, target/pg-tests/run-r3__y6j6. Expected single
                        desired409-versus-stale400 failure must be consumed and
                        retained before fresh-time repair. No actual result claimed
                        until full raw archival and native teardown verification.

                      Attempt3 job58091 consumed101:177pass/exactly1 desired
                        scope-clock failure,0ignore/filter,93.58s/build4m40.
                        Admission13:37:59.695857 preceded seven own direction
                        expiries .903301–.903579; before-release DBclock .904677.
                        Actual stale400, desired409; explicit fresh200/offers2,
                        final two allowed records/one call/two offers. Complete raw
                        originals retained; terminal progress tail preceded saved
                        copies, which were pinned before detailed failure analysis.
                        Outer63992B SHA6e1dac09249b8623b4efc28462b507e498d0b1eb8319c7f76e41bdbc03f41157,
                        command63731B SHA22d8e12af78331452b6f70d9190237724a39414c44d7f7b7c572472f2587b10f.
                        Frozen330/375/six producers exact; PG4100/cargo4141 absent,
                        port52508 refused61; stopped target/pg-tests/run-r3__y6j6
                        retained as protected defect evidence. Root is reuse of
                        admission timestamp at pre-effect partner routing. Correct
                        with fresh database sample at that check; preserve earlier
                        admission and post-call advertisement evaluation semantics.
                        Final refrozen178/adjacent/lint/library/docs still required.

                      Corrected final attempt4: fmt0, frozen330 compiler/375 broad
                        inputs/all6 immutable producers, sole compiler delta from
                        attempt3 is fresh pre-effect scope-time sampling. Native
                        profiles65279 launched with54 ordinary controls/178 total;
                        full target/peer_recruitment_open_integration_pg_4.log.
                        No final pass claim until raw archival/frozen verification/
                        native teardown; adjacent/lint/library/docs remain.

                      Attempt4 diagnostic: exact rustc48656/cargo48564 native
                        process tree shows no compiler child and unavailable wait
                        channel; CPU0:11.61 at15:46, repository volume27% used.
                        Bounded public lsof snapshot12658 completes0/reaped,
                        full61929B SHA27707788ee3c16f74073506ad3bb45d87d07aaacfe85d07689f22d3b6290ad73.
                        Active FD9r is project libclap_derive dylib; this is a file
                        observation, not a compiler stack or whole-elapsed cause.
                        No security/cache workaround. Root investigation remains
                        P2 .16; frozen profiles qualifier remains in flight.

                      Final attempt4 job65279 consumed0:178pass/0fail/ignore/filter,
                        93.11s/build18m23/zero warnings. Actual held invitation
                        admission14:09:44.916525 precedes seven expiry clocks;
                        release DBtime14:09:45.123120 yields409/no domain, explicit
                        fresh200/offers2; final allowed2/call1/offers2. Full63249B
                        outer saved/hash0a29c0e477687a3e37c1d82a7d0e611c3eb5eb45c7dfbd3d19ef6eb765a3441a
                        before final parse. Frozen330/375 and6 producers exact;
                        native PG48529/cargo48564/compiler48656/profiles14835 absent,
                        port53950 refused61/successful cluster removed. Fresh8
                        adjacent suites job8936 launched on same frozen bank;
                        target/peer_recruitment_open_integration_adjacent_pg_1.log.
                        Strict all-target lint/library/fmt/docs/commit still required.

                      Before book sync during adjacent8936: compiler330/broad375
                        still exact. Profiles4 runtime qualified; update recruitment/
                        qualification-review and derived contents/book-index now,
                        stating actual178 and remaining adjacent/lint/library width.
                        Runtime compiler bank remains frozen; expected documentary
                        deltas are explicitly recorded, not hidden or retroactively
                        replaced in the frozen attempt. This updates book behavior
                        promptly while final independent native qualifiers continue.

                      Adjacent native progress: public receipt advances cards/
                        federation/MCP to retirement. Saved command4 progress before
                        reading: compilation1m01 then native binary, no Rust test
                        harness output yet. Exact receipt cargo48916/test61199
                        observation at04:39/03:37 has child CPU0:00.00/RSS32KB/S.
                        This is pre-harness launch evidence, not a failing test,
                        stack, TLS or whole elapsed cause. Retained in integration
                        proof for scheduled P2 .16; runtime job8936 still required.
                        Book sync now documents actual178 and pending final width;
                        pages/book/links/docpaths/fmt consumed0, compiler bank fixed.

                      Bounded native OS log query70191 consumed0, diagnostic96978
                        exit0/reaped/full784B SHA4799a5f337b1ec1766e8e7f68c9256312776770f8fb54c1fee2a729d8ff2b9cd.
                        Exact owned retirement binary has two syspolicyd scan/
                        provenance records at emitted16:26:12.462/.463. Native
                        system logs are required read-only external diagnostic
                        inputs; all outputs stay project-local. No stack or entire
                        launch-time cause follows from those matching records;
                        P2 .16 owns further diagnosis, no security changes.

                      Adjacent8936 consumed0:86pass across cards12/federation6/
                        MCPwrite7/retirement8/authority22/transaction16/issuance14/
                        RLS1, zero failures/ignores/filters/warnings. Together with
                        profiles178,264 actual PG controls across9 suites. Complete
                        12403B outer saved/hashaea0cdc51a94e56ec5ee14c54599882a8bc99be1a8038ce01f920f9fa9ea19ed
                        before final parse; compiler330 and6 producers exact,
                        expected only3 documentary book deltas adjudicated (derived
                        index/recruitment/qualification). All8 observed native IDs
                        absent,55392 refused61/successful workspace removed.
                        Strict all-target server clippy -D warnings job20399 now
                        runs on that frozen compiler bank; full log
                        target/peer_recruitment_open_integration_clippy_1.log.
                        Library/final stage/doc/commit still required.

                      Additional own-thread source concern owned before mutation:
                        projection/admission use parsed ThreadId canonical spelling,
                        but OpenCallParams/storm target/reply still use raw request
                        thread_id. R0729 source also used typed load_thread_projection
                        then raw call storage, so this is a pre-existing concern,
                        not yet a qualified new-draft regression. Verify id parser/
                        accepted UUID spellings and literal own-thread joins with an
                        actual native control before any repair/signoff. Current
                        strict20399 frozen bank must be consumed before Rust edits;
                        if confirmed, canonicalize checked IDs consistently here,
                        retain negative evidence, refreeze and qualify final source.

                      Strict20399 consumed101: sole clippy::duplicate_mod caused
                        by new boundaries fixture loading the canonical transaction
                        source already loaded by recruitment_guards. Own test-only
                        module visibility/reuse there before mutation; no suppression.
                        Accepted-alias control will check actual HTTP replies, stored
                        tenant/thread, own aggregate join and storm audit target.
                        Core id.rs/lib.rs contract pins added to the declared bank;
                        no complete transitive-core-bank claim. No jobs remain.

                      Attempt5 frozen332/377 (reviewed core id.rs/lib.rs added),
                        55 new ordinary controls/179 total; native profiles6403
                        in flight, production unchanged from actual178/264 bank.
                        Test-only reuse fixes duplicate canonical transaction module;
                        accepted alias control collects canonical/upper/compact HTTP,
                        actual storage/join/reply and cap-refusal audit witnesses.
                        Full raw/frozen/native teardown required before correction.

                      Attempt5 consumed101:178pass/exact1 desired alias failure,
                        zero ignore/filter/warnings,100.33s/build6m45s. Canonical
                        positives200/jointrue; uppercase/compact200/raw stored/reply/
                        joinfalse, compact storm429/raw target; rows5/0/4/4/1.
                        Frozen332/377/six producers exact before interpretation.
                        Saved65759B outer SHA cf9e8625abb5c3d4db66da035a3e477594742f3ec58c26aaf9eab1b5099a4d3e,
                        command65498B SHA32aa835b663fd5e6c7d856bb2c157fe845c312e057da9f39854f2101bf6b6365.
                        Stopped target/pg-tests/run-r6ya7mzq protected evidence;
                        PG36240/cargo37084/observed children39818/45550 absent,57799
                        refused61/no postmaster.pid. Pre-existing raw thread identity
                        defect confirmed; canonical checked spelling now owned for
                        projection/call/refusal/reply, unchanged field names/caps.
                        Refreeze/final9 suites plus fresh strict/library required.

                      Correction is one thread_wire from checked ThreadId reused
                        in projection/call/refusal/reply. Attempt6 frozen332/377,
                        same55 ordinary controls, only production source delta from
                        qualified negative is api/recruitment_open.rs. Native9
                        suites job44799 in flight; exact full result/raw/pins/native
                        cleanup required before signoff, then fresh strict/library.

                      Attempt6 profiles command consumed/saved before analysis:
                        179pass/0fail/ignore/filter/warnings,90.58s/build1m14s;
                        canonical/uppercase/compact storage/replies/jointrue and
                        canonical storm429 target all pass, unchanged5/0/4/4/1.
                        Full64700B command saved SHA9641d0d31cd8edd106dbf3ac9bf2771bcd3f7768a99b366a450dc5aebd15b6a1;
                        compiler332 exact. Final adjacent8 still in flight44799;
                        owned book deltas explicit, no code mutation.

                      Durability addition owned before writing: alias replay patch
                        docs/tasks/artifacts/peer-collab/recruitment_open_identity_baseline.patch
                        plus artifact README/canonical instructions. Derive the
                        exact run5 core from final frozen run6 by reversing only
                        checked spelling reuse; verify full bytes/hash against
                        actual negative bank before publishing. Six historical
                        producers stay immutable; no Rust/worktree mutation.

                      Final44799 consumed0:265 PG/9 suites, zero failures/ignores/
                        filters/compiler warnings. Full77179B outer archived before
                        parse SHA fb25238845ee2ada363d77b1ba1183ba6cc44fdd207a48f45098d1ebd61a48bc;
                        compiler332/six historical producers exact, exactly3 owned
                        book deltas adjudicated. All18 observed IDs absent/58998
                        refused61/successful workspace removed. New1997B alias
                        replay producer public forward/reverse/full identity0,
                        reconstructs actual run5 core hash without source mutation.
                        Strict all-target clippy93584 in flight; library/final docs/
                        stage/hooks/commit remain before completion.

                      Strict93584 consumed101/full699B hash identical first lint:
                        same duplicate_mod, not a stale-result waiver. Full profiles
                        module graph tools identify third original copy in new role-
                        retirement fixture. First repair removed boundary copy only.
                        Own role fixture reuse of recruitment_guards canonical module
                        before mutation; no suppression/production change. Refresh
                        strict qualifier and actual profiles179; reuse the8 adjacent
                        suites only with production/each8 target input equality
                        explicitly verified. Current nine-suite source qualification
                        remains historical exact; no claim its fixture bank is final.

                      Strict84543 consumed0/-D warnings/7m11s, full182B saved
                        SHA72bb91697772e076b44506398a9984406f8a348c91086119fbbf298e4bb80709;
                        final332 inputs exact. Actual profiles74449 now in flight
                        on sole fixture delta; all other source inputs/production
                        exact, eight adjacent compiler dependency files exclude
                        that fixture. Adjacent86 explicitly reused, no whole old
                        fixture-bank-equality claim. Library/final docs/stage remain.

                      Final profiles74449 consumed0:179pass/zero failures/ignores/
                        filters/warnings,90.69s. Full64981B saved before parse SHA
                        f00f56b18dba9e11b1867b685c2a4b8dc6a6f58f2bb4bdeec0b7f76a517364e5;
                        final332/377/six historical pins exact, all3 observed IDs
                        absent/61918 refused61/successful workspace removed. Strict0
                        and final179 plus qualified source-identical adjacent86 give
                        265 qualified PG controls. Native library69166 now in flight;
                        final live/docs/staging/hooks/clean commit remain required.

                      Work unit: REASONBRAID-REPAIR-0730; complete implementation.
                      - [x] ROOT CAUSE / requirements: four immutable actual baselines,
                        draft scope-clock actual400/required409 and pre-existing
                        accepted-alias raw storage/reply/refusal/nonresolving join
                        failures pinpoint exact paths. Full profiles module graph
                        identifies3 source loads; ROADMAP4/6.6/8.3/10.5/10.7 and
                        ADR015/corrected026/book/public interfaces reviewed.
                      - [x] ADDRESSED: minimal guarded A routing then complete
                        sorted Shared target/principal/partner set before domain
                        locks, one15s remaining budget; fresh retirement/invitation/
                        own claim/projection/audience/directory time, checked IDs
                        for lookup/storage/reply/refusal. Atomic records/effects,
                        explicit8/9/uncovered409/rollback/COMMIT uncertainty; one
                        canonical fixture module, no suppression/new enrollment gate.
                      - [x] NO REGRESSION: final179 profiles/55 ordinary controls,
                        adjacent86 reused with exact production/other declared
                        sources and all8 compiler dependencies excluding sole
                        fixture delta; qualified265 PG controls. Library293 pass/
                        four declared default schema-writer/environment-probe ignores,
                        full raw/final332/377/pins/native teardown consumed. Six
                        historical producers exact/new1997B alias replay public
                        forward/reverse/full source identities0; no close/budget
                        impact inference or production RLS deployment claim.
                      - [x] STRICT LINT: python3 -B scripts/project_env.py cargo
                        clippy --locked -p reasonbraid-server --all-targets -- -D warnings
                        job84543 consumed0/7m11s/full182B pinned; final fmt0.
                      - [x] LOCKSTEP: book/pages/check/links/paths, shared/read/
                        fixture census checks0; named restating corpora reviewed,
                        counts22 precise/9 identity/10 tables/residue0/31 reads
                        unchanged. All16 standing raw rows/14 areas exact, G6/G7/G8
                        unchanged. Lossless DEV32 rotation26 retired/22 kept/full
                        74745B reconstruct/Git show-cat-file identity0, unchanged
                        76000 threshold/runway0. Canonical/index/live/task/pointer/
                        map-hook lockstep; actual staged admission140/73 reconciled0.
                      - [x] DURABILITY: complete actual failed/successful raw logs,
                        final source/producer pins and native absence consumed;
                        canonical/replay/protected run-r3__y6j6 and run-r6ya7mzq.
                        P1 cap .14.4/closing .3.18 and P2 legacy .14.5/diagnostic .16
                        remain owned/scheduled; clean commit/handoff before pivot.
                      Commit attempt1 consumes1: TASK-ACCEPTANCE rejects the
                        CAUSE/requirements lead-in (configured ROOT CAUSE family);
                        SELF-TEST rejects prose active_work_unit that its positive
                        parser control cannot carry. Use accepted ROOT CAUSE and
                        explicit tree/frontier/status pointer. PROJECT-SPECIFIC
                        also rejects an ambiguous short lib.rs reference; it now names
                        the verified repository-relative server file. No script/gate bypass.
                      promotion: docs/decisions/2026-10-05_recruitment-open-retains-complete-coordination.md.
                      evidence: target/peer_recruitment_open_integration_proof.json.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.14.4`
                  Status: `done`
                  Priority: P1, after complete open guard/time repair .14.3 and
                    before profile .15/live peer use; no dirty pivot.
                  Goal: qualify and resolve the initiator-cap coordination scope.
                    Source open_calls_by(None, initiator) counts open calls globally,
                    but serialize_opens keys only the request tenant. The public
                    Rust create_grant service and authority selection do not bind
                    grant subject to its identity tenant; ordinary development
                    enrollment/card import producers create subject locally.
                    R0731 qualifies public trusted cross-tenant reachability and
                    actual5-under4 race; R0732 actor-first/tenant-second repair
                    qualifies200/429/global4 and independent actors. This does
                    not qualify untrusted HTTP grant issuance.
                  Reproduction/impact: establish a valid same-human ThreadInvite
                    grant in a second tenant through the published grant service,
                    with real public threads and three existing calls for that
                    actor. Race two actual HTTP opens in distinct tenants after
                    both cap reads, using owned INSERT holds/actual PG wait graph.
                    Consume both jobs/holders and inspect global count/refusals.
                    If supported, the tenant-only lock may admit five globally
                    where the existing initiator cap promises four. If excluded
                    by an authoritative contract, record that exact restriction
                    and verify it at the relevant published interface.
                  Acceptance: supported reachability adjudicated with public API/
                    contract evidence, actual immutable negative/positive controls;
                    fix confirmed global serialization without changing count
                    meaning, guard order, tenant cap, admissions/audience or uncertain
                    retry. Focused PG/strict lint/library/fmt and book/canonical/
                    live lockstep, complete receipts and clean per-leaf commit.
                    Root cause, addressed and no-regression clauses required before
                    closing. This source concern is owned before any test/code
                    mutation; baseline .14.4.1 and ordinary repair .14.4.2 are qualified.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.14.4.1`
                    Status: `done`
                    Goal: qualify global actor-cap reachability and coordination
                      against clean R0730 without changing production behavior.
                    Owned before mutation2026-10-05: temporary profiles.rs module
                      and new support/recruitment_open_actor_cap.rs, project-local
                      target/peer_recruitment_actor_cap_* frozen banks/full logs/native
                      receipts; immutable replay producer/artifact README, canonical/
                      index/book/live/task/pointer and derived pages/map. Restore
                      temporary Rust exactly before this evidence-only commit.
                    Contract read: ROADMAP10.5/10.7, ADR015, recruitment book cap/
                      complete-open sections, published create_grant and canonical
                      actor_handle_for_subject; actual routing/guard/count/admission
                      and existing fixture interfaces reviewed. Supported trusted
                      issuance is distinct from untrusted HTTP grant creation.
                    Verification plan: actual A human authorized for real B thread
                      through public trusted issuance, sequential cross-tenant cap
                      positive, and two held INSERT HTTP opens from three global
                      calls. Observe both PG wait edges, snapshot global/tenant rows,
                      admissions/offers/refusals, consume holders/jobs before desired
                      assertions. Include different-actor positive. Preserve full raw
                      and original/frozen sources before interpreting; immutable replay,
                      native process/port/cluster teardown and clean per-leaf commit.
                    Attempt1 frozen333 declared compiler inputs: only tracked
                      profiles module declaration plus new owned fixture differ;
                      production exact R0730/seven historical producers pinned.
                      Native profiles9934 in flight, target/pg-tests/run-2qnewzak,
                      port63988; full target/peer_recruitment_actor_cap_pg_1.log and
                      master target/peer_recruitment_actor_cap_proof.json. Core actor
                      contract source pin added after native start/before results,
                      exact HEAD bytes; not a complete transitive-core bank claim.
                      No mutation of frozen inputs until result/archival consumed.
                    Preflight fixture review: second wait predicate can select the
                      already observed first PID because both share the holder.
                      Interrupt/consume supervised attempt1 before any source edit,
                      preserve raw/absence; explicitly exclude that first PID in
                      the second observation. No cap result qualified by attempt1.
                    Interrupted9934 consumed130/full418B outer and109B command
                      pinned before interpretation; all333 inputs/seven producers exact.
                      Runner61378/PG61391/cargo61407/compiler61427 absent,63988
                      refused61/no postmaster.pid; stopped workspace retained. Second
                      observation now excludes the known first PID. Attempt2 freezes
                      334 declared inputs including the exact reviewed core actor
                      contract before native execution; production still R0730.
                      Profiles28923 in flight, target/pg-tests/run-lyygow29/port64099;
                      exact full raw/pins/native teardown required before signoff.
                    Bounded native sample job55055 consumed0: one-second collection
                      completes, symbol processing exceeds20s; owned sampler40442
                      killed/reaped(-9), native PID/PPID/group residue0. Full127B
                      log pinned in master, report absent. No stack/file/whole-delay
                      cause qualified; existing P2 .16 retains diagnosis ownership.
                    Draft12319B replay producer SHA
                      994c3cde5a9e4369a564eb61d1c812f0cb1c1c13a7da11ed3a9e11d3bc6f7058
                      reconstructs frozen attempt2 profiles/new fixture in isolated
                      target copy; public apply/check/reverse/check consumes0/full
                      file identity. Native outcome still pending, no proof promotion.
                    Relevant history audited through actual introductions: PHASE3
                      dce634d504cb465301b2f5970bca6b720bdb691d adds global actor4/
                      tenant8 counts; REPAIR0429 7a7b8f90d19c757ae00eb361871447ee3ace684b
                      introduces tenant-only lock with one-enrollment-tenant rationale.
                      Original dated record retained; actual reachable cross-tenant
                      control must adjudicate that premise before any superseding claim.
                    Final documentary scope owned before mutation: canonical/
                      INDEX/book/live/task/pointer/artifact record the actual181/1
                      result and immediate P1 repair. INDEX R0729/R0730 current hooks/
                      runtime wording is stale after clean73faae41; reconcile those
                      current hooks without rewriting historical dated measurements.
                    Handoff prerequisite satisfied: R0730
                      73faae41511797d9808ef8158e91d9151d7f8f71 consumes0/all26 hooks,
                      brief untracked0/Git clean/native20565 handoff: OK. Failed first
                      hooks retained and three document-form corrections committed.
                    Work unit: REASONBRAID-REPAIR-0731; actual qualification complete.
                    - [x] ROOT CAUSE: native28923 consumes101,181 passes/exact1
                      desired failure. Distinct held INSERT backends64174/64207
                      behind64172 return200/200 from3 global calls, producing5
                      calls/offers/allowed invitations and0 denied/refused. Tenant-only
                      serialization narrower than global actor count; relevant
                      introductions and old one-enrollment premise audited.
                    - [x] ADDRESSED: baseline/replay/durable ownership, not a repair
                      claim. P1 .14.4.2 immediately owns global actor serialization
                      with complete guard order/current counts/atomic records intact.
                      Fixture second-observation duplicate corrected before measured
                      run; first interruption130 retained, no outcome qualification.
                    - [x] NO REGRESSION: all179 existing controls plus sequential
                      cross-tenant cap429 and distinct actors pass (181). No compiler
                      warnings/ignores/filters;334 declared inputs/seven producers
                      exact before interpreting full raw67948/67687B pinned logs.
                      Native four observed processes/Cargo group absent,64099 refused61,
                      no postmaster.pid. Public reverse0 restores all332 original
                      inputs/new module absent; original R0730 lint/library source exact.
                    - [x] DURABILITY: immutable12319B producer hash/public isolated
                      forward/reverse checks reconstruct both whole fixture files/
                      original base exactly. Canonical/raw/frozen master and protected
                      stopped run-2qnewzak/run-lyygow29 tracked by relative paths;
                      .16 retains compiler diagnosis, no invented root cause/report.
                    - [x] LOCKSTEP: actual rendered book0/pages generation0/check0,
                      links0/paths0/fmt0/runway0, full logs pinned in master; staged
                      doctrine hooks still precede clean per-leaf commit/handoff.
                      README objective/layout/commands unchanged. All standing16
                      raw rows/14 areas and G6/G7/G8 remain unchanged.
                    promotion: docs/decisions/2026-10-05_global-actor-cap-escapes-across-call-tenants.md.
                    evidence: target/peer_recruitment_actor_cap_proof.json.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.14.4.2`
                    Status: `done`
                    Owned before mutation2026-10-05 after clean R0731
                      7c226621dd1af3cc74f029453327e17095e52826/all26 hooks0,
                      brief untracked0/native86186 handoff: OK: recruitment.rs
                      transaction actor-then-tenant serialization, private open core
                      passing canonical actor handle; ordinary profiles module/three
                      immutable baseline controls plus unrelated-actor concurrent
                      INSERT control. Book/canonical/index/live/task/pointer/map/
                      census records if actual reach changes; project-local
                      target/peer_recruitment_actor_cap_repair_* frozen/full raw/native
                      evidence. All eight prior producers remain immutable.
                    Scoped contract understood: global stable actor4/target tenant8
                      existing counts and429 shapes, complete sorted Shared target/
                      principal/partner guards precede advisory/domain locks; fresh
                      principal/retirement/admission/own projection/audience/scope
                      checks and atomic evidence/effects/refusals unchanged. Public
                      Rust exports remain two cap constants; serialize_opens is in
                      the private recruitment module and has only one actual caller.
                      Separate advisory class0x5EC6 (unused in reviewed own source/
                      migrations) for canonical actor; existing tenant class0x5EC5
                      retained. Actor then tenant consistently, one of each per open;
                      both transaction-scoped within canonical remaining15s budget.
                    Qualification: actual held A/B race must be200/429/global4,
                      matching first request at call INSERT and second at actor lock.
                      Separate actors in separate tenants must both reach INSERTs,
                      preserve sequential actor allowance/typed refused record and
                      existing same-tenant last-slot/tenant8/guard/time/atomic controls.
                      Final profiles/adjacent PG/strict all-target server lint/library/
                      fmt/censuses/docs, full raw/frozen/pins/native teardown consumed
                      before signoff and clean per-leaf commit. No schema/cap/count
                      change, new public export, automatic retry or security bypass.
                    Implementation2026-10-05: canonical actor handle is passed by
                      the private core; separate actor0x5EC6 then tenant0x5EC5
                      transaction locks preserve complete Shared guard ordering.
                      Four ordinary controls retain the three qualified baseline
                      cases, strengthen actual actor wait/refusal fields, and add
                      distinct-actor/distinct-tenant held INSERT concurrency.
                      Frozen337 declared inputs (333 original bank plus ordinary
                      fixture and three supervision/environment producers); exact
                      expected three original Rust changes/eight replay producers.
                      Native job1397: profiles plus eight adjacent suites under
                      target/pg-tests/run-26_qkvfq, PG99955/Cargo99975/53945;
                      qualification and native teardown pending. No source mutation
                      during the run. Evidence master owns full process observation.
                    Qualified profiles before adjacent completion:183/183 pass,
                      0 failed/ignored/filtered/warnings,98.19s actual runtime.
                      Complete68140B profile command log pinned before reading;
                      all337 frozen inputs/eight historical producers still exact.
                      Holder66301/first66305 actual call INSERT; second66500 at
                      advisory lock blocked only by first. Both held, then released/
                      consumed200/429; A(4,3,3,3,0,0),B(4,1,1,2,0,1).
                      Distinct actor holder66512/backends66516/66700 both at INSERT,
                      both held then200/200 and own(1,1,1,1,0,0). Sequential granted
                      B admissions and actual typed refusal fields pass. All179
                      previous profiles remain green. Native adjacent8, strict
                      lint/library and final docs/teardown/signoff remain in flight.
                    Native qualification consumed2026-10-06 (Europe/Paris):
                      job1397 exits0, nine named suites269 passes (profiles183 plus
                      fresh adjacent86), zero failures/ignores/filters/warnings.
                      Complete80618B outer output copied/pinned before outcomes;
                      all337 frozen inputs/eight producers match. Public runner
                      stops/removes run-26_qkvfq; scoped observed PID/PPID/groups0,
                      53945 refused61, cluster/postmaster.pid absent. Individual
                      other-suite test PIDs unobserved; consumed runner group
                      cleanup supplies that boundary. First strict Clippy session61613
                      became unavailable after finished-success log; full raw pinned,
                      no terminal exit invented. Same frozen command repeated with
                      recovered exit0. Library job96374 running; final docs/commit
                      remain pending. All337/eight producer pins still exact.
                    Discussion2026-10-05 (no pivot): director asks about an
                      issue-specific coordinated multi-provider swarm and clarifies
                      that all agents on one provider account share that account's
                      allowance: OpenAI with OpenAI, Claude with Claude, Kimi with
                      Kimi, DeepSeek with DeepSeek. This is per-provider/account/
                      billing-route grouping, not transfer between providers or a
                      separate provider allowance minted per agent. Existing
                      ROADMAP11.6/13/14 cover model-neutral adapters, bounded panel
                      workflows and reservations. Current book distinguishes panel
                      snapshots from seating/automatic launch; shipped CLI adapters
                      do not establish arbitrary provider provisioning or live
                      shared-account quota/money accounting. Desired reservations
                      consume each configured shared pool before dispatch and
                      respect count/concurrency/round/time/spend limits. Unknown
                      telemetry is not zero; provider-specific implementation and
                      qualification remain future work in the existing roadmap.
                      Billing-route contract owner remains
                      SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.4.1 at its declared SDK trigger.
                      Clarification is retained here; this discussion authorizes no
                      real credentials/spend and does not interrupt P1 cap repair.
                    External notice2026-10-05: user reports repeated platform
                      content-hidden safety notices. Official OpenAI help article
                      https://help.openai.com/en/articles/20001326 explains an
                      automated extra check, not a finding of policy violation.
                      The particular trigger is not observable here; no unsupported
                      cause or safeguard workaround is claimed. Repository tools
                      continue; this observation does not qualify a project defect.
                    Goal: resolve the actual qualified actor-cap defect, retain
                      complete guards before serialization, unchanged global actor4/
                      tenant8 semantics/admission/refusals and public shapes. Promote
                      baseline controls to ordinary green suite, qualify no regression/
                      strict lint/library/censuses/book and commit independently.
                    Acceptance: actual negative→positive and unaffected identities/
                      tenants, deterministic lock order/no new deadlock within the
                      canonical15s budget, complete receipts/native teardown.
                    Documentation progress2026-10-06: current book/canonical and
                      dated R0731 resolution describe actual269 and strict0; no
                      library outcome assumed. Render/pages/links/paths consume0.
                      CHANGELOG rotation75 retires14/keeps117, exact96056B pre-cut
                      reconstruction and all retired bodies match Git predecessor.
                      Initial default owner corrected by exact pre-cut restore and
                      public rerun with this leaf. Early runway read raced rotation;
                      its1 retained, sequential post-rotation check consumes0.
                      Library96374 remains running before final acceptance/commit.
                    Library native observation: wrapper81261/Cargo81266/compiler
                      81439 at06m06/CPU9.94s/S, same owned group. lsof retains
                      repository-local incremental graph and maps fd9 rustversion
                      dylib; these observations do not identify the blocking file
                      or whole delay. Existing P2 .16 retains root diagnosis; no
                      source mutation, cache deletion or weakened qualification.
                    Work unit: REASONBRAID-REPAIR-0732.
                    - [x] REPRODUCE / ISSUE: immutable R0731 actual181 passes/
                      exact1 desired failure; same authorized actor's held A/B
                      INSERTs return200/200 from3 global calls, leaving5 under4.
                      Public trusted grants, sequential429 and distinct positives
                      retain the supported contract; eight replay producers exact.
                    - [x] ROOT CAUSE (WHY + WHERE): global open_calls_by(None,
                      initiator) count with tenant-only serialize_opens protected
                      different sets. Actual R0731 INSERT wait graph/200+200 and
                      historical count/lock introductions adjudicate the former
                      one-enrollment premise; no unsupported HTTP issuance claim.
                    - [x] FIX: private serialize_opens now acquires canonical actor
                      class0x5EC6 then existing tenant class0x5EC5; sole core caller
                      passes the same stable actor used for count/INSERT. Complete
                      Shared guards precede both locks; counts/limits/remaining15s
                      budget/public exports/refusal/admission/atomicity unchanged.
                    - [x] ADDRESSED (verified): actual183 profiles controls pass;
                      holder66301→first66305 INSERT, second66500 waits at first's
                      actor lock. Consumed200/429 gives global4/four offers/five
                      allowed/zero denied/one exact typed refusal. Independent
                      66516/66700 both reach INSERT then200/200/own1; all four
                      actor controls and179 prior controls pass, no filter/ignore.
                    - [x] STRICT LINT: python3 -B scripts/project_env.py cargo
                      clippy --locked -p reasonbraid-server --all-targets -- -D
                      warnings consumed0 on frozen337/eight historical producers.
                      First session unavailable/finished-success raw retained;
                      identical repeat supplies actual recovered exit0.
                    - [x] NO REGRESSION: native nine PG suites269 pass/0fail/
                      0ignored/0filtered/0compiler warnings, fresh adjacent86;
                      full68140B profile/80618B outer logs pinned before parse,
                      all337/eight producers exact and native PG teardown consumed.
                      Library96374 consumed0: cargo test --locked -p reasonbraid-
                      server --lib,293pass/four declared default ignores/0filtered/
                      0warnings/44.40s runtime after8m10s build. Three manual schema
                      writers/environment-driven Git probe retain default ignores.
                      Complete24611B library log pinned/all337/eight exact after
                      completion first appeared in progress tail; no before-first-
                      look archival claim. Fmt consumed0 on unchanged frozen source;
                      shared/read/fixture censuses consume0 without baseline drift.
                    - [x] LOCKSTEP: actual269/strict0/library293-four declared
                      ignores recorded in current and historical book/canonical/
                      live records. Final book/pages/check/paths/links/runway all
                      consume0; lossless75th changelog rotation14/117 verified.
                      Staged census and doctrine hooks precede clean per-leaf
                      commit/handoff. Standing16 raw rows/14 areas and G6/G7/G8
                      unchanged; README objective/layout/commands unchanged.
                    Staged admission census consumed0:140 routes/73 mutating,
                      all140 full rows exact HEAD; open remains guarded transaction.
                      Staged pointer-currency0, diff-check0. Final hooks/commit and
                      native whole-project handoff remain before PNT continuation.
                    promotion: docs/decisions/2026-10-05_call-opens-serialize-the-global-actor-before-the-tenant.md.
                    evidence: target/peer_recruitment_actor_cap_repair_proof.json.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.14.5`
                  Status: `pending`
                  Priority: P2, after P1 global cap .14.4/closing principal .3.18/
                    profile .15, before live peer rollout; no dirty pivot.
                  Goal: qualify and resolve legacy stored recruitment identifiers.
                    R0730 normalizes new opens; it does not rewrite older call rows.
                    Actual run5 retains uppercase/compact thread strings with false
                    literal own-aggregate joins. Current inspect_call serializes
                    the stored string; admit_close parses a typed thread ID.
                    No legacy close break or production-data population is claimed.
                  Reproduction: own a real canonical call/thread, seed only the
                    exact qualified legacy alias representation, then public HTTP
                    inspect/offered/respond/close and actual own-aggregate join.
                    Compare canonical/upper/compact and malformed/foreign cases;
                    preserve full inputs/results/cleanup before any correction.
                  Acceptance: choose and verify backward-compatible canonical
                    reads/data normalization wherever actual controls need it;
                    preserve UUID identity, tenant binding, IDs/windows/admission/
                    panel effects and protected negative evidence. Never invent a
                    thread for a malformed/foreign legacy reference. Focused PG/
                    strict lint/library/book/live/canonical checks and clean commit.
                  Evidence source: R0730 alias negative/control/replay in
                    docs/decisions/2026-10-05_recruitment-open-retains-complete-coordination.md.
                  Owned/scheduled2026-10-05 before any legacy test/source mutation;
                    current complete-open leaf and frozen strict qualifier continue.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.10`
                Status: `pending`
                Priority: P1, after revocation .3.9 and before late-receipt
                  .6.2.3.1/live peer use; never pivot while dirty.
                Goal: qualify/fix call-existence response contrast for an
                  unoffered foreign role. Source core returns not_found before
                  resolving respondent tenant for a missing call; an existing
                  foreign unoffered call reaches unauthorized old_answer.
                  The source/book say probing cannot reveal existence. Runtime
                  status/body contrast and MCP reachability remain unqualified.
                Reproduction/impact: same enrolled foreign role, actual existing
                  unoffered call and a same-shaped absent id, public HTTP and
                  applicable MCP path; inspect status/body and stored effects.
                  Additional source finding owned here before mutation2026-10-05:
                  close_call resolves missing404/statusclosed409 before initiator/
                  tenant-owner admission, known-open unauthorized403. Qualify
                  same foreign/unknown principal over existing open/closed/absent
                  calls on actual public HTTP (MCP if exposed), inspect effects/
                  admissions and preserve legitimate visible errors. Source-only
                  response contrast, runtime unqualified; priority P1 before live
                  peer use. Not claimed as a demonstrated disclosure.
                  Include offered foreign join/decline, local valid/unknown and
                  unenrolled/retired principals so no visibility oracle is merely
                  moved. If contrast confirms, preserve legitimate visible
                  errors while making unauthorized hidden targets equivalent;
                  own any wire/doc correction without widening access.
                Acceptance: immutable actual baseline and explicit role/offer/
                  tenant bindings; equal hidden-target answers/no response rows,
                  live local/federated positives, focused public profiles/MCP
                  controls, strict server/library, fmt/book/live docs and clean
                  per-leaf commit. No actual leak/effect asserted from source;
                  the separate clock/revocation repairs keep their own leaves.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.11`
                Status: `pending`
                Priority: P1, after .3.10 and before late-receipt .6.2.3.1.
                Goal: qualify/fix counterpart expiry during federation acceptance
                  guard waits. Source-only risk, runtime unqualified: guarded
                  accept samples fresh at for accepted_at but counterparty_terms
                  predicate still uses now(), BEGIN before its exclusive wait.
                  A counterpart expiring during that wait may be pinned after it
                  ended. This does not establish an effective bilateral agreement
                  or any disclosure/dispatch effect from source alone.
                Reproduction: actual public pair proposals, held accepting-tenant
                  canonical guard, witness request BEGIN/wait then fixture expiry
                  after BEGIN and before release. Inspect HTTP result, accepted
                  row/digest/cross-domain receipt/effect. Finite live and already-
                  expired controls; preserve state-machine precedence/no-op wire.
                Acceptance: immutable actual baseline/effects, fresh post-wait
                  counterpart time if confirmed, affected actual federation/card/
                  profiles suites and strict server/library/fmt/book/live docs.
                  Own/close any confirmed consent-trail defect; no dirty pivot.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.12`
                Status: `pending`
                Priority: P2, after .3.8 native setup and before host .3.2.
                Goal: qualify recruitment presence-time consistency after waits.
                  Source-only risk, runtime unqualified: respondent_candidate
                  judges eligibility at fresh Utc time but node_presence.online
                  derives lease expiry using now(), BEGIN on a caller transaction.
                  A lease ending during a call-row/tenant wait may still read
                  online at that later evaluation. No dispatch or authorization
                  effect inferred; presence-policy semantics need qualification.
                Reproduction: actual enrolled eligible role, available-only call,
                  bounded witnessed request wait; database lease expiry between
                  BEGIN and release. Inspect actual presence/verdict/response,
                  finite live and explicit offline-allowed controls. Read current
                  lease contract and prior SIGNOFF repairs before any mutation.
                Acceptance: owned immutable actual baseline, repair only if the
                  fresh evaluation contract is violated; preserve public view
                  shape and presence state semantics, actual adjacent controls,
                  strict lint/fmt/book/live docs and clean per-leaf commit.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.13`
                Status: `done`
                Goal: roughly daily guarded artifact cleanup at the clean PNT
                  boundary before complete recruitment ordering repair .3.9.2.
                Scope/ownership before mutation: startup directive8 and standing
                  SIGNOFF-REPAIR.11.4.3.1.10; HEADb13897d0 clean218ahead,
                  brief0/untracked1/hooks0/native handoff OK. Last actual cleanup
                  2026-10-04 00:01UTC; take this clean boundary roughly24h later
                  before the next long Rust verification. Own diagnostic outputs
                  target/cleanup_2026-10-05 and overwrite latest cleanup record.
                  Only own-repository/same-volume/100%-safe guarded deletion;
                  no manual evidence pruning, cargo clean or foreign writes.
                Acceptance: fresh cluster/retained-fixture/bin/log census,
                  independently frozen eligible manifest/size/device/citations,
                  process identity/absence before any act, guarded retirement and
                  residue; preserve cited proofs/failed payloads, private panic
                  FIFO, publisher/credential/guest preparation inputs and caches.
                  Book/live/memory/latest cleanup record, clean per-leaf commit,
                  resume pending .3.9.2. Normal maintenance, no product defect.
                Explicit evidence protection owned before census: the cluster
                  guard checks tracked direct names, not ignored master JSON
                  transitive references. Preserve these nine existing proof-owned
                  clusters whole by direct tracked citation before any dry-run:
                  target/pg-tests/run-2mcgeeml — target/peer_central_failure_baseline_cancelled_proof.json.
                  target/pg-tests/run-7yjt04n8 — target/peer_central_exposure_final_proof.json.
                  target/pg-tests/run-_xi8u6fb — target/peer_central_exposure_final_proof.json.
                  target/pg-tests/run-c2az7ro2 — target/peer_recruitment_time_proof.json.
                  target/pg-tests/run-ct8pa37t — target/peer_recruitment_time_proof.json.
                  target/pg-tests/run-jb8t016r — target/peer_central_failure_baseline_proof.json, target/peer_central_failure_final_proof.json.
                  target/pg-tests/run-ue1r5cm3 — target/peer_central_exposure_final_proof.json.
                  target/pg-tests/run-vkuzk44s — target/peer_recruitment_revocation_proof.json.
                  target/pg-tests/run-wfqspszy — target/peer_central_failure_baseline_format_failure_proof.json.
                  Preserve intentional panic endpoint without reading contents:
                  target/adapter-lifetimes/codex-unwind-01a10656-2b72-7a80-b422-9abd3e10072c/lifetime.fifo.
                  Follow README-relative paths and no writes across Git boundaries.

                - [x] CAUSE/ownership: normal roughly daily maintenance at clean
                  R0722 boundary, standing guarded procedure; no product defect.
                  Direct tracked names protect nine new proof-owned clusters.
                - [x] FIX/verification: guarded dry census, frozen empty eligible
                  manifest, --retire --confirm and independent residue all agree:
                  0 removed/0 bytes/268 kept/0 retirable; STRAY none within depth2
                  of main/worktree populations. Fixture census0 reducible/12 PG
                  payload fixtures kept whole; no browser/console payload.
                  All268 directory/device/runner-receipt hashes unchanged.
                - [x] NO REGRESSION: all nine protected cluster paths present,
                  intentional FIFO0600 preserved without reading, publisher3
                  full hashes unchanged, APK3 converted outputs rehashed equal
                  receipt (prior dataset qualification reused, not rerun).
                  Independent rg census9675 incremental .bin build caches kept,
                  54225868522 bytes; no .log in checked release/incremental/deps.
                  Evidence: target/cleanup_2026-10-05/. Book/pages/links/docpaths/
                  live-document ledger checked before DOC0279 commit; no source
                  or script change, no new Rust test/lint claim. Promotion declined:
                  existing standing procedure/latest record, no new durable lesson.
                  Frontier .3.9.2 pending after clean commit; PNT continues.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.19`
                Status: `done`
                Goal: roughly daily guarded artifact cleanup at the clean R0732
                  boundary before the next long closing-principal qualification.
                Owned before mutation2026-10-06 (Europe/Paris): base c7fd2a86
                  clean/all26 doctrines0/brief untracked0/native handoff OK. Last
                  cleanup evidence born2026-10-04 23:42UTC/final23:46UTC, about
                  23.5h old; take this clean boundary under the roughly daily rule.
                  Own target/cleanup_2026-10-06, frozen eligible/kept manifests,
                  independent device/process/receipt/payload checks, guarded
                  retirement/residue, latest cleanup record/book/live/task/pointer
                  and derived map/pages. Scope remains main project and its own
                  published worktrees; no foreign repository writes.
                Contract: startup8/13, standing SIGNOFF-REPAIR.11.4.3.1.10 and
                  public census_pg_test_clusters/census_retained_fixtures. Only
                  guarded100%-safe retirement; cite proof-owned clusters before
                  deletion, no manual log/evidence/cache removal or cargo clean.
                  Retain private FIFO metadata without reading contents, publisher
                  inputs and converted guest outputs; reuse prior independent
                  dataset qualification explicitly, not a new dataset claim.
                Acceptance: current dry clusters/retained fixtures/bin/log census,
                  independently frozen eligibility/size/device/citations and native
                  absence; consumed public --retire --confirm, exact removed-set
                  residue/kept receipt integrity/protected payload hashes. Book/live/
                  latest record and clean per-leaf commit before .3.18. Ordinary
                  maintenance, no new product defect or Rust qualification claim.
                Evidence protection before act: dry guard reports one retirable/
                  reducible cluster, target/pg-tests/run-gse7ug2q. Top-level ignored
                  proof census identifies target/peer_recruitment_guards_pretest_proof.json
                  and target/peer_recruitment_guards_pg_pretest.log as its owners;
                  original109B compiler-only command log remains. Preserve it whole
                  by this direct tracked citation before recensus/guarded action.
                  This is the standing known tracked-citation boundary, not a new
                  guard defect or authority to delete proof-owned payloads.

                Work unit: REASONBRAID-DOC-0280.
                - [x] CAUSE/ownership: roughly daily maintenance at clean R0732,
                  old evidence23.5h before next long qualification; no product bug.
                  Known tracked-citation boundary adjudicated with actual ignored
                  pretest references; direct run-gse7ug2q citation protects proof.
                - [x] FIX/verified: consumed guarded --retire --confirm0, frozen
                  eligible0/removed0B; residue verified281 retained/0 retirable.
                  Independent256 reduced receipts+25 cited whole payloads agree;
                  fixture0 reducible/no declared-depth strays. Latest record exact
                  local timestamp avoids date-only age ambiguity on next startup.
                - [x] NO REGRESSION: all281 directories/devices/inodes/receipt
                  hashes/file counts/logical bytes unchanged; protected10 paths,
                  publisher3/guest3 full pins/FIFO0600 metadata preserved without
                  reading FIFO. Native PG/compiler absence twice before act.
                  Independent rg/walk9717 cache bins/54628426890B kept, no checked
                  logs. Prior independent dataset qualification reused, not rerun.
                - [x] LOCKSTEP: latest record/book/live/task/pointer updated;
                  focused book/pages/check/links/paths/runway all consume0;
                  per-leaf hooks precede clean handoff. No Rust/source/script mutation, no new
                  lint/test qualification claim; standing16 raw rows/G6/G7/G8 unchanged.
                promotion: declined (standing SIGNOFF-REPAIR.11.4.3.1.10/latest
                  cleanup record; no new cross-cutting lesson). Evidence:
                  target/cleanup_2026-10-06/. Next closing .3.18 after clean commit.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.23`
                Status: `done`
                Work unit: REASONBRAID-DOC-0282.
                Goal: complete overdue guarded artifact cleanup before resuming
                  node-revoke .20.6.3 under the 2026-10-21 PNT instruction.
                Owned before mutation: clean b62796e9, main ahead247; latest
                  cleanup2026-10-06. Same-volume target/cleanup_2026-10-21 owns
                  dry/frozen inventories, independent identity/receipt/payload
                  checks, guarded retirement and exact residue verification.
                Scope: main repository and its own published worktrees only;
                  no foreign-repository writes, manual evidence/cache deletion,
                  cargo clean, private FIFO reads or submodule implementation.
                Contract: startup8/13 and SIGNOFF-REPAIR.11.4.3.1.10; protect
                  ignored proof-owned clusters with direct tracked citations
                  before guarded retirement. Preserve retained compiler/native
                  failure evidence and publisher/guest inputs and outputs.
                Acceptance: current cluster/fixture/bin/log census; frozen
                  independent eligible/kept identities and receipts; consumed
                  public --retire --confirm; exact removed-set/residue and kept
                  evidence checks; latest cleanup record/book/live/pointer sync,
                  per-leaf commit, empty untracked message brief, no needed jobs.
                Startup policy review: claim-verification byte-equal to its
                  authorized donor; README neutral body equal; containment guide
                  SHA2568f77fa39c9bcb9cfc43166259a627a6ced64682030088400b727dccc5d674a53
                  matches the 2026-09-21 local disposition. No policy migration.
                - [x] CAUSE/ownership: overdue startup8 maintenance at clean
                  b62796e9; standing guarded-retirement contract, no product bug.
                - [x] FIX/verified: public native census_pg_test_clusters.py
                  --retire --confirm exits0 after freeze; retirable0/removed0B,
                  residue294 exact. Initial overlapping zero-removal sweep is
                  preserved and excluded from signoff; the repeated sweep is
                  sequential. Sandbox ps denied; native visibility verified.
                - [x] NO REGRESSION: frozen/residue directory device/inode,
                  receipt SHA256, file counts and bytes exact across294 clusters
                  (256 reduced/38 whole cited); fixture census0 reducible;
                  no declared-depth strays in main/owned worktree. Six full
                  publisher/guest pins and FIFO0600 metadata exact, contents
                  unread. Independent rg/os.walk9753 cache bins55094112187B;
                  no checked logs. Prior dataset qualification reused, not rerun.
                - [x] LOCKSTEP: docs/ARTIFACT_CLEANUP.md latest-only timestamp,
                  annex-building, CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md,
                  MEMORY.md and frontier/index agree. make book0; derived pages
                  checked; no Rust/source/script change or lint/test claim.
                promotion: declined (routine maintenance of the standing
                  cleanup contract; no new cross-cutting lesson).
                Custody: target/cleanup_2026-10-21/frozen.json,
                  residue_and_evidence.json, bin_log_census.json and full logs.
                  Tracked public census producers reproduce the dispositions;
                  independent frozen captures are local historical evidence.
                  Next .20.6.3 only after clean per-leaf commit.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.24`
                Status: `done`
                Work unit: REASONBRAID-DOC-0283.
                Priority: continuity blocker before quarantine .20.6.4.1.
                Goal: retire only this session's idle computer-use diagnostic
                  runtime and requalify the native handoff boundary.
                Owned before mutation: clean a5d8449c/main ahead249, R0749
                  committed/all26 doctrines0/brief untracked0; native handoff
                  check consumed1 and lists four persistent CUA processes.
                Reproduce: read-only UI inventory leaves its persistent runtime;
                  native scripts/check_no_background_jobs.sh reports command-line
                  root matches for56276/56277/56443/56444, session
                  561e936a98a046c082d3cbf6d96c6b52, elapsed2h39. No test process
                  remains. Impact: handoff is not ready despite committed code.
                Root cause: the earlier inventory's CUA kernel/trusted-worker
                  runtime remains alive after the read-only query completes.
                  Keep the checker strict; no harness-name exclusion or unsafe
                  blanket kill. Use documented cua_repl reset lifecycle first.
                Scope/plan: freeze the actual failed native census under
                  target/peer_cua_handoff_2026-10-21/, verify exact owned ancestry,
                  reset this tool session, consume identity closure and native
                  handoff0; preserve original failure and all R0749 evidence.
                  No app/tab closure, foreign-repo writes or Rust/script mutation.
                Acceptance: positively observed owned IDs gone, no replacement
                  owned kernel left, native handoff prints OK, source/producer
                  and permanent status pins exact; focused book/docs/ledger
                  checks, live/task/pointer sync and clean per-leaf commit.

                Verified lifecycle: documented cua_repl.js_reset returns
                  js kernel reset; independent native readback finds all four
                  observed IDs absent/no repository-bound replacement. Unchanged
                  native handoff consumes0/prints OK; seven inherited-cwd/zero-
                  handle advisories do not change its verdict. Before/after actual
                  census and direct identity graph retained; no blanket signal,
                  app/tab-close command or checker change.
                - [x] REPRODUCE / CAUSE: actual handoff1/four positive native
                  identities/parent graph; read-only query's persistent kernel
                  outlives query completion. No verification job remains.
                - [x] FIX / VERIFIED: documented owner lifecycle closes four
                  identities/no replacement; identical native census0/OK.
                - [x] NO REGRESSION: original501 explicit source inputs/history15,
                  R0749 complete outer/ten command-log hashes and permanent5279B
                  status section recheck exact. No Rust/source/script mutation;
                  R0749 qualification reused, no new Rust/product result.
                - [x] LOCKSTEP: canonical answers/INDEX/book/live/task/pointer
                  synchronized; book generation/check/build/renderer690+0,
                  links/docpaths/runway/diff exit0. No rotation required;
                  permanent5279B status/G6/G7/G8 unchanged. Hooks check staged
                  closure; quarantine .20.6.4.1 follows clean commit/empty brief.
                  lockstep: README.md unchanged (objective/layout/commands).
                Promotion: docs/decisions/2026-10-21_read-only-diagnostics-still-need-runtime-closure.md
                  records the measured lifecycle boundary under the standing
                  no-background-job rule. Custody reset_verified.json and native
                  before/after/failed census under target/peer_cua_handoff_2026-10-21/.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.25`
                Status: `done`
                Work unit: REASONBRAID-DOC-0284.
                Goal: durably record the director's 2026-10-21 instruction to
                  pause at the next handoff-ready checkpoint and wait until
                  explicitly told to resume.
                Owned before change: clean1e5c13db/main ahead250, DOC-0283
                  committed/all26 doctrines0/brief untracked0/native handoff0.
                  Quarantine .20.6.4.1 remains pending; only its scoped reads
                  began, with no activation, source edit or verification job.
                Scope: pause pointer/frontier and live handoff records only.
                  Preserve all completed R0749/DOC-0283 source/raw/status pins;
                  no product, Rust/script, roadmap, README or book change.
                Acceptance: explicit durable wait-for-resume instruction,
                  pending/unstarted quarantine, focused document/ledger checks,
                  per-leaf commit, empty untracked brief, clean tree and native
                  handoff OK. Do not start another PNT unit after this commit.
                Promotion: declined (director execution instruction under the
                  existing continuity contract; no new technical lesson).

                - [x] DIRECTIVE / OWNERSHIP: explicit director pause on2026-10-21;
                  no quarantine activation/source mutation before this checkpoint.
                - [x] VERIFIED: document paths/book pages/ledger runway/diff
                  checks0; source501/history15/permanent5279B status exact.
                  Completed R0749 and diagnostic-runtime closure stay committed.
                - [x] LOCKSTEP: pause/explicit-resume condition in MEMORY.md,
                  CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md and task/index.
                  No product/interface/command change; book/ROADMAP unchanged.
                  lockstep: README.md unchanged (objective/layout/commands).
                  Finish commit/empty untracked brief/native handoff, then WAIT.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.26`
                Status: `done`
                Priority: P1 verification enabler after committed R0750 quarantine,
                  before plain replay; never alter the in-flight R0750 gate.
                Goal: remove unnecessary PG preparation requests without losing
                  any selected suite, required executable or supervised lifecycle.
                Finding/impact: scripts/run_pg_tests.sh builds all workspace bins
                  whenever its first argument is not --list, so --help/invalid
                  requests also enter preparation. During R0750 this phase reports
                  80m57s; the following effects Cargo command again compiles
                  rb_site/rb_server/rb_reconciler alongside administrative_effects.
                  This is observed duplicate target work, not a quantified saving
                  or a claim that the build is unnecessary for every suite.
                  R0750 native target samples bind both cohorts. A scoped search
                  of its ten selected test sources and their support directory
                  finds no workspace-binary spawn path (browser support is not
                  selected); published library/helper contracts still need review.
                  The wrapper's SIGNOFF-REPAIR.11.34 rationale protects profiles'
                  actual reasonbraid-extract dependency and must stay satisfied.
                Scope: public wrapper/runner argument and preparation interfaces,
                  existing PG Python controls, affected book/command guidance.
                  No Rust product, submodule, OS security or volume-policy change.
                Acceptance: immutable baseline and real wrapper/build spy,
                  matched ordinary script controls, native selected population
                  equivalence/source continuity, complete logs and per-leaf commits.
                  No timing claim from one run; preserve all required Rust gates.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.26.1`
                  Status: `done`
                  Work unit: REASONBRAID-REPAIR-0751.
                  Start: clean 2e7f0561/main ahead253, empty untracked brief,
                    native handoff exit=0; no R0750 jobs remain.
                  Scoped understanding: public wrapper, full runner lifecycle,
                    project_env preparation, existing PG controls, building annex
                    and SIGNOFF-REPAIR.11.34's published extractor requirement.
                    No Rust or preparation classification change in this child.
                  Design: the wrapper requests preparation explicitly from the
                    runner; parse/validate metadata first, then supervise the
                    unchanged workspace-bin build before cluster creation.
                    Preserve direct Python invocation without preparation and
                    test failure/signal/default/demo/selection behavior.
                  Custody: target/peer_pg_arguments_r0751/.
                  Goal: help/list and malformed suite/option requests finish
                    before requesting builds or creating a PG cluster.
                  Plan: freeze public wrapper/runner/controls; exercise the exact
                    unchanged wrapper with a task-local build spy (no expensive
                    invalid-input build), retain its erroneous build request;
                    repair only argument/preparation ordering, preserving normal
                    build/suite/demo/signal semantics and all raw diagnostics.
                  Acceptance: original red/matched green metadata/refusal controls,
                    no-build/no-cluster proofs, existing PG/script controls,
                    book/live/canonical sync and clean per-leaf commit.
                  - [x] **ROOT CAUSE (WHY + WHERE)** — shell first-argument guard
                    builds before Python validation for help, later-position list
                    and malformed requests. Exact original wrapper/compiler-spy
                    corpus exit=1: Ran 8 tests; FAILED (failures=7). First-position
                    list passes; seven failures record the actual full build
                    request, with no real compiler or PostgreSQL start.
                  - [x] **ADDRESSED (verified)** — explicit wrapper preparation
                    after parsing/validation, unchanged full build before cluster,
                    supervised owned child and signal handlers before preparation.
                    python3 -B scripts/project_env.py python3 -B -m unittest
                    scripts.tests.test_pg_runner exit=0: Ran 29 tests; OK.
                    Nine wrapper controls cover metadata/refusals and actual
                    valid-build request/status43; inventory names/inodes exact.
                    Actual preparation SIGTERM returns130/child reaped/group
                    absent/handlers restored; successful dispatch is mocked.
                  - [x] **NO REGRESSION** — all15 original lifecycle controls
                    retain exact ASTs and pass; non-main runner definitions and
                    suite-dispatch suffix exact (Python source verification exit=0).
                    Selected/default/deduplicated/demo/port and build failure
                    statuses covered. Exactly two intended wrapper inputs differ
                    from R0750; other503 inputs/history3 exact. Initial overbroad
                    identity assertion exit=1 finds these expected two; explicit
                    corrected expectation exit=0. No Rust/product change or new
                    Rust integration result claimed; .26.2 owns native equivalence.
                  - [x] **SCRIPT CONTROLS** — python3 -B scripts/project_env.py
                    python3 -B scripts/check_script_controls.py exit=0:
                    SCRIPT-CONTROLS: OK — 5 modules pass, test_ci_browser.py,
                    test_ci_env.py, test_ci_scanners.py, test_pg_runner.py and
                    test_pg_runner_live.py. Shell/Python syntax exit=0.
                  - [x] **CLAIM / CUSTODY** — current nine wrapper controls on
                    isolated exact original sources exit=1: Ran 9 tests;
                    FAILED (failures=7), same seven intended assertions; two
                    list/valid-build positives pass. Original eight methods exact.
                    Complete baseline/falsifier/current logs and producer pins
                    under target/peer_pg_arguments_r0751/. Native handoff exit=0,
                    handoff: OK; all required jobs consumed. Permanent5278B
                    status snapshot exact. No valid-run timing claim.
                  - [x] **LOCKSTEP** — canonical answers/INDEX/Knowledge Map,
                    building annex/live/task/index/resume aligned; make book
                    exit=0, renderer691/0 missing anchors, spelling42 pages,
                    links/docpaths/runway/diff exit=0. Protected .11.34 extractor
                    rationale and original b5f40b6c diff reviewed; full binary
                    preparation retained for every valid wrapper run.
                    lockstep: README.md unchanged (objective/layout/standard commands).
                    Frozen ROADMAP unchanged. .26.2 only activates after clean
                    per-leaf commit; scoped preparation is not implemented here.

                - ID: `PEER-COLLAB.4.3.2.2.2.3.26.2`
                  Status: `done`
                  Goal: qualify preparation scoped to R0750's ten selected suites;
                    retain a conservative full build for unqualified selections.
                  Plan: recover their public test/library launch contracts and
                    required executable paths; baseline the exact preparation
                    requests before changing them. Narrow only a proven group,
                    protect profiles/extractor and every other binary requirement,
                    preserve selection/default/demo/admission/lifecycle behavior.
                    Do not derive a classification merely from text searches.
                  Acceptance: matched build-plan/refusal controls and native
                    selected population equivalence against committed R0750;
                    required-binary presence/absence falsifiers, unchanged Rust
                    inputs, complete output and native closure; docs/one commit.
                    Split further before changes if qualification grows unsafe.
                  Split2026-10-22: contract recovery, bounded implementation and
                    native equivalence are separate commit units. No classification
                    or preparation change before .1's public-contract evidence.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.26.2.1`
                    Status: `done`
                    Work unit: REASONBRAID-DOC-0286.
                    Start: clean164fdac1/main ahead254, empty untracked brief,
                      native handoff exit=0; R0751 checks fully consumed.
                    Goal: recover each selected suite's public launch/fixture
                      contracts and required executables, freeze the unchanged
                      valid-run preparation requests and define bounded proof.
                    Scope: R0750's exact ten suites/286 named results, public
                      support/library construction and published external-worker
                      requirements; no submodule implementation inspection.
                    Acceptance: explicit per-suite evidence, same-volume source/
                      producer pins and real wrapper build-spy baseline; identify
                      required-artifact presence/absence controls before mutation.
                      No classification from grep alone, Rust mutation or new
                      native Rust result. Book/live/canonical lockstep and commit.
                    - [x] **SCOPE / CONTRACTS** — ten per-suite constructor/public
                      library/module contracts and R0750's exact286 named results
                      mapped in the canonical record. Installed public Cargo
                      target metadata/help exit=0; official target-selection
                      contract distinguishes package binaries from workspace-wide
                      preparation. Metadata normalized for own server package;
                      no submodule implementation inspection. Profiles' published
                      worker_path/required-worker assertion remains protected.
                    - [x] **BASELINE (verified)** — exact current wrapper with
                      ordinary local compiler spy, capture_preparation.py exit=0:
                      16 cases/16 exact full locked build requests/status43;
                      cluster names/inodes exact, no real compiler/PG start.
                      Cases: each ten singly, combined ten, profiles, mixed
                      authority/profiles, CLI, default and explicit demonstration.
                    - [x] **CLAIM / CUSTODY** — independent baseline/source
                      verification exit=0: 507 own inputs exact, retained286
                      reference populations exact. Durable behavior producers are
                      the named164fdac1 wrapper and ordinary compiler-spy controls;
                      custody helper only orchestrates invocations. Complete
                      records under target/peer_pg_preparation_contracts/.
                      Controlled worker-absence and matched two profiles native
                      positives/negatives are REQUIRED in later children, not
                      claimed here. No preparation/code change or timing claim.
                    - [x] **LOCKSTEP** — make book exit=0; renderer691/0,
                      spelling42 pages, links/docpaths/runway/diff exit=0.
                      Native handoff exit=0: handoff: OK. Canonical answers/INDEX,
                      derived Knowledge Map, building annex, live/task/index/
                      resume aligned; permanent5278B snapshot exact.
                      lockstep: README.md unchanged (objective/layout/standard commands).
                      Frozen ROADMAP unchanged. Implementation .26.2.2 only
                      activates after this clean per-leaf contract commit.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.26.2.2`
                    Status: `done`
                    Work unit: REASONBRAID-REPAIR-0752.
                    Start: clean47b567b4/main ahead255, empty untracked brief,
                      native handoff exit=0; DOC-0286 contract/baseline consumed.
                    Implementation boundary: explicit nonempty selections from
                      the ten reviewed server targets, no demonstration; valid
                      unqualified/remapped/default/demo requests retain the full
                      build. CLI-invalid names keep early refusal; the selector
                      is conservative if called with unknown/removed targets.
                      No Rust/product/PG lifecycle change.
                    Custody: target/peer_pg_preparation_r0752/.
                    Earlier progress:38 focused Python controls and five derived script
                      modules consume exit=0;12 selected no-build subcases and46
                      actual wrapper fallback cases. Same current producer on
                      exact isolated original source reproduces12 intended
                      extra-build failures. Candidate506 inputs frozen;504
                      unchanged, only runner/test module intended changes.
                      Native selected runner59438 owns target/pg-tests/run-yzldkv__,
                      port54501, administrative_effects active. Its first Cargo
                      test preparation finishes1.05s (not an overall timing claim).
                      Controlled R2_WORKER_BIN is absent; full286 equivalence,
                      readbacks/native closure and profiles worker proof pending.
                      Collector81947 holds numbered command-log descriptors and
                      copies completed logs into custody across supervisor cleanup;
                      byte custody only, not a native gate verdict. Consume both
                      jobs and use the unchanged R0750 readback reader before the
                      implementation checkpoint; remaining qualification stays .3.
                    Checkpoint: component implementation and complete selected286
                      population are now verified. Commit before the longer
                      protected-worker qualification, per director instruction;
                      that proof remains REQUIRED under active .3.
                    - [x] **ROOT CAUSE (WHY + WHERE)** — valid reviewed selections
                      unconditionally requested the extra full workspace build.
                      Exact original wrapper/compiler-spy control exit=1:
                      Ran 1 test; FAILED (failures=12), ten suites/combined/
                      duplicate combinations at their intended extra-build
                      assertion. No real compiler or PostgreSQL in that baseline.
                    - [x] **ADDRESSED (verified)** — explicit scoped decision;
                      nonempty reviewed server mapping/no demo only. Valid
                      unqualified/remapped/mixed/default/demo requests keep full
                      preparation; invalid CLI names retain early refusal and
                      the selector is conservative for unknown/removed targets.
                      python3 -B scripts/project_env.py python3 -B -m unittest
                      scripts.tests.test_pg_runner exit=0: Ran 38 tests; OK.
                      Real wrapper12 selected/46 fallback cases covered.
                    - [x] **NO REGRESSION** — original15 lifecycle control ASTs/
                      existing helper definitions and full cluster/dispatch/
                      cleanup suffix exact (Python source verification exit=0).
                      All66 native effects names exactly match R0750, all four
                      bounded readbacks qualify with its same falsified reader:
                      test result: ok. 66 passed; 0 failed; 0 ignored;
                      reader exit=0. Full selected runner59438/collector81947
                      exit=0:286 passes in ten unfiltered suites, every exact
                      named outcome matches R0750. No Rust/product mutation.
                      Both protected profiles worker requirements remain in .3,
                      not dropped or claimed complete at this checkpoint.
                    - [x] **SCRIPT CONTROLS** — current isolated-wrapper producer:
                      python3 -B scripts/project_env.py python3 -B
                      scripts/check_script_controls.py exit=0:
                      SCRIPT-CONTROLS: OK — 5 modules pass (CI browser/environment/
                      scanners, PG unit and live PG lifecycle). Shell/Python
                      syntax exit=0. Exact script copies use local roots with
                      quotes, so unrelated gate cleanup cannot alter inventories.
                    - [x] **CLAIM / CUSTODY** — same current v2 selected producer
                      on exact isolated original sources exit=1: Ran 1 test;
                      FAILED (failures=12), all intended assertions. Initial
                      caption reader refuses a duplicate traceback/source phrase
                      count; corrected terminal-caption verification exit=0.
                      Launch506/component-v1 bank retained; fixture refinement
                      separately requalified38/5, all505 actual native runtime
                      inputs unchanged. fixed_v2_inputs.json binds current
                      component and runtime sources; effects/readbacks retained.
                      Native receipt/data/port positively corroborated exit=0;
                      initial relative-path expectation refused actual runtime
                      absolute argv, corrected against repository-derived root.
                      Ten raw logs occur once in669771B outer; source505/native
                      runtime/current506 component/history3 exact. Native12
                      sampled IDs/collector absent,54501 refused61, successful
                      cluster/postmaster.pid absent; native handoff exit=0.
                      Both gate/custody results consumed; worker proof remains .3.
                    - [x] **LOCKSTEP** — make book exit=0; renderer691/0 missing
                      anchors, spelling42 pages, links/docpaths/runway/diff
                      exit=0. Book/live/current canonical/INDEX/task/index/
                      resume aligned with native qualification pending.
                      lockstep: README.md unchanged (objective/layout/standard commands).
                      lockstep: KNOWLEDGE_MAP.md unchanged (published generator exit=0; no new canonical source).
                      Frozen ROADMAP and permanent5278B status exact. This is
                      the implementation checkpoint; parent .26.2 stays active.
                    Goal: implement only the preparation plan qualified by .1,
                      with conservative full preparation for unqualified/default/
                      demonstration selections and protected extractor consumers.
                    Acceptance: ordinary matched build-plan/refusal controls,
                      required-artifact falsifiers, unchanged Rust inputs and
                      focused script/native lifecycle checks; book/live/canonical
                      sync and per-leaf commit. Start the required native gate
                      only after its population/source/artifact custody is ready.

                  - ID: `PEER-COLLAB.4.3.2.2.2.3.26.2.3`
                    Status: `done`
                    Work unit: REASONBRAID-DOC-0287.
                    Worker-proof start: clean05caca30/main ahead256, empty
                      untracked brief and native handoff exit=0. Use the existing
                      public runner lifecycle: full locked workspace-bin
                      preparation, then the two exact profiles controls with
                      present and deliberately missing R2_WORKER_BIN paths.
                      Four targeted cases only; retain intentional failures,
                      exact-one-test summaries and complete raw output. Freeze
                      the prepared worker before cases and verify bytes/source
                      after each; no artifact moves/deletions or submodule
                      implementation access. Parent closes only after this proof.
                    Worker-proof job98757 consumed exit=0: full preparation
                      exit=0, both exact real-worker cases exit=0/one passed;
                      both controlled missing-worker cases exit=101/one failed
                      at required-worker assertion8796. Each filters187 others;
                      this is not a full profiles suite. Complete raw output,
                      worker/source pins and native closure independently qualify.
                    Selected runner59438 and collector81947 already consumed0:
                      full286 exact outcomes/ten complete raw logs, source505/
                      current506 component/history3 and four readbacks agree.
                      target/pg-tests/run-yzldkv__/54501 closed:12 sampled IDs/
                      collector absent/refused61/cluster removed/native handoff0.
                      Records: selected_pg_verified.json, selected_native_closed.json,
                      fixed_v2_inputs.json in target/peer_pg_preparation_r0752/.
                    Hook interruption investigation: initial native commit21093
                      exits1 after seven green checks; shell reports SIGTERM15
                      on doctrine driver, before LESSON-PROMOTION verdict. No
                      commit created. Own native process/log observation and
                      isolated check reproduction here; do not infer a doctrine
                      breach or bypass the installed hook. P2 .27 owns remaining
                      signal attribution after P1 repairs. Native handoff0 finds
                      no leaked project process; source checks remain exact.
                    Full native gate retry43845 finishes exit=1:25 green,
                      PROJECT-SPECIFIC correctly refuses ambiguous shorthand
                      profiles.rs plus line8796 (two tracked files). Correct the new leaf
                      citation to the full root-relative test source before
                      retrying installed hooks. No signal recurrence; isolated
                      LESSON-PROMOTION46157 exit=0. .27 retains unknown sender.
                    Lockstep maintenance: public runway check exits1 because
                      LIVE_STATUS has1307B headroom against historical p901860B.
                      Own its normal lossless rotation here before final commit;
                      use the published plan/apply/check, preserve the permanent
                      snapshot exactly and retain the Git reconstruction notice.
                    Durable replay scope: archive the exact qualified driver and
                      its consumed506 input records under this tree's artifacts.
                      Verify byte identity/JSON consumer equivalence before
                      publication; document copying them to the expected local
                      target path at the named implementation. These are frozen
                      replay producers, not a new general verification interface.
                    Goal: consume complete native selected-population equivalence
                      and artifact requirements from .2 before closing .26.2.
                    Acceptance: actual gate exits, exact per-suite names/counts
                      against R0750, complete logs/source/artifact pins, native
                      sampled identity/port/cluster closure; final book/live/
                      canonical qualification and per-leaf commit. No timing
                      saving or absent-artifact claim without matched evidence.

                    - [x] **REPRODUCE / ISSUE** — R0752 checkpoint correctly
                      leaves the two required profiles consumers unqualified;
                      worker_proof_verified.json binds actual driver98757 exit=0
                      and all four native case outcomes, not a grep/skip.
                    - [x] **ROOT CAUSE (WHY + WHERE)** — public worker_path and
                      require_extraction_worker contract needs the other package's
                      binary. Both exact missing cases exit=101, one failed at
                      crates/reasonbraid-server/tests/profiles.rs:8796 naming
                      the controlled path;187 filtered
                      each. Positive counterparts exit=0, one passed each.
                    - [x] **FIX / ADDRESSED (verified)** — full workspace-bin
                      preparation exit=0; matched present/missing paths under the
                      public owned runner, no existing binary moved/deleted.
                      Driver98757 exit=0, qualified=true; native one-test names/
                      summaries and all four raw logs independently verified
                      exit=0. Exact executed8557B driver and506 consumed input
                      records archived, byte/AST projection equivalence exit=0.
                    - [x] **NO REGRESSION** — current506 source/control inputs,
                      native505 inputs/history3 exact after each case; prepared
                      worker11636456B/SHA/mode0700 exact. Selected runner59438/
                      collector81947 exit=0;286 exact R0750 named outcomes, ten
                      unfiltered suites, four readbacks via unchanged reader0.
                      R0752 focused38/five derived modules remain qualified on
                      unchanged inputs; no Rust/product/runner-entrypoint change.
                      Four raw case logs match numbered retained logs and occur
                      once in3609B outer. Native9 sampled IDs absent/56625
                      refused61/postmaster absent/stopped fixture retained;
                      native handoff exit=0. Not a full profiles-suite result.
                    - [x] **LOCKSTEP** — make book exit=0; renderer691/0 missing
                      anchors, spelling42 pages, links/docpaths/derived pages/
                      diff exit=0. Canonical/INDEX/live/task/frontier/resume and
                      frozen replay instructions align. Public live-status
                      rotation plan/apply exit=0:15 records retired/18 kept,
                      lossless Git retrieval notice/permanent snapshot preserved.
                      lockstep: README.md unchanged (objective/layout/standard commands).
                      lockstep: KNOWLEDGE_MAP.md unchanged (published generator; same canonical sources).
                      Frozen ROADMAP/permanent5278B snapshot exact. Parents
                      .26.2/.26 complete; plain .20.6.4.2 pending until clean commit.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.27`
                Status: `pending`
                Priority: P2 continuity diagnostic after P1 administrative repairs;
                  escalate immediately if native hooks are repeatedly interrupted.
                Goal: attribute unexpected native doctrine-driver termination.
                Reproduction: DOC-0287 native git commit session21093 exits1 after
                  seven green checks; shell reports Terminated:15 on the driver,
                  before LESSON-PROMOTION verdict. No commit or doctrine failure
                  result is produced. Focused same-stage check46157 exits0 and
                  native handoff34832 exits0; narrow native system log97137 exits0
                  without an attributable event. Signal sender/root cause unknown,
                  not an established product or gate-logic defect.
                Retry: full native gate43845 finishes exit1 without a signal;
                  all25 other checks pass, positional-reference check correctly
                  refuses this slice's ambiguous new citation (corrected here).
                  Independent native cwd observation distinguishes a concurrent
                  other-checkout gate; no signal attribution follows from it.
                Impact: lost commit attempt; no source/evidence loss or leaked
                  project process observed. Installed hooks must never be bypassed.
                Plan: consume full native retry output; retain exact stage/actual
                  exits and capture signal provenance if the interruption recurs.
                  Recover supported host signal-observation access before changing
                  process supervision. No speculative gate/timeout weakening.
                Acceptance: evidence-backed sender/cause or a reproducible owned
                  supervision defect, verified correction and unchanged doctrine
                  controls/native handoff. A successful retry alone is not a root
                  cause. Custody: target/peer_pg_preparation_r0752/doc0287_*.log.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.28`
                Status: `done` — REASONBRAID-REPAIR-0754.
                Work unit: REASONBRAID-REPAIR-0754.
                Started2026-10-23 from clean ea1011f8/main ahead259, all26
                  prior hooks0/empty untracked brief/native handoff0. Public
                  checker/classifier/self-test, SCRIPT-CONTROLS derivation and
                  building-annex contract reviewed; no Rust/product change.
                - [x] ROOT CAUSE: original bash scripts/check_no_background_jobs.sh
                  returns restricted rc=0/native rc=1 over13 known jobs; exact
                  paired outputs retained. Original10123B SHAa365e434 equals
                  ea1011f8. Unchecked SNAP/LSOF assignments classify failed reads
                  as empty. Final12-method corpus on original: Ran 12 tests;
                  FAILED (failures=10); rc=1, two healthy positives. Original help
                  omits Usage/Exit due its fixed line40 cutoff. Full raw logs:
                  original_final_controls.log/original_help.log.
                - [x] FIX: status checks, own process row and exact read-only
                  descriptor9 visibility before classification. FD opens after
                  self-test children start and closes on observation outcomes;
                  unavailable/unusable means3 UNVERIFIED. Existing classifier/
                  helpers byte-exact, full leading-comment help now includes
                  Usage/Exit. No permission, host policy or exclusion change.
                - [x] ADDRESSED: python3 -B scripts/project_env.py python3 -B
                  docs/tasks/artifacts/peer-collab/handoff_visibility_native.py
                  --hold-for-control → QUALIFIED, rc=0 (26244), on final source.
                  Native own ps0, clear0/self-test0/known-holder1/after-reap0;
                  actual child1830 PID/start and file visibility positive.
                  Restricted public checker rc=3 while before/after lifetime
                  matches; holder exits0. Complete native-b9ri7icl/result.json,
                  actual RPC/brackets complete_pair.json/source verified_final.json.
                  A prototype compared whole ps text while the Python path
                  changed; controller window45s expired/driver1/holder0 reaped.
                  Failed native-nestqkez is retained; fresh corrected pair passes.
                  No host-defect or exhaustive-history attribution.
                - [x] NO REGRESSION: python3 -B scripts/project_env.py python3 -B
                  -m unittest discover -s scripts/tests -p test_handoff_visibility.py
                  → Ran 12 tests; OK; rc=0 (64404), zero skips. Includes
                  process-group absence and
                  failed-self-test fixture cleanup. Original same corpus41065
                  consumes1/10 desired failures. Native Bash3.2 syntax/help and
                  existing five real-process shapes pass; code source pins
                  remain exact after native qualification. No Rust files changed.
                - [x] LOCKSTEP: make book → HTML book written, rc=0.
                  MEMORY.md/CHANGELOG.md/DEV_NOTES.md/LIVE_STATUS.md, canonical/
                  INDEX/book/derived pages and this tree/index aligned.
                  Generation/check0, renderer692/zero missing, spelling42 pages0,
                  links/docpaths/runway/diff0. Complete permanent status snapshot
                  byte-exact; G6/G7/G8 and frozen ROADMAP unchanged. README
                  objective/layout/commands reviewed unchanged. Installed hooks/
                  per-leaf commit precede .29. First hook rc=1 only because
                  compressed evidence lacked standard output signatures; all25
                  other doctrines pass. Literal invocations/results now replace
                  that shorthand; no code/source-input or gate-rule change.
                Containment: runway1394B below measured p901961B; public79th
                  rotation consumes0, retires31/keeps70 at75936B, headroom20064B.
                  Independent literal bytes reconstruct all94606B working input;
                  retired18671B occurs once in exact92745B HEAD. All101 records
                  accounted for; footer identity/hash from Git and permanent
                  status bytes unchanged. rotation_verified.json retained.
                promotion: declined (a duplicate fact card is unnecessary;
                  existing answerable handoff record and INDEX gain the verified
                  repair, exit contract and replay method).
                Priority: P1 gate truth; performed after committed R0753,
                  before adjacent confirmation.
                Goal: make the handoff census refuse when process visibility is
                  unavailable rather than declaring a false clean workspace.
                Reproduction2026-10-22 during R0753: default sandbox invocation
                  exits0/prints handoff OK while required PG/compiler/library/
                  collector jobs are running. Native same-script invocation
                  exits1 and names13 actual project processes. Own-PID ps probe
                  independently refuses EPERM in the sandbox and passes native.
                Original why/where: scripts/check_no_background_jobs.sh suppressed
                  ps stderr, assigned failed SNAP/LSOF commands without checking
                  status, then classified empty data as no blocking processes.
                  set -uo pipefail does not abort the failed assignments.
                Impact: false safe-to-clear claim under restricted execution;
                  native current R0753 evidence remains required and valid.
                Scope: only this repository's handoff census/controls/docs;
                  no permission bypass, host-policy or foreign-repo changes.
                Acceptance: exact original known-job false-green control;
                  refusal on denied/unusable ps or handle census with explicit
                  unverified result; native owned-job positive still blocks and
                  native empty handoff succeeds; all existing self-test cases
                  and relevant Python controls remain green. Verify complete
                  output/actual exits and lifecycle cleanup, book/live/canonical
                  alignment, focused gate and one per-leaf commit.
                Custody: target/peer_plain_replay_r0753/repair/
                  handoff_sandbox_while_running.log and
                  handoff_native_while_running.log. Canonical:
                  docs/decisions/2026-10-22_handoff-census-requires-process-visibility.md.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.29`
                Status: `done` — REASONBRAID-DOC-0289.
                Work unit: REASONBRAID-DOC-0289.
                Custody: target/cleanup_2026-10-23/.
                Started2026-10-23 from clean4106de7a/main ahead260; brief0/
                  untracked, all26 prior hooks0 and repaired native handoff0.
                  Cleanup record, SIGNOFF-REPAIR.11.4.3.1.10, public guard help,
                  last .23 proof and building-annex contract reviewed.
                - [x] ROOT CAUSE: prior record2026-10-21T14:07:59+02:00 is
                  over24h old. Public native census81218 rc=0: retirable: 0;
                  kept: 299, within main/one owned worktree. Fixture census82214
                  rc=0: reducible: 0; kept whole: 43. Independent freeze53462
                  rc=0: FROZEN 299 clusters;6 pins exact; FIFO metadata only.
                  All43 whole clusters cited;256 already reduced. Complete
                  per-directory identities/receipt hashes/file-count/byte banks
                  agree with the public per-cluster table before any act.
                - [x] ADDRESSED: python3 -B scripts/project_env.py python3 -B
                  scripts/census_pg_test_clusters.py --retire --confirm →
                  residue verified: 299 cluster(s) remain, 0 bytes removed;
                  rc=0 (91369), after the completed freeze/native visibility.
                  Independent residue60098 rc=0; all299 directory/receipt/count/
                  byte banks and six publisher/guest hashes exact. FIFO0600
                  device/inode/mode exact without reading content. Five new
                  retained clusters since .23 are cited; no prior path missing.
                  Declared depth2 stray reach: target/own-worktree target, none.
                - [x] NO REGRESSION: independent rg --files --hidden --no-ignore
                  -0 -g '*.bin' -g '*.log' per recorded cache root and scandir
                  sets agree, inventory23735 rc=0. Main9765 plus own-worktree745
                  bins =10510 components/62894028318 logical bytes, all kept;
                  zero cache-root logs. Top-level2607 logs kept without a
                  qualified standalone-log disposition. No manual cache/log/
                  cluster deletion, cargo clean or foreign-repository write.
                  Native own-PID visibility positive and main postmaster names
                  absent; no unbounded process-history or physical-space claim.
                - [x] LOCKSTEP: make book → HTML book written, rc=0.
                  MEMORY.md/CHANGELOG.md/DEV_NOTES.md/LIVE_STATUS.md, latest-only
                  docs/ARTIFACT_CLEANUP.md, book and tree/index aligned. Pages
                  generation/check0, renderer692/0 missing, spelling42 pages0,
                  links/docpaths/runway/diff0. Complete permanent status bytes
                  unchanged, G6/G7/G8 and frozen ROADMAP unchanged. Installed
                  hooks/per-leaf commit precede .30. README commands/layout/
                  objective reviewed unchanged; no tracked code changed.
                promotion: declined (routine guarded maintenance follows the
                  existing SIGNOFF-REPAIR.11.4.3.1.10 contract; latest-only record
                  and this leaf retain its date, dispositions and method).
                Final receipt: target/cleanup_2026-10-23/residue_and_evidence.json;
                  full frozen/residue/source/bin-log banks and complete guard
                  outputs retained. Cleanup completed2026-10-23T06:03:45+02:00.
                Priority: due daily maintenance after P1 .28, before longer
                  adjacent replay confirmation. Last cleanup2026-10-21; current
                  local date2026-10-23. No deletion while verification is live.
                Goal: perform the standing guarded artifact cleanup and overwrite
                  the latest-only cleanup record without losing proof custody.
                Scope: own repository/owned published worktrees; public cluster
                  and retained-fixture censuses, safe bin/log inventory. Preserve
                  all cited failures, immutable replay/source/readback producers,
                  publisher/guest inputs and FIFO metadata without content reads.
                  No cargo clean, manual cluster deletion, host cache alteration,
                  ambiguous deletion or foreign-repository writes.
                Acceptance: freeze identities/receipts/counts/bytes, classify
                  eligibility using the public guards, consume --retire --confirm
                  only after the freeze, prove exact removal/residue/kept pins;
                  record strays and retain any uncertain artifact. Update
                  docs/ARTIFACT_CLEANUP.md, book/live/task/pointer; focused doc
                  gates, one per-leaf commit/empty brief/native handoff0.
                Contract: startup8/13 and SIGNOFF-REPAIR.11.4.3.1.10; the prior
                  .23 proof supplies the previous protected population, not a
                  new deletion authorization or an assumed current count.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.30`
                Status: `done` — REASONBRAID-DOC-0290.
                Work unit: REASONBRAID-DOC-0290.
                Started2026-10-23 from clean c898f6e8/main ahead261, brief0/
                  untracked/all26 hooks0/native handoff0. Original .11.44 ruling,
                  DOC-0208 closure in the qualification review, DOC-0209 engine
                  order, status rows and public plan/status gate reviewed.
                Scope: obsolete preamble and matching review-tense wording;
                  preserve all status cells and G6/G7/G8 rows exactly.
                - [x] ROOT CAUSE: .11.44/REPAIR-0566 deliberately authored the
                  pre-closure frame; DOC-0208's recorded2026-09-29 bug-bar exit
                  and DOC-0209's subsequent engine order contradict its present
                  tense now. Baseline LIVE_STATUS_before.md equals git show
                  c898f6e8:LIVE_STATUS.md, rc=0; relevant record/book/rows read.
                - [x] ADDRESSED: current qualification/remaining limits replace
                  until-review-closes framing; seven row verbs become historical
                  re-examined. Actual invariant script rc=0: Final14 status
                  pairs/existing dated entries exact; only7 review-tense row
                  changes; G6/G7/G8 rows exact. No status value or release gate
                  promotion. Book About the review states the same distinction.
                - [x] NO REGRESSION: make book → HTML book written, rc=0;
                  generation/check0, renderer692 headings/0 missing, spelling42
                  pages0, links/docpaths/runway/diff0. No tracked code change.
                  Saved verified.json pins before/after sections; literal row
                  comparison to Git preserves all14 area/status pairs and every
                  prior dated entry apart from this new event.
                - [x] LOCKSTEP: MEMORY.md/CHANGELOG.md/DEV_NOTES.md/
                  LIVE_STATUS.md, book, this tree/index and new answerable .32
                  discovery record/INDEX aligned. Source/card factual scope is
                  pure detector only; public staged-CLI reproduction still due.
                  .31 and P1 .32 both owned/scheduled, never inert findings.
                  README commands/layout/objective unchanged; frozen roadmap
                  untouched. Installed hooks/commit before next P1 .32.
                Promotion: .32's new answerable decision/fact record makes the
                  reproduced root-coverage finding retrievable. The temporal
                  correction uses existing closure/engine-order records.
                Custody: target/status_framing_doc0290/.
                Priority: P2 documentation truth; after P1 .28/due cleanup .29,
                  before the longer adjacent replay confirmation.
                Goal: reconcile LIVE_STATUS.md's preamble with its recorded
                  corrective-review closure without inventing phase completion.
                Reproduction: the permanent preamble says the table holds until
                  the review closes and phases return Done when it requalifies
                  them, while its review row and README record closure2026-09-29.
                Root/history: SIGNOFF-REPAIR.11.44/REPAIR-0566 deliberately wrote
                  the temporary framing before closure; DOC-0208 later closed the
                  review at its bug bar. This temporal difference distinguishes
                  the earlier correct ruling. Current qualification limits and
                  phase statuses must be read from canonical gate/book records.
                Impact: stale explanation of the present, not evidence that any
                  phase or release gate is complete. This component preserves the
                  snapshot unchanged and schedules the wording repair explicitly.
                Acceptance: check the closure/gate/book records, replace only
                  obsolete temporal framing with supported current language;
                  preserve status values unless their own evidence warrants a
                  change. Focused plan/status/book/doc checks, live/task/pointer
                  lockstep, one per-leaf commit and native handoff0.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.31`
                Status: `done`
                Work unit: REASONBRAID-DOC-0291.
                Startup: clean main35e0c33a,263 ahead; installed hooks, brief0
                  untracked and native handoff rc=0. Read overview, retirement
                  chapter, Part3 completion, original design/R0743 contract and
                  current role-admin/middleware/retirement-control surfaces.
                  Own only overview truth and supporting book/live/task record;
                  retain all actual qualification and human-retirement limits.
                Priority: P2 book truth; immediately after .32, before the
                  longer adjacent replay confirmation. No pivot while dirty.
                Goal: reconcile the roadmap overview's retirement capability
                  row with shipped mechanisms and their qualification limits.
                Reproduction: roadmap.md says its first two agent requirements
                  are built, yet the second row's Missing cell still lists fresh
                  retired-role refusals and waiting-item settlement. Completed
                  PARTICIPATION.3.2.3/.3.3/.3.4 and retirement.rs controls cover
                  those mechanisms; DOC-0257's later R0743 section qualifies the
                  repaired committed-consequence settlement. Remaining foreign-
                  caller lifetime races and human-retirement deferral must stay
                  explicit rather than turning this into an all-actions claim.
                Root/history: staged capability prose was retained after its
                  implementation; .3.4's book pass changed authority/glossary/
                  index, leaving the overview's old Missing wording. Check the
                  exact row blame and canonical qualifications before editing.
                Impact: readers cannot distinguish unbuilt mechanisms from
                  remaining correctness qualification in the overview.
                Acceptance: source/canonical/control mapping for this one row;
                  move only supported shipped behavior into What works today,
                  retain all genuine gaps and avoid global retirement-safety
                  promotion. Align introductory wording if needed; book/pages/
                  spelling/links/gate checks, live/task/pointer sync and one
                  per-leaf commit before adjacent replay confirmation.
                - [x] **REPRODUCE / ISSUE** — original overview row/intro at
                  Git35e0c33a saved in target/retirement_overview_doc0291/;
                  actual blame072020197 is the R0677 settlement commit, with
                  R0676 fresh refusals already8be25869 and DOC0258 book pass
                  later86553c77. Missing wording survived implementation.
                - [x] **ADDRESSED** — one capability row/intro corrected;
                  source mapping covers early HTTP gate, tenant-bound revoke/
                  quarantine, derived sender state and restricted thread
                  consequence. Remaining queued-write qualification, human
                  deferral, separate commits and incomplete-cleanup retry stay
                  explicit. R0743 result is historical, no new PG run claimed.
                - [x] **NO REGRESSION** — independent verified.json confirms
                  every other table row exact, nine pinned detailed/source/
                  control inputs unchanged; permanent status section/old dates
                  exact. make book rc=0, renderer692/0, spelling42/links rc=0.
                  No tracked code or Rust change and no phase/status promotion.
                - [x] **LOCKSTEP** — book roadmap, existing answerable R0743
                  record, CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md, MEMORY.md,
                  docs/TASK_TREE.md and task updated; the canonical section
                  promotes this bounded lesson. README surfaces unchanged.
                  Per-leaf commit/brief0/native handoff precede adjacent replay.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.32`
                Status: `done`
                Work unit: REASONBRAID-REPAIR-0755.
                Startup: clean main48633dc3,262 ahead of origin/main; message
                  file0/untracked and native handoff rc=0. Own this detector,
                  its staged canonical-root input, focused controls and book
                  contract; no Rust change. Public original CLI reproduction
                  and prior historical-reference adjudication precede repair.
                Priority: P1 gate truth; immediately after clean .30, before
                  P2 overview .31 and longer adjacent replay confirmation.
                Goal: make plan/status frontier detection cover the project's
                  current task-tree roots while preserving legitimate history.
                Reproduction2026-10-23 at c898f6e8: actual breaches() reports the
                  SIGNOFF-REPAIR.11.44 moving-work sentence but returns an empty
                  list for the equivalent PEER-COLLAB.4.3.2.2.2.3.30 sentence;
                  both name real task-tree leaves. Version0.4.1 stays admitted.
                  Native/public staged-CLI reproduction remains required; this
                  finding currently qualifies the pure detector only.
                Why/where: scripts/check_plan_states_targets.py LEAF hardcodes
                  SIGNOFF-REPAIR/PARTICIPATION/PHASE prefixes. The universal
                  no-frontier-copy rule outlived its hand-maintained root list.
                Impact: a current peer frontier can be copied into the frozen
                  plan or live status without this detector reporting it.
                Scope/acceptance: preserve original detector/actual public CLI
                  falsifier; census staged tree roots and current legitimate
                  historical references before extending coverage. Derive root
                  membership from a canonical source instead of adding one more
                  hardcoded prefix. Prior .11.44 deliberately kept the stable
                  RB-SEED original-census reference: recover/adjudicate that
                  distinction rather than silently rewriting its rule. Existing
                  refused/admitted controls, real current-root refusals, version/
                  section/path negatives and scoped historical positives must
                  qualify. No gate bypass, unfreezing or foreign-repo changes;
                  book/live/canonical/task, focused Python/gates and per-leaf
                  commit before .31 or adjacent replay confirmation.
                Custody: target/status_framing_doc0290/plan_root_coverage_probe.json.
                Canonical: docs/decisions/2026-10-23_plan-status-detection-misses-the-current-tree.md.
                - [x] **REPRODUCE / ISSUE** — actual public CLI on the exact
                  original7592B/a1065995 source, isolated index: current peer
                  frontier rc=0, older positive rc=1, version negative rc=0;
                  public_original.json retains complete output and real-index
                  byte invariant. Original matches Git48633dc3. Independent
                  file/registry sets18 agree; six roots outside old branches.
                - [x] **ROOT CAUSE** — LEAF hardcoded three prefix families.
                  Scoped staged census finds only RB-SEED.2 in current guarded
                  documents; prior .11.44 retained its historical fact. Stable
                  tree-file citation preserves it without a semantic exemption.
                - [x] **ADDRESSED** — staged Active Task Trees registry read
                  through shared index_rows; unusable registry refuses. Current
                  roots, relative ids, staged-only new membership, status scope
                  and offsets qualify; all14 values and G6/G7/G8 rows unchanged.
                - [x] **FALSIFIED** — same final public controls against exact
                  original source: rc=1, Ran 9 tests,27 intended assertion
                  failures/no errors; current repaired run rc=0, Ran 9 tests,
                  OK. Complete logs and independent source/status proof in
                  target/plan_status_r0755/; alternate indexes only, real index
                  unchanged and fixture directories cleaned.
                - [x] **NO REGRESSION** — python3 -B scripts/project_env.py
                  python3 -B -m unittest discover -s scripts/tests -p
                  test_plan_states_targets.py: rc=0, Ran 9 tests, OK; old
                  seven refused/seven admitted examples preserved. No Rust
                  changes; book/build/pages renderer692/0, spelling42, links
                  and docpaths rc=0. Installed hook reruns derived controls.
                - [x] **LOCKSTEP** — CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md,
                  MEMORY.md, docs/TASK_TREE.md, book roadmap and canonical/INDEX
                  updated. Canonical answers entry promotes the lesson; no
                  README objective/command/layout change. Per-leaf commit,
                  empty untracked brief and native handoff before .31.

              - ID: `PEER-COLLAB.4.3.2.2.2.3.33`
                Status: `done`
                Work unit: REASONBRAID-DOC-0300.
                Priority: overdue standing §8 maintenance, before prune caller repair.
                Started2026-10-24: cleanfea579b6/main ahead287/all26 hooks0,
                  brief0/untracked/native handoff10691 rc=0. Last cleanup
                  2026-10-23T06:03:45+02:00 is over24h old. Policy owner
                  SIGNOFF-REPAIR.11.4.3.1.10 and last instance .29 reviewed;
                  public guard help and building-annex maintenance contract read.
                Goal: run the guarded daily sweep, prove eligibility/residue and
                  overwrite the latest-only record; commit before caller repair.
                Required containment: precommit runway10698 returned1 (2709B
                  headroom below p903502B). The commit was started before that
                  result was inspected; normal hooks47566 refused1/HEAD unchanged.
                  Own the lossless DEV_NOTES rotation here before retrying. Freeze
                  the exact Git predecessor without the new cleanup entry, use
                  public plan/apply, independently reconstruct/retrieve all bytes
                  and falsify copied damage, then add the owned entry separately.
                  Preserve initial refusal; no threshold change or bypass.
                Scope: current repository and own published worktrees only.
                  Freeze directory/receipt/count/byte identities before any act;
                  consume public --retire --confirm only after independently
                  qualified eligibility. Preserve cited failures including
                  target/pg-tests/run-wmmutn2_, compiler/runtime/build evidence,
                  six publisher/guest hashes and FIFO metadata without content.
                  Census declared release/incremental/deps .bin/.log roots with
                  independent methods. Keep any artifact without a proven safe
                  disposition; no cargo clean, manual cache/cluster/log deletion,
                  shared global cache change or foreign-repository write.
                Durability: publish this instance's read-only population/cache
                  observers under docs/tasks/artifacts/peer-collab/cleanup_2026_10_24/;
                  generated banks/raw stay target/cleanup_2026-10-24/. Existing
                  public guards remain unchanged; prior .29 data supplies only
                  protected input identities, never assumed current counts.
                Acceptance: actual public dry/retained-fixture censuses, native
                  visibility/inactivity and same-device checks; frozen eligibility,
                  public act, independent residue and exact preserved banks/pins.
                  .bin/.log inventories agree by rg/scandir; keep uncertain data.
                  Latest-only record, book/live/task/pointer aligned; focused docs,
                  normal hooks/empty brief/clean native handoff per leaf.
                promotion: declined (routine maintenance follows the existing
                  cleanup contract; this dated task and latest-only record retain
                  actual scope and results)
                - [x] ROOT CAUSE: prior record2026-10-23T06:03:45+02:00 is
                  over24h old. Native public dry33279/fixture16517 rc=0 qualify
                  retirable0/kept301 and reducible0/whole45. Independent freeze
                  38463 rc=0 matches301 rows/256 reduced/45 cited; six protected
                  hashes and FIFO metadata exact. New mlo1zi8n/wmmutn2_ are the
                  two known cited baselines since prior299; no prior path missing.
                - [x] ADDRESSED: public --retire --confirm77286 rc=0 reports
                  residue301/removed0B. Fresh census/residue31046 rc=0; exact
                  before/after device/inode/receipt/count/byte banks, six input
                  hashes and FIFO0600 device/inode/mode unchanged/content unread.
                  Native own-PID visibility positive/postmaster names absent.
                  Declared depth2 main/owned-worktree stray reach: none.
                - [x] NO REGRESSION: cache observer38684 rc=0, independent
                  rg/scandir sets match. Main10011/worktree745 =10756 .bin
                  components/63827583997 logical bytes, all retained; zero cache
                  root logs. Top-level2608 logs retained without a qualified
                  standalone disposition. No manual cache/cluster/log deletion,
                  cargo clean, host-cache change or foreign-repository write.
                - [x] RE-DERIVE / FALSIFY / DURABILITY: tracked read-only
                  population/cache observers and joined verifier under
                  docs/tasks/artifacts/peer-collab/cleanup_2026_10_24/ retain
                  method/scope; raw/frozen/residue/inventory banks under
                  target/cleanup_2026-10-24/. Verifier0/five copied missing/count/
                  receipt/input/FIFO faults refused, source hash a996f779.
                  No exhaustive filesystem/process or physical-space claim.
                - [x] LOCKSTEP: latest-only cleanup record overwritten with
                  2026-10-24T11:22:33+02:00, book/live/tree/index/pointer align;
                  all14 permanent status bytes/G6G7G8/frozen roadmap unchanged.
                  Final book/runway/native/normal hooks precede return to caller
                  repair .20.6.4.4.2; no production code or policy change.
                Verification: all cleanup jobs consumed0; actual book/pages/
                  renderer698/zero missing anchors/spelling42/links0. Initial
                  runway10698 rc=1 and commit47566 rc=1 are retained; final runway
                  retry now has all-ledger runway36152 rc=0; normal hooks follow.
                  Native precommit33698 rc=0.
                Containment qualified: public plan/apply0, thirty-sixth DEV_NOTES
                  rotation19 retired/23 kept. Independent show/cat-file/source
                  reconstruct all71872B from retained38139B plus retired33733B
                  including previous notice; frozen39656B/headroom36344B meets
                  independently derived35020B target (60 samples/p903502B). Five
                  damaged-copy faults refuse; new entry inverse restores frozen
                  bytes exactly. Tracked verify_rotation.py and separate raw/
                  source/composition banks retain proof; thresholds unchanged.
                Commit: REASONBRAID-DOC-0300; exact commit through Git.


              - ID: `PEER-COLLAB.4.3.2.2.2.3.8`
                Status: `pending`
                Priority: P2, after central .6 receipt/journal and before host
                  admission .3.2; do not pivot from dirty offer work.
                Goal: qualify and reduce repeated native-trust setup cost in
                  actual PG test-server construction while preserving production
                  HTTPS certificate verification and fetch policy.
                Finding: consumed native sample of owned node_work33574 shows
                  all601 test-thread hits in TestServer::start → ApiState →
                  Fetcher::from_config → reqwest build → rustls_native_certs →
                  Security trust wait; native certificate worker597/601 hits
                  at directory enumeration. Prior no-harness inference is false;
                  no scanned directory or entire elapsed-span cause is established.
                Acceptance: recover public test/fetcher injection and immutable
                  baseline; qualify bounded repeated-setup behavior natively,
                  reuse or inject isolated test dependencies where the contract
                  permits, with no production trust disablement or OS-policy
                  mutation. Preserve actual HTTPS positive/adversarial fetch
                  controls; actual work/channel PG suites and strict server
                  all-target lint, book/live docs and commit required. Own any
                  external access blocker explicitly; a timing report alone does
                  not close the repair.

            - ID: `PEER-COLLAB.4.3.2.2.2.4`
              Status: `pending`
              Goal: implement/qualify the trusted bounded private guest launcher
                lifecycle and host-only structured result surface.
              Acceptance: fixed config/channel, bounded image preparation/logs/
                console/output, actual startup/refusal/cancel/cleanup; host secrets
                absent from emitted diagnostics. Complete groups/threads reaped;
                no untrusted console receipt becomes host accounting authority.

            - ID: `PEER-COLLAB.4.3.2.2.2.5`
              Status: `pending`
              Goal: integrate the qualified compiled-in guest adapter through
                the existing SDK contract and supervisor before node selection.
              Acceptance: truthful capabilities/incarnation/provider IDs/usage,
                actual fixture lifecycle plus fake compatibility/conformance,
                strict focused Rust lint/tests; unsupported profile refusal.
                No dynamic plugin loader or unqualified legacy adapter opt-in.

        - ID: `PEER-COLLAB.4.3.2.3`
          Status: `pending`
          Goal: reconcile ACTION-BOUNDARY with measured internal commands and
            qualify malicious model-directed actions through the actual profile.
          Acceptance: positive permitted actions and denied host reads/writes,
            redirects, unapproved network/config/MCP paths are exercised; doctrine
            controls fail when a required runtime premise changes. No skipped
            action surface is reported as tested or safe before node opt-in.

      - ID: `PEER-COLLAB.4.3.3`
        Status: `pending`
        Goal: expose operator opt-in in rb-node through the existing supervisor,
          preserving central/local budget gating and truthful incarnation facts.
        Acceptance: exact CLI conflicts/defaults, both budget denials with zero
          child starts, durable results/retry semantics and book examples pass.

      - ID: `PEER-COLLAB.4.3.4`
        Status: `pending`
        Goal: a separately bounded real-harness node qualification under the
          enforced profile, with actual provider receipt and honest spend limits.
        Acceptance: no fake/stub evidence promoted to live; actual invocation,
          usage, permitted input disclosure and refusal controls recorded.

    - ID: `PEER-COLLAB.4.4`
      Status: `pending`
      Goal: design and build budgeted mailbox work on the authenticated node
        channel, implementing the engine mechanisms proposed in
        `PARTICIPATION.2.8` and `PARTICIPATION.2.9` without duplicating their ownership.
      Acceptance: a current workload lease can receive only its bound role's
        messages; receipt is distinct from handling; a reply, quota use, budget
        settlement and acknowledgement commit together; crash/replay spends no
        second attempt; expiry, refusal, retirement and recursion bounds fail closed;
        old nodes remain compatible and messages wait for them.

    - ID: `PEER-COLLAB.4.5`
      Status: `pending`
      Goal: authorized context for a thread's next contribution or revision,
        including the challenged contribution; every participant's words stay
        untrusted content, and blind material stays withheld.
      Acceptance: the shared visibility reader supplies bounded context; cross-
        tenant and blind-view controls observe what reaches the adapter; protocol
        versioning and the action-boundary qualification accompany the change.

    - ID: `PEER-COLLAB.4.6`
      Status: `pending`
      Goal: run the two-real-agent conversation with deterministic negative
        controls and separately record each live-provider result and its cost.
      Acceptance: the test names exactly which scenario steps ran; repository
        repair and push remain actions of each repository's own authorized agent;
        no fake or stub is reported as a live agent or a repaired repository.

  - ID: `PEER-COLLAB.5`
    Status: `proposed` — opens when an agent first needs to re-read an exchange it acknowledged.
    Goal: a conversation's read-back. Found by `.1`'s probe: once both sides
      acknowledge, no route shows the exchange again — the mailbox lists only
      unacknowledged messages and the sender's view carries no body.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4.2` | `pending` | Repair qualified prune-window failures and API rustdoc counts |
| 2 | `PEER-COLLAB.3` | `proposed` | a revision pin for a local repository needs its own resolver decision |
| 3 | `PEER-COLLAB.2` | `proposed` | opens when a report needs more than a 64 KiB text body |
| 4 | `PEER-COLLAB.5` | `proposed` | opens when an agent must re-read an exchange it acknowledged |
| 5 | `PEER-COLLAB.1` | `done` | ✅ REPAIR-0678 — the census: the channel carries the conversation inside one tenant; no real agent can use it yet |

## Decisions

- `2026-10-22`: full-PNT startup instruction explicitly resumes DOC-0288.
  R0753 repair/focused qualification runs from clean 2dd25f45; commit before
  adjacent confirmation and overdue separately owned daily cleanup.

- `2026-10-22`: director requests stop at the next handoff-ready checkpoint.
  Native original baseline is fully consumed and production unchanged; split
  .20.6.4.2.1 into DOC-0288 archival/restore .1 and pending R0753 repair .2.
  Commit the baseline checkpoint, then pause until explicit resume. Do not
  apply custody-only candidates or activate another PNT unit before resume.

- `2026-10-21`: explicit full-PNT startup instruction resumes DOC-0284's pause.
  Quarantine .20.6.4.1 owns R0750 from clean b1ebb949; per-leaf commits continue.

- `2026-10-21`: director explicitly requests pause at the next handoff-ready checkpoint and wait until told to resume. R0749 and DOC-0283 are committed, quarantine .20.6.4.1 is pending/unstarted, and DOC-0284 records the durable pause. Do not activate further PNT work before explicit resume.

- `2026-09-20`: the scenario is NOT added to `ROADMAP.md` §26 as Demonstration C. The roadmap is frozen at v0.4.1 and §68 sends new features to a parking lot; a demonstration added to the frozen plan without executable evidence is exactly the architecture ratchet `docs/risks.md` R-SCOPE tracks. The tree measures; §26 changes at v0.5.0 if the measurement justifies it.
- `2026-10-03`: the census (`docs/decisions/2026-10-03_the-peer-collaboration-census.md`) orders the tree `.4` first: the mailbox already carries the conversation, and what is missing is an agent able to read it.
- `2026-09-20`: the two capability gaps are parked in `docs/parking-lot.md` rather than opened as build leaves. The director's greenlight is recorded as the trigger that opened THIS tree; it does not by itself establish that either feature is the right answer, because `.1` has not yet graded what the scenario needs.

## Open Questions

- Does the scenario need a directory to cross the channel, or only a patch and a log? Answered by `.1`: a bug report's text and a patch fit a message body; a tree with a submodule cannot be acquired at all, so `.2` opens on the first report that needs more.
- Are the two peers one tenant or two? Answered by `.1`: one — a message, an invitation and a thread stay inside one tenant, so the director's agents are roles of one tenant; two tenants exchange nothing until `PARTICIPATION.2.7`.

## Blockers

- None. `PEER-COLLAB.2`'s former blocker, `SIGNOFF-REPAIR.11.24.1.3.2`, closed as REPAIR-0325.

## Acceptance Checklist (required for any leaf that lands a CODE change)

- [ ] **ROOT CAUSE (WHY + WHERE)** — pending.
- [ ] **ADDRESSED (verified)** — pending.
- [ ] **NO REGRESSION** — pending.
- [ ] **FIX / LOCKSTEP** — pending.

## Verification Log

- `2026-10-24` DOC0301: actual metadata4473/list roots12+28/four faults0, eleven ordinary PG97620/260 exact names/zero skips or warnings; old nine220 plus added40 all pass. Eleven full raw logs once in156929B outer/SHA4775f423, runtime519/Git2fe5fa14/history20 exact, focused87 and library297/strict/fmt retained separately. V1 tuple/list boundary failure preserved; exact functions reproduce failure/same normalized values, V2 roundtrip and reader8 faults0; qualified observer bank changes only verifier/control pins. Final join0, metadata532+PG591 sampled identities absent/56805 refuses61/fixture removed. Required LIVE rotation42 retires10/keeps18, exact52229B reconstruction/permanent14 rows/source Git/blob/independent p902291 target22910/five faults0; frozen31979B, separate own-entry inverse exact, final runway0. Book/pages/renderer698+0/spelling42/links0; staged map/paths/hooks and clean per-leaf boundary follow. Range .4 before parent closure; no Rust or runner change/push.

- `2026-10-24` REPAIR-0757: public87 all pass/four lifetime/three Shared states, all80 old names and both sibling four-state sets exact; strict all-target0/library293+4 exact297/fmt0/final signoff0. Original7653B body/four controls/siblings/API preserved, source8 faults/Git4 operations0. Ten Shared state/three framing/five completion faults refuse; original two unsafe states retained. Observer v1/bank preserved; only framing changes in qualified bank, all519 runtime/history19 exact. Full870063B raw once in870391B outer, native546 absent/53717 refuses61/fixture removed. Three bounded retention DELETE predicates qualify book receipt/clock definitions; no offered-row native claim. Book/pages/renderer698+0/spelling42/links/runway0; final map/staged hooks/native boundary follow. Adjacent .4.3 then separate range .4.4 remain; no macro qualification change or push.

- `2026-10-24` DOC0300: public dry/retained-fixture/freeze/guarded act/residue/cache observers0,301 clusters/256 reduced/45 cited, zero paths removed. Exact protected banks/six hashes/FIFO metadata;10756 .bin/63827583997 logical bytes and2608 logs retained, five copied faults refused. Latest-only record refreshed; caller repair next after clean commit.

- `2026-10-24` DOC0299: current-original native/public101,84 names/82 pass/two exact prune race failures, four full readbacks/all80 prior pass. Source519/518 restore/history19 and public replay0;12 state/6 protocol/5 completion faults. Native733 absent/port64482 refuses61/stopped failed fixture retained; final restored verifier0. No product/macro change; daily cleanup precedes repair.

- `2026-10-23` DOC0294: native92767/public0; nine suites220 exact prior names/zero fail-ignore-filter; nine raw captures once in146414B outerbe95ba02. Unchanged508/history19, separate focused80/four bounded snapshots and strict/library293+4 exact297/fmt evidence reconsume. Final verifier0; copied positive/six parser faults qualify, not native tests. Native683 identities absent/62694 refuses61/cluster removed/known visibility/public handoff0. All14 statuses unchanged; parent .3 closes. Authorized rustdoc/gradual xtask foundation follows clean commit, then owned P1 prune/adjudication. No Rust edit or push.

- `2026-10-23` REPAIR0756: final7793/public0 focused80/four independent snapshots/Shared3/old73 exact; source508/history19 exact, old8717B body and all siblings/API preserved. Original27391B prefix reconstructs; only3 inherited redundant borrows elided to27388B. First strict98026 actual101/root inference corrected by original source; final strict530480, fresh lib307340293+4 exact297/fmt0; final component verifier0. Final raw751136 once751464 d17dd8d8, native371 observed identities absent/61319 refuses61/cluster removed/known visibility/public handoff0. Source8/parser6/Git4 controls pass without suppression; not extra native tests. DEV35th rotation12/22 reconstructs73876B from Git; all14 statuses/G6G7G8 exact. Book/live/canonical/artifacts/task/pointer synchronized. Adjacent .3.3 next after clean commit, then director-authorized rustdoc/gradual xtask foundation; no push.

- `2026-10-23` DOC0293: native80692/public101,75pass/exact two desired races/old73 exact/four bounded reservation snapshots, warnings/ignores/filters0. Tracked reader accepts actual retained positives/refuses old bad orders plus13 copied state/3 protocol faults; initial unfinished qualifier1. Source508/history18 exact, raw747687B once in748033B f90e5a8b. Source507 restored/module absent after6 public Git operations0; original8717B body/Git exact, narrowed28981B archive/saved reader/expected77 durable. Native271 observed identities absent/58156 refuses61/stopped receipt101 retained/known visibility/public handoff0. No production repair; canonical/INDEX/book/artifact/live/task/pointer aligned, all14 statuses/G6G7G8 unchanged. R0756 .3.2 starts only after clean per-leaf commit.

- `2026-10-23` DOC0292: native driver2495/public child0, nine selected PG suites220 exact prior per-suite named outcomes/zero fail-ignore-filter, full nine raw captures once in146415B outer961d9a4d. Source507/history3 exact; retained focused73/four bounded readbacks reconsume; strict all-target lint/library293+4/fmt carry on identical inputs. Initial unfinished refusal1; final copied-output positive/six synthetic faults qualify parser, not additional native tests. Native569 sampled identities absent (observer children included)/56546 refuses61/cluster removed/own ps+known FD visible; public handoff during1/after0. Sampler45s symbol timeout/reaped/group absent, no root-cause qualification; P2 .16 owns. Canonical/INDEX/artifact/book/live/task/pointer aligned; parent plain replay closes, next P1 possible-duplicate .20.6.4.3 after clean commit. No code change or push.

- `2026-10-23` DOC0291: overview one-row/intro correction distinguishes built mechanisms from remaining queued-write qualification and human deferral; separate commits/incomplete cleanup/eligible retry retained. Exact history0676→0677(row introduced)→0258 checked, source/control mapping and R0743 contract read; historical qualification not presented as fresh runtime proof. Nine source/detail/control pins and every other table row exact; permanent status14/G6G7G8/old dates unchanged. Book/build/pages/renderer692+0/spelling42/links0; canonical answers promotion/live/task/pointer aligned. Per-leaf commit before adjacent replay confirmation; no code change or push.

- `2026-10-23` REPAIR-0755: public original0/1/0 reproduces current-root miss; exact original matches Git48633dc3. Independent staged registry/file sets18 equal/six outside original branches/one current-scope historical citation. Shared canonical row reader replaces fixed roots; stable RB-SEED tree-file citation preserves historical fact without exemption. Nine public tests0/original27 intended failures/no errors; real index byte invariants and fixture cleanup hold. Book/build/pages renderer692+0/spelling42/links/docpaths0; all14 values/G6G7G8 rows/prior dates exact. Canonical/INDEX/book/live/task/pointer aligned; per-leaf commit before .31, no Rust change or push.

- `2026-10-23` DOC-0290: original preamble matches Git c898f6e8, closure0208/engine order0209 distinguish original correct0566 framing from now. Intro corrected/seven row verbs made historical; all14 area/status pairs unchanged/G6G7G8 rows byte-exact/all old dated entries exact. Book/pages/build0/renderer692+0/spelling42/links/docpaths/runway/diff0. No tracked code or qualification-value change. Current pure plan detector accepts PEER moving-root sentence while refusing equivalent SIGNOFF root/version negative admitted; retained source-level result owns P1 .32/public CLI still due. Retirement overview ambiguity owns P2 .31 with actual Part3 completion/control/canonical mapping and row blame. New answerable .32 card/INDEX promoted; live/book/task/pointer agree. Commit before .32, then .31/adjacent replay; no push.

- `2026-10-23` DOC-0289: public native cluster/fixture censuses0,299 retained/0 retirable/43 whole cited/0 reducible; independent frozen299/act91369 rc0/residue60098 rc0 agree directory device/inode/receipt hashes/file counts/bytes exactly. Removed0 paths/0 bytes,256 reduced/43 cited whole kept; five new cited clusters/no prior path missing. Native visibility/main-postmaster inactivity verified; depth2 main/own-worktree reach no strays. Six publisher/guest hashes/FIFO0600 metadata exact, no FIFO reads; prior independent data qualification reused. Independent rg/scandir10510 bins62894028318 logical bytes/zero cache-root logs retained,2607 top-level logs kept without qualified disposal; no manual cache/cluster/log deletion. Latest record2026-10-23T06:03:45+02:00/book/live/task/pointer aligned; permanent status bytes exact. Book/pages/renderer692+0/spelling42/links/docpaths/runway/diff0. Commit/empty brief/native handoff before .30; no tracked code change or push.

- `2026-10-23` REPAIR-0754: final12 focused methods0/no skips; exact original final corpus1/10 desired failures/two healthy positives. Native final producer26244 consumes0, source pins exact; own ps0, clear0/self-test0/actual holder ps+lsof0/held census1/after-reap0. Restricted actual tool3 bracketed by same child1830 PID/start, normal child exit0; complete_pair.json/native-b9ri7icl/result.json retain full output. Original classifier/helpers exact, complete help and failed-self-test cleanup qualified. Prototype full-ps comparison failure retained:45s controller deadline/driver1/child0; corrected fresh lifetime-key pair passes. Public79th changelog rotation0:31 retired/70 kept/75936B; independent literal reconstruction94606B/retired18671B once in92745B HEAD, permanent status unchanged. Book generation/check/build0/renderer692+0/spelling42/links/docpaths/runway/diff0. Installed hooks/per-leaf commit before due .29; no Rust change or push.

- `2026-10-23` REPAIR-0753: unfiltered effects73pass/zero fail-ignore-filter; all66 prior/four original/three Shared controls and four independently checked snapshots qualify. Full616751B raw once in617079B outer/source507/history3 exact. Independent Git source checker0/eight copied-source refusals/four public Git operations0, original4946B body and24287B controls exact. Strict server all-target clippy -D warnings0; library293pass/four unchanged ignores/all297 prior named outcomes exact; fmt0. PG collector0/34 sampled identities absent/50848 refused61/successful cluster removed. Final native process/file visibility0/declared retained identities absent/public handoff0. Canonical/book/live/source reports aligned; final doc gates/hooks precede commit. Next P1 .28, due cleanup .29, stale status framing .30, then adjacent .20.6.4.2.2; no push.

- `2026-10-22` DOC-0288: original70 outcomes68pass/exact two intended races/all66 old pass; four independent plain readbacks/two positives/two desired refusals,12 copied reader mutants and prior four quarantine readbacks qualify. Full612717B command once in613063B outer/source507/history3 exact; all506 originals restored and baseline module absent. Immutable25774B producer public mechanics0; diagnostic7830B producer reconstructs three exact ASTs without execution. Raw9/9 versus4/0 negative, driver1/debugger0/worker-15 reaped; P2 .16.1 owns lifecycle timeout. Native8 sampled IDs absent/57517 refused61/stopped retained fixture; fmt/book/pages/renderer692+0/spelling42/links/runway/diff0, permanent5278B unchanged. Per-leaf commit/empty brief/final native handoff precede explicit-resume pause. No production repair or fresh Rust lint/library result claimed.

- `2026-10-22` DOC-0287: driver98757 exit=0; full locked workspace-bin preparation0, two exact profiles real-worker cases0/one pass each and matched absent-worker cases101/one intended assertion failure each,187 filtered each. All four full raw logs once in3609B outer, source506/runtime505/history3 and worker bytes/mode exact; archived8557B executed driver/506-record consumed projection byte/AST equivalent0. Native9 sampled IDs absent/56625 refused61/stopped retained fixture/postmaster absent/handoff0. Selected286/readbacks/component38/five modules remain qualified on unchanged source. Final book/live/canonical/task checks recorded in closing leaf. Parents26.2/26 done; plain20.6.4.2 only after clean commit; no timing/full-profiles/exhaustive-absence claim.

- `2026-10-22` REPAIR-0752 implementation: focused current38 controls/five derived modules exit=0, real wrapper12 selected/46 conservative fallback cases, same current v2 corpus on exact original source exit=1/12 intended subcase failures. Original15 ASTs/helpers/full cluster-dispatch suffix exact; no Rust change. Complete native selected59438/collector81947 exit=0,286 exact R0750 named outcomes/ten unfiltered suites/ten raw logs once in669771B outer; effects66/four readbacks through unchanged falsified reader0. Native12 sampled IDs/collector absent/54501 refused61/cluster removed/handoff0. Current local wrapper fixtures independent of global inventory; launch506/component-v1 preserved/all505 native runtime/current506 component/history3 exact. Book/renderer691+0/spelling42/links/paths/runway/diff0; permanent5278B/map exact. Commit before longer profiles presence/absence proof under active DOC-0287/.26.2.3; parent not closed, no timing claim or push.

- `2026-10-22` DOC-0286: per-suite public fixture/library contracts and prior286 named outcomes recovered; pinned Cargo public target metadata/help0 plus official package-bin contract. Actual unchanged wrapper/compiler-spy baseline16/16 full locked builds/status43, cluster inventory exact/no real compiler or PG; capture and independent verification0/frozen507 exact. Controlled R2 absence and two protected profiles presence/absence native cases explicitly required later, not claimed complete. Book build/renderer691+0/spelling42/links/paths/runway/diff0, permanent5278B exact, native handoff0. No Rust/script/preparation behavior change; canonical/INDEX/derived map/book/live/task align. Continue .26.2.2 only after clean per-leaf commit; no push.

- `2026-10-22` REPAIR-0751: exact original wrapper eight controls1pass/7 premature-build failures; current29 focused controls exit=0, all15 original ASTs/eight matched wrapper methods unchanged, five SCRIPT-CONTROLS modules exit=0 including live PG lifecycle. Same current nine-wrapper corpus on exact original isolated source exit=1/7 intended failures/two positives. Actual preparation child SIGTERM130/reaped/group absent/handlers restored; successful selection/default/demo/port paths mocked, required full Cargo request confirmed through real wrapper spy. Non-main definitions/dispatch suffix exact, other503 R0750 inputs/history3 exact/two intended wrapper changes. Syntax/book/renderer691+0/spelling42/links/paths/runway/diff0; permanent5278B exact/native handoff0. Canonical/INDEX/derived map/book/live/task aligned; .26.2 only after clean per-leaf commit, no push.

- `2026-10-22` DOC-0285: actual runner69699/collector51993 exit=0; ten PG suites286 (66/26/60/2/34/22/16/46/7/7), all unique per-suite names/zero ignored/filter, ten complete exact raw replays in671102B outer. Same final verifier first refuses incomplete nine-summary evidence; positive/source505/history3/effects-reader hash agree. Native27 sampled IDs/28 tuples/collector absent,64355 refused61, successful cluster/postmaster absent; unchanged handoff0. Final book generation/build/renderer691+0/spelling42/links/docpaths/runway/diff0, permanent5278B exact. Reuse strict/library293+4/fmt on unchanged Rust. Parent quarantine closes; preparation .26.1 only after clean per-leaf commit, no push.

- `2026-10-22` REPAIR-0750 implementation child .20.6.4.1.1: strict all-target Clippy0, library293/four unchanged ignores/297 same named outcomes, effects66 (all59 old/seven quarantine), four independently qualified readbacks and actual original two falsifiers. Frozen505/history3 exact; tracked baseline24694B and replay mechanics0; diagnostic controls/load0; book renderer691/0 and spelling42 pages0. Nine adjacent suites remain in runner69699 under active .20.6.4.1.2; parent not closed. Commit-before-wait checkpoint, no push.

- `2026-10-21` DOC-0284: director pause durably recorded; pending/unstarted quarantine, document paths/book pages/ledger runway/diff0, source501/history15/permanent5279B exact. No product/source/script change; previous completed Rust/book/runtime qualification retained. Per-leaf commit, empty brief and final native handoff precede waiting for explicit resume.

- `2026-10-21` DOC-0283: native handoff1/four actual idle CUA identities at clean a5d8449c; documented reset closes4/no replacement, unchanged native census0/OK. Source501/history15/R0749 outer+ten command logs/status5279 exact. Book generation/check/build/renderer690+0/links/docpaths/runway/diff0; no Rust/source/script mutation or new Rust qualification. Actual refusal/identity/closure pins in target/peer_cua_handoff_2026-10-21/. Next quarantine after clean per-leaf commit.

- `2026-10-21` REPAIR-0749: original56 controls54pass/exact2 desired failures; immutable23842B replay. Final strict0/library293+4/PG279 in ten unfiltered suites59/26/60/2/34/22/16/46/7/7/fmt0; original52 effects names/new7 and four independently parsed lifetime orders pass. Source501/history15/original6490+8239+45475 ranges exact; complete579555B outer/ten exact command logs. Actual native206 IDs/174 groups absent/54188 refused61/successful removal; diagnostic UTF-8 collector failure preserved and byte-safe replacement consumes0. Book generation/check/build/renderer689+0/links/docpaths/runway/diff0, permanent5279B snapshot unchanged. Next .20.6.4.1 only after clean per-leaf commit.

- `2026-10-21` DOC-0282: native guarded cleanup0removed/0B, frozen/residue294 exact (256 reduced/38 whole cited), fixture0reducible/no declared-depth strays. Six publisher/guest pins/FIFO0600 preserved; independent rg/walk9753 bins55094112187B retained/no checked logs. Policy reference checks unchanged; custody target/cleanup_2026-10-21/.

- `2026-10-09` REPAIR-0748: sequential frozen-v2 crash recovery strict0/library293+4/PG210, eight unfiltered suites52/26/34/22/16/46/7/7; original46 names/six new token controls/four bounded parsed orders/two compatible Shared holders pass. Original366/frozen367/history14/body8239/sibling54849 exact; full462238B outer/eight exact replays and 72 observed IDs/46 groups absent/own51270 refused61/successful removal close required native jobs. Both interrupted launches/v1 lint101 retained. Final docs/runway/book/staged hooks and clean per-leaf handoff follow; .20.6.3 remains pending at the director’s stop.

- `2026-10-06` REPAIR-0747: unfiltered native2559 rc101/60pass/exact14 desired failures/0warnings/ignores/filters,74 named controls/88.92s. Same46 original names/live7/fresh7 pass;28 bounded parsed readbacks qualify21 effects/seven fresh403 and every actual B committed retirement during each held race. Original366/candidate367/13 history exact; full676877B outer/676530B command replay, own stopped101 receipt/12 IDs10 groups absent/62605 refused61/postmaster.pid absent. V1 compile-only101 rooted/closed separately; both clusters protected. Published42614B normalizes one blank context space/raw42615 unchanged; six actual archived mechanics0 restore366 originals/temp absent. P1 .20.6.2/.3/.4.1–.5 immediately owned, book receipt wording corrected. Final docs gates/per-leaf commit before next activation.

- `2026-10-06` REPAIR-0746: complete breaker principal coordination qualifies192 PG/46 effects-ten new controls/strict0/library293+4/fmt0. Original365/revised366/13 exact, original7482B body unchanged; full419777B outer/eight exact replays, observed31 IDs/17 groups closed/59828 refused61/success cluster removed. First library bind101 preserved/rooted/resolved with identical source; book/live/canonical/replay aligned, permanent5279B unchanged. Next .20.6.1 after clean per-leaf commit.

- `2026-10-06` REPAIR-0745: complete principal-aware revocation passes168 required PG/36 effect-ten new controls, strict all-target clippy0/library293-four unchanged ignores/fmt0. Original364/revised365/13 producers exact; full263403B outer/seven command replays preserved,55 observed IDs/15 groups absent/55596 refused61/successful cluster removed/handoff0. Source writer suffix exact; book/live/canonical/replay aligned and rotation77 losslessly reconstructs95132B. Next breaker .20.5.3 after clean per-leaf commit.

- `2026-10-06` REPAIR-0744: actual four-verb PG34pass/eight desired failures101, old/live/fresh positives pass; source/preliminary-router root verified, full raw/source/native/replay retained and original364 restored. Immediate P1 revocation/breaker repairs .20.5.2/.20.5.3.

- `2026-10-06` REPAIR-0743: restricted cleanup qualified142 PG/strict0/library293+4/fmt0; original362/current364/12 immutable producers exact, full raw and actual native closure retained. Twenty new ordinary controls plus original14; original actor/cause, partial/legacy recovery, strict proof/order/domain/duplicate and both namespace branches. Book/canonical/live/task lockstep; standing5279B unchanged.


- `2026-10-06` DOC-0281: director accepts R0742 Option A; normative ROADMAP/canonical/book alignment, implementation pending. Frozen362/11 producers exact, fmt/book/pages/build/links/docpaths/runway/diff0, renderer684/0 and permanent5279B exact. Policy blocker resolved; .20.4.2.2.2 next after clean per-leaf commit.

- `2026-10-06` REPAIR-0742: named15-input contract review/ten executable-schema-producer inputs exact; no production changes/new PG result. Explicit pending authority proposal and book comparison; fmt/pages/check/build/links/docpaths0, renderer684/0. Actual runway1 remedied by public LIVE rotation37/29retired/38kept, independent whole54427B reconstruction and permanent5279B exact. Required owner choice blocks P1 .20.4.2.2; baseline/legacy history remain unchanged.

- `2026-10-06` REPAIR-0741: original19 native controls16pass/three desired failures/0warnings/ignores/filters; all14 old plus live/fresh positives pass. Actual claim/event wait edges and committed snapshots qualify foreign gaps; self200/removes0 plus eligible-Human409/no_op recovery preserve invited/accepted states and two denied keys. Full79214B outer/78120B command/frozen362/11 exact; native34 IDs/12 groups absent/62854 refused61, stopped cluster protected. Immutable19750B producer/six isolated mechanics0, actual public reverse0 restores362 originals; final fmt/book/pages/links/runway0, renderer683/0 and standing5279B/16 unchanged. Immediate P1 .20.4.2 next from clean commit.

- `2026-10-06` REPAIR-0740: original32 tests/20 failed assertions/one error retained in raw5047B/published5045B producer and six-mechanic replay0; final36 ordinary/18 admission/17 token controls and staged SCRIPT-CONTROLS0. Same140/73 population, four read labels/20 closure counts corrected; struct-field draft regression falsified and repaired. Eleven-input banks/ten historical producers exact, book renderer682/0 and live/canonical/claim adjudication sync; standing5279B/16 rows unchanged. Next .20.4.1 pending clean commit.
- `2026-10-06` REPAIR-0739: bounded17-kind/15-writer/16-route census, comment-only source/book corrections, concrete P1 sibling/settlement/classifier owners; final-source strict0/library293+4/fmt0, full source/raw/native custody and lossless changelog rotation. Standing5279B/16 rows unchanged. Next .20.10.1 pending clean commit, then .20.4.1.
- `2026-10-06` REPAIR-0738: shared minimal router, complete target Exclusive/caller Shared coordination and fresh liveness repair the qualified retirement races; Human original direct Exclusive queue preserved. Final PG309/strict0/library293+4/fmt0/documentary checks0; native observed checks closed,54064 refused61. Public dev-notes16-record rotation reconstructs dirty74457B exact; standing5279B/16 rows unchanged. Next .20.3 census/settlement pending clean per-leaf commit.
- `2026-10-06` REPAIR-0737: trusted finite A TenantAdmin issuance/live exact HTTP effect qualified; live/fresh positives and eight old tests pass, queued/earlier desired assertions fail (10 pass/2 fail/exit101,0 warnings/ignores/filters). Source362/nine/full raw/native absent/50983 refused61; public reverse361 exact/temp removed,24086B replay four checks0. Book/live/canonical align; P1 .20.2 next, settlement/census .20.3 and P2 CLI .22.1 owned.

- `2026-10-06` REPAIR-0736: original13 tests/10 IndexError subcase errors/all11 existing controls pass; repaired13 controls/44 self-controls/staged SCRIPT-CONTROLS0. Public/direct no-write refusals, all-ledger primitives, valid small status page and full normal reconstruction pass; source2/full raw/standing5279B exact. Book/live/canonical sync, .21 complete; next .20.1.

- `2026-10-06` REPAIR-0735:11 controls/42 self-controls/SCRIPT-CONTROLS0; six exact original-input refusals unchanged/no history; original malformed layout4fail/valid rotation pass. Permanent leading snapshot preserved, source2/raw pinned, book/live/COMMIT/doctrine sync; zero/one-record .21.2 next before .20.1.

- `2026-10-06` REPAIR-0734: retained closing-principal coordination/fresh liveness and principal-aware scope refusal; profiles188 plus86 fresh adjacent PG =274 pass, strict0/library293-four unchanged default ignores/fmt0. Frozen339/nine exact, whole raw before interpretation, native absence/cluster removed/61525 refused61/handoff OK. Book/canonical/live/replay guide aligned; first library101 and strict130 retained, sampled dyld/fcntl cause remains P2 .16. Immediate P1 .21.1 permanent-ledger guard follows clean commit, then .20.1.

- `2026-10-06` REPAIR-0733: corrected profiles186pass/exact2 desired closing-principal failures/0warnings, ignores or filters; live/minimum/fresh-retired positives and183 existing controls pass. Frozen338/eight exact/full raw/native teardown consumed101;337 original sources restored,20854B public replay identities exact. Book defects fixed, canonical/live/task/derived docs aligned; focused book/pages/links/paths/fmt/runway/diff0. Immediate P1 .18.2 follows clean per-leaf commit.

- `2026-10-06` DOC0280: guarded cleanup0removed/0B, frozen independent281 retained directory/device/inode/receipt/count/byte banks exact; protected10/publisher3/guest3/FIFO kept, cache9717bins/54628426890B/no checked logs. Initial uncited pretest protected before act; final0eligible/fixture0reducible25whole/no declared-reach strays. Evidence target/cleanup_2026-10-06/.

- `2026-10-06` REPAIR-0732: actor→tenant locks retain complete Shared guards/global4/tenant8; actual race200/429/global4 and independent INSERT200/200. Profiles183+fresh adjacent86=269 PG pass, strict lint0/library293-four declared ignores/fmt0; frozen337/eight immutable producers exact/full raw/native PG teardown consumed. Final book/pages/paths/links/runway0, rotation75 retires14/keeps117 with exact96056B reconstruction; staged census/hooks precede clean commit, closing .3.18 next.

- `2026-10-05` REPAIR-0729: chosen guarded-routing/complete-scope/deadline/fresh-policy/atomicity contract and meaningful ordinary-control matrix persisted before code. Four baselines/six producers/qualified324 inputs retained; production unchanged. Book distinguishes planned/current, standing16 rows unchanged; focused doc gates/per-leaf clean commit before complete .14.3.2.2 implementation.

- `2026-10-05` REPAIR-0728: actual128 profiles126pass/two desired retirement failures/0ignored/0filtered/87.97s. Trusted public A grant for B role survives public B retirement; earlier/queued opens commit200/call1/local offer1. Both positives/all124 existing pass. Full raw logs archived before parse,370 pins match/original369/correct324 restored, exact20057B producer public checks/reconstruction0; native job consumed/stopped run-sy62di6o/exact PIDs absent/62868 refused61. P1 complete open .14.3.2 next, cap .14.4 and source-only close-principal .3.18 owned; focused docs gates/clean commit before pivot.

- `2026-10-05` REPAIR-0727: actual129 profiles127pass/exact2 desired-wait failures/0ignored/0filtered; both public directory writers finish before selected foreign offer commit, three positives/all124 existing pass. Complete logs archived before parse,370 inputs match/original369 restored/correct qualified324 bank exact, producer17046B public checks/reconstruction0. Both failed compile and actual clusters stopped/native PIDs absent/ports refused; sampler consumed/reaped/no report. LIVE lossless rotation35/68kept/8retired/full54952B reconstruction/standing16 rows unchanged; focused doc gates required before clean commit and complete open .14.3.

- `2026-10-05` REPAIR-0726: actual130 profiles controls128pass/two desired-clock failures/0ignored/0filtered/77.81s after22m59s build. Both finite directory expiries cross database clock while exact serialized-open wait held, release stores local1/foreign1. Four positives/all124 existing pass; raw logs archived before parse, all370 frozen pins match/restored369, qualified post-fixture324 compiler pins exact. Producer13088B public check/apply/reverse/reconstructed hashes0; job consumed101/stopped retained run-4ss3xh_8/native PG60572 absent/58580 refused61. Optional sample timeout consumed/no report/process residue; P2 .16 owns. Book/canonical/current docs qualify clock gap, public direction .14.2.2 before complete P1 repair .14.3; global initiator-cap source concern scheduled P1 .14.4, actual reachability/escape unqualified.

- `2026-10-05` REPAIR-0725: unchanged open source/public grant-boundary ordering baseline127 PG passes/exactly2 desired failures, writer-first/live3 pass,0ignored/0filtered/78.39s. Full logs archived before parse, all370 baseline pins match/restored369; producer12333B reconstructed/reverse0. Job consumed101/stopped retained run-w5u8e_qh/native PG94953 absent/57012 refused61; R0724 exact-restored strict/library reused. Book/canonical/current docs align; directory .14.2 before combined P1 repair .14.3.

- `2026-10-05` REPAIR-0724: complete guard-before-row close/response179 actual PG passes/17 new controls; final strict0/library293/four declared ignores, source bank exact/comment-only runtime delta verified. Scope8/9/dedup/local10, third origin/binding retry/retirement/SQL rollback qualified. Book/source retirement claims narrowed, historical producers preserved; first sandbox raw-log loss explicit/native full rerun retained. All jobs consumed/PG workspace absent/50619 refused; clean commit then open .3.14.
- `2026-10-05` REPAIR-0723: actual109 profiles controls107pass/two desired-order failures/0ignored/0filtered/70.17s. Both public closes hold call row before separate authority guard; NOWAIT55P03/late row wait observed. Success200/late409 and minimum409/late200 retain2 admissions. All367 pins match/source restored/all321 qualified source hashes reverified; native PG22691 absent/63619 refused, jobs consumed. Both baseline producers tracked/exact public apply/hash checks0; target/peer_recruitment_close_guard_proof.json.
- `2026-10-05` DOC0279: guarded cleanup removes0/0bytes, frozen manifest/residue agree268 kept/0 retirable/no declared-reach strays. Fixtures0 reducible/12 PG payloads kept;9675 cache bins/54225868522bytes retained, no checked logs. All268 directories/devices/receipts and protected9/FIFO/publisher3/APK3 outputs preserved; jobs consumed. Evidence target/cleanup_2026-10-05/.
- `2026-10-05` REPAIR-0722: actual112-test unchanged-production post-read baseline110pass/two desired-order failures/zero ignored or filtered; each direction revoke finishes before held INSERT/card-request commit, live/writer-first controls pass. All367 pins match, exact source restored, jobs consumed/PG19107 absent/61884 refused. Complete close/response/third-scope guard order .3.9.2 next; target/peer_recruitment_revocation_proof.json.

- `2026-10-05` REPAIR-0721: four original stale-BEGIN effects reproduced; final six actual-wait HTTP controls/finite positives and125 PG pass/zero ignored or filtered, server library293/four declared ignores, final strict server Clippy0/fmt/book/pages pass. Final367 pins match; jobs consumed, successful clusters removed/native endpoints closed. DEV lossless rotation30 retired24/kept55; snapshot/stale-feature/hidden-target book limits corrected. Revocation .3.9 next, hidden-call .3.10 follows; target/peer_recruitment_time_proof.json.

- `2026-10-04` REPAIR-0720: durable offer/expiry retention, guards/prefixes/fresh time, migration127/view and inspection/breaker agreement qualify137 actual PG passes/eleven new controls; Core budget7/Server library293 pass with79filtered/4declared ignores, strict Core/Server Clippy0, fmt/book/pages pass. One test type/schema prose repaired without weakening gates; final366 pins and consumed/stopped job evidence in target/peer_central_exposure_final_proof.json. Recruitment helper .3.7 next.

- `2026-10-04` REPAIR-0718: actual unchanged-code three-failure zero-token baseline; shared conservative local settlement and pre-dispatch release qualify,10 budget controls/full248 node+core tests/0fail/5declared default-ignored/26blocks/strict clippy/fmt/book/pages/docpaths/ledger pass. Frozen inputs match; original baseline bytes/three failed fixtures/sample retained; central .6.2 next.

- `2026-10-04` REPAIR-0717: three adopted held-guard lifecycle paths/two new unwind+silent controls/all95 adapter tests/strict clippy/fmt/book/pages/docpaths/ledger pass; final inputs stable/stale kill stderr absent, one intentional private panic FIFO retained/all ordinary fixtures removed.

- `2026-10-04` REPAIR-0716: native held-FIFO/two consumed children, three new closure/Drop controls/all93 adapter tests/strict clippy/fmt/book/pages/docpaths/ledger pass; final book bindings10pass, successful fixtures empty; legacy adoption next.

- `2026-10-04` — REPAIR-0715: baseline two-pass/three-fail signed usage reproduced; final90 adapter tests/strict clippy/fmt/book pass, initial85-pass/five denied-ps failures retained and native rerun verified; stale-PID test cleanup owned next.

- `2026-10-04` — REPAIR-0714: seven new/103 affected controls/native trust/lifecycle/seven zero-child/current private retained pair proof pass; all cleanup consumed/local input/auth/TLS parents done with no production authority/book synchronized.

- `2026-10-04` — REPAIR-0713: seven new/96 affected controls/native ten actual response cases/current private source proof pass; nine coarse refusals/one positive/oversize truthful partial/all cleanup/book synchronized.

- `2026-10-04` — REPAIR-0712: eleven new/89 affected controls/native final/private current proof pass; one actual protected loopback POST/all cleanup/source bytes unchanged/book synchronized.

- `2026-10-04` REPAIR-0711:9new/55 controls/private native six-event2024B exact/eight pure response refusals/copied snapshots/current unchanged key/closed FD/book pass; synthetic child evidence/actual starts0/HTTP0/VM0/provider0, no ID/usage/spend/transport/launch authority; actual TLS producer next.

- `2026-10-04` REPAIR-0710:9new/57 controls/native anonymous76B stdin/key-FD absent/one monitored reaped child/four no-child refusals/current private unchanged source/closed FD proof/book pass; PIPE_BUF512 nonblocking handling/exact bool/source compile repairs, stderr0/no HTTP/VM/provider/spend/launch/zeroization claim.

- `2026-10-04` REPAIR-0709:11new/59 controls/actual distinct8.22.0-OpenSSL3.6.4 TLS/trust/name/lower/redirect fixture/current proof pass; OS minimum flag failure/no-min TLS1.2 rooted, fixture syntax/reset traces repaired; nine public children/threads consumed/stderr0; no API key/VM/external provider/production.

- `2026-10-04` REPAIR-0708:9new/39 controls/native synthetic key/input-before-read/cursor/stdin-only one reaped child/same-byte replacement/redaction/current private readback/book pass; provider0/VM0/no authorization/no zeroization claim, all jobs consumed; actual TLS next.

- `2026-10-04` REPAIR-0707:8new/30 controls/native481B private absent-key profile/same-byte inode refusal/numeric-host root/repair/current CLI redacted proof/book pass; reads0/provider0/VM0/all jobs consumed, JIT lease/TLS next.

- `2026-10-04` REPAIR-0706:7new/85 controls/pure nested-fetch census first accepted then refused/literal URL and two29389B actual requests exact/fresh guest one POST/200+403+403/current source proof/book pass; all jobs consumed, protected production auth/TLS next.

- `2026-10-04` REPAIR-0705:5new/78 controls/native three pre-child refusals/active POST-before-cancel/charged call/partial console/consumed cleanup/current full pins/source zero disk/book pass; preparation/regression closes, production auth/input next.

- `2026-10-04` REPAIR-0704:5new/73 controls/same-byte regular-name actual guest/all8 physical/one synthetic Codex POST/200+403+403/CRLF repair/full pins/source zero disk/current judge/book pass; all jobs consumed, active cancellation next.

- `2026-10-04` REPAIR-0703:9new/65 controls/native paused five-FD startup/cancelled graceful0/reaped/full immutable pins/current judge/book pass; source disk unchanged, actual guest next.

- `2026-10-04` REPAIR-0702:13new/79 controls/native complete165604936B gzip/all eight decoded extents/generated/copies/full1GiB zero disk/current readback/book pass; worker consumed, actual guest next.

- `2026-10-04` REPAIR-0701:9new/40 controls/nine generated entries/required bridge/shared template byte equality/native metadata/syntax pass; no VM/provider, book/gates pass.

- `2026-10-04` REPAIR-0700:15new/54 controls/actual private401MB initial+consumed pins/raw28517208B preservation+parent readback pass; native worker consumed/no VM/provider, book/gates pass.

- `2026-10-04` REPAIR-0699:7new/62 controls/actual54 prefixed entries401687156B/independent private all-body and public all-metadata/body pass; worker/four OS queries consumed, book/gates pass.

- `2026-10-04` REPAIR-0698: fixed placement14new/46 affected controls/native retained source metadata and unchanged prior census pass; no image/launch promotion, book/gates pass.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.3.5.1`): actual captured focused summary8 tests/OK/rc=0 and complete-log SHA parsed, unsupported historical12 claim explicitly superseded; code/native results unchanged/book pass, no rerun/jobs.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.3.5`): native shared Writer262144B boundary plus65827B positive/262145B zero-write refusal/private derived readback pass; false64KiB-cap claims corrected,8 existing controls/book pass, no code/category change.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.3.3.1`): actual six qualified datasets900 rows/855 paths/45 overlaps and prefixed Codex metadata plan measured,6new/32 controls/book pass/no children. Three source alias-to-directory transitions rooted/owned for policy and physical guest regression, no image promotion.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.3.2`): bounded gzip/private exact input-before-footer output and actual10229904B/two complete decoded digest readers/private pin agree;14new/50 controls/book pass, one worker consumed. Partial writes/returned-block split scopes explicit; image/launch due.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.3.1`): actual bounded base307 rows/public full decoded digest/all names/two sample bodies/private independent geometry agree,11new/55 controls/book pass. Cwd/bounds/public-option failures owned/fixed/retained, all jobs consumed; image/launch due.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.2.2.3`): three actual selected APK newc/private FD hashes/public-snapshot byte-field readback/OS metadata agree;11new/98 controls/book pass, workers and seven OS queries consumed. Default tar intact, image/launch due.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.4`): due daily cleanup retires1 stopped/uncited cluster through guard,52665224 logical bytes; frozen/residue agrees,259 kept/0 retirable/no declared-reach strays, fixtures0 reducible. Publisher pins/strict APK evidence unchanged, all jobs consumed/book pass.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.2.2.2`): first actual checksum-kind refusal owned, ten symlink hashes independently measured/repaired; three strict selected datasets/24 entries/18 checksums equal public reference,14new/87 controls/book pass, workers consumed. Actual newc still due.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.2.2.1`): actual pinned APK member ranges/hashes match public gzip and separate fresh slices; three declared datahash values bound, eight new/73 controls/book pass, three workers consumed. Strict payload conversion remains due.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.2.1`): actual three pinned APK raw/public datasets and producer re-derived; sections/PAX/eight body checksums measured, three workers reaped, six new/27 controls/book pass. Declared datahash/signatures/strict conversion remain due.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.3.1`): protected pinned-stdin six ISO members/listing stream with native overflow/cancel retention;9 monitored readers/version and8 original native guard results consumed. Thirteen new/157 controls/private rehash/book pass, APK/initramfs/image semantics still due.

- `2026-10-04` (`.4.3.2.2.2.1.3.2.2.3.2`): actual two pinned tar-to-newc conversions/independent field/body/private rehash and7 public sample commands pass;15 new/144 controls, all jobs consumed/book builds. Exact extents/time choices and corrected failed diagnostics in canonical REPAIR-0692 record; no image/VM/provider/node promotion.

- `2026-10-03` (`.4.3.2.2.2.1.3.2.1`): nine new/51 affected native
  controls pass, no skip; actual inherited ACL before-byte refusal, late synthetic
  marker before witness/repair, independent output limits/partial/held-parent
  controls, book builds; target/peer_harness_prepared_storage_* evidence.
  No other Git repo written or VM/provider started; all test jobs consumed.

- `2026-10-03` (`.4.3.2.2.2.1.3.1.2.2.2`): eight finite native
  cases qualify, hard/tree zero-child refusals,20 controls and independent native
  calibration pass; target/peer_harness_monitored_worker_{native_qualified.json,controls_final.log,metric_regression.json}.
  Observed CPU/footprint overshoot retained, unknown peak/tree/stop totals never
  zero, unfinished cleanup handle stays owned; all jobs consumed, book builds.

- `2026-10-03` (`.4.3.2.2.2.1.3.1.2.2.1`): six new/49 affected
  controls pass, actual public five queries/metric calibration pass, failed-fixture
  census empty and jobs consumed; target/peer_harness_owned_cleanup_* logs/receipts.
  Native zombie-group EPERM independently diagnosed, strict public census controls.
  Book builds, no Rust/VM/provider/status/gate promotion.

- `2026-10-03` (`.4.3.2.2.2.1.3.1.2.1`): native public counter calibration
  qualifies, one child reaped, six controls/book pass; target/peer_harness_process_metrics_native_qualified.json
  and target/peer_harness_process_metrics_controls_qualified.log. Direct-process
  samples only; corrected Mach units and living-phase comparison, no hard cap.

- `2026-10-03` (`.4.3.2.2.2.1.3.1.1`): actual final six finite native
  children reaped, independent Python/public C ABI memory/CPU counterexamples,
  strict judge refuses with rc=1; no VM/provider. Three controls pass/zero skip,
  book builds. target/peer_harness_preparation_limits_native_final.json and
  target/peer_harness_preparation_limits_controls_first.log; earlier failures kept.

- `2026-10-03` (`.4.3.2.2.2.1.2.2`): actual final five public runtime
  queries qualify QEMU/curl/HVF/pipe/virt, readonly installation state unchanged;
  zero VM/provider workloads, launch false. First ARM machine omission retained
  and fixed. Fifteen controls pass/zero skip, book builds, all groups/results
  consumed. target/peer_harness_runtime_dependency_{actual_final.json,controls_qualified.log}.

- `2026-10-03` (`.4.3.2.2.2.1.2.1`): actual retained three public assets
  qualify through protected operator fixture, zero VM/provider starts, launch
  false. Seven profile and thirteen affected guest controls pass/zero skip, book
  builds; all results consumed, no jobs. Receipts/logs under
  target/peer_harness_runtime_profile_* and target/peer_harness_profile_guest_regression.log.

- `2026-10-03` (`.4.3.2.2.2.1.1`): seven local Python controls pass/zero
  skip, actual native inherited-ACL before-byte refusal and held-parent replacement
  writing; bounded links/modes/metadata/descriptor refusals. First expanded fixture
  mode error retained, then corrected; book builds, no provider/VM/job.
  `target/peer_harness_private_store_controls_{final,qualified}.log`.

- `2026-10-03` (`.4.3.2.2.1.4`): readonly completed-receipt/pinned-asset
  census rc=0, logical/allocated totals distinct, same-volume paths; two controls
  pass/zero skip, book builds. No VM/provider/background job. Capture and logs
  `target/peer_harness_guest_assessment_{final.json,controls_final.log}`.

- `2026-10-03` (`.4.3.2.2.1.3.3`): actual final no-NIC Codex synthetic
  completion passes 28 observations, one fresh attributed response and one
  authenticated fixture POST, QEMU exit 0/no timeout; all reaped. Eleven guest
  controls/zero skip and strict retained-receipt rejudgment pass; book builds.
  `target/peer_harness_guest_inference_{mcp_final.json,controls_qualified.log}`.

- `2026-10-03` (`.4.3.2.2.1.3.2`): eight host broker controls pass/zero skip,
  actual curl HTTP/TLS and bounded cancellation/deadline/size/route/trust refusals;
  all children/threads consumed/reaped. Book builds. Final retained log
  `target/peer_harness_broker_controls_final.log`; guest inference remains due.

- `2026-10-03` (`.4.3.2.2.1.3.1`): actual Linux Codex 0.160.0 version/help
  and private named character-device exchange, QEMU/HVF exit 0; all 23 required
  observations pass. Seven script controls/0 skip; original one-disk actual boot
  still passes; book builds. Final channel/boot-regression and control receipts
  under `target/peer_harness_guest_channel_*`; all results consumed/reaped.

- `2026-10-03` (`.4.3.2.2.1.2`): actual QEMU 11.1.1/HVF guest exit 0,
  15 required observations pass; living host receipts before/after only, host
  bytes unchanged. Full private disk root, one block device and only loopback;
  four script controls pass/0 skip, book builds. No harness/gateway/provider.
  `target/peer_harness_guest_boot_{final.json,controls_final.log}`; all reaped.

- `2026-10-03` (`.4.3.2.2.1.1`): published installed Codex schema generation
  exits 0; QEMU 11.1.1 public ARM virt help confirms pipe backend and hvf/tcg.
  Native domain rules lack exact destination-port qualification; custom SBPL is
  unsupported. Selected guest experiment only; no guest, provider or runtime
  launcher started. Book passes; contract/inventory receipts retained.

- `2026-10-03` (`.4.3.2.1`): actual CLI startup/local Responses fixture and
  paired MCP startup control complete; four outer child exits 0. Native active
  proxy/host-file controls discriminate permitted state from denied private
  access, but a second localhost port is reachable. Three script controls pass;
  book builds. `target/peer_harness_startup_final.json`,
  `target/peer_harness_startup_controls_final.log`. Production profile false;
  no live provider. Rejected timeout/invalid-config controls retained.

- `2026-10-03` (`.4.3.1`): installed Codex 0.160.0 / Claude 2.1.288 version
  and help, five exits 0 with local state. Codex public helper baseline admits
  synthetic private reads/environment; restricted-read candidate discriminates
  allowed input from denied private access with both child exits 0. One judge
  control passes; book builds. `target/peer_harness_boundary_final.json`,
  `target/peer_harness_boundary_controls.log`, local version/help receipt.
  Initial denied interpreter launch retained, not a qualification. No provider.

- `2026-10-03` (`.4.2.2.3`): consume REPAIR-0680's broader result after commit:
  139 pass/0 fail/3 documented skips, job reaped. New/retained-previous identity
  qualifier: 13/13, exit 0; permissive-umask journal rehearsal: both readers past
  journal, exit 0. Three new Python controls, 17 rehearsal self-tests and two
  existing pair-probe controls pass. Book builds. Retained logs/JSON in
  `target/peer_identity_rollback_*`; local synthetic scope only.

- `2026-10-03` (`.4.2.2.2`): initial and final full-run library leg: 49 pass,
  0 fail, 1 explicitly invoked child helper ignored in ordinary listing.
  Final focused CLI: 12 pass/0 fail, after 11 pass/1 incorrect assertion on the
  first run. Final all-targets strict node lint rc=0; formatting and book pass.
  Broader node suite remains in flight at commit; consume its log before pivot.
  `target/peer_identity_pair_{lib,cli,cli_after,all,final_clippy_after}.log`.

- `2026-10-03` (`.4.2.2.1`): the synthetic pair probe distinguishes both
  coherent identities from the interrupted mixed pair; the `6939d38a` reader
  attempts a handshake with it. Two Python probe controls pass; native macOS
  directory locking discriminates independent opens; `make book` passes.
  `target/peer_identity_pair_{before.json,probe_controls.log,design_book.log}`
  and `target/peer_identity_directory_lock_probe.json`.

- `2026-10-03` (`.4.2.1`): original public CLI controls 3 pass/4 expected failures;
  public ACL probe confirms inherited read grant after `0600`; repaired full node
  suite 127 pass/0 fail/2 live tests ignored; final library 41 and CLI 8 pass;
  strict all-targets node clippy and formatting pass; book builds; `make gate`
  passes all 26 doctrines (`target/peer_identity_gate.log`). Logs in
  `target/peer_identity_{before,acl_after,final_lib,final_cli,clippy,book}.log`.

- `2026-10-03` (`.1`): the demonstration, 34 checks passed; the live suites 21, 5, 46, 6 + 1 and 104 passed, 0 failed; the library claims 11 passed; `rb-node --help` run; strict clippy clean.

## Commit Log

- `REASONBRAID-DOC-0301` (`.4.3.2.2.2.3.20.6.4.4.3`): eleven adjacent suites260/source/raw/native confirmation and required lossless LIVE rotation; exact commit through Git.

- `REASONBRAID-REPAIR-0757` (`.4.3.2.2.2.3.20.6.4.4.2`): retain prune caller Shared scopes, qualify focused87 and strict/library/fmt/source/raw/native closure; exact commit through Git.

- `REASONBRAID-DOC-0300` (`.4.3.2.2.2.3.33`): guarded daily cleanup and exact retained evidence/cache inventories; exact commit through Git.

- `REASONBRAID-DOC-0299` (`.4.3.2.2.2.3.20.6.4.4.1`): qualified current-original prune checkpoint, restored source, bounded reader/archival proof and book corrections; exact commit through Git.

- `REASONBRAID-DOC-0294` (`.4.3.2.2.2.3.20.6.4.3.3`): qualify nine adjacent suites220 on unchanged508/history19, focused/Rust evidence carry and native closure; close R0756 parent and sync book/live/canonical/task. Resolve exact commit in Git; authorized tooling adoption next after clean boundary.

- `REASONBRAID-REPAIR-0756` (`.4.3.2.2.2.3.20.6.4.3.2`): retain possible-duplicate caller coordination, final focused80/four bounded snapshots/Shared3, strict0/library293+4 exact297/fmt0/source/native signoff; preserve baseline, normalize only3 inherited borrows, rotate DEV losslessly and sync live/book/canonical records. Resolve exact commit via Git; adjacent .3.3 next, then authorized rustdoc/gradual xtask adoption.

- `2026-10-23` — REASONBRAID-DOC-0293 (leaf PEER-COLLAB.4.3.2.2.2.3.20.6.4.3.1): qualify/archive possible-duplicate current-original races with independent reservation reader and exact restoration/native closure. Resolve exact commit in Git; R0756 repair .3.2 follows clean boundary.

- `2026-10-23` — REASONBRAID-DOC-0292 (leaf PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.2): consume exact nine-suite adjacent220 qualification and complete raw/source/native closure on unchanged R0753 inputs; close plain replay parent only. Exact commit derives from Git; possible-duplicate replay starts after clean boundary.

- `2026-10-23` — REASONBRAID-DOC-0291 (leaf PEER-COLLAB.4.3.2.2.2.3.31): clarify built retirement mechanisms and their remaining qualification/retry limits in the overview; exact commit derives from Git. Adjacent replay .20.6.4.2.2 only after clean native boundary.

- `2026-10-23` — REASONBRAID-REPAIR-0755 (leaf PEER-COLLAB.4.3.2.2.2.3.32): derive plan/status prefix membership from staged canonical registry, retain historical fact with stable pointer, qualify public original/fixed controls. Exact commit derives from Git subject; .31 only after clean native boundary.

- `2026-10-23` — REASONBRAID-DOC-0290 (leaf PEER-COLLAB.4.3.2.2.2.3.30): reconcile review framing with its historical exit while preserving all status values/gate rows; own detector-root and retirement-overview findings. Resolve exact commit in Git; next P1 .32 only after clean boundary.

- `2026-10-23` — REASONBRAID-DOC-0289 (leaf PEER-COLLAB.4.3.2.2.2.3.29): complete due guarded cleanup with frozen/residue299 exact/0 removals, preserved input/FIFO/cache/log evidence and latest-only record. Exact commit derives from Git subject; .30 only after clean per-leaf boundary.

- `2026-10-23` — REASONBRAID-REPAIR-0754 (leaf PEER-COLLAB.4.3.2.2.2.3.28): refuse unavailable/unusable census as3 UNVERIFIED, preserve actual blocking/clear classification and probe cleanup, publish complete help and bounded native/restricted qualification. Resolve exact commit from Git subject; due cleanup .29 only after the clean boundary.

- `2026-10-23` — REASONBRAID-REPAIR-0753 (leaf PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.2): retain plain replay caller coordination; qualify original lifetime orders/Shared compatibility, preserve source/producer contracts and close focused lint/library/native checks. Exact commit derives from Git subject. Adjacent confirmation remains pending; P1 handoff .28 starts only after the clean per-leaf boundary.

- `2026-10-22` — REASONBRAID-DOC-0288 (leaf PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.1): qualify/archive original plain replay baseline, restore exact sources, preserve diagnostic negative/follow-up and honor checkpoint pause. Exact commit derives from Git subject; pending .20.6.4.2.1.2 only after explicit director resume.

- `2026-10-22` — REASONBRAID-DOC-0287 (leaf PEER-COLLAB.4.3.2.2.2.3.26.2.3): complete scoped preparation qualification with matched protected-worker positives/intentional negatives, frozen replay producers and native closure. Exact commit derives from Git subject; parents26.2/26 complete; plain20.6.4.2 is next after clean boundary.

- `2026-10-22` — REASONBRAID-REPAIR-0752 (leaf PEER-COLLAB.4.3.2.2.2.3.26.2.2): scoped preparation implementation checkpoint with conservative fallback, matched controls/full selected286/native closure and readbacks. Exact commit derives from Git subject. DOC-0287/.26.2.3 owns protected profiles worker qualification; parent remains active.

- `2026-10-22` — REASONBRAID-DOC-0286 (leaf PEER-COLLAB.4.3.2.2.2.3.26.2.1): recover bounded preparation contracts and exact sixteen-case original build-request baseline; preserve explicit native qualification requirements. Exact commit derives from Git subject; implementation remains pending until the clean boundary.

- `2026-10-22` — REASONBRAID-REPAIR-0751 (leaf PEER-COLLAB.4.3.2.2.2.3.26.1): validate metadata/refusals before supervised preparation while retaining every valid wrapper run's full build. Exact commit derives from Git subject; .26.2 remains pending until this clean boundary.

- `2026-10-22` — REASONBRAID-DOC-0285 (leaf PEER-COLLAB.4.3.2.2.2.3.20.6.4.1.2): consume full unchanged PG gate and native closure, finish quarantine qualification/book/live/canonical lockstep after implementation27bf8d45. Exact commit derives from Git subject. Preparation .26.1 remains pending until this clean boundary.

- `2026-10-22` — REASONBRAID-REPAIR-0750 (leaf PEER-COLLAB.4.3.2.2.2.3.20.6.4.1.1): verified quarantine implementation checkpoint; exact commit derives from Git subject. Adjacent qualification remains active under .1.2/DOC-0285 with unchanged runner69699; no completed-parent or handoff-ready claim.

- `2026-10-21` — `REASONBRAID-DOC-0284` (leaf `PEER-COLLAB.4.3.2.2.2.3.25`): record the director pause checkpoint in the durable pointer/frontier/live records. Resolve exact commit in Git; wait for explicit resume, then quarantine .20.6.4.1 remains the next pending leaf.

- `2026-10-21` — `REASONBRAID-DOC-0283` (leaf `PEER-COLLAB.4.3.2.2.2.3.24`): close the owned persistent diagnostic runtime through its documented lifecycle, qualify unchanged native handoff0 and preserve R0749 source/raw/status custody. Book/live/canonical/task aligned; resolve exact commit in Git. Quarantine .20.6.4.1 next from clean state.

- `2026-10-21` — `REASONBRAID-REPAIR-0749` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.6.3`): retain node-revoke caller coordination; qualify both lifetime orders and original guard/domain contracts with immutable baseline, seven ordinary controls and full source/raw/native custody. Book/live/canonical/task/replay aligned; resolve exact commit in Git. Quarantine .20.6.4.1 remains pending until this clean commit.

- `2026-10-21` — `REASONBRAID-DOC-0282` (leaf `PEER-COLLAB.4.3.2.2.2.3.23`): overdue guarded zero-removal cleanup, exact retained custody and latest record/book/live sync. Resolve exact commit in Git; node-revoke .20.6.3 next under resumed PNT.

- `2026-10-09` — `REASONBRAID-REPAIR-0748` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.6.2`): retain token caller Shared coordination/fresh postwait eligibility; frozen-v2 crash recovery strict0/library293+4/PG210, complete source/raw/native custody and book/live/canonical/task/replay sync. Resolve work-unit commit in Git. Stop at its committed clean handoff; node revoke .20.6.3 remains pending.

- `2026-10-06` — `REASONBRAID-REPAIR-0747` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.6.1`): qualify immutable seven-kind public retirement baseline60pass/exact14 races; restore every original and preserve raw/source/native/replay custody, align book/live/canonical and own P1 individual repairs. Resolve exact commit in Git. Next .20.6.2 pending from clean handoff.

- `2026-10-06` — `REASONBRAID-REPAIR-0746` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.5.3`): qualify complete breaker principal coordination and unchanged admitted contracts; preserve original producer/full source/raw/native evidence, align book/live/canonical/replay. Resolve exact commit in Git. Next .20.6.1 pending from clean handoff.

- `2026-10-06` — `REASONBRAID-REPAIR-0745` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.5.2`): complete and qualify principal-aware revocation, preserving original producer and admitted outcomes; align book/live/canonical/replay and lossless changelog rotation. Resolve exact commit in Git. Next .20.5.3 from clean commit.

- `2026-10-06` — `REASONBRAID-REPAIR-0744` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.5.1`): qualified immutable four-verb caller-retirement baseline, original source restoration and book/live/canonical/replay sync; resolve exact commit in Git. Next .20.5.2 from clean commit.

- `2026-10-06` — `REASONBRAID-REPAIR-0743` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.2`): implement and qualify restricted retirement consequence, receipt/count/recovery and namespace failure semantics; resolve exact commit in Git. Next .20.5.1 from clean commit.


- `2026-10-06` — `REASONBRAID-DOC-0281` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.1`): durably accept director-selected Option A across ROADMAP/canonical/book/live/task records; no executable change or new runtime result. Resolve exact commit in Git. Implementation .20.4.2.2.2 next from clean commit.

- `2026-10-06` — `REASONBRAID-REPAIR-0742` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.4.2.1`): complete source-bound retirement cleanup contract proposal, book/live/canonical sync and routine lossless LIVE rotation. Resolve exact commit in Git. Production .20.4.2.2 blocked on the explicit owner choice; no Rust or new runtime qualification.

- `2026-10-06` — `REASONBRAID-REPAIR-0741` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.4.1`): closed original public settlement baseline16pass/exact3 desired failures and self-retry trap; original Rust restored, immutable producer/replay/full raw/source/native evidence retained, book/live/canonical qualification and immediate P1 repair owned. Resolve exact commit in Git. Next .20.4.2 pending after clean commit.

- `2026-10-06` — `REASONBRAID-REPAIR-0740` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.10.1`): closed scoped call-token admission-census repair, preserved original red producer,36 ordinary/18 admission/17 token controls/script-controls0 and same140/73 population; four read labels/20 closure counts and maintained claims corrected, full historical evidence retained. Resolve exact commit in Git. Next .20.4.1 pending after clean commit.
- `2026-10-06` — `REASONBRAID-REPAIR-0737` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.1`): qualify real foreign TenantAdmin premise and two administrative retirement races,10 PG passes/exact2 desired failures; source/raw/native closure and24086B immutable replay/361 restored inputs. Book/live/canonical/task aligned; resolve exact commit in Git. P1 .20.2 next after clean handoff.

- `2026-10-06` — `REASONBRAID-REPAIR-0736` (leaf `PEER-COLLAB.4.3.2.2.2.3.21.2`): explicit zero/one-record no-safe-cut refusal,13 controls/44 self-controls/script-controls0 after exact10-error baseline; book/live/canonical aligned, parent .21 complete. Resolve exact commit in Git; .20.1 next.

- `2026-10-06` — `REASONBRAID-REPAIR-0735` (leaf `PEER-COLLAB.4.3.2.2.2.3.21.1`): protect permanent live-status content at public check/plan/apply;11 controls/42 self-controls/staged script controls0, exact refusal/falsification/whole-section retention, synchronized docs. Resolve exact commit in Git; .21.2 next.

- `2026-10-06` — `REASONBRAID-REPAIR-0734` (leaf `PEER-COLLAB.4.3.2.2.2.3.18.2`): retain closing-principal guards/fresh liveness and bounded refusal coordination;274 PG/strict0/library293-four unchanged ignores, full frozen/raw/native teardown. Book/live/canonical/tasks aligned; resolve exact commit in Git. Next P1 .21.1 after clean handoff, then .20.1.

- `2026-10-06` — `REASONBRAID-REPAIR-0733` (leaf `PEER-COLLAB.4.3.2.2.2.3.18.1`): qualify earlier/queued closing-principal retirement gaps,186 PG passes/two desired failures/zero warnings; preserve20854B immutable replay and exact337 original sources, book/live/canonical sync. Resolve work-unit commit in Git; P1 .18.2 pending clean native handoff.

- `2026-10-06` — `REASONBRAID-DOC-0280` (leaf `PEER-COLLAB.4.3.2.2.2.3.19`): preserve proof-owned artifacts and verified daily zero-removal sweep; timestamped latest record/book/live sync. Resolve work-unit commit in Git; closing-principal .3.18 next after native clean handoff.

- `2026-10-06` — `REASONBRAID-REPAIR-0732` (leaf `PEER-COLLAB.4.3.2.2.2.3.14.4.2`): repair global actor-cap coordination, four ordinary controls/269 fresh PG/strict0/library293-four declared ignores, precise historical/current book and lossless ledger rotation; resolve work-unit commit in Git. Next closing-principal .3.18 pending clean handoff.

- `2026-10-05` — `REASONBRAID-REPAIR-0731` (leaf `PEER-COLLAB.4.3.2.2.2.3.14.4.1`): actual cross-tenant global actor escape5 under4,181 passes/exact1 desired failure and sequential/distinct-actor positives;334 frozen/full raw/native teardown,12319B replay and all332 original source restoration exact. Immediate P1 .14.4.2 pending clean handoff; resolve work-unit commit in Git.

- `2026-10-05` — `REASONBRAID-REPAIR-0730` (leaf `PEER-COLLAB.4.3.2.2.2.3.14.3.2.2`): complete guarded open/fresh policy/atomic records and checked thread identity; final179 profiles/adjacent86 exact-source reuse/strict0/library293-four declared ignores, staged admission140/73 reconciled, replay/raw/native evidence and lossless DEV32 rotation. Next .14.4 pending clean handoff; resolve work-unit commit in Git.

- `2026-10-05` — `REASONBRAID-REPAIR-0729` (leaf `PEER-COLLAB.4.3.2.2.2.3.14.3.2.1`): choose complete bounded open contract from four actual baselines, preserving source qualification and planned/current book distinction. Atomic implementation .14.3.2.2 next after clean checkpoint; resolve work-unit commit in Git.

- `2026-10-05` — `REASONBRAID-REPAIR-0728` (leaf `PEER-COLLAB.4.3.2.2.2.3.14.3.1`): qualify actual trusted-service foreign-principal retirement baseline126 PG passes/two desired failures; restore exact sources and preserve public producer/book/live limits. Complete open .14.3.2 pending until clean checkpoint; resolve work-unit commit in Git.

- `2026-10-05` — `REASONBRAID-REPAIR-0727` (leaf `PEER-COLLAB.4.3.2.2.2.3.14.2.2`): qualify selected foreign offer/public direction order,127 actual PG passes/two desired-wait failures; original source restored, exact producer preserved and LIVE rotation lossless. Complete P1 open guard/time/principal routing repair .14.3 next only after clean checkpoint; resolve work-unit commit in Git.

- `2026-10-05` — `REASONBRAID-REPAIR-0726` (leaf `PEER-COLLAB.4.3.2.2.2.3.14.2.1`): qualify immutable directory-clock effects128 PG passes/two desired exclusion failures; restore exact sources and preserve producer, complete bounded repair remains P1. Next public direction .14.2.2 only after clean checkpoint; resolve work-unit commit in Git.

- `2026-10-05` — `REASONBRAID-REPAIR-0725` (leaf `PEER-COLLAB.4.3.2.2.2.3.14.1`): qualify immutable public open-admission versus grant/boundary revocation,127 actual PG passes/two desired-order failures; original sources restored and producer durable. Next directory .14.2 after clean commit; resolve work-unit commit in Git.

- `2026-10-05` — `REASONBRAID-REPAIR-0724` (leaf `PEER-COLLAB.4.3.2.2.2.3.9.2.2`): retain complete recruitment authority scopes before call rows, borrowed admissions/card/effects, explicit scope refusal/retry;179 PG/final strict/library293 qualified. Next open .3.14 after clean commit; resolve work-unit commit in Git.
- `2026-10-05` — `REASONBRAID-REPAIR-0723` (leaf `PEER-COLLAB.4.3.2.2.2.3.9.2.1`): qualify close row-before-admission guard order and both outcomes, restore exact source/track baseline producers; complete close/response .9.2.2 next, then open .3.14. Resolve work-unit commit in Git.
- `2026-10-05` — `REASONBRAID-DOC-0279` (leaf `PEER-COLLAB.4.3.2.2.2.3.13`): record zero-removal guarded cleanup and preserve proof-owned artifacts; complete recruitment ordering .3.9.2 next. Resolve work-unit commit in Git.
- `2026-10-05` — `REASONBRAID-REPAIR-0722` (leaf `PEER-COLLAB.4.3.2.2.2.3.9.1`): qualify remote-join revocation completion order, restore exact source and document current limit; parent retains complete ordering repair .3.9.2. Resolve work-unit commit in Git.

- `2026-10-05` — `REASONBRAID-REPAIR-0721` (leaf `PEER-COLLAB.4.3.2.2.2.3.7`): fresh recruitment time after preceding waits; actual four-effect baseline, final125 PG controls/293 library/strict lint, lossless DEV rotation and precise book qualification. Resolve this work-unit commit in Git; next .3.9 only after clean handoff.

- `REASONBRAID-REPAIR-0720` (`.4.3.2.2.2.3.6.2.2`): durable guarded offers retain central allowance past expiry; migration127/backfill/view and shared inspection/breakers,137 PG controls/strict lint/library pass, wire/schema constraints preserved; recruitment-time .3.7 next before binding/report/journal.

- `REASONBRAID-REPAIR-0719` (`.4.3.2.2.2.3.6.2.1`): actual worker/PG ordinary failure expiry baseline25pass/sole desired-denial fails; original source restored/strict lint/doc gates pass, stamped-hold book corrected, LIVE lossless34th rotation; central delivery protection and late-receipt binding/typed report/atomic journal remain owned.
- `REASONBRAID-REPAIR-0718` (`.4.3.2.2.2.3.6.1`): reason-only failure retains unmeasured token holds after direct/proven/output-bound failure; three-failure baseline/10 budget controls/full248 node+core tests/strict lint/book pass; SDK1/core arithmetic unchanged, central .6.2 next.

- `REASONBRAID-REPAIR-0717` (`.4.3.2.2.2.3.5.2`): replace stale-PID test cleanup with owned guards, meaningful reaping/independent cancellation/unwind/startup controls, exact fixture branch preservation; parent .5 closed, host admission .3.2 next.

- `REASONBRAID-REPAIR-0716` (`.4.3.2.2.2.3.5.1`): private lifetime FIFO/native and actual Rust qualification, test-only fixture feature, lossless note rotation/index reconciliation; .5.2 adoption next.

- `2026-10-04` — `REASONBRAID-REPAIR-0715` (leaf `PEER-COLLAB.4.3.2.2.2.3.1`): invalid and overflowing Codex usage stays unknown.

- `2026-10-04` — `REASONBRAID-REPAIR-0714` (leaf `PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.2`): actual credential TLS trust/lifecycle/identity/local parent closure.

- `2026-10-04` — `REASONBRAID-REPAIR-0713` (leaf `PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.1`): actual bounded adverse TLS responses/private reflection refusal.

- `2026-10-04` — `REASONBRAID-REPAIR-0712` (leaf `PEER-COLLAB.4.3.2.2.2.2.3.2.2.2`): actual fixed protected credential TLS producer/private response.

- `2026-10-04` — `REASONBRAID-REPAIR-0711` (leaf `PEER-COLLAB.4.3.2.2.2.2.3.2.2.1`): bounded private provider response/reflection filter.

- `2026-10-04` — `REASONBRAID-REPAIR-0710` (leaf `PEER-COLLAB.4.3.2.2.2.2.3.2.1`): checked anonymous credential stdin/private monitored lifecycle.

- `2026-10-04` — `REASONBRAID-REPAIR-0709` (leaf `PEER-COLLAB.4.3.2.2.2.2.3.1`): actual public provider TLS runtime/minimum/trust/name/redirect qualification.

- `2026-10-04` — `REASONBRAID-REPAIR-0708` (leaf `PEER-COLLAB.4.3.2.2.2.2.2.2`): protected JIT credential lease/input binding/redacted lifecycle.

- `2026-10-04` — `REASONBRAID-REPAIR-0707` (leaf `PEER-COLLAB.4.3.2.2.2.2.2.1`): protected provider configuration intent/no-read credential reference.

- `2026-10-04` — `REASONBRAID-REPAIR-0706` (leaf `PEER-COLLAB.4.3.2.2.2.2.1`): strict bounded nested provider input/refusal before dispatch.

- `2026-10-04` — `REASONBRAID-REPAIR-0705` (leaf `PEER-COLLAB.4.3.2.2.2.1.3.3.2.2`): actual active guest cancellation/current startup refusals.

- `2026-10-04` — `REASONBRAID-REPAIR-0704` (leaf `PEER-COLLAB.4.3.2.2.2.1.3.3.2.1`): actual prepared guest/regular boot transport/CRLF/current qualification.

- `REASONBRAID-REPAIR-0703` (`.4.3.2.2.2.1.3.3.1`): bounded fixed VM guard/log/FD policy and measured disk access-mode repair,9new/65 controls/paused lifecycle/full pins/book pass; preparation admission unchanged, actual guest next.

- `REASONBRAID-REPAIR-0702` (`.4.3.2.2.2.1.3.2.3.3.4.4`): bounded fixed complete artifacts/six reservations/independent public decoded full pins and private copies/zero disk,13new/79 controls/native/book pass; assembly parents done, actual guest next.

- `REASONBRAID-REPAIR-0701` (`.4.3.2.2.2.1.3.2.3.3.4.3`): required bridge fixes generated policy to9 entries, fixed shared templates/literal bodies/protected physical checks,9new/40 controls/native metadata/book pass; complete artifacts next.

- `REASONBRAID-REPAIR-0700` (`.4.3.2.2.2.1.3.2.3.3.4.2`): bounded private prepared1GiB input/full initial and consumed pins plus unchanged base output,15new/54 controls/native/book pass; trusted generated content next.

- `REASONBRAID-REPAIR-0699` (`.4.3.2.2.2.1.3.2.3.3.4.1`): fixed prefix/required source metadata binding and original versus transformed second pass,7new/62 controls/actual private/public readback/book pass; held prepared sources next.

- `REASONBRAID-REPAIR-0698` (`.4.3.2.2.2.1.3.2.3.3.3.2`): fixed metadata/exact overlaps/root-opt/generated namespace/prefix time policy,14new/46 affected/native metadata/book pass; complete artifact assembly next.

- `REASONBRAID-DOC-0278` (`.4.3.2.2.2.1.3.2.3.3.5.1`): correct DOC-0277 unsupported12-control claim using exact retained8-test summary/invocation/log SHA; docs/book synchronized, no code change, resume placement.

- `REASONBRAID-DOC-0277` (`.4.3.2.2.2.1.3.2.3.3.5`): correct encoder policy versus shared Writer-cap claims with actual native boundaries/readback;8 controls/book pass, implementation unchanged, resume placement.

- `REASONBRAID-DOC-0276` (`.4.3.2.2.2.1.3.2.3.3.3.1`): qualified finite layer metadata inventory/prefix/ownership/time, three type-transition finding owned,6new/32 controls/book pass; explicit policy next.

- `REASONBRAID-REPAIR-0697` (`.4.3.2.2.2.1.3.2.3.3.2`): reserved bounded single-member gzip/final checkpoint/partial-byte controls plus actual pinned base encode/private decoded qualification,14new/50 controls/book pass; placement/overlaps next.

- `REASONBRAID-DOC-0275` (`.4.3.2.2.2.1.3.2.3.3.1`): measured bounded pinned base newc source/public comparisons and diagnostic corrections,11new/55 controls/book pass; gzip encoder next.

- `REASONBRAID-REPAIR-0696` (`.4.3.2.2.2.1.3.2.3.2.2.3`): optional fixed APK two-pass conversion before trailer, exact reservations/public independent readback and actual three outputs/11new/98 controls/book pass; APK parents done, complete images next.

- `REASONBRAID-DOC-0274` (`.4.3.2.2.2.1.3.2.4`): daily guarded cleanup/frozen/residue/census and unchanged preparation evidence; latest cleanup record/book/live sync, resume selected APK conversion.

- `REASONBRAID-REPAIR-0695` (`.4.3.2.2.2.1.3.2.3.2.2.2`): explicit strict APK PAX/body/link/section selected-data policy; actual symlink coverage gap fixed, three public dataset matches/14new/87 controls/book pass; actual newc conversion next after due cleanup.

- `REASONBRAID-REPAIR-0694` (`.4.3.2.2.2.1.3.2.3.2.2.1`): bounded consumed member hashes and three actual APK datahash bindings, public/slice agreement/eight new/73 controls/book pass; strict measured APK subset next.

- `REASONBRAID-DOC-0273` (`.4.3.2.2.2.1.3.2.3.2.1`): actual bounded APK public-format census, three independent dataset pairs, six new/27 controls/native/book pass; strict framing/datahash/selected conversion next.

- `REASONBRAID-REPAIR-0693` (`.4.3.2.2.2.1.3.2.3.1`): shared owned monitored loop/private streamed-file sibling and actual ISO bytes/negative controls,13new/157 controls/native original guard/book pass; APK public semantics next.

- `REASONBRAID-REPAIR-0692` (`.4.3.2.2.2.1.3.2.2.3.2`): held-source two-pass actual conversion/independent private newc readback,15 new/144 controls and7 native public commands pass; streaming codec parents done, image assembly next.

- `REASONBRAID-REPAIR-0691` (`.4.3.2.2.2.1.3.2.2.3.1`): bounded newc plan/emitter, explicit time/link representation, native synthetic public reader/101 controls/book pass; actual pinned conversion next.

- `REASONBRAID-REPAIR-0690` (`.4.3.2.2.2.1.3.2.2.2.2.2`): independent bounded tar byte reader, four actual per-entry public-reference datasets equal/84 controls/book pass; tar parents close, newc next.

- `REASONBRAID-REPAIR-0689` (`.4.3.2.2.2.1.3.2.2.2.2.1`): absolute-root alias repaired/shared pure paths, six new/47 controls and unchanged native two-archive census/book pass; independent parser next.

- `REASONBRAID-DOC-0272` (`.4.3.2.2.2.1.3.2.2.2.1`): actual public tar dialect/path/link census, guest-root symlink finding owned; two native children/41 controls/book pass, strict parser next.

- `REASONBRAID-REPAIR-0688` (`.4.3.2.2.2.1.3.2.2.1`): bounded gzip exact-extent framing and provisional chunks; four pinned/reference guarded streams match,33 controls/book pass, tar/newc due.

- `REASONBRAID-REPAIR-0687` (`.4.3.2.2.2.1.3.2.1`): private streaming
  file/logical-length reservations, before-byte ACL/metadata checks and partial
  evidence; late Git-marker check repaired,9 new/51 native controls pass.

- `REASONBRAID-REPAIR-0686` (`.4.3.2.2.2.1.3.1.2.2.2`): explicit monitored
  direct-process guards, pre-child hard/tree/unsupported refusal and retained
  overshoot/unknown/cleanup ownership; actual eight cases and20 controls pass.

- `REASONBRAID-REPAIR-0685` (`.4.3.2.2.2.1.3.1.2.2.1`): fix final group
  signals after early reaping across identified diagnostics; public WNOWAIT
  ownership, strict native zombie-only census and affected/native regressions.

- `REASONBRAID-DOC-0271` (`.4.3.2.2.2.1.3.1.2.1`): qualify public native
  direct-child Mach CPU and current footprint counters against living independent
  controls, strict identity/failure judge; supervisor/launch still due.

- `REASONBRAID-DOC-0270` (`.4.3.2.2.2.1.3.1.1`): measured/refused native
  preparation limit premise, independent binding/counters, truthful replacement owned.

- `REASONBRAID-REPAIR-0684` (`.4.3.2.2.2.1.2.2`): bounded installed public
  runtime qualification, corrected ARM/fixture/classifier semantics; preparation next.

- `REASONBRAID-REPAIR-0683` (`.4.3.2.2.2.1.2.1`): bounded protected
  operator profile/held publisher assets and shared pins; runtime dependencies next.

- `REASONBRAID-REPAIR-0682` (`.4.3.2.2.2.1.1`): protected descriptor-held
  private host file primitive, seven controls; profile/preparation next.

- `REASONBRAID-DOC-0269` (`.4.3.2.2.1.4`): conditional local guest profile
  assessment, reproducible storage census and executable production prerequisites.

- `REASONBRAID-DOC-0268` (`.4.3.2.2.1.3.3`): actual guest synthetic Codex
  completion/host credential attribution and distinct startup/budget/tool controls.

- `REASONBRAID-DOC-0267` (`.4.3.2.2.1.3.2`): fixed/bounded typed synthetic
  host broker and conservative admitted-attempt charges; actual guest turn next.

- `REASONBRAID-DOC-0266` (`.4.3.2.2.1.3.1`): public Linux CLI version/help
  and sole bounded named guest channel; typed broker and actual inference next.

- `REASONBRAID-DOC-0265` (`.4.3.2.2.1.2`): qualified local no-NIC/no-host-share
  trusted guest boot and repository-backed full root; actual harness/broker next.

- `REASONBRAID-DOC-0264` (`.4.3.2.2.1.1`): public exact-endpoint contract census;
  bounded no-NIC guest/typed broker experiment selected and executable leaves owned.

- `REASONBRAID-DOC-0263` (`.4.3.2.1`): actual Codex startup inside the outer
  restricted profile and synthetic provider/config controls; exact gateway and
  credential containment owned next, production profile unqualified.

- `REASONBRAID-DOC-0262` (`.4.3.1`): offline harness command-boundary measurement and scoped restricted-read experiment; complete-harness enforcement remains next.

- `REASONBRAID-REPAIR-0681` (`.4.2.2.3`): qualified offline previous-reader preparation; private rollback fixture and honest identity/handshake stage reporting; broader node confirmation consumed.

- `REASONBRAID-REPAIR-0680` (`.4.2.2.2`): private ordered redo recovery, protected coherent reads and offline CLI; focused checks green, broader confirmation pending.

- `REASONBRAID-DOC-0261` (`.4.2.2.1`): torn-pair reader reproduction and ADR-037 recovery/rollback experiment.

- `REASONBRAID-REPAIR-0679` (`.4.2.1`): protected replacement, common safe hex and native macOS ACL refusal.

- `REASONBRAID-DOC-0260` (`.4.1`): the agent-side security design and executable split.

- `REASONBRAID-REPAIR-0678` (`.1`): the census, its record and the probe.

## Changelog

- `2026-10-03`: `.4.2.1` closed; `.4.2.2` next, with pair atomicity and reader/migration qualification explicit.

- `2026-10-03`: `.4` opened; `.4.1` designed and closed; `.4.2`–`.4.6` own the engine sequence.

- `2026-10-03`: `.1` closed — the census graded; `.2`, `.3` and `.4` re-scoped on its measurements; `.5` opened as proposed.
- `2026-09-20`: tree opened at the director's greenlight, after the A↔B bug-report scenario was raised as `[DBINP]` and then explicitly greenlit for task-tree ownership.

- `2026-10-06` — `REASONBRAID-REPAIR-0739` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.3`): closed administrative writer census and scoped comment/book corrections, strict0/library293+4/fmt0, full frozen/raw/native closure and lossless changelog rotation; concrete P1 qualifications and reproduced classifier defect retained. Resolve exact commit in Git. Next .20.10.1 pending after clean commit.
- `2026-10-06` — `REASONBRAID-REPAIR-0738` (leaf `PEER-COLLAB.4.3.2.2.2.3.20.2`): retain administrator retirement guards and fresh liveness with preserved Human writer contract; PG309/strict0/library293+4/fmt0, full frozen/raw/native closure and lossless dev-notes rotation. Book/live/canonical/task aligned; resolve exact commit in Git. Next .20.3 pending after clean commit.
