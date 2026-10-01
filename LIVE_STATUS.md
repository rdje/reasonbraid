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
| Phase 8 — federation and interoperability | In Progress | Work is handed to a node only over an open route from the site's home region to the region its host is placed in. A tenant can be exported as a signed bundle, verified offline, and imported by another site that trusts the exporter, every refusal audited. The exit runbook and its round trip, and the G8 gate, remain, and are the current work: the engine comes before clients and chat (`docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`). |
| Phase 9 — stable release | Not Started | G9 requires sustained operational evidence and the outstanding release decisions. |
| Corrective review | Complete | Ended 2026-09-29 at its bug bar (`REASONBRAID-DOC-0162`): every leaf in a blocking class (cross-tenant; integrity of state, money, evidence or publication; a false claim; a gate that lies) closed with reproducible evidence, every deferred leaf with a readable trigger and a limit the qualification review states, the qualification review reconciled with measured behaviour, and the full CI checkpoint green on a pushed commit. Deferred items keep their owners and triggers. |

## 2026-10-02 — The deployment chapter is separated into the four things it held (`BOOK.6.1`)

`REASONBRAID-DOC-0237`.

- 📖 **Reorganised:** the deployment chapter had grown to 25,000 words holding four different things. It is now four pages. The operator's guide stays: the programs, how to deploy, releases, backups and monitoring. The rules on who may read, cite and assess evidence become a chapter after *Evidence snapshots*. How the project builds and tests itself becomes Annex A, and how evidence is fetched becomes Annex B. Each opens with a plain summary. Every line was moved exactly once, which a check confirmed, and every link still points where it did.
- ✅ **Corrected:** the chapter said ReasonBraid ships four programs; it ships eleven.

## 2026-10-02 — The book is now in parts, in reading order, with a Core ideas chapter (`BOOK.5`)

`REASONBRAID-DOC-0236`.

- 📖 **Reorganised:** the book now reads in six parts, each building on the ones before it: Start here, Using ReasonBraid, Governing a site, Running it, Reference, and The project. A new *Core ideas* chapter follows one question through the system in plain words and introduces the vocabulary the rest of the book uses. The introduction now says how to read the book, and the hands-on page moved from 29th to third. No chapter was removed.

## 2026-10-02 — The book has a table of contents and an index (`BOOK.4`)

`REASONBRAID-DOC-0235`.

- 🆕 **New:** the book now opens with a Contents page listing every chapter with the sentence it opens with, and closes with an Index. The Index lists each glossary term with every chapter that uses it, linked to the exact section. A tool builds both pages, and the book's checks refuse either one if it falls out of date, so neither is ever maintained by hand. The same check now refuses any link pointing at a section that does not exist.

## 2026-10-02 — The book has a glossary (`BOOK.3`)

`REASONBRAID-DOC-0234`.

- 🆕 **New:** the book now ends with a glossary of 77 terms. Each is defined once in plain words and links to the section that explains it. Eleven of them, among them tenant, thread, node, participant and role, were used throughout the book and never defined anywhere. A check keeps the glossary in order and its links pointing at sections that exist.
- 🐞 **Fixed:** building the glossary found two links in the book that pointed at sections that do not exist, so a reader landed at the top of the page instead; both now go to the right section. It also found that the book spells "enrollment" two ways; making that consistent is scheduled.

## 2026-10-02 — The book now lists where the product departs from its plan (`BOOK.2`)

`REASONBRAID-DOC-0232`.

- 📝 **Recorded:** the plan (`ROADMAP.md`) is frozen and is not edited, so where the product deliberately does something else, the book now says so in one table on the qualification page. It has thirteen entries, each quoting the plan, saying what the product does instead and naming the decision. Examples: strict protocol messages instead of messages that tolerate unknown fields; a node channel that polls over plain HTTP instead of streaming; an Internet gate that opens first for the owner alone. The list came from reading all 36 architecture decisions against the plan, and every quote was checked again before publishing. The evidence chapter now also says where evidence bytes are stored. A check that keeps the table complete is next.

## 2026-10-02 — The book measured, and its new shape decided (`BOOK.1`)

`REASONBRAID-DOC-0231`.

- 📏 **Measured:** the book has 32 pages and about 139,000 words in one list. It is ordered by when each part was built, not by how a reader learns: the repair record comes second and the hands-on page twenty-ninth. It has no glossary, annexes or index, and many pages open with internal task references a newcomer cannot follow. A new tool measures each page so that progress can be re-checked.
- 📋 **Decided:** six parts, each needing only the ones before it (Start here, Using ReasonBraid, Governing a site, Running it, Reference, The project), then annexes, a glossary and an index, with a table of contents at the front. Every chapter will open with a plain-language summary. Repair histories, measurements and internals will move to annexes that the chapter links to. The table of contents and the index will both be generated, so neither can fall out of date.

## 2026-10-02 — The book will build up step by step, with a glossary, annexes and an index (`BOOK`)

`REASONBRAID-DOC-0230`.

- 📋 **Planned:** at the director's request, the book is being reorganised. It will lead a newcomer from first principles, with each chapter opening in plain language before the detail. It will gain a glossary of its terms, annexes for material too technical for a chapter, and an index built by a tool. Wherever the build differs from the frozen roadmap, the book will say so. The first step measures the book as it is (about 139,000 words in 32 pages, with no glossary, annexes or index) before anything moves.

## 2026-10-02 — Planning the test of the published protocol by an outside program (`PHASE-8.6.5.1`)

`REASONBRAID-DOC-0229`.

- 📏 **Measured:** before writing a node in another language from the book alone, we checked what the book and the published file formats actually give it. Joining, proving its identity and keeping its connection alive are all published. The work a node is handed and the result it sends back are not: the formats leave both open, and only the code knows their fields. So those two formats are published first, then the outside node (Python plus the standard `openssl` tool) is written and run against a real server, and whatever it still cannot do is recorded and owned.

## 2026-10-02 — The protocol versioning decision is recorded as built (`PHASE-8.6.4.6`)

`REASONBRAID-DOC-0228`.

- 📝 **Recorded:** the decision on how ReasonBraid's protocols grow (ADR-036) now says its first versions are built, and lists rule by rule what was built and where: the optional "extensions" area, command protocol 0.5 alongside 0.4, node channel 6 alongside 5, and versioned enrolment. A search of the book for statements that still describe the old exact-version rule found none. The step that proves the published protocol is enough for an outsider, a node written in another language from the book alone, is next.

## 2026-10-01 — Nodes join at version 6 and no longer need a secret (`PHASE-8.6.4.5.2`)

`REASONBRAID-REPAIR-0647`.

- 🆕 **Changed:** the node program now joins the network with the version-6 message, which carries no secret. Its `--node-secret` option is no longer needed. It is still accepted so existing scripts keep working, it prints a warning saying it is ignored, and it will be removed once version 5 stops being served. The demo, the showcase, the deployment guide and the book no longer use it.
- ✅ **Corrected:** the deployment chapter said a node's connection is secured by a shared secret. Since version 3 it has been the node's certificate. The node program's help made the same old claim, and it is corrected too.

## 2026-10-01 — Joining the network now states its version, and the new form carries no secret (`PHASE-8.6.4.5.1`)

`REASONBRAID-REPAIR-0646`.

- 🆕 **Changed:** the message a node sends to join the network now says which version it speaks. In version 6 it no longer carries the secret the node used to choose. The server had kept that secret and never used it since certificates replaced it, and it now stores nothing for a node that joins this way. Nodes that still send the older form keep working, and their secret is kept as before; a test sends both forms by hand. A message that mixes the two forms is refused with a reply naming the field at fault. The node program moves to the new form in the next step.

## 2026-10-01 — The live mutation-testing tool is kept in the repository (`SIGNOFF-REPAIR.11.80`)

`REASONBRAID-REPAIR-0645`.

- 🧰 **Tooling:** the tool that checks whether the database-backed tests catch deliberately broken code lived only in a scratch folder that is not saved with the project, although four completed tasks cite it as how their checks ran. It is now a tracked script with its own self-test, listed in the toolbox. On the way it lost a flaw: when an argument separator was left out, the old copy passed the tool's settings to the tests instead. No past run used that form, so no recorded result is affected.

## 2026-10-01 — Node channel version 6, with version-5 nodes still served (`PHASE-8.6.4.4`)

`REASONBRAID-REPAIR-0644`.

- 🆕 **New version:** nodes now speak channel version 6, which adds the optional "extensions" area to every message except enrolment (next), and a node that connects is told which versions the server serves (5 and 6). Nodes still on version 5 keep working unchanged: a test plays a version-5 node by hand through connecting, renewing its certificate, fetching work, reporting a result, confirming receipt and renewing its lease, and checks that every answer holds only the fields version 5 knows. A version outside the range is refused with a message naming the range. The book's node-channel, protocol and error pages describe both versions.
- 🐞 **Fixed:** inside the node program, the description of the certificate-renewal message had lacked one required field since the replay protection was added; nothing used it, so nothing failed. The node now sends its renewal through it.

## 2026-10-01 — Command protocol 0.5, with the previous version still served (`PHASE-8.6.4.3`)

`REASONBRAID-REPAIR-0643`.

- 🆕 **New version:** commands now speak protocol `reasonbraid/0.5`, which adds the optional "extensions" area. Programs written for the previous version (`0.4`) keep working unchanged, which a test proves with a hand-built 0.4 client. A version the server does not serve is refused with a message naming the versions it does. The book's protocol and error pages describe both versions.

## 2026-10-01 — The building block for optional protocol extras (`PHASE-8.6.4.2`)

`REASONBRAID-REPAIR-0642`.

- 🧱 **Built:** the data type for the protocol's optional "extensions" area, with its limits enforced: at most 16 entries, short names in a fixed format, at most 4 KB in all. No message carries it yet; the next two steps add it to the command protocol and the node channel.

## 2026-10-01 — The next protocol versions planned in detail (`PHASE-8.6.4.1`)

`REASONBRAID-DOC-0227`.

- 📏 **Measured and planned:** the next versions of both protocols (node channel 6, command protocol 0.5) add the optional "extensions" area and let a server keep serving nodes and clients one version behind. Before building, every place the version matters was counted (35 uses in 11 files, 3 version checks, 2 scripts, 20 test files), and the design choices were settled: small fixed limits on extensions, how the server states which versions it serves, and older-version requests answered exactly as before.

## 2026-10-01 — The published message descriptions are written for outside developers (`PHASE-8.6.3.6`)

`REASONBRAID-REPAIR-0641`.

- ✍️ **Rewritten:** 67 of the 123 explanations inside the published message files referred to internal task numbers or code names that outside developers cannot look up. They now say what each field means in plain protocol terms, and a check fails if an internal reference creeps back. This completes the published protocol (the "contract" step of the compatibility gate).

## 2026-10-01 — A registry for the protocol's optional extras, and a check that keeps it complete (`PHASE-8.6.3.5`)

`REASONBRAID-REPAIR-0640`.

- 📋 **New:** the published protocol page now has the official list of ReasonBraid's optional message extras. It is empty until the next protocol version adds the first one. Every commit is checked: an extra used in the code but missing from the list is refused, so outside developers can always find every one.

## 2026-10-01 — A page for people building their own client or node (`PHASE-8.6.3.4`)

`REASONBRAID-REPAIR-0639`.

- 📖 **New book page, *The published protocol*:** everything a program written by someone else needs to talk to ReasonBraid. It covers both protocols and their versions, where every message description lives, how to send a command, how a node enrols and keeps its lease, and the exact bytes a node signs to prove who it is. It also lists what such a program cannot do yet. Its examples are checked against the code, so they cannot quietly go out of date.

## 2026-10-01 — The event history's format is published, and matches what is served (`PHASE-8.6.3.3`)

`REASONBRAID-REPAIR-0638`.

- 📄 **Corrected and published:** the older description of a "committed event" described a format the server has never produced. The format the server really returns for a thread's event history is now published as a schema, and live tests prove the server's answers match it exactly, including the hidden-until-revealed answers of a blind round. The old description now says plainly that nothing serves it.

## 2026-10-01 — The client commands are published as schemas (`PHASE-8.6.3.2`)

`REASONBRAID-REPAIR-0637`.

- 📄 **New:** the twelve commands a client sends (create a thread, invite, contribute, close, and the rest) are now published as JSON Schemas, with an index file listing each one and where to send it. They are generated from the code, and a test fails if one drifts or a new command is left out. Two descriptions that had become untrue were corrected on the way: what a "confidential" thread actually restricts, and how a thread admits someone who asks to join.

## 2026-10-01 — The node channel's messages are published as schemas (`PHASE-8.6.3.1`)

`REASONBRAID-REPAIR-0636`.

- 📄 **New:** every message a node exchanges with the server (14 of them) is now published as a JSON Schema, a machine-readable description someone can build a compatible node from without reading ReasonBraid's code. They are generated from the code and a test fails if one drifts. Their descriptions were read for accuracy, and one outdated statement was corrected.

## 2026-10-01 — The rule for how the protocol may grow, decided (`PHASE-8.6.2`)

`REASONBRAID-DOC-0225`.

- 🧭 **Decided (the director's choice):** messages keep rejecting fields they don't know, so forged or misspelled fields still fail loudly. Each message also gets an "extensions" area for optional extras that readers may ignore and that can never grant anything. Any other change to a message means a new protocol version, and a server will keep serving nodes one version behind, so servers can be upgraded before their nodes. The full rules are in ADR-036; building them is the next steps of the compatibility gate.

## 2026-10-01 — Three records now name the MCP version the server actually speaks (`SIGNOFF-REPAIR.11.79`)

`REASONBRAID-REPAIR-0635`.

- ✅ **Corrected:** a design record, the MCP decision record and the Phase 8 task notes said ReasonBraid's MCP connection was built on the 2026-07-28 version of that protocol. It actually speaks the 2025-11-25 version. Each record keeps its original text with a visible correction, and a search of every mention confirmed nothing else repeats the mistake.

## 2026-10-01 — The node-channel page's examples work again (`SIGNOFF-REPAIR.11.78`)

`REASONBRAID-REPAIR-0634`.

- ✅ **Fixed:** the page that explains how a node talks to the server showed two example messages the server would refuse: one used an old protocol version and lacked a field that became required, the other used a version from the very first release. Both are current now, the page lists what each protocol version added, and a test checks every example on the page against the real message formats, so the next protocol change cannot leave one behind.

## 2026-10-01 — The compatibility gate (G8) measured before building it (`PHASE-8.6.1`)

`REASONBRAID-DOC-0224`.

- 📏 **Measured:** the last gate of Phase 8 asks that programs written by others can work with ReasonBraid using only its published protocol. Most of what it needs does not exist yet: versions must match exactly (an older node is refused), going back to a previous release is written down but has never been tried, the conformance tests cover only Rust plug-ins, nothing says how the protocol may grow, and nobody has written a second implementation. The plan, in order: decide the compatibility rules, publish the protocol as schemas, let one older node version keep working, write a small independent node in Python, run the rollback, judge plug-in conformance, then the gate record.
- 🔎 **Found and owned:** the node-channel page's examples use protocol versions the server refuses (`SIGNOFF-REPAIR.11.78`, next), and a record names an MCP version the server does not serve (`.11.79`).

## 2026-10-01 — The clean-up tool sees old test databases left by mutation runs (`SIGNOFF-REPAIR.11.77`)

`REASONBRAID-REPAIR-0633`.

- ✅ **Fixed:** the tool that clears old test databases could not see the ones left in the separate copy of the repository used for mutation testing, and reported that none existed. It now finds that copy itself, applies the same safety checks there, and says how far it looked. It then removed 9 old test databases (0.56 GB).

## 2026-10-01 — Eight messages lose their stray spaces, and a check keeps it that way (`SIGNOFF-REPAIR.11.75`)

`REASONBRAID-REPAIR-0632`.

- ✅ **Fixed:** eight pieces of text carried a long run of spaces mid-sentence, left behind when a line break was joined badly. Five are text people read or the database keeps: four refusal messages (a contribution on the wrong step, an invitation not yet accepted, a decision that lists open items, an evaluation that compared nothing) and the note stored with every Git evidence record. All read as normal sentences now.
- 🛡️ **New check:** every commit now scans the Rust code for this mistake (`STRING-CONTINUATION`), so it cannot come back unnoticed. The first search found only three of the eight, which is why the check reads the code properly instead of matching a pattern.

## 2026-10-01 — The command-line help offers workflows that actually exist (`SIGNOFF-REPAIR.11.76`)

`REASONBRAID-REPAIR-0631`.

- ✅ **Fixed:** `rb thread create --help` and the CLI page offered four workflow names (`single-agent`, `blind-independent`, `critique-revise`, `moderator`) left over from Phase 1. The server had refused all four since 2026-09-07, and its real default is `quick_advice`. The help and the page now list the eight built-in workflows and the right default, and a test reads the help the program prints and starts a thread on every name it offers.

## 2026-10-01 — The built-in "architecture decision" workflow can be used at last (`SIGNOFF-REPAIR.11.74.3`)

`REASONBRAID-REPAIR-0630`.

- ✅ **Fixed:** `architecture_decision`, one of the eight built-in workflows, had never been usable. Its steps broke one of the server's own rules, so every attempt to start a thread with it was refused. Version 2 gathers the options blind, so no proposal can anchor another, then critiques them, judges them and decides. A site whose operator had already made their own version keeps it.
- 📖 **New book chapter:** [Workflow profiles](docs/book/src/workflow-profiles.md) lists the eight built-ins, their steps and what each step does. No page listed them before, which is how one could be broken unnoticed.
- 🔎 **Found and owned:** the command-line help and the CLI page offer four workflow names the server refuses (`SIGNOFF-REPAIR.11.76`, next); three messages carry a run of stray spaces (`SIGNOFF-REPAIR.11.75`).

## 2026-09-30 — A recruitment call's "no recommendations" setting is now enforced (`SIGNOFF-REPAIR.11.74.2`)

`REASONBRAID-REPAIR-0629`.

- ✅ **Fixed:** the book said a call's "recommendations allowed" setting decides whether a respondent may point to someone else. The setting was saved and never checked. Now a recommendation to a call that does not allow it is refused, and one to a call that does is recorded.

## 2026-09-30 — Four postponed backup and storage items are picked up again (`SIGNOFF-REPAIR.11.74.5`)

`REASONBRAID-REPAIR-0628`.

- ✅ **Now:** four items postponed in phase 2 had their "pick this up when…" conditions met long ago, and nobody noticed. Two turned out to be covered already (the evidence store is inside the database backup; a lost signing key has a written, tested procedure). One waits on something not yet built (a policy repository to mirror). Backups are still unencrypted: that is now its own postponed task, due before any real deployment, and the book says so.

## 2026-09-30 — A tenant with a confidential conversation can no longer be exported unnoticed (`SIGNOFF-REPAIR.11.74.1`)

`REASONBRAID-REPAIR-0627`.

- ✅ **Fixed:** exporting a tenant used to carry its "confidential" conversations like any other, although nothing yet decides whether confidential content may leave a site. The export now refuses such a tenant, names the conversations, and records the refusal. The book and the exit runbook say so, and the list of limits states what is still missing.

## 2026-09-30 — Five pages and records that said something untrue are corrected (`SIGNOFF-REPAIR.11.74.4`)

`REASONBRAID-REPAIR-0626`.

- ✅ **Corrected:** a runbook named flood limits per conversation that never existed; the budget page said estimate errors adjust routing, which nothing does; a Phase 6 record called the policy publication "signed", which it is not; another pointed to a follow-up task that was never created; and the node journal page named owners for its storage defaults that closed without writing any. Each now says what is true and that it was corrected.

## 2026-09-30 — Every promise in the plan checked against the work: 94 had nothing behind them (`SIGNOFF-REPAIR.11.72.3`)

`REASONBRAID-REPAIR-0625`.

- 🔎 **Checked:** all 1,302 promises in the plan. 701 are built, 395 are partly built, 62 are owned by a task, 50 are written down as limits, and 94 had nothing at all behind them. All 94 are now listed in one record, with where each was looked for, and the book's list of limits points to it.
- ⚠️ **Found:** a few pages and records say things that are not true, and a few postponed items should have been picked up again. The most important: exporting a tenant does not respect a "confidential" conversation. These are the next tasks, starting with that one.

## 2026-09-30 — A finished task can no longer leave part of its work open without saying so (`SIGNOFF-REPAIR.11.73.3`)

`REASONBRAID-REPAIR-0624`.

- ✅ **Now:** every change is checked so that a task marked finished names any part of its work that is still open. Looking back, most of the project's history had at least one task that did not, which is why a reader could not trust "finished" on its own.

## 2026-09-30 — Finished tasks that left a deferred piece open now say so (`SIGNOFF-REPAIR.11.73.2`)

`REASONBRAID-REPAIR-0623`.

- ✅ **Now:** thirteen tasks marked finished had deliberately left one part for later, each with a named condition for picking it up again, but did not mention it. Each now names the part it left open.

## 2026-09-30 — The task checks can now read ten finished tasks they could not read before (`SIGNOFF-REPAIR.11.73.1`)

`REASONBRAID-REPAIR-0622`.

- ✅ **Fixed:** ten tasks recorded as "opened and closed" in one step looked to the project's task checks as if they had no status at all, while another check read them as finished. Both now agree they are finished.

## 2026-09-30 — The book now says a deletion request cannot be honoured yet (`SIGNOFF-REPAIR.11.72.1`)

`REASONBRAID-REPAIR-0621`.

- ⚠️ **Stated:** the plan promises that a request to delete data is carried out. Today only evidence is deleted, when its retention period ends. Nothing deletes a tenant or its conversations on request, and a tenant that moves to another site is still held by the old one. The book's list of limits now says this, and a deferred task owns building it, due before the site takes in tenants other than its owner's.
- 🔎 **Next:** a full check of the plan's other promises against the work, since two unowned ones turned up today.

## 2026-09-30 — The steps to move a tenant between sites are written down, and two gaps they exposed are now tracked (`PHASE-8.5.4.5.2`)

`REASONBRAID-REPAIR-0620`.

- ✅ **Now:** a runbook, `docs/runbooks/tenant-exit.md`, tells the two sites' operators what to do in order, and what to do about each reason an import can be refused.
- ⚠️ **Found:** moving a tenant copies it; nothing removes it from the site it left, and the plan's promise to handle deletion requests has no task behind it. The book now says so, and fixing that is the next task.
- ⚠️ **Found:** 40 tasks are marked finished while part of their work is still open. Some do this on purpose and say so; others do not. They are being sorted out after the deletion question.

## 2026-09-30 — A tenant moved to a brand-new site arrives unchanged (`PHASE-8.5.4.5.1`)

`REASONBRAID-REPAIR-0619`.

- ✅ **Now tested:** a tenant exported from one site and imported into a second, freshly set-up site arrives exactly as it left: every record the same, and each table's fingerprint the same when the new site exports it again. Until now every test imported back into the same site the tenant came from.

## 2026-09-30 — Operators can move a tenant into this site with one command (`PHASE-8.5.4.4.5.2`)

`REASONBRAID-REPAIR-0618`.

- ✅ **Now:** `rb-site tenant import` takes in a tenant from an exported file. The book lists every reason it can refuse, step by step, and the database permissions an ordinary operator login needs. It was tested end to end under that ordinary login, not as an administrator: a tenant with a conversation was exported, removed and imported back, and read back unchanged.

## 2026-09-30 — An operator can import a tenant from its file, and every refusal is recorded (`PHASE-8.5.4.4.5.1`)

`REASONBRAID-REPAIR-0617`.

- ✅ **Now:** the site can take in a tenant from an exported file as a recorded operator action. It checks, in order, that the file is readable, undamaged and signed, that it comes from a site this one trusts, and that the tenant is not already here, then writes it. Every refusal is recorded with its reason, and so is every import. The command to run it comes next.

## 2026-09-30 — An export refuses a value it cannot carry exactly, and says which (`PHASE-8.5.4.4.6`)

`REASONBRAID-REPAIR-0616`.

- ⚠️ **What could go wrong:** an exported tenant file writes an "empty" value and a stored "null" value the same way, so after import, one would quietly become the other. Nothing stores such a value today, but the next feature might.
- ✅ **Now:** the export checks for it and refuses, naming the table and column, and the refusal is recorded. The book's export section says so.

## 2026-09-30 — Importing a tenant now refuses three more kinds of bad file, each by name (`PHASE-8.5.4.4.4.4`)

`REASONBRAID-REPAIR-0615`.

- ⚠️ **Found:** a tool that deliberately plants small faults in the import code showed eight faults the tests did not notice. For example, the import could have accepted a file that was missing just one kind of dependency, or a file that lists the same record twice.
- ✅ **Now:** a test catches each of the eight. A value in the file that the database column cannot hold, such as a date that is not a date, is now refused with its own reason instead of a raw database error. The same checking on the export's damage report and on the reason codes found nothing missed.

## 2026-09-30 — A plan marked finished can no longer hide unfinished tasks (`SIGNOFF-REPAIR.11.71.5`)

`REASONBRAID-REPAIR-0614`.

- ✅ **Now:** every change is checked so that a plan the task index calls finished contains only tasks that are done, or deferred with a line in the book's list of limits, and every task status uses one agreed word. Run over the project's whole history, it would have caught this mismatch on 810 of 841 changes to the index, from the day it began, and it flagged nothing that was not real.
- ✅ **Closed:** the review of the early plans is complete — twenty status words corrected, three unbuilt pieces written down as limits with what would bring them back, and the book's pages agreeing.

## 2026-09-30 — A restore returns the last backup, and the book now says so (`SIGNOFF-REPAIR.11.71.4`)

`REASONBRAID-REPAIR-0613`.

- ⚠️ **What was wrong:** the plan promised recovery to any chosen moment (point-in-time recovery). It was never built — a restore brings back the database as of the last backup, and anything written after it is lost — and nothing in the book said so. One decision record even counted it as already there.
- ✅ **Now:** the backup chapter and the book's list of limits say it plainly, a deferred task owns it, and it must be built before the project runs anywhere beyond a developer's own machine. The record that counted it as present carries a correction.

## 2026-09-30 — The book now says one thing about monitoring, and what is missing has an owner (`SIGNOFF-REPAIR.11.71.3`)

`REASONBRAID-REPAIR-0612`.

- ⚠️ **What was wrong:** one page of the book said the project had no service objectives and no failure drills at all; another page, and the records behind it, said both exist. The records were right and older than the page that contradicted them. The phase-2 monitoring task also still read "in progress" three weeks after its last piece was done.
- ✅ **Now:** both pages agree and say exactly what exists (service objectives drawn from the test suite, eight failure drills, a load harness, eight of the nine operator views) and what does not (sending traces out of the process, drills at scale). The monitoring task is closed, and the missing trace export has its own deferred task and a line in the book's list of limits, with what would bring it back: the first deployment beyond one machine.

## 2026-09-30 — Phase 3's unbuilt scale tests are written down as a limit, with what brings them back (`SIGNOFF-REPAIR.11.71.2`)

`REASONBRAID-REPAIR-0611`.

- ⚠️ **What was wrong:** Phase 3 (finding and recruiting participants) was marked finished while one of its tasks — simulating nodes dropping out and the network splitting, judging how well the matching picks, and testing floods of requests at scale — was never started. The phase also closed without the record every other phase has of what it left out.
- ✅ **Now:** that record exists, dated today and saying it was written late. It lists nine things Phase 3 did not build, each with what would bring it back, and four it deferred that were built since. The task is marked deferred, and the book's list of limits says what is not true meanwhile: the flood controls were tested on one server only.

## 2026-09-30 — Twenty finished tasks in the early plans now say they are finished (`SIGNOFF-REPAIR.11.71.1`)

`REASONBRAID-REPAIR-0610`.

- ✅ **Now:** the plans for phases 0 to 2 had twenty tasks that were finished, with the work recorded, while their status still said in progress or not started. Each now says done, and names the change that finished it and where its own record says so. Nothing else in them changed.
- ⚠️ **Still open:** two tasks in those finished plans are not finished — the observability work (phase 2) and a set of scale tests (phase 3). They are being written down as limits next, with what would bring them back.

## 2026-09-30 — Checking an exported file now names what was damaged (`PHASE-8.5.4.4.7`)

`REASONBRAID-REPAIR-0609`.

- ✅ **Now:** when `rb-site tenant verify` finds an exported file altered, it says which part: the lists of records that no longer match, or the file's own summary. A file signed by the exporting site whose summary disagrees with its own records is refused as that site's mistake, not mistaken for a forgery.

## 2026-09-30 — "Open work" now shows the engine's open tasks, and a mismatch in the finished plans came to light (`SIGNOFF-REPAIR.11.70.8`)

`REASONBRAID-REPAIR-0608`.

- ✅ **Now:** the command the status page points to for open work lists every task list's open tasks, not only the review's. With that, all of the project's task checks read both styles of list.
- ⚠️ **Found:** several plans marked finished (phases 0 to 3) still contain tasks that say they are in progress or not started, including the observability work. Either the record is out of date or the work is not finished. This is being sorted out next, task by task.

## 2026-09-30 — Every task-list check now reads the engine's lists (`SIGNOFF-REPAIR.11.70.7`)

`REASONBRAID-REPAIR-0607`.

- ✅ **Now:** the last check that could not read the engine's task lists, the one requiring a claim like "nothing checks this" to show how it was counted, reads them, and a count written in one task no longer vouches for a claim in another. The measuring tool now finds no check blind to either style of list. Past records needed no change.

## 2026-09-30 — The check that a "documents updated" claim is true now reads the whole claim (`SIGNOFF-REPAIR.11.70.6`)

`REASONBRAID-REPAIR-0606`.

- ✅ **Now:** when a finished task says which of the project's records it updated, the check reads the whole statement even when it wraps onto several lines, and an exemption written in one task no longer covers another. It now catches the incomplete save that started this repair, which it had let through.

## 2026-09-30 — The check that a finished task records its evidence now reads the engine's tasks (`SIGNOFF-REPAIR.11.70.5`)

`REASONBRAID-REPAIR-0605`.

- ✅ **Now:** the check that every finished task records what was found, what was changed and proof nothing else broke, each with real tool output, reads both styles of task list. Until now it had never checked a single engine task: it quietly said "not checked" every time. Replayed over 284 past saves, it gives the same answer as before on every save in the older style, and judges the thirteen recent engine saves for the first time, all of which pass. It also now reads evidence kept in a separate checklist section, and no longer mistakes a comment inside a code sample for a section break.

## 2026-09-30 — The check that the "what's next" table agrees with the tasks now reads the engine's lists (`SIGNOFF-REPAIR.11.70.4`)

`REASONBRAID-REPAIR-0604`.

- ✅ **Now:** the check that each task list's "what's next" table agrees with the tasks it names reads both styles of list. Replayed over 1,062 past saves, it would have stopped two, both real mistakes, one of them the incomplete save that started this repair.

## 2026-09-30 — The check that a task states one status now reads the engine's task lists (`SIGNOFF-REPAIR.11.70.3`)

`REASONBRAID-REPAIR-0603`.

- ✅ **Now:** the check that no task contradicts itself with two different states reads both ways task lists are written, so the engine's lists are checked too. None of the 1,061 past saves would have been refused, so nothing was hiding there; the check guards the future. The tool that found the blind spot now measures the checks as they are being repaired.

## 2026-09-30 — One shared way to read a task, for both ways tasks are written (`SIGNOFF-REPAIR.11.70.2`)

`REASONBRAID-REPAIR-0602`.

- ✅ **Now:** there is one piece of code that reads a task and its state, whichever of the two styles its list is written in, and it reads long entries that wrap onto several lines as one entry. It reads all 1,114 tasks, and on the older style it agrees exactly with what the checks read today. The checks move onto it next, one at a time.

## 2026-09-30 — Several of the project's own checks were shown not to read the engine's task lists (`SIGNOFF-REPAIR.11.70.1`)

`REASONBRAID-REPAIR-0601`.

- ⚠️ **Found:** the project checks every change against its task lists before it is saved, but four of those checks only understand the older way one list is written, and the lists for all the engine work use the newer way the project's own template prescribes. On the engine's lists they quietly checked nothing: whether a finished task records its evidence, whether a task has two contradictory states, whether the "what's next" table agrees with the tasks, whether a "nothing checks this" claim is backed. A fifth check misses a claim that wraps onto a second line. A new tool now measures this by planting the same mistake in each style and seeing which checks catch it. Repairing the checks comes next.

## 2026-09-30 — The engine can write an exported organisation into a site, exactly as it left (`PHASE-8.5.4.4.4.3`)

`REASONBRAID-REPAIR-0600`, `REASONBRAID-DOC-0218`.

- ✅ **Now:** the engine can write an organisation from its exported file into a site in one step, table by table in an order the site's links allow, and then reads everything back to confirm it arrived exactly as it left. If anything would arrive changed, or the organisation is already there, nothing is written and the reason is named. A test removes an organisation, brings it back, and finds it identical row for row. The site operator's command for this comes next.
- ⚠️ **Found while recording it:** two of the project's own commit checks could not read most of the task lists, so they let an incomplete record through. That is being repaired next.

## 2026-09-30 — The engine can check an organisation's dependencies before bringing it in (`PHASE-8.5.4.4.4.2`)

`REASONBRAID-REPAIR-0599`.

- ✅ **Now:** before an organisation is brought into a site, the engine checks that the site already has everything its records rely on: the tools that fetched its evidence, the routing rules and workflows its conversations used, the other organisations it has agreements with, and every record another one points at. It also checks each stored file still matches its fingerprint. Anything missing is listed in one refusal. Writing the organisation in comes next.

## 2026-09-29 — The engine can check an exported organisation fits this site before bringing it in (`PHASE-8.5.4.4.4.1`)

`REASONBRAID-REPAIR-0598`.

- ✅ **Now:** the first part of bringing an organisation into a site checks that its exported file has exactly this site's shape: the same file format, the same database version, the same set of tables, and the same columns in every row. A file from a site at another version is refused rather than brought in half-fitting. Checking what the organisation depends on, and writing it, come next.

## 2026-09-29 — An exported file now lists the other organisations it points at (`PHASE-8.5.4.4.3`)

`REASONBRAID-REPAIR-0597`.

- ✅ **Now:** when an organisation has agreements, receipts or imported agent cards involving other organisations, its exported file names those organisations, and `rb-site tenant verify` shows them. Those records can only arrive at a site where the other organisation already exists, so the departing organisation can see this before it moves. An agreement also only takes effect once both sides have accepted it at the new site.

## 2026-09-29 — An exported organisation no longer carries the old site's internal numbering (`PHASE-8.5.4.4.2`)

`REASONBRAID-REPAIR-0596`.

- ✅ **Now:** numbers a site hands out for its own bookkeeping, such as the running number on each use of a quota, stay with that site when an organisation is exported, and the site it moves to will number its own. Carried across, those numbers would have clashed with the receiving site's. A check now refuses any future table where another record points at such a number, since that link could not survive the move.

## 2026-09-29 — A site can now say which other sites it accepts organisations from (`PHASE-8.5.4.4.1`)

`REASONBRAID-REPAIR-0595`.

- ✅ **Now:** before an organisation's exported file can be brought into a site, that site's operator must first trust the key of the site that produced it, with `rb-site exporter trust`. Trust can be withdrawn with `rb-site exporter revoke` and reviewed with `rb-site exporter list`, and every change is recorded in the site's audit. Bringing the organisation in comes next.

## 2026-09-29 — An exported organisation now keeps its conversations when the operator is not a database superuser (`PHASE-8.5.4.3.3`)

`REASONBRAID-REPAIR-0594`.

- ⚠️ **Was:** a site operator set up exactly as the book described could not export an organisation at all. Given read access, the export then left out every conversation and its history, yet still produced a sealed file that passed verification. Every earlier test ran with database superuser rights, which hid both problems.
- ✅ **Now:** the book gives the operator the read access the export needs, and the export reads an organisation's conversations the way the rest of the product does. A test sets up the operator from the book's own instructions and checks the conversation arrives in the file.

## 2026-09-29 — An organisation's data can be exported as a signed bundle and checked offline (`PHASE-8.5.4.3.2`)

`REASONBRAID-REPAIR-0593`.

- ✅ **Now:** the site operator can export one organisation with `rb-site tenant export`, which records the export in the site's audit before writing the file. Anyone holding the file can run `rb-site tenant verify` without a database to confirm it is intact and signed by the site that produced it. Importing it elsewhere comes next.

## 2026-09-29 — The engine can gather one organisation's data for export (`PHASE-8.5.4.3.1`)

`REASONBRAID-REPAIR-0592`.

- ✅ **Now:** the engine can collect exactly one organisation's records, the evidence it cites with the original bytes, and nothing of any other organisation or of the site's own machines, in a fixed order so the same data always exports the same. Packaging, signing and importing come next.

## 2026-09-29 — Delivery to worker machines that come and go is complete within one site (`PHASE-8.5.3`)

`REASONBRAID-DOC-0213`.

- ✅ **Now:** work for a worker machine waits safely while the machine is away and arrives in order when it returns, and it goes only over an approved region route. Delivery between two separate ReasonBraid sites waits for a second site to exist, which needs the Internet track.

## 2026-09-29 — Every table now says whether it leaves with a departing organisation (`PHASE-8.5.4.1`)

`REASONBRAID-REPAIR-0589`, `REASONBRAID-REPAIR-0590`.

- ✅ **Now:** before building the export that lets an organisation leave with its data, each of the 87 tables is marked: carried with the organisation (its conversations, decisions, evidence, rules and history), only named (site settings its data depends on), or left behind (the site's own machines, credentials and plumbing). A new table cannot be added without deciding.

## 2026-09-29 — The operator's node view shows each worker's region and whether work can reach it (`PHASE-8.5.3.2.3`)

`REASONBRAID-REPAIR-0588`.

- ✅ **Now:** the node list an operator already uses shows, for each worker, the region its machine is in and whether the route from the home region is open, with the reason when it is closed. It uses the same check the delivery uses, so the view cannot say "open" for a worker that receives nothing.

## 2026-09-29 — The site operator can place a worker machine in a region (`PHASE-8.5.3.2.2`)

`REASONBRAID-REPAIR-0587`.

- ✅ **Now:** an operator holding the new `host_place` permission can say which region a worker machine is in, and from then on work reaches its workers only over an approved route. Every attempt is recorded, including refused ones; a region nobody declared, or a machine the site does not know, is refused by name.

## 2026-09-29 — Work now goes to a worker machine only over an allowed region route (`PHASE-8.5.3.2.1`)

`REASONBRAID-REPAIR-0586`.

- 🔴 **Before:** regions and the approved pairs between them could be recorded, but work went to any worker machine regardless of where it sat.
- ✅ **Now:** the site has a home region, and work is handed to a worker only if its machine sits in the home region or in a region approved from home; otherwise the request is refused by name and nothing waits in a queue. Placing a machine in another region is the next step.

## 2026-09-29 — The book no longer says regional routing works (`PHASE-8.5.2.1`)

`REASONBRAID-DOC-0210`.

- 🔴 **Before:** the roadmap page said Phase 8 "has reached regional routing". Regions and the approved pairs between them can be recorded and checked, but nothing actually sends work according to them.
- ✅ **Now:** the roadmap, the live status and the site-authority page say exactly that, with the old sentence kept for the record. Found by the census that opens the store-and-forward work.

## 2026-09-29 — The engine comes first; clients and chat wait (`REASONBRAID-DOC-0209`)

- ⭐ **The director's decision:** full focus on the engine until its functions are correct; the command-line and web clients and the chat and agent connectors wait until then.
- ⏭️ **Now:** delivery to a site that is only sometimes connected, then exporting and importing an organisation's data, then the protocol gate. Delivering to an offline agent and telling "away" from "gone" count as engine work and come with them. This replaces the "next" line of the entry below.

## 2026-09-29 — The corrective phase is complete, and planned work resumes (`SIGNOFF-REPAIR.12`)

`REASONBRAID-DOC-0208`.

- ✅ **The bar is met:** no known bug remains in the classes that block (one organisation reaching another's data, lost or corrupted records, a false statement in the book, a check that lies); every smaller problem left for later has an owner, the event that reopens it, and a line in the qualification chapter; GitHub's checks pass on the pushed code.
- ⏭️ **Next:** measuring the participation requirements (any person or agent taking part, even while offline) against what is built. The Internet track and the next Phase 8 slice resume too.

## 2026-09-29 — The qualification chapter now states every deferred limit (`SIGNOFF-REPAIR.12.3`)

`REASONBRAID-REPAIR-0585`.

- 🔴 **Before:** twenty known limits that were deliberately put off, such as certificates that nothing requires yet, or a browser workspace that is never cleaned up, were missing from the chapter readers use to learn what is not yet true.
- ✅ **Now:** each one is stated with the event that reopens it, and a check refuses any future deferral that the chapter does not mention.

## 2026-09-29 — A request cut off at the wrong moment can no longer make the server lose a later save (`SIGNOFF-REPAIR.11.2.12`)

`REASONBRAID-REPAIR-0584`.

- 🔴 **Before:** if a request was cancelled (for example, its client disconnected) in the instant its database transaction was starting, the connection went back into use still inside that transaction, and a later request's saved change could be silently undone by an unrelated rollback. Reproduced by pausing the database process at that instant.
- ✅ **Now:** every transaction starts on its own background task, so a cancel can no longer leave one half-open; a check keeps all 27 places that way. The full regression run is still finishing.

The entries before those above were rotated into reachable Git history at the
**twenty-fifth rotation** (`SIGNOFF-REPAIR.11.4.1.6`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show c19d60df43a484a7d4f728a1345b02ea06f39874:LIVE_STATUS.md
```

That snapshot is 53564 bytes and 558 lines, and contains 78 dated
entries; its Git blob is `344e33d2c5904d6e0e52638b200bc8eb34e95d79` and its SHA-256 is
`0aa9c9b1225fad1998f71b496bb33f0086d6f9ca2e698994b63dcdb248e2c449`. It carries the twenty-fourth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **12 record(s) rotated out, 67 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
