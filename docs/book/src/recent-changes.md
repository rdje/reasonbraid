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

## 2026-10-27 — Receive bounded pipe data for the exact original Call

`REASONBRAID-REPAIR-0887` · `PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.4` · source: `docs/tasks/PEER-COLLAB.md`

`GuestBrokerCall.receive_response()` consumes only its original typed reader after actual source publication. It checks exact bounded metadata, body and EOF, with the original Event/root deadline and one first-byte partial deadline of at most five seconds. Both Call and reader claim once; a fresh Call cannot reset the pipe. Immutable `GuestCallReply.body_for(call)` accepts only the exact original Call. Failure cancels the original Event, closes only the owned reader duplicate and retains original Call/Inputs custody and causes.

**Limits:** Data and EOF provide no usage, producer cleanup, child reap, provider permission or VM outcome. Tests use actual original protected objects/pipes with controlled peers and simulated runtime/images. Fixed broker main remains preparation-only. Original exchange integration is next at PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.4; native source/VM, rights/inheritance and clock/profile qualification remain required before opt-in. No schema, contract token or roadmap qualification changes.

**Documentation:** current

- [x] **ROOT CAUSE** — inspected original `harness_guest_broker_call.py` exposed publication/notice operations but no pipe receipt; R0886's source already published the bounded wire body. The tracked pending leaf owns this missing consumer. `harness_source_fixture_worker.py` also confirms pipe mode uses `receive()` and full source-socket stop, while only its standalone socket candidate uses `receive_for_response()`; the book's older sentence is corrected.
- [x] **ADDRESSED** — `python3 -B -m unittest discover -s scripts/tests -p test_harness_guest_broker_response.py -v`: rc=0, six tests in 11.670s. Actual fixed-slot pipes and FIFO-derived Calls cover exact data/custody, another actual exported Call with identical labels, no repeat pipe I/O, invalid metadata/extent/types/extra fields, partial/trailing bytes and EOF, pre-publication refusal, cancellation after an actual first byte and a stalled partial frame bounded by the original root. Receipt/output: `target/guest_reply_receipt_2026-10-27/receipt-1/`.
- [x] **NO REGRESSION** — the focused bank verifies immutable/private receipt operations, original stdio2 surviving owned-duplicate close, and outer source descriptors remaining held on success/refusal. Positive eight-second-root control additionally passes rc=0 (one test, 0.579s), demonstrating a distinct partial deadline strictly earlier than the original root rather than reusing the source-export cut. Receipt: `target/guest_reply_receipt_2026-10-27/partial-cut-1/`. Broader native/VM qualification remains with its existing owner.
- [x] **LOCKSTEP** — this record, `MEMORY.md`, the task index/frontier and the affected book describe the same library-only behavior and limits. The task index's old repeated history is replaced by its current frontier; the owning tree and Git retain that history. No duplicate slice entries in live ledgers.

## 2026-10-27 — Conservative fast hooks and exact-input control reuse

`REASONBRAID-FLOW-0002` · `WORKFLOW.2` · source: `docs/tasks/WORKFLOW.md`

The normal hook selects fast mode while default/CI gates remain full. Current invariants, ownership, acceptance, book truth and staged secrets remain per commit. Unchanged instruments' controls and secret history move to the full checkpoint. Instrument/shared/unknown scripts, hooks and seams trigger the full control bank. Known product-harness edits defer unchanged instrument controls only while the bank names no harness module/prefix/self-test; their affected Python controls stay fresh. Any such dependency restores the full fallback for every harness edit. Groups report elapsed seconds and deferred work. Reviewed deterministic change-view/task-acceptance banks can reuse successful same-unit receipts only for matching project inputs, command, HEAD, runtime and environment, with before/after checks and staged-blob validation. Newly closed deepest leaves must stage their own record and generated book view.

**Limits:** Unknown/native/VM/network/product qualification controls run fresh. The selector uses a reviewed product namespace, not a general dependency graph; other scripts/shared seams and new instrument references retain full fallback. Full local CI before push and remote result consumption remain required; no push/full checkpoint is claimed here. One reuse timing pair is a local sample, not a whole-workflow speedup or general benchmark. Product qualification and roadmap exits are unchanged; the discipline row's mechanism description updates.

**Documentation:** current

- [x] **ROOT CAUSE** — the previous normal hooks invoked every unchanged instrument control and repeated secret history. WORKFLOW.1's actual hook output retained that behavior. `scripts/check_script_controls.py` selected affected modules but offered no successful-evidence reuse; its native failure custody remains binding. This unit changes scheduling, not test outcomes.
- [x] **ADDRESSED** — focused controls: `test_workflow_gate.py` driver/scope cases rc=0 (two tests), plus its actual secret-slot case rc=0 (one test). `test_change_views.py` rc=0 (seven tests), including real isolated Git indexes refusing absent own records, stale staged views and unstaged record edits. Receipts: `target/workflow_2026-10-27/gate-controls-2/` and `target/workflow_2026-10-27/secret-schedule-1/`.
- [x] **NO REGRESSION** — `test_control_receipts.py`: rc=0, seven tests after final receipt validation; changed/restored inputs, HEAD/environment, index mismatch, corrupt/failed/incomplete receipts, symlink stores, fresh mode and mutation during check/lookup refuse appropriately. `test_script_controls_failure.py`: rc=0, seven tests preserve first full output/native status/timeout and never rerun to replace a failure. Receipts: `target/workflow_2026-10-27/receipt-controls-3/` and `target/workflow_2026-10-27/receipt-controls-2/`. Actual evidence-aware CLI `--run test_task_acceptance.py`: rc=0, fifteen tests pass in 5.822s; total fresh invocation 6.497s, same-input reuse 0.230s, confirmed hit. This pair was run alongside another focused bank, not under benchmark conditions. Native logs/ metadata: `target/workflow_2026-10-27/actual-reuse-2/`. First gate-control attempt failed because the fixture's registry regex also read the usage text; narrowed fixture parsing to the actual registry and retained the first failure at `target/workflow_2026-10-27/gate-controls-1/`; no production driver failure. The first normal hook then failed in `test_migration_expand.py`: the lexer splits the existing `0008_host_budget_closures.sql` trigger before its END, which the corpus control rejects. First native output/status: rc=1 at `target/workflow_2026-10-27/commit-2/output.log`; module and checker archives `target/script-controls-failures/failure-rqaidtvy` and `failure-4aiaguuf`. This slice owns correcting statement boundaries, with SQLite as an independent boundary witness; no migration edits or weakening of contraction checks. Native SQLite 3.53.4 executed four statements where the old lexer emitted six (`migration-boundary-1/result.json`). Corrected lexer: six focused migration tests pass, including native execution, CASE/literal boundaries, waiver scope, PostgreSQL trigger separation and the actual corpus; receipt `target/workflow_2026-10-27/migration-controls-1/` (rc=0). Its own 26 self-test cases and live migration guard pass. Initial added self-test fixture used 0006 below the server baseline, yielding `got []`; corrected that fixture's filename to 0122 before its 26-case pass. The first normal hook's 129s instrument-bank measurement motivated the known harness namespace boundary; tracked script references were inspected (`instrument-dependencies-1/`). Final namespace/driver/secret-slot controls: three tests pass, rc=0 at `target/workflow_2026-10-27/namespace-controls-2/`. They exercise an actual harness-only staged edit deferring unchanged controls, an offered harness self-test restoring the bank, a new instrument dependency restoring it, and shared/unknown script changes retaining the fallback.
- [x] **LOCKSTEP** — policy/bootstrap/memory/toolbox, CI schedule and affected book prose describe the implemented modes, conservative fallback and reuse limits; the generated review comes from these records. The resume pointer returns to the existing source feature frontier after this commit.

## 2026-10-27 — One durable change record and a generated book view

`REASONBRAID-FLOW-0001` · `WORKFLOW.1` · source: `docs/tasks/WORKFLOW.md`

Each coherent slice records behavior, actual checks and limits once in its owning leaf. The normal book-page generator derives recent changes directly from those records, including every pending prose owner. Routine slices stop repeating evidence in three live logs and a new decision file. Existing book claims stay accurate immediately; at most five slices may await extended prose, which must finish before qualification or push.

**Limits:** Legacy evidence remains intact. This slice changes documentation capture and projection; fast gate scheduling and check reuse belong to WORKFLOW.2. No product capability or qualification changes, and no measured throughput improvement claimed.

**Documentation:** current

- [x] **ROOT CAUSE** — `cat COMMIT.md` required repeated slice entries across CHANGELOG/DEV_NOTES/LIVE_STATUS; `cat scripts/check_doctrines.sh` showed every registered check invoked unconditionally. These are process requirements, with gate scheduling owned by WORKFLOW.2, not a product defect diagnosis.
- [x] **ADDRESSED** — `python3 -B -m unittest discover -s scripts/tests -p test_change_views.py -v`: rc=0, six tests pass. Both task-leaf forms and attached evidence render once; malformed/missing/duplicate records refuse; pending prose requires a live owner and remains visible outside the recent window.
- [x] **NO REGRESSION** — the same six-test run exercises actual local write, drift refusal, bounded prose debt and `--complete` rejection of open prose. Native receipt/output: `target/workflow_2026-10-27/change-views-1/` (rc=0). `scripts/build_book_pages.py --check`: rc=0, derived pages, openings and anchors pass. `make book`: rc=0, HTML written. `git diff --check`: rc=0. First normal commit hook refused only LEDGER-RUNWAY: 660 bytes remaining against an 872-byte next-entry requirement. Removed this slice's unnecessary duplicate changelog entry under the newly approved policy; original history remains intact. All other first-hook checks passed, including script controls.
- [x] **LOCKSTEP** — COMMIT/bootstrap/memory/toolbox/acceptance and task guide now describe the single record; affected book prose and derived views match. The LIVE_STATUS.md qualification table remains unchanged.
