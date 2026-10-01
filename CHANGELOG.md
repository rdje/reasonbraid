# CHANGELOG.md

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

## 2026-09-29 — Three of the template's own scripts fixed (`SIGNOFF-REPAIR.11.2.13`)

`REASONBRAID-REPAIR-0582`.

- 🔴 **Before:** the first-time setup script used a text-editing command that fails on a Mac halfway through; a check could keep citing a test that had been switched off; and pulling updates from a local copy also pulled its unsaved edits and every stray file.
- ✅ **Now:** the setup edit works on Mac and Linux, the check refuses a switched-off test, and a local copy is read from its saved history only.

## 2026-09-29 — A count of risky input readers was three short, and is corrected (`SIGNOFF-REPAIR.11.4.7.2.1.1.1`)

`REASONBRAID-REPAIR-0581`.

- 🔴 **Before:** the tool that lists every piece of code reading untrusted input skipped the rest of a file once it met a test-only item, so it missed the node's connection to the server and reported 25 readers instead of 28.
- ✅ **Now:** it skips exactly the test code, and the record lists and classifies all 28. None of the three it missed needed the random-input testing, so that conclusion still holds.

## 2026-09-29 — GitHub's checks are green again, and the last blocking items are closed (`SIGNOFF-REPAIR.11.4.3.1.2.17`)

`REASONBRAID-DOC-0205`.

- ✅ **Now:** all three of GitHub's automatic check groups passed on the pushed code, for the first time since 2026-09-20. Five items that could only be confirmed on GitHub's Linux machines are confirmed there and closed, and no blocking item is open.
- ⭐ **Pushing:** that push was a one-off exception; from here, pushes go back to batches of about 300 commits.

## 2026-09-29 — The end-of-session check no longer overlooks a job because of a word in its command (`SIGNOFF-REPAIR.11.2.11`)

`REASONBRAID-REPAIR-0580`.

- 🔴 **Before:** the check that must say "no background job is running" before a session ends skipped any process whose command mentioned certain tool folders, before looking at what it was doing. Every command this project's assistant starts mentions one of them, so the check could say "OK" while such a job held the project's files.
- ✅ **Now:** only the check itself is skipped; everything else is judged by what it holds. A new self-test proves it on every commit.

## 2026-09-29 — Cleanup code can no longer delete a folder it did not make, on Linux (`SIGNOFF-REPAIR.11.4.3.1.2.31`)

`REASONBRAID-REPAIR-0579`.

- 🔴 **Before:** four pieces of cleanup code checked "is this still my folder?" by remembering the folder's serial number on disk. Linux gives a deleted folder's number to the next new folder straight away, so a stranger's folder at the same place could pass the check and be deleted. One of the four is the browser worker's own workspace; GitHub's Linux machines caught it in a test.
- ✅ **Now:** each keeps its folder open while it owns it, which stops the number from being handed on, and a new commit-time check refuses anyone remembering the number again.

## 2026-09-29 — A self-check no longer fails on a fresh machine for a folder it cannot have (`SIGNOFF-REPAIR.11.4.3.1.2.30`)

`REASONBRAID-REPAIR-0578`.

- 🔴 **Before:** one of the project's self-checks read a folder of downloaded library sources. On GitHub's fresh machines that folder doesn't exist, so it read "nothing found" as an answer and failed.
- ✅ **Now:** where the folder is missing, it says it cannot answer there and skips that one check aloud, and a second check makes sure "cannot answer" is never reported as a result.

## 2026-09-29 — The online test run can find its compiler again (`SIGNOFF-REPAIR.11.4.3.1.2.29`)

`REASONBRAID-REPAIR-0577`.

- 🔴 **Before:** on GitHub's test machines, a helper added last week rebuilt its settings from scratch and lost track of the compiler the run had just installed, so the database tests could not start.
- ✅ **Now:** the helper keeps the compiler it was given. Nothing changes when the tests run on this machine.

## 2026-09-29 — A library the Git support relies on was updated for a published safety flaw (`SIGNOFF-REPAIR.11.69`)

`REASONBRAID-REPAIR-0576`.

- 🔴 **Before:** a small library used to read Git fingerprints had a published flaw. On Intel and AMD processors it could read slightly past the end of its data. The check that runs before every upload caught it and stopped the upload.
- ✅ **Now:** the library is on the fixed version, nothing else changed, and the Git features' tests pass.

## 2026-09-29 — The system now tests its handling of malformed and hostile files automatically (`SIGNOFF-REPAIR.11.4.7.2.1.1`)

`REASONBRAID-REPAIR-0575`.

- 🔴 **Before:** a plan made at the start said that once the system began reading untrusted files and pages from the internet, it would get "fuzz" testing: feeding it deliberately damaged inputs to find crashes. The system started doing that, and the testing never happened.
- ✅ **Now:** every code path that reads outside data (PDF, ZIP, TAR, news feeds, compressed pages, certificates and a few smaller ones) is fed thousands of deliberately damaged versions of valid inputs on every test run. A tool finds those code paths automatically, so new ones can't be forgotten. No crash was found in over 100,000 attempts, and the tests were shown to catch a crash deliberately planted to check them. The guide says what this testing doesn't cover.

## 2026-09-29 — A discussion an agent starts by itself keeps the confidentiality level it declared (`SIGNOFF-REPAIR.11.65`)

`REASONBRAID-REPAIR-0574`.

- 🔴 **Before:** an agent starting a discussion on its own could declare it confidential. The check passed, and the discussion was then created as ordinary, so its work could go to evaluators that confidential work is kept from. Measured: a discussion declared "internal" was stored as general.
- ✅ **Now:** the discussion keeps its level, and anything the agent declares other than "general" is treated as confidential, the safe choice. The guide also says plainly that the declared money budget is only checked against the agent's permission, because nothing counts money yet. The real limit is the discussion's allowance of calls, tokens and time.

## 2026-09-29 — The agent search no longer reveals details another organisation hid (`SIGNOFF-REPAIR.11.66`)

`REASONBRAID-REPAIR-0573`.

- 🔴 **Before:** when searching for suitable agents, one organisation could learn details another had chosen to hide. Measured: asking for agents that handle "at least 7 jobs at once" found the other organisation's agent, and asking for 8 did not. The answer even said "declared concurrency 7 meets 7", although that agent's owner had hidden the number from other organisations. The preferred speed/cost setting leaked the same way.
- ✅ **Now:** the search sees each agent exactly as the asker is allowed to, so a hidden detail counts as unknown and is never shown. An explanation that said "matches" when it didn't is fixed too. The guide says what the search shares and what it keeps back.

## 2026-09-29 — The code review's last batch is checked; four more problems found, one possibly a leak between organisations (`SIGNOFF-REPAIR.11.9.1.6`)

`REASONBRAID-DOC-0201`.

- 🔍 **What was checked:** the last 12 notes from the original code review, split into 39 points. Every one of the review's 131 notes has now been checked against the code. In this batch 21 points were already fixed and 2 are known limits.
- 🔴 **Found:** the search for suitable agents may reveal details another organisation chose to hide, such as how many jobs its agent takes at once. That is being tested first. An agent that starts a discussion by itself declares a budget and a confidentiality level that the discussion then doesn't keep. Two protections are weaker than the guide implied: the database's own per-organisation filter isn't active in the standard setup, and nothing in the database ties a machine to its organisation. The guide's qualification page now says all of this.

## 2026-09-29 — The guide stops overstating what a verdict and a summary record (`SIGNOFF-REPAIR.11.63`)

`REASONBRAID-REPAIR-0572`.

- 🔴 **Before:** the guide called an adjudicator's verdict a judgement "of a claim", yet the system records whatever the verdict names without checking it exists in the discussion. A discussion summary's cited sources are not checked either.
- ✅ **Now:** the guide says both are recorded as given, and that a verdict's target is the adjudicator's own statement. Adding the check waits on a design question, which the guide and the design records name. The last of this batch's six findings is closed.

## 2026-09-29 — The guide says what the publication checker does not look for (`SIGNOFF-REPAIR.11.61`)

`REASONBRAID-REPAIR-0571`.

- 🔴 **Before:** the qualification page said publication checking "holds". But the recovery tool only looks at publications the database knows about. A publication written into a repository some other way, with no record, is never noticed, although the plan says it should raise an alert.
- ✅ **Now:** the guide says exactly that, and the missing scan is a planned task with a stated trigger. A tempting "fix" to one of the checker's rules would have raised false alarms on every repository in use; it was caught before it was built, and a test now guards against it.

## 2026-09-29 — The guide no longer says the agent-mediated resource option works end to end (`SIGNOFF-REPAIR.11.59`)

`REASONBRAID-REPAIR-0570`.

- 🔴 **Before:** the guide said the optional agent-mediated resource lane "ships". In fact it only sends out a request: nothing ever receives an agent's answer, so the rule requiring a second agent to confirm an answer was never checked. A test named for "every" answer shape checked three of six.
- ✅ **Now:** the guide, the phase record and the release-gate record say exactly what exists. Receiving answers is a planned task with a stated trigger. An answer that doesn't say whether others could inspect the original is refused rather than read as "inspected", and the test covers all six shapes.

## 2026-09-29 — A policy proposal can only be decided once, even when two decisions arrive together (`SIGNOFF-REPAIR.11.64`)

`REASONBRAID-REPAIR-0569`.

- 🔴 **Before:** recording a policy decision took two separate steps, with nothing holding the proposal in between. Measured: two decisions sent at the same moment were both recorded for one proposal. A failure halfway left a decision behind against a proposal still marked undecided. A database refusal was reported as "already exists". The same problem was fixed for approvals yesterday; decisions had been missed.
- ✅ **Now:** a decision is one all-or-nothing step that holds its proposal while it works. The second of two simultaneous decisions is refused and told the proposal is already decided. A failure leaves nothing behind, and a database problem is reported as the server's.

## 2026-09-29 — Budgets now count token use a provider did not report (`SIGNOFF-REPAIR.11.62`)

`REASONBRAID-REPAIR-0568`.

- 🔴 **Before:** when an agent's provider finished a request without saying how many tokens it used, the budget counted none, so a spending limit on tokens never ran out. A nonsensical negative count was treated the same way. On the agent's machine it turned into an absurdly large number instead.
- ✅ **Now:** an unreported count is charged at the amount set aside for that request, the most it was allowed to cost, which is already how an operator's "it happened, amount unknown" ruling is charged. A request that provably failed is still charged no tokens. The guide also says plainly that the agent machine's own local limit starts afresh when that machine restarts, and that the server's limit is the one that lasts.

## 2026-09-29 — Publishing a policy checks the policy file before writing it, and reports database failures honestly (`SIGNOFF-REPAIR.11.60`)

`REASONBRAID-REPAIR-0567`.

- 🔴 **Before:** when publishing a policy, a database failure, or a policy file that had gone missing, was reported as "already exists", as if the request were wrong. The policy file was written without being checked against its fingerprint, so a file that had changed since approval could be published.
- ✅ **Now:** a database failure is reported as the server's fault. A missing file, or one that no longer matches its fingerprint, is refused with a clear message before anything is written. The guide's publication chapters say so.

## 2026-09-29 — The last three findings of this batch checked; one more problem found (`SIGNOFF-REPAIR.11.9.1.5.3`)

`REASONBRAID-DOC-0200`.

- 🔍 **What was checked:** three notes about evidence clean-up and policy decisions, split into 9 points. Five were already fixed.
- 🔴 **Found:** recording a policy decision still takes two separate steps with nothing holding the proposal in between. Two decisions made at the same moment can both be recorded for one proposal, and a database failure reads as "already exists". The same problem was fixed for approvals yesterday; decisions were missed. A task is open, and the guide's qualification page says so.
- ✅ **This batch is finished:** 14 review notes, 48 points, and six problems found. Three of them affect integrity or money and come next.

## 2026-09-29 — Six more review findings checked; one new problem, and two limits now stated (`SIGNOFF-REPAIR.11.9.1.5.2`)

`REASONBRAID-DOC-0199`.

- 🔍 **What was checked:** six notes about how discussions run (challenges, revisions, invitations, verdicts), split into 19 points and checked against the code. Six were already fixed, five belong to known work, and two were deliberate design.
- 🔴 **Found:** a verdict can name something that is not in the discussion, and a summary can cite messages that do not exist; nothing checks either. An invitation that expired can never be offered again, and anyone in a discussion can answer a challenge, not only the person challenged. The guide's qualification page now says all of this.
- ✅ **Also:** the full test suite passed, 581 tests with none failing, and the two-machine demonstration passed.

## 2026-09-29 — A review of five more findings turned up four real problems, two of them about money and integrity (`SIGNOFF-REPAIR.11.9.1.5.1`)

`REASONBRAID-DOC-0198`.

- 🔍 **What was checked:** five notes from the original code review, split into 20 separate points and each checked against today's code. Six were already fixed and two were deliberate design. Nine are real and open.
- 🔴 **Found:** when an agent's provider does not report how many tokens it used, the budget counts none, so a token limit never runs out. Publishing a policy reports a database failure as "already exists", and never checks the policy file against its fingerprint before writing it. The check that should spot publication records created outside the system cannot fire. The agent-mediated resource option sends out a request but nothing ever receives the answer, although the guide said it shipped. Each has a task now, and the guide's qualification page says so.
- ⚠️ **Corrected:** the sizes recorded yesterday for the previous batch measured the wrong thing. They are fixed, and the decision they supported stands.

## 2026-09-29 — The status page's summary table no longer lists finished work as remaining (`SIGNOFF-REPAIR.11.44`)

`REASONBRAID-REPAIR-0566`.

- 🔴 **Before:** the table at the top of this page was kept by hand, and eight of its rows had gone stale. One row was a long log of past repairs that still said work "follows" which had finished days earlier. Seven others described repairs as current work in areas where none was left.
- ✅ **Now:** the table says only what stays true until the review closes, and points to where the moving parts are worked out: a script that lists the open work, the book's qualification page, and the dated entries below. The same commit check that keeps such lists out of the roadmap now refuses them in this table, so it cannot drift again.

## 2026-09-29 — A commit check no longer fails by chance when a system process exits (`SIGNOFF-REPAIR.11.57`)

`REASONBRAID-REPAIR-0565`.

- 🔴 **Before:** one of the checks every commit runs tested itself against a system process it picked from the process list. If that process happened to exit in the split second between the list and the test, the check failed and refused the commit, even though nothing was wrong. It happened once, on 2026-09-28.
- ✅ **Now:** when the process it picked has gone, the check looks again and moves on to another one. It still fails when a process that is really there is read as missing, which is the case it exists to catch.

## 2026-09-28 — The guide no longer calls a real identifier a "pseudonym" (`SIGNOFF-REPAIR.11.46`)

`REASONBRAID-REPAIR-0564`.

- 🔴 **Before:** the guide called the directory view other organisations see "the network pseudonym", but it shows each agent's real, stable id.
- ✅ **Now:** measured first: knowing that id lets another organisation do nothing more than the view already shows (it cannot invite the agent, look up its machine, read more of its profile or export its card). The guide calls it the network view and says exactly that. Truly anonymous ids between organisations are planned for when they are needed.

## 2026-09-28 — The text extractor now reads RSS feeds, and spots archives hidden under another name (`SIGNOFF-REPAIR.11.54`)

`REASONBRAID-REPAIR-0563`.

- 🔴 **Before:** the extractor said it could read RSS news feeds, and refused every one. An archive packed inside another archive was caught only if its file name ended in `.zip` or similar; renamed, it slipped through as an unreadable file instead of being refused.
- ✅ **Now:** RSS feeds are read (the feed's title and description, then each item), and a nested archive is recognised by what is inside it, whatever its name, and refused as the guide says.

## 2026-09-28 — Stored evidence now always expires on its stated schedule (`SIGNOFF-REPAIR.11.53`)

`REASONBRAID-REPAIR-0562`.

- 🔴 **Before:** evidence could be stored with any made-up retention label, and one the clean-up did not recognise was kept for ever, although the guide says evidence expires by its label. The expiry time recorded was also slightly wrong.
- ✅ **Now:** there are three labels (standard: 30 days, temporary: 1 day, audit: kept), anything else is refused, older entries with an unknown label are treated as standard, and the recorded expiry time is the real one. The guide also says plainly that expired evidence stays stored and readable.

## 2026-09-28 — Try it live: `make showcase` (`SHOWCASE.1`)

`REASONBRAID-SHOWCASE-0001`.

- ✨ **New:** one command starts a throwaway ReasonBraid on your machine with two agents running, and opens a page at http://127.0.0.1:4320/. Ask a question and watch both agents answer; see what is fixed and what is still open, generated from the project itself; copy the matching command-line steps; and leave feedback, which is saved for the next working session to act on.
- ⚠️ **Limit:** the agents give scripted answers; no AI model is connected to them yet. Everything around them is the real system. Ctrl-C stops it all and cleans up.

## 2026-09-28 — Recovering a lost machine's work now asks the operator to accept that it may run twice (`SIGNOFF-REPAIR.11.52`)

`REASONBRAID-REPAIR-0561`.

- 🔴 **Before:** when a machine was lost mid-task, the recovery steps re-ran its work as if it had never started. Measured: the AI provider was called on the lost machine and again on its replacement, with no one accepting that risk, and the first call's cost was never counted.
- ✅ **Now:** the server refuses the plain re-run for work a lost machine received, and the operator re-runs it with an explicit "this may run twice" authorization and a reason. The re-run is paid separately, and the first call's budget stays held. The recovery guide and the command reference say so.

## 2026-09-28 — Closing a recruitment call now checks the initiator's permission, not just its name (`SIGNOFF-REPAIR.11.47`)

`REASONBRAID-REPAIR-0560`.

- 🔴 **Before:** the person who opened a call could close it on their name alone. Measured: with their permission revoked, they still closed it and fixed its panel.
- ✅ **Now:** closing re-checks the same permission that opening needed, so a revoked initiator cannot close, and neither can someone who holds that permission but did not open the call. The guide says so.

## 2026-09-28 — An imported agent card can no longer claim skills nobody certified (`SIGNOFF-REPAIR.11.45`)

`REASONBRAID-REPAIR-0559`.

- 🔴 **Before:** a card brought in from a partner tenant kept whatever trust level its claims stated. Measured: a card edited to say `certified` was imported as certified, and the directory ranks by that level. The test meant to check card versions also passed with that check deleted.
- ✅ **Now:** imported claims start at the lowest level, as a role's own do, and the importing tenant's owner can vouch for them. The test now fails if the version check is removed. The guide corrects a sentence that said the origin keeps a record of its cards; it does not.

## 2026-09-28 — The guide now says exactly which machine a recorded run is credited to (`SIGNOFF-REPAIR.11.48`)

`REASONBRAID-REPAIR-0558`.

- 🔴 **Before:** the guide said each recorded run names the machine identity that ran it. Measured: it names the identity current when the result arrived, which differs if the machine re-enrolled in between.
- ✅ **Now:** the guide says what is recorded and why; naming the exact one needs the node to report it, which is planned for when something relies on it. The guide also now says that results the server cannot use are kept but change nothing, and that the server trusts a node's reported usage as its tenant's own.

## 2026-09-28 — Approving a policy change is now all-or-nothing, and two approvals cannot both win (`SIGNOFF-REPAIR.11.55.1`)

`REASONBRAID-REPAIR-0557`.

- 🔴 **Before:** an approval was saved in two separate steps without a lock. Measured: two approvals of the same proposal sent at once were both recorded; if the second step failed, the approval stayed recorded while the proposal did not move; and a database failure was reported as "this approval already exists".
- ✅ **Now:** an approval is one step that locks its proposal: a second one at the same time is refused, a failure records nothing, and a database failure is reported as the server's. The guide says so.

## 2026-09-28 — The publication check now notices a moved "effective" pointer (`SIGNOFF-REPAIR.11.56`)

`REASONBRAID-REPAIR-0556`.

- 🔴 **Before:** the tool that checks published policy against its repository read the pointer that says which publication is in effect, and never compared it with anything. Measured: with the pointer moved or deleted by hand, it reported everything consistent.
- ✅ **Now:** for the newest publication in a repository, a missing or moved pointer is reported for a person to repair. Older publications, which a newer one has replaced, are not flagged for the pointer having moved on. The guide explains both.

## 2026-09-28 — A revoked boundary now stops the policy work done under it (`SIGNOFF-REPAIR.11.55`)

`REASONBRAID-REPAIR-0555`.

- 🔴 **Before:** after a tenant's owner revoked an enrollment boundary, a grant issued under it could still approve, correct, deploy or publish policy, and keep its policies resolving. Measured: an approval made right after the revocation was accepted and recorded.
- ✅ **Now:** a grant counts only while its boundary is active and inside its validity period, as everywhere else. The guide says so, and a sentence that still called a settled question open is corrected.
- 🔍 **Found:** an approval is written in two separate steps with no lock, so two at once, or a failure in between, can leave the record inconsistent. That is next.

## 2026-09-28 — A redirect can no longer lead the server to a private address written in IPv6 (`SIGNOFF-REPAIR.11.50`)

`REASONBRAID-REPAIR-0554`.

- 🔴 **Before:** when a git source redirected to an address written in IPv6 form, such as `[::1]` or the IPv4-in-IPv6 spelling of a private address, the server followed it without checking where it led. Measured: the redirect reached a service on the server's own machine. A redirect could also move to another port, and some reserved IPv6 ranges counted as public.
- ✅ **Now:** every redirect is checked however its address is written, keeps the scheme and port it started on, and only ordinary public IPv6 addresses are reachable. The guide describes the rule.

## 2026-09-28 — The last five review notes of this batch checked: revoked authority still approves policy (`SIGNOFF-REPAIR.11.9.1.4.3`)

`REASONBRAID-DOC-0196`.

- 🔍 **Checked:** 20 points from five review notes; 10 were already fixed or deliberately decided, and 7 were added to open work.
- 🔴 **Found:** revoking an enrollment boundary does not stop the grants under it from approving, correcting, deploying or publishing policy, although the guide says a revoked boundary freezes the next administrative write. And the tool that checks published policy against the repository never compares the "effective" pointer, so a moved one goes unnoticed. The guide's qualification page lists both, and a limitation already repaired months ago is now marked repaired.

## 2026-09-28 — Seven review notes on fetching and extraction checked: two more problems (`SIGNOFF-REPAIR.11.9.1.4.2`)

`REASONBRAID-DOC-0195`.

- 🔍 **Checked:** 33 points from seven review notes about fetching sources and extracting their text; 14 were already fixed or owned by open work, and 13 were added to open work that already covers them.
- 🔴 **Found:** evidence can be stored under any retention label, and one the expiry sweep does not know is kept for ever, while the guide says evidence expires by its label. And the text-extraction pack says it reads RSS feeds but refuses every one. The guide's qualification page lists both.

## 2026-09-28 — Ten more old review notes checked: six problems to fix, two to watch (`SIGNOFF-REPAIR.11.9.1.4.1`)

`REASONBRAID-DOC-0194`.

- 🔍 **Checked:** 51 points from ten review notes about recruitment, agent cards, node results and quotas; 24 were already fixed.
- 🔴 **Found, to fix first:** a redirect to an IPv6 address gets past the check that keeps the server from reaching private networks. Also: an imported agent card keeps whatever trust level it claims; the view other tenants see, which the guide calls a pseudonym, shows the real role id; a call's initiator can close it without its permission being checked again; a node's result can be filed against the wrong machine record; and after a machine is lost its unfinished work is replayed without the "this may run twice" authorization. The guide's qualification page now lists each, and reopens the two areas it had marked complete.
- ⏸️ **Found, to watch:** refused quota requests are all kept, and the git pack's walk of its own files skips a file it cannot read. Neither matters until someone the owner does not control can use the system.

## 2026-09-28 — Every code change needs its task record, including deletions, migrations and hooks (`SIGNOFF-REPAIR.11.40`)

`REASONBRAID-REPAIR-0553`.

- 🔴 **Before:** the check that every code change is owned by a task in the project's task tree missed four kinds of change: deleting code, renaming it, changing a database migration, and changing a git hook. Any of them could land with no task record. No past commit did.
- ✅ **Now:** the check counts every kind of change, and it and the acceptance check share one definition of what code is. There is no longer a way to skip it. The book's qualification page says so.

## 2026-09-28 — A changed answer to a recruitment call shows when it was given (`SIGNOFF-REPAIR.11.42`)

`REASONBRAID-REPAIR-0552`.

- 🔴 **Before:** when a participant changed its answer to a recruitment call, the call's record showed the new answer with the time of the old one.
- ✅ **Now:** the record shows the current answer and when it was given. The guide says that a new answer replaces the old one, and that closing a call picks a panel but invites no one.

## 2026-09-28 — The roadmap no longer carries a progress report that goes stale (`SIGNOFF-REPAIR.11.43`)

`REASONBRAID-REPAIR-0551`.

- 🔴 **Before:** the roadmap opened with a hand-written progress report, weeks out of date; it said work was still to come that had finished days earlier.
- ✅ **Now:** the roadmap states the plan and points to where progress is kept current (the live status and the book's qualification page, which records where today's build differs from the plan). A check refuses any commit that puts a progress narrative back into it. The book says the same.

## 2026-09-28 — Submitted evidence must state its true size (`SIGNOFF-REPAIR.11.41`)

`REASONBRAID-REPAIR-0550`.

- 🔴 **Before:** evidence submitted to the server could claim any file size, although the guide says the recorded size is the size of the stored file; and re-submitting the same file with the right size could not correct it.
- ✅ **Now:** a submission whose stated size is not its real size is refused, naming both numbers.

## 2026-09-28 — Another batch of old review notes checked, and two small record errors found (`SIGNOFF-REPAIR.11.9.1.3.5`)

`REASONBRAID-DOC-0193`.

- 🔍 **Checked:** 17 points from four review notes; most were already fixed, several by the evidence repairs of the last two days. Two live problems: submitted evidence can claim any file size (the guide says it is the stored size), and when a participant changes its answer to a recruitment call, the record keeps the time of its first answer. Both block the release and have their own tasks.

## 2026-09-28 — Invitations check who is invited and for how long (`SIGNOFF-REPAIR.11.39`)

`REASONBRAID-REPAIR-0549`.

- 🔴 **Before:** an invitation to a discussion accepted any well-formed participant ID, including another organisation's or one that does not exist (who could never join), and any expiry time: a huge one crashed the request, and a negative one created an invitation that had already expired.
- ✅ **Now:** only a participant of the discussion's own organisation can be invited, and the expiry must be between one second and a year. Both refusals say what was wrong.

## 2026-09-26 — A batch of old review notes checked against today's code (`SIGNOFF-REPAIR.11.9.1.3.4`)

`REASONBRAID-DOC-0191`.

- 🔍 **Checked:** 23 points from four old review notes. Most were already fixed. Two real issues surfaced: the check that every code change has a task misses deleted files, database migrations, scripts and git hooks (a check that can wrongly pass, so it blocks the release), and inviting a participant accepts a nonsensical expiry time or a participant from another organisation (who still cannot join). Each has its own task now.

## 2026-09-26 — The voting guide's "not built yet" list is true to the code (`SIGNOFF-REPAIR.8.1.1.6`)

`DOC-0190`.

- ✅ **Checked:** four voting refinements (stepping aside, replacing a voter, tracking which model version voted, changing a vote) are not built, and the guide says so and describes what happens instead. Each of those descriptions was checked against the code and holds; nothing needed fixing. The four are recorded as future work with a named trigger.

## 2026-09-26 — Two voting rules stay switched off until they are designed (`SIGNOFF-REPAIR.8.1.1.4`)

`REASONBRAID-REPAIR-0548`.

- ✅ **Decided:** "weighted by role" and "committee" approval stay refused when a discussion is created, as the guide already says, because neither has a design yet (how weights are written, who the committee is). The refusal now points at the task that will design them, which starts when the roadmap schedules them or an organisation asks for one.

## 2026-09-26 — The list of what still blocks the release is now counted by a tool, and a claim of mine was wrong (`SIGNOFF-REPAIR.12.2`)

`REASONBRAID-REPAIR-0547`.

- 🔴 **Correction:** the entry below this one said no documentation-honesty problems remained open. That was wrong: seven do. I had counted by hand from one kind of status line, and those seven record their state another way.
- ✅ **Now:** a tool counts every open task the way the release rule needs (60 open, 13 of them blocking), and every commit is refused if an open task has no severity. Four unclassified tasks were classified on the triggers they already named.

## 2026-09-26 — The agent-to-agent module now records what it loses (`SIGNOFF-REPAIR.6.3.1`)

`REASONBRAID-REPAIR-0546`.

- 🔴 **Before:** the agent-to-agent (A2A) module recorded "nothing was lost in translation" while its description said everything is, two of its tests passed on that contradiction, and its replies dropped the other side's task number.
- ✅ **Now:** every translation records all five kinds of loss, the tests check each one, and replies carry the task number. No problems of the data-loss, cross-organisation or false-documentation kinds remain open; what is left is checks and CI work.

## 2026-09-26 — What is left of the agent-to-agent module, measured (`SIGNOFF-REPAIR.6.3`)

`REASONBRAID-DOC-0187`.

- 🔍 **Found:** nothing in the product uses the agent-to-agent (A2A) module yet, and the qualification page already says it only converts message formats. Inside the module, it records "nothing was lost in translation" while its own description says everything is, a test passes on that contradiction, and replies drop the external task number.
- 📋 **Next:** fix the record, the test and the replies. Connecting real outside agents waits until the product first accepts their messages.

## 2026-09-26 — Re-collecting evidence now counts as fresh again, per organisation (`SIGNOFF-REPAIR.7.4.9`)

`REASONBRAID-REPAIR-0545`.

- 🔴 **Before:** the guide said collecting the same evidence again renews its "fresh until" date, but nothing was renewed, so evidence stayed on the "needs re-collecting" list. And because two organisations citing the same document share one record, the first one to collect it decided the other's date.
- ✅ **Now:** each organisation has its own date for the evidence it cites, re-collecting renews it, and no organisation's choice changes another's. Existing records kept their dates when the database was upgraded.

## 2026-09-26 — The tool recovers from being killed at any moment of its own saves (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.3`)

`REASONBRAID-REPAIR-0544`.

- ✅ **Checked:** the tool was killed outright at seven exact moments between its own saves, including half-way through writing its file. Every time, running the same command again finished the job correctly: the same enrollment and no duplicate. Nothing needed fixing.
- ✅ **Closed:** this finishes the enrollment-recovery work and five parent tasks with it. The only kind of blocking issue that could lose or corrupt data now has no open items left.

## 2026-09-26 — A killed tool's leftover helper no longer gets a misleading error (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.2`)

`REASONBRAID-REPAIR-0543`.

- ✅ **Checked:** if a program using the tool is killed while a process it started still holds the tool's lock, other runs are refused at once, nothing is damaged, and everything works again once that process ends, including a pending enrollment.
- 🔴 **Fixed:** the refusal said to wait for "another writer" to finish, but in this case there is no writer left to finish. It now names the real holder and says what to do; the guide explains how to find and end it safely.

## 2026-09-26 — Enrollment recovery survives a server restart (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.1`)

`REASONBRAID-REPAIR-0542`.

- ✅ **Checked:** if the server restarts after an enrollment whose answer was lost, retrying fails while the server is down (keeping its key), then returns the original person and organisation once it is back, with no duplicate. Nothing needed fixing.
- 📝 **Corrected:** the guide said write failures were untested; they are tested at every step of a save. It now lists exactly what is and is not tested.

## 2026-09-26 — What is left of testing the tool's recovery under interruption, measured (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.3`)

`REASONBRAID-DOC-0186`.

- 🔍 **Found:** six of the nine situations this task names are already tested. Three are not: the server restarting between a lost answer and the retry, the tool being killed while a child process still holds its lock, and a kill at the moments between the tool's own saves.
- 📋 **Next:** one sub-task each, in that order.

## 2026-09-26 — The command-line guide describes the recovery the tool has (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4.2`)

`REASONBRAID-REPAIR-0541`.

- 🔴 **Before:** the guide said the tool could not recover a lost enrollment ("not implemented yet"), which it has done since an earlier repair; another chapter said the same, and said an enrolled person gets nine admin rights where the code grants fourteen.
- ✅ **Now:** the chapters describe what the tool does, with the output and refusals it actually prints, and a test checks every example against the code that reads the real files. This finishes the request-recovery task; its testing under interruption (a killed process, a restarted server) is next.

## 2026-09-26 — The command-line tool checks the server's reply before saving it (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4.1`)

`REASONBRAID-REPAIR-0540`.

- 🔴 **Before:** when enrolling someone into an existing organisation or creating a thread, the tool saved what the server answered without checking it. A reply naming a different organisation was saved as the person's organisation, and a reply missing an ID produced an error blaming the tool's own files.
- ✅ **Now:** a reply that does not answer the request is refused as the server's error and nothing is saved. Checked against a real server, and by deliberately breaking the check 14 ways (every way that compiles was caught).

## 2026-09-26 — What is left of the command-line tool's enrollment recovery, measured (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4`)

`REASONBRAID-DOC-0185`.

- 🔍 **Found:** the task list expected old recovery code to remove, and there is none. What is left: the command-line guide still says the tool cannot recover a lost enrollment, which it has done for weeks; ordinary enrollment and thread creation save the server's reply without checking it against the request.
- 📋 **Next:** the reply check first, then the guide. A smaller display issue (a missing list printed as "0") is deferred, with its trigger named in the qualification chapter.

## 2026-09-26 — Every malformed request now gets a reason code (`SIGNOFF-REPAIR.11.36`)

`REASONBRAID-REPAIR-0539`.

- 🔴 **Before:** on 52 of the server's routes, a request whose body was not valid for the route got back a plain sentence with no reason code, although the error reference promises every refusal a code a program can act on.
- ✅ **Now:** every such refusal carries the code `invalid_command` and a message naming the problem field, on both the main API and the node channel. The status numbers stay as they were: 422 means the body has the wrong shape, 400 that it is not JSON at all.

## 2026-09-26 — Tests no longer leave empty folders behind, and the scripts review is complete (`SIGNOFF-REPAIR.11.3.6`)

`REASONBRAID-REPAIR-0538`.

- 🔴 **Before:** every successful run of the backup test left an empty folder behind (46 had piled up).
- ✅ **Now:** a successful run cleans up after itself and the test checks that it did; a failed run keeps its folder for inspection. The 46 empty folders are gone. This completes the review of the operational scripts (`.11.3`): backup, restore, development environment, demonstration and load test.

## 2026-09-26 — The demonstration's "this did not happen" checks can no longer pass by accident (`SIGNOFF-REPAIR.11.3.7`)

`REASONBRAID-REPAIR-0537`.

- 🔴 **Before:** three of the demonstration's checks that something did NOT happen would also pass if the tool doing the checking failed, and the responses it keeps as evidence were kept without noticing when a request had failed.
- ✅ **Now:** each of those checks first requires the tool to have worked, a failed request in the evidence is reported as a failure, and the check that the restarted server accepts a node requires a genuine acceptance.

## 2026-09-26 — The load test measures exactly what it was asked to (`SIGNOFF-REPAIR.11.3.4`)

`REASONBRAID-REPAIR-0536`.

- 🔴 **Before:** the load test could run more requests than asked (10 became 16), reported success when asked to run none, could hang forever on one stuck request, and mixed failed requests into its speed figures, so fast failures made the system look faster.
- ✅ **Now:** it runs exactly the number asked (or refuses), gives up on a request after a set time, and reports speed only over requests that succeeded, with failures listed beside them. The speed figures published on 2026-09-08 were not affected.

## 2026-09-26 — The development environment checks its own server and cleans up honestly (`SIGNOFF-REPAIR.11.3.3`)

`REASONBRAID-REPAIR-0535`.

- 🔴 **Before:** if another copy of the development environment was already running, a self-check reported success by talking to the other copy; the cleanup deleted the database folder even when the database had not stopped, and said all was well; and it could not be started from outside the project folder.
- ✅ **Now:** it checks that it is talking to its own server, deletes the database folder only once the database has stopped (and says so plainly if it cannot), and works from any folder.
- 🔎 **Found and tracked:** some of the demonstration's "this did not happen" checks would pass even if the tool running them failed (`.11.3.7`).

## 2026-09-26 — The demonstration checks it is talking to its own server, and its two-host mode works (`SIGNOFF-REPAIR.11.3.5`)

`REASONBRAID-REPAIR-0534`.

- 🔴 **Before:** if another program already used the demonstration's port, the demonstration carried on talking to it without noticing; it copied the database address, user included, into the evidence it produces for sharing; and its documented two-host mode could never have worked (paths were quoted in a way that broke them, the node program was looked for in the wrong folder, and a check looked at the wrong machine).
- ✅ **Now:** the demonstration stops at once if its own server did not start, the evidence shows the address without the user, and the two-host mode passes every check in a same-machine rehearsal (not yet between two real machines).

## 2026-09-26 — A backup is never half-written and never readable by others (`SIGNOFF-REPAIR.11.3.1`)

`REASONBRAID-REPAIR-0533`.

- 🔴 **Before:** an interrupted backup left a partial file under the name of a real one; the backup, a plaintext copy of the whole database, was readable by other users; and the database password was visible on the backup tool's command line.
- ✅ **Now:** a backup appears under its name only once it is complete and never replaces another, only its owner can read it, and the password is passed privately.

## 2026-09-26 — The restore test can no longer overwrite the live database (`SIGNOFF-REPAIR.11.3.2`)

`REASONBRAID-REPAIR-0532`.

- 🔴 **Before:** the restore test wiped and replaced whatever database it was pointed at, including the live one, and passed the database password on its command line, where other users of the machine could read it.
- ✅ **Now:** it refuses the live database by name and any database that already holds data, before touching anything, and it hands the connection details to the database tools privately rather than on the command line.

## 2026-09-26 — The operational scripts reviewed: six problems to fix (`SIGNOFF-REPAIR.11.3`)

`REASONBRAID-DOC-0183`.

- 🔎 **Found:** the restore script will wipe whatever database it is pointed at, the live one included; the database password is visible to other users on the machine while the backup, restore, load and demo scripts run, and the demo copies it into its shareable evidence; a backup that is interrupted leaves a partial file that looks complete; the development and load scripts can report success while talking to a different program on the same port; the load test runs more requests than asked and mixes failures into its speed figures; and one test leaves an empty folder behind on every run (34 so far).
- ✅ **Next:** each script gets its own fix, the restore script first.

## 2026-09-26 — The review page no longer lists problems that were already fixed (`SIGNOFF-REPAIR.11.37`)

`REASONBRAID-REPAIR-0531`.

- 🔴 **Before:** the book's review page, where a reader looks for what is still wrong, listed 24 problems whose fixes had already landed, some of them weeks earlier, and in two places contradicted its own summary table.
- ✅ **Now:** every one of the 24 was checked against the code. 21 now say what was fixed and how things work today, one says it was never a problem, one explains which half was fixed and which was a deliberate decision, and one small remaining gap got its own tracked item. An automatic check now refuses to let the page keep an open problem once all its fixes are done.

## 2026-09-26 — Deployment records no longer blame database failures on the caller (`SIGNOFF-REPAIR.9.3.3.6`)

`REASONBRAID-REPAIR-0530`.

- 🔴 **Before:** when the database failed while registering a target, assigning a policy, or recording drift, a correction or an outcome, the answer said the record "does not exist", the authority "is not active", or the record "already exists". Someone could re-create or abandon a request that was fine. A badly written expiry date was reported as missing.
- ✅ **Now:** a database failure is reported as the server's problem; "already exists" means exactly that; a badly written date is named as such. The deployment review (`.9.3.3`) is closed.

## 2026-09-26 — A drift record compares against what was actually assigned (`SIGNOFF-REPAIR.9.3.3.5`)

`REASONBRAID-REPAIR-0529`.

- 🔴 **Before:** a drift record (the note that a target is not running what was published) stored whatever "should be running" value the person recording it typed, so it could disagree with the assignment it was about.
- ✅ **Now:** that value must be the assignment's own, or the record is refused with a message naming it. What the target was seen running is still the observer's report.

## 2026-09-26 — Only a target's own authority can decide what it runs (`SIGNOFF-REPAIR.9.3.3.7`)

`REASONBRAID-REPAIR-0528`.

- 🔴 **Before:** assigning a published policy to a target only checked that the policy belonged to the person assigning it. Targets are shared across the whole site, so one organization could set what another organization's target should run.
- ✅ **Now:** only whoever holds the target's own authority can assign to it; anyone else is refused as unauthorized.
- 🔎 **Found and fixed:** the review page still listed a problem with policy corrections that was fixed weeks ago. It is corrected, and 10 more entries on that page that may be similarly out of date are tracked (`.11.37`).

## 2026-09-26 — The book no longer implies deployments roll out in stages (`SIGNOFF-REPAIR.9.3.3.4`)

`REASONBRAID-DOC-0182`.

- 🔴 **Before:** the book said a publication is assigned to a target in a "canary wave", which reads as a staged rollout where a failing first group stops the rest. Nothing does that: the wave number is only stored, and the system does not carry out deployments at all yet.
- ✅ **Now:** the book says the wave is a label you choose to group targets, and that nothing holds a later wave back. Rollout ordering is tracked for when the system first carries out a deployment itself.
- 🔎 **Found and tracked:** assigning a publication to a target checks no authority over that target (`.9.3.3.7`, next).

## 2026-09-26 — A target's reports are kept, not overwritten (`SIGNOFF-REPAIR.9.3.3.3`)

`REASONBRAID-REPAIR-0527`.

- 🔴 **Before:** each time a target reported which policy content it was running, the new report replaced the old one, so what it said before, and who said it, was lost.
- ✅ **Now:** every report is kept as its own record that cannot be edited afterwards, the target's current state is always its latest report, and the full history can be read in order. Reports that arrived before this change had already been lost.

## 2026-09-25 — Only the principal a target names can report what it runs (`SIGNOFF-REPAIR.9.3.3.2`)

`REASONBRAID-REPAIR-0526`.

- 🔴 **Before:** a receipt, the report of which policy content a target is actually running, could be filed by anyone in the owning organization, including the operator who had just said what it *should* run. The comparison that detects a target running the wrong thing was only as honest as whoever posted last.
- ✅ **Now:** a target names one reporter when it is registered (a person or an agent role), and only that principal can file its receipts; anyone else is refused with a message saying so. A target registered before this change takes no receipts until it is given a reporter, which is not possible yet and is tracked for when it is needed.

The entries before those above were rotated into reachable Git history at the
**sixty-third rotation** (`SIGNOFF-REPAIR.11.4.1.6`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show 85f63613ecf2a785241311abf82d947eb096dc6b:CHANGELOG.md
```

That snapshot is 94948 bytes and 1014 lines, and contains 146 dated
entries; its Git blob is `d2037db461f573cfc1dcd3b6bdcf3f9e9c3d1be7` and its SHA-256 is
`c52dcc0271ea1a690ec5ed2c1b04d12887992c4f1141cf76172f9fb00e18f5cd`. It carries the sixty-second rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **10 record(s) rotated out, 137 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
