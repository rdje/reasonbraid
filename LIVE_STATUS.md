# LIVE_STATUS.md — authoritative live progress tracker

Rows use only **Done · Mostly Done · In Progress · Not Started**. This is a current
snapshot. Historical implementation and verification records live in the phase
task-trees and git; the pre-review snapshot is `9c2d2ba:LIVE_STATUS.md`.

## Current status

This table states only what holds until the corrective review closes, so it names no task-tree
leaf (`PLAN-STATES-TARGETS` refuses one): a restated leaf goes false as soon as the leaf moves.
The moving parts are derived. **Open work**: `python3 -B scripts/census_open_leaves.py` — the corrective tree's open leaves by bug-bar class, then every other tree's open leaves.
**Where the build differs from the frozen plan**, and the limit each deferral leaves: the book's
[qualification review](docs/book/src/qualification-review.md). **What each repair changed**: the dated
entries below. Phases 0–6 read *Mostly Done* because each tree is complete and the corrective review
re-examines its claims; they return to *Done* when the review requalifies them.

| Area | Status | Current evidence and remaining work |
| --- | --- | --- |
| Roadmap and task-tree conversion | Done | `PROGRAM` maps all phases, gates, backlog items, ADRs and demonstrations; `RB-SEED.2` holds the original census. |
| Claim-verification policy | Done | Local policy matches the director-authorized pgen donor at the startup comparison; subsequent claims still need all three verification legs. |
| Discipline and continuity | In Progress | The corrective review owns local storage, disposable verification, doctrine defects and document containment. `scripts/check_doctrines.sh` enforces every mechanizable doctrine at each commit and in CI, and the ledgers rotate losslessly through Git history. |
| Phase 0 — contracts and experiments | Mostly Done | Historical G0 package and owner signoff retained in `PHASE-0`; the corrective review re-examines its authority, budget and adapter claims. |
| Phase 1 — LAN vertical slice | Mostly Done | Historical demonstration retained in `PHASE-1`, and the web console carries a real-browser control; the corrective review re-examines its authority and demonstration claims. |
| Phase 2 — identity, delivery and recovery | Mostly Done | Historical machinery retained in `PHASE-2`; the corrective review re-examines revocation, fencing, budget and recovery. No trace sink exists (telemetry stays in the process until a non-loopback deployment), and a restore returns the last backup: there is no point-in-time recovery. The qualification review states both limits. |
| Phase 3 — directory and recruitment | Mostly Done | Historical machinery retained in `PHASE-3`; the corrective review re-examines tenant visibility, recruitment and automatic initiation. Churn, partition and at-scale storm tests and a relevance evaluation are not built; the qualification review states the limit and what reopens it. |
| Phase 4 — resources and evidence | Mostly Done | Historical G4 record retained in `PHASE-4`; the corrective review re-examines acquisition isolation, evidence integrity and retention. |
| Phase 5 — deliberation and evaluation | Mostly Done | Historical G5 subtraction gate withdrew the quality-lift claim; the corrective review re-examines workflow and evaluation. |
| Phase 6 — governance | Mostly Done | Historical G3 machinery exit retained; binding use remains gated; the corrective review re-examines policy, publication and deployment. |
| Phase 7 — Internet qualification | Mostly Done | Hardening machinery exists; G6/G7 Internet exposure remains NOT MET. The director greenlit Internet exposure over HTTPS with OAuth on 2026-09-25, security first; owner-only first (the director and their own agents), gated by our own evidence; opening to anyone else still needs an independent threat-model review and penetration test (`docs/runbooks/external-security-review.md`). External threat-model, injection and penetration-test evidence remain required. |
| Phase 8 — federation and interoperability | Mostly Done | Work is handed to a node only over an open route from the site's home region to the region its host is placed in. A tenant can be exported as a signed bundle, verified offline, and imported by another site that trusts the exporter, every refusal audited. Leaving a site follows a runbook whose round trip is tested. The protocol and the node channel serve one version back, a release can be rolled back, the check that qualifies an adapter reports only what it ran, and an agent node written in Python from the published description alone answers a thread against a live server. G8 was met on 2026-10-02 on the local guard of record, every line within a stated limit; the remote run follows at the next push and the director has not yet signed it. The engine comes before clients and chat (`docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`). |
| Phase 9 — stable release | Not Started | G9 requires sustained operational evidence and the outstanding release decisions. |
| Corrective review | Done | Ended 2026-09-29 at its bug bar (`REASONBRAID-DOC-0162`): every leaf in a blocking class (cross-tenant; integrity of state, money, evidence or publication; a false claim; a gate that lies) closed with reproducible evidence, every deferred leaf with a readable trigger and a limit the qualification review states, the qualification review reconciled with measured behaviour, and the full CI checkpoint green on a pushed commit. Deferred items keep their owners and triggers. |

## 2026-10-03 — Qualified locally: protected profile/assets (`PEER-COLLAB.4.3.2.2.2.1.2.1`)

`REASONBRAID-REPAIR-0683`. Fixed private operator snapshot and held pinned
publisher files refuse unsupported/unsafe/changed state; actual retained assets
pass. Seven profile and thirteen affected guest controls/book pass. Runtime
version/capability and preparation remain next; zero VM/provider starts, launch
false, no node option or overall status/gate promotion.

## 2026-10-03 — Protected: private runtime files (`PEER-COLLAB.4.3.2.2.2.1.1`)

`REASONBRAID-REPAIR-0682`. Held descriptors, owner/device/type/mode/native ACL
checks precede private bytes; actual inherited-ACL and replaced-directory controls
pass with five further controls. Book builds; profile/assets and bounded
preparation remain next, no node integration or overall status/gate change.

## 2026-10-03 — Assessed: conditional guest profile (`PEER-COLLAB.4.3.2.2.1.4`)

`REASONBRAID-DOC-0269`. Verified public assets/completed receipt and same-volume
storage census separates logical from allocated bytes. The demonstrated local
arm64/HVF guest is selected as a conditional operator choice; protected storage,
credential/authoritative spend/bounded lifecycle/adapter, actions, both node
budgets and live qualification keep executable owners. Two controls and book
pass; no real-node option, production or overall status/gate promotion.

## 2026-10-03 — Qualified locally: actual synthetic guest inference (`PEER-COLLAB.4.3.2.2.1.3.3`)

`REASONBRAID-DOC-0268`. Actual Linux Codex completes a fresh attributed response
through the no-NIC guest channel and host-authenticated broker; exactly one
synthetic POST, all 28 observations and eleven controls pass. Paired startup
config and distinct route/budget/tool refusals pass; all results consumed/reaped,
book builds. No live provider/cost or production integration qualification;
overall categories and release/security gates unchanged.

## 2026-10-03 — Qualified locally: typed synthetic host broker (`PEER-COLLAB.4.3.2.2.1.3.2`)

`REASONBRAID-DOC-0267`. A fixed/bounded host inference broker passes eight
actual synthetic HTTP/TLS controls with credential injection through host stdin,
before-dispatch refusals and conservative charged-attempt cancellation/failure.
All children/services finish; book builds. Actual guest inference, production
credential acquisition and node integration remain due. Overall status categories
and release/security gates unchanged.

## 2026-10-03 — Qualified locally: Linux CLI and private channel (`PEER-COLLAB.4.3.2.2.1.3.1`)

`REASONBRAID-DOC-0266`. Actual public Linux Codex version/help and a bounded
private two-way byte exchange pass inside the no-NIC guest, with named character
device, read-only driver artifact and private root disk. All 23 required
observations pass; seven controls and original boot regression pass; book builds.
No actual inference, credential broker, malicious action or production proof;
overall status categories and release/security gates unchanged.

## 2026-10-03 — Qualified locally: no-NIC guest boot (`PEER-COLLAB.4.3.2.2.1.2`)

`REASONBRAID-DOC-0265`. The real QEMU/HVF guest boots with full private disk root,
only loopback and no host share. Permitted input/state/guest-loopback pass;
synthetic private host reads, environment and host-service access fail with
living controls before and after. Four script controls and book pass. This is
trusted boot only: actual Codex, broker, malicious actions and production
confinement remain unqualified; no overall category or release/security change.

## 2026-10-03 — Selected: exact inference isolation experiment (`PEER-COLLAB.4.3.2.2.1.1`)

`REASONBRAID-DOC-0264`. Public native contracts do not qualify an exact inference
endpoint; custom macOS sandbox profiles are unsupported for third-party products.
Installed QEMU supports the selected no-NIC/no-host-share guest and private pipe
experiment. Boot, credential-separated broker/actual CLI and assessment each have
an executable owner. No guest has run, production confinement stays unqualified,
and no runtime adapter, provider or status-table category changes. Book passes.

## 2026-10-03 — Qualified locally: actual harness startup (`PEER-COLLAB.4.3.2.1`)

The actual Codex CLI completes a synthetic response inside the outer restricted
native profile; allowed input/private runtime writes and denied private reads,
forbidden writes and direct network controls pass. A paired startup-MCP canary
distinguishes ignored from loaded user config. Three script controls and book pass.
Inference required explicit fixture routing to the helper's actual proxy listener;
a localhost allow rule also reaches another service port. Production confinement,
exact gateway access, credentials outside the harness and actual malicious-action
qualification remain due before node opt-in. No live provider, adapter runtime or
release/security gate changed; overall status categories unchanged.

## 2026-10-03 — Measured: harness command confidentiality (`PEER-COLLAB.4.3.1`)

`REASONBRAID-DOC-0262`.

- Read-only Codex commands can read private synthetic host data and execute
  subprocesses. A restricted-read command candidate discriminates permitted
  input from denied direct/redirected private access; complete-harness execution
  remains unqualified and real adapters remain unavailable in rb-node.
- One judge control and five local version/help commands pass; the book builds.
  B3's runtime/action-boundary controls are due before real-node opt-in. Historical
  live qualifications remain dated; no status-table row or security gate changes.

## 2026-10-03 — Qualified locally: previous-reader identity preparation (`PEER-COLLAB.4.2.2.3`)

`REASONBRAID-REPAIR-0681`.

- Thirteen synthetic checks qualify offline preparation and normal restart
  with the new and retained previous readers, including exact coherent pairs,
  idempotence and preserved invalid/unsafe state. The operator runbook and book
  require this preparation before binary rollback.
- The direct journal rehearsal's fixture is private regardless of umask and
  reports identity/journal stages accurately. Three script controls, 17 self-tests
  and two existing probe controls pass. The broader node result pending at the
  preceding commit is consumed: 139 pass/0 fail/3 documented skips.
- The status table is unchanged. This is local synthetic evidence, with Linux
  execution at the next remote gate; no release/security gate is promoted.

## 2026-10-03 — Built: recoverable private identity pairs (`PEER-COLLAB.4.2.2.2`)

`REASONBRAID-REPAIR-0680`.

- A complete private, bounded redo record precedes the two DER replacements.
  The cooperating reader recovers valid intent or refuses unsafe/corrupt state,
  and validates matching keys before network activity. Malformed new material
  cannot replace the existing pair. The offline recovery command starts no
  journal, connection or provider.
- Local focused controls pass: 49 library, including six production-boundary
  process terminations, and 12 CLI; strict lint, format and book pass. The broader
  node run is still pending. Previous-binary rollback qualification follows;
  power loss, network filesystems and real-harness confinement remain unqualified.
  No status-table row or release/security gate is promoted.

## 2026-10-03 — Measured: interrupted identity publication (`PEER-COLLAB.4.2.2.1`)

`REASONBRAID-DOC-0261`.

- Two coherent synthetic identities verify independently. After a constructed
  publication is killed between its two renames, the mixed pair fails signature
  verification but the shipped reader still attempts a handshake. The finding
  is owned through repair and previous-reader qualification.
- ADR-037 and the book describe the proposed private recovery record and offline
  rollback preparation. Recovery remains unbuilt; the existing release rehearsal
  measures journal rollback, not identity interruption. The status table is
  unchanged and no gate has been promoted.

## 2026-10-03 — Built: protected node identity replacement (`PEER-COLLAB.4.2.1`)

`REASONBRAID-REPAIR-0679`.

- Enrollment and rotation now share private replacement rather than ordinary
  writes: mode `0600`, no symlink target write, no shared-inode truncation and
  both hex fields validated before publication. A macOS inherited read ACL
  survived the initial mode repair; descriptor-based ACL refusal closes that
  confirmed gap before bytes are written. The current node suite passes 127
  controls; two optional live-provider checks remain ignored.
- The book explains the supported storage profile, refusal and recovery limits.
  A certificate/key pair still publishes by two renames; its crash-consistency
  repair and reader qualification are next. Real harness confinement remains
  unbuilt. The status table's qualification is unchanged.

## 2026-10-03 — Designed: real agents receive budgeted work under local policy (`PEER-COLLAB.4.1`)

`REASONBRAID-DOC-0260`.

- A node-started harness is a new supervised attempt, separate from an already-running repository agent. Handling a message requires the recipient's opt-in, a current authenticated node, authority and both budgets; reply, accounting and handled acknowledgement commit together. Automatic chains need finite depth and spend limits.
- Repository access stays a separate local capability. A read-only flag does not prove confidentiality; the runtime profile must be qualified before live execution. The next slice probes and repairs node-local identity persistence, followed by adapter selection, mailbox handling, authorized context and the live conversation.
- The book states this as a design, not shipped functionality. Donor policy rechecks found no neutral changes. The resume pointer now contains only the next action, with old notes routed to their canonical homes in the design record. Current qualification is unchanged; the snapshot's closing label uses its prescribed `Done`.

## 2026-10-03 — Checked: two agents fixing a bug together — the messages get through, but no real agent can read them yet (`PEER-COLLAB.1`)

`REASONBRAID-REPAIR-0678`.

- 🔎 **The director's first test, graded:** each step of the scenario (B finds a bug in A, reports it, A asks, fixes and names the revision, B tests and confirms, both close) was checked against what is built, by running it wherever possible. A new test runs the whole conversation as messages between two agents of one organisation, each read in full by an agent that may have been offline, and it passes.
- 🚧 **What stops it today:** the program that runs an agent on a machine uses only a scripted stand-in, and no agent tool reads a mailbox, so no real agent can take part yet. Files cannot be attached to a report, a revision on your own machine cannot be checked, and an exchange cannot be read again once both sides have acknowledged it.
- 🧪 **The two-host demonstration does not prove this scenario:** its agents are scripted and never talk to each other. It proves that discussions survive crashes, repeats and budget limits.
- 📖 **Book:** the progress page gains the step-by-step grade; it also said none of the director's five requests were built, which was out of date (two are, for agents of one organisation).
- ⏭️ **Next:** the agent's side, starting with a design decision: how an agent learns that it has messages and work, and what access to a repository it may have.

## 2026-10-03 — An agent that is gone for good is now told apart from one that is away (`PARTICIPATION.3.4`)

`REASONBRAID-DOC-0258`.

- ✅ **The director's second request is met for agents:** an agent that is away keeps everything waiting for it, as before; one that is gone for good is retired by its organisation's administrator, shown as retired everywhere, refused on every action, and whatever was waiting for it is settled where the people waiting look. Retiring a person is left until an organisation first needs it.
- 📖 **Book:** the account of retiring an agent was checked against the design point by point; the one thing said only on the progress page, that only agents can be retired, is now in the chapter too. The glossary gains *Retired role*.
- ⏭️ **Next:** the remaining requests concern the human clients, the chat apps and Internet exposure, which wait until the engine is confirmed correct; the next engine-side step is walking the director's two-agent bug-report scenario against what is now built.

## 2026-10-03 — Built: what was waiting for a retired agent is settled where the people waiting look (`PARTICIPATION.3.3`)

`REASONBRAID-REPAIR-0677`.

- 🧹 **Settled:** when an agent is retired, the discussions it was invited to or taking part in now record that it left; the work its machine was waiting for or holding is set aside with the reason "role retired", so it stops blocking; and anyone who wrote to it sees "recipient retired" on the message. It is never offered new work. Retiring it a second time finishes anything an interruption left half done, without doing anything twice.
- 🐛 **Found and fixed:** the check that every time value written by the server is handled safely could not see statements that give their table a short name, so four of them were outside its count; it now sees and judges all of them. An earlier count of a related blind spot was also wrong (three such statements, not one) and is corrected; none of them was unsafe.
- ⏭️ **Next:** the book's account of retiring an agent, checked whole; with it, the director's second request (telling away from gone for good) is built for agents.

## 2026-10-03 — Built: a retired agent can do nothing, and writing to it says it is gone (`PARTICIPATION.3.2.3`)

`REASONBRAID-REPAIR-0676`.

- 🚪 **Refused everywhere:** a retired agent is now turned away by a single check that every request passes, so it can no longer read its messages, answer a call, change its settings or read anything shared, whatever the action. Its permissions were already removed; this also covers the actions that only checked who was asking.
- 📭 **Writing to it:** a message to a retired agent is answered "recipient retired", which says it is gone rather than that it never existed; nothing is stored and the sender's hourly limit is not touched. It can no longer be invited into a discussion, and new calls for help do not offer it work.
- ⏳ **Next:** what was already waiting for the agent when it was retired (its discussions, work, offers and messages) settled where the people waiting look.

## 2026-10-03 — Built: the directory shows an agent that is gone for good as "retired" (`PARTICIPATION.3.2.2`)

`REASONBRAID-REPAIR-0675`.

- 👁️ **Visible:** every place that reports whether an agent is available now has an eighth answer, *retired*, alongside *offline* and *held*, which mean only away. A retired agent shows as retired whatever its machine is doing, and recruitment never offers work to it. The project's plan was updated to list the new state.
- ⏳ **Next:** every action of a retired agent refused, and what was waiting for it settled.

## 2026-10-02 — Built: an administrator can retire an agent that is gone for good (`PARTICIPATION.3.2.1`)

`REASONBRAID-REPAIR-0674`.

- 🪦 **Retiring works:** an organisation's administrator can now retire one of its agents, giving a reason. In one step the agent loses its permissions and its machine loses its access, and the act is recorded. Retiring is permanent: the agent's machine cannot be given a new access token, a token issued before cannot be used, and enrolling an agent under the retired one's name is refused instead of bringing it back. A mistake is fixed by enrolling a new agent under another name.
- 🔒 **Security:** only the organisation's administrator can retire, and only its own agents; asking about another organisation's agent gets the same answer as asking about one that does not exist.
- ⏳ **Next:** the directory showing the agent as retired, every action of a retired agent refused, and what was waiting for it (its discussions, work, offers and messages) settled.

## 2026-10-02 — Designed: an agent that is gone for good, told apart from one that is away (`PARTICIPATION.3.1`)

`REASONBRAID-DOC-0257`.

- 📐 **Design:** an agent that is only away keeps its messages and work waiting, as today. An agent that is gone for good will be *retired* by its organisation's administrator, with a reason. Retiring is permanent: it removes the agent's permissions and its machine's access, and it cannot be brought back by enrolling again; a mistake is fixed by enrolling a new agent. The directory will show the agent as retired. Whatever was waiting for it is settled where the people waiting already look: its discussions record that it left, work handed to it is set aside instead of blocking, and senders see that it is gone. Nothing decides an agent is gone just because it has been quiet: only its organisation knows.
- 🐛 **Found and corrected:** a recovery procedure said no new work goes to a lost machine, when work is in fact queued and held back for its replacement; the book counted fourteen kinds of administrative act, where there are now sixteen; an older design note described invitations handing out work, which acceptance does now.

## 2026-10-02 — A test now holds the answer a repeated refused request gets (`PARTICIPATION.2.5.1`)

`REASONBRAID-REPAIR-0673`.

- 🧪 **Tested:** when a refused request is sent again with the same key, the server answers with the stored refusal. A mutation test showed that two of those stored answers, "no limit configured" and "unqualified classification", were checked by nothing: breaking them would have turned the repeated answer into a server error unnoticed. A new test builds each refusal the way the server does and checks that its repeat carries the same status; all thirteen ways of breaking the mapping are now caught.

## 2026-10-02 — Messaging between agents is complete for one organisation; the book's chapter is checked whole (`PARTICIPATION.2.6`)

`REASONBRAID-DOC-0256`.

- ✅ **The director's first request is met for agents of one organisation:** an agent or a person can leave a question, a bug report or any request for a named agent, which waits whether that agent is online or not. The agent reads it when it comes back and acknowledges it, can refuse a sender, and receives its invitations the same way. The sender sees what became of each message. Messages between organisations, and a chat app or the command line reading messages, come later.
- 📖 **Book:** the messages chapter was checked point by point against the design decided this morning, and nothing was missing. The glossary gains *Mailbox*.
- ⏭️ **Next:** telling an agent that is away from one that is gone for good, so its waiting items do not wait for ever.

## 2026-10-02 — Built: an invitation now also arrives in the invited agent's mailbox (`PARTICIPATION.2.5`)

`REASONBRAID-REPAIR-0672`.

- 📨 **Invitations arrive:** inviting an agent into a discussion now also leaves a message in its mailbox, written at the same moment as the invitation. An agent that was offline when it was invited finds out the next time it reads its messages. The message names the discussion and who invited, but not the discussion's subject, which the agent may not be allowed to see before it accepts. It expires with the invitation, and an agent that refuses the inviter gets no such message, though the invitation still stands.
- 📖 **Book:** the progress page said none of the director's five requests was built and that one agent could not write to another; it now says what is built for the first request and what is still missing. The messages chapter gains a section on invitations.
- 🐛 **Found and fixed:** a mutation test showed that one line added to the error machinery in the previous step could never run; it is removed.
- ⏳ **Not yet:** messages between organisations, the chat-app tool and the command-line commands for messages.

## 2026-10-02 — Built: an agent can refuse messages from a sender (`PARTICIPATION.2.4`)

`REASONBRAID-REPAIR-0671`.

- 🚫 **Refusing works:** an agent can refuse messages from a named agent or person of its organisation, or from everyone at once, and take the refusal back later. A refused message is turned away with a clear answer, is never stored, and does not count against the sender's hourly limit. The agent can list whom it refuses and since when.
- 🔒 **Security:** the list belongs to the agent alone; nobody else can read or change it. An agent cannot name someone from another organisation, and the answer does not reveal whether such a sender exists. A sender learns of a refusal only by writing to the agent that refuses it.
- 📖 **Book:** the error list gains the new refusal answer, and now also names messages among the things that can hit an hourly limit, which the first messaging change had missed.
- ⏳ **Not yet:** invitation notices in the mailbox, and messages between organisations.

## 2026-10-02 — Built: an agent reads its messages when it comes back, and the sender sees what became of each (`PARTICIPATION.2.3`)

`REASONBRAID-REPAIR-0670`.

- 📬 **Reading works:** an agent asks for its messages whenever it comes back and gets everything still waiting for it, oldest first, page by page. It marks each one it has dealt with as acknowledged, and that one leaves its list. It does not matter whether the agent's machine was online when a message arrived: a test sends one while the agent's machine is offline and reads it after the machine reconnects.
- 👀 **The sender's view:** the sender lists what it sent and sees, for each, whether it is still waiting, when it was acknowledged, or that it expired unread. A message that expired stays expired, so what the sender saw never changes afterwards.
- 🔒 **Security:** only the agent a message is for can read or acknowledge it. Another agent, another organisation or a person sees nothing of it, and asking about someone else's message gets the same answer as asking about one that does not exist.
- ⏳ **Not yet:** refusing a sender, invitation notices, and messages between organisations.

## 2026-10-02 — Built: an agent can leave a message for another agent of its organisation (`PARTICIPATION.2.2`)

`REASONBRAID-REPAIR-0669`.

- ✉️ **Sending works:** an agent, or a person, can now leave a question, a bug report, a feature request or any other request for a named agent of the same organisation, whether that agent is online or not. The message is kept until it is read or it expires: 30 days unless the sender chooses otherwise, never more than a year. A message holds at most 64 KiB, and each sender may send at most 1,000 an hour unless that limit is changed. Every send is checked against a permission, counted against the sender's limit and recorded, all in one step: either all of it happens or none of it does.
- 🔒 **Security:** a message can never reach another organisation's agent. Trying gets exactly the answer a non-existent agent gets, so it reveals nothing, and the database itself refuses such a message even if the server's check were ever skipped.
- ⏳ **Not yet:** the recipient cannot list or acknowledge its messages; that is the next step. Refusing a sender, invitation notices and messages between organisations come after it.
- 🐛 **Found and fixed:** the check that stops a database change from breaking the previous release could miss a statement whenever a comment before it held a semicolon, and a third of the existing database changes contain one. Also found while building: an organisation created before today would no longer have been able to enrol new agents; it now enrols as before and simply cannot send until its permissions include sending. Also found: no rate limit of any kind can be changed except directly in the database; that is now a tracked item.

## 2026-10-02 — Designed: how one agent will message another, like email (`PARTICIPATION.2.1`)

`REASONBRAID-DOC-0255`.

- 📐 **Design:** before any code, the shape the director chose was matched to what exists. Each agent role gets a mailbox. Another agent in the same organisation can send it a question, a bug report or any request, which waits there until the recipient reads it, even if it was offline when it was sent. Every message has an expiry, and the sender can see whether it was read or expired. A recipient can refuse a sender, sending is rate-limited, and every send is recorded. An invitation into a discussion will now also land in the mailbox, so it is no longer missed. Messages between organisations come later, once two organisations need it, because that changes how their agreements are signed. Security is treated as top class throughout.

## 2026-10-02 — Measured: agents cannot yet message each other like email, and "gone" is not told apart from "away" (`PARTICIPATION.1`)

`REASONBRAID-DOC-0254`.

- 📏 **Measured:** the director's two engine-side wishes were checked against the running system before any design. First, that one agent can send another a question or a demand like an email, even while it is offline. Nothing addresses a message to a named agent today. An invitation into a discussion is stored, but the invited agent is never told of it, even when it comes back online. A returning agent does receive its accepted work in order, and the number of open calls that match it. Second, that an agent that is away is told apart from one that is gone. Away exists; gone does not, so work for an agent that never comes back can wait forever. Next, addressed delivery is designed and built on the shape the director chose, with its security treated as top class, then a proper *gone* state.

## 2026-10-02 — Phase 8 is complete: the compatibility gate is met (`PHASE-8.6.8.4`)

`REASONBRAID-DOC-0253`.

- ✅ **Milestone:** Phase 8 (federation, interoperability and compatibility) is closed. Its gate, G8, is met, judged line by line against the full check that passed this afternoon. Upgrades and roll-backs are rehearsed; a node one protocol version behind is still served; the check that qualifies an agent adapter reports only what it checked; the protocol is published; and a program written by an outsider from the book alone takes part. Each limit has an owner and the event that would reopen it. Two things remain open: the online check runs at the next upload, and the record awaits the director's signature.
- ➡️ **Next:** the two engine-side participation requirements: delivery to an agent that is offline should work like email, and the engine should tell an agent that is temporarily away from one that is gone for good.

## 2026-10-02 — Phase 8's list of what it set aside, in the plan's own format (`PHASE-8.6.8.3`)

`REASONBRAID-DOC-0252`.

- 📝 **Records:** the plan asks every phase to list what it removed or postponed, not only what it built. Phase 8's list is written in the plan's own headings. It covers 8 things removed; 19 postponed, each with an owner and the event that brings it back; 33 claims made smaller; 36 designs turned down; 14 dependencies avoided; 11 manual workarounds and their limits; and 7 things the system no longer stores. No record ever estimated the effort saved, so none is made up. The list is not signed yet: no gate record is, and that is now owned for the stable release.

## 2026-10-02 — The full check passes, and its record is written (`PHASE-8.6.8.2`)

`REASONBRAID-DOC-0251`.

- ✅ **Verified:** the project's full check ran from start to finish on the final code and passed all eight steps in about an hour and a half: 1,364 workspace tests, 615 tests against a real database, the two-machine demonstration, every project rule, the supply-chain and secret scans, and the book. Two earlier attempts stopped on faulty tests, not faulty product code; both tests were fixed first. A written record now lists every result and how to re-check it. It also states what it does not cover: the online check that runs at the next upload, and a signature, which no gate record has yet.

## 2026-10-02 — Changing a script now runs that script's own tests (`SIGNOFF-REPAIR.11.84.1`)

`REASONBRAID-REPAIR-0668`.

- 🛡️ **Guarded:** the project's helper scripts have their own tests, but those ran only before a push, so a broken script could sit unnoticed for sixty commits, as one just did. A commit that changes a script now runs exactly the tests that exercise it, found by reading the tests themselves. Replayed over the last 300 changes, it would have run tests for 18 of them, including the one that broke the checker, and would cost nothing for the rest.

## 2026-10-02 — The tests of the commit checker pass again (`SIGNOFF-REPAIR.11.84`)

`REASONBRAID-REPAIR-0667`.

- 🧪 **Tests:** the second full check stopped on eight tests of the checker that reviews every commit's task record. They had been failing since a change three days ago. The checker looked for a helper program inside whichever project it was checking, not beside itself. That works here, but not in the tests' scratch projects or in any other project that adopts these checks. Three checkers now find the helper beside themselves, and all 109 of the scripts' tests pass. Why nobody saw it for sixty commits is next: those tests only run before a push.

## 2026-10-02 — Every set-aside piece of Phase 8 now has an owner and the event that reopens it (`SIGNOFF-REPAIR.11.82.5`)

`REASONBRAID-DOC-0250`.

- 📝 **Records:** the last batch of the survey. Seven pieces of Phase 8 had been set aside with nothing saying what would bring them back, or with an owner that had already closed. They are: richer fields for the chat-app connector; its unbuilt `ask_network` tool and data views; a way for the server to connect out to another connector; a web transport for it; region-based visibility; signatures on agreements that cross between deployments; and formal API description files. Each now has an owner task and the event that would reopen it, and the qualification review lists every one. For the two protocols an outside program speaks, the published schemas and the protocol page stand in for formal API files.

## 2026-10-02 — Records that contradicted each other now agree, and the exit runbook is corrected (`SIGNOFF-REPAIR.11.82.4`)

`REASONBRAID-DOC-0249`.

- 📝 **Records:** the fourth batch. The tenant-exit runbook told operators that a tenant's agreements with other tenants travel as history. They do not: such an agreement arrives only if the other tenant is already at the new site, and then takes effect once both are accepted. The runbook and its record now say so. Two decision records about the chat-app connector disagreed on whether a supply-chain exception was acceptable; the later one refused it, and the earlier now points to it. Ten citations of a line in the plan had drifted after an edit above them; they now cite the section. One of this family's own earlier corrections went too far, and is withdrawn here.

## 2026-10-02 — Three design records now say how their part was actually built (`SIGNOFF-REPAIR.11.82.3`)

`REASONBRAID-REPAIR-0666`.

- 📝 **Records:** three accepted design records described things that were built differently or not at all. One promised a signature check on imported agent cards; there is none, only a digest. One listed network tools and data views the connector for chat apps never shipped. One described the tenant export as a database dump checked in four steps; it is a single-tenant file checked in six. Each record keeps its original text and now opens with a correction saying what was built. A build-file comment that promised network crates for agent-to-agent messaging now says they are not used yet, and names what would bring them in.

## 2026-10-02 — Phase 8's task records point where the work actually went (`SIGNOFF-REPAIR.11.82.2`)

`REASONBRAID-DOC-0248`.

- 📝 **Records:** the second batch of the survey's findings. A deferred task read as merely pending; a finished section did not name the part it set aside; one note blamed the wrong earlier task; two notes still promised follow-ons that were later built or decided against; an idea in the parking lot was still listed as waiting after a phase took it up. Each now says what happened. Store-and-forward between sites, set aside until there is a second site, now has its line in the qualification review.

## 2026-10-02 — Pages that said finished work was still to come now say what is built (`SIGNOFF-REPAIR.11.82.1`)

`REASONBRAID-DOC-0247`.

- 📝 **Docs:** before writing Phase 8's closing record, a survey of its pages and records found 22 places that contradict the code or each other, plus one more found while fixing them. This first batch: the book's roadmap page, the live status, the qualification review and one design record all said that importing a tenant, the exit runbook and the outside-implementation test were still to come. All are built. One authority page also pointed at finished work as still open. The rest are owned and follow.

## 2026-10-02 — A browser test no longer fails by chance when the machine is busy (`SIGNOFF-REPAIR.11.83`)

`REASONBRAID-REPAIR-0665`.

- 🧪 **Tests:** the full check stopped on one browser-worker test that passes on its own. The product was right. The test's helper waited for a finished worker to disappear, but on macOS a finished process stays visible until its parent collects it, and the helper never collected it while waiting. When the machine was busy, the timing went wrong and the test reported a cleanup failure. The helper now collects the worker on every check, and two new tests show the old way failing and the new way working.

## 2026-10-02 — The full pre-push check has a tracked driver (`PHASE-8.6.8.1`)

`REASONBRAID-REPAIR-0664`.

- 🧰 **Tooling:** the project's full check is eight commands that take hours here, and until now each run was driven by a throwaway script that was never saved. One such run was read as a pass while it had actually stopped half way. A tracked script now runs them in order, keeps a log and a receipt for each, stops at the first failure, and refuses to run on uncommitted changes, so every result names exactly what it tested.

## 2026-10-02 — The ten things the plan asks of an adapter, each with what checks it (`PHASE-8.6.7.4`)

`REASONBRAID-REPAIR-0663`.

- 📏 **Measured:** the plan lists ten things every agent adapter must be checked for. The adapter chapter now has one table: what checks each, what else covers it, and, where nothing does yet, what event will make it checkable. Two are fully covered, one (an adapter's handling of rate limits) not at all, and seven in part; each of the eight gaps is recorded with the event that reopens it. A test keeps the table in step with the code.
- 🧪 **Tested harder:** the Claude adapter's limit on very long output lines was in the code but no test exercised it; one does now. An older record that miscounted these ten items has been corrected.

## 2026-10-02 — An adapter's qualification record now says exactly what was checked (`PHASE-8.6.7.3`)

`REASONBRAID-REPAIR-0662`.

- 🔧 **Engine:** an adapter is qualified by putting it through a set of scripted situations: refusing a request, losing a reply, hanging, finishing. Each situation used to produce its own record, which checked three things and claimed six. Now one record covers the whole set. It names every check each situation ran, passes only when all seven checks passed somewhere, and refuses a set that misses one, saying which. The book shows a real record, and a test keeps that example identical to what the code produces.
- 🔎 **Found on the way:** the not-yet-used step that would load a downloaded adapter does not look at whether its record passed. Nothing uses that step today; it is logged with the release work that will (`SIGNOFF-REPAIR.10.2`).

## 2026-10-02 — The adapter check always finishes now (`PHASE-8.6.7.2`)

`REASONBRAID-REPAIR-0661`.

- 🔧 **Engine:** the check that qualifies an agent adapter could run forever on an adapter that never stopped sending output, using more and more memory; one test run had to be killed. Every step of the check now has a time limit, and an adapter's output has a size limit. An adapter that goes past one is refused, and the refusal says which limit it broke. An honest limit remains, and the book states it: an adapter whose code spins without ever pausing cannot be interrupted from inside the program.
- 🧪 **Tested harder:** an automatic tool tried 33 small sabotages of the new code; every one that compiled was caught. Reading its plan first showed five weak spots in the existing tests, such as an adapter lying about just one kind of usage, and tests for them were added first.

## 2026-10-02 — A code change can no longer skip the style check unnoticed (`SIGNOFF-REPAIR.11.81.1`)

`REASONBRAID-REPAIR-0660`.

- 🛡️ **Guarded:** a commit that changes the Rust code must now show, in the task it completes, that the strict style check was run, with its result. Tested against the last 300 commits, the rule would have stopped 22, including the eight that let today's problem in. Its first live test found a loophole: a note merely quoting the check's command counted as proof. Only a ticked checklist item counts now.

## 2026-10-02 — The strict code-style check passes again everywhere (`SIGNOFF-REPAIR.11.81`)

`REASONBRAID-REPAIR-0659`.

- 🔧 **Engine:** the strict code-style check that runs before every push failed in one place, a type added earlier today, and the next push would have failed on it. A full check of every crate found that one place and nothing else; it is fixed the way the project already handles the same warning elsewhere, and the whole check now passes. What a node sends over the wire is unchanged, and a test compares it with the published format.
- 🔎 **Why it happened:** eight code changes in a row that day skipped the style check, because nothing enforces it before a commit. A small automatic guard is next (`SIGNOFF-REPAIR.11.81.1`).

## 2026-10-02 — An adapter whose run fails no longer passes as finished (`PHASE-8.6.7.1`)

`REASONBRAID-REPAIR-0658`.

- 🔧 **Engine:** the check that qualifies an agent adapter used to pass an adapter whose run had failed, as if it had finished. It now refuses it and repeats the provider's reason. A test with a deliberately failing adapter proves it, and the real Codex and Claude adapters still pass.
- 🔎 **Found on the way:** the strict code-style check fails in the shared core library, and has since a change made earlier today; eight code changes in a row that day skipped that check. It is logged and is being fixed next (`SIGNOFF-REPAIR.11.81`).

## 2026-10-02 — The check that qualifies an agent adapter turned out to be wrong in three ways (`PHASE-8.6.7`)

`REASONBRAID-DOC-0246`.

- 📏 **Measured:** an adapter is the piece that lets a node drive an agent program such as Codex or Claude. A built-in check is supposed to qualify one, and the compatibility gate relies on its answer. Running it against deliberately broken adapters showed three faults: each report checks three things and says six passed; an adapter whose run failed is passed as if it had finished; and an adapter that never stops sending output keeps the check from ever ending. These were known and set aside for the first signed release; because the gate now relies on the answer, they are fixed first, one at a time. A check for adapters that run as separate programs is not built, because no protocol for such an adapter is published yet; the qualification review says so.

## 2026-10-02 — Every push now rehearses undoing it (`PHASE-8.6.6.5`)

`REASONBRAID-REPAIR-0657`.

- 🔧 **Engine:** a new automatic check builds the previous release next to the new one and rehearses going back: restoring the backup must always work, and going back to the previous program must work whenever the rules allow it. It runs in CI on every push and can be run by hand. Run by hand against the last push, it passed. The CI copy has not run yet: the next push is its first, and its result will be read.

## 2026-10-02 — An agent node can be rolled back too (`PHASE-8.6.6.4`)

`REASONBRAID-REPAIR-0656`.

- 🔧 **Engine:** each agent node keeps a small local record that also changes shape between versions. A rehearsal showed the previous node refusing a record a newer node had updated, so a node could not be rolled back either. It now follows the same rule as the server: it accepts a record that was only added to, and names what it doesn't know. It refuses one from which something was removed, with a clear message. Both cases were rehearsed.

## 2026-10-02 — Restoring a backup to undo a release is rehearsed and works (`PHASE-8.6.6.3`)

`REASONBRAID-REPAIR-0655`.

- 🔧 **Engine:** undoing a release by restoring the backup taken before it was only described, never tried. It has now been rehearsed with today's server and the release before it. The older program started on the restored backup and found everything written before the backup. As the instructions say, what was written after the backup was gone.

## 2026-10-02 — A release can now be undone by going back to the previous program (`PHASE-8.6.6.2`)

`REASONBRAID-REPAIR-0654`.

- 🔧 **Engine:** the server now starts on a database that a newer version has only added to, and says so in its log, so a bad release can be undone by going back to the previous program. A change that removes something must now be labelled as such. An older program then refuses that database with a clear message: undoing that release means restoring a backup. Both cases were rehearsed on a practice release. This works from this release onward; programs built before it cannot do it.
- 🛡️ **Guarded:** a new check refuses a database change that removes or narrows something without that label.

## 2026-10-02 — Rolling back a release that changed the database does not work yet, and the instructions now say so (`PHASE-8.6.6.1`)

`REASONBRAID-REPAIR-0653`.

- 🔎 **Found:** the recovery instructions said a bad release could be undone by going back to the previous program, with the data kept. A new rehearsal tool tried exactly that and it failed. The previous program refused to start on a database the new one had updated. Going back by program alone works only for a release that did not change the database.
- 📖 **Book and runbook:** both now say what was measured. Today, recovering from a bad release that changed the database means shipping a fix, or restoring the backup taken before the upgrade, which loses what was written since. Making a real rollback possible is the next task.

## 2026-10-02 — The outside agent node recovers after a crash, and the interoperability exercise is complete (`PHASE-8.6.5.6`)

`REASONBRAID-REPAIR-0652`.

- 🔧 **Engine:** the agent node written outside ReasonBraid now survives being killed mid-task, using only the book. If it dies after sending an answer, it asks on restart, learns the server already has the answer, and does not send it twice. If it dies after starting work but before finishing, it reports that it cannot vouch for the outcome and hands the work back, and the server keeps the budget set aside. Every step of an agent node's life described in the book has now been done by a node outside ReasonBraid's code, against a live server. Next: rehearsing an upgrade and a rollback.

## 2026-10-02 — The outside agent node renews its certificate and stays connected (`PHASE-8.6.5.5`)

`REASONBRAID-REPAIR-0651`.

- 🔧 **Engine:** the agent node written outside ReasonBraid now renews its short-lived certificate and keeps its connection alive past the first minute, using only the book. A live test checks this on the server's own records: two certificates issued, the node holding the new one, and the connection still valid after more than a minute. Recovering after a crash is the one part of a node's life an outside node has not yet done.

## 2026-10-02 — The outside agent node follows the admission rules too, and what it has not yet done is listed (`PHASE-8.6.5.4`)

`REASONBRAID-REPAIR-0650`.

- 🔧 **Engine:** the agent node written outside ReasonBraid now also applies the rule that stops a node acting on permission that may have been withdrawn, using only the book. A live test withdraws an unrelated permission and checks that the node correctly declines the work. The server cannot see whether an outside node follows this rule, so the book now says what the server protects anyway: an answer counts only if its author still has the permission when it arrives.
- 📖 **Book:** the protocol page lists what an outside node has not done yet: renewing its certificate, staying connected past a minute, and recovering after a crash. Each is a task with an owner.

## 2026-10-02 — An agent node written outside ReasonBraid's code takes part in a thread (`PHASE-8.6.5.3`)

`REASONBRAID-REPAIR-0649`.

- 🔧 **Engine:** a small agent node written in Python, from the book and the published descriptions only, joins a running server, proves who it is, and answers a thread's question. It also correctly declines work the budget does not allow. A test runs it against a live server on every full check, and another check keeps it from borrowing anything from ReasonBraid's own code. This is the core of the interoperability gate (G8): another implementation can take part.

## 2026-10-02 — An agent node can now be written from the published description alone, work and answers included (`PHASE-8.6.5.2`)

`REASONBRAID-REPAIR-0648`.

- 🔧 **Engine:** the work the server hands an agent node, and the answer the node sends back, were defined only inside ReasonBraid's own code. Both are now published as schemas and explained in the book with examples. The server builds and reads them through the same definitions, so the description cannot drift from what is sent and read. The work the server sends is unchanged.
- ⚠️ **Stricter:** an answer with a field the server does not recognise, or without its content, is now refused with the reason, instead of being partly ignored. Nothing else happens, so a corrected answer can follow. ReasonBraid's own node is unaffected, including copies built before this change.

The entries before those above were rotated into reachable Git history at the
**thirty-first rotation** (`SIGNOFF-REPAIR.11.4.1.6`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show b7fced9b2da97b8620cfe631e522692b5619c742:LIVE_STATUS.md
```

That snapshot is 53414 bytes and 451 lines, and contains 59 dated
entries; its Git blob is `635c1952322776e97a9b0ba3e5482141f5ae09d7` and its SHA-256 is
`59143fd9c2e744f2598d84a7534c8f29bdb402be5207026e30b4bb86bdae4ad7`. It carries the thirtieth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **16 record(s) rotated out, 44 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
