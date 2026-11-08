# Recent changes and documentation

## In short

Recent implementation changes, their actual checks and their remaining
limits appear here directly from the work records. Extended explanation
may follow in a named documentation task; existing behavior descriptions
must already be accurate. Product qualification is reported separately in
[Roadmap and progress](roadmap.md) and the
[qualification review](qualification-review.md).

<!-- derived by scripts/build_change_views.py; edit the owning task leaf -->

Twenty recent dated records and every pending documentation record are
shown. Earlier records remain in their named task trees and Git history.

## 2026-11-08 — Receive actual broker readiness before fixture EOF

`REASONBRAID-REPAIR-1278` · `PEER-COLLAB.4.4.13.3.3.4.3.2.1` · source: `docs/tasks/PEER-COLLAB.md`

the original bridge custody control receives and checks the complete bounded protocol2 readiness frame, including original scope, before deliberately closing its parent socket. This exercises EOF without discarding unread reply bytes. Original noninheritability/before-and-after-cleanup/open-bridge assertions, joined watcher and raw native failure reporting remain intact. Product sources, lifetime, retry and reset handling are unchanged.

**Limits:** native macOS queue diagnosis and eight affected controls pass. Actual Linux reset is observed in published8695f5b8; the repaired Linux path and full PG/demo collection still require clean checkpoint/new publication under 16.3.3.3.1–2 and acceptance13.3.3.4.3.2.2. No local success substitutes for them. Four separate historical unknown causes remain open/P1; no activation/release.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — exact Rust42430480585 for8695f5b8 has only the pg-tests job red: Python Ran1201/FAILED(failures=1,skipped=7). Original bridge test raises RawReadFailure status3/completeTrue with actual ordered record builtins.ConnectionResetError104, Connection reset by peer. Bash -e stops before PG/demo; mailbox/console evidence globs have no files, not successes. Full job/workflow/API evidence is retained unchanged in target/publication_2026-11-08/qualified-ofbcnht8/.
- [x] **ROOT CAUSE (WHY + WHERE)** — native queue_probe.py wraps socket.close with non-consuming MSG_PEEK|MSG_DONTWAIT and records readiness frames. On the unchanged original fixture it exits1: the unittest itself passes on macOS, but the parent closes with74 unread bytes, framing70-byte protocol2 guest_broker_ready/original-scope. _announce sends this frame; the fixture previously never read it before close. Official Linux7.0 unix_release_sock checks the closing receive queue and sets peer ECONNRESET for queued data: https://github.com/torvalds/linux/blob/v7.0/net/unix/af_unix.c#L669. This separates native fixture misuse from a raw-reader suppression proposal. It is not a local Linux kernel reproduction; the exact runner reset is the remote observation, and its repaired result remains separately owned.
- [x] **FIX / ADDRESSED (verified)** — reuse existing exact-read test helper, finite two-second parent receive timeout, positive MAX_FRAME_BYTES extent and exact protocol/kind/original scope assertions before parent.close. Same queue observer changes native exit1/unread74 to exit0/unread[] and READINESS-DRAIN: OK. queue-red.log and queue-green.log retain both outputs. An initial local edit used the parsed offer's nested key on the wire dict; it raises KeyError('guest'), is corrected to original top-level scope_id, and the completed native checks pass. No product error is reclassified as EOF.
- [x] **NO REGRESSION** — PYTHONPATH=scripts/tests through project_env, scripts/run_python_tests.py test_harness_guest_source_bridge test_harness_guest_source_broker_worker -v exits0: Ran8tests in1.827s, OK. Actual socket/child/alias/thread/earliest-clock/cleanup assertions pass; no VM/provider or Linux qualification. Retained bridge-repair/focused.log.
- [x] **REMOTE EVIDENCE CONSUMED** — all seven exact8695f5b8 jobs and full three workflow logs reviewed. Doctrines42430480676 and supply-chain42430480659 success; Rust check/book/rollback success, pg-tests failure above. Rust check's 131 native summaries total1952passed/0failed/14ignored, not a PG pass. Pinned linux64 browser archive/download/version/test children all reaped0, payload retired. All three remote artifact ZIPs pass CRC: browser setup2entries, complete documentation2824entries with index.html/api/index.html/api/.lock, rollback1receipt. Actual receipt binds previous7e64a44f/current8695f5b8, restore/server/node all required exits0/heldtrue/worktree_cleanup_exit0. Node fixture's expected post-journal connection-refused exit1 is retained as data, not a live Node enrollment claim. No Node20-deprecation text in full logs; no separate annotation-census claim. consumed-remote-review.json and artifact-review.json retain exact metadata/hashes/native receipt contents.
- [x] **LOCKSTEP** — CI/book/live qualification now records actual remote red scope and separately successful rollback/artifact evidence. Correct the old diagnostic-only paragraph without changing historical source records. Tree/index/pointer select clean checkpoint resource admission, then actual repaired Linux/PG/demo measurement before feature work. Derive book review; normal hooks/commit, then empty brief and clean-tree check.

## 2026-11-08 — Publish the qualified source and preserve exact remote CI ownership

`REASONBRAID-REPAIR-1277` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3.3.2` · source: `docs/tasks/PEER-COLLAB.md`

normal main-only push publishes8695f5b8 at00:36:01Z and actual remote HEAD agrees. Normal pre-push dependency gate passes. Preserve exact full-tested source4d825676 plus reviewed Markdown/leading-comment-only handoff delta, refreshed linked documentation, actual transport/auth outcomes and remote run IDs. Commit this completed publication before the longer CI consumption.

**Limits:** new remote Rust/doctrine outcomes are not yet consumed; an initial supply-chain success is not a whole-CI pass. This receipt commit is a later local documentary handoff, not itself the pushed revision. No force, tags, submodule publication, local-CI waiver, runtime activation, release or original causal closure. Book search-size P2 owner38.6 remains open.

**Documentation:** current

- [x] **QUALIFIED SOURCE / FINAL ARTIFACT** — full clean4d825676 all eight actual exits0 is consumed under16.3.2.2.2.2.2. Final-scope.json enumerates the exact later paths: Markdown plus only the reviewed leading pre-push comments; executable command lines/shebang/mode identical. Final make docs refresh on clean8695f5b8 completes0 at00:26:37Z; linked book/API reference checks pass. Existing search-size warning remains scoped under38.6. Native main ancestry from7e64a44f is verified; normal hooks are.githooks, no bypass.
- [x] **AUTHENTICATION / ATTRIBUTABLE REPAIR** — first push exits128 before upload with no username supplied; remote stays7e64a44f. Generic OS helper and isolated XDG config did not expose the existing GitHub-specific gh login. Native credential interface reports username/password present without printing them; native gh status0. Controlled project-default gh status1 changes to0 by restoring only the native GH_CONFIG_DIR as an existing read-only auth input. Cache/temp/Cargo/Git writable stores remain repository-local; get-only helper forwards no store/erase. No new credential or shared config write is requested. Auth-context-probe.json retains the separating observations; the reusable bounded exception is docs/decisions/2026-11-08_native-github-auth-is-read-only-input.md.
- [x] **ACTUAL PUBLICATION** — push-retry-receipt.json records exit0, started00:35:50.556403Z/ended00:36:01.196912Z, normal pre-push advisories/bans/ licenses/sources all OK. remote-after-retry.txt confirms exact 8695f5b8f669e9654e69972eb559d91bb82875d8. Remote moves from7e64a44f; no force, automatic tags or submodule push. First failed transport/receipt remains unchanged. All custody is target/publication_2026-11-08/qualified-ofbcnht8/.
- [x] **REMOTE OWNERSHIP / LOCKSTEP** — actual first Actions API capture for exact8695f5b8 finds supply-chain42430480659 completed/success, Rust42430480585 and doctrines42430480676 in_progress. These are initial observations, not a current overall verdict. Child3 owns all final workflow/job/artifact/rollback results and any actual repairs before feature work. Pointer/frontier/index, live qualification and book/CI distinguish local, pushed and later handoff revisions. Normal commit/brief0/clean before continuing remote monitoring.

## 2026-11-08 — Finish the remaining C1 hook commentary and historical correction links

`REASONBRAID-REPAIR-1276` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3.3.1` · source: `docs/tasks/PEER-COLLAB.md`

final pre-push review finds a surviving CI-never-run/C1 premise in the hook and an unqualified historical index summary. Remove the live false premise; annotate the preserved September15 review with the existing September17 correction and link that withdrawal in its index row.

**Limits:** only hook commentary and Markdown change. This reviewed hook's executable lines/shebang/mode stay unchanged; no supply-chain rule, command, threshold, test or dependency changes. Complete local qualification remains exactly4d825676, with the later documentary/comment-only delta distinguished. Current remote evidence, historical causal owners and activation limits stay separate. No network-dependent doctrine guard is added against the earlier adjudication; current qualification remains canonical in COMMIT/book records.

**Documentation:** current

- [x] **ROOT CAUSE / SCOPED CENSUS** — git grep over authored hooks/scripts/root/ book/decision prose finds the pre-push affirmative copy. The canonical 2026-09-17_remote-ci-has-run-and-is-green decision already proves C1 was false and attributes the local findings to the unpushed gap. September15's primary wording/index had no correction cross-reference. Remaining corpus matches are withdrawn quotations, dated other findings, generated review or unrelated never-execute policies; historical task/knowledge/generated-map populations are explicitly outside this live-source pattern census. Exact scoped output is target/publication_2026-11-08/qualified-ofbcnht8/c1-review/scoped-census.txt.
- [x] **ADDRESSED / VERIFIED** — no live hook claim of absent remote execution remains. The original local advisory rationale stays, now tied to its then-unpushed range. Existing historical review wording is not rewritten; a2026-11-08 correction cross-reference and index link identify the withdrawn premise/causal conclusion and retain actual local findings. No new remote count or whole-remote-green claim is inferred.
- [x] **NO REGRESSION** — bash -n .githooks/pre-push exits0, git diff --check exits0. Direct comparison against full-tested4d825676 reports identical nonblank noncomment command lines, digest 003b24562bc130cb460eaa5d8c92d70dae09ea2bb673e5b680b912639aa83311. The diff is confined to the leading comment block; shebang and mode remain unchanged. identity.json retains actual proof; normal mandatory hooks stay on.
- [x] **LOCKSTEP / NEXT** — book/CI qualification explicitly distinguishes the final hook-commentary delta from tested4d825676; no executable change is hidden behind a filename-only documentation check. Child2 owns the actual normal push/remote-head receipt, child3 exact remote CI. Pointer/frontier/index advance accordingly. Generated book review, normal commit and brief0/clean state precede final artifact refresh and publication; no force or gate skip.

## 2026-11-08 — Complete the clean local checkpoint and consume every actual result

`REASONBRAID-REPAIR-1275` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3.2.2.2.2.2` · source: `docs/tasks/PEER-COLLAB.md`

all eight unchanged checkpoint commands pass on clean4d825676, with one Cargo worker/test thread, no skip/resume/dirty override. Consume original receipts/full logs and actual native custody. Release the resource window at23:52:37Z November7; due safe cleanup16.8 then publication16.3.3.

**Limits:** local evidence for exactly4d825676. Later handoff records change only documentation; distinguish that delta at publication. No current remote pass, release, activation or historical-cause closure. Four P1 causal owners retain affected experimental runtime production gates. The existing P2 search-index growth owner PEER-COLLAB.4.3.2.2.2.3.38.6 remains pending; renderer size warning is not a measured latency/failure or a new issue class.

**Documentation:** current

- [x] **ACTUAL CLEAN EXECUTION** — target/checkpoint/20261107T232459Z-4d825676-m7nbqqr3 records clean revision4d82567663dc45dbed3ed314ba7edc2fb71076d9, skipped=[], result=passed, started23:24:59Z/ended23:52:37Z. Eight native receipts all rc0: build0.9s;check496.1s;Python245.6s;PG/demo623.2s;gate247.5s;deny1.3s; secret-scan8.1s;book34.8s. Full logs read/classified, not a trailing-shell status or stitched/resumed substitute. Scope/admission/guard/process records are retained at target/checkpoint-publication_2026-11-08/cycle-9eachj6g/.
- [x] **TESTS / GATES** — Rust131 native summaries total1961passed/0failed/ 113ignored; format and strict all-target/all-feature Clippy pass. Python Ran1201 in244.951s/OK,133 structured native records parse, no unexpected failure/error traceback. PG60 summaries total864passed/0failed/0ignored; all four selected mailbox native controls qualified=True;39 structured native PG witness records parse; all34 demo acceptance checks PASS. Full26 doctrines green, instrument bank122s. Deny reports advisories/bans/licenses/sources OK; gitleaks scans1887 commits and reports no leaks. Complete linked book/API builds and reference-target checks pass; existing search warning12017982bytes remains owned under38.6, with no latency or broader qualification inferred.
- [x] **NATIVE CUSTODY / RESOURCES** — guard reason completed, child64896 exits0, no cooperative stop needed. Both browser receipts mac-arm64-y__ye6uq and mac-arm64-8mgqokjv complete; download/version/command children reaped0 and payload_retired true. Successful PG workspace run-1av0qdvh is absent. Native check_no_background_jobs.sh exits0/handoffOK. Guard1623 samples range 66.56080881754558–83.88220469156902% use. All327 executable-only process observations succeed, sampled root64896 agrees with held child. RSS/parent links do not establish physical-memory source attribution or hard tree containment. consumed-review.json/native-handoff.txt retain actual review.
- [x] **LOCKSTEP / NEXT** — completed retry ancestors close with the verified actual child. MEMORY/frontier/index, current qualification/CI and book now report this complete local pass and remaining remote/production limits. Commit this verified unit before due cleanup or any longer publication job; normal hooks, empty/untracked brief and clean state remain required.

## 2026-11-08 — Accept the new quiet window and prepare the owned complete retry

`REASONBRAID-REPAIR-1274` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3.2.2.2.2.1` · source: `docs/tasks/PEER-COLLAB.md`

accept the director's try-again response as confirmation of the requested60-minute window,23:17Z November7–00:17Z November8. Recover clean main0bdafec2/ahead74 and current headroom; no prior owned job remains.

**Limits:** preparation only, no current complete checkpoint or source push. Four historical causes retain P1 production-qualification owners. Release the window when the memory-intensive run ends; request extension before expiry if needed. No claim about which other sessions were paused.

**Documentation:** current

- [x] **ACTUAL STARTUP** — README read in full, committed pointer/leaf and checkpoint/guard/CI/book contracts reviewed. Native memory readings are 70.46985626220703,70.62123616536458,71.52392069498698% used, with 7.0872344970703125,7.0509033203125,6.834259033203125GiB available; pressure1 throughout. Native check_no_background_jobs.sh exits0/handoffOK, seven inherited-cwd/zero-handle session advisories only. Hooks path is.githooks; brief0/untracked and clean revision are rechecked after preparation commit.
- [x] **POLICIES / PLAN** — authorized read-only donor comparison finds README normative bodies identical after removing local adoption notes; claim policy byte-identical (source SHA2569f99df25209c43afb74d77e348dd2d0cdb68ce96cf17a4f272ede8328f6046bd). Containment guide retains adopted SHA2568f77fa39c9bcb9cfc43166259a627a6ced64682030088400b727dccc5d674a53. No donor write or adoption change. Run all run_checkpoint.STEPS via project_env, CARGO_BUILD_JOBS=1/RUST_TEST_THREADS=1; fresh target/checkpoint-publication_2026-11-08/ cycle-* stores exact clean scope/authority/window/admission observations, RAM guard/events/receipts and bounded executable-only native memory snapshots. Immediately require three <=80%/>=6GiB readings; expected additional peak3GiB. Existing rising90 trend/cooperative stop stays unchanged; no skip/resume/dirty allowance or earlier-pass substitution. Own any actual failure before retry.
- [x] **LOCKSTEP / DUE MAINTENANCE** — actual retry child2 owns all receipts/logs, native child/browser/PG custody and result commit. Last artifact cleanup is over24h;16.8 owns safe public cleanup after memory-intensive work and before publication/handoff. No deletion is prequalified. Pointer/frontier/index and building/blocker book carry the confirmed window, normal generated review and preparation commit. Engineering owns technical decisions and all diagnostics.

## 2026-11-08 — Complete the due safe artifact review and retain protected material

`REASONBRAID-CLEANUP-0012` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.8` · source: `docs/tasks/PEER-COLLAB.md`

run the unchanged tracked read-only daily-review producer with only its output-directory binding configured to a fresh exclusive repository-local namespace. Current public censuses/listings complete; no disposal is qualified, so all material stays. Overwrite the latest cleanup date and advance to16.3.3.

**Limits:** zero paths/bytes removed. Name listings do not establish obsolescence or payload integrity. Protected, reduced, ambiguous, cited and current compiler data remain. No cargo clean, manual PG retirement, other-repository write or executable-source change. The complete clean4d825676 checkpoint remains the local source qualification; this handoff delta is documentation only.

**Documentation:** current

- [x] **CURRENT PUBLIC CENSUSES** — fresh capture is target/cleanup_2026-11-08/review-a3a0u5b6/capture. Native process visibility probe succeeds. census_pg_test_clusters.py exits0/21.06s, retirable0/kept386; no stray within its declared depth-two target/worktree bases. Public browser/ console census exits0/0.08s:22+18 fixtures,2199124 retained bytes,0 reproducible payload and0 reducible fixtures. All guard refusals/kept evidence are retained.
- [x] **REQUIRED ROOTS / ENUMERATION** — real same-volume checks cover target/release, target/debug/incremental, target/debug/deps and current target/cargo-build/debug/incremental/deps; target/cargo-build/release is explicitly absent. NUL-delimited rg listings exit0:2235 cache bin records and 2610 root/target-level records (2609log/1bin). Independent lexical distinct counts agree with both enumerations. All four native receipts are0 with empty stderr; byte lengths/SHA256 and listing termination rechecked against outputs. No inference of safe deletion is made from these names alone.
- [x] **REPRODUCIBILITY / SAFETY** — source driver docs/tasks/artifacts/peer-collab/cleanup_2026_11_06/review.py is unchanged; import it under project_env, configure only OUT below a fresh guarded parent, then invoke its existing read-only main. Current revision96c93890, source hash and exact output are retained in scope.json. No retirement flag or deletion command is invoked. README recipe and raw native receipts preserve rerun path.
- [x] **LOCKSTEP** — docs/ARTIFACT_CLEANUP.md contains only the latest dated entry,2026-11-08T00:03:51Z, with zero removed. Dated README explains current scope/limits and unchanged producer; live pointer/frontier/index and book/CI qualification advance to publication. Derive review and normal commit, clear brief/untracked and verify clean state before normal push/actual remote CI.

## 2026-11-07 — Correct the remaining false CI-never-run source comments

`REASONBRAID-REPAIR-1273` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.7` · source: `docs/tasks/PEER-COLLAB.md`

remove two stale secret-scan commentary premises from the project doctrine script. Preserve the original local finding and scan rationale; successful remote executions qualify their own tested revisions, and current remote evidence remains required by COMMIT.md.

**Limits:** comments only; no gate command/threshold, product/runtime, test or dependency change. No complete current checkpoint, source publication, remote pass, activation or historical-cause closure follows. Resource retry remains owned by16.3.2.2.2.2 after confirmed window/stable headroom.

**Documentation:** current

- [x] **ROOT CAUSE / PRIMARY EVIDENCE** — rg/source read still finds two never- run/C1 premises in check_doctrines.project.sh after the prose guide correction. Canonical book C1 withdrew that claim. Fresh unauthenticated first-party Actions API request for exact7e64a44f returns curl0: doctrines41937854363 and supply-chain41937854237 completed/success, Rust41937854391 completed/failure. Metadata is retained at target/checkpoint-publication_2026-11-07/ comment-claims-cx5hgzet/public-actions.json. Whole-remote-green is not inferred.
- [x] **ADDRESSED / VERIFIED** — both false present-tense premises are removed; the source names actual successful-run evidence and retains revision scope plus current COMMIT.md requirement. The original local generic-api-key incident and both staged/history scan mechanisms are unchanged.
- [x] **NO REGRESSION** — bash -n scripts/check_doctrines.project.sh exits0; git diff --check exits0. A direct comparison of old/new nonblank noncomment source lines reports identical executable lines. No behavior test is invented for a comment correction; mandatory normal hooks remain enabled at commit.
- [x] **LOCKSTEP** — current C1 book prose already records real execution and revision limits. Derive recent review/index from this record, advance the task frontier/index/MEMORY to the owned complete retry and retain resource/ original-cause limits. Normal commit, brief0/untracked and clean native handoff precede the resource-coordination wait.

## 2026-11-07 — Consume the confirmed retry stopped at the doctrine gate by host RAM

`REASONBRAID-REPAIR-1272` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3.2.2.2.1` · source: `docs/tasks/PEER-COLLAB.md`

run the clean unchanged eight-command checkpoint on9a3ac40a with one Cargo build worker/test thread and repaired RAM guard. Build/Rust/Python/ PG/demo pass; rising host memory interrupts05. Preserve actual stopped state, consume native cleanup and release the quiet window at00:06:22Z November7.

**Limits:** no complete local pass or source push. Gate05 returns-2 after188.9s; 06-deny,07-secret-scan and08-book never run. Four historical causes stay open/P1 before affected runtime production qualification; no activation/causal closure. Native cooperative shutdown here does not establish hostile tree containment.

**Documentation:** current

- [x] **ACTUAL ADMISSION / EXECUTION** — preparation commit9a3ac40a is clean. Immediate admission initially refuses before spawning; that sample's exact counters were not retained. Later observations are retained under target/checkpoint-publication_2026-11-07 in admission-jv_rs6jx/observations.jsonl and cycle-l7jdtui5/admission.jsonl. At23:33:53,23:34:03,23:34:13Z the actual admitted samples are52.420997619628906,54.33203379313151, 68.15147399902344% used and11.418960571289062,10.960311889648438, 7.643646240234375GiB available. All three satisfy <=80%/>=6GiB. Scope records exact clean revision/owner/window and expected additional peak3GiB. No other-repository job is signaled or altered.
- [x] **ACTUAL RECEIPTS / FULL LOGS** — checkpoint target/checkpoint/20261106T233416Z-9a3ac40a-f1ed37zo has no skipped/resumed/ dirty allowance. Actual receipts:01-build0/1.2s;02-check0/666.8s; 03-python0/281.2s;04-pg-demo0/788.7s;05-gate-2/188.9s. Full text is consumed through test/verdict/stage classification and native diagnostic/witness review: Rust131 summaries,1961passed/0failed/113ignored; Python Ran1201 in280.092s/OK; PG60 summaries,864passed/0failed/0ignored; all four selected native mailbox controls qualified=True; all34 demo PASS. Structured PG witness records parse without error, no panic/failed-result/compiler-warning diagnostic. Full gate log has25 successful rows then make Interrupt2; no final gate verdict or06–08 receipt is invented. Summary honestly says stopped at05.
- [x] **STOP / CUSTODY** — guard retains1873 native samples, maximum use 92.04915364583333%. Stop trend at00:06:20,21,22Z is90.60109456380208, 90.77994028727214,91.59927368164062%. Receipt reason ram_rising_above_90, cooperative_stop_attempted true, held root6247 exits1 and gate receipt-2 is preserved. Root continuation and separate browser children are consumed; both browser receipts mac-arm64-g7xi4ctg/goa5p3zt completed, every child reaped0, payload_retired true. Successful PG workspace run-pktp6m55 is absent. Native check_no_background_jobs.sh exits0/handoffOK. Original records plus native-handoff.txt and consumed-review.json remain in cycle-l7jdtui5. Native poststop-headroom.json at00:12:04Z observes50.173632303873696% use and 11.958328247070312GiB available. Total-memory readings do not attribute the earlier growth to any particular process.
- [x] **RESOURCE / LOCKSTEP** — current window is released when the owned run stops; no background verification is pending. Complete checkpoint parent stays active; new child2 owns a fresh all-eight attempt after resource coordination and immediate native headroom. Request60 quiet minutes beginning on confirmation, target6GiB/<=80%, one worker and unchanged90% trend guard. This is director RAM policy23, not a request for technical choices or lost logs. Remaining stale source-comment C1 claims are owned P2 under16.7 before checkpoint/publication. No executable behavior is changed by this result. MEMORY/frontier/index, qualification/CI and book agree; derive review and normal commit, clear brief and verify native clean handoff.

## 2026-11-07 — Accept the confirmed verification retry and lock the clean launch plan

`REASONBRAID-REPAIR-1271` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3.2.2.1` · source: `docs/tasks/PEER-COLLAB.md`

director replies try again to the requested60-minute quiet window. Accept that as confirmation for23:20Z November6–00:20Z November7. Establish sufficient native headroom and clean handoff before the full clean checkpoint.

**Limits:** preparation only; no new checkpoint started/passed, source publication, remote qualification, historical cause closure or runtime activation. Window expires at the recorded time; release it after the run or request extension before expiry if needed. No claim about which other jobs were paused.

**Documentation:** current

- [x] **ACTUAL PREFLIGHT** — initial Git clean d4030597/main ahead71; latest brief0/untracked. Five native guard.native_memory calls at23:20:22–23:20:26Z record48.790486653645836,50.000953674316406,50.907325744628906, 49.35677846272787,49.70251719156901% use and12.290283203125, 11.999771118164062,11.782241821289062,12.154373168945312, 12.071395874023438GiB available. Pressure1 throughout. Native census exits0, handoff: OK. No prior project job. Cleanup last05:33Z November6 is under24h at this startup, so no unrelated cleanup precedes the confirmed window.
- [x] **PLAN / AUTHORITY** — use current run_checkpoint.STEPS, all eight commands, no --from/--allow-dirty/skip. Exact invocation through project_env: CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 python3 -B scripts/project_env.py python3 -B -; reserve fresh target/checkpoint-publication_2026-11-07/cycle-* with local_directory/tempfile exclusive creation, save scope.json with current clean revision, owner16.3.2.2.2 and window. Recheck >=6GiB/<=80% immediately, then run_guarded([sys.executable,'-B','scripts/run_checkpoint.py'],owned). Retain actual receipt/events/logs and consume checkpoint's actual eight receipts/full logs. Repaired cooperative stop and rising90 trend stay fixed.
- [x] **NO REGRESSION / LOCKSTEP** — docs-only preparation; executable source and all earlier evidence unchanged. Parent retry/window statuses, frontier/ index, MEMORY and blocker/building book agree. Generate review and commit normally before launch; clear brief and confirm clean revision. New failures are owned before retry. Engineering owns all technical diagnosis.

## 2026-11-06 — Preserve the restart headroom blocker and request a concrete quiet window

`REASONBRAID-REPAIR-1270` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3.2.1` · source: `docs/tasks/PEER-COLLAB.md`

after committed repairs and clean Git state, consume five fresh native RAM observations. Restart headroom is not stable, so start no full checkpoint. Request only a60-minute resource window, beginning on explicit confirmation, with target >=6GiB available before one build/test worker starts. Engineering owns measurements/diagnosis and releases the window when done.

**Limits:** no window is confirmed/reserved yet, no new full run, no source push, no completed current CI or production qualification. Other projects' work is untouched. This is a resource prerequisite under director policy23; no lost log, process stack or technical decision is requested from the director.

**Documentation:** current

- [x] **ACTUAL HEADROOM / REPRODUCE** — native project_env.py calls the tracked guard_startup_diagnostic.native_memory five times two seconds apart at 2026-11-06T22:00:12–22:00:20Z. Used percentages78.75041961669922, 81.71132405598958,81.34950002034505,80.7058334350586,80.91882069905598; available5.0998992919921875,4.3892822265625,4.4761199951171875, 4.6305999755859375,4.5794830322265625GiB. Raw pressure1 throughout. Original CSV/counter source and summary retained under target/checkpoint-publication_2026-11-06/headroom-paufggnh/.
- [x] **ADDRESSED / RESOURCE DECISION** — actual summary records all_below_80_and_at_least_5gib false. The already-owned restart condition after a RAM stop is stable <=80% with conservative headroom. Request a60-minute quiet window, start on confirmation, and a6GiB target for additional margin; remeasure before launch. This changes no generic RAM trend threshold and makes no source attribution for the earlier host memory growth.
- [x] **NO REGRESSION / SCOPE** — no executable, test, workflow or product contract changes in this leaf. All repair commits are complete with normal hooks passing, the brief was cleared and Git clean before observation. The observer starts no heavy workload, writes only its fresh repository-local directory and leaves no background child. Initial stopped-run and incomplete browser receipts remain unchanged; four old causal owners remain open.
- [x] **LOCKSTEP** — split already-owned16.3.2 into consumed headroom/request1 and pending actual full-run2, with parent blocked on explicit window/fresh headroom. MEMORY, task frontier/index and blocker/building book preserve the concrete resource request and engineering ownership. Native handoff check, generated review, normal commit/brief0/clean complete before waiting. The pending question is capacity coordination, not a diagnostic handoff.

## 2026-11-06 — Withdraw the enforcement guide's surviving false C1 premise

`REASONBRAID-REPAIR-1269` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.5` · source: `docs/tasks/PEER-COLLAB.md`

the enforcement guide retains the actual historical local dependency/secret findings, withdraws its surviving never-run remote-CI premise and links the canonical C1 adjudication. Current remote evidence remains bound to the actual pushed revision and workflows under COMMIT.

**Limits:** documentation-only correction. No gate, runtime, qualification result, historical task record or source-publication requirement changes. Initial complete attempt is still interrupted; fresh full verification remains due.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE** — rg for never run/blocker C1 in DOCTRINE_ENFORCEMENT.md locates its live E4 assertion. Canonical blockers.md section C1 was wrong records the earlier 2026-09-17 adjudication with actual remote evidence. Current public Actions metadata independently returns doctrines run41937854363 completed/success on7e64a44f. The old mirror missed the already-adjudicated correction; local failing scans prove no universal absence of CI. No new historical remote census is invented.
- [x] **ADDRESSED / FOCUSED REVIEW** — replace that unsupported universal assertion with explicit withdrawal and the canonical C1 link. Retain the original local inspection's named findings as historical observations. The book's adjudication makes the corrected mirror visible to the director.
- [x] **NO REGRESSION / SCOPE** — executable scripts, workflows, hooks, isolation and cleanup are byte-unchanged in this leaf. Gate scheduling and complete-local/actual-remote requirements remain. Earlier C1 historical task records are preserved. Derive the book/review and run normal doc integrity hooks, without a redundant product regression campaign.
- [x] **LOCKSTEP** — owning leaf/frontier/index, MEMORY, enforcement guide and book correction agree. Current frontier is fresh native headroom followed by a full clean checkpoint under16.3.2; no new heavy run is started here. Guard repair1268 normal hooks passed, including fresh18-control guard module. Commit this completed correction and clear the brief before that next action.

## 2026-11-06 — Request cooperative wrapper shutdown before forcing a RAM stop

`REASONBRAID-REPAIR-1268` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.6` · source: `docs/tasks/PEER-COLLAB.md`

all running-command aborts, including rising90 RAM stops, use the existing bounded SIGINT path before final held-PID TERM/KILL/reaping. This permits trusted wrappers to forward stop to commands in separate sessions. Receipt cooperative_stop_attempted records an attempt; reason stays RAM-stop even when the cooperating root exits0. First errors and forced reaping remain.

**Limits:** unchanged RAM trend, thresholds, interval and existing0.5s cooperation budget. This is trusted-wrapper cooperation, not hostile whole-tree/session containment or an instantaneous RAM cap. Native no-background verification remains required. No full checkpoint/native production qualification follows; current complete retry remains separately owned with stable headroom.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE (WHY + WHERE)** — actual e3d83370 guard receipt reaps root76767 while original PG driver48384 continues independent tests; native census/PG log/browser receipt retain this original state under16.3.1. Source run_guarded marks urgent and skips interrupt_owned, then immediately TERM/KILLs the root group; ci_browser's public run_command uses a new session. Native two-session control on the unchanged guard exits1/Ran1/FAIL in0.082s: root is killed before forwarding its stop message. Its independent actual Child remains under the test's own held handle and is consumed on RED too.
- [x] **FIX / ADDRESSED (verified)** — actual project_env.py check_script_controls.py --run test_guard_startup_diagnostic.py exits0, Ran18tests in3.827s/OK. The same control now forwards stop, observes distinct original groups, consumes both direct results and keeps reason RAM-stop with root exit0. Readiness metadata publishes atomically after installing the handler. A refused cooperative request still forces SIGKILL/direct reaping and propagates its original error. Non-cooperation still forces reaping.
- [x] **NO REGRESSION / FOCUSED CHECK** — the18 guard controls preserve safe completion, no-child preflight refusals, exact native counter parsing, unknown observations, spike/flat/falling/warning continuation, three-rising stop, original first errors and interrupted cleanup. Native project_env.py check_script_controls.py --run test_pg_runner.py exits0, Ran39/12.183s/OK; these are public-runner unit controls with tiny controlled children/spies, not the full PG bank. Initial sandbox run errors solely at loopback bind PermissionError; its retained failure-r1ea9k0w is not called a source defect. Native repeat supplies the required loopback access, without changing tests.
- [x] **LOCKSTEP** — canonical RAM decision adds a dated protocol refinement, building/book blockers and CI describe attempted cooperation, forceful fallback and remaining native census obligation. Leaf/frontier/index/MEMORY advance to small current C1 correction16.5, then stable-headroom full retry. Derive review, normal hook/commit/brief cleanup before next slice. Old RAM and four historical incident receipts remain unchanged; no unknown cause closed.

## 2026-11-06 — Consume RAM-interrupted checkpoint and stop the escaped owned PG runner

`REASONBRAID-REPAIR-1267` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3.1` · source: `docs/tasks/PEER-COLLAB.md`

run the complete entrypoint from clean e3d83370 with one Cargo worker/test thread after conservative native headroom. Build, Rust and Python pass. The guard stops on its original three-above90/increasing rule during PG; separately interrupt the surviving actual PG driver so it stops its own test child and cluster. Own the demonstrated cooperative-stop defect16.6.

**Limits:** no completed checkpoint04 receipt or05–08 execution; original summary result/stopped_at remain null because the root dies on SIGTERM. This is an interrupted incomplete checkpoint, not a full pass or a product-test failure. No source of host memory growth or historical cause is inferred. No push.

**Documentation:** current

- [x] **ACTUAL RECEIPTS / REPRODUCE** — guard cycle-biie39ri under target/checkpoint-publication_2026-11-06/ and original checkpoint target/checkpoint/20261106T210643Z-e3d83370-pj0vyrjg/. Actual completed receipts:01 rc0/36.9s;02 rc0/787.4s;03 rc0/310.7s. Every full01–04 log is read/decoded, length/hash retained in consumed-review.json. Rust131 summaries total1961passed/0failed/113ignored; Python Ran1199tests/309.539s/OK. Actual 04 has no exit receipt;05–08 absent. Guard reason ram_rising_above_90 with root child exit-15; all actual tool waits consumed.
- [x] **RAM / STOP** — native preflight samples57.66–62.40% use/9.02–10.16GiB available, then immediate prelaunch satisfies <=80% and >=5GiB. Guard keeps 1421 actual samples,47.93059–91.35418%; last three90.67630767822266, 90.777587890625,90.96654256184895 strictly increase. Stop is the configured trend, not the raw warning2 flag or a guessed memory cause. No quiet window was reserved and no other project's job is signaled.
- [x] **ROOT CAUSE / CUSTODY** — first native handoff census names the original separate-session PG driver48384, its active Cargo/rustc child and PostgreSQL run-lr48ljb8 after checkpoint root76767 is reaped. Browser d6zzsysh's actual raw receipt still has command child48384 started/running. Source links guard urgent=True to skipped interrupt_owned and immediate group TERM/KILL; run_command launches the supervised PG command with start_new_session=True. Own16.6 before code edits; no whole-tree stop is inferred from parent death.
- [x] **ADDRESSED / CLEANUP** — validate the exact actual48384 command then send it SIGINT. Its actual04 log prints interrupted; stopping owned processes, then stopped; failure evidence retained in target/pg-tests/run-lr48ljb8. postmaster.pid is absent. Native final census exits0/handoff: OK (only inherited-cwd/zero-handle advisories). Browser04 receipt/payload retained incomplete; it is not rewritten into a fabricated successful exit. Browser02 1_38jn9h has all download/version/command children reaped0 and payload retired.
- [x] **LOCKSTEP / NEXT** — tree splits already-owned16.3 into consumed first attempt1, fresh clean retry2 and publication/remote3. MEMORY/frontier/index, LIVE_STATUS snapshot, blocker/building book and CI current paragraph record current incomplete verification and stop repair16.6. Also own P2 doc16.5: doctrine E4's live never-run C1 premise contradicts the already-adjudicated canonical C1 correction and actual public workflow success. Derive book and commit the completed result before guard repair. No new heavy run until repair and stable <=80% host headroom; quiet window only if actually needed.

## 2026-11-06 — Assign engineering ownership and scoped qualification gates to unreproduced incidents

`REASONBRAID-REPAIR-1266` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.2` · source: `docs/tasks/PEER-COLLAB.md`

adopt a per-incident engineering disposition under the director's explicit delegation. All four original causal owners stay open/P1 before affected experimental runtime production qualification. Source publication follows a fresh complete clean local checkpoint, normal pre-push gates and actual remote CI consumption. Engineering owns diagnostic capture; no lost process/exception reconstruction is requested from the director.

**Limits:** no cause is invented or defect marked fixed by a pass. No product, isolation, cleanup, deadline, activation, release or external-security gate changes. Existing88a80d70 full-pass evidence stays revision-bound; R1264/R1265 have focused checks/normal hooks, with a new full checkpoint due under16.3.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE** — compare the four current frontier causal leaves and their actual original retained logs with current worker/task.rs, harness_owned_child.py, harness_monitored_worker.py and runtime/flag controls. Original timeout log retains TimeoutExpired but no native stack; partial output log retains grouped OSError/refusal without signal observations. Original runtime ERROR has no traceback and native task has no nested cause. Blanket source-publication holds made unrecoverable history the only next action despite repaired diagnostics and an explicitly unqualified runtime.
- [x] **ADDRESSED / DISPOSITION** — the dated decision records each actual observation/missing evidence, current safeguards, remaining production gate, P1 causal owner and recurrence/closure rule. R1264 fixes ordinary evidence loss and R1265 fixes the separately demonstrated readiness precondition; neither is attributed to the old causes. The current failed-check rule and full-local/remote publication requirements remain binding. No claim of general safety, whole-tree containment or zero remaining defects is made.
- [x] **NO REGRESSION / SCOPE** — source review confirms Worker completion still requires actual locally settled receipt and retains unknown result/ budget/journal custody; cleanup refusal still prevents success, all signals precede reaping and exact-census refusal remains. This slice edits only docs. Decision references are checked against real task IDs by a tool; all resolve. R1265 hook also ran command-cleanup/diagnostic-cleanup/runtime-dependency/ worker-runtime controls fresh and all four modules pass. No redundant bank or guessed historical repair is selected by this disposition.
- [x] **LOCKSTEP** — decision/index, live causal priorities, current frontier/ index, MEMORY, COMMIT, LIVE_STATUS snapshot, blockers/building/adapter book and scheduled CI paragraph state the same source-publication and affected- runtime limits. Historical change records remain intact. Derive review/book checks and normal commit before16.3's memory preflight and full clean run.

## 2026-11-06 — Establish actual TERM-ignoring fixture readiness before cancellation

`REASONBRAID-REPAIR-1265` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.4` · source: `docs/tasks/PEER-COLLAB.md`

the runtime query control consumes a fixed marker from its actual child after SIGTERM ignoring is installed. Only then does the launcher return the child, and the midflight cancellation timer start. Wrong/missing readiness cleans and reaps the still-unreturned child with the original held-PID helper.

**Limits:** fixture-only repair; unchanged product source, absolute runtime deadlines, cleanup grace, signal order and SIGKILL/reaping assertions. The original historical runtime incident was ERROR, while this reproduction is an assertion FAIL; no retrospective causal attribution follows.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE (WHY + WHERE)** — a tool patches only the original test's command builder to prefix import time;time.sleep(0.4), then invokes RuntimeDependencyControls.test_timeout_and_midflight_cancel_kill_and_ reap_term_ignoring_child. Actual exit1/Ran1/FAIL in0.335s, at the existing assertion: -15 != -9. The parent starts its0.15s deadline/0.1s timer before the child can establish the handler. A launched process is not child readiness. No product behavior or original incident cause is inferred from the contrast.
- [x] **FIX / ADDRESSED (verified)** — the tracked slow-start regression runs that same original method with the0.4s prefix. With explicit child readiness it passes while preserving both exact SIGKILL statuses, consumed direct PIDs and empty private workspace. The ordinary test still exercises the original absolute0.15s deadline and0.1s midflight cancellation; no cut is renewed.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual project_env.py check_script_controls.py --run test_harness_runtime_dependencies.py exits0, Ran11tests in2.695s/OK. Includes original output/environment/limit/refusal/ executable/version/descendant/uncertain-cleanup controls and two new fixture regressions. Real children with wrong markers and controlled readiness deadline refusal are reaped with both pipes closed before scope exits. All timers/children are consumed; no VM, provider or memory-intensive job starts.
- [x] **LOCKSTEP** — task record/frontier/index, MEMORY and adapter book record current readiness proof and distinguish its verified fixture repair from the unresolved historical ERROR. Derive review, commit through normal hooks and clear the brief before disposition16.2. No qualification fact changes.

## 2026-11-06 — Preserve ordinary Python failure tracebacks before later interruption

`REASONBRAID-REPAIR-1264` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.1` · source: `docs/tasks/PEER-COLLAB.md`

checkpoint, remote Python discovery and focused controls now use the ordinary unittest CLI through run_python_tests.py. Unexpected outcomes emit their stock-formatted original traceback/test identity immediately; flush pipes and fsync regular logs before the next test. Final unittest verdicts/summaries remain. Exact-input receipts fingerprint the new runner.

**Limits:** repairs current evidence loss, not an original historical runtime cause. No product, timeout, cleanup rule, profile activation or qualification change. Four historical incidents stay owned pending engineering disposition16.2.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE (WHY + WHERE)** — run_checkpoint.STEPS03 and rust.yml PG job invoke stock unittest; its TextTestResult buffers full tracebacks until the final printErrors. A two-test tool probe errors then interrupts and prints ERROR without RuntimeError: retained-cause-control. The tracked completed_error control with the initial stock ImmediateRunner exits1, Ran1/FAIL: original-before-interrupt is absent at the second test. The prior RecordedResult artifact is not used by these ordinary entrypoints.
- [x] **FIX / ADDRESSED (verified)** — project_env.py run_python_tests.py discover -s scripts/tests -p test_run_python_tests.py -v exits0, Ran5/OK. The previously RED control retains the original traceback before the actual KeyboardInterrupt. Other controls compare stock counts/verdicts, all five unexpected outcome forms, original exception notes, real regular-file sync before the next test, write failure with original context, and actual CLI discovery success0/failure1/interruption nonzero. No sleeps or deadline enlargement, default test discovery scope unchanged.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual project_env.py check_script_controls.py --run test_run_checkpoint.py exits0/Ran6/OK; --run test_control_receipts.py exits0/Ran8/OK; --run test_script_controls_failure.py exits0/Ran7/OK. Checkpoint controls compare the Python argv with the actual remote workflow and frozen original discovery suffix. The cache control proves changed reporter bytes invalidate a prior success and mismatch with the index refuses reuse. All subprocesses consumed. One attempted selector command named a nonexistent test_script_controls.py and refused before execution; corrected to the real failure-custody module.
- [x] **LOCKSTEP** — owning leaf/frontier/index, MEMORY, contributor book, CI commands and COMMIT describe current ordinary-run diagnostics and exact scope. The director delegates engineering decisions;16.2 owns the incident disposition without a request for unavailable user diagnostics. Derive book review; normal commit/hook and brief cleanup precede next work. Existing qualification facts and product contracts are unchanged.

## 2026-11-06 — Complete the clean eight-step local checkpoint while retaining historical causal blockers

`REASONBRAID-REPAIR-1263` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.9` · source: `docs/tasks/PEER-COLLAB.md`

unchanged complete entrypoint on clean88a80d70 passes all eight commands with no skips/resume/dirty allowance. Diagnostic cycle3.6/3.6.3 objective is complete. Full local pass is established for that revision; publication, remote CI and four historical causes remain unqualified/open.

**Limits:** Darwin host and recorded local/synthetic scope,113 declared Rust ignores, local-node demo rather than two physical hosts or paid providers. No later documentation commit inherits an unrun full checkpoint. A later pass does not reconstruct discarded historical traces or grant publication.

**Documentation:** current

- [x] **ACTUAL RECEIPTS / REPRODUCE** — clean_treeTrue/skipped[]/resultpassed at88a80d70:01 rc0/1.0s;02 rc0/537.5s;03 rc0/263.2s;04 rc0/674.7s; 05 rc0/247.3s;06 rc0/1.1s;07 rc0/8.0s;08 rc0/103.1s. Full logs and actual per-command receipts consumed from target/checkpoint/20261106T190543Z- 88a80d70-0olou902/. Lengths/hashes/counts and native guard receipt retained in target/checkpoint-retry_2026-11-06/cycle-wy75v92l/consumed-review.json.
- [x] **ADDRESSED** — run_checkpoint reports CHECKPOINT PASSED and actual eight receipts independently return rc=0. Rust131 summaries1961passed/ 0failed/113ignored; Python Ran1190tests/262.523s/OK; PostgreSQL60 summaries 864passed/0failed/0ignored across57 successful test/control commands; demo command58 returns0 with34 explicit PASS/0FAIL and ALL acceptance checks passed. Full26-doctrine gate green; deny advisories/bans/licenses/sources all OK; gitleaks1875commits/~68.38MB/no leaks; complete linked book/API artifact builds.
- [x] **NO REGRESSION / CUSTODY** — same unchanged guard above90_three_ increasing_v1, one worker/test thread. Fresh preflight69.82/69.73/69.83% and 7.24–7.27GiB, immediate launch70.11%/7.17GiB. Native1794 guard samples span 53.699747721354164–77.81289418538411%; no RAM stop. Browser b2837d6n/a123j4bd each verifies exact archive/layout/version on first acquisition, all download/ version/command children reaped0 and payload retired. PG run-odqg8pf_ is stopped/removed by runner; demo20261106-203007 evidence remains. Native census rc0/handoff: OK, tool waits consumed and Git still clean before result edits.
- [x] **HISTORICAL CAUSES / NEXT BLOCKER** — new3.15's attributable mailbox cleanup repair is verified; original partial-output12.3 still lacks its own failing signal/census witness and now records blocked status. Native Worker 7.2.2 lacks discarded typed cause; malformed-flags2 lacks stalled-child stack; runtime3.2.2 lacks original traceback. Retain all four P1 owners before publication. Current pass/new scoped native4 cannot attribute their originals. Resume on retained recurrence/distinguishing evidence; unchanged passing banks cannot recover lost history. No push, waiver or automatic next full run.
- [x] **LOCKSTEP** — tree/frontier/index, MEMORY, LIVE_STATUS qualification facts, blocker/building/adapter book, CI and artifact notes distinguish the clean88a80d70 full local pass from causal/publication/remote limits. Derive review pages, normal result commit/brief0/clean/native handoff. Fresh session resumes from the committed causal blocker, with no job or hidden in-flight work.

## 2026-11-06 — Confirm the attributed cleanup exit transition with a fresh held-PID census

`REASONBRAID-REPAIR-1262` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.15` · source: `docs/tasks/PEER-COLLAB.md`

only initial TERM EPERM with unseen exit followed by final KILL's exact held-zombie confirmation can request a fresh strict census before wait. Success requires that new census to contain exactly the same held exited PID, count1/errno0/PIDs[pid,0]. Original TERM evidence stays false; a nested final_confirmation records the later observation. All other errors refuse.

**Limits:** trusted exclusive child/group custody on the supported Darwin host, not hostile-descendant confinement or a hard OS deadline. Focused checks pass; full clean3.6.3.9 pending. Historical partial-output12.3 and three older causes remain open; this attributed different control does not reconstruct them.

**Documentation:** current

- [x] **ROOT CAUSE / RED** — original native mailbox failure retains TERM errno1/exitFalse, then final KILL errno1/exact sole-held-zombie proof. The previous helper latches earlier false across final confirmation. Controlled same-state test returns rc=1 on unchanged helper with identical boolean/census states; target/cleanup-visibility-repair_2026-11-06/controlled-red.log retains traceback.
- [x] **FIX** — require the precise transition, no intervening errors and a fresh only_exited_leader query after final KILL/before the only wait. Keep original PID held, TERM/KILL once each, original grace/reap budgets and first observations. No general successful-KILL override. Failed/unknown/missing/ extra/wrong-PID/nonzero-errno census or another signal error still refuses.
- [x] **ADDRESSED** — changed helper passes owned-child14 and the original mailbox failing control; controlled original-state RED becomes GREEN, rc=0.
- [x] **NO REGRESSION** — directly affected owned-child/file-monitor/worker/ mailbox51/5.088s pass, rc=0. Fresh-census five negative variants plus actual extra-member, completed-child, interruption and error-retention cases pass. Four existing native task_worker_ lifecycle/success controls pass0failed/ 0ignored/5.39s with published explicit5aff2e1d image, serially. Source changed, so this is the planned new scoped check, not another unchanged20-case bank.
- [x] **SCOPED REVIEW / CLEANUP** — reviewed helper SHA256 ef073dfb79085b78a9bfb3ae04eaa7a6c9c5fe219517470050cedaad14b28afe replaces only its previous98befb4f pin;406 other sources, roots and labels unchanged. Static407 premise checker and its negative self-test pass, granting no profile permit. Actual full focused logs/receipts and hashes consumed in target/cleanup-visibility-repair_2026-11-06/consumed-review.json. Native census rc0/handoff: OK; no owned job remains. Also remove the encountered duplicated .4.4.13.5 node marker in this task document, restoring one readable ID line.
- [x] **LOCKSTEP / NEXT** — tree/frontier/index, MEMORY, adapter/blockers/ building book and CI/artifact notes state fresh-proof behavior and limits. Derive review pages; normal commit/brief0/clean precede already-authorized full3.6.3.9 after fresh headroom. No old-cause closure or publication waiver.

## 2026-11-06 — Capture the attributed TERM visibility transition behind a native cleanup refusal

`REASONBRAID-REPAIR-1261` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.8` · source: `docs/tasks/PEER-COLLAB.md`

complete cleanfead0ded checkpoint passes build/strict lint/Rust, then Python1187/errors1 stops03. Retained diagnostic evidence identifies initial TERM EPERM while exit is unseen and final KILL exact held-zombie confirmation; earlier false TERM state stays latched. Own narrow causal repair3.15.

**Limits:** failed full checkpoint,04–08 unrun. This is a distinct original mailbox execution control; no retrospective root assigned to historical partial-output cause12.3 or three older untraced causes. No publication or profile permit.

**Documentation:** current

- [x] **ACTUAL RECEIPTS / REPRODUCE** — cleanfead0ded/skipped0;01 rc0/1.2s, 02 rc0/676.8s,03 rc1/309.8s. Rust131 summaries1961passed/0failed/113ignored; Python1187tests/308.528s/FAILED(errors=1). Native guard completed/child_exit1, no RAM stop. All three full logs/receipts consumed with lengths/SHA256 in target/checkpoint/20261106T181430Z-fead0ded-4mz6ma9l/ and target/checkpoint-retry_2026-11-06/cycle-77qw63nk/consumed-review.json.
- [x] **PINPOINT / ACTUAL FIRST-CAUSE FACTS** — mailbox execution test line92 calls owner.execute; monitor._run raises owned cleanup Refused. The printed signal_evidence preserves PID73550: TERM errno1/confirmedFalse, Darwin census leader_exitedFalse; KILL errno1/confirmedTrue, census count1/errno0/leader exited/ PIDs[73550,0]. kill_and_reap latches TERM failure across its existing grace and final strict confirmation. New3.15 owns fresh strict final-census repair before PID release, preserving every initial fact and unknown-group refusal.
- [x] **RESOURCE / NO REGRESSION** — initial launch refuses83.6991%/3.912GiB before a child starts. One short settle then fresh three65.42/65.54/64.91% samples with8.27–8.42GiB permits the run. Native960 samples47.00730641682943– 88.54738871256511%, no trend stop. Browser mac-arm64-maulwx_q verifies pin/ version, reaps all children0/retires payload. No PG launches; native census rc0/handoff: OK and every tool wait consumed. Source stays fixed throughout.
- [x] **LOCKSTEP / NEXT** — frontier/index, MEMORY.md, blocker/building and adapter book, CI/artifact notes expose actual signal facts and missing gates. Normal result commit/brief0/clean precede3.15 edits. Existing complete-cycle grant persists; cause12.3 and three older causes/publication remain open.

## 2026-11-06 — Reserve fresh validated demo workspaces without crossing storage or Git boundaries

`REASONBRAID-REPAIR-1260` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.14` · source: `docs/tasks/PEER-COLLAB.md`

demo run ids are single ASCII components starting with a letter/digit, followed by letters/digits/dot/underscore/hyphen. A dedicated directory-handle helper checks each existing prefix before creating its next child and atomically reserves a new private run. Links, volume changes, Git markers and reused ids refuse; existing evidence is never reused/removed. Demo result paths are relative.

**Limits:** trusted-host directory custody, not confinement against a hostile filesystem owner. Default/local-node demo qualifies; remote physical hosts and paid providers remain outside this slice. Full3.6.3.8 pending after commit and fresh headroom; cleanup cause12.3/three older causes/publication stay open.

**Documentation:** current

- [x] **ROOT CAUSE (WHY + WHERE)** — source at e86e60f7 assigns unvalidated RUN_ID to target/demo and mkdir-p reuses the final path. Pure no-write Path witness rc=0: ../../../../reasonbraid-demo-escape resolves outside ROOT. Old literal join/mkdir-p are confirmed from Git; no outside write is attempted. Same actual input now raises explicit validation refusal. Evidence target/demo-workspace-repair_2026-11-06/path-witness.json.
- [x] **FIX** — demo_workspace.py validates before mutation, opens prefix directories with no-follow/close-on-exec handles, checks device/Git markers before child creation and reserves final directory with exclusive mkdir0700. All handles close; failure leaves existing or ambiguous paths untouched. Public shell calls the helper before generated run data and exclusively creates evidence. Env/final result labels are root-relative; runtime paths derive ROOT.
- [x] **ADDRESSED (verified)** — focused workspace unittest rc=0, Ran9/0.510s/OK. Traversal/absolute/separator/control/non-ASCII ids refuse before directories; final/parent links, Git directory/file/bare markers and synthetic device changes refuse without modifying destinations. Prior evidence bytes survive collision; two actual concurrent reservations yield exactly one owner. Private copied public shell rejects traversal before target data, with no server/node/network launch. All fixtures live inside this project; no other Git repo is created or amended.
- [x] **NO REGRESSION** — native run_pg_tests.py cli_end_to_end --demo rc=0: test result: ok. 7 passed; 0 failed; 0 ignored; 0 filtered out/22.75s; all demo acceptance succeeds (34 explicit PASS/0FAIL). Actual workspace0700/same-volume and printed evidence/result paths relative. Evidence target/demo-workspace- repair_2026-11-06/focused-4m2k9o1c/consumed-review.json and target/demo/20261106-185840/evidence/. Native guard completes0; successful run-blfc3zou removed by runner. Native census rc=0/handoff: OK, waits consumed; bash -n0. No server, assertion, timeout, allowance or protected-profile edit.
- [x] **LOCKSTEP / NEXT** — task/frontier/index, MEMORY.md, TOOLBOX/Knowledge Map, two-host/blockers/building book and CI/artifact records state fresh-run custody and invocation examples. Derive review pages; normal commit/brief0/ clean precede next already-authorized complete clean3.6.3.8 after fresh native headroom. Preserve guard/one-worker limits and all open causal obligations.
