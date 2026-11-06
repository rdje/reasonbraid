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

## 2026-11-06 — Reopen the confirmed quiet window with verified native headroom

`REASONBRAID-REPAIR-1248` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.3.1` · source: `docs/tasks/PEER-COLLAB.md`

consume the director's try-now go-ahead at13:55UTC and verify restart headroom. Activate the next complete clean cycle under3.3.2, retaining unchanged native guard/entrypoint, one build worker/test thread, original causes and publication limits. Record window13:55:08–15:25:08UTC, ending earlier on completion/stop, before launching the clean committed attempt.

**Limits:** readiness only, no new checkpoint, causal fix or full qualification. Three preflight readings establish observed current headroom, not a guarantee about future load or unobserved peaks. Monitor the existing guard and release the window on completion/stop; extension requires an explicit director answer.

**Documentation:** current

- [x] **AUTHORITY / GIT STATE** — director says try now after the deferred window hold. Initial Git is clean2bdd826a/main ahead48; no user changes or unresolved owned job from the previous run. Current cleanup05:33UTC remains less than24hours old. Existing checkpoint/repair cycle authority persists.
- [x] **NATIVE PREFLIGHT** — project_env.py Python calls native_memory three times two seconds apart; actual native command exits0/HEADROOM_READY True. At13:55:12–16UTC total25769803776bytes, available9823387648/9446768640/ 9726377984bytes, exact used61.88023885091146/63.341712951660156/ 62.25668589274088%, pressure1 throughout. All meet≤80% and≥5GiB. Guard takes fresh launch observations and retains its raw ongoing samples.
- [x] **PLAN / NO REGRESSION** — no code, test, guard, profile or dependency change. Use the existing eight-step checkpoint on a new clean revision, without --from/--allow-dirty/source shim. Prior RAM-interrupted evidence is untouched; no old cause or partial result is promoted by readiness.
- [x] **LOCKSTEP** — resource/cycle owner, frontier/index, MEMORY.md, blockers book and CI/artifact instructions reflect the explicit window and active next attempt. This record derives review views; normal commit/brief0/clean and fresh launch headroom precede the memory-intensive job.

## 2026-11-06 — Consume the RAM-interrupted checkpoint and preserve the deferred quiet window

`REASONBRAID-REPAIR-1247` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.2` · source: `docs/tasks/PEER-COLLAB.md`

launch the first renewed complete clean cycle on a44e21ee through the existing guard/entrypoint with one worker/thread. The actual RAM trend stops the held group during02 browser setup; consume the interrupted scope and partial receipts without inventing terminal statuses. Own the resource restart under3.3, retaining the broader checkpoint-cycle grant.

**Limits:** interrupted checkpoint, no full or Rust-test pass. Only01 has a completed receipt;02 has no completion receipt/test result,03–08 are unrun. All three original intermittent causes/publication obligations stay open. No project/job/OS cause for global memory growth is inferred. The director will arrange a later quiet window and explicitly say when to proceed.

**Documentation:** current

- [x] **ACTUAL STATUS / ROOT CAUSE OF STOP** — guard exits1 with reason ram_rising_above_90/child_exit-15 at06:27:04UTC. Its final three exact used fractions are90.11497497558594%,90.28174082438152%,90.31575520833333%. The independent Fraction comparison in consume_ram_cycle.py confirms all three strictly above90 and increasing. These observations explain this guard stop only, not an original test failure or unobserved instantaneous peak.
- [x] **RECEIPTS / EVIDENCE CONSUMPTION** — tracked reader exits0, consumes actual01-build rc0/2.4s and still-null driver result/stopped_at.02 log shows strict lint17.05s, completed test compilation and browser launch; no captured test-start/summary marker. All78 raw RAM samples are retained, observed range 80.71657816569011–90.31575520833333%. Raw custody: target/checkpoint/20261106T062546Z-a44e21ee-jem7b9ew/ and target/checkpoint-retry_2026-11-06/cycle-hxarlnwc/consumed-review.json. Logs:01-build72bytes/SHA256be39fb1269045488715d9cc2224ac25f9e05f1c677aba9bc7c4eb0e81d150a50; 02-check13385bytes/SHA2567e797d90f76a72b95a8bd48537bcee4952bf40c9e4e26f03d09259f382ecb09d.
- [x] **CLEANUP / RESOURCE BLOCKER** — native census exits0/handoff: OK, five inherited-cwd/zero-handle advisories only. Browser receipt at target/ci-browser/mac-arm64-3x73tf__/browser.json still says download-started with no terminal status; keep it and the partial archive, infer no reaped child status. After all owned jobs end, three native readings still rise 88.74867757161458→89.7198994954427→90.8254623413086%; raw post-stop-memory.json is retained. No own workload remains to reduce; other projects are untouched.
- [x] **DIRECTOR RESOURCE HOLD / NO REGRESSION** — request an immediately after-confirmation quiet window up to90minutes,5GiB unused/stable≤80 under RAM§23. The director selects a later time and explicitly says they will let us know when to proceed. Wait for that go-ahead and verified headroom; no further checkpoint/tests. Cycle authority remains valid. No code, guard, profile, timeout or input changes occurred during/after this interrupted run. All native tool waits are consumed; only result-record handoff work remains.
- [x] **LOCKSTEP** — task/frontier/index, MEMORY.md, blockers/building book, CI/artifact instructions preserve interrupted status, missing receipts and the explicit later-window hold. The single record derives the review view; normal commit/brief0/clean/native handoff precede waiting. No publication or original-cause closure is promoted by this interrupted observation.

## 2026-11-06 — Record granted checkpoint and focused-repair cycles until a clean pass

`REASONBRAID-REPAIR-1246` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.3.1` · source: `docs/tasks/PEER-COLLAB.md`

consume the director's explicit Granted response to R1245's broader request. Activate complete clean checkpoint/repair cycles until a full pass, keeping all three older intermittent causes open. Own first renewed run3.2; retain unchanged native guard/entrypoint, one worker/thread and fresh custody.

**Limits:** authorization/preparation only, no new checkpoint result, causal closure or publication waiver. Prior single-attempt6.2 remains consumed. Each newly exposed failure still needs its own narrow focused repair and normal commit before another full run. No repeated confirmation for cycles.

**Documentation:** current

- [x] **AUTHORITY / ISSUE** — the director answers Granted to the concrete proposal to rerun the complete checkpoint after each focused repair until it passes, with the three original failures open. Initial Git is clean3696de10/ main ahead46; no conflicting user change. Both prior fixture failures have committed20-test focused GREEN; a full clean run remains necessary.
- [x] **PLAN / NO REGRESSION** — retain existing eight-step stop-on-failure driver, current above90_three_increasing_v1 memory guard and held-child cleanup. Each attempt starts from a new clean reviewed revision and owns fresh exclusive cycle-* custody. No --from, --allow-dirty, skipped assertion, timeout increase, source shim or original-cause inference. No code, test, dependency, guard, source pin or runtime profile changes in this unit.
- [x] **LOCKSTEP** — tree/frontier/index, MEMORY.md, blockers book and CI/ artifact instructions now reflect the renewed grant and precise first-run command. This record derives review views; normal hooks/commit/brief0/clean precede launch. Actual guard receipts and full command logs remain required.

## 2026-11-06 — Model fresh fixture admissions with new delivery cursors

`REASONBRAID-REPAIR-1245` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.8` · source: `docs/tasks/PEER-COLLAB.md`

cached-decision replay and frozen host-budget fixtures now accept an explicit delivery cursor; their changed admissions advance1→2 as the actual server does. Initial fixture deliveries retain1. Existing replay completion, epoch/TTL/refusal and frozen-binding/deadline/limit assertions are preserved. Correct node-channel's stale Worker-integration-pending paragraph.

**Limits:** test/doc repair with focused package-graph controls, not production behavior changes, a new complete checkpoint, original-cause closure or publication authority. All three original failures remain open; the single full-run grant was consumed by6.2. Broader diagnostic-order decision is6.3.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE** — exact clean65419997 full02 log captures both CorruptState retry-admission/conflicting-authorization failures before their intended assertions. Fixture helpers hardcode cursor1 while changing decision/reservation. Journal retry_admission::record compares same-cursor Snapshot facts and refuses that conflict. Owned server authority/node_admin.rs independently calls next_cursor_in_tx when plain replay refreshes the decision. Thus the fixtures, not the journal's gate, disagree with the real producer. Original two retained fixtures and immutable failure log remain named in6.2.
- [x] **FIX / ADDRESSED (verified)** — seed_command_at accepts server_cursor; replay alone uses2, initial/skew cases explicitly use1. Host command_at_cursor keeps ordinary helper1 and uses2 only for the fresh frozen-parent admission. Actual native guarded cargo test -p reasonbraid-node --locked --test worker_cached_decision --test host_budget -- --test-threads=1 exits0: host_budget6passed/0failed/0ignored and cached_decision14passed/0failed/0ignored, 11.48s compile then0.34/0.40s tests. Guard completed/child_exit0; full2099byte log/SHA256994e2b09c774292034b61abfe4b6863ed8a6524dbe9a2ce1ceb1cde0fbd0e0ff and receipt under target/fixture-cursor-repair_2026-11-06/focused-8ef6x78a/.
- [x] **NO REGRESSION / FOCUSED CHECK** — both directly affected targets cover existing expiration/epoch/skew/budget/refusal/frozen/atomic/race/restart cases without assertion or timeout changes. git diff --name-only HEAD -- crates/ names exactly these two fixture files; production and journal controls stay byte-identical. The preceding complete Rust log already passes duplicate_stale_conflicting_and_incomplete_deliveries_grant_no_credit; its unchanged inputs need no extra regression bank. cargo fmt -p reasonbraid-node exits0. No full-workspace or ignored native-task runtime claim is inferred.
- [x] **STATIC SOURCE REVIEW** — after GREEN, enumerate hashes across the reviewed407-input record: exactly these two test files moved,405 unchanged. Persist full diff and old/new hashes in source-premise-review.json beside the focused receipt; assert JSON changes only those two digest values. Actual check_guest_action_premises.py exits0/GUEST-ACTION-PREMISES: OK/407 inputs, static drift only/no runtime permit. Profile and qualification owners unchanged.
- [x] **LOCKSTEP** — node-channel, blockers/building book, CI/artifact notes, task/frontier/index and MEMORY.md distinguish focused repairs from pending complete verification. Further diagnostic-order proposal is durable under6.3; no extra full run starts under the consumed grant. Derived book/render and normal commit/brief0/clean/native handoff finish this leaf before the decision.

## 2026-11-06 — Consume the granted checkpoint and own two fixture cursor repairs

`REASONBRAID-REPAIR-1244` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.2` · source: `docs/tasks/PEER-COLLAB.md`

execute the single director-granted clean checkpoint on65419997, through unchanged native guard/entrypoint with one worker/thread. Stop02 on actual cached-decision and host-budget fixture conflicts; retain every log, native receipt and failing fixture. Own their coherent repair under3.8.

**Limits:** failed checkpoint, not a partial/full pass. Steps03–08 do not run. All three original native/Python causes stay open and are not attributed to these two failures. The single diagnostic attempt is consumed; no further clean-run or publication waiver is inferred. Production stays unchanged.

**Documentation:** current

- [x] **REPRODUCE / ACTUAL STATUS** — actual guard tool exits1 with completed/ child_exit1; checkpoint summary records clean65419997, skipped0, stopped02. 01-build rc0/29.7s;02-check rc2/917.7s after formatting/strict lint complete. Full Rust bank gives131 summaries,1959passed/2failed/113ignored. Both failures report retry admission observation/conflicting authorization under one cursor: a_replayed_decision_dispatches_however_old_the_first_delivery_was and host_budget_holds_are_finite_atomic_frozen_and_restart_conservative.
- [x] **ROOT CAUSE / OWNERSHIP** — full02 trace pinpoints fixture helper worker_cached_decision.rs seed_command_at hardcoded cursor1 despite a new decision, and host_budget.rs command hardcoded1 while changing reservation/ decision in its frozen-scope case. Journal retry_admission::record refuses that same-cursor descriptor conflict. Independent owned server producer authority/node_admin.rs allocates next_cursor_in_tx when refreshing a plain replay. Existing accepted causal contract also distinguishes new replay from same-cursor retransmission. Repair3.8 owns test-only alignment plus the stale node-channel integration-pending paragraph; no production weakening proposed.
- [x] **ADDRESSED / EVIDENCE CONSUMPTION** — tracked consume_november6.py exits0, reads both complete logs/receipts/summary and all928 raw native memory samples, validates exact two failure names, child exits, clean revision and unchanged log identities. Logs:01-build178bytes/SHA2566b287f70be21c5dc309e8a0cbcc07a15d0a8864a55ffb55f44591c5c4d6ac109; 02-check223715bytes/SHA2567941b1624bc89fb4587da25555902cdabd175a21fce94614ed7701afdfcd055d. Observed used-memory range57.68–83.30%; no claim about unobserved peaks or RAM causality. Evidence: target/checkpoint/20261106T054433Z-65419997-xvemgjqi/ and target/checkpoint-retry_2026-11-06/retry-eeghl58u/consumed-review.json.
- [x] **NO REGRESSION / CLEANUP** — no source changes during the run; clean revision remains65419997 until result recording. Browser download/version children reaped0, command reaped101; pinned version/hash verified in target/ci-browser/mac-arm64-j_p5jqdd/browser.json. Failed browser and test evidence retained, no manual deletion. Native census exits0/handoff: OK, five inherited-cwd/zero-handle advisory sessions only; every tool wait and held child consumed. Original failure fixtures are named in repair3.8.
- [x] **LOCKSTEP** — tree/frontier/index, MEMORY.md, blockers/building book, CI notes and artifact instructions preserve the actual failed scope and new fixture owner. Derived book and normal commit/brief0/clean precede3.8 edits. No original defect, full verification or publication is promoted by this record.

## 2026-11-06 — Record the granted single clean checkpoint and preserve unresolved causes

`REASONBRAID-REPAIR-1243` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.6.1` · source: `docs/tasks/PEER-COLLAB.md`

the director answers Granted to CLEANUP0011's concrete proposal. Activate one native guarded complete clean checkpoint under6.2 before native cause7.2.2 is resolved. Preserve all three original defects and publication requirements; only diagnostic order changes. Save the exact fresh-custody launch command with one Cargo worker and one test thread before execution.

**Limits:** preparation and authorization only; no checkpoint started or passed, causal repair, defect closure or publication waiver. The existing guard's outer diagnostic receipt cannot replace the checkpoint's eight receipts.

**Documentation:** current

- [x] **REPRODUCE / AUTHORITY** — consume the director's explicit Granted response to the proposed single guarded clean checkpoint with all three failures open. Git initially reports cleanfcf42197/main ahead43; no conflicting user changes. Record the permission before creating checkpoint evidence.
- [x] **ROOT CAUSE / PLAN** — read existing run_checkpoint.py eight-step, clean-revision/stop-on-first-failure contract and run_guarded native-memory/ held-child cleanup contract. Retain above90_three_increasing_v1 unchanged, original command/flags/assertions and fresh exclusive same-volume custody. Native native_memory preflight exits0 with valid byte counters/pressure1 and sufficient headroom for the single-worker run; launch takes its own three fresh observations and retains every sample. No other project's job changes.
- [x] **ADDRESSED / NO REGRESSION** — changes are execution ownership and documentation only. No production/test/dependency/guard input is modified. The exact command has no --from, --allow-dirty, skip or source shim. An actual stopped result remains a failed checkpoint, with new failures owned before further work. Native Worker and both Python causes remain explicitly open.
- [x] **LOCKSTEP** — owning tree/frontier/index, MEMORY.md, blockers book and CI/artifact instructions now reflect the granted diagnostic order. This record derives the book's review view. Normal hooks/commit and empty untracked brief/clean tree precede execution; no repeated permission request is needed.

## 2026-11-06 — Consume bounded native cause capture and preserve the unresolved blocker

`REASONBRAID-REPAIR-1242` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.7.2.1` · source: `docs/tasks/PEER-COLLAB.md`

execute the parent7.2's previously committed at-most20-case stop-on-first-failure plan on clean b2e41e8a. Each exact original native Worker success control runs sequentially with the qualified task image5aff2e1d, one build worker/test thread and the above90_three_increasing_v1 guard. All20 pass; the original failure remains unreproduced and unclassified.

**Limits:** diagnostic observations, not a fix, statistical reliability claim, complete CI or publication permission. No source/cut/load changes during the run. A controlled policy refusal verifies the preceding diagnostic fix but is not retrospectively assigned to the native failure. Original native cause and both original Python causes remain P1; full3.6/publication are blocked.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE LIMIT** — exact native bank on committed b2e41e8a returns0/completed_unreproduced:20 actual attempts/20passes/0failures. Each full log identifies exactly the original task_worker_original_goal_has_one_attempt_terminal_and_delivery case, 1passed/0failed/0ignored/164filtered. The historical failing native fixture retains one dispatched attempt/no event but not its discarded original cause; successful repetitions cannot recover that lost custody or prove its root.
- [x] **ADDRESSED (diagnostic ownership only)** — consume all20 actual guard receipts and complete UTF-8 logs, compare each command/receipt with execution.json, require the actual one-test positive result and retain each byte count/SHA256 in review.json. Result reader exits0: CONSUMED20 exact logs/receipts,20passes,0failures; source/revision/clean tree unchanged. Raw root: target/replay-repair_2026-11-05/clock-domain-u3msffm_/ task-cause-bank-5f1yzvip/. execution.json is now completed_unreproduced_consumed; no runtime cause or RAM attribution inferred.
- [x] **NO REGRESSION / SOURCE AND CLEANUP** — driver confirms same_revision, same_source and clean_after all true; every child reason completed/exit0, no RAM guard interruption. Exact source/cuts/image choice remain unchanged. Independent native bash scripts/check_no_background_jobs.sh exits0: handoff: OK — no project-owned background job is running,6 inherited-cwd sessions with0 repo handles are advisory only. Native census log retained in the bank root. All native tool waits consumed; no source variant, native fixture job or checkpoint remains in flight. No production change in this unit.
- [x] **LOCKSTEP** — split the already-owned parent plan into consumed diagnostic child7.2.1 and blocked causal-repair child7.2.2. MEMORY/frontier/ index, blockers/adapter book, CI/building/artifact notes preserve the actual missing evidence and exact resume trigger. No historical error is closed by a later pass; no qualification status or publication waiver is promoted. This single record derives review views; normal hooks/final census follow.

## 2026-11-06 — Preserve nested task preparation causes in Worker diagnostics

`REASONBRAID-REPAIR-1241` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.7.1` · source: `docs/tasks/PEER-COLLAB.md`

when task completion is unverified, Worker borrows the original serial/preparation/control/process cause rather than displaying only an empty serial error vector. A retained preparation first_error precedes later cleanup errors. Existing serial error presentation and bounded1024-character/NUL sanitation remain intact. Unknown custody, grants, cuts and accounting do not change; no new operation or report is created by formatting an error.

**Limits:** diagnostic propagation only. The controlled policy/certificate alias is not assigned retrospectively to the original native success failure. Parent7/original native cause7.2 remains P1 before full3.6; both original Python causes/publication obligations stay open. No actual VM/provider work is started by the controlled pre-child refusal, no refund or runtime permit is inferred.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE (WHY + WHERE)** — actual baseline ba771342 formatter with the new pre-child policy alias control exits101:0pass/1fail/ 164filtered,0.09s after26.35s compile. Message is original task completion unverified: []. Protected broker preparation rejects provider/certificate alias with its existing InvalidInput cause. task_serial/run.rs retains it under Preparation while task_work returns empty outer errors; Worker previously inspected only the empty serial vector. Exact baseline variant is consumed and proposed source restored by finally, hash/restore_required false verified. Evidence: task-preparation-cause-red/{variant.json,run/bank.log} beneath target/replay-repair_2026-11-05/clock-domain-u3msffm_/.
- [x] **ADDRESSED (verified)** — actual native cargo test -p reasonbraid-node --test worker_delivery guest_native::task_worker_diagnostics:: task_worker_preserves_nested_preparation_cause_and_original_custody --locked -- --exact --ignored --test-threads=1 --nocapture exits0:1passed/0failed/ 164filtered,0.09s after16.76s compile. The original fixed guest broker preparation refused cause survives; repeated polls return the same message. One original dispatched attempt, full parent charge, no event/VM output and recovery to one outcome_unknown remain asserted. Full log/receipt completed/0 under task-preparation-cause-green/. No successful completion is manufactured.
- [x] **NO REGRESSION / FOCUSED CHECK** — existing original canceled-tick control exits0:1passed/0failed/164filtered,0.41s, completed/0 in task-existing-first-cause-control/. Its source is byte-exact HEAD. Initial ENOENT assertion on that control was invalid: original output already retained serial Io(UnexpectedEof), not empty preparation cause. Two failed exploratory logs task-first-cause-red/ and task-first-cause-green/ are retained, the bad assertion fully removed, and neither is promoted to the valid RED evidence. cargo fmt -p reasonbraid-node --check exits0; actual premise checker exits0, 407 reviewed inputs,3changed/new/404unchanged, fixed profile/owners retained. ACTION-BOUNDARY production check exits0, all function fingerprints unchanged. task-diagnostic-source-review.json records scope/limits; no runtime permit. All native waits consumed and no temporary variant remains active.
- [x] **LOCKSTEP** — adapter-boundary and blockers book plus task artifact guide distinguish the fixed diagnostic loss from the unresolved native cause. The task frontier/index and MEMORY advance7.2, preserving full3.6 and original Python obligations. Existing canonical operator task contract is clarified; this single record derives review views. No qualification status is promoted.

## 2026-11-06 — Use causal admission observations for Worker retry membership

`REASONBRAID-REPAIR-1240` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.2.3` · source: `docs/tasks/PEER-COLLAB.md`

Worker reads cached admission/count from Journal::retry_context and no longer filters attempts against an estimated cross-clock date. Handshake and poll establish conservative legacy/rollback high-water floors before replay journaling, including commands absent from an empty response. Activate both archived independent regressions; prior refusal history remains intact.

**Limits:** focused causal fix, not a full checkpoint pass. Checked clock conversion remains for TTL/reservation/deadlines; retry verdict, epochs, schedulability, reservation/local cap and unknown-outcome duplicate-risk gates are retained. Fake adapters demonstrate counting, not paid spending. New P1 native task-cause diagnosis3.7 precedes complete clean3.6; both original Python causes/publication obligations remain open. No SDK/action profile selection, central budget, refund or inherited runtime permit follows.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE (WHY + WHERE)** — R1238 actual independent-final-red/ exits101:0pass/2fail/3filtered,0.17s. Worker formerly classified local attempt.updated_at against correction.local_time_at(decided_at). Valid ten-millisecond asymmetric RTT gives+4ms blocked fresh replay3versus4, or later-4ms unchanged admission4versus3. Symmetric same-history controls pass. Archived patch apply-check exits0 and the regular controls are now active; no original assertion is relaxed, ignored or replaced with a derived clock.
- [x] **ADDRESSED (verified)** — actual native cargo test -p reasonbraid-node --test worker_dead_letter --locked -- --test-threads=1 exits0:6passed/0failed/ 0filtered,0.28s after17.11s compile. Both independent clock-error regressions now pass. A genuinely newer admission permits4 while offset change alone leaves the original3-attempt bound exhausted. Three existing affected controls and the new two-ingress legacy control pass. completed/0 receipt/full output under target/replay-repair_2026-11-05/clock-domain-u3msffm_/worker-causal-green/.
- [x] **NO REGRESSION / FOCUSED CHECK** — six controls retain terminal refusal dedup, controlled replay and behind-server bound, add both independent histories plus actual handshake/poll legacy floors without bootstrap credit. Old attempts' states/dates remain unchanged. cargo fmt -p reasonbraid-node --check exits0. Reviewed7 source inputs,399 unchanged; actual premise checker exits0: GUEST-ACTION-PREMISES: OK —406 reviewed inputs/static drift only/no runtime permit. worker-source-premise-review.json records exact hashes and retained contracts. All native waits consumed; no RAM interruption inferred. A targeted schema expectation search also found four integration assertions still expecting15; only those current-schema labels are corrected to16. Their whole collections remain unrun until3.6. Full feature verification is deferred explicitly to3.6, not repeated here.
- [x] **LOCKSTEP** — checked-clock and causal-receipt canonical records, node-channel/node-journal/adapter-boundary/blockers book, LIVE_STATUS native limitation, building/CI limits and diagnostic artifact guide distinguish the historical RED/restored prototype from current integrated code. Close parent3.5/3.5.2 by completed causal-retry child evidence; MEMORY/frontier/ index advance new native diagnosis3.7.1 before full clean3.6. This single record derives review views; no publication waiver.
- [x] **REQUIRED SCOPED SOURCE REVIEW** — first normal commit rejects ACTION-BOUNDARY process/tick fingerprints; the gate correctly detects moved premises. action-worker-function-review.json verifies both original pins and byte-identical process prefix/remaining gates; tick differs only by the legacy floor observation. Original constructor/registry/custody/Drop stay unchanged. Selected original native task controls: canceled tick, current-thread Drop and local denial pass; first success setup fails because artifact selector was omitted. With documented qualified task image5aff2e1d, success then fails101: unverified completion/empty top-level errors,8.28s. Retained original fixture and exact logs remain. This new defect is owned immediately under3.7; no RAM cause or retrospective fix is inferred.
- [x] **SCOPED CHECKS / LIMITS** — existing direct owning-flow control passes 1/0/163filtered,6.27s. A post-join typed diagnostic variant passes three bounded success repetitions without reproducing the failure; original worker/task.rs restored byte-exact, restore_required false, all statuses consumed. These are diagnostic successes, not qualification. Exact restored-source native Worker success then passes1/0/163filtered,6.61s after28.02s compile. Only two reviewed function fingerprint strings update; guard logic/allowances/other pins equal. Actual unchanged ACTION-BOUNDARY production check exits0 and --self-test exits0: 20audit/3real-file/2struct/5census/33scope negatives plus capability mutation. Static review and four selected native lifecycle/success cases do not fix the untraced failure, prove full B3, or permit publication. Evidence roots: task-worker-scope/, task-worker-qualified/, task-owning-custody-diagnostic/, task-retained-cause/ and task-worker-restored/ under the same replay root. First native setup cleanup census reports handoff: OK; final native census remains required after commit. No diagnostic source variant remains active.

## 2026-11-06 — Persist causal retry observations and refusal retirements atomically

`REASONBRAID-REPAIR-1239` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.2.2` · source: `docs/tasks/PEER-COLLAB.md`

additive schema16 preserves original history and detects cache writes by earlier binaries. Atomic record_command stores ordered observations and retires only completed pre-dispatch refusals on a newer admitted cursor. Coherent retry_context reads cached admission and remaining count together. Legacy high-water floors grant no initialization credit and are per unknown writer generation; equal-value old updates are detected. Same/stale/conflicting deliveries cannot silently renew the retry bound or roll back authorization.

**Limits:** storage/API implementation only. Worker still uses the old counting path until2.3; original replay defect is not closed here. Known/unknown/paid attempts receive no retirement credit; no runtime permit, budget refund or inherited action qualification. Full clean3.6 and both original Python causes remain open. Affected schema-version assertions are aligned, not claimed run as whole collections. Earlier binaries remain unrepaired despite readability.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — R1238 independent-final-red/ retains actual two-control completed/101, fresh3versus4 and unchanged4versus3; symmetric histories pass. No measured offset is a causal membership oracle. The owned server plain administrative replay source assigns a new cursor while keeping authz_ref; descriptor/date inequality would miss an equal-date new event.
- [x] **ROOT CAUSE (WHY + WHERE)** — original Worker compares attempt dates with an estimated local cutoff. Journal previously retained no causal reset evidence. Schema/API implements the accepted design without redating history. First focused compile exits101 for a test temporary lifetime, corrected with a held payload. First six-control run exits101:5pass/1fail because the test's reader retained SQLite memory mode, no such table. Corrected to a genuinely independent read-only file connection, not a production migration change.
- [x] **ADDRESSED (storage scope)** — actual native cargo test -p reasonbraid-node --lib journal::retry_admission::tests --locked -- --test-threads=1 exits0:6passed/0failed/172filtered,0.14s after4.79s compile. Controls cover new/same/stale/conflicting/partial delivery, preserved physical rows/history, unknown/prepared/completed states, legacy ACK/server floor, equal-value old-writer generations, immutable audit, write-fault whole rollback, malformed cursors/foreign operation, independent reader and reopen visibility. Receipt completed/0 under journal-schema-green/; earlier logs retained under journal-schema/ and journal-schema-final/, all in target/replay-repair_ 2026-11-05/clock-domain-u3msffm_/. No RAM interruption or full CI inferred.
- [x] **NO REGRESSION / FOCUSED CHECK** — cargo fmt -p reasonbraid-node --check exits0. Explicit source-premise review covers10 changed/new inputs;396 others unchanged, fixed profile/scoped qualification owners retained. Actual checker exits0: GUEST-ACTION-PREMISES: OK —406 reviewed inputs, static drift only, no runtime permit. journal-source-premise-review.json records exact hashes and contracts. All native child statuses consumed; ordinary hooks remain active. Larger collections/full verification are deliberately deferred to3.6.
- [x] **LOCKSTEP** — node-journal schema/API examples, node-channel pending integration, building/CI qualification limits, canonical replay/legacy design, MEMORY/frontier/index align. Schema expectations/witness labels now16. This single record derives review views; no broad success is invented.

## 2026-11-06 — Prove both retry-window clock-estimation defects and select causal receipt repair

`REASONBRAID-REPAIR-1238` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.2.1` · source: `docs/tasks/PEER-COLLAB.md`

retain two independent dated-history regressions as an applicable patch and select additive schema/API then Worker delivery slices. Symmetric RTT controls distinguish the clock estimate from the histories. Restore runtime Rust source byte-exact after diagnostics; no production edit here.

**Limits:** confirmed retry defect remains P1, not fixed by the controlled fixture or this plan. Fake-adapter attempt counting is not paid provider spending. No full CI, original Python cause, publication or action-profile permission follows. Schema16/API2.2 and Worker2.3 are pending before full clean3.6.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — selected native positive control exits101: a_fresh_replay_rearms_refusals_inside_clock_estimation_error gets3 rather than4 with a valid+4ms midpoint estimate. Selected negative control exits101: a_later_clock_estimate_cannot_renew_the_same_admissions_retry_bound gets4 rather than3 after a later valid-4ms sample. Each failed fixture is retained. Final combined source run completed/101,0passed/2failed/3filtered,0.17s; actual output under target/replay-repair_2026-11-05/clock-domain-u3msffm_/ independent-final-red/. All child/process statuses are consumed.
- [x] **ROOT CAUSE (WHY + WHERE)** — Worker::process recomputes local retry membership from correction.local_time_at(cached.decided_at), then filters attempt.updated_at. Nine/one versus one/nine legs of a10ms same-clock RTT give+4/-4ms by the actual journal midpoint algorithm. Independently ordered receipts and attempts lie on opposite sides of that moving cutoff. Neither case derives its dates from ClockCorrection or changes the host clock.
- [x] **ADDRESSED (diagnostic/design only)** — keep histories identical and replace only emission samples with their symmetric midpoint/expected0: actual final control completed/0,2passed/0failed/3filtered,0.14s after4.43s compile. This discriminates estimate coupling from invalid histories or a general Worker failure. symmetric-variant-review.json records exact four replacements and verified restoration. The accepted causal-receipt design separates retry membership from TTL/reservation clock evaluation.
- [x] **NO REGRESSION / FOCUSED CHECK** — patch capture/hash and source restore tool exits0: runtime source exact HEAD, archived asymmetric patch unchanged, git apply --check passes. SHA256ef530e1835709ea97e30cbab183a68d83eed521d31d3af089c341ec2909e7ba4; regression-artifact-review.json retains the binding. No existing assertion is relaxed or new test ignored. No production Rust/source-premise input changes; existing source qualification is not promoted by the diagnostic. All waits consumed; normal book/hooks/final census follow. Future2.3 activates the regular regressions as part of its implementation.
- [x] **LOCKSTEP** — new canonical accepted design/INDEX, checked-clock record, node-channel/building chapters, CI notes, artifact guide, task frontier/index and MEMORY state both defects, actual positive controls and pending repair. The parent is decomposed into safe journal/API and consumer slices, with full verification separately3.6. This single record derives book review views.

## 2026-11-06 — Make synthetic replay clocks explicit while retaining the original estimate-boundary defect

`REASONBRAID-REPAIR-1237` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.1` · source: `docs/tasks/PEER-COLLAB.md`

construct synthetic replay/terminal decision timestamps in their configured server domain and force a positive30-second replay fixture offset. Retain an independent P1 owner for clock-estimation error at retry membership. Refine the initially owned parent3.5 into controlled fixture1 and causal repair2 before further changes; parent stays active.

**Limits:** original replay failure is NOT closed. The same-host stub uses UTC and a measured4ms offset can itself reclassify old attempts. Earlier claims of a fixture-only root cause are withdrawn. Client-derived fixture clocks cannot independently qualify estimation error. Production gates, host clock and timestamps/history are unchanged. Three P1 causes/full CI remain open.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — original immutable node.db review records decision22:26:09.191673, offset4ms, cutoff.187673 and old attempt updates .188143/.189670/.190820: count3, versus0 at the intended local instant. Hash stays identical, retained-review.json under target/replay-repair_ 2026-11-05/clock-domain-u3msffm_/. Stub handshake/poll source both use Utc::now; this is also evidence against the overstrong fixture-only diagnosis.
- [x] **ROOT CAUSE (controlled model only)** — forcing simulated+30seconds while stamping synthetic decision input in local terms creates a reproducible model mismatch: native selected replay exits101, left3/right4,0.03s. Original worker correctly subtracts its configured offset for retry history; exact source/read-only timestamps show why it counts those controlled old attempts. This does not attribute or repair the same-host estimate-error defect, which remains owned by3.5.2. Source blame places the old Utc::now fixture stamp at aa0b1de1c/2026-09-07; clock-snapshot contract is reviewed separately.
- [x] **FIX / ADDRESSED (fixture scope)** — fixture_server_now explicitly models the configured clock through checked conversion and states that it is not an independent estimation oracle. It dates initial/renewed synthetic decisions consistently, including the terminal-refusal fixture. Actual final native cargo test -p reasonbraid-node --test worker_dead_letter --locked -- --test-threads=1 exits0:3passed/0failed/0filtered,0.07s,2.94s compilation. Selected RED and final GREEN receipts are completed/101 and completed/0, with actual logs under red/ and green-final/; no RAM interruption inferred.
- [x] **NO REGRESSION / FOCUSED CHECK** — three directly affected controls verify controlled-clock replay, dedup-once and a behind-server retry bound. No production file changes. Explicit premise review updates only this owned integration-test hash after focused checks;401 other inputs/profile/scoped qualification owners are unchanged. Actual premise check exits0,402 reviewed inputs/static drift check only/no runtime permit. source-premise-review.json records limits. All native waits/children consumed; normal hooks/final census follow. Independent original-defect verification is explicitly still due.
- [x] **LOCKSTEP** — MEMORY/index/frontier advance3.5.2, keeping parent3.5 and full verification3.6 open. Checked-clock canonical record, node-channel book, building chapter, CI notes and artifact guide distinguish configured-clock tests from the unresolved measured-clock boundary. This single record derives generated review surfaces; no successful fixture is promoted to causal repair.

## 2026-11-06 — Complete the daily artifact review and retain protected evidence

`REASONBRAID-CLEANUP-0011` · `PEER-COLLAB.4.4.11.7` · source: `docs/tasks/PEER-COLLAB.md`

execute the published read-only PG/browser/console censuses and required bin/log listings, including current target/cargo-build and legacy compiler roots. Preserve all artifacts; overwrite the latest-only cleanup record. Startup policy-source checks require no adopted-policy changes.

**Limits:** no deletion, storage-recovery claim, payload-integrity audit, causal repair, full checkpoint or publication qualification. All three original failure causes stay open. Existing native owner7.2.2 remains blocked; the concrete guarded diagnostic-order proposal needs a director decision.

**Documentation:** current

- [x] **REPRODUCE / ROOT CAUSE** — clock2026-11-06T05:28:01Z against the prior2026-11-05T01:45:10Z cleanup proves the daily review is due. Initial sandbox ps returns Operation not permitted; the owned native driver instead verifies its own exact process row before invoking public census tools. No unavailable process observation is promoted as absence evidence.
- [x] **ADDRESSED / FOCUSED CHECK** — native review.py exits0; all four child receipts exit0 with empty stderr. Complete receipt/log/list byte lengths and SHA256 values agree. clusters-dry.log contains380 population rows and380 KEEP dispositions, retirable0; its printed depth2 main/worktree stray scope is clear. Browser22/console18 retain2199124bytes, payload0/reducible0. All999 cache bin/log paths are retained (legacy incremental30/current incremental969), as are2610 top-level paths. roots.json explicitly records the absent optional current release root. Raw custody: target/cleanup_2026-11-06/; tracked command producer: docs/tasks/artifacts/peer-collab/cleanup_2026_11_06/review.py.
- [x] **NO REGRESSION / SCOPE** — read-only review has no retirement flags or removal operation; no original native/Python diagnostic evidence is modified. Claim policies are byte-identical; README neutral bodies agree after removing local adoption notes. Containment guide SHA256 remains8f77fa39c9bcb9cfc43166259a627a6ced64682030088400b727dccc5d674a53, matching the canonical adoption record. Other repositories remain read-only.
- [x] **BOOK CHECK** — project_env.py build_book_pages.py exits0 with CHANGE-VIEWS: OK; project_env.py mdbook build docs/book exits0 and writes the HTML book. The renderer's large-search-index warning is retained; no full checkpoint or API-reference qualification is implied by this focused render.
- [x] **LOCKSTEP** — latest-only cleanup record, building chapter, single task record, task index/frontier and MEMORY.md are synchronized. The checkpoint artifact's November6 proposal explains the current causal-order conflict and preserves all causes/publication obligations. Derived book, focused render, normal commit and final native handoff census follow before stopping.

## 2026-11-05 — Frame identity crash-test readiness independently of the single-thread test runner

`REASONBRAID-REPAIR-1236` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.4` · source: `docs/tasks/PEER-COLLAB.md`

put the ignored child's readiness marker on its own line so the controlling test's exact-line reader observes the actual publication boundary with one test thread. Keep the production publication/recovery contract, exact marker matching and original kill/wait-before-assert custody.

**Limits:** this fixes the test oracle, not an attributed identity runtime defect or RAM problem. One focused test covers six kill/restart boundaries; no full library/checkpoint pass, power-loss qualification or original P1 cause follows. Replay and the two original causes remain owned before publication.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — clean72f7eed0 checkpoint fails this method with Err Timeout at identity.rs:696. Native public ignored-child diagnostic uses --test-threads=1/IntentStaged and a verified five-file copy of the retained failure fixture. child.stdout is 'test identity::tests::identity_publication_ child ... IDENTITY_BOUNDARY_READY' on one line. Tool reports marker present True/standalone False; waiting child is consumed rc-15. The original fixture's hashes remain identical. Evidence: target/identity-repair_2026-11-05/ readiness-r4ic4gte/review.json and child.stdout/child.stderr.
- [x] **ROOT CAUSE (WHY + WHERE)** — original child's println appends the marker to libtest's unterminated status prefix. The parent's BufRead.lines equality predicate therefore cannot send ready while the child parks at the boundary. Raw diagnostic output proves that boundary was reached; source blame attributes the unframed marker to2e04f9bcd/2026-10-03 (R0680's owned experiment), not macOS27 or the recent RAM guard. Earlier passing parallel evidence did not qualify this one-thread output shape.
- [x] **FIX / ADDRESSED** — add a leading newline before the existing marker in the test-only hook. Actual native cargo test -p reasonbraid-node --lib --locked identity::tests::killed_publications_restart_with_one_coherent_ identity_at_every_boundary -- --exact --test-threads=1 exits0:1passed, 0failed,171filtered,0.68s after23.57s compilation. The unchanged method terminates and reaps a publisher at all six production boundaries and verifies coherent old/new identity plus idempotent recovery. Focused guard receipt is completed/child_exit0 with current RAM policy; original waits consumed.
- [x] **NO REGRESSION / FOCUSED CHECK** — that existing six-boundary regression is the smallest meaningful check for this test-only line-framing change. No assertion/timeout or production source behavior is relaxed. Native RAM monitoring records normal pressure near56% at completion. Output and guard observations are retained under the diagnostic root's focused/ directory. First normal hook correctly refuses the changed whole-file identity source premise. Explicit review against HEAD proves the entire production prefix byte-identical and only the stated test hook replacement changed;401 other source inputs plus profile/qualification owners remain unchanged. Update only identity.rs's fingerprint after focused verification. Actual source-premise check exits0:402 reviewed inputs, static drift check only/no runtime permit. source-premise-review.json retains that review. Normal hook retry and final native census/clean postconditions follow; full verification remains3.6.
- [x] **LOCKSTEP** — node-channel chapter, building chapter, CI notes and artifact guide explain serial readiness and current focused qualification. MEMORY and task index/frontier advance replay3.5; the single change record derives generated book views. No new feature, architecture or publication qualification is inferred from this repaired oracle.

## 2026-11-05 — Apply director's above90-and-increasing RAM trend policy

`REASONBRAID-REPAIR-1235` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.3` · source: `docs/tasks/PEER-COLLAB.md`

replace the fixed80% preflight/86% runtime/critical-flag stops with three consecutive observations strictly above90%, each increasing. Use three preflight observations and a rolling window during running work. Retain exact cache-excluding byte fractions and separate raw pressure evidence. Receipt names above90_three_increasing_v1 and actual interval.

**Limits:** isolated spikes, flat/falling readings and pressure flags alone do not stop or hold launch. This implements the latest director instruction; earlier thresholds are superseded. Nominal one-second sampling and bounded OS queries do not guarantee an instantaneous RAM ceiling. No Rust failure, original P1 cause or full checkpoint is qualified by this guard slice.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — against the former guard, actual native focused unittest exits1: two named non-rising/preflight controls fail five subcases with ram_limit/memory_pressure or unsafe_before_start instead of completed. trend-red.log retains original output. Old source still uses snapshot80%, runtime86% and critical flag, which differ from the new director trend rule.
- [x] **ROOT CAUSE (WHY + WHERE)** — source inspection of Memory.safe_to_start and run_guarded shows the former independent snapshot/flag predicates and no trend history. Replace those predicates with rising_above_90 over three consecutive observations; integer cross-products compare fractions without display rounding. This is a policy change, not a claim the prior guard violated the earlier directive or that pressure equals percent usage.
- [x] **FIX / ADDRESSED** — native check_script_controls.py --run test_guard_startup_diagnostic.py exits0, Ran16tests in2.257s, OK, retained in trend-green.log. New cases cover rising91/92/93, strict90 boundary, fewer observations, spikes, flat/falling readings and all pressure flags; real tiny children continue or are killed/reaped according to that trend.
- [x] **NO REGRESSION / FOCUSED CHECK** — the same16 controls retain exact cache/physical-compression/swap accounting, invalid observations/query errors, original nonzero child status, user interruption and interrupted cleanup. Tiny native run_guarded child exits0/completed with policy identity and raw pressure2 at81.725%,83.933%,85.272%,85.341%; no premature hold or stop. Original raw observations and receipt are retained under target/checkpoint-retry_2026-11-05/retry-kef4r_4f/native-trend/. No stress allocation, cache flush, pressure simulation or unrelated signal. All direct waits are consumed; normal hooks/final native census follow.
- [x] **LOCKSTEP** — canonical decision, live building contract, CI notes and executable artifact guide now state the current three-sample rule and mark older threshold passages historical. Task frontier/index and MEMORY advance identity repair3.4, then replay3.5 and complete clean verification3.6. Generated review surfaces derive this single record; all four P1 causes remain owned and publication stays unqualified.
