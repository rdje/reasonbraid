# DEV_NOTES.md

## 2026-10-01 — node-channel examples tested as messages (`SIGNOFF-REPAIR.11.78`)

`REASONBRAID-REPAIR-0634`.

- `node_channel::book_examples` reads `docs/book/src/node-channel.md` with `include_str!` and parses every JSON example carrying `channel_version` as one of the nine versioned types that deserialize; `PollResponse` and `HeartbeatResponse` are write-only, so an example of either would fail by name until they derive `Deserialize`.

## 2026-10-01 — the cluster census reads the worktrees (`SIGNOFF-REPAIR.11.77`)

`REASONBRAID-REPAIR-0633`.

- Populations come from `git worktree list --porcelain`, kept when inside `target/`. Each worktree's `target/` is a stray-scan base; the main scan does NOT skip the worktree roots, because that is the only scan that reaches a cluster left at a worktree's root, and a surviving mutant proved the first design wrong on exactly that point.

## 2026-10-01 — `STRING-CONTINUATION` (`SIGNOFF-REPAIR.11.75`)

`REASONBRAID-REPAIR-0632`.

- `scripts/check_string_continuation.py` tokenizes every tracked `*.rs` file with one compiled pattern (line and nested block comments, raw strings, char literals, lifetimes, ordinary strings) behind a pre-filter that is sound because a run inside a literal is a run in the file. `--census` prints every run of 2+ spaces by length: at the repair, 2-space runs only, besides the 12 defects. The 8 sites were repaired by `target/s11_75/repair.py` from the check's own findings. `digest_note` was checked first: nothing digests a provider receipt, and replay identity is `(reference_id, raw_digest)`.

## 2026-10-01 — the CLI's workflow-profile names (`SIGNOFF-REPAIR.11.76`)

`REASONBRAID-REPAIR-0631`.

- The `--workflow-profile` doc comment (`crates/reasonbraid-cli/src/main.rs`) names the registry's eight built-ins and `quick_advice` as the default. `cli_end_to_end::every_workflow_profile_the_help_offers_starts_a_thread` parses the help the binary prints, so the two cannot drift apart again: every backticked name it offers must start a thread, the name marked *(the default)* must be what a bare create runs, and every `built_in` row must be offered. The help therefore must not backtick anything that is not a profile name.

## 2026-10-01 — `architecture_decision` version 2 (`SIGNOFF-REPAIR.11.74.3`)

`REASONBRAID-REPAIR-0630`.

- `migrations/0121` inserts version 2 only where no version above 1 exists, so an operator's own version is neither collided with (a primary-key failure would stop the server at its migration) nor overridden, and deletes the exact version-1 row, which no thread ever ran on. `command_api::every_built_in_workflow_profile_starts_a_thread` reads the built-ins from the registry and also holds every stored row to `validate_steps`; `migration_upgrade::architecture_decision_upgrade_repairs_the_built_in_and_keeps_an_operators_version` covers both kinds of site.

## 2026-09-30 — `recommendations_allowed` enforced (`SIGNOFF-REPAIR.11.74.2`)

`REASONBRAID-REPAIR-0629`.

- One check in `respond_to_call_core`; the profiles call test covers refused, allowed and the untouched join/decline.

## 2026-09-30 — four fired Phase-2 deferrals (`SIGNOFF-REPAIR.11.74.5`)

`REASONBRAID-REPAIR-0628`.

- Object inventory + signing-key recovery discharged; Git mirror → census; backup encryption → `PHASE-2.4.5` deferred.

## 2026-09-30 — export refuses confidential threads (`SIGNOFF-REPAIR.11.74.1`)

`REASONBRAID-REPAIR-0627`.

- `CollectError::Confidential` from `aggregate_state.state->>'classification'`, same snapshot; operator `confidential_unexportable`. Mutants 10/0/3; the SQL predicate hand-mutated.

## 2026-09-30 — five false statements corrected (`SIGNOFF-REPAIR.11.74.4`)

`REASONBRAID-REPAIR-0626`.

- Pages rewritten, dated records corrected underneath; each re-read in code or tree first.

## 2026-09-30 — the roadmap promise census (`SIGNOFF-REPAIR.11.72.3`)

`REASONBRAID-REPAIR-0625`.

- 5 read-only agent passes by chapter range → one evidence TSV (1,302 rows). 6/6 sampled unowned re-derived. Collective owner `.11.72.4` (deferred); false statements → `.11.74`.

## 2026-09-30 — TREE-CLOSURE rule 4 (`SIGNOFF-REPAIR.11.73.3`)

`REASONBRAID-REPAIR-0624`.

- Nearest done ancestor must name an open leaf. Sampled history: 190/217 commits breach, 147 leaves; 0 FP in 8 sampled; ranges don't name members.

## 2026-09-30 — parents name their deferred child (`SIGNOFF-REPAIR.11.73.2`)

`REASONBRAID-REPAIR-0623`.

- 13 parents (14 pairs), one appended clause each; measure → 0 unnamed.

## 2026-09-30 — leaf_reader reads "opened and closed" (`SIGNOFF-REPAIR.11.73.1`)

`REASONBRAID-REPAIR-0622`.

- 10 leaves were `status is None` to the shared reader and `done` to census_open_leaves. Now both say done; 0 unreadable.

## 2026-09-30 — deletion limit stated (`SIGNOFF-REPAIR.11.72.1`)

`REASONBRAID-REPAIR-0621`.

- Built: retention tombstones for evidence. Not built: deletion on request, tenant removal, crypto-erasure. `.11.72.2` deferred (trigger: a non-owner tenant, or the first request).

## 2026-09-30 — the exit runbook; `.11.72`, `.11.73` opened (`PHASE-8.5.4.5.2`)

`REASONBRAID-REPAIR-0620`.

- Runbook in the runbooks' shape. Found: an exit copies (no tenant removal; §16.8 deletion requests unowned) and 40 done leaves hold an open descendant.

## 2026-09-30 — two-site round trip (`PHASE-8.5.4.5.1`)

`REASONBRAID-REPAIR-0619`.

- Site B = `CREATE DATABASE` on the verified pool + `sqlx::migrate!`; B's re-export equals A's rows and `manifest.tables`. Migrations seed every dependency a thread and a snapshot need.

## 2026-09-30 — `rb-site tenant import` + the import grants (`PHASE-8.5.4.4.5.2`)

`REASONBRAID-REPAIR-0618`.

- INSERT list generated from the export's SELECT list; unit test holds it = CARRIED. One sequence (`quota_events_event_id_seq`). The documented-operator export test now round-trips through the command.

## 2026-09-30 — `site::import_tenant` (`PHASE-8.5.4.4.5.1`)

`REASONBRAID-REPAIR-0617`.

- Ladder: parse → `verify` (`VerifyError::code`, shared with rb-site) → trusted exporter → library under `SET LOCAL statement_timeout`. Refusals audited `denied` and committed; success `applied` with `inserted`.

## 2026-09-30 — the export refuses an ambiguous JSON null (`PHASE-8.5.4.4.6`)

`REASONBRAID-REPAIR-0616`.

- `CollectError::AmbiguousNull` from the catalog's nullable json/jsonb columns, same snapshot as the rows; operator `ambiguous_json_null`, audited with the columns in the target.

## 2026-09-30 — the import's surviving mutants killed (`PHASE-8.5.4.4.4.4`)

`REASONBRAID-REPAIR-0615`.

- 8 missed of 49: one-kind-missing deps, non-23 DB error, duplicate bundle row. `Refusal::Value` (class 22, `import_value`); class test is one `match`. `--cargo-arg=--lib`: 10 min → ~16 s per mutant.

## 2026-09-30 — TREE-CLOSURE registered (`SIGNOFF-REPAIR.11.71.5`)

`REASONBRAID-REPAIR-0614`.

- Three rules via leaf_reader: done tree ⇒ done/deferred leaves; deferred ⇒ named on the qualification review; status ∈ lifecycle. `--at REV` for calibration: 841 index commits, 810 breach, 22 + 4 real leaves, 0 false positives.

## 2026-09-30 — PITR stated as not built (`SIGNOFF-REPAIR.11.71.4`)

`REASONBRAID-REPAIR-0613`.

- `PHASE-2.4.4` deferred; trigger: before any profile above Developer is deployed. The 2026-09-22 publication-store record priced BYTEA on a PITR that does not exist; corrected beneath the row.

## 2026-09-30 — observability settled, PHASE-2.5 closed (`SIGNOFF-REPAIR.11.71.3`)

`REASONBRAID-REPAIR-0612`.

- blockers.md's G7 paragraph was false when written (records of 09-07/08 predate it). The sink deferred by `.4.6` had no open owner once `.4.6` closed: a deferral decided in a closing leaf needs an open leaf to carry it — `PHASE-2.5.4`.

## 2026-09-30 — PHASE-3.7 deferred, Phase-3 subtraction record (`SIGNOFF-REPAIR.11.71.2`)

`REASONBRAID-REPAIR-0611`.

- Record S-1…S-9 + four `.4.3` deferrals built since (0415 depth/cycle, 0419 operating hours, 0424 backlog). `recruitment.rs` doc comment was stale since 0415. `deferred` joins the lifecycle; the qualification review names the leaf.

## 2026-09-30 — twenty status words corrected (`SIGNOFF-REPAIR.11.71.1`)

`REASONBRAID-REPAIR-0610`.

- `target/s11_70_8/correct_statuses.py` over `evidence.tsv`: one Status line per leaf rewritten, citing commit + line. First run called two outside-span citations "its own record"; the script now asserts the span. `done` is the one closed word (`complete` 4 → 0).

## 2026-09-30 — `verify` names the damage (`PHASE-8.5.4.4.7`)

`REASONBRAID-REPAIR-0609`.

- `disagreeing(manifest, rows)`; `VerifyError::Digest { damaged }`, new `VerifyError::Manifest { tables }` after the signature; rb-site `bundle_manifest`.

## 2026-09-30 — census_open_leaves lists the other trees (`SIGNOFF-REPAIR.11.70.8`)

`REASONBRAID-REPAIR-0608`.

- `open_elsewhere` via `leaf_reader`, literal states; LIVE_STATUS pointer accurate. Exposed `.11.71`: done trees with active/in_progress/proposed leaves; `complete` spelling.

## 2026-09-30 — GAP-CLAIM-CENSUS: the leaf is the unit (`SIGNOFF-REPAIR.11.70.7`)

`REASONBRAID-REPAIR-0607`.

- `leaf_reader --units` map → `CLASSIFY_AWK` unit; one `run_classify` for six callers. Backlog/calibration identical old vs new. Census: 0 of 8 blind.

## 2026-09-30 — LOCKSTEP-CLAIM reads a box whole (`SIGNOFF-REPAIR.11.70.6`)

`REASONBRAID-REPAIR-0606`.

- `judge` via `leaf_reader --bullets-at`; escape in the claim's own leaf (`leaf_escape`). `--against 03218744` rc=1; history 2/1,064 (was 1).

## 2026-09-30 — TASK-ACCEPTANCE reads both forms (`SIGNOFF-REPAIR.11.70.5`)

`REASONBRAID-REPAIR-0605`.

- Shared block (hunk_lines, closed_from, added_lines, closed_leaves, leaf_section, bullets_of, leaf_bullets); reader gains ATTACHED sections (a heading naming a leaf). Replay 284 commits: 271 same, 13 list-form NOT CHECKED→OK. Debt 273/999 (was 158/735). Fence-in-a-leaf `#` was a heading to the old reading. M4 survived the first self-test.

## 2026-09-30 — FRONTIER-STATUS reads both forms (`SIGNOFF-REPAIR.11.70.4`)

`REASONBRAID-REPAIR-0604`.

- `leaf_status` via `leaf_reader`; 351 rows compared, 5 newly; history: 2 of 1,062 refused, both real (`03218744`, `29b043c5`).

## 2026-09-30 — TASK-STATUS reads both forms (`SIGNOFF-REPAIR.11.70.3`)

`REASONBRAID-REPAIR-0603`.

- `scan_leaves` via `leaf_reader --statuses` (multi-file, path+form); `all_hits` shared with the self-test after M2 survived it. Census overlays working-tree `scripts/`. Calibration 0/1,061.

## 2026-09-30 — `leaf_reader.py`: one reading of a leaf (`SIGNOFF-REPAIR.11.70.2`)

`REASONBRAID-REPAIR-0602`.

- Both forms; section to the next leaf or any heading; fences at any indent; dotless list root yes, dotless heading no; `Status:`/`Opened:`; bullets whole. 1,114 leaves; parity with `check_frontier_status.leaf_status` on the heading trees: 0 of 790 statuses differ. CLI `--sections/--statuses/--leaf-at/--bullets`.

## 2026-09-30 — `census_leaf_forms.py`: which gates see which leaf form (`SIGNOFF-REPAIR.11.70.1`)

`REASONBRAID-REPAIR-0601`.

- Worktree under `target/`, one defect per gate injected into a pending leaf of each form, staged, run. Blind to list: TASK-STATUS, TASK-ACCEPTANCE (NOT CHECKED), FRONTIER-STATUS, GAP-CLAIM-CENSUS; blind to both: LOCKSTEP-CLAIM on a wrapped box (reads only the `**LOCKSTEP**` line). Sound: LOCKSTEP one-line, LEAF-ID-UNIQUE, WAIVER-ROUTING. False starts: injections discharged by their neighbourhood; case; a prose `## Current Frontier`.

## 2026-09-30 — `tenant_import::import`, the write (`PHASE-8.5.4.4.4.3`)

`REASONBRAID-REPAIR-0600`, `REASONBRAID-DOC-0218`.

- `order` (Kahn over catalog FKs, pure `ordered` unit-tested), claim + SAVEPOINT, `INSERT … jsonb_populate_recordset … ON CONFLICT DO NOTHING`, NOT NULL jsonb `COALESCE(…, 'null')`, class-23 → `import_constraint`, read-back via `tenant_export::read_carried` → `read_back`; `tenant_present`. Round trip export→remove→import→re-export equal. ⚠️ `cargo mutants` copy mode cannot run live suites (the harness anchors ownership to the tree's root): live mutants in place. ⚠️ REPAIR-0600 shipped without its ledgers (a failed scripted edit chained with `;`); `LOCKSTEP-CLAIM`/`FRONTIER-STATUS` read heading-form leaves only → `SIGNOFF-REPAIR.11.70`.

## 2026-09-30 — `tenant_import::check_dependencies`, rung 5 (`PHASE-8.5.4.4.4.2`)

`REASONBRAID-REPAIR-0599`.

- Named deps from rows (snapshot resolvers, resolution rule ids, workflow id+steps, counterparts) in one `missing_dependencies`; catalog FK closure (`missing_references`, MATCH SIMPLE, bundle or site); `object_digest`. RED stub `Ok(())`. Mutants on a copy under `target/mutants-work` (`--copy` in the scratch wrapper).

## 2026-09-29 — `tenant_import::check_schema`, rung 4 (`PHASE-8.5.4.4.4.1`)

`REASONBRAID-REPAIR-0598`.

- Format, EQUAL schema version (`tenant_export::schema_version`, shared with the export), table set = `CARRIED`, rows a list of objects, row keys = catalog columns − `assigned`. New suite `tenant_import`. RED: stub `Ok(())`.

## 2026-09-29 — The manifest names the counterpart tenants (`PHASE-8.5.4.4.3`)

`REASONBRAID-REPAIR-0597`.

- `tenant_export::COUNTERPARTS` (card_imports.origin_tenant_id, cross_domain_receipts.remote_tenant_id, federation_agreements.remote_tenant_id) → `manifest.named.tenants`; live control = catalog FKs into `tenants` from carried tables other than `tenant_id`. The census's table-level edges read these as carry→carry. RED `left: Null`.

## 2026-09-29 — A database-assigned column stays behind (`PHASE-8.5.4.4.2`)

`REASONBRAID-REPAIR-0596`.

- `tenant_export::assigned` (identity, generated, `nextval(` default, from the catalog) → `collect` selects `to_jsonb(t) - $2::TEXT[]`; only `quota_events.event_id` today. `census_tenant_data.py`: `sequence_columns` + a carried sequence-keyed table may not be referenced. RED `event_id` in the row; census probe migration refused.

## 2026-09-29 — `tenant_exporters`: rung 3's allowlist (`PHASE-8.5.4.4.1`)

`REASONBRAID-REPAIR-0595`.

- Migration 0120 (`exclude`; 88 tables). `site::{trust_exporter, revoke_exporter}` under the site guard, audited `exporter_trust`/`exporter_revoke` (`applied`/`noop`; `exporter_not_found`); `Collection::Exporters` pages by key; `tenant_export::is_exporter_key` is the one spelling. `rb-site exporter trust|revoke|list`; book grant SELECT, INSERT + column UPDATE. RED `unrecognized subcommand 'exporter'`. Mutants ran through a live cluster (`target/p8_5_4_4_1/mutants_live.py`).

## 2026-09-29 — The export reads under the tenant claim, as the book's operator (`PHASE-8.5.4.3.3`)

`REASONBRAID-REPAIR-0594`.

- D1: the book's operator grants named only `site_*` → `database_operation_failed`. D2: `collect` set no `app.tenant_id`; 0046 FORCES RLS on `event_log`/`aggregate_state` → a non-superuser's bundle had `event_log: []`, sealed and verifying. Fix: `rls::set_tenant_claim` after `SET TRANSACTION`; the book grants SELECT on `_sqlx_migrations` + 48 carried tables, held equal to `CARRIED` by a unit test; both documented-group controls provision from the book block. Server readers stay `SIGNOFF-REPAIR.11.67`'s.

## 2026-09-29 — `TENANT-DATA`: a verdict per table for the tenant export (`PHASE-8.5.4.1`)

`REASONBRAID-REPAIR-0589`, `REASONBRAID-REPAIR-0590`.

- `census_tenant_data.py`: FK chains, table constraints, ALTER references, column-name links; 48/11/7/7/4/10. Ledger: 49 carry, 3 name, 35 exclude. `node_events`, `node_inbox_cursors`, `node_proof_nonces` have no FK to `nodes`.

## 2026-09-29 — Presence rows carry `region`, `route`, `route_refusal` (`PHASE-8.5.3.2.3`)

`REASONBRAID-REPAIR-0588`.

- `list_node_presence` asks `regions::route` per node (one definition with dispatch). RED `left: Null`; 3/3 mutants; 7 suites green.

## 2026-09-29 — `host_place`: the site act that places a host (`PHASE-8.5.3.2.2`)

`REASONBRAID-REPAIR-0587`.

- Migration 0119, `Action::HostPlace`, `RegistryCommand::PlaceHost` (refusals `undeclared_region`, `unknown_host`), `POST /v1/admin/hosts/{host_id}/place`; regions list names `home`. RED 404; 4/4 mutants after strengthening the test; surface and shared-registry baselines re-recorded. `.5.3.2.1`'s broad run: 587/0.

## 2026-09-29 — Dispatch consults the region route (`PHASE-8.5.3.2.1`)

`REASONBRAID-REPAIR-0586`.

- Migration 0118: `site_regions.home` (partial unique), `hosts.region_id` (NULL = home). `route_in_tx` + `node_route_in_tx`; `dispatch_work_in_tx` refuses `region_route_refused` (409) before the backlog/reservation. RED 200→409; 3/3 mutants; regions purge plan reordered after `hosts`.

## 2026-09-29 — `regions::route` has no product caller (`PHASE-8.5.2.1`, `.5.3.1`)

- F3 of the store-and-forward census: `route` is called only by `tests/regions.rs`; `.5.2`'s region-scoped delivery/visibility never wired. Book/live status narrowed (class 3). F1: node substrate meets ADR-035's properties (cited tests); F2: no site-to-site transport, one site.

## 2026-09-29 — Engine before clients and chat (`REASONBRAID-DOC-0209`)

- The director's order: PHASE-8 `.5.3` → `.5.4` → `.6`; PARTICIPATION requirements 1–2 (offline delivery, away vs gone) rank with the engine; 3–4 (human clients, connectors) wait. Frontier, index, pointer and book moved.

## 2026-09-29 — Corrective exit: `.12` closes on the bug bar (`SIGNOFF-REPAIR.12`)

`REASONBRAID-DOC-0208`.

- `census_open_leaves`: 0 blocking (44 deferred, 11 structural); `check_qualification_currency --check` OK (both directions); CI green on pushed `ad1c5b97`; `census_record_reconciliation --classified`: 0 unclassified. `.11.4.3.1` closed on its completion clause.
- ⚠️ Post-`ad1c5b97` commits (incl. REPAIR-0584) are locally broad-run green (586/0) and remotely unconfirmed until the next batch push. Current work: `PARTICIPATION.1`.

## 2026-09-29 — QUALIFICATION-CURRENCY checks the other direction: every deferred leaf is named (`SIGNOFF-REPAIR.12.3`)

`REASONBRAID-REPAIR-0585`.

- 🔴 20 of 45 deferred leaves were absent from the chapter; the check also read `- Status:` only, refusing rows owned by `- Opened:` leaves.
- ✅ New *Deferred, and what reopens each* section; `unstated()` gate; state via `census_open_leaves.leaves`. 2/2 mutants.

## 2026-09-29 — `db::begin`: a cancelled BEGIN no longer pools a connection inside a transaction (`SIGNOFF-REPAIR.11.2.12`)

`REASONBRAID-REPAIR-0584`.

- 🔴 SQLx 0.8.6 increments `transaction_depth` only after BEGIN's ack; a dropped caller queues no ROLLBACK and `return_to_pool` only pings. Live RED via `SIGSTOP` on the backend: `idle in transaction`, acknowledged INSERT undone by an unrelated rollback.
- ✅ `db::begin` spawns `pool.begin()`; 27 sites moved; `POOL-BEGIN` gate; M1 caught; 3× green. Broad run pending at commit. SQLite unaffected.

## 2026-09-29 — Spine scripts: portable `sed -i`, matrix `#[ignore]`, local donor cloned (`SIGNOFF-REPAIR.11.2.13`)

`REASONBRAID-REPAIR-0582`.

- `bootstrap.sh`: `sed_in_place` (`-i.bootstrap-bak` + rm) at 9 sites; BSD and GNU both rc=0 on the same edit (BSD bare `-i` rc=1).
- `check_compatibility_matrix.sh`: `cited_test_state` → runs/ignored/missing, `--self-test`, 2/2 mutants. `update_scaffold.sh`: local donor via `file://` + `--depth 1`; uncommitted donor edit 1 → 0 in throwaway clones.

## 2026-09-29 — `test_block_spans` ends a brace-less test item at `;` and counts braces only in code (`SIGNOFF-REPAIR.11.4.7.2.1.1.1`)

`REASONBRAID-REPAIR-0581`.

- 🔴 `census_untrusted_parsers` cut at the first `#[cfg(test)]` → missed `reasonbraid-node/src/channel.rs` (25 → 28 parsers, 13 → 14 producer files). The shared helper waited for the next `{` after `#[cfg(test)] mod x;`, and ended `ui.rs`'s test module at a `}` in a string.
- ✅ `code_only` masks strings/chars/comments; brace-less items end at `;`; both censuses and `check_pool_begin` import it. Route censuses byte-identical; decision record corrected (25 kept as superseded).

## 2026-09-29 — Remote CI green at `ad1c5b97`; the five CI leaves close; 0 blocking (`SIGNOFF-REPAIR.11.4.3.1.2.17`)

`REASONBRAID-DOC-0205`.

- ✅ Run `36544634280`: `check` 117 targets ok / 0 failed; `pg-tests` 51 ok (pg_guard live 8/8); `book` ok; `doctrines` and `supply-chain` ok. Each leaf's named tests matched to `ok` lines (`target/ci_0579/`).
- `.17`, `.19`, `.20`, `.22`, `.23` done; `census_open_leaves.py` → 0 blocking. Back to the ~300-commit push cadence (director, 2026-09-29). The bar is not declared met: `.11.2`'s closing census is open.

## 2026-09-29 — `check_no_background_jobs.sh`: name exclusions matched the whole command line before the handle test (`SIGNOFF-REPAIR.11.2.11`)

`REASONBRAID-REPAIR-0580`.

- 🔴 **RED:** probes holding `target/r11_2_11/*` under `.claude/shell-snapshots` / `.codex` command lines → `handoff: OK`, rc=0. Every harness shell carries `.claude/shell-snapshots`.
- ✅ **Fix:** exclude by name only `*check_no_background_jobs.sh*`; header states the handle arm is this uid's and the `ps -A` arm every uid's. New `--self-test` (0.32 s, probe-scoped `lsof -p`/`ps -p` through the shared `classify`), 4/4 hand mutants caught. ⛔ Corrected before closing: the CI poller first cited was ADVISORY by design (harness strips the `cd`), not evidence.

## 2026-09-29 — CI `check`: a remembered `(dev, ino)` is not an identity on Linux, and a census found four (`SIGNOFF-REPAIR.11.4.3.1.2.31`)

`REASONBRAID-REPAIR-0579`.

- 🔴 **Remote:** `fixture::tests::removal_refuses_a_directory_that_is_no_longer_the_one_created` → *"a replaced directory is refused: ()"*; Linux reused the freed inode. `.23`'s nlink remedy does not carry to directories (macOS: a held dir reports nlink 2 after `rmdir`).
- ✅ **Fix:** hold the directory's `File` for the owner's life and compare the path against its metadata (`project_storage::OwnedDirectory`'s shape) in `Fixture`, browse `Workspace` (product), and the browse and publisher suite fixtures. New deletion-shaped control for `Workspace`. `INODE-IDENTITY` gate: a pair bound to a local or field is refused; 5/5 historical hits real. Mutants: 7 + 5 caught after removing an equivalent `is_symlink` clause.

## 2026-09-29 — CI `doctrines`: an absent vendored tree is unknown, never "not split" (`SIGNOFF-REPAIR.11.4.3.1.2.30`)

`REASONBRAID-REPAIR-0578`.

- 🔴 **Remote:** `census_external_ledger --self-test: 21/22`; arm 11 read `base64_split` over a missing `.project-data/cargo/registry/src` as a verdict. Reproduced locally by pointing `VENDOR` away: 21/22.
- ✅ **Fix:** graded only where the tree exists (NOTE otherwise); new arm: `--triggers` over an absent tree returns 2. 23/23 here, 22/22 absent; 2/2 mutants.

## 2026-09-29 — CI `pg-tests`: the browser wrapper keeps the compiler `ci_env.py --rust` provisioned (`SIGNOFF-REPAIR.11.4.3.1.2.29`)

`REASONBRAID-REPAIR-0577`.

- 🔴 **Remote, first run since 2026-09-20:** `project-env: refused: expected one installed Rust 1.98.0 toolchain`. `browser_environment` → `ci_environment(rust=False)` stripped `RB_READONLY_TOOLCHAIN` and reset `RUSTUP_HOME` to the empty store. REPAIR-0513 added the wrapper after the last push.
- ✅ **Fix:** carry both when provisioned. RED unit control; 3/3 mutants.

## 2026-09-29 — `faster-hex` 0.10.0 → 0.10.1 (RUSTSEC-2026-0306) so the pre-push dependency gate passes (`SIGNOFF-REPAIR.11.69`)

`REASONBRAID-REPAIR-0576`.

- 🔴 **Found by the push:** `cargo deny` refused: `faster_hex::hex_decode_unchecked`'s AVX2 path reads past `src` (via `gix-hash`).
- ✅ **Fix:** `cargo update -p faster-hex --precise 0.10.1`; `defmt` entries added but not in the compiled graph; deny all ok; git lib 25, publisher 12, reconciler 4, all bins build.

## 2026-09-29 — The fuzz baseline: seeded mutation over the 25 derived untrusted-byte parsers (`SIGNOFF-REPAIR.11.4.7.2.1.1`)

`REASONBRAID-REPAIR-0575`.

- 🔍 **Population:** `scripts/census_untrusted_parsers.py` (producers → parsers; 25; five calibration mistakes pinned in its self-test). Built, not superseded: no nightly/`cargo-fuzz`, so a stable seeded xorshift harness (`reasonbraid-extract` tests, server `fuzz_support` + five module tests), 300 rounds/seed per run, `RB_FUZZ_ROUNDS` deeper.
- ✅ **Evidence:** 20,000 rounds/seed, no panic; planted `.expect` caught at round 3 (feed) and round 2 (`decode_hex`). Record: `docs/decisions/2026-09-29_the-fuzz-baseline.md` (unguided; panics not hangs; `gix` packs unreached).

## 2026-09-29 — An automatic thread carries its declared class, failing closed; the budget gate stated honestly (`SIGNOFF-REPAIR.11.65`)

`REASONBRAID-REPAIR-0574`.

- 🔴 **RED:** an initiation declaring `internal` produced `classification: general` (the body was `{tenant, subject, objective}`).
- ✅ **Fix:** `create_thread_auto` sets `classification` in the body when a class is declared (`general` → general, else confidential), so the replay hash covers it. Budget and topics: stated in `recruitment.md` (money unmetered; the ceiling bounds; topics gate only).

## 2026-09-29 — Class 1 repaired: the match surface reads only the reader's view (`SIGNOFF-REPAIR.11.66`)

`REASONBRAID-REPAIR-0573`.

- 🔴 **Measured:** B hid `availability` (concurrency 7) from A; A's match found B at 7 not 8, reasons "declared concurrency 7 meets 7". Root cause: `EligibilityCandidate.concurrency` from raw `profile->'availability'`, and rank's raw `cost_latency_class`.
- ✅ **Fix:** field removed; gate and latency read `filter_profile` at the expression's scope; explanation truthful at 0. Presence state + hold kind stay shared (the listing shows only `wire_name`). cargo-mutants 6/9 + pin → the `min > 0` survivor caught.

## 2026-09-29 — Tranche 7: 39 clauses; all 131 records classified; `.11.65`–`.11.68` (`SIGNOFF-REPAIR.11.9.1.6`)

`REASONBRAID-DOC-0201`.

- 🔍 **Tranche 7** (3,680 chars, one leaf): 21 handled, 2 owned (`.9.1.8`), 9 unowned, 2 declined, 5 none; `--classified` → 0 left. New: `.11.66` (class 1 if measured: raw `availability->>'concurrency'` and `cost_latency_class` in match/rank, reasons print it; latency explanation false at 0), `.11.65` (class 2+4: auto thread drops declared budget/topics/class), `.11.67` (deferred: RLS unbound under superuser, unstated), `.11.68` (deferred: nodes→hosts FK by id alone; test seed mismatched).
- ⚠️ `.5.2` and `.4.1` closed with a goal-line clause undelivered; dated notes point to `.11.65` / `.11.68`.

## 2026-09-29 — Verdict target and synthesis sources narrowed, check deferred (`SIGNOFF-REPAIR.11.63`)

`REASONBRAID-REPAIR-0572`.

- 🔍 **Measured:** `target_digest` only written into the event; `SynthesisInput.sources` read nowhere; the target's meaning unsettled (book: a claim; ADR-029: the proposal); 19 fixtures send `sha256:00`.
- ✅ **Narrowed:** `decision-rules.md`, ADR-029/030 dated notes, qualification review; `.11.63.1` deferred. Docs only.

## 2026-09-29 — Reconciler claim narrowed; the out-of-band scan deferred; the lone-channel case pinned quiet (`SIGNOFF-REPAIR.11.61`)

`REASONBRAID-REPAIR-0571`.

- 🔍 **Refuted before building:** alerting on `git.effective` in the `db = None` arm would alarm on every repository in use (the channel is repository-wide); the arm is right, its unreachability is the gap. Control added; that mutant caught.
- ✅ **Narrowed:** `publication-store.md` row + paragraph (no record → not looked for; manifests unsigned), qualification review; `.11.61.1` deferred (trigger: a second writer, or Internet exposure).

## 2026-09-29 — RX narrowed: call published, answer received nowhere; `original_not_inspected` required; six-shape round trip (`SIGNOFF-REPAIR.11.59`)

`REASONBRAID-REPAIR-0570`.

- 🔴 **RED:** the "every shape" test covered 3/6; an omitted flag read `false`.
- ✅ **Fix:** book (`roadmap.md`, `adapter-boundary.md`, qualification review), G4 record deferral #2 and PHASE-4 `.5` corrected; `#[serde(default)]` removed; exhaustive-match completeness; `.11.59.1` deferred (trigger: first `AcquisitionAnswer` consumer). profiles 102 green.

## 2026-09-29 — `record_decision` is one transaction holding its proposal; proposal and decision inserts map only a unique violation to Duplicate (`SIGNOFF-REPAIR.11.64`)

`REASONBRAID-REPAIR-0569`.

- 🔴 **Measured on unchanged code** (leg 9, assertions turned into observations for one run, restored by sha): 9a 500 but 1 decision left; 9b a CHECK(false) → `400 "decision … already exists"`; 9c two concurrent → 200/200, 2 decisions. RED rc=101 at 9a.
- ✅ **Fix:** `FOR UPDATE` read, insert + `AND status = 'draft'` update on the tx, commit; `taken_or_storage` for both inserts. Hand mutants (SQL-in-strings): unlocked read, insert outside the tx, both mappings, no commit caught; the unconditioned update survives, as predicted (the lock serializes).

## 2026-09-29 — Unknown token counts settle at the hold on the completed path; LocalBudget stated per process (`SIGNOFF-REPAIR.11.62`)

`REASONBRAID-REPAIR-0568`.

- 🔴 **Root cause:** server `as_u64()` → `None` → settled `null` → held sum adds nothing; node `as u64` wraps a negative and a `None` adds nothing. RED: node `(Some(0), Some(0))` vs 5,000; server `null` vs 2,000.
- ✅ **Fix:** core `unknown_charged_at`; node `completed_charge` (`try_from`) on both completed paths; server `settle_charging_in_tx` + `settle_completed_in_tx` from the ledger row; known failure untouched (control). cargo-mutants 2 caught + 2 unviable; 5/5 hand mutants on `.or`/cast/settle lines.

## 2026-09-29 — `projections::load` is typed and verifies its bytes; the publish verb's store faults are 500 (`SIGNOFF-REPAIR.11.60`)

`REASONBRAID-REPAIR-0567`.

- 🔴 **Root cause:** `load` mapped every query error and a missing row to `Duplicate`, `.expect`ed the unrepresentable list, dropped a bad resolved set, and never hashed `bytes`; publish mapped all its store errors to `400`. RED: 2 controls (missing → "already exists"; renamed table → 400).
- ✅ **Fix:** `NotFound`/`Corrupt` variants, hash by the writer's `digest_sha256_hex`, `projection_refusal` (500 / 409 `publication_conflict`), `publication_refusal` on the verb's other store calls. Two legs changed and recorded. 8/10 hand mutants caught; the 2 missed (`publications::load`, `mark_effective`) unreachable live, predicted.

## 2026-09-29 — Tranche 6c: `.11.64` opened; tranche 6 closed (`SIGNOFF-REPAIR.11.9.1.5.3`)

`REASONBRAID-DOC-0200`.

- 🔍 **6c:** 9 clauses: 5 handled (.7.4.3, .7.4.4, .11.55.1, REPAIR-0398, REPAIR-0397), 1 attach (`.11.4`: `threads.rs` header still says auto-accept), 1 unowned → `.11.64` (class 2: `record_decision` autocommit insert + unconditioned update, no uniqueness on `proposal_id`, any insert error → `Duplicate`), 2 none. 12 records left (tranche 7).
- ✅ **Tranche 6 closed:** 48 clauses, six leaves; frontier → `.11.60`.

## 2026-09-29 — Tranche 6b: 19 clauses, `.11.63` opened, two attaches; broad run green (`SIGNOFF-REPAIR.11.9.1.5.2`)

`REASONBRAID-DOC-0199`.

- 🔍 **6b:** 6 handled, 5 owned (`.8.1`: challenge tracking, expired re-invite), 2 attach (`.8.1` reviser not bound to author; `.11.4` node_enrollment comment "second token unissuable"), 2 unowned → `.11.63` (verdict `target_digest` and synthesis `sources` unchecked), 2 declined, 2 none. `--classified` clean, 15 left.
- ✅ **Broad run at REPAIR-0565:** 51 suites, 581 passed, 0 failed, demo green (`target/r11_57/broad_0565.log`).

## 2026-09-29 — Tranche 6 sized on text and split; 6a opens .11.59–.11.62; tranche 5's sizes corrected (`SIGNOFF-REPAIR.11.9.1.5.1`)

`REASONBRAID-DOC-0198`.

- 🔍 **6a:** 20 clauses: 6 handled, 1 owned (`.8.1`), 9 unowned, 2 declined, 2 none; `--classified` clean, 21 records left. New: `.11.60` (class 2: `projections::load` maps any error to `Duplicate`, bundle never hashed before write), `.11.62` (class 2+3: unknown/negative usage settles as `None` = nothing spent; `LocalBudget` in memory), `.11.59` (class 3: RX answer consumed nowhere), `.11.61` (class 3: no-record row unreachable).
- ⛔ **Own error:** DOC-0194's sizes were `len(str(record))` via a silent fallback. Calibrated measure reproduces 1,405: tranche 5 is 7,299 (3,757/2,168/1,374). Also fixed in passing: the resource row called `.7.1.5` open and blocking (closed REPAIR-0499).

## 2026-09-29 — LIVE_STATUS's table names no leaf, and PLAN-STATES-TARGETS refuses one there (`SIGNOFF-REPAIR.11.44`)

`REASONBRAID-REPAIR-0566`.

- 🔴 **Census:** 9 blocking leaves open, all under `.11`; the table was false in 8 rows (the *Corrective review* log and the Phase 0–6 "repairs are `.3`–`.4`" rows). Gate RED on the old table: 9 rows.
- ✅ **Fix:** the table states standing facts with derived pointers; the gate reads `## Current status` to the next `## `, refuses a missing heading, and gains backticked one-level paths. 5/5 hand mutants caught. Book `roadmap.md` states the rule for both. Opened `.11.58` (deferred): 3 stale `active` parents.

## 2026-09-29 — A self-test's real-process arm tolerates a listed pid that exits before its probe (`SIGNOFF-REPAIR.11.57`)

`REASONBRAID-REPAIR-0565`.

- 🔴 **Root cause:** `census_retained_fixtures.py --self-test` took the first root pid from `ps -axo pid=,uid=` and failed if signal 0 read it absent. The hook hit it on pid 419, a short-lived root process from after the pid wrap, and REPAIR-0564 was refused once. RED by injection reproduces the hook's exact message.
- ✅ **Fix:** `foreign_liveness_check` — absent is a failure only if `ps -o pid= -p` still lists the pid after the probe; else try the next candidate; none left → NOTE. Four injected arms (race, liar, no survivor, the second look itself). 6/7 hand mutants caught; the real arm's `append` is unreachable without a lying kernel.

## 2026-09-28 — The network view names roles by their ids; the book stops calling it a pseudonym (`SIGNOFF-REPAIR.11.46`)

`REASONBRAID-REPAIR-0564`.

- 🔍 **Measured:** a foreign tenant holding a role id: invite 400, presence 404, profile 200 at the network view, card 403 — no reach beyond the listing, so class 3 only. The profile leg's unfiltered mutant caught.
- ✅ **Narrowed:** "network pseudonym" → "network view" in the book, code and test comments; `.11.46.1` deferred (per-reader pseudonyms).

## 2026-09-28 — R2 reads RSS 2.0; a nested archive is known by its content (`SIGNOFF-REPAIR.11.54`)

`REASONBRAID-REPAIR-0563`.

- 🔴 **Root cause:** every feed → `atom_syndication` (refuses `<rss>`); `is_archive_name` by extension only. RED: 2 worker controls.
- ✅ **Fix:** root-element dispatch + `extract_rss` on quick-xml 0.41 (entities arrive as `GeneralRef`; predefined + char refs resolved); `is_archive_bytes` (zip×3, gzip, tar, bzip2 with block magic, xz, 7z) checked before the ratio brake. `cargo mutants`: 6 missed in the signatures → a table test → 13/13 caught.

## 2026-09-28 — Retention class is one of three; tombstones carry the given time (`SIGNOFF-REPAIR.11.53`)

`REASONBRAID-REPAIR-0562`.

- 🔴 **Root cause:** free-text `retention_class`; sweep matched two; `deleted_at = now()`. RED: 4 failures.
- ✅ **Fix:** submit refusal + `migrations/0117` (convert unknown → standard, VALID CHECK); `expire_due`/`tombstone_in` take `at`. ⚠️ First draft used `NOT VALID` + a widened sweep: an UPDATE still checks a NOT VALID constraint, so one legacy row fails the whole sweep — caught by the control. 5/5 mutants caught.

## 2026-09-28 — `make showcase`: live system, answering agents, page, status CLI, feedback file (`SHOWCASE.1`)

`REASONBRAID-SHOWCASE-0001`.

- ✅ `scripts/showcase.py` (`up` | `status` | `--self-test`): ephemeral PG under `target/showcase/`, rb-server :4310, two fake-adapter rb-nodes, loopback page :4320 (ask via the CLI, derived progress, evidence links, feedback → `target/showcase/feedback.jsonl`). Skips its cargo build while another runs.
- 🔴 **Its own first run failed:** tokens bound to `showcase-host`, nodes presenting `dev-host` → agents exited unseen; now `--host-claim` matches, the start waits for "enrolled", the page shows agent state. ⚠️ SIGINT from a non-interactive background start is inherited ignored; the script installs `default_int_handler`.

## 2026-09-28 — A replay of an earlier incarnation's work needs the possible-duplicate authorization (`SIGNOFF-REPAIR.11.52`)

`REASONBRAID-REPAIR-0561`.

- 🔴 **Root cause:** the duplicate path admitted only `retry_requires_authorization` rows, a report a lost journal cannot send; RED live: plain replay `200`, provider invoked on both machines.
- ✅ **Fix:** `possibly_run_by_an_earlier_incarnation_in_tx` (`offered_at` < current incarnation's `valid_from`); plain replay `409`; duplicate path admits it and holds the original reservation. R2–R4 caught; R1 survived and removed the "no result" clause (a returned result is a certain re-run).

## 2026-09-28 — The call's initiator is re-authorized at close (`SIGNOFF-REPAIR.11.47`)

`REASONBRAID-REPAIR-0560`.

- 🔴 **Root cause:** `close_call`'s `is_initiator` was a string comparison; RED live: grant revoked, close `200`.
- ✅ **Fix:** named AND `authorize_guarded(ThreadInvite, thread)`. ⚠️ The first non-initiator leg did not discriminate (the joiner lacked `thread_invite`); with the grant seeded, the drop-the-name mutant is caught.

## 2026-09-28 — Imported claims land self_asserted; the schema control sees its rung (`SIGNOFF-REPAIR.11.45`)

`REASONBRAID-REPAIR-0559`.

- 🔴 **Root cause:** `profile_admin` wrote `card.profile` verbatim (RED: forged `certified` landed); the schema control sent `sha256:00000000`, so it passed with the rung deleted (measured, 8 passed).
- ✅ **Fix:** cap every imported claim at `SelfAsserted`; recomputed digest + asserted message in the control. Mutants S and C2 caught live. "byte-identical regeneration" and "origin's own records" claims corrected in `cards.rs`, `receipts.rs`, `profile_admin.rs`, `profiles.md`.
- ✅ **Batch broad run** at `f66ff90e`: 577 passed.

## 2026-09-28 — Runs name the incarnation at fold time; the book narrowed (`SIGNOFF-REPAIR.11.48`)

`REASONBRAID-REPAIR-0558`.

- 🔍 **Measured:** `a_run_names_the_incarnation_current_when_its_result_folds` — the run names the post-offer incarnation. `offered_at` is write-once and a result carries only `attempt_id`, so no server-side anchor is right; `.11.48.1` deferred (node reports its incarnation).
- ✅ **Decided and written down:** unusable results are events with no effect (§10.6 receipt semantics); reported usage is trusted as the tenant's own (`budget.md`). Bar revised class 2 → 3; the pin's mutant (oldest incarnation) caught.

## 2026-09-28 — An approval is one transaction holding its proposal (`SIGNOFF-REPAIR.11.55.1`)

`REASONBRAID-REPAIR-0557`.

- 🔴 **Root cause:** `record_approval` read the stage unlocked, then INSERT + UPDATE on the pool; any insert error became `Duplicate`. RED live: two concurrent approvals both `200`; failed stage write left the row; CHECK-refused insert said "already exists".
- ✅ **Fix:** `pool.begin()`, `FOR UPDATE`, every read and write on the tx, `is_unique_violation()` only for `Duplicate`. M1/M3/M4 caught live; M2 (`AND status = 'decided'`) survives, equivalent under the lock. `.11.55.2` deferred: policy verbs write no authorization record.
- 🧹 12 retained failure clusters retired via `census_pg_test_clusters.py --retire --confirm` (642 MB).

## 2026-09-28 — The reconciler judges the head's effective channel (`SIGNOFF-REPAIR.11.56`)

`REASONBRAID-REPAIR-0556`.

- 🔴 **Root cause:** `reconcile`'s `Effective` arm compared only the immutable ref; RED live: moved channel → `Consistent`. ⚠️ The leaf's first text blamed the quiet-pair unit test; it is the superseded case (no superseded state exists) and correct.
- ✅ **Fix:** `expected_channel` for the head only (`git_object_ids[1]`, unless another staged/effective publication in the repository recorded it as `expected_effective`); live legs for moved, deleted, superseded and failed-does-not-supersede. `cargo mutants` on the matrix: 6/6 viable caught; driver hand mutants D1 (never superseded), D2 (failed supersedes) caught live.

## 2026-09-28 — The grant checks require a live boundary (`SIGNOFF-REPAIR.11.55`)

`REASONBRAID-REPAIR-0555`.

- 🔴 **Root cause:** `grant_is_live`/`grant_held_by` read `authority_grants` alone; RED live: approval accepted and recorded under a not-yet-valid and under a revoked boundary.
- ✅ **Fix:** one `LIVE_GRANT_ACTIONS` predicate joining `enrollment_boundaries` (status + window) for all 7 call sites; three refusal texts corrected. H1–H3 hand mutants each caught by its own leg. `authority.md`'s stale "not holding" sentence (settled by REPAIR-0503) corrected.
- 🔴 **Opened:** `.11.55.1` (class 2): `record_approval` is an unlocked read and two pool statements.

## 2026-09-28 — IPv6 literal hops classified; hops keep scheme and port; `classify_v6` allow-lists (`SIGNOFF-REPAIR.11.50`)

`REASONBRAID-REPAIR-0554`.

- 🔴 **Root cause:** `git.rs` parsed `url.host_str()` (IPv6 stays bracketed) as `IpAddr`, so `[::1]` and `[::ffff:127.0.0.1]` hops were followed unclassified; RED live, both `Ok(200)`. `classify_v6` ended `_ => Public`.
- ✅ **Fix:** `literal_ip` on the typed `url.host()` for pre-flight and hops; `hop_leaves_origin` (scheme + `port_or_known_default`); `classify_v6` public only in `2000::/3` minus `2001::/23`, `2001:db8::/32`, `2002::/16`, `3fff::/20`. `cargo mutants --in-diff`: 18/19 viable caught; the `fec0` arm's survivor caught after the control asserted the class `private`.

## 2026-09-28 — Tranche 5c: 20 clauses; grant checks never read the boundary, the reconciler never judges `refs/rb/effective` (`SIGNOFF-REPAIR.11.9.1.4.3`)

`REASONBRAID-DOC-0196`.

- 🔍 **Census:** 7 handled, 7 attach, 1 unowned, 3 declined, 2 none. Tranche 5 closed: 104 clauses, 22 records, `.11.45`–`.11.56` opened.
- 🔴 **Opened:** `.11.55` (class 2/3: `grant_is_live`/`grant_held_by` have no `enrollment_boundaries` join; 7 call sites) and `.11.56` (class 2/4: `reconcile`'s `Effective` arm ignores `git.effective`; `the_consistent_pairs_are_quiet` asserts a moved channel as consistent).
- ⚠️ **Fixing `.9.2`'s stale `active` Status** made `QUALIFICATION-CURRENCY` read its two book rows: the wall-clock one was repaired at REPAIR-0401, and the reconciler one was a false ✅ in DOC-0166's census, corrected beside it.

## 2026-09-28 — Tranche 5b: 33 clauses; retention class unchecked, R2 refuses RSS (`SIGNOFF-REPAIR.11.9.1.4.2`)

`REASONBRAID-DOC-0195`.

- 🔍 **Census:** 7 handled, 7 owned, 13 attach, 5 unowned, 1 none. Attached: the IPv6 hop's record and the dead `numeric_ambiguous` arm to `.11.50`; fetcher latent limits (u8 hops, default port, deflate-as-raw, `text/*` trusted, R1 pre-flight DNS) to `.11.51`; sync `thread::sleep` extraction on the async handler to `.7.3.4`.
- 🔴 **Opened:** `.11.53` (class 3: `retention_class` free text, sweep knows two; `deleted_at = now()`; bytes kept, unstated) and `.11.54` (class 3: `rss+xml` advertised, Atom parser refuses `<rss>`; nested archive by extension only).

## 2026-09-28 — Tranche 5a: 51 clauses; an IPv6 redirect escapes the destination check (`SIGNOFF-REPAIR.11.9.1.4.1`)

`REASONBRAID-DOC-0194`.

- 🔍 **Census:** `.11.9.1.4` split three ways by narrowest candidate (`.5.3` 10 records, `.7.3` 7, `.2.2` 5). 5a: 24 handled, 26 unowned, 1 declined; evidence gathered by three read-only passes, every live clause re-read by hand.
- 🔴 **Opened:** `.11.50` (class 1/3: `git.rs` hop policy parses `host_str()`, bracketed for IPv6, so an IPv6 literal hop is unclassified and hyper-util dials it; `classify_v6` default-public), `.11.45` (cards: claimed confidence verbatim, origin unauthenticated, schema control rung-blind), `.11.46` (presence raw `role_id` vs "network pseudonym"), `.11.47` (close by name), `.11.48` (run → current incarnation; unusable results acked), `.11.52` (lost-machine replay without `allow_possible_duplicate`); deferred `.11.49` (quota denial rows), `.11.51` (R1 file walk).

## 2026-09-28 — The ownership gate sees D, R, migrations and hooks; one code definition (`SIGNOFF-REPAIR.11.40`)

`REASONBRAID-REPAIR-0553`.

- 🔴 **Root cause:** `--diff-filter=ACM` plus a private glob (no `migrations/`, `.githooks/`, `scripts/`), a second copy of `.doctrine/code_paths.txt`. RED in a throwaway index: migration, hook, deletion each rc=0. History: 1007 commits, none used the gap.
- ✅ **Fix:** `check_task_acceptance.sh --code-paths` is the one definition (seam read from the index only; seam and default gain migrations, hooks, Cargo files); both gates `--no-renames`, all statuses, a tree must be a present `docs/tasks/<TREE>.md`; `SPINE_ALLOW_UNOWNED` removed. New `--self-test`, 10/10 hand mutants killed. ⚠️ The self-test cannot see its own `GIT_INDEX_FILE` isolation; an outside control does.
- 🔴 **Opened:** `.11.44` (class 3): `LIVE_STATUS.md`'s *Corrective review* row says work "follows" that closed at REPAIR-0544.

## 2026-09-28 — A replaced recruitment response moves its time (`SIGNOFF-REPAIR.11.42`)

`REASONBRAID-REPAIR-0552`.

- 🔴 **Root cause:** `ON CONFLICT … DO UPDATE SET response_kind, payload` left `created_at`; the inspection's `"at"` is that column. RED: decline then defer, both at `08:50:14.601048`.
- ✅ **Fix:** `created_at = now()` in both upserts; the comment states replacement. Mutant caught live; `mcp_write`/`federation` pass.

## 2026-09-28 — `ROADMAP.md` states targets; `PLAN-STATES-TARGETS` keeps it so (`SIGNOFF-REPAIR.11.43`)

`REASONBRAID-REPAIR-0551`.

- 🔴 **Root cause:** a hand-kept frontier narrative in the frozen plan (13 leaf references, stale since at least `.3.3.4.3.3.3.3.2.3.2`), while the book's roadmap page refused the same copy.
- ✅ **Fix:** stable pointers plus a deviations-go-to-the-qualification-page sentence; `scripts/check_plan_states_targets.py` (reads the index; RED 13 → OK), registered; the two pattern mutants caught.
- ⭐ The director's lockstep rule, mechanised where it can be: a status narrative cannot be kept true by hand, so the gate keeps it out rather than checking it.

## 2026-09-28 — `POST /v1/snapshots` refuses a wrong `byte_length` (`SIGNOFF-REPAIR.11.41`)

`REASONBRAID-REPAIR-0550`.

- 🔴 **Root cause:** `snapshots::submit` verified the digest and stored `byte_length` as declared; a true resubmission REPLAYED onto the wrong row (RED: `21` stored for 20 bytes).
- ✅ **Fix:** `SnapshotError::LengthMismatch` after the digest check, refused 400 naming both. The four server packs already pass the true length. Disabled-check mutant caught live.
- 📋 **Opened:** `.11.43` (the director's lockstep rule: `ROADMAP.md`'s status preamble is weeks stale).

## 2026-09-28 — Tranche 4e: 17 clauses; `byte_length` unchecked, a changed response keeps its first time (`SIGNOFF-REPAIR.11.9.1.3.5`)

`REASONBRAID-DOC-0193`.

- 🔍 **Census:** 10 handled, 5 owned, 2 unowned. Four handled by REPAIR-0545/-0515 from this week.
- 🔴 **Opened:** `.11.41` (class 3/2: `POST /v1/snapshots` stores the declared `byte_length`; `evidence.md` says it is the stored length) and `.11.42` (class 2: `record_response` upsert keeps `created_at`, and the inspection's `"at"` pairs the new answer with the old time).

## 2026-09-28 — The invite checks enrollment and bounds its TTL (`SIGNOFF-REPAIR.11.39`)

`REASONBRAID-REPAIR-0549`.

- 🔴 **Root cause:** `threads.rs` parsed the role id's format only and computed `now + ChronoDuration::seconds(secs)` on the caller's integer: `i64::MAX` panics (`TimeDelta::seconds out of bounds`), and a negative is stored as expired on arrival.
- ✅ **Fix:** `agent_roles` tenant check (one message for elsewhere/nowhere), `1..=INVITATION_TTL_MAX_SECONDS` (365 days). RED live; H1–H3 hand mutants caught. `decline_expiry_and_reinvitation` used `-1` as a shortcut and now waits out a 1-second TTL.
- ⭐ A test built on a defect is part of the defect's reach; changing it is part of the repair, not collateral.

## 2026-09-26 — Tranche 4d: 23 clauses; the ownership gate is blind, the invite trusts its body (`SIGNOFF-REPAIR.11.9.1.3.4`)

`REASONBRAID-DOC-0191`.

- 🔍 **Census:** 17 handled, 3 unowned, 1 owned, 1 declined, 1 none. Two measured live with a throwaway probe (reverted): foreign-role invite `200` / accept `403`+`404`; TTL `i64::MAX` → the request's connection drops.
- 🔴 **Opened:** `.11.40` (class 4: `--diff-filter=ACM` plus a narrow code list; a second copy of `.doctrine/code_paths.txt`) and `.11.39` (deferred; the trigger fired).

## 2026-09-26 — `.8.1.1.6` closed by census: every narrow reading holds (`SIGNOFF-REPAIR.8.1.1.6`)

`REASONBRAID-DOC-0190`.

- ✅ **Census:** no recusal code (`git grep -il recus` → 0); ballots filed under the AUTHENTICATED caller (`crates/reasonbraid-server/src/api.rs:9069`/`:9706`), delegation included; finality refused and controlled (`crates/reasonbraid-server/tests/profiles.rs:18291`). Mechanisms deferred as `.8.1.1.6.1`.
- ⭐ When the book already states the limit, a class-3 leaf asks whether the stated fallback is TRUE, not whether the feature exists.

## 2026-09-26 — `role_weighted`/`human_committee` stay refused until designed (`SIGNOFF-REPAIR.8.1.1.4`)

`REASONBRAID-REPAIR-0548`.

- ✅ **Decided:** the leaf's false claim was already gone (`.8.1.1.2` refuses both at creation). What remained was the decision, recorded; the design is `.8.1.1.4.1`, deferred with a trigger. Both refusals now name the deferral (RED first on the message).
- ⭐ `.12.2`'s instrument found this leaf: its state was only `- Opened: pending`, and my Status-only census had never listed it.

## 2026-09-26 — `census_open_leaves.py` derives the exit count; REPAIR-0546's "no class 1–3 open" was false (`SIGNOFF-REPAIR.12.2`)

`REASONBRAID-REPAIR-0547`.

- 🔴 **Root cause:** a hand count from `- Status:` lines misses 13 open leaves recorded as `- Opened: \`pending\``, 7 of them blocking class 3. My MEMORY census used that method, and REPAIR-0546 published the false sentence.
- ✅ **Fix:** the instrument (three state forms, bar classes, `--check` refusing an unbarred open leaf) in the project gate; 4 blocked leaves classified deferred on their named triggers.
- ⭐ Its first version treated a shell `# comment` inside a code fence as a heading and read three closed leaves as open. Reading the closing commits before "repairing" the records caught it, and repairing them would have produced a second Status line. Verify before acting on an instrument's first output.

## 2026-09-26 — `SemanticLosses` loses its `Default`; `.6.3` closes (`SIGNOFF-REPAIR.6.3.1`)

`REASONBRAID-REPAIR-0546`.

- 🔴 **Root cause:** `#[derive(Default)]` on a loss record means "nothing lost"; both mappers used it, and two tests asserted `== SemanticLosses::default()` under messages saying all five were lost. `response_message` never set `task_id`.
- ✅ **Fix:** no `Default`, `SemanticLosses::ALL_LOST`, and `task_id` set. RED 4/5; `cargo mutants` made only 3 unviable mutants, so 4 hand mutants cover the literals.
- ⭐ A test compared against the value under test (`== SemanticLosses::default()`) cannot fail when that value is wrong. The fix spells the expected record field by field in the test.

## 2026-09-26 — `.6.3` censused: the A2A facade's loss record lies, and so does its test (`SIGNOFF-REPAIR.6.3`)

`REASONBRAID-DOC-0187`.

- 🔍 **Census:** `reasonbraid-a2a` has no consumer in the workspace. `map_message`/`map_task_request` record `SemanticLosses::default()` (all false) against docs saying all five are lost, and the test asserts that default under the message "all five dimensions lost". `response_message` drops `task_id`.
- 📋 **Opened:** `.6.3.1` (blocking class 4/3) and `.6.3.2` (the build half, deferred until a product surface accepts A2A).

## 2026-09-26 — The freshness horizon moves to the citation; a replay refreshes it (`SIGNOFF-REPAIR.7.4.9`)

`REASONBRAID-REPAIR-0545`.

- 🔴 **Root cause:** `snapshots::replay` wrote `refreshed_at` only, and `fresh_until` lived on the SHARED `evidence_snapshots` row, so the first acquirer decided every tenant's stale list. The replay also discarded its refresh error.
- ✅ **Fix:** migration 0116 moves the horizon to `evidence_citations` (backfilled, shared column dropped); `record_citation` upserts it, and the reads take the reader's. RED 4/5, four live hand mutants, and an upgrade control.
- ⭐ The bound-instants census had judged `evidence_snapshots.fresh_until` "written and never read back", yet the stale list had always read it: the right verdict for a false reason. A reason is a claim too, and only moving the site made anyone read it again.

## 2026-09-26 — A real SIGKILL between the CLI's writes, qualified; `.3.3.4.3` closes (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.3`)

`REASONBRAID-REPAIR-0544`.

- ✅ **Qualified:** `kill_point::reached`, a `debug_assertions`-only self-SIGKILL at `publish:<checkpoint>#n` and `bootstrap:{pending,outcome}-published`. Seven cases, every recovery exact, no repair needed. Release carries no hook (`strings target/release/rb` → 0).
- 🔴 **Survivor:** `bootstrap_flow.rs:108:58 && → ||` (resume matching after cleanup) was uncovered, because every resume control ran while a request was pending. Now controlled.
- ⭐ A structural cascade closed five leaves up to `.3.3.4.3`. No class-2 blocking leaf remains open.

## 2026-09-26 — Abrupt writer death with a surviving descendant, qualified; the lock refusal corrected (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.2`)

`REASONBRAID-REPAIR-0543`.

- ✅ **Qualified:** the test binary re-executes itself as an embedded writer (an `#[ignore]`d test gated by an env var), hands its lock description to a python descendant (witnessed by dev:ino), and is SIGKILLed. Successors refuse in under 1 s, bytes unchanged, then proceed once the descendant exits; the pending key survives.
- 🔴 **Fixed:** the refusal told the operator to "retry after it finishes" when no writer exists. It now names "a writer, or a process a writer started".
- ⭐ Two harness lessons. A release signalled by a file inside a fixture directory that is removed right after needs an acknowledgment, or the descendant misses it (three orphans, ended by verified path). And `pgrep -f "os.fstat(2)"` never matches: the parentheses are an ERE group.

## 2026-09-26 — Keyed bootstrap recovery qualified across a server restart (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.1`)

`REASONBRAID-REPAIR-0542`.

- ✅ **Qualified:** `bootstrap_recovery_survives_a_server_restart`: outage resend fails and keeps the key; a fresh `ApiState` on the same pool and address replays the original IDs; counts `(1, 1, 2)` unchanged. Server and harness hand mutants each caught.
- ⭐ My own limit text one commit earlier said filesystem failure was untested; `publication_failures_keep_complete_snapshots_and_recover_reserved_work` injects faults at all five replacement checkpoints. A census that lists controls by name is what caught it; a limit written from memory drifted within one commit.

## 2026-09-26 — `.3` censused: 6 of 9 clauses held; restart, inherited descriptor and mid-publication kills open (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.3`)

`REASONBRAID-DOC-0186`.

- 🔍 **Census:** each clause mapped to named controls. Three residuals: a server restart (measured only within one process), abrupt death with a surviving descendant (only normal release controlled), and a real kill between publications (held only by composition).
- 📋 **Opened:** `.3.1`–`.3.3`. `.3.3` needs a deterministic pause where nothing external happens; the candidate is a `debug_assertions`-only failpoint.

## 2026-09-26 — The CLI chapters describe the recovery the CLI has; `.2.4` and `.2` close (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4.2`)

`REASONBRAID-REPAIR-0541`.

- 🔴 **Root cause:** five book statements outlived their repairs (REPAIR-0031, -0101, `.9.3.4.1`), and nothing bound the chapter to the code. `git grep -ln "cli-bootstrap-state" -- crates` was empty.
- ✅ **Fix:** present-tense rewrite, examples checked against the printing code, and `state_store::book_examples`, which `include_str!`s the chapter and decodes each JSON block through `codec::decode` / `bootstrap_flow::decode_outcome`. An unknown shape fails. Two falsifications bite.
- ⭐ The interruption limit was about to be written as "not tested", which is false in the pessimistic direction: two kill controls exist. A limit is a measurement too.

## 2026-09-26 — The ordinary CLI writers bind the reply to the request (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4.1`)

`REASONBRAID-REPAIR-0540`.

- 🔴 **Root cause:** `run_enroll_with_recovery` (ordinary branch) and `run_thread_create_in_store` read the reply with `unwrap_or_default()`; the store validates shape, never the binding. RED 8/8: 3 recorded silently, 5 refused as LOCAL state after a 200.
- ✅ **Fix:** `enrollment_binding` (kind, name, canonical principal of that kind, canonical tenant equal to the one asked for) and a canonical `thread_id`, both checked before `state_mut()`; `malformed server response`. 13/14 mutants caught via `cargo mutants --in-diff … --in-place`, 1 unviable.
- ⭐ `cargo mutants --in-diff <git diff>` scopes mutants to the leaf's own lines, and `--in-place` reuses the warm target dir (6 s baseline build). Both suit a leaf whose change is a few functions in a large file.

## 2026-09-26 — `.2.4` censused: no obsolete recovery path; two ordinary writers take the reply on trust (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4`)

`REASONBRAID-DOC-0185`.

- 🔍 **Census:** 3 request consumers, 3 state writers (4 open sites), 0 dead or deprecated CLI paths. `StateFile::save` has no production caller. The unkeyed server bootstrap is live (load harness), so it is not obsolete.
- 🔴 **Opened:** `.2.4.1` (class 2): `crates/reasonbraid-cli/src/lib.rs:683/687/857` record `principal_id`/`tenant_id`/`thread_id` via `unwrap_or_default()` and never compare the tenant with `--tenant`. `.2.4.2` (class 3): `cli.md` says keyed recovery is "not implemented yet"; it has been since REPAIR-0031. `.11.38` (deferred): 19 display-only defaults.
- ⭐ DOC-0162 classified this leaf from its Owns line ("obsolete recovery paths … remain"). Measured, that half was empty and the real residue was elsewhere. A classification made from a leaf's wording is a hypothesis until its census.

## 2026-09-26 — Every malformed request now gets a reason code (`SIGNOFF-REPAIR.11.36`)

`REASONBRAID-REPAIR-0539`.

- 🔴 **Root cause:** 52 handlers destructured axum's `Json<T>`, whose rejection is plain text with no `code`.
- ✅ **Fix:** `api::ApiJson` / `node_channel::NodeJson` extractors over one `api::json_rejection` (axum's status kept, `{code: invalid_command, message}`); a source guard over every file; `json_body`'s lone `400` becomes `422`.
- ⭐ My first cut flattened `422` to `400`, reversing `.9.2.1.2.3`'s recorded two-level convention — the knowledge note that already records this mistake. The corpus refused it at once.

## 2026-09-26 — Tests no longer leave empty folders behind, and the scripts review is complete (`SIGNOFF-REPAIR.11.3.6`)

`REASONBRAID-REPAIR-0538`.

- 🔴 **Root cause:** a hand-made `DirBuilder` directory, only its dump removed on success (`remove_file(…).ok()`).
- ✅ **Fix:** a `Fixture` (removed on pass, retained on failure) plus an assertion that the directory is gone after the drop; 46 empty leftovers removed with an empty-only `find … -empty -delete`.
- ✅ `.11.3` CLOSED with a closing census.

## 2026-09-26 — The demonstration's "this did not happen" checks can no longer pass by accident (`SIGNOFF-REPAIR.11.3.7`)

`REASONBRAID-REPAIR-0537`.

- 🔴 **Root cause:** `! cmd | grep -q x` judges only grep; `curl -s > file` ignores the status; `probe_poll` accepted any answer.
- ✅ **Fix:** `scripts/lib/demo_checks.sh`: `absent` (command must succeed with output) and `fetch` (2xx or fail, body kept); 3 negative checks, 12 captures and the poll probe converted; a shape guard keeps the old forms out.
- ⭐ A mutant ignoring the command's status survived: the test's failing command was silent, so the no-output rule masked it. A failing-but-printing command is now its own control.

## 2026-09-26 — The load test measures exactly what it was asked to (`SIGNOFF-REPAIR.11.3.4`)

`REASONBRAID-REPAIR-0536`.

- 🔴 **Root cause:** a rounded-up per-worker count and no validation; no curl timeout; `wait $PIDS`; percentiles over every line; fixed port/output, any-listener readiness, relative bin root, unreaped server.
- ✅ **Fix:** `scripts/load_summary.py` (unit-tested summary); exact split; `--timeout`; per-pid waits; own-server readiness; per-run output; URL off argv; setup requires 200 and ids. Closing census of `.11.3`: argv and readiness guards over all five scripts.
- ⭐ My mutant driver hung 5 h 47 min: `pg_ctl start` with captured output leaves the pipe with the postmaster. Log to a file, bound the call, check long jobs.

## 2026-09-26 — The development environment checks its own server and cleans up honestly (`SIGNOFF-REPAIR.11.3.3`)

`REASONBRAID-REPAIR-0535`.

- 🔴 **Root cause:** any-listener `curl` readiness; `pg_ctl stop || true; rm -rf`; no `cd "$ROOT"` before a bare `cargo`; a fixed CLI-state path; a residue census over every run's directory.
- ✅ **Fix:** `server_ready` (own pid + own startup line + answering); `teardown` removes only when no server runs (status → stop → status), reports and exits 1 otherwise; `cd "$ROOT"` + `project_env.py`; per-run CLI state; URL off argv.
- ⭐ Scenarios first shown holding on the unmodified script; 5 of 5 mutants caught. My harness stalled once on `kill -INT` to a background job (bash ignores SIGINT there); SIGTERM now.

## 2026-09-26 — The demonstration checks it is talking to its own server, and its two-host mode works (`SIGNOFF-REPAIR.11.3.5`)

`REASONBRAID-REPAIR-0534`.

- 🔴 **Root cause:** `curl -s -o /dev/null` readiness (any listener); `env.txt` echoed `$DATABASE_URL`; URL on `rb-server`/`psql` argv; ids pasted into SQL; remote words single-quoted. Remote mode had never run: `~` unexpanded, `./rb-node` one level too deep, `--fake-script` unquoted, the backgrounded `mkdir` pid race, a local certificate check.
- ✅ **Fix:** `server_ready <n>` (own pid + n-th post-bind startup line + port answers, else stop); `redact-env`; libpq environment; `lease_field` binds via psql variables on stdin; `remote_quote` (`%q`, leading `~/` kept); positional probe args; `node_files_present`; deterministic reaping (`read` not `$(cat)` after a kill).
- ⭐ Harnesses: a decoy listener, a stand-in ssh/scp with a separate home. 34/34 local and remote; 7 of 7 mutants caught (one judge written inverted, corrected).

## 2026-09-26 — A backup is never half-written and never readable by others (`SIGNOFF-REPAIR.11.3.1`)

`REASONBRAID-REPAIR-0533`.

- 🔴 **Root cause:** `pg_dump --file "$FILE"` wrote the final name directly, under the caller's umask, with the URL as its connection argument.
- ✅ **Fix:** `umask 077`; dump to a `mktemp` name, trap-removed on failure, `ln` into place (refuses an existing name); libpq environment via `pg-env`; `write-backup` by variable name.
- ⭐ Controls use a stand-in `pg_dump` on PATH that records argv and environment; the permission test was blind until the child got a permissive umask. 7 of 7 mutants caught.

## 2026-09-26 — The restore test can no longer overwrite the live database (`SIGNOFF-REPAIR.11.3.2`)

`REASONBRAID-REPAIR-0532`.

- 🔴 **Root cause:** `restore.sh` gave `RESTORE_DATABASE_URL` to `pg_restore --clean` after checking only the dump; the URL rode argv.
- ✅ **Fix:** `guard-restore-target` (live host/port/db refused), a zero-relations emptiness check, and `backup_receipt.py pg-env`/`pg-names` exporting libpq's variables (fail closed on anything libpq cannot carry). No override. `redact` no longer raises on a bad port.
- ⭐ Controls: a populated target and the live database refused; a hostile ambient `PGSSLMODE`/`PGPASSWORD` passes only because they are cleared; a source guard keeps URL variables off `restore.sh`'s command lines. 7 of 7 mutants caught.

## 2026-09-26 — The operational scripts reviewed: six problems to fix (`SIGNOFF-REPAIR.11.3`)

`REASONBRAID-DOC-0183`.

- 🔎 **Census:** 6 artifacts (backup.sh, restore.sh, backup_receipt.py, dev.sh, load_harness.sh, demo_two_host.sh) + `tests/backup_restore.rs`; every goal-line and attached clause mapped to lines. Split `.11.3.1`–`.6` by script.
- 🔴 Live: `restore.sh` `--clean`s any target; the DB URL is argv everywhere and verbatim in the demo's `evidence/env.txt`; `backup.sh` writes the final name directly under the ambient umask; four readiness probes accept any listener on the port; `PER_WORKER` rounds up; 34 residue directories from the backup test.

## 2026-09-26 — The review page no longer lists problems that were already fixed (`SIGNOFF-REPAIR.11.37`)

`REASONBRAID-REPAIR-0531`.

- 🔴 **Root cause:** nothing compared `qualification-review.md`'s owner cells with the tree's statuses; 24 open rows had only `done` owners.
- ✅ **Fix:** each row read against its owner's record and the code (21 repaired, 1 refuted, 1 repaired+decided, 1 partial → `.4.4.11` deferred); `QUALIFICATION-CURRENCY` (`scripts/check_qualification_currency.py`, project slot, 0.03 s, `--self-test`) refuses an open row whose owners are all done or name no leaf.
- ⭐ The first hand census said 11: its regex read a leaf's Status only within four lines of the heading and silently skipped every other leaf.

## 2026-09-26 — Deployment records no longer blame database failures on the caller (`SIGNOFF-REPAIR.9.3.3.6`)

`REASONBRAID-REPAIR-0530`.

- 🔴 **Root cause:** 10 sites in `deployments.rs`/`corrections.rs` discarded the `sqlx::Error` (`map_err(|_| …)`, `Err(_) => Duplicate`, `.is_err()`), and the three correction handlers answered everything `400`; an unparseable expiry was `MissingExpiry`.
- ✅ **Fix:** `write_failure` (only `is_unique_violation()` is a duplicate) and `storage` (unrepresentable input vs store fault) in both enums; `CorrectionError::{Storage, UnrepresentableInput, MalformedExpiry}`; `api::correction_refusal`. Source guard `deployments::store_fault_classification` refuses the three discarding shapes in both modules. 12 of 12 viable mutants caught; the guard caught a planted line.
- ✅ `.9.3.3` CLOSED with a closing census (`.2.1` and `.4.1` deferred with triggers).

## 2026-09-26 — A drift record compares against what was actually assigned (`SIGNOFF-REPAIR.9.3.3.5`)

`REASONBRAID-REPAIR-0529`.

- 🔴 **Root cause:** `record_drift` checked the assignment's existence and stored the caller's `desired_digest` verbatim.
- ✅ **Fix:** the existence read returns the assignment's `desired_digest`; `CorrectionError::DesiredDigestNotAssigned` refuses a mismatch by name. Six fixtures re-seeded from `desired_pair`.
- ⭐ A mutant unbinding the lookup from the publication survived: no control had ever asserted the assignment is the (target, publication) pair. Added; 4 of 4 caught.

## 2026-09-26 — Only a target's own authority can decide what it runs (`SIGNOFF-REPAIR.9.3.3.7`)

`REASONBRAID-REPAIR-0528`.

- 🔴 **Root cause:** `assign` asked whether the target existed, never whose it was; the tenant binding is on the publication and targets are site-wide.
- ✅ **Fix:** `assign` takes the principal and asks `grant_held_by(target.owning_authority, principal, DeploymentTargetRegister)` before any publication lookup; `NotTargetAuthority` → `403 unauthorized` via `deployment_refusal`; the target lookup classifies store faults. Decision record added. 7 of 7 viable mutants caught, including the check's order and verb.
- 🔎 The qualification review's *citing an authority* row was stale since REPAIR-0184/0343; corrected. A scan finds 11 candidate rows owned only by done leaves: `.11.37` (row + gate).

## 2026-09-26 — The book no longer implies deployments roll out in stages (`SIGNOFF-REPAIR.9.3.3.4`)

`REASONBRAID-DOC-0182`.

- 🔎 **Census:** `wave` is declared, bound and selected back, never compared; nothing acts on `deployment_assignments` beyond recording and reading.
- ✅ **Decided:** a LABEL (`docs/decisions/2026-09-26_the-deployment-wave-is-a-label.md`); the sequencer is `.9.3.3.4.1`, deferred until the first code path acts on an assignment. The book's *canary wave* became *wave* with the limit stated.
- 🔎 Found `R-33-35-1` clause 2 (`assign` checks no authority over the target) attached to `.9.3` and owned by no child: opened `.9.3.3.7` (blocking, class 2).

## 2026-09-26 — A target's reports are kept, not overwritten (`SIGNOFF-REPAIR.9.3.3.3`)

`REASONBRAID-REPAIR-0527`.

- 🔴 **Root cause:** `record_receipt` overwrote `deployment_assignments.observed_*` in place, outside a transaction; there was nowhere to keep a second receipt.
- ✅ **Fix:** `migrations/0115` `deployment_receipts` (tenant copied from the publication, `BEFORE UPDATE` trigger refuses rewrites, FK to the assignment); `record_receipt` is one transaction under `FOR UPDATE OF a` (insert the row, `UPDATE … RETURNING` the pair; `load_assignment` retired); `GET /v1/deployments/{t}/{p}/receipts`; `DeploymentError::storage` + `UnrepresentableInput`.
- ⭐ The first ordering control was blind: without the lock the receipt queued on its INSERT's FK share lock, not on a statement naming the assignment. Watch widened; the lock mutant now fails on the ordering assertion. 13 of 13 viable mutants caught.

## 2026-09-25 — Only the principal a target names can report what it runs (`SIGNOFF-REPAIR.9.3.3.2`)

`REASONBRAID-REPAIR-0526`.

- 🔴 **Root cause:** `record_receipt`'s only gate was the tenant join, and `deployment_targets` had no column naming a reporter.
- ✅ **Fix:** `migrations/0114` adds `deployment_targets.reporter`; `TargetInput.reporter` is required, parsed by the new shared `api::parse_principal` and required enrolled AFTER the authority check (no enrolment oracle); `record_receipt` reads the reporter in its tenant join and refuses `NoReporter` / `NotTheReporter` by name. `DeploymentError::Storage` + `api::deployment_refusal` make the reporter lookup's store failure a `500`. Decision record added; renaming/replacing a reporter deferred (`.9.3.3.2.1`).
- ⭐ RED first live; 9 of 9 viable mutants caught (1 of the tool's unviable), including the check ORDER and the store-fault arm (withholding `agent_roles` for one request).

## 2026-09-25 — A deployment must deploy what its publication published (`SIGNOFF-REPAIR.9.3.3.1`)

`REASONBRAID-REPAIR-0525`.

- 🔴 **Root cause:** `deployments::assign` validated `desired_digest`'s shape only and never read the projection digest or `git_object_ids`; ADR-021 defines the desired pair as the publication's.
- ✅ **Fix:** the existing publication read LEFT JOINs `policy_projections`; `DeploymentError::{DesiredDigestNotProjection, DesiredRefNotRecorded}` refuse by name. Six fixture sites re-seeded through a `desired_pair` test helper, not relaxed. RED first live; 5 of 5 mutants caught (3 from `cargo mutants --list`, 2 hand SQL).
- 🔎 Opened `.9.3.3.5` (`record_drift` stores a caller-declared desired digest) and `.9.3.3.6` (14 store sites in `deployments.rs`/`corrections.rs` answered as the caller's).

## 2026-09-25 — A commit check no longer mistakes a setting's name for a waiver (`SIGNOFF-REPAIR.11.2.10`)

`REASONBRAID-REPAIR-0524`.

- 🔴 **Root cause:** `WAIVER_RE`'s `[A-Z][A-Z0-9_]*_WAIVER` had no right boundary, so `REPEATED_WAIVER_THRESHOLD` matched and WAIVER-ROUTING refused REPAIR-0523.
- ✅ **Fix:** `…_WAIVER([^A-Z0-9_]|$)`, and the gate's first `--self-test` (5 must-match, 5 must-not-match, 3 owner verdicts), discovered and run by `check_self_tests.sh`. RED against the old pattern; the drop-the-alternative mutant caught.

## 2026-09-25 — A policy can be reviewed more than once (`SIGNOFF-REPAIR.9.3.2`)

`REASONBRAID-REPAIR-0523`.

- 🔴 **Root cause:** `review_id = rev_{publication}_{trigger}` was the primary key, so the second review of a pair collided and `inserted.is_ok()` swallowed it (and every other insert error); the waiver trigger had no count, window or expiry.
- ✅ **Fix:** per-pair latest occurrence vs the pair's latest review; own ids; `policy_reviews_one_due` partial unique index (`migrations/0113`) named in `ON CONFLICT`; `REPEATED_WAIVER_THRESHOLD = 2`, `REPEATED_WAIVER_WINDOW_DAYS = 90`, in force; insert errors propagate. Decision record added.
- ⭐ The old control asserted the defect; rewritten with relative clocks, a backdated waiver and a trigger-forced insert failure. 8 of 8 mutants caught; broad run (migration).

## 2026-09-25 — A database failure is no longer reported as "that record does not exist" (`SIGNOFF-REPAIR.9.2.3`)

`REASONBRAID-REPAIR-0522`.

- 🔴 **Root cause:** 15 lookups (`lifecycle.rs` 11, `publications::stage` 4) were `.map_err(|_| <not-found>)`; `record_approval` answered a `grant_held_by` store error as an invalid proof; one stored-projection decode answered as a missing thread.
- ✅ **Fix:** `LifecycleError::{Storage, UnrepresentableInput, UnknownDecision}` + `LifecycleError::storage`; `api::lifecycle_refusal` (`Storage` → `500`); `publication_refusal` on `stage`; a source guard (`lifecycle::store_fault_classification`) refuses the pattern in both modules.
- ⭐ RED by renaming a table away for one request (sequential suite, restored before asserting); 5 hand mutants caught.

The entries before those above were rotated into reachable Git history at the
**twenty-second rotation** (`SIGNOFF-REPAIR.11.4.1.6`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show 84e5cd871e6d68e859f636c9f3a0aea72f390175:DEV_NOTES.md
```

That snapshot is 75200 bytes and 837 lines, and contains 114 dated
entries; its Git blob is `d1372ac2eb821eb38646c9ad1ed2c89a0c4ae811` and its SHA-256 is
`e02da12fa5fa63d4d1888685f2d091f9ed2925ac7323a423506a8f37ca08c213`. It carries the twenty-first rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **8 record(s) rotated out, 107 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
