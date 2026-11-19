---
answers:
  - Does quarantining a command retain a foreign caller's retirement scope?
  - What happens if a quarantine caller retires while the request waits?
  - Does quarantine still take Shared guards and preserve its audit behavior?
  - Does the existing protected guest profile qualify a Rust development verifier?
---
# Quarantine retains its caller's coordination

- **Type:** implementation and native qualification
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.1
- **Code leaf:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.1.1
- **Qualification leaf:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.1.2
- **Work unit:** REASONBRAID-REPAIR-0750
- **Date:** 2026-10-21
- **Named original:** b1ebb949810cda7e940e028d19b3c2b4db5639db
- **Custody:** target/peer_quarantine_r0750/
- **Qualification:** native checks completed 2026-10-22; DOC-0285 records final qualification after the committed R0750 implementation.

## The reproduced gap

The preliminary middleware check could see a live Role in B, then quarantine
would wait for A's guard and authorize against A's independently issued grant.
It retained no B guard. B's actual retirement could commit before the queued
quarantine applied, or while an earlier admitted quarantine was held at its
effect INSERT. R0747 owns the original seven-verb finding; this slice promotes
only quarantine into the ordinary effects suite.

Both worlds enroll their Human and Role over HTTP. The published trusted Rust
`create_grant` API issues finite A TenantAdmin authority for B's real Role under
A's actual parent boundary. This establishes no untrusted HTTP grant issuance.
The public channel enqueue API supplies a bounded stored inbox fixture with
NULL work-admission metadata. It establishes no runnable dispatch, provider
call, node journal or billing outcome.

The first attempt consumes exit 101 at compilation because the new fixture
omitted `std::sync::Arc`. Its complete log and stopped fixture are retained;
it provides no runtime qualification. The corrected baseline changes only that
import, leaving production unchanged.

The corrected native baseline consumes exit 101: 61 passes and exactly two
desired failures among 63 uniquely named controls, zero ignored or filtered.
All 59 pre-existing controls and the live/already-retired positives pass.
The queued request returns 200 after actual B retirement 200. The earlier
quarantine also lets B retirement 200 commit while its A effect INSERT waits.
Both failures occur at their intended lifetime assertions. Four structured
readbacks independently expose the orders, unchanged active A source/parent,
committed B retirement and exact quarantine transitions.

The complete 520349-byte command log occurs exactly once in its 520696-byte
outer log. `baseline_v2_verified.json` binds their hashes, summary, unique
named population, failure locations and bounded readbacks. Rust's captured
traces can separate a test's name from its terminal `ok`/`FAILED` line; the
first same-line-only reader refuses, and the corrected reader binds each
complete test segment to its terminal result before checking the summary.

## The retained contract

A Human keeps the original direct target Shared acquisition. A Role first
routes minimal identity/retirement tenant IDs under the target's Shared guard.
The final transaction retains the complete sorted and deduplicated scope set,
all Shared, through commit. Coincident target/caller scopes remain Shared:
quarantine changes no authority epoch and requires no tenant-wide exclusion.

After guard waits, the writer rechecks enrollment and refuses any newly
introduced unheld scope, then checks retirement before admission. A retired
caller receives 403, changed bindings 409. Neither refusal invents an admission,
effect or receipt. Storage, deadline and unconfirmed-commit errors delegate to
the canonical API mapping through the private `QuarantineError` type. Routing
and the final transaction share one 15-second operation budget.

The original postguard quarantine body is byte-exact, as are the preceding
node-admin code and the following inbox/attempt writers. Admission still
precedes reason validation. The node/command/tenant-bound row lock and update,
reason bounds, already-quarantined no-op, missing/foreign refusal and coupled
admission/effect/response time remain unchanged. No public request, response or
result type is widened.

## Native qualification

Strict all-target Clippy consumes exit 0 on the frozen 505 own inputs. Its full
184-byte log and consumed tool result are bound in fixed_clippy_result.json.
Native library tests consume exit 0: 293 pass, four ignored, zero failed or
filtered, with 297 unique named results. fixed_library_result.json binds their
full 24612-byte log, names and still-exact 505 own inputs. All 297 named outcomes
match R0749's retained library log, including the four default ignores.

The effects command completes successfully and the supervisor advances to
node_enrollment: 66 passes, zero failed, ignored or filtered. Its independently
derived unique named population is the original 63 plus the three Shared-holder
controls. All 59 pre-existing controls and all seven quarantine controls pass.
The complete 524322-byte command log is retained as fixed_command_1.log, SHA256
b80ddbc19ca35906cbcad23fbd2520557997146d6e48fe4911831e5eb25c9d18.
fixed_effects_verified.json binds its names and four bounded readbacks.
The complete ten-suite PostgreSQL runner subsequently consumes exit 0: 286
passes in order 66/26/60/2/34/22/16/46/7/7, zero failed, ignored or filtered.
Each suite's unique named outcomes agrees with its terminal summary. All ten
complete command logs occur exactly once in the complete 671102-byte outer
log, SHA256 c1931fa9108455f3ddeb96f6483d942187eabd57801356d8c5162bcfee8dba06.
fixed_pg_result.json binds the consumed runner exit, command populations and
still-exact 505 own inputs and three historical producers. The final-command
collector also consumes exit 0; byte custody is separate from the runner verdict.

The independent bounded readback reader first refused the unfinished command
without creating qualification. Reordering the four unchanged actual baseline
JSON rows puts each original race first; the reader separately refuses queued
retirement and overtaken earlier action at their intended lifetime assertions.
No fields are edited. The same falsified reader then qualifies all four repaired
readbacks. Live/earlier calls return 200 with one coupled admission/effect;
fresh/queued retirement returns 403 without receipt, admission or effect. The
earlier retirement has an actual guard wait and is unfinished during A's held
effect. Source/parent stay exact and finite-valid; A's epoch stays unchanged.
Only the two quarantine fields change on successful inbox mutation, with
database/receipt/effect timestamps coupled. Own 505 inputs and three historical
producer hashes remain exact after the complete ten-suite result.

The final output verifier first refuses the unfinished runner's nine summaries,
even under a hypothetical success status, without creating qualification. The
same producer later qualifies all ten complete summaries and named populations
after the actual runner exit is consumed. Native closure finds all 27 sampled
process IDs absent (28 observed identity tuples, ten groups), and the collector
PID absent. Port 64355 refuses with errno 61; the successful cluster and its
postmaster.pid are absent. The unchanged native handoff checker consumes exit 0.
These are positively sampled project identities, not an exhaustive historical
process census. Complete transitive compiler identity and full debug-dump
inspection are not claimed.

## Durable baseline replay

The generated diff is untracked. Recover the original four-case source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_quarantine_recipe.py target/FRESH-quarantine/baseline.patch
```

All 613 original lines form an exact prefix of the authored R0750 fixture.
The recipe excludes only the later Shared-holder controls. It preserves the
original structured readbacks, Serialize derives, corrected Arc import and
all requests/assertions. The named DOC0284 suite supplies the registration base.
The historical publisher omitted the new-module index header while retaining
the main-file index; a guarded formatter restores exactly that shape without
altering payload. With the archive absent, all 24,694 published bytes reproduce,
SHA256 `3b162659814a5ab86cff523a1d73397da7ca93692e469c47807c64c4701a5f3e`.
The raw 24,695-byte form differs by one blank context space. Six standalone Git
operations verify complete suite/module states, including deletion/recreation.
The ignored receipt identifies authored source, format and raw/published forms.
This adds no Rust compilation, PostgreSQL or new runtime qualification. Fresh
native replay requires separately owned historical build/schema setup.

The original baseline's two intended failures remain historical. The repaired
ordinary suite preserves its seven controls and existing qualification. No
stored patch blob or production mutation is used by the source-only recipe.

## Runtime custody

The compile-only failure's retained fixture is
`target/pg-tests/run-o_flyhav`, port 58968. The runtime baseline's retained
fixture is `target/pg-tests/run-aq00r72x`, port 59344. Each is stopped, its
postmaster.pid absent, its port refusing with errno 61, and its nine positively
sampled native identities absent. These are sampled closure checks, not a
complete transitive process census. Both retained clusters are cited by the
owning leaf before any cleanup.

During the first compiler wait, repeated near-fixed compiler CPU and active
syspolicyd matched the prior host-validation record. LLDB batch capture
consumes exit 0 and places the worker in dyld `__fcntl`/`Loader::mapSegments`
with `FileValidationInfo`; explicit detach succeeds. No build-duration
guarantee follows. OS/SDK and the pinned installed compiler are read-only
platform inputs; captures and all writable stores remain on the repository
volume.

The strict-lint run also advances from its initial library workers to dependent
targets. An exact-command-verified target backtrace again places the worker in
dyld validation and detaches successfully. Native open-descriptor censuses show
that same worker moving from the `thiserror` macro library to ASN.1 macro
libraries while CPU totals barely change. This establishes library-load
progress, without establishing a lint verdict or a duration bound. The scoped
backtraces and descriptor metadata remain in custody; no security setting or
volume change was made.

The tracked validation_load_probe.py diagnostic loads the same existing macro
library in the sandbox and native contexts without calling a macro entry point.
Both direct ctypes loads consume 0. Both isolated compiler-discovery children
reach their declared 30-second bound and are terminated/reaped with -15. The
script maps that branch to 124; its top-level tool exit receipts were not
retained, so qualification binds the durable child observations alone. Those
observations are censored, not compiler verdicts or
comparative performance measurements. This single warmed pair does not support
a simple sandbox-wide delay. Syntax and three actual CLI path refusals pass
without creating a receipt directory. Separate receipts bind producer/library
hashes. The untouched required strict run subsequently consumes 0; Cargo
reports 124m19s. No required compiler job was cancelled.

The native effects command later has four active targets: its test plus the
site, server and reconciler binaries. The initially sampled compiler has already
exited, so its identity guard refuses before launching a debugger. The current
effects compiler is verified against its actual parent and crate arguments;
its batch backtrace consumes 0, again in dyld `__fcntl`/`Loader::mapSegments`
with `FileValidationInfo`, and explicit detach succeeds. This diagnoses the
native loader wait, without establishing a test verdict. Scoped identities and
the full capture remain in custody.

Review found the diagnostic producer assumed its untracked receipt root already
existed. A same-volume fresh-root control reproduces FileNotFoundError before
the intended bounded-size refusal. The producer now safely creates/checks that
root: the same input records library_refused with exit 2, linked storage refuses
2 without writing its destination, and syntax/three no-write CLI path controls
pass. A real load smoke of this current source consumes exit 0 with both handles
and unchanged input hash; it is separate from the Rust gates and provides no
timing comparison. The original source and all earlier probe
observations retain their own hashes in custody.

A read-only fallback preflight consulted the published guest/operator records
`docs/decisions/2026-10-03_the-guest-profile-is-a-conditional-operator-choice.md`
and `docs/decisions/2026-10-03_a-runtime-profile-pins-assets-without-authorizing-launch.md`.
Their qualification covers the fixed Codex/Alpine harness and its bounded
private image, not a Rust/PostgreSQL development verifier. The current public
PROFILE_ID/ASSETS declarations in `scripts/harness_guest_assets.py` and exact
profile admission in `scripts/harness_runtime_profile.py` retain that candidate.
A dedicated Linux
build image is an optional infrastructure direction requiring separate
toolchain, storage and execution qualification; this slice does not reinterpret
the protected harness profile or claim such a verifier exists. The existing
native gate subsequently completes unchanged. This preflight starts no VM or provider.

## Reproduce the repaired checks

```bash
python3 -B scripts/project_env.py cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib --locked
RB_DEMO=0 bash scripts/run_pg_tests.sh administrative_effects node_enrollment node_channel node_replacement retirement authority authority_transaction command_api command_ordering mcp_write
python3 -B scripts/project_env.py cargo fmt --all -- --check
```

Re-derivation uses the actual baseline summary, independent named population
and bounded readbacks. Falsification is the two desired-order failures against
unchanged production. The named original, authored source recipe and ordinary controls
provide durable producers. R0750's quarantine repair is qualified. Plain
replay, possible-duplicate replay, prune and adjudication retain their separate
owners under .20.6.4; no result for those verbs is claimed here.
