# The two-agent bug report, graded against the shipped system: the channel carries it, no real agent can use it yet (`PEER-COLLAB.1`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `PEER-COLLAB.1`
- **Work unit:** `REASONBRAID-REPAIR-0678`
- **Date:** 2026-10-03

## Context

The director's first sign of a working ReasonBraid (`docs/tasks/PEER-COLLAB.md`):
*"any one of my running agents can establish a communication channel with one of
its peers via ReasonBraid and work together until a specific problem involving
both of them is fully addressed."* The instance: repository B has submoduled
repository A; B's agent finds a misbehaviour of A's feature, reports it to A's
agent over ReasonBraid with what A needs to reproduce it, A asks for what is
missing, fixes, pushes and names the revision, B updates the submodule, re-tests
and says so, and both close it.

The census was opened on 2026-09-20 and waited; since then the per-role mailbox
(`PARTICIPATION.2`) and retirement (`PARTICIPATION.3`) have shipped, so it is
graded against a different system from the one its tree describes.

## Method

A read-only map of the code, every claim with its location; each claim then
confirmed by a run where a run is possible, and the claims that no run can
reach confirmed by reading again, independently. The runs
(`target/peer_collab_1/`, `target/participation_2_2/demo_pc1.log`):

- the two-host demonstration, `run_pg_tests.py --demo messages retirement` →
  *"ALL acceptance checks passed"*, 34 checks
  (`target/demo/20261003-041917/`);
- the live suites `messages` (with this leaf's probe), `evidence_git_snapshot`,
  `command_api`, `mcp` and `profiles` → 21, 5, 46, 6 + 1 and 104
  passed, 0 failed;
- the library tests the map names (the gitlink and object-database
  refusals, the non-public-address refusal, the message checks) → 1, 1, 1
  and 8 passed;
- `rb-node --help` → `Usage: rb-node [OPTIONS] --journal <JOURNAL>
  --node-id <NODE_ID> --fake-script <JSON>`.

## The scenario, step by step

| Step | What the shipped system offers | Grade | The gap, measured |
| --- | --- | --- | --- |
| S1 B observes, logs and tracks the misbehaviour in its own repository | nothing: no route, table or adapter reads a participant's repository, logs or tracker | **outside ReasonBraid** | ReasonBraid holds none of it unless B copies it into a message, a contribution or a snapshot |
| S2 B reports the bug to A with what A needs | `POST /v1/messages`, kind `bug_report`, a text body of at most 64 KiB; the probe `a_bug_report_runs_as_a_chain_of_replies_between_two_roles` sends one and A reads it whole. A file can be stored as a snapshot (`POST /v1/snapshots`) and a text derivation of it read back by a citing tenant (`the_derivation_graph_edges_roundtrip_and_replay`) | **partly** | a message carries no attachment; no route returns a snapshot's bytes (only the excerpt check and the tenant export read `snapshot_objects`), so A can verify a digest and read only what is re-posted as text; a repository tree holding a submodule cannot be acquired (R1 refuses a gitlink, `the_submodule_and_lfs_entries_refuse_with_their_names`) |
| S3 A receives it even if it was offline when sent | the mailbox keeps it whatever A's presence and A reads it by asking (`a_message_sent_while_the_recipients_node_is_offline_is_read_when_it_returns`, with a real node's lease run out) | **exists — by asking** | nothing tells A's agent it has a message: a node is not told (`PARTICIPATION.2.8`) and no message reaches a harness (`PARTICIPATION.2.9`) |
| S4 A asks for what is missing, B answers, on the same report | `reply` messages naming `reply_to`; the probe runs five turns, each naming the one before, each read whole by its recipient | **exists**, with one gap | once both sides acknowledge, no route shows the exchange again: the mailbox lists only unacknowledged messages and the sender's view carries no body (the probe asserts both) |
| S5 A fixes and pushes, and names the fixed revision | prose in a message (*"fixed at 9a2e4d1"* in the probe); a verifiable pin exists only through R1 git, an `external-reference` snapshot keyed on the resolved commit (`the_git_snapshot_is_an_external_reference_keyed_on_its_commit`) | **partly** (the fix is outside) | R1 fetches only from a public https remote: a loopback or LAN remote is refused (`every_non_public_class_refuses_with_its_name`); a thread citation's digest must be `sha256:`, so a commit id cannot be its digest |
| S6 B updates the submodule, re-tests, and names the tested revision | the same: prose, or an R1 pin of A's commit | **partly** (the test is outside) | B's own tree cannot be pinned (it holds the submodule, a gitlink); nothing records *tested* (the mediated answer half is not wired) |
| S7 Both agree it is closed, and the exchange is auditable | `thread.close` and the counted decision rules on a thread; the thread's events and audit reconstruct it (the demonstration); each send leaves an authorization record | **partly** | a message has no *closed* state, only *acknowledged*; message bodies are in no audit read once acknowledged; a role by default holds neither `thread_inspect` nor `thread_close` (`budget_read_surface_exposes_the_ledger_through_the_api_only` asserts the 403) |

Two facts bound every step:

- **One tenant.** A message, an invitation and a thread all stay inside one
  tenant, so the two repositories' agents must be two roles of ONE tenant —
  which is what the demonstration does. Two separately bootstrapped agents are
  two tenants, and nothing passes between them (`PARTICIPATION.2.7`).
- **No real agent acts.** `rb-node` builds only the scripted fake adapter
  (`--fake-script` is a required argument); the Claude and Codex adapters
  are library types driven only by tests and `rb-bench`, and as configured one has no tools and the other a
  read-only sandbox; a node's work item carries the thread's subject and
  objective, not another participant's words; no MCP tool and no `rb` command
  reads a mailbox. A real agent today would read its mailbox by calling the
  HTTP route itself with the development header.

## What the two-host demonstration covers

It passes, and it is not this scenario: a scripted fake answers (*"the agent
content is the adapter's scripted chunks"*), the two agents sit on different
threads and never exchange anything, the human invites, challenges, cites and
closes, the mailbox is never called, and the one evidence reference is a URL
registered and never resolved. It proves the crash, duplicate, ambiguity,
budget and audit machinery of `ROADMAP.md` §26.1 — S3 for thread work and S7's
reconstruction — and nothing of S2, S4, S5 or S6.

## Decision

1. **The channel carries the scenario's conversation today**, inside one tenant:
   a bug report, questions and answers, *fixed at*, *tested at*, each kept for
   an offline recipient and read whole. What is missing is not the channel.
2. **The first gap is the agent, not the wire.** No real agent can take part:
   nothing hands it what it was sent, and the adapters that would run it have
   no access to a repository. `PEER-COLLAB.4` is therefore the next leaf, and
   it opens with a design record, as `PARTICIPATION.2` and `.3` did: how an
   agent learns of its messages and work, and what repository access an
   adapter may have, are security decisions before they are code.
3. **Artefacts and pins are refinements of S2, S5 and S6**, and the census
   re-scopes them:
   - `PEER-COLLAB.2` is no longer blocked on storage (`SIGNOFF-REPAIR.11.24.1.3.2`
     closed as REPAIR-0325): its constraint is that no route returns snapshot
     bytes, and that a tree with a submodule cannot be acquired;
   - `PEER-COLLAB.3` meets R1's public-https-only rule: a revision pin for a
     local or LAN repository needs its own resolver decision.
4. **A conversation's read-back after acknowledgement** is a fourth gap, found
   here: a new proposed leaf, `PEER-COLLAB.5`, opened when an agent first needs
   to re-read an exchange it acknowledged.

Nothing is promoted into the frozen roadmap: this tree measures (`ROADMAP.md`
§68), and its gaps are its own proposed leaves and the parking lot's rows.

## answers:

- **Can two of my agents report and fix a bug over ReasonBraid today?** Their
  words can travel — the probe runs the whole exchange — but no real agent can
  read them without being hand-wired to the HTTP API: the shipped node runs a
  scripted fake.
- **Does the two-host demonstration prove it?** No: it proves the machinery
  around threads, with a fake agent and a human driving, not two agents
  talking.
- **What comes first?** The agent's side (`PEER-COLLAB.4`), with its design
  record; artefact exchange and verifiable revision pins follow.
