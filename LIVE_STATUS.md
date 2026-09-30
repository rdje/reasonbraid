# LIVE_STATUS.md — authoritative live progress tracker

Rows use only **Done · Mostly Done · In Progress · Not Started**. This is a current
snapshot. Historical implementation and verification records live in the phase
task-trees and git; the pre-review snapshot is `9c2d2ba:LIVE_STATUS.md`.

## Current status

This table states only what holds until the corrective review closes, so it names no task-tree
leaf (`PLAN-STATES-TARGETS` refuses one): a restated leaf goes false as soon as the leaf moves.
The moving parts are derived. **Open work**, by bug-bar class: `python3 -B scripts/census_open_leaves.py`.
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
| Phase 2 — identity, delivery and recovery | Mostly Done | Historical machinery retained in `PHASE-2`; the corrective review re-examines revocation, fencing, budget and recovery. |
| Phase 3 — directory and recruitment | Mostly Done | Historical machinery retained in `PHASE-3`; the corrective review re-examines tenant visibility, recruitment and automatic initiation. |
| Phase 4 — resources and evidence | Mostly Done | Historical G4 record retained in `PHASE-4`; the corrective review re-examines acquisition isolation, evidence integrity and retention. |
| Phase 5 — deliberation and evaluation | Mostly Done | Historical G5 subtraction gate withdrew the quality-lift claim; the corrective review re-examines workflow and evaluation. |
| Phase 6 — governance | Mostly Done | Historical G3 machinery exit retained; binding use remains gated; the corrective review re-examines policy, publication and deployment. |
| Phase 7 — Internet qualification | Mostly Done | Hardening machinery exists; G6/G7 Internet exposure remains NOT MET. The director greenlit Internet exposure over HTTPS with OAuth on 2026-09-25, security first; owner-only first (the director and their own agents), gated by our own evidence; opening to anyone else still needs an independent threat-model review and penetration test (`docs/runbooks/external-security-review.md`). External threat-model, injection and penetration-test evidence remain required. |
| Phase 8 — federation and interoperability | In Progress | Work is handed to a node only over an open route from the site's home region to the region its host is placed in. A tenant can be exported as a signed bundle and verified offline; importing one is not built yet. Store-and-forward, exit export/import and the G8 gate remain, and are the current work: the engine comes before clients and chat (`docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`). |
| Phase 9 — stable release | Not Started | G9 requires sustained operational evidence and the outstanding release decisions. |
| Corrective review | Complete | Ended 2026-09-29 at its bug bar (`REASONBRAID-DOC-0162`): every leaf in a blocking class (cross-tenant; integrity of state, money, evidence or publication; a false claim; a gate that lies) closed with reproducible evidence, every deferred leaf with a readable trigger and a limit the qualification review states, the qualification review reconciled with measured behaviour, and the full CI checkpoint green on a pushed commit. Deferred items keep their owners and triggers. |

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

The entries before those above were rotated into reachable Git history at the
**twenty-first rotation** (`SIGNOFF-REPAIR.11.4.1.6`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show 1a90d889102e7727c75e40f7510be9c396d5034a:LIVE_STATUS.md
```

That snapshot is 54033 bytes and 568 lines, and contains 74 dated
entries; its Git blob is `929c199d16de36c17d0bfbd554fd61162678f761` and its SHA-256 is
`ff55892b84143166073fae31aa4a158d02bdf9630b2fc4d4bb78da394484809d`. It carries the twentieth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **13 record(s) rotated out, 62 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
