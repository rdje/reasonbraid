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

## 2026-11-06 — Use current protocol8 in the demo's manual frames and portable evidence labels

`REASONBRAID-REPAIR-1259` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.13` · source: `docs/tasks/PEER-COLLAB.md`

one explicit published current-channel constant binds the duplicate event, authenticated restart poll and evidence label. Local bin/node evidence paths stay repository-relative while runtime paths derive from ROOT. Enrollment prose names absence of legacy key_secret precisely. Every acceptance predicate and live lease/fencing read stays intact.

**Limits:** focused local-node fake-adapter demo, not two real hosts or paid/live providers. Full clean3.6.3.8 pending after separately owned workspace-custody repair3.14. Cleanup cause12.3/three older causes/publication remain open. No server compatibility, authority, retry, timeout or assertion change.

**Documentation:** current

- [x] **ROOT CAUSE (WHY + WHERE)** — full clean6721d792 demo rc=1/three failed checks: duplicate HTTP400 protocol_incompatible/min7/max8 from manual6; restart probe_poll source uses5. Published node-channel current8/serves7–8 and owned current Node/Server constants8 independently agree. Existing demo env label still5 and enrollment book6. New current8 fixture alignment is required, not relaxing the supported range or accepting an arbitrary HTTP response.
- [x] **FIX** — explicit DEMO_CHANNEL_VERSION8 shared by manual jq event frame, poll JSON and env label. Local WORK_REL/BIN_ROOT_REL describe portable paths, absolute runtime paths derived from ROOT. Current enrollment has no key_secret field; certificate/private-key dev-boundary prose remains accurate.
- [x] **ADDRESSED (verified)** — native run_pg_tests.py node_channel --demo rc=0: test result: ok. 62 passed; 0 failed; 0 ignored; 0 filtered out, 33.43s; demo34PASS/0FAIL and ALL acceptance checks passed. Actual duplicate receipt accepted:false and restart authenticated-poll check passes. Evidence target/demo-protocol-repair_2026-11-06/focused-ixaymjny/consumed-review.json and target/demo/20261106-183942/evidence/. Full log/actual guard receipt kept.
- [x] **NO REGRESSION** — same live target preserves authenticated refusal, crash-after-dispatch unknown outcome/no silent retry, budget denial, audit, console read-only captures and suspended presence. bash -n rc=0. Actual env labels current8, bin_root target/debug and local target/demo paths, with no checkout path in those local fields. Runner stops/removes only run-zct3_vul; native census rc=0/handoff: OK, all waits consumed. Failed prior demo retained.
- [x] **NEW OWNED LOCALITY FINDING** — code review finds unchecked --run-id joined under ROOT/target/demo and mkdir-p collision reuse. Pure Path.resolve witness for ../../../../reasonbraid-demo-escape escapes ROOT with no external write attempt. Priority1 task3.14 owns validated identity/exclusive path custody next after this clean commit, before full3.6.3.8. No unsafe live reproduction.
- [x] **LOCKSTEP** — tree/frontier/index, MEMORY.md, two-host/blockers/building book and CI/artifact records distinguish focused demo success from pending full gates and newly owned locality repair. Derive review pages; normal commit/brief0/clean before switching to3.14. Existing full-cycle grant persists.

## 2026-11-06 — Consume passing PostgreSQL tests and the demo's retired-protocol failures

`REASONBRAID-REPAIR-1258` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.7` · source: `docs/tasks/PEER-COLLAB.md`

complete clean6721d792 checkpoint passes build, strict lint/Rust, Python and all PG tests. Two-host demo fails three acceptance checks from manual retired protocol frames; own current-wire/evidence-label alignment3.13.

**Limits:** stopped full checkpoint,05–08 unrun. Python partial-output control passes without a causal recurrence; cause12.3 and three older causes stay open. No publication waiver or runtime/protected-profile qualification inferred.

**Documentation:** current

- [x] **ACTUAL RECEIPTS / REPRODUCE** — clean6721d792/skipped0;01 rc0/1.1s, 02 rc0/546.4s,03 rc0/244.9s,04 rc1/982.5s. Rust131 summaries1961/0/113; Python1178tests/244.249s/OK, including original partial-output case and new evidence-retention case. PG60 summaries864passed/0failed/0ignored across57 successful commands;58th command is failed demo. All58 PG logs agree with combined04 output. Full raw logs/actual receipts and length/SHA256 summaries: target/checkpoint/20261106T165807Z-6721d792-6ek7k78e/ and target/checkpoint-retry_2026-11-06/cycle-7rtr0wrh/consumed-review.json.
- [x] **PINPOINT / OWNERSHIP** — demo duplicate capture HTTP400 has code protocol_incompatible: channel6 unsupported, server min7/max8. Source demo_two_host.sh manual duplicate frame hardcodes6; probe_poll hardcodes5, matching30s restart-poll acceptance timeout. The three actual FAIL lines are duplicate capture2xx, duplicate accepted:false and restart authenticated poll. All other demo assertions pass. New3.13 owns script-only contract alignment; no server compatibility weakening, retry/timeout increase or duplicate skip.
- [x] **NO REGRESSION / CLEANUP** — frozen source/pins/guard; native1740 memory observations46.451314290364586–84.27340189615886%, no RAM stop. Both browser pins/version verified and all children reaped:02 mac-arm64-vj_wep8d command0/ payload retired,04 mac-arm64-4w7cf_tc command1/evidence retained. Stopped PG run-26io16ql and demo20261106-182703 retained. Native census rc0/handoff: OK, all waits consumed; no owned job left. No old cleanup cause reconstructed.
- [x] **LOCKSTEP / NEXT** — tree/frontier/index, MEMORY.md, blockers/building and CI/artifact notes state actual passing tests versus failed demo/missing gates. Normal result commit/brief0/clean precede3.13 script changes; already- authorized full cycles continue after focused demo repair and fresh headroom.

## 2026-11-06 — Retain actual owned-signal and census evidence on cleanup failure

`REASONBRAID-REPAIR-1257` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.12.2` · source: `docs/tasks/PEER-COLLAB.md`

strict owned cleanup failures retain per-TERM/KILL signal, errno, confirmation outcome, observed exit and actual bounded census result/errno/PIDs. The structured signal_evidence attribute and printed exception note survive single errors and combined errors. Successful bool/refusal criteria, original exceptions, grace/reap budgets and last signal before wait stay intact.

**Limits:** repairs demonstrated diagnostic loss, not the unreproduced native partial-output cleanup cause12.3. Three older causes/publication stay open. Full3.6.3.7 is pending after commit/fresh headroom. Static source-premise checks grant no protected-profile/runtime/action permit or full checkpoint result.

**Documentation:** current

- [x] **ROOT CAUSE (WHY + WHERE)** — new controlled retention unittest rc=1 on original10538757 helper: AttributeError Refused has no signal_evidence, Ran1/FAILED(errors=1). Existing source reduces failed TERM/KILL to one bool, discarding distinct errno and failed group census before generic Refused. Fixed inputs inject TERM EACCES13, KILL EPERM1 and an exact extra-member census; the strict refusal is expected, while losing those actual causes is the defect. Before log target/partial-output-diagnosis_2026-11-06/retention-red.log.
- [x] **FIX** — optional evidence dictionaries observe existing signal/census calls without new OS queries or confirmation rules. Failure attachment occurs after the original cleanup path, including wait failure/interruption/groups; same exception object/cause list stays retained. Printed JSON note and structured attribute carry bounded actual facts. Unknown facts stay absent/unconfirmed.
- [x] **ADDRESSED (verified)** — identical controlled unittest rc=0, Ran1/OK; distinct13/1 errno, exited leader, census2/PIDs987654+987655 retained and visible in rendered traceback; strict refusal remains, direct wait occurs once. Actual after log retention-green.log. No original cleanup root attributed from this.
- [x] **NO REGRESSION** — native owned-child/monitored-file/monitored-worker focused bank rc=0, Ran38tests/1.709s/OK. Existing unknown/extra-member refusal, grace/reap bounds, TERM interruption/final KILL before wait, original exceptions, partial bytes and pending/reaped custody controls pass. Full log/actual receipt consumed in retention-focused-bbcqq2pq/ under the same evidence root; native census rc=0/handoff: OK and all waits consumed. No broad regression campaign.
- [x] **SCOPED SOURCE REVIEW** — only harness_owned_child.py fingerprint changes after complete changed-branch/caller review; other406 remain byte-identical. Unchanged premise instrument rc=0/407 reviewed source inputs/static only; negative self-controls rc=0, changed/added/removed/unsafe inputs still refuse. No profile, variant, root, gate logic, runtime selector or qualification edit.
- [x] **LOCKSTEP / NEXT** — tree/frontier/index, MEMORY.md, adapter/blockers/ building book and CI/diagnostic instructions distinguish repaired evidence retention from unresolved cause12.3. Derive review pages; normal commit/brief0/ clean precede next authorized full3.6.3.7 with fresh RAM headroom. Preserve full guard/one-worker limits and every open causal/publication obligation.

## 2026-11-06 — Preserve native cleanup observations without promoting unreproduced passes into a repair

`REASONBRAID-REPAIR-1256` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.12.1` · source: `docs/tasks/PEER-COLLAB.md`

task-owned observer delegates actual killpg/waitid/libproc calls and records results around at most20 exact original partial-output controls. The final observer buffers disk writes until each case completes. Both banks pass; preserve original cause and own discarded per-signal diagnostics under12.2.

**Limits:** diagnostic only; no native failure reproduced, product/fixture changed, causal repair, full checkpoint or publication qualification. The initial bank flushed each call; the final buffered observer changes observation overhead. Passing EPERM/census cases cannot retrospectively explain the checkpoint failure.

**Documentation:** current

- [x] **ROOT CAUSE / ACTUAL DIAGNOSTIC LIMIT** — original3.6.3.6 Python rc=1 traceback has OSError plus generic owned group signals unconfirmed. Source review of signal_group/only_exited_leader/kill_and_reap shows actual errno/census details discarded and TERM/KILL booleans combined. New12.2 owns that concrete evidence loss;12.3 retains the unknown original cleanup cause. No guessed race fix.
- [x] **ADDRESSED / TOOL CHECK** — native observer rc=0 for both actual 20-case banks:40 tests/40passes/0failures, no unchanged source/test hash drift. First bank original-c6hcrku4 has TERM20success, KILL20EPERM each confirmed by exact held-zombie census. Buffered-makrcxl3 also passes; TERM EPERM occurs in attempts16/17 and both are confirmed by exact census. Forty confirmations per bank, all true. Final script snapshot/hash retained in buffered bank.
- [x] **NO REGRESSION / CUSTODY** — both native banks rc=0; original production/test source stays byte-identical. Native guard completes/child_exit0 for each bank; all original cases run exactly once per attempt, stop-on-failure path retained. One first buffered preflight refuses79.9959% used/4.801GiB available before starting any test; a later fresh58.01%/10.076GiB preflight permits the single buffered bank. All logs/native observation files and receipts fully consumed, length/SHA256 review in target/partial-output-diagnosis_2026-11-06/consumed-review.json. Native census rc=0/handoff: OK, every tool wait consumed.
- [x] **LOCKSTEP / NEXT** — parent12 remains active, child12.1 closes bounded observation work, child12.2 owns diagnostic-loss repair and12.3 owns causal recurrence. MEMORY/frontier/book/CI/artifact instructions retain these limits; normal commit/brief0/clean precede shared-helper changes. No further unchanged bank repetition, permission waiver or original-cause closure.

## 2026-11-06 — Preserve the new partial-output cleanup traceback and own causal diagnosis

`REASONBRAID-REPAIR-1255` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.6` · source: `docs/tasks/PEER-COLLAB.md`

complete clean97db26ce checkpoint passes build and strict lint/Rust; Python1177/errors1 stops03. Its actual ExceptionGroup retains both intentional partial-output OSError and owned group signals unconfirmed. Own native signal/ held-child/census diagnosis and repair under3.12 before another full cycle.

**Limits:** failed checkpoint,04–08 unrun. This monitored-file control differs from the older untraced runtime test; no retrospective attribution or old-cause closure. All three original causes/publication stay open. No RAM cause claimed.

**Documentation:** current

- [x] **ACTUAL RECEIPTS / REPRODUCE** — clean97db26ce/skipped0;01 rc0/0.9s, 02 rc0/548.8s,03 rc1/231.9s. Rust131 summaries1961passed/0failed/113ignored; Python1177tests/231.275s/FAILED(errors=1). Native guard completed/child_exit1, no interruption. Full three logs/receipts consumed with lengths/SHA256 under target/checkpoint/20261106T161346Z-97db26ce-ts0pkm99/ and target/checkpoint-retry_2026-11-06/cycle-z7fkg5tq/consumed-review.json.
- [x] **PINPOINT / NEW OWNERSHIP** — original method at monitored_file.py78 writes two real bytes then injects OSError. harness_monitored_worker.py323 propagates ExceptionGroup with that cause and harness_owned_child.py128 Refused(owned group signals unconfirmed). Source retains failed signal state across TERM/grace/final KILL then waits; this trace does not identify which signal/error/census failed. Capture those actual states under3.12 rather than guessing a Darwin race or accepting cleanup refusal as output-test success.
- [x] **NO REGRESSION / CLEANUP** — frozen source/pins/guard unchanged. Browser mac-arm64-eeigqqk7 version/hash verified, all children reaped0/payload retired. No PG cluster starts. Native census rc0/handoff: OK, all tool waits consumed. Original Worker success, malformed-flags timeout and runtime ERROR remain separate blocked causes. Complete native memory observations retained in events.jsonl; no trend-guard stop or invented instant-peak conclusion.
- [x] **LOCKSTEP / NEXT** — tree/frontier/index, MEMORY.md, blockers/building book and CI/artifact notes record actual stopped scope and owned cleanup diagnosis. Normal result commit/brief0/clean precede3.12 probes/source edits; existing complete checkpoint/repair-cycle authority remains valid.

## 2026-11-06 — Align origin-result and hidden-close fixtures with current public contracts

`REASONBRAID-REPAIR-1254` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.11` · source: `docs/tasks/PEER-COLLAB.md`

origin-bound result sends no obsolete work_kind, checks transport acknowledgment and includes its receipt in any missing-fold failure diagnostic. Existing stored imported-author success and post-revocation refusal stay required. Nine-scope hidden close requires exact404/not_found/absent-call message, no scope disclosure and unchanged open call/no panel/nine joiners.

**Limits:** focused live profiles acceptance only; full clean3.6.3.6 pending. No production/dependency/pin/profile/timeout change. Optional attempt_id is not required by current WorkResultV7/V8; its previously noted absence is not a cause or defect. All three original causes/publication remain open.

**Documentation:** current

- [x] **ROOT CAUSE (WHY + WHERE)** — original cargo test --locked -p reasonbraid-server --test profiles rc=101:186passed/2failed/0ignored, retained command-24.log under target/pg-tests/run-2m1o3o8f/. Trace refuses unknown work_kind before profiles.rs5452 RowNotFound. WorkResultV7/V8 public strict schemas omit that field and mark attempt_id optional. Separately, support/recruitment_guards.rs1023 expects403 but actual404/not_found/no call; close_call_core denies hidden callers using exactly that absent-call shape, independently documented in recruitment.md. Production satisfies its contract.
- [x] **FIX** — remove stale field only, retain transport receipt and actual semantic/late-revocation outcome assertions. Require hidden404 exact code and message, retain no-scopes assertion and assert unchanged domain effects. Keep eight-scope success, nine-scope invalid_command and original caller guard proof.
- [x] **ADDRESSED (verified)** — native run_pg_tests.py profiles rc=0: test result: ok. 188 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in51.38s. Both originally failing cases run and pass. Full log, actual guard receipt and consumed length/SHA256 review in target/profile- fixture-repair_2026-11-06/focused-atmzyc6w/. No skipped or ignored case.
- [x] **NO REGRESSION** — same focused run_pg_tests.py profiles rc=0 includes existing origin revocation/receipts/backlog, recruitment ordering/rollback/ storage/retirement/scope controls;188passed/0failed/0ignored. Successful runner stops/removes only run-28moe1sm; prior failed run-2m1o3o8f retained. Native census rc0/handoff: OK, all waits consumed. cargo fmt -p reasonbraid-server0.
- [x] **LOCKSTEP / NEXT** — owning tree/frontier/index, MEMORY.md, profiles/ recruitment/blockers/building book and CI/artifact notes describe focused acceptance and remaining full/inspection qualification accurately. Derive review views; normal commit/brief0/clean precede already-authorized full cycle3.6.3.6 with fresh RAM headroom, unchanged guard and one-worker limits.

## 2026-11-06 — Consume the checkpoint's two profile-control failures after live boundary acceptance passes

`REASONBRAID-REPAIR-1253` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.5` · source: `docs/tasks/PEER-COLLAB.md`

clean425b540b checkpoint passes build, strict lint/Rust, Python and 23 PG targets; profiles186/2/0 stops04. Preserve full logs and stopped cluster; own current report/hidden-close fixture diagnosis and repair under3.11.

**Limits:** stopped full checkpoint, no demo/later PG or05–08 qualification. Original native Worker and two Python causes stay open; no publication waiver. Browser acquisition succeeds in both stages without pin/timeout/retry changes.

**Documentation:** current

- [x] **ACTUAL RECEIPTS / REPRODUCE** —01 rc0/0.9s,02 rc0/516.4s, 03 rc0/226.6s,04 rc101/399.6s. Clean425b540b/skipped0; Rust131 summaries 1961pass/0fail/113ignored, Python1177tests/225.827s/OK, PG24summaries 581passed/2failed/0ignored. node_work29/0/0, including the repaired full-output boundary, passes in the full cycle. Profiles188 cases186pass/2fail/0ignored in52.78s. Actual receipts/full logs under target/checkpoint/ 20261106T154007Z-425b540b-8u9sbr8a/; per-log lengths/SHA256 and24 PG-log agreement consumed in target/checkpoint-retry_2026-11-06/cycle-_j4td271/ consumed-review.json. Guard completed/child_exit1, no RAM interruption.
- [x] **PINPOINT / NEW OWNERSHIP** — origin-bound identity control panics at profiles.rs5452 with fold outcome RowNotFound after trace invalid_command/ unknown work_kind. Its report builder is stale and lacks current attempt_id. Scope-bound control at recruitment_guards.rs1023 expects403, actual404 with code not_found/no call. Current close source visibility branch and published recruitment.md conceal hidden calls. Repair3.11 owns full contract comparison and focused repair, without changing semantic/scope/visibility production gates.
- [x] **NO REGRESSION / CLEANUP** — native guard1121 samples47.69719441731771– 86.87674204508464%, no stop. Both pinned browser receipts complete/reap all children: mac-arm64-xxstx1iu command0/payload retired; mac-arm64-51g7_d0_ command101/evidence retained. PG run-2m1o3o8f runner state stopped and all tool waits consumed. Native census rc0/handoff: OK; retain its failure log, cluster and browser payload, no manual cleanup or source changes during run.
- [x] **LOCKSTEP / NEXT** — tree/frontier/index, MEMORY.md, blockers/building and CI/artifact notes reflect the actual stopped scope, successful in-cycle boundary proof and next fixture owner. Normal result commit/brief0/clean precede3.11 source edits; existing authorized cycles continue afterward.

## 2026-11-06 — Confirm current pinned-browser acquisition readiness without changing its contract

`REASONBRAID-REPAIR-1252` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.10` · source: `docs/tasks/PEER-COLLAB.md`

existing ci_browser.py --verify-only acquires the official pinned archive on its first attempt, validates checksum/layout and executable version, reaps both children and retires its own payload. Next authorized complete clean cycle3.6.3.5 is active after normal commit and fresh native headroom.

**Limits:** version-only acquisition readiness, no rendering/PG/demo/full checkpoint qualification. The earlier DNS/connect timeouts are not causally explained or repaired by a later success. No code/pin/timeout/retry/cache/profile/host change. All three original causes/publication remain open; cycle authority persists.

**Documentation:** current

- [x] **ACTUAL READINESS** — native project-env ci_browser.py --verify-only rc=0; guard completed/child_exit0. Evidence target/browser-readiness_2026-11-06/ probe-3v5ce9s1/consumed-review.json and full bank.log. Actual browser receipt target/ci-browser/mac-arm64-lgjvq86n/browser.json records download0/73539ms on attempt1/offset0 and version0/80ms; all children reaped. Archive191016009B, SHA2561f701ef60757c63c6ccf98afaf28291dd0c8d1457d3d738e81fd62201c230ad0; layout675entries/5links/375683518expandedB, exact153.0.8010.36 version verified.
- [x] **NO REGRESSION / CLEANUP** — existing pins and bounded3-attempt/300s download/10s connect contract unchanged; no cache reuse or alternate runtime. Successful payload retirement recorded by runner. Native census rc0/handoff: OK; all waits consumed. This is fresh external availability evidence, not a product repair or substitute for the stopped checkpoint's missing stages.
- [x] **LOCKSTEP / NEXT** — tree/frontier/index, MEMORY.md, blockers/building book and CI/artifact notes distinguish current readiness from full verification and unknown historical cause. Normal commit/brief0/clean precede3.6.3.5; fresh RAM headroom and unchanged guard/one-worker limits still apply at launch.

## 2026-11-06 — Preserve clean checkpoint stopped before PostgreSQL by browser acquisition timeouts

`REASONBRAID-REPAIR-1251` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.4` · source: `docs/tasks/PEER-COLLAB.md`

complete clean2647bb38 checkpoint passes build, strict lint/Rust and Python;04 browser acquisition exhausts three native DNS/connect timeout attempts before launching PG/demo. Own bounded official readiness under3.10 before another expensive complete cycle.

**Limits:** full checkpoint failed; no PG/demo or05–08 result. The earlier focused boundary29/0/0 remains focused only. No RAM cause, browser-code defect or root cause of the external timeouts established. All three older causes/publication stay open; existing checkpoint/repair-cycle grant remains valid.

**Documentation:** current

- [x] **ACTUAL RECEIPTS / REPRODUCE** — clean revision2647bb38/skipped0, 01 rc0/1.1s;02 rc0/600.3s;03 rc0/303.1s;04 rc2/33.4s. Full log consumption: Rust131 summaries1961passed/0failed/113ignored; Python1177tests/302.111s/OK. Evidence target/checkpoint/20261106T145342Z-2647bb38-lp5ea48u/; length/SHA256 summaries in target/checkpoint-retry_2026-11-06/cycle-df03rtl0/ consumed-review.json. Native guard completed/child_exit1, not a RAM stop.
- [x] **PINPOINT / OWNERSHIP** — full04 log reports two Resolving timed out after10003/10002ms and one Connection timed out after10002ms. Browser receipt mac-arm64-hss8iutp records three completed/reaped download children, exit28, offsets0, no version or test-command child. Small bounded readiness3.10 owns current external availability evidence; no arbitrary timeout increase/retry expansion or product assertion weakening is inferred from network refusal.
- [x] **RESOURCE / NO REGRESSION** — source remains frozen during the entire run; native memory912 samples39.84107971191406–88.02693684895833%, unchanged trend guard. Initial three readings72.15/72.64/69.51% have6.56–7.32GiB available. Successful02 browser mac-arm64-cdxd84cw verifies the pin/version, reaps every child0 and retires its payload. Failed04 evidence retained; no PG cluster launched. Native census rc0/handoff: OK, all tool waits consumed.
- [x] **LOCKSTEP / NEXT** — frontier/index, MEMORY.md, blockers/building book and CI/artifact notes record the newest stopped scope and readiness owner. Normal result commit/brief0/clean precede3.10 probes. Existing cycle grant remains; prior quiet window is released and future jobs need fresh headroom.

## 2026-11-06 — Prove maximum-result domain acceptance and observe the actual oversized HTTP refusal

`REASONBRAID-REPAIR-1250` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.9` · source: `docs/tasks/PEER-COLLAB.md`

current-wire maximum-output report must produce one stored contribution containing every bounded output byte. A concurrent bounded raw HTTP reader requires an actual422 for a small malformed frame and413 for an oversized body; a write error cannot pass. Remove obsolete work_kind from this positive and adjacent NUL-refusal fixture; retain intentional unknown-field negative corpus.

**Limits:** focused live node_work verification only; full clean checkpoint pending under3.6.3.4. Production body/auth/budget/output limits, transports, dependencies and profiles unchanged. All three original causes and publication remain open.

**Documentation:** current

- [x] **ROOT CAUSE (WHY + WHERE)** — run_pg_tests.py node_work on native host, one worker/thread under unchanged RAM guard, first retains stale work_kind while adding the domain assertion: rc=101, test result: FAILED. 28 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in33.28s. Strong assertion sees0contributions instead of1, matching server unknown-field refusal. Evidence target/result-boundary-repair_2026-11-06/red-ywlug0ef/; retained stopped PG run-xw_0whdr and original full-checkpoint run-eajwek0g.
- [x] **FIX** — EventReceipt.accepted proves transport recording, not domain acceptance. Valid current reports omit work_kind. Assert one thread.contribution_submitted with exactly MAX_OUTPUT_BYTES and every byte1. The oversized request can be refused while reqwest is still writing its body, so observe the HTTP response independently using concurrent bounded read/write. Small malformed422 distinguishes JSON validation from the overlarge413 path.
- [x] **HELPER DEFECT OWNED / RESOLVED** — first raw-reader probe28/1/0, 45.25s, child101 observes EOF before headers after a completed write. Its async move owns/drops OwnedWriteHalf too early. Tokio's public contract says dropping it shuts down the write direction; retain it outside the borrowed outgoing future until the response is read. No leaked task or forgotten half. API reference: https://docs.rs/tokio/latest/tokio/net/tcp/struct.OwnedWriteHalf.html. Evidence green-m751ye3m/ and stopped run-75ytsjd8 remain intact.
- [x] **ADDRESSED (verified)** — final identical live run_pg_tests.py node_work rc=0, 29passed/0failed/0ignored/0filtered in35.30s, including full contribution, actual422/413, NUL refusal and intentional work_kind negative. Evidence target/result-boundary-repair_2026-11-06/green-final-a89x1ngs/; entire raw logs and actual receipts consumed, length/hash summaries in consumed-review.json. Successful PG runner stops/removes only its run-7zz2zwb1 workspace. No production or Cargo change; formatting and normal mandatory hooks retained.
- [x] **NO REGRESSION** — same final run_pg_tests.py node_work reports test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in35.30s. Existing neighboring live controls and explicit invalid-field corpus remain green; full broader verification is separately owned by3.6.3.4.
- [x] **LOCKSTEP / NEXT** — tree/frontier/index, MEMORY.md, boundary/blockers/ building book and CI/artifact notes state focused acceptance and pending full verification. Derive book review pages; normal commit/brief0/clean precede authorized full cycle3.6.3.4 after fresh headroom. Prior quiet window released; request another only if resource conditions require it. No old-cause closure.

## 2026-11-06 — Consume the live largest-result failure and own its invalid positive oracle

`REASONBRAID-REPAIR-1249` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.3.2` · source: `docs/tasks/PEER-COLLAB.md`

execute the clean c092ae23 checkpoint in the confirmed quiet window. Build, strict lint/Rust and Python pass;04 stops on the live node_work largest-result control. Preserve its full trace, cluster and node fixture; own independent HTTP413 and positive-domain evidence repair under3.9.

**Limits:** failed checkpoint, no demo, later PG or05–08 qualification. Standard Rust ignores113 declared cases, including the unresolved native Worker case. All three original causes stay open; passing Python does not establish their discarded causes. No RAM/transport root cause or publication waiver inferred. Quiet window released after stop; cycle/repair authority remains valid.

**Documentation:** current

- [x] **ACTUAL RECEIPTS / REPRODUCE** — native guard completes/child_exit1; checkpoint stops04 on clean c092ae23 with skipped0.01 rc0/1.7s;02 rc0/521.1s; 03 rc0/253.1s;04 rc101/353.9s. Rust131 summaries1961passed/0failed/113ignored; Python1177tests/252.478s/OK. Twelve PG summaries243passed/1failed/0ignored; node_work28/1/0 fails the_largest_result_a_node_can_produce_is_accepted. Full actual failure: target/pg-tests/run-eajwek0g/command-12.log.
- [x] **PINPOINT / NEW OWNED FINDING** — negative branch at node_work's largest-result control expects ChannelError::Server413, but receives ChannelError::Http/BodyWrite/OS32 BrokenPipe. That error alone establishes no HTTP response. Separate positive trace records invalid_command/unknown work_kind, yet receipt.accepted passes. Source builder still includes that obsolete field; transport acknowledgment is not domain contribution proof. Repair3.9 owns diagnosis and strong independent oracles, without accepting arbitrary transport failures or weakening production body/auth/budget limits.
- [x] **EVIDENCE CONSUMPTION** — tracked consume_pg_cycle.py exits0 after reading all four complete logs/receipts and twelve PG logs. The per-command summary sequence equals combined04 output; every raw log length/SHA256 is saved in consumed-review.json. Native memory1105 samples range45.7763671875– 81.3608169555664%, no RAM interruption. Evidence roots: target/checkpoint/20261106T140245Z-c092ae23-x6_wj66z/ and target/checkpoint-retry_2026-11-06/cycle-3pmmwfzy/consumed-review.json.
- [x] **NO REGRESSION / CLEANUP** — source remains fixed throughout the run. Both browser receipts verify the pinned version/hash and reap every recorded child;02 command0,04 command101. PG receipt says stopped; native census exits0/handoff: OK, five inherited-cwd/zero-handle advisories only. All tool waits consumed. Keep stopped run-eajwek0g and largest-01a1b13c-81d0-7490-b727- 646fb49abdec evidence. Window release announced14:22UTC after14:21:36 stop; future memory-intensive commands need fresh headroom, no other jobs changed.
- [x] **LOCKSTEP** — tree/frontier/index, MEMORY.md, blockers/building and adapter-boundary book, CI/artifact notes expose the actual failed scope and positive-control gap. The task's single record derives the review view. Normal commit/brief0/clean precede3.9 source changes; authorized cycles continue after focused repair without another diagnostic-order question.
