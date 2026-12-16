# Annex A — Building and verifying ReasonBraid

## In short

How this repository builds, tests and checks itself: the commands a contributor
runs, the database and browser test runtimes, the checks before a push, and how
test artifacts are kept and cleaned. Nothing here is needed to use or run
ReasonBraid; it is for someone changing it. The operator's view is
[deployment](deployment.md).

## Repository-local development and verification

The complete clean local checkpoint on131d9f6f passes all8 unchanged commands:
Rust1961passed/0failed/113ignored, Python1201/OK, PostgreSQL864passed/0failed/
0ignored and all34 demo checks PASS. Original receipts/full logs/native cleanup
are consumed. The quiet hour is released10:34:08Z November8.

Normal publication521c9c30 contains the reviewed Markdown-only result delta and
complete linked-artifact refresh. Its actual GitHub workflows are qualified:
Rust42472615637, doctrines42472615619 and supply-chain42472615641/attempt2 all
complete successfully. Linux has1952 Rust tests passing/14ignored, Python1201/OK
with7skips (including the original repaired bridge control passing), PG864/0/0
and all34 demo checks PASS. Python fixture clusters are excluded from the full
PG bank's60 native summaries. The original8695f5b8 Linux fixture failure is
resolved; no local-only result substitutes for this actual remote evidence.

The first pinned scanner download returns HTTP503 before scanning. Original
failed log/artifact stays retained; one same-source failed-job rerun executes
cargo-deny0.20.2 and passes advisories/bans/licenses/sources. Original Gitleaks
8.30.1 success is retained. Artifacts are matched to actual attempts/receipts.
No source, pin, integrity or scan-policy exception makes the gate green.

All four uploaded Rust artifact ZIPs pass CRC: complete linked book/API with
2824entries and hidden api/.lock; required browser receipt with all children
reaped0/payload retired; four mailbox native0/qualified results; and required
restore/server/node rehearsals all0/heldtrue/worktree cleanup0, bound from
previous8695f5b8 to521c9c30. These rehearse actual Linux public drivers, not a
macOS-hosted public rehearsal or live node enrollment. Actual checkout5/upload6
and paginated annotations show no Node20 deprecation. Mandatory doctrines pass;
the explicitly nonblocking external-check step reports dated records and an
unavailable MCP registry trigger. That is no freshness/split verdict. The later local16.10.1 correction requires
selected SDK/server inputs and reports only a revalidation candidate;35 focused
controls pass, with full/remote deferred16.10.2 before next source publication.

Later local scanner receipt correction54cfe453 has actual-child RED/GREEN,
13 focused controls and normal hooks passing. Its changed source has full/
remote verification deferred16.9.2 before the next source push, after coherent
implementation; it does not inherit521c9c30 qualification. Normal approximately
300-commit push cadence resumes after this green remote acceptance.

Four historical unknown causes retain P1 affected-runtime production gates.
No activation, release, hostile-tree guarantee or zero-defect claim follows.
The existing search-index size warning stays P2 owner38.6 without an inferred
search failure/latency. Current resume action is in MEMORY.md.

The hosted workflows use checkout v5 and upload-artifact v6 on Node24, requiring
Actions runner2.327.1+. Their version update preserves all existing workflow
commands, permissions, credential settings and artifact inputs in a parsed
contract check. Actual521c9c30 checkout/upload steps and complete artifacts
pass on runner2.338.2, and paginated annotations contain no Node20 deprecation.
Later workflow changes still require their own actual remote qualification.

Development now requires CPython 3.11+ on macOS or Linux, its matching development
headers, an installed C compiler, Git with complete local history, and a toolchain matching
`rust-toolchain.toml`. Makefile build/check/dev/book commands use
`scripts/project_env.py` to derive writable stores from the current repository.
Build output stays in `target/`; Cargo packages, temporary files, XDG data and CLI
state live under ignored `.project-data/`. A symlink or volume escape in those
store paths is refused. Moving the checkout does not require editing saved paths.

### Native ownership for private harness files

The canonical launcher prepares the small native file owner before executing its
child command. Its authored inputs are `scripts/harness_native_owned_fd.c`, the
fixed loader and the build recipe, together with their declared Python inputs.
There is no package download. The installed compiler and matching interpreter
headers are necessary read-only toolchain inputs. For example:

```bash
python3 -B scripts/project_env.py python3 -B scripts/build_native_owned_files.py
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_harness_held_bytes_acquisition.py
```

The first command prints the prepared artifact's repository-relative path. A
valid existing build needs no compiler invocation. Compiled output, build metadata,
compiler logs, temporary files and compiler cache stay ignored below
`target/native-owned-files/<interpreter-ABI-and-machine>/<source-identity>/`.
The recipe uses a private build lock, consumes its original compiler process and
status, and validates source identity again before publishing the output. Only
the authored source and recipe belong in Git. Delete disposable native build
outputs only when no command is using them; the same recipe regenerates them.

The loader accepts only its fixed module and source list. It checks current
source identity, interpreter ABI, output bytes and the closed build record,
including existing same-volume, ownership, link and ACL checks. A missing or
invalid build refuses file acquisition; `HeldBytes` never starts a compiler
inside a producer or Call window. Run the launcher with the interpreter that
will consume the helper. A different ABI requires its own build and matching
headers. Current focused execution is on macOS with CPython 3.14.7; other
supported interpreter/platform combinations still require their own CI results.
These checks assume the trusted host/toolchain and are not hostile-host native
code confinement or reproducible-build qualification.

Internal native ABI2 owns the directories used to validate the helper as well as
the requested regular file. Directory acquisition fixes read-only, directory,
no-follow and close-on-exec flags; successful acquisition enters native custody
before Python publication. The loader initially verifies an actual FileIO-owned
library image and retains it while loading through its read-only `/dev/fd/`
alias. This OS interface is not a writable project store. It then repeats the
complete parent-directory, ACL, file, source, ABI and output checks using native
directory owners before exposing usable file acquisition. Ordinary build/cache
inspection retains full validation too.

Only one source/image is loaded per interpreter, with locked initialization and
an image owner retained until interpreter shutdown. After changing a declared
native input, start a fresh interpreter through the canonical launcher; an
already-running interpreter refuses a changed source identity. The build-record
schema remains version1; changed source identity selects a fresh ignored ABI
output. For focused directory, cold-bootstrap ACL and cache controls, run:

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_native_validation_acquisition.py
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_native_owned_files.py
```

### Source review and command environments

The node build derives its two fixed mailbox source-custody contracts from the
authored reviews in `.doctrine/source_reviews.toml`. No generated JSON input is
needed in a fresh checkout. `build.rs` calls the generator through the canonical
Python launcher and writes only into Cargo's ignored output directory under
`target/`. Actual source bytes, both distinct import closures, complete search
namespace and selector instruments must match their reviewed sources; an
unreviewed change, shallow clone or unavailable historical source refuses the
build. A source archive without Git provenance is insufficient. Build dependency
tracking includes source files, the search namespace, review policy, instruments
and Git metadata (including worktree/common metadata as read-only inputs).
All Rust workflow jobs fetch full history for these builds. This generation
preserves runtime file/hash/namespace guards and grants no runtime permission.

A new authored review must name its new staged owning task record. The Git
reader accepts that documentation only at a canonical top-level task-tree path,
with a separate 8 MiB bound. Source inputs retain their 4 MiB limit, checked
even when the same blob is already cached. Oversized, linked or missing records
still refuse; this distinction grants no runtime or source permission.

On macOS the launcher also prepends the selected toolchain's `lib/` directory
to `DYLD_FALLBACK_LIBRARY_PATH`. This lets its `rust-objcopy` load the same
toolchain's LLVM library during release stripping. Caller search paths remain
in order; when unset, Cargo's documented home/system defaults are retained.
Repeated launcher entry does not duplicate the selected library directory.
Other platforms retain their existing loader environment.

The compiler, LLVM library and existing OS loader search locations are required
read-only dependencies, derived from the installed toolchain and platform at
runtime. The launcher writes no toolchain files or saved checkout-specific paths.
A native cold Cargo/build-script control reproduces the old abort6/loader warning,
then builds without warnings under the repair and preserves executable output.
A separate actual object-strip operation removes the observed Mach-O debug
sections; helper/library hashes stay unchanged. Stripping is enabled, not waived.
The focused launcher bank passes12 tests on macOS; its native Mach-O control is
platform-specific. This is no full workspace, native mailbox or remote CI pass.
Earlier unstripped artifacts and Cargo's retained warning output remain evidence;
the repair does not retroactively recompile or qualify those artifacts.

Each canonical command environment now creates an exclusive empty
`.project-data/python-cache/lookup-*` directory, with private permissions and
same-volume/ownership/link/Git-boundary checks. Its `PYTHONPYCACHEPREFIX` is set
before the child interpreter starts, alongside `PYTHONDONTWRITEBYTECODE=1`.
The normal commit hook enters the enforcer through this same launcher. Existing
adjacent caches are retained and never adopted or deleted by this mechanism.

This repairs a demonstrated verifier input mismatch: `-B` alone can report a
cached passing unittest even when the current same-sized/restored-mtime source
fails. The actual canonical invocation now executes that source and reports the
expected immediate failure. A current passing-test control and native hook
stale-helper control pass too. For example:

```bash
python3 -B scripts/project_env.py python3 -B scripts/run_python_tests.py discover -s scripts/tests -p test_run_python_tests.py -v
```

Control receipts now include the actual interpreter cache prefix, write setting
and loader flags as well as source, environment and runtime identity. Fresh
lookup names change the identity between command environments; no cross-prefix
reuse or speedup is claimed. Thirty-two focused environment, receipt, runner
and CI child-environment controls pass. Python `-I` ignores environment prefixes;
fixed production worker commands use their own explicit `-X pycache_prefix`.
CI's entrypoint now selects a separate exclusive
`.project-data/python-bootstrap-*` lookup using installed stdlib only, before
importing project helpers. Importing the shared allocator first would already
allow its own old cache to load. The bootstrap refuses linked/unsafe/nested-Git
parents before project imports or command dispatch. Eleven CI and ten project
environment controls pass, preserving installer failure/timeout/signal cleanup.
These focused changes inherit no complete checkpoint or remote result and
attribute no historical failure.

Bytecode controls explicitly seed the adjacent `__pycache__` location. The
compiler otherwise follows its own parent's prefix, which weakened the first
after-repair fixture. The corrected native control first reproduces old helper
import, then passes with initial CI bootstrap; the canonical runner still
detects current failing source with the adjacent old cache present. Earlier
captures remain retained with their narrower placement limit.

Cargo's final artifacts and intermediates use separate repository-local roots:

| Output | Location |
| --- | --- |
| Development binaries | `target/debug/` |
| Release binaries | `target/release/` |
| Compiler intermediates | `target/cargo-build/` |
| Preserved legacy compiler pool | `target/debug/deps/` |

The launcher sets `CARGO_TARGET_DIR` and `CARGO_BUILD_BUILD_DIR` through the same
volume/link guards. This uses Cargo's public build-directory configuration;
see the [configuration contract](https://doc.rust-lang.org/cargo/reference/config.html#buildbuild-dir).
The retained legacy pool has about 3.16 million object entries. A November 5
compiler stack sample locates dependency-search directory enumeration there;
the new root keeps current compilation separate while preserving old artifacts.
The native Cargo control builds/runs a final binary and locates its test
executable in the intermediate root. On the clean November 5 c1d46220 run,
workspace binaries build in 136.4 s; strict lint and Rust tests finish in 612.1 s.
That run later stops in PostgreSQL at four stale node-work test expectations,
so these measured stages do not establish a complete checkpoint pass.

The subsequent clean d6057598 checkpoint stops in Rust tests on a broker launch
EOF. An unmodified concurrent repetition reproduces it. Diagnostic capture
identifies an unrelated read-only macOS system trust-settings file inherited
without close-on-exec; the fixed startup inventory refuses that handle. The
R1216 launch repair now marks only the forked child's extra descriptors
close-on-exec, leaving parent flags/bytes and fixed Python refusal intact.
R1217 passes selected original native exclusion and positive VM/source/TLS
controls. Diagnostic interpreter substitution does not qualify production.
Reproduction and exact limits:
`docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/README.md`.

The next clean d21eccd0 run passes strict lint, Rust (1,952 passed,0 failed,112 ignored)
and all1,158 Python controls. It stops in the live database bank at the stale
enrollment-version fixture, after node_work passes29/0/0. R1218 repairs that
fixture to current7/8 and passes all26 focused live enrollment cases. No demo
or later gate ran in that checkpoint; a new complete clean run remains due.

Clean0ffa85dd next passes Rust/Python and both repaired database targets, then
stops at a lineage schema fixture in messages (31 passed,1 failed). Public reply
publication already stores known lineage; the fixture's second insert collides
before its intended foreign-key check. R1219 isolates those structural sources
before parent lineage and passes all32 focused messages cases. No production
constraint or inheritance changes; complete checkpoint qualification remains due.

The clean d2074a87 attempt passes Rust (1,952/0/112) but stops in Python with one
five-second malformed-flags child timeout among1,158 tests. No database or later
gates run. Direct child and selected-module repetitions pass, leaving the cause
unresolved. A controlled native sample/timeout/reap diagnostic passes. The later
full discovery diagnostic passes all1,158 tests;200 exact malformed-flags children
also return the required refusal without a stall. These negative observations
leave the original cause unknown. The original build/Rust prefix followed by
the observed Python bank also passes on clean 19002366, without a stalled child.
The P1 repair is now blocked on an attributable recurrence; its sampler and
ownership remain committed. A passing diagnostic cannot establish a causal fix
or qualify a push. Reproduction and exact limits:
`docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/README.md`.

The director's November5 full-PNT startup resumes the committed pause. The
prior UI-runtime cleanup and successful handoff census remain historical session
cleanup, with no complete-checkpoint or publication claim. Current diagnostic
ownership and its next action are in `MEMORY.md`.

The November6 director-granted clean checkpoint on65419997 passes the workspace
build and strict lint, then stops in Rust tests on two stale fixture cursors.
Cached-decision replay and frozen host-budget setup both refresh authorization
under cursor1; the causal journal correctly refuses that conflicting delivery.
The actual server administrative replay advances the cursor. Repair3.8 owns
fixture alignment, while all three original intermittent causes stay open.
The fixture repair now passes both directly affected targets, preserving their
cached-decision and frozen-budget assertions. Production admission gates are
unchanged, and the complete checkpoint is still pending.
No Python, database or later checkpoint stage runs. Actual receipts and a tracked
consumer are in the checkpoint artifact README above; the native guard and
post-run process census confirm cleanup without a memory interruption.

The director then grants complete clean checkpoint/repair cycles until a pass.
The first renewed run on a44e21ee is interrupted by the memory trend guard during
browser setup. Build has a completed receipt;02 does not. No Rust test results
are captured and no later stage starts. The partial browser receipt records a
started download without a terminal status; it stays evidence with the raw logs.
Native census finds no owned job, while subsequent host memory still rises.
The director will arrange a later quiet window and explicitly say when to
proceed. Preserve the existing grant, wait for that go-ahead, then verify stable
headroom before restarting; no checkpoint or tests run during this hold.

The13:55UTC try-now confirmation reopens the quiet window with verified
headroom. Clean c092ae23 then passes the Rust and Python stages and stops in
live node_work at its largest-result control. The oversized request reports
BrokenPipe before the client observes HTTP413. The positive fixture also uses
an obsolete field, so its transport acknowledgment does not prove domain
acceptance. Repair3.9 now proves the complete stored maximum-output contribution
and independently observes small422/oversized413; node_work29/0/0 passes.
The supervisor's production output/body limits stay fixed. The full checkpoint
still needs another complete clean run. Native cleanup is confirmed and the quiet window released
after the stop. The existing grant covers focused repair and a new complete
clean cycle; all three original intermittent causes remain separately open.

The next complete clean run on2647bb38 passes Rust (1,961/0/113) and all1,177
Python tests. It stops before PG/demo when the official pinned-browser download
exhausts three DNS/connect timeout attempts. No test-command child starts in04.
All download children are reaped and native cleanup is confirmed. Readiness3.10
checks the existing acquisition interface before another authorized full run;
production, browser pins, timeouts and retry limits remain unchanged.
The readiness probe passes first-attempt acquisition, checksum/layout and exact
version verification; all children are reaped and its payload retired. This is
current access evidence only. A new complete clean run remains pending under
3.6.3.5 after fresh headroom, with all historical causal limits preserved.

That complete clean cycle on425b540b passes Rust, Python and23 PG targets,
including node_work29/0/0. It stops in profiles186/2/0: the origin-bound fold
fixture uses an obsolete report field, and a hidden-close fixture expects403
where the published non-disclosure contract yields404. Repair3.11 owns focused
contract alignment. That repair now passes all188 live profiles controls;
production is unchanged, the earlier stopped cluster retained, and native
cleanup passes. Next complete clean cycle3.6.3.6 remains required; no demo,
later PG or05–08 result is implied by the focused check.

The next complete clean97db26ce run passes Rust and stops03 with one Python
error among1,177 tests. The partial-output control's intentional write error is
joined by an owned-group signal-confirmation refusal. The full traceback is
retained; native cleanup afterward passes. Diagnosis3.12 must capture the
original signal/census states before repair. No PG or04–08 ran, and this test
does not identify the older untraced runtime error's cause.
Two bounded20-case native observation banks then pass with production and the
original control unchanged. Exact held-zombie census confirms the observed
EPERM cases; no failing cause is reproduced. Stop unchanged repetitions. Child
12.2 repairs the demonstrated loss of signal/errno/census details from a generic
cleanup refusal. Its controlled RED/GREEN and38 directly affected controls pass,
while12.3 retains the original causal repair obligation. The next authorized
complete clean cycle3.6.3.7 still needs fresh headroom and all actual receipts.

That clean6721d792 cycle passes Rust, Python1178 and PG864/0/0. The demo stops04
on three acceptance failures: retired6 duplicate request, its absent duplicate
receipt, and retired5 restart polling. That historical response said supported7–8.
Repair3.13 aligned only manual demo frames/labels with the then-current8, preserving every
acceptance assertion. The focused live node_channel collection62/0/0 and all34
local demo acceptance points now pass. Local env evidence paths are relative.
New3.14 repairs run-id traversal/collision custody with validated single names,
checked directory handles and exclusive private reservation. Nine focused
controls,7 live CLI tests and all demo acceptance pass; native cleanup passes.
Full3.6.3.8 is next after fresh headroom.05–08 remain unrun and all causal/
publication limits stay open.

That complete cleanfead0ded attempt passes Rust and stops03/Python1187/errors1.
The mailbox execution trace retains TERM EPERM before exit visibility and final
KILL's exact held-zombie census. A latched earlier TERM false still forces
refusal. Repair3.15 now requires a fresh exact held-zombie census before PID
release; controlled RED/GREEN,51 affected Python and four native task-worker
controls pass. Only its reviewed helper pin changes;407 premises and negative
controls pass. Complete clean3.6.3.9 is next after commit and fresh headroom.
No PG/04–08 starts in the stopped checkpoint. Native cleanup passes, and all historical causal/publication
limits remain open; the new attributed case is not their retrospective cause.


A subsequent bounded capture stops at its first sandbox bank, with 1,155 tests,
126 failures and 135 errors. The sandbox denies existing localhost, held-descriptor and
Git operations; this does not establish a native product result. Selected
original refusal children pass without a timeout. Small native sampler and
worker controls pass, but the original cause remains unknown. Native host
inspection reports 23 GiB used on 24 GiB, prompting a quiet-window request.

The director then reports most other projects stopped. Stable initial memory
checks show 18 GiB in top's used display, and native capture starts on clean
b3c9a0e3. A later top reading is interpreted as crossing 90%, so the first bank
is stopped via SIGINT after 155.0s. The later measurement repair establishes
that this cache-inclusive reading does not prove an actual RAM-ceiling breach. No later bank starts; all owned children are consumed and the
quiet window is released. A runtime timeout/cancel/reaping control reports ERROR
before interruption, but its traceback has not yet printed. That original test
passes alone, leaving the bank exception unknown. The diagnostic now persists
each failure, error, failed subtest and unexpected success before reporting the
original verdict. Three portable controls prove classification, persistence
before a later interruption, and refusal when receipt writing fails. The native
sampler control still passes. At R1227, the automatic RAM guard passes nine
focused controls using synthetic readings and tiny real child processes. It requires
two safe preflight observations, monitors memory during the bank, stops only
its held owned process group and preserves actual statuses. Its native shadow
input is unsafe, so no bank starts in that check. The next clean native capture
uses this guard and still needs stable headroom; no native bank pass, original
timeout cause or product repair is claimed. Commands and exact evidence remain
in the README above.

Three subsequent guarded native banks on clean c7f2152e each pass all 1,170
tests, with no failures, errors or skips. Both original methods pass in every
run, with no stalled refusal child to sample. Observed memory stays below 86%,
and the final process census reports no project-owned background jobs. These
bounded diagnostic successes leave both original causes unknown. They do not
constitute a causal repair or waive either defect or the publication requirement.

The evidence review confirms that neither original output retains a child
stack or runtime traceback sufficient for causal repair. The director then
authorizes one fresh complete clean checkpoint while keeping both original
defects open. This changes diagnostic order only; it does not waive either
repair or the existing publication requirement. The retry uses one Cargo worker
and one Rust test thread, unchanged checkpoint commands, complete original
receipts and a separate RAM guard. Its original guard reports 83–84% and
95.85% and holds launch. The director challenges that measurement: it counts
reclaimable file cache as used RAM. Those percentages do not establish the
claimed macOS RAM usage or a hard-ceiling breach; the historical correct usage
cannot be reconstructed from those inputs alone.

The repaired guard reads Apple's installed meminfo CSV counters in bytes.
Available memory is free plus cached files plus purgeable anonymous memory;
used memory is installed physical capacity minus that amount. Anonymous inactive
pages, physical compressor storage and reserved memory remain used. Logical
uncompressed size and disk swap are not added to RAM. This conservative metric
is compared with Activity Monitor, but does not claim byte-exact agreement with
its asynchronous display. The normal/warning/critical native pressure state is
checked separately. Missing tools, unknown pressure or invalid counters refuse;
there is no top-only fallback. R1231/R1233 originally require80% for launch,
86% for stopping and90% or critical pressure for urgent stopping; the later
director trend directive and R1235 implementation below supersede those rules.

Thirteen focused controls pass, including a cache-heavy host that the old guard
wrongly blocked and the original stop/reap controls. Fresh repaired readings
are about 43%, with normal pressure; Activity Monitor independently shows
10.29 GB of 24 GB, about 42.9%. The premature quiet-window request is withdrawn.

The subsequent complete clean attempt on 965589a9 passes build in 1.0s, then
stops during Rust tests after 405.2s when the corrected guard reaches 86.4%.
Formatting, strict lint and test compilation complete; the Rust collection is
interrupted, and steps 03–08 do not run. The native process census confirms no
project-owned jobs remain. A fresh corrected post-stop reading is 89.85%, so
another complete attempt required quiet context and fresh stable readings at
or below 80% with normal pressure. The director subsequently authorizes retry. All actual command logs/statuses
are retained. This is incomplete CI; neither original test cause nor publication
requirements are discharged. The artifact README above records exact evidence.

The next attempt, on clean 457d5c09, stops at 82.1166% solely because of one
raw kernel warning value of 2. Build passes; Rust testing is interrupted and
steps 03–08 do not run. The director observes no visible pressure and identifies
macOS 27. Installed tools confirm macOS 27.0.1, build 26A434. RAM usage and
pressure are separate observations: a warning sample does not establish its
duration or Activity Monitor's graph. Apple's published kernel source maps this
query to dispatch levels, but it is a masked implementation query rather than
a versioned Activity Monitor API; that source is not proof of this exact OS
build's internals. The current UI tool cannot supply a fresh visual observation.

R1233 corrects the extra warning-only abort: at that revision a warning at82%
stays in the evidence while serial work continues;86% stops,90% or critical
pressure stops urgently, and normal pressure/two<=80% readings gate launch.
The later R1235 trend rule replaces these earlier thresholds. The original
rule fails the controlled warning case; all fourteen focused controls pass
after repair, including numeric limits, critical stops and child cleanup.
Five fresh native samples report normal pressure and 63.7–69.0% use. These
changing samples do not reconstruct the earlier Activity Monitor graph. All
stopped-attempt waits are consumed; the authorized full clean retry follows
the repair commit and fresh preflight. Both original P1 causes stay open.

The director authorizes immediate start, and the complete clean72f7eed0 attempt
passes build (1.1s), then finishes make check with two failing Rust targets
(rc2/591.5s). Identity publication recovery times out at identity.rs:696;
replayed dead-letter delivery records three attempts where four are expected
at worker_dead_letter.rs:253. Both causes remain unknown and are owned as P1
repairs before another full checkpoint. Steps03–08 do not run. The guard does
not interrupt: all583 pressure samples are normal, maximum usage85.4273% and
final82.9835%. These observations do not attribute either failure to RAM.
All native waits and children are consumed, with census handoff: OK.

During that run the director supersedes the earlier RAM policy: observe the
trend and intervene when use crosses90% and keeps increasing; a single spike
is not a situation. Source stays unchanged during the live checkpoint, so this
trend rule is the next implementation task, not a feature of that run's guard.
Repair owners are PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.3–3.5, followed
by complete clean verification3.6. The two original P1 causes remain open.

R1235 implements the current RAM policy. Three consecutive observations must
all be strictly above90%, each higher than the previous one, before launch is
refused or running work is stopped. The guard uses three preflight samples and
a rolling three-sample window during execution, nominally one second apart.
For example,91%,92%,93% triggers intervention;95%,94%,94% or92%,92%,92% does not.
A lone spike and pressure flags alone are retained without stopping or holding
launch. The previous80% start/86% stop/critical-flag stop no longer apply.
Usage still excludes reclaimable cache; pressure remains separate evidence.

The receipt names policy above90_three_increasing_v1 and the sampling interval.
A qualifying rise first requests cooperative SIGINT shutdown through trusted
wrappers, using the existing bounded0.5s path, then performs the original
held-PID TERM/KILL/reaping. This gives wrappers an opportunity to forward stop
to their commands in separate sessions. Non-cooperation still forces cleanup;
an interrupt error is retained. The receipt's cooperative_stop_attempted field
means an attempt, not proof that every descendant has ended. Native handoff
census remains mandatory. A RAM-stopped run remains stopped even if its root
cooperates and exits0. Missing/invalid
observations, user interruption and uncertain cleanup still fail without a
false success; sampled monitoring does not promise an instantaneous RAM cap.
Sixteen focused controls pass after the former rule fails five non-rising
subcases. A tiny native child also completes with actual readings81.7–85.3%
and raw warning2, demonstrating that these observations alone cause no hold.
No host stress allocation or pressure simulation is used. Identity/replay
repairs3.4/3.5 and full clean verification3.6 remain due.

R1236 attributes the identity Timeout to test output framing: the one-thread
libtest prefix precedes IDENTITY_BOUNDARY_READY, so the parent never receives
an exact marker line. A verified copy of the retained fixture and original
public child helper reproduce that raw output; the source evidence remains
unchanged. A leading newline isolates the marker while preserving exact-line
matching. The focused one-thread test now passes all six publication kill/
restart boundaries in0.68s. Replay redispatch and the two original P1 causes
remain open, and complete clean verification is still due. Evidence:
`target/identity-repair_2026-11-05/readiness-r4ic4gte/`.

R1237 makes the replay/terminal test fixtures consistent with their configured
clock and adds an explicit positive30-second simulated offset. A targeted old-
model control fails with attempts3 versus4; the corrected three-test collection
passes. This is focused fixture qualification, not a fix of the original replay
failure: the same-host UTC stub's measured4ms offset can itself move the retry
cutoff across old attempts. The earlier fixture-only diagnosis is withdrawn.
Independent estimate-error reproduction and retry-window repair remain P1 under
PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.2; parent3.5 and full clean3.6
remain open. Raw controls and immutable original-database review:
`target/replay-repair_2026-11-05/clock-domain-u3msffm_/`.

R1238 independently confirms both directions with valid same-clock histories:
a+4ms estimate blocks a new replay, while a later-4ms estimate permits a fourth
attempt under the unchanged admission. The same histories pass with symmetric
zero-offset samples. These fake-adapter controls establish retry counting;
paid provider spending is not measured. Their applicable regression patch is
archived for Worker integration, and runtime source is restored exactly.

The selected repair records ordered admission observations and retires only
prior completed pre-dispatch refusals in the same journal transaction. Original
history stays intact; stale/duplicate delivery and clock changes cannot renew
the retry bound. Clock correction remains for TTL/reservation checks. Schema16/
API2.2 and Worker2.3 are now implemented. Six focused journal controls and six
Worker controls pass, including both independent regressions and handshake/poll
legacy bootstrap. The original retry defect has a focused causal fix; full clean
verification remains3.6. No paid-spend or broader qualification is inferred.
The full contract and legacy/atomicity rules are in
`docs/decisions/2026-11-06_retry-window-uses-admission-receipts.md`.
Full clean3.6 and the original Python causes remain open. Required scoped
Worker review also exposes one untraced native task success failure with
unverified completion and no top-level cause. Later exact original success
passes, but that does not explain the failure. Immediate diagnosis3.7 now
precedes full3.6; no RAM cause or broader qualification is inferred. The subsequent
bounded20-case exact native bank on clean b2e41e8a passes every case without
reproducing the failure. Source/revision/clean tree stay unchanged and native
census reports handoff: OK. This leaves cause7.2.2 blocked on attributable
recurrence; no complete checkpoint or publication permission follows.



R2 extraction and R3 browsing keep `R2_WORKER_BIN`/`R3_WORKER_BIN` overrides.
With launcher-provided Cargo roots, their common path helper maps a test
executable's profile and optional target triple from the intermediate root to
its final artifact root. For example, `target/cargo-build/debug/deps/<test>`
selects workers in `target/debug/`. The published `rb-server` keeps adjacent
workers, including when installed in a directory named `deps`; the `.exe`
spelling has the same path rule. Legacy test lookup without both Cargo roots
keeps its existing parent-directory fallback. Seven native locality/Cargo
controls and nine pure path controls pass. The clean c1d46220 workspace run
also compiles the server and passes its active library tests. Complete PG and
full-checkpoint qualification remains pending under PEER-COLLAB.4.4.13.4.2.2.2.

To resume repository work, read `MEMORY.md` and follow the named task-tree's
frontier. `docs/TASK_TREE.md` indexes the owners; `docs/tasks/PROGRAM.md` maps the
frozen roadmap. Current qualification and remaining limits are in `LIVE_STATUS.md`.

Inspect the selected paths or run a focused command:

```bash
python3 -B scripts/project_env.py --print
python3 -B scripts/project_env.py cargo test --locked --offline -p reasonbraid-core
make book
```

To initialize a local Cargo cache from a complete existing cache:

```bash
python3 -B scripts/project_env.py --seed-cargo-cache "$HOME/.cargo"
```

That explicit source is read-only. Locked archives are hash-checked before use;
credentials and global Cargo configuration are not copied. Shared source data is
retained. If the source is incomplete, use the launcher with `cargo fetch --locked`
when network access is available. Installed compiler, Python, database and mdBook
binaries remain documented read-only toolchain inputs.

Invoke direct diagnostic scripts through the launcher too. The PostgreSQL
runner enters it automatically; see the focused verification commands below.
The launcher controls default stores; explicit output paths and worker-specific
storage remain subject to the same-volume policy. It is not a filesystem sandbox.
Details and verification: `docs/decisions/2026-09-09_repository-local-command-environment.md`.

## Recording a contributor change

Create or select the owning task leaf before editing. Complete a coherent unit
with meaningful usage and a small relevant check, then put behavior, actual
command/results, limitations and acceptance evidence once in that leaf. Advance
the frontier and overwrite the resume pointer. Generate the book's review view:

```bash
python3 -B scripts/project_env.py python3 -B scripts/build_book_pages.py
```

This generates recent changes as well as the contents and index as ignored local
views. Commit their authored task records, chapters and generators. The commit
hook and CI regenerate the views before checking them; `make book`, `cargo xtask
book` and `cargo xtask docs` prepare them before rendering a cold checkout.
The local Knowledge Map is likewise regenerated from staged sources.

`make schemas` exports current and historical JSON contracts and the operation
catalogue from authored sources, serially with locked dependencies. A checkout
needs no exported JSON to compile those writers. The outputs live under ignored
`crates/reasonbraid-core/schema/` and `crates/reasonbraid-server/schema/`; the
[protocol guide](protocol.md#where-the-schemas-are) lists individual recipes.
The cold recipe recreates all 79 files exactly. Rust CI now exports these paths
as `reasonbraid-schemas` after its checks, but actual Linux execution and upload
remain pending. Run this export on the same clean revision as the full pre-push
checkpoint and consume the actual remote artifact afterward.

The director's source-only policy, `GENERATED_ARTIFACTS.md`, prohibits tracking
outputs, including forced additions. The normal hook and CI check the complete
index through the universal gate with
`python3 -B .githooks/check_generated_artifacts.py`. Scaffold updates carry the
policy and checker; generic projects without a book generator still run their
gates. Edits to the hook helper select its Python controls. Initial schema,
proof/source-snapshot and history migration is still owned by
`GENERATED-ARTIFACTS.2`–`GENERATED-ARTIFACTS.4`; publication remains held, and this
view migration does not establish complete artifact remediation. Historical
output that cannot be replayed will be disclosed rather than reconstructed as
new evidence.

All historical patch families now retain authored source/recipes and have no
tracked patch or diff. All ten reviewed expected-result catalogs are now
untracked/ignored after checked producer/consumer migration and permanent-
absence checks. Those files mixed authored outcome rules with derived name
catalogs, summaries and raw-log fingerprints. Preserve the rules and original
assertions; regenerate the catalogs. For example, the two original possible-duplicate replay race cases
still require failure, while their complete 77-name registry is derived.
Calling that registry an input does not make its membership authored.

The ten reviewed files all contain derived populations. Source probes reproduce
membership and outcome values for seven flat maps; their explicit negative
rules cover seven original failure cases. The eleven-suite adjacent plan and
library map also have authenticated prior inputs available locally. These are
source/input checks, with no new native run or full historical requalification.
The actual writers/readers now use checked target custody; historical banks
stay immutable. Their delivery records, retained oracle judgments and replay
limits are in
`docs/decisions/2026-11-19_expected-result-oracles-and-derived-populations.md`.
This classification does not complete artifact/history remediation or authorize
publication.

The remaining-format census distinguishes authored decisions from generated
baselines. Keep the per-row advertised-policy, book-surface and tenant-data
verdicts, operator/release mappings and dated manual roadmap review. Their
reasons and evidence are authored inputs; a census cannot regenerate those
judgments. Deterministic adapter/core fixtures, benchmark ground truth/prompts,
locked dependency declarations and the static API landing/ownership tag are
also source inputs. A filename, digest or test-input role alone does not decide
whether a file is generated.

The checkpoint command snapshot is now removed/ignored. Its configured-command
controls and retained R0760 verifier share checked named-source reconstruction:
the full unit-plus-leaf selector and source fingerprint bind all eight literal
commands, parsed without running historical Python. Missing, ambiguous or
unsupported source refuses; full Git history is required, matching Python CI.
Original command/discovery and current browser/reference/runner checks remain.
The verifier keeps its old source/test/book/existing-result prerequisites; these
focused controls qualify no new full checkpoint or historical replay.
The added helper also has a scoped static mailbox namespace review; both source
closures and all review instruments remain unchanged. Both actual source guards
pass; this grants no native or runtime qualification.

Both registry read/write baseline TSVs are now removed/ignored. Their default
drift gates reconstruct 31 read rows from R1486 with the reviewed R1487 and
R2071 overlays, and 44 write rows from R1119. They use complete authenticated
Rust and SQL membership and bytes plus six pinned current detector sources.
Each check compares changes against those fixed inputs. Historical Python,
TSV blobs and worktree data are not reconstruction inputs. Missing, ambiguous, shallow or changed
source refuses. Added, removed and same-count changed rows still refuse.
The shared-write default also refuses unavailable baseline input; explicit
programmatic comparison controls remain available and are labelled as such.

```bash
python3 -B scripts/project_env.py python3 -B scripts/census_registry_read_reach.py --check
python3 -B scripts/project_env.py python3 -B scripts/census_shared_registry_writes.py --check
python3 -B scripts/project_env.py python3 -B scripts/registry_baseline_source.py read
python3 -B scripts/project_env.py python3 -B scripts/registry_baseline_source.py write
```

The last two commands emit derived rows to stdout; save outputs only under
ignored `target/`. Both actual default gates pass with TSVs permanently absent,
and15 source/gate controls plus36 existing recruitment-census controls pass.
All original authored comments and judgments remain canonical prose in
`docs/registry_baseline_adjudications.md`. Earlier dated counts describe their
original revisions; only the two current fixed epochs are reconstructed here.
Neither lexical measurements nor these controls grant runtime authority or
qualify Rust/PG behavior. Historical source retrieval and history remediation
remain required before publication.

The earlier registry judgments have available authored source epochs: R0272
(`SIGNOFF-REPAIR.7.1.1.1`) for 30/17, R0273 (`.7.1.2.1`) for 29/16, R0274
(`.7.1.2.2`) for 27/14, R0278 (`.6.1.5.2`) for 18/6 and R0284
(`.7.1.2.2.3`) for 17/0. The latter is the original recording of the wider
three-record residue definition. These pairs describe tables and residue,
rather than the route counts produced by other census statements.

Source-only inspection resolves each full unit/leaf subject and reads its own
Rust/SQL population, four historical detector files and R0284's three authored
adjudication records. It executes no historical Python and reads no old TSV or
JSON catalog. Those inputs must survive history repair. Their availability
does not replay the old rows or certify the recorded counts; exact historical
measurement replay remains pending restoration and verification. The current
two baseline profiles still use their six reviewed current detectors.

The source population foundation is now implemented. For example:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/expected_registry_sources.py adjudication-repaired target/FRESH-expected/adjudication.json
```

Seven reviewed profiles cover plain/duplicate/prune/adjudication repaired
populations and duplicate/prune/window originals. Every profile reproduces its
complete old JSON byte-for-byte; together they contain 514 names and seven
explicit original failure judgments. They require no stored catalog or native
input. All seven actual commands pass with the old files absent together.

The fresh target data and paired `adjudication.receipt.json` identify complete
named source inputs, overlays and thirteen unchanged producers. Matching stdout
records `native_qualification: false`. Readback recomputes source/rules and
checks both data and paired receipt bytes. Existing paths, changed sources,
provenance, files or links refuse; failure stays unqualified even after writing
data. The source grammar follows reviewed external modules and refuses
unsupported forms. It compiles or runs no Rust tests. Actual writer/consumer
migration and catalog untracking remain the next owned work.

Correct any
existing book claim made false by the code in the same commit. Extended examples
may follow under a named documentation leaf; the generated view shows that debt
until it is resolved. Qualification remains in the authoritative status and
qualification records. Routine slices need no duplicate entry in the changelog,
developer notes, live-status history or a new decision file.

Commit the completed leaf with normal hooks, clear the commit brief, and continue
to the next coherent unit. Full local CI still runs before push; its results and
the remote run must be consumed. Documentation debt must be closed at that point:

```bash
python3 -B scripts/project_env.py python3 -B scripts/build_change_views.py --complete
```

The normal hook uses `scripts/check_doctrines.sh --fast`. Actual invariant and
staged-safety checks still run; unchanged checker self-tests and secret history
run at the full checkpoint. Instrument/shared/unknown scripts, hooks and doctrine
seams trigger the whole checker-control bank. Known product-harness edits may
defer that unchanged bank only while its sources name no harness module/prefix
and no harness module offers an instrument self-test. Their affected Python
controls still run fresh. Any instrument dependency restores the full fallback
for every harness edit. The driver
prints its mode, deferred work and seconds per check group. Default mode and
`make gate` remain full, including prose completion before qualification or push.

The workflow control executes the complete top-level gitleaks `if`/`fi` block
with an owned scanner stub. It checks that fast mode scans staged changes, full
mode also scans history, and a staged finding fails. The control selects the
executable block without depending on the following gate's explanatory comment.
This tests scheduling and refusal behavior; the real history scan remains a
separate required checkpoint stage.

The control selector preserves complete script basenames with embedded dots.
For example, changing `scripts/check_doctrines.project.sh` selects both its
workflow and failure-custody controls; a file named `project.sh` does not stand
in for that name. Shell, Python and native C filenames share this rule. R1200
repairs the earlier suffix-only selection that let the stale delimiter reach
the full Python collection. Actual module selection and focused controls pass;
the complete clean publication checkpoint remains required.

Run a focused Python control once with the evidence-aware entry point:

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_change_views.py
```

The focused entrypoint, complete checkpoint and remote Python job use
`scripts/run_python_tests.py`. It accepts the standard unittest arguments:

```bash
python3 -B scripts/project_env.py python3 -B scripts/run_python_tests.py discover -s scripts/tests -p test_run_python_tests.py -v
```

Unexpected errors, failures, failed subtests and unexpected successes print
immediately with their original test identity and unittest-formatted traceback.
The runner flushes pipes and fsyncs regular log files before starting the next
test. If a later test interrupts the collection, completed errors remain in
that log. Final summaries, expected failures, skips and exit verdicts retain
unittest's behavior; a failed diagnostic write or sync propagates. Exact-input
control receipts include the runner's source. These diagnostics neither retry
failed work nor identify the causes of previously discarded errors.

Reviewed deterministic banks can reuse a successful receipt in the same work
unit only when project inputs, command, HEAD, environment and runtime still
match. Inputs are checked before/after execution and against the staged blobs
at reuse. The initial scope is change-view and task-acceptance controls; unknown,
native, VM and network controls run fresh. `--fresh` disables reuse. The complete
Python checkpoint also runs afresh. Check timing output before assuming reuse
helps a particular bank; no throughput multiplier is implied by this mechanism.

The migration checker keeps SQLite trigger bodies together through their final
`END`, including inner statements and `CASE ... END`. A reviewed `expand-safe`
reason belongs to that whole statement, and never to the next one. Destructive
operations inside an unwaived trigger remain visible to the contraction guard.
The committed budget-closure migration is also checked against native SQLite
statement boundaries; its SQL is unchanged by this tooling correction.

### Task acceptance and author evidence

For a staged code change that closes task leaves, `TASK-ACCEPTANCE` checks the
deepest newly closed leaf, including its own and attached sections. Its
structural checks differ from the evidence an author must supply:

| Requirement | Mechanical check | Author obligation |
| --- | --- | --- |
| Required questions | Configured question families lead eligible bullets; plain bullets and ticked boxes count, unticked boxes do not. | Tick the required acceptance checkboxes and answer each with actual evidence. |
| Tool output | A recognized tool signature occurs within that leaf's sections. | Put each command and its real result inside its own checkbox bullet; consume the actual output and exit status. |
| Path-specific evidence | When a staged path asks for a conditional evidence family, a ticked box cites a matching command. | Run the meaningful focused check required for the change and record its scope and limits. |

The core signature check has leaf scope; it does not attribute a signature to
each question or establish that a command ran or its result is true. A synthetic
checker fixture can therefore pass with a signature in a note within its own
leaf, while the same signature in another leaf is refused. Such fixture markers
are checker inputs, never implementation evidence. The stronger per-checkbox
author obligation remains in `docs/tasks/TEMPLATE.md` and
`DOCTRINE_ENFORCEMENT.md`. Conditional evidence and normal commit checks retain
their existing policy; full local CI still precedes a push.

For Rust paths, the project signature recognizes `test`, `check`, `clippy`, `fmt`
and `build`, including an optional Cargo toolchain and known global flags before
the subcommand. For example, this invocation can be cited directly in the owning
leaf's ticked focused-check bullet:

```bash
python3 -B scripts/project_env.py cargo --config profile.release.package.reasonbraid-node.codegen-units=2 test --release --locked -j1 -p reasonbraid-node --lib SELECTED_TEST
```

Replace `SELECTED_TEST` with the meaningful test for the change and record the
actual result. The signature accepts separate or equals-form configuration
values, ordinary quoted values, repeated configuration overrides, verbosity,
color, lock/offline flags and the `-C`/`-Z` global forms. Recognizing a nightly flag
citation does not make it usable on a stable toolchain. Unknown option names,
unrelated Cargo subcommands, incidental notes and unticked or other-leaf
citations cannot supply this conditional evidence. This is a bounded citation
signature, not a shell parser or validation of Cargo option values; authors still
consume the actual command and result.

## Cargo xtask

Contributor automation is moving gradually into the repository's small Rust
`xtask` binary. It is built from this checkout; there is no separate plugin to
install. Run it through the environment launcher so Cargo's own compilation,
package store and temporary files also stay on the repository volume:

```bash
python3 -B scripts/project_env.py cargo xtask help
python3 -B scripts/project_env.py cargo xtask api
python3 -B scripts/project_env.py cargo xtask book
python3 -B scripts/project_env.py cargo xtask check
python3 -B scripts/project_env.py cargo xtask test
python3 -B scripts/project_env.py cargo xtask docs
make book
make docs
```

The optional `cargo xtask book` task delegates to `mdbook build docs/book`
through the local environment launcher. It finds the current checkout at
runtime, including from a nested directory; saved build paths are not used.

For standalone narrative rendering, `make book` runs mdBook directly through
the same environment launcher. It does not enter Cargo or acquire Cargo's
build-directory lock. This lets the book render during a Rust build; the Cargo
entry point can wait for that lock before its task starts. Both routes keep
renderer diagnostics visible and return a failure when rendering fails.

The API task builds the Rust library reference. The docs task builds the book
and its complete linked reference together.

`make check` and `make test` delegate to the corresponding xtask commands.
The check command runs formatting and strict lint first. Both commands then
build the workspace binaries and locked tests before entering the pinned
browser runner. Its 5,400-second deadline covers test execution. Each stage
uses the local environment launcher from the checkout root. Direct xtask
invocation stops at the first failure and reports that stage's exit status.
Command-order and failure checks passed with local stand-ins. On `700e67c5a`,
the actual `make check` completed formatting, strict lint, both locked builds
and the pinned browser workspace run. The test runner reported 2,338 passes,
zero failures and 223 ignored tests across 132 target summaries. All 44 CLI
mailbox tests and 373 enabled node library tests passed, including the repaired
guest stdio controls. The 20 browser round-trip and seven console browser tests
also passed. This run used two test threads, one Cargo build worker and an
unset `DATABASE_URL`. The pre-push checkpoint includes separate verification.
Design and qualification: `docs/decisions/2026-10-23_rustdoc-and-xtask-adoption.md`.

### Rust API documentation

The [Rust API reference snapshot](api/index.html) provides the current
build instructions from a standalone book. For a complete linked artifact, run
`make docs` (the environment-wrapped `cargo xtask docs` entry) and open
`docs/book/book/index.html`. The API route is `api/index.html` beneath that book,
with a backlink to the book and all Rustdoc source pages, scripts and styles.
The complete `docs/book/book` directory can be copied together; copying only
the HTML entry pages omits required assets.

The complete default-feature reference for the workspace libraries has passed
the combined builder and an independent check of every published file and local
`href`/`src` file target. Repository citations use inline paths,
and the source link gate rejects targets outside the book. The rendered-reference
gate checks local file targets before publishing either API index.
The documentation CI job runs the combined task with the pinned local renderer
and uploads the complete directory as `reasonbraid-documentation` after success.
Download and extract the whole artifact, then open `index.html`; its API route
remains `api/index.html`. The upload includes hidden generated files and fails
when output is missing. It is a review artifact, not a site deployment. The new
job's exact521c9c30 run and complete upload pass; the downloaded artifact and
reference targets are consumed. Later changes require their own qualification.
The original local qualification and retained failing baseline/repairs are in
`docs/decisions/2026-10-23_rustdoc-and-xtask-adoption.md`; CI details are in
`docs/ci.md`.

The Rust reference follows exported library visibility. Internal prune DTOs
`PruneInboxRequest` and `PruneInboxResponse`, and the internal `PruneResult`,
have no item pages in this default build. Their implementation comments remain
readable in the generated source pages. For HTTP retention fields, use the
book's [retention-window contract](authority.md#prunes-retention-window-limits):
`min_age_seconds` covers the supported window, `deleted_delivered` is the
legacy name for acknowledged rows removed, and `cutoff_at` can contain a signed
BC year. For example, a supported `min_age_seconds: 100000000000` uses a BC
cutoff rather than an arbitrary retention cap. The Rust library reference
does not replace the HTTP wire contract or make these internal types a public SDK.

Caller coordination also remains internal. For example, `AdjudicationError`
has no item page in this default reference. Its enum, writer and HTTP error
conversion can be read in generated source; the book's
[adjudication contract](authority.md#adjudications-caller-coordination) explains
the `403` retirement refusal, `409` binding refusal and receipt boundary.

The complete artifact keeps links between workspace libraries. For example,
the MCP `principal` function links its `GrantSubject` result to the core
authority reference. The generator prepares all selected library output roots
before rendering so these local links are available when a dependent library
is documented first.

Keep files from a single build together. Rustdoc's shared search files and
helper-page metadata can vary between equivalent builds; their resource
references belong to that build.

Rustdoc can emit unresolved references in borrowed dependency summaries without
a warning. For the locked tracing 0.1.44 `Instrument` and `WithSubscriber`
summaries, the builder preserves the recognized labels as plain text: for
example, “current Span” remains readable without a broken link. It requires the
known method, label and borrowed-implementation shape; a changed dependency or
an unknown broken target fails the build. Complete dependency documentation is
available in the [tracing reference](https://docs.rs/tracing/latest/tracing/).
The builder also omits a dangling async implementation loader only immediately
after an empty trait implementor list. Existing loaders and public implementation
data stay intact. No private implementation is exposed or JavaScript invented.

For example, a missing rendered `missing.html` target makes `cargo xtask api`
return a failure with the referring page and URL in its diagnostic. No new API
index is published. A missing book target makes `cargo xtask docs` fail before
the complete API index replaces its instruction landing. The gate checks local
file destinations, not remote URL availability or every fragment's browser
behavior; compiler warnings and the book's source/heading checks remain separate.

The combined task first generates the strict reference, then renders the book
and copies every API asset. The renderer's instruction landing stays in place
until the complete API index publishes last. A marked previous API publication
is refreshed, so removed library pages do not survive a successful build. The
book output is checked before rendering; unknown API owners, symlinks, nested
Git boundaries, special files and volume escapes are refused. Compiler caches
outside the API cache's `doc` directory survive.

The API writer lock covers generation, rendering and copying. Run book-output
writers sequentially: independent `make book` during a combined publication is
outside the qualified workflow. `make book` alone retains the instruction
landing. A failed combined command has no newly qualified artifact; an API
generation failure can leave the previous book intact. Build into a checkout
before publishing the complete directory; this is not a live-site deployment
or an atomic replacement of an externally served book.

Run `cargo xtask api` through the environment launcher, then open
`target/api-reference-build/doc/index.html` from the repository root. The task
discovers workspace library targets from Cargo metadata and derives the index
from that inventory. Binary targets are excluded. It uses default features,
excludes dependency documentation and private items, and treats documentation
warnings as errors. Inherited documentation flags are replaced by that strict
setting. The core `test-support` fixture module is optional and absent from the
default reference. Implementation libraries and the certificate experiment
retain their own compatibility and qualification scope.

Each successful invocation builds fresh documentation: removed library pages
disappear, and every selected library needs its entry page before the new index
is published. The marked cache is `target/api-reference-build`; only its `doc`
subtree is refreshed. Compiler intermediates and other cache contents survive.
Metadata failures preserve previous pages; a documentation failure returns its
child status and publishes no new index. Child diagnostics remain visible.

The task checks filesystem ownership and volume boundaries on Unix and uses the
native target layout; an inherited `CARGO_BUILD_TARGET` is refused. It refuses
unknown cache markers, symlinks, nested Git boundaries and special files before
removing old output. An exclusive lock covers cooperating task invocations;
this cache is reserved for the task. A retained or replaced lock requires
inspection. Concurrent external replacement of filesystem paths is outside the
qualified workflow.

Crate introductions describe their current exports. Core's executable examples
show a tenant ID round-trip and rejection of a thread-ID prefix, plus a
compile-fail example that prevents assigning a thread ID to a tenant ID:

```rust
use reasonbraid_core::{TenantId, ThreadId};

let tenant = TenantId::new();
let stored = tenant.to_string();
assert_eq!(stored.parse::<TenantId>().unwrap(), tenant);
assert!(stored.parse::<ThreadId>().is_err());
```

The adapter introduction exercises the embedded `complete_streaming` fixture
through the real `Adapter` interface: it accepts a request, emits two scripted
chunks and completes. It needs no provider process or credential. Generating the
reference renders examples; it does not execute them. Run examples separately
with `cargo test --doc` through the environment launcher. A compile-fail example
passes only when the compiler refuses its deliberately invalid assignment.

Rustdoc explains Rust types and methods. Use the book for operational workflows
and qualification limits, and the published schema/protocol records for wire
contracts. The linked artifact preserves those separate roles.

### Linking book pages and repository records

Link book pages by their sibling paths, such as `api/index.html`. Files cited
from elsewhere in the repository use inline paths relative to the repository
root. For example:

```markdown
[API reference snapshot](api/index.html)
Evidence record: `docs/decisions/2026-10-23_rustdoc-and-xtask-adoption.md`.
```

The book link gate checks that resolved Markdown targets stay inside
`docs/book/src` and exist. Parent paths that remain inside that directory work;
an existing repository file or a symlink leading outside it is refused. Run
`bash scripts/check_book_links.sh` before rendering. Checkout existence alone
does not make a file part of the published book.

## The development loop

```bash
make start    # start the prepared local server and keep its data
make start-service  # start the retained service independently of the terminal
make reload   # apply a prepared server binary to the running local service
make dev      # build binaries, then start a disposable developer instance
make demo     # the full two-host crash/reconnect demonstration (ephemeral
              # PostgreSQL, all suites, the evidence bundle)
make book     # build this book
```

`make start` uses the prepared `target/debug/rb-server` and `target/debug/rb`
binaries and waits for the server to report healthy at
`http://127.0.0.1:4310`. It keeps its PostgreSQL database and tenant
bootstrap state under ignored `.project-data/reasonbraid-local/4310/`.
Keep the terminal open while using the console or API. Ctrl-C stops the
server and PostgreSQL. The next `make start` prints the same onboarding
URL and existing roles keep their identities and queued mail.
The launcher pins the prepared server executable for each run. Its
fingerprint and a summary of the verified local tenant appear when
startup succeeds.

A newly started retained checkout launcher places each server generation
and its child processes in a dedicated process group. Stopping either the
launcher or its serving `rb-server` retires that group. The launcher shuts
down its PostgreSQL instance and keeps the retained data. If a process group
cannot be confirmed gone, the launcher reports an error and keeps its log.
On macOS the launcher can also [own the jobs from a prepared host app](deployment.md#run-a-prepared-app-under-the-local-service).
Previously detached mailbox listeners keep their separate lifecycle until
migrated to an owned watcher.

Use `make start-service` for terminal-independent operation. It uses the
same prepared binaries, ports, database and onboarding link. It returns after
the retained service verifies its startup and prints the service log path
under `.project-data/reasonbraid-local/<port>/service/`. The launcher and
server have a separate session from their caller. Close the launch terminal
while clients continue to exchange messages on their existing subscriptions.

After preparing a new `target/debug/rb-server`, run `make reload` from a
shell in the same checkout. The foreground terminal or service log reports
which build becomes ready and refreshes the enrollment summary. The service keeps
PostgreSQL running, preserves the onboarding link and reuses the enrolled
roles and mail. Applying the same build reports that it is already serving.
If a prepared replacement cannot start, the command returns an error and
reports whether the previous compatible build was restored.

To create an isolated local instance, run
[`rb instance start`](cli.md#start-a-separate-local-instance) from the
prepared checkout. It selects two loopback ports and creates a new
retained store. The printed control-plane port selects that store.
[`rb instance list`](cli.md#list-running-local-instances) shows serving
instances and their onboarding links. Use
[`rb instance stop PORT`](cli.md#stop-one-local-instance) with the selected
ReasonBraid port to stop it and keep its existing database.
To reopen the same retained instance, select its printed ports with
`REASONBRAID_LOCAL_PORT` and `REASONBRAID_LOCAL_PG_PORT` before invoking
the retained launcher. Use the same `REASONBRAID_LOCAL_PORT` for reload.
If the database for an existing local enrollment or the enrollment file
for an existing tenant is missing, startup stops and asks for recovery.
The local instance probe exercises two startup requests, independent
supervisors, and the original tenant surviving a retained restart.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_local_instances.py
```

`make dev` builds and runs a separate disposable instance whose
PostgreSQL data lives under ignored `target/` until Ctrl-C.
[Share an onboarding link](cli.md#share-an-onboarding-link)

Use `make dev` if a required binary is missing. To prepare only the server
and CLI, run this from the repository root.

```bash
python3 -B scripts/project_env.py cargo build --locked -j1 \
  -p reasonbraid-server -p reasonbraid-cli --bin rb-server --bin rb
```

`bash scripts/dev.sh --prebuilt --check` verifies the prepared startup, CLI
enrollment and teardown. `bash scripts/dev.sh --check` includes the dev build.
Run `bash scripts/dev.sh --help` to see the startup options without starting
services. To check a prepared build on two unused loopback ports, run
`bash scripts/dev.sh --prebuilt --check --port 14310 --pg-port 15432`.
Both port flags require a number, and the two ports must differ.

The loop waits for its own server, not for any answer on the port: if another
program (another dev loop, say) already holds port 4310, the boot fails with the
new server's log instead of running `--check` against the other one. It removes
the cluster only once no database server is running on it, and says so plainly
if it cannot confirm that, leaving the directory for you. It always builds this
repository, wherever you run it from (`SIGNOFF-REPAIR.11.3.3`).

## Writing a migration

A migration expands the schema, and a later one may contract it (ROADMAP §17.6),
so a release can be rolled back by starting the previous binary on the database
the new one migrated ([Upgrading, and rolling back](deployment.md#upgrading-and-rolling-back)).
`MIGRATION-EXPAND` (`scripts/check_migration_expand.py`) refuses, in any
server migration after `0121` and any node-journal migration
(`crates/reasonbraid-node/migrations`) after `0005`: dropping or renaming anything, changing a column's type
or making it `NOT NULL`, adding a `NOT NULL` column without a `DEFAULT`, adding a
constraint or a unique index to a table the same file did not create, and
deleting rows.

- **Something that must go is a contraction**, in a later release than the one
  that stopped using it. Name the file `NNNN_contract_<what>.sql`. Every older
  binary then refuses the database plainly, and a rollback across it is a
  restore.
- **A statement the rule cannot see is safe**, such as a `CHECK` over columns
  the same statement adds, which an older binary never writes. It may carry
  `-- expand-safe: <why>`, and the gate prints each one.

`scripts/rehearse_rollback.py --new <next rb-server> --old <current rb-server>`
shows whether a release rolls back.

To build both releases and apply the restore/server/node requirements together:

```bash
python3 -B scripts/project_env.py python3 -B scripts/rehearse_release.py --previous origin/main
```

Each revision builds with its own project-local Cargo store. The existing
offline attempt falls back to the normal online build when required inputs are
missing. A cold or incomplete current cache therefore does not prevent the
previous release from obtaining its own locked dependencies. Strict cache
seeding remains an explicit operator action through the project launcher; the
rehearsal does not require the current store to contain prior-only versions.
Focused local orchestration/cache controls pass; actual compile and rollback
qualification remain separate.

Each invocation reserves a private, exclusive directory such as
`target/rehearse-release/<previous-prefix>-<current-prefix>-<unique>/` for its
previous-release worktree and held binaries. Its sibling receipt uses the full
directory name followed by `.json` and records the repository-relative
`run_directory`; the existing CI
`target/rehearse-release/*.json` upload remains compatible. Repeating the same
revision or running twice in one second preserves earlier binaries and receipts.
The old fixed `target/rehearse-release-wt` is never removed or reused.

The shared storage guard refuses symlinked ancestors and other volumes before
creating a worktree or building. Git must support `worktree add --relative-paths`
so its worktree links survive moving the repository. Incomplete setup/builds
retain their run and worktree for diagnosis. After all three rehearsals return,
only that invocation's worktree is removed; held binaries and receipts remain.
Setup/build failures after run reservation also write a sibling receipt.
It has `state: setup_failed`, `held: false` and the current stage, for example
`build_previous`. `error.exit` is the failed child status; the CLI separately
returns2 for a harness error. The receipt retains complete captured stdout and
stderr as objects with `encoding` and `data`: text uses `text`, raw bytes use
lossless `base64`. Conditional rehearsal results may be absent because setup
did not reach them. Repeated failures preserve their distinct receipts and
worktrees. Failures before revisions/run reservation have no run receipt. If
receipt writing itself fails, that diagnostic is printed and the original
setup exception remains the reported cause.

Cleanup refusal is recorded as `worktree_cleanup_exit`, leaves `held: false` and
returns2. Required rehearsal failure returns1; success returns0. Native command
failures print their original diagnostic and return2 rather than claim success.
The October30 preservation repair passes focused local spies and an actual
invalid-revision CLI check. Native builds/rollback and remote CI are separately
pending; these controls do not qualify a release.

## Focused PostgreSQL verification

```bash
bash scripts/run_pg_tests.sh --help
bash scripts/run_pg_tests.sh --list
bash scripts/run_pg_tests.sh authority command_api
bash scripts/run_pg_tests.sh site_registry_http allowlist regions
# Broad collection, without the demonstration:
RB_DEMO=0 bash scripts/run_pg_tests.sh
# Add the demonstration to a focused run:
bash scripts/run_pg_tests.sh authority --demo
```

The exact private server-library controls are registered owned-PG suites:

```bash
python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py message_transactions
python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py mailbox_reservations
python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py mailbox_admissions
python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py mailbox_private_release
```

They are included in the normal full PG collection. The tracked wrapper selects
each control's fixed exact library case and completion witness, and requires its
one-passed summary, so a missing,
ignored or skipped case cannot pass as Cargo's zero-test success. Cargo's native
exit is recorded separately from that qualification result under
`target/mailbox-transaction-controls/run-*`. The outer runner retains its
existing cluster/process-group ownership. The PG CI job is configured to upload
these logs/receipts as `mailbox-transaction-control`; actual remote upload and
consumption still require the next qualified push. The preparation exemptions below are
unchanged; the shell wrapper conservatively prepares workspace binaries for
these suites, while the direct selected Python commands above use Cargo's
package preparation.

`message_transactions` checks caller-owned reply/quota/ACK composition;
`mailbox_reservations` checks private finite recipient/root reservation. The
reservation implementation has a passing selected native PostgreSQL control,
including an overrun regression observed red before its correction and green
afterward. Python catalog controls establish selection/refusal behavior.
`mailbox_private_release` also selects original terminal-accounting checks: known
zero/unknown/overrun charges, sticky unknown full holds, rollback and actual
contender locks. These are accounting primitives, with authenticated completion
still separately owned. Its report-acceptance phase also checks atomic known
credit/rollback, saved-answer unknown holds, canonical fingerprint replay,
changed-content refusal, unique collision rollback and a real contender.
Its correction-storage phase uses rollback-only historical answer/audit data to
check original binding, immutability, retained unknown holds, tenant export,
acyclic import order and child-first cleanup; it does not qualify admission.

`mailbox_admissions` checks atomic source-derived root/lineage/logical admission
and inheritance, including ordinary manual replies, missed pre-root ancestry
catch-up and actual root/quota lock races, with a passing selected native
admission control. `mailbox_private_release` checks the original creating transaction and private
never-exposed release, conservative exposure and fixed transport receipt;
its selected native
original-operation control passes. Broader feature
verification remains pending. See [Messages between roles](messages.md#private-finite-reservation-service)
for the service boundary and outstanding integration.

Help and listing request no workspace build or PostgreSQL cluster. Listing also
works after a suite name, for example `bash scripts/run_pg_tests.sh authority --list`.
For an execution request, unknown suites/options and malformed ports return an argument diagnostic with
exit 2 before preparation. For example, `bash scripts/run_pg_tests.sh not_a_real_suite`
reports `unknown suite(s): not_a_real_suite` without starting a build.

A focused selection drawn only from administrative_effects, node_enrollment,
node_channel, node_replacement, retirement, authority, authority_transaction,
command_api, command_ordering and mcp_write uses Cargo's selected-package
preparation and omits the extra workspace-wide binary build. For example:

```bash
bash scripts/run_pg_tests.sh administrative_effects retirement command_api
```

Default collections, `--demo`, and any selection containing another suite retain
the full locked workspace-bin build before cluster creation. This includes
profiles, whose extraction worker belongs to another package. A build failure
returns its status without creating a cluster. Interrupting preparation reaps the
owned child before returning. The repository environment bootstrap still applies
to help/list. The ten-suite native comparison passes all 286 unchanged named
tests with a controlled missing R2 worker. The two protected profiles worker
controls also pass with the prepared worker and fail at the required-worker
assertion when its configured path is absent. Each targeted invocation runs one
test and filters 187 others; this does not qualify the full profiles suite.
No valid-run timing improvement is claimed.

The frozen profiles proof's generated input bank is regenerated with:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/pg_preparation_profiles_inputs.py target/FRESH-profiles-inputs/fixed_v2_inputs.json
```

Run from that recipe's introducing revision or unchanged recipe/build sources.
It refuses drift, exports schemas afresh and combines47 regenerated contracts
with459 authored historical inputs, without reading old generated Git blobs.
The authored proof driver remains preserved. This inventory reconstruction does
not rerun the historical PostgreSQL proof. Its separate checkout, schema mapping,
fresh custody paths and native limits are documented in
`docs/tasks/artifacts/peer-collab/README.md`.

Cargo's [integration-test contract](https://doc.rust-lang.org/cargo/commands/cargo-test.html#target-selection)
also prepares the selected package's binary targets. The fallback workspace build
prepares other packages too, including the extraction worker needed by profiles.
Qualification method and current limits:
`docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md`.

To run suites, install PostgreSQL 16 first. The runner finds its binaries through PATH or
Homebrew; PG_BIN can select an installed directory. It ignores caller
DATABASE_URL and connection overrides, creates a unique database under
`target/pg-tests/run-*`, and verifies the server belongs to that run before
creating fixtures. Database creation rechecks that identity on its own connection,
so a changed server cannot receive the creation command. An available loopback port is selected automatically;
`--port 55432` requests a particular free port. The old PG_PORT variable is no
longer used. Suites run sequentially with one test thread to protect shared
fixtures.

Success stops the server, reaps its process group and removes the workspace.
Command output is saved to numbered logs and printed when that command exits.
Failure retains those logs, `postgres.log` and `runner.json` for diagnosis; `stopped` means
shutdown was verified, while `shutdown-unverified` requires process inspection
before cleanup. Ctrl-C also stops owned processes. Forced termination cannot
run cleanup, so inspect the receipt and server metadata before removing residue.
This is a trusted-host test service using loopback trust authentication and
synthetic data.

Database-backed tests now require the runner's live ownership receipt and exact
endpoint. Merely setting DATABASE_URL makes them refuse before migration or
cleanup. They also check the server's data directory, database and owner marker
on each new pooled connection, including replacement connections. The `pg_guard`
suite exercises these refusals. With DATABASE_URL unset, the existing offline
skips remain available; clear an inherited DATABASE_URL before an offline run.
The macOS arm64 Task and System Task context-capture checks follow this same
split. The ordinary suite reports the skip, and the owned `node_channel`
suite runs the live cases on that platform.

The Node CLI context tests also check startup and settings validation on Linux
and macOS. On macOS arm64, a loopback enrollment recorder checks the configured
lineage and capability fields the CLI sends, then refuses the synthetic request
before identity or guest execution.

The Python mailbox controls run early TLS input refusals, portable stdin
custody cases and partial export refusal on Linux and macOS. Tests that start
the monitored worker need a qualified macOS arm64 host. Unqualified hosts
report a skip for live TLS exchange, monitored stdin execution and successful
source handoff. The monitored worker continues to refuse unqualified hosts.

The FIFO backpressure control fills the guest pipe, verifies that a full pipe
doesn't renew the first-byte deadline and checks that no response was written.
It reads the filler back until the pipe has no readable bytes or reports EOF.

The historical prune controls exercise authored rules, CLI dispatch and
missing-input refusal in a fresh checkout. The tests that replay retained proof
need the original files from the historical run. They report a skip when that
population is absent, and check its exact identity and custody when it is
present. A corrupt file or link does not qualify as historical proof.

The Rust controls for queued readiness and completion frames use one
absolute deadline within the controller's five-second limit. That deadline
covers the prefix and payload, including helper startup and collection.
Separate cases exercise expired, short and out-of-range deadlines.

The mailbox-cycle SQLite fixtures install their deliberate report-write
fault before polling the retained startup observer. They acquire a write
transaction for each trigger change and require the specific injected
error before exercising the original report retry.

On `c5ce8880`, the GitHub Linux workspace check passed all five repaired cases.
The job published 98 canonical schema files. Each matches the clean local
export byte for byte. The three explicit aliases remain available through
their local recipes.
[GitHub Linux check and schema export](https://github.com/rdje/reasonbraid/actions/runs/47674502025/job/146161039094)

The same publication passed its hosted PostgreSQL suite and all 34 assertions
in the crash-and-reconnect demonstration. The rollback rehearsal, linked book,
doctrine gate and both supply-chain checks also passed.
[GitHub publication check](https://github.com/rdje/reasonbraid/actions/runs/47674502025)

The December 16 corrective publication `825e6ee3` passed the clean local
checkpoint, the hosted Rust, doctrine and supply-chain checks, and all three
downloaded release artifacts. The hosted PostgreSQL tests and two-peer
mailbox round trip passed. The separate local-instance probe timed out
observing listener and supervisor departure after a second outage. The
probe now waits for each original listener's verified instance attachment
before interrupting the server again. The Ubuntu 24.04.5 ARM64 replay
reproduced the original timing failure with ready streams and no attachment
on any of the three processes. The updated probe passed three real runs
in the same guest. The hosted x86-64 retry remains under
`PEER-COLLAB.4.6.2.7.6.8.13`.
[Hosted release checks](https://github.com/rdje/reasonbraid/actions/runs/49889276411)

The runner supplies a private matching synthetic passfile under its owned cluster
and explicit loopback defaults. SQLx can fall back to the home passfile after a
missing or unmatched custom file, so the former nonexistent placeholder did not
establish locality. The operator CLI uses explicit options with passfile lookup
disabled; the live CLI control verifies the runner's selected fixture credential.
The server, reconciler and MCP binaries (`rb-server`, `rb-reconciler`, `rb-mcp`)
take their database URL from the operator and complete it the way libpq does: a URL
without a password is answered from `PGPASSWORD`, `PGPASSFILE` or the home passfile,
and omitted components from the other `PG*` variables. Give them a complete URL
when the host's ambient PostgreSQL settings must not apply.

```bash
bash scripts/run_pg_tests.sh pg_guard authority
# Offline checks, with no database target inherited from a development shell:
env -u DATABASE_URL make check
```

The PG CI job now uses this runner and the same suite list. Compiler installation,
packages and scratch stay under the repository; installed PostgreSQL and rustup
are read-only tool inputs. GitHub execution is verified on the next push.
Detailed contracts: `docs/decisions/2026-09-09_disposable-postgresql-runner.md` and
`docs/decisions/2026-09-09_disposable-test-pool-ownership.md`.

## Full checkpoint before pushing

Feature implementation takes priority. After each feature, run one small check
of the changed behaviour and commit. Broad workspace, database/browser, strict
lint and integration verification run in a separately scheduled later batch.
Keep normal lightweight safeguards and fix concrete failures; repeat a check
when its inputs change or a real concern requires it. Repeated inventories,
artifact-copying protocols and re-proving unchanged facts are not routine
feature work. The director approved this tradeoff on October 25, 2026.

Python source is code wherever it lives in this repository. An authored recipe
under `docs/tasks/artifacts/` requires the same task ownership and acceptance as
a Python script under `scripts/`. The affected-control hook also selects controls
for recipe-only edits. It derives subjects from complete basenames named by the
controls and imports of tracked Python sources; it does not infer transitive
dependencies. Shell and native helper selection retains its existing
`scripts/` and `.githooks/` scope.

The normal `SCRIPT-CONTROLS` hook runs its checker once. Its `--gate` mode
retains the first checker failure, including failures before test discovery;
failing modules also retain full original output bytes/native status. Evidence
lives under `target/script-controls-failures/failure-*/` as `output.log` and
`result.json`, linked by the diagnostic. A diagnostic rerun cannot replace that
first result. Timeout records keep an unavailable native code as null, and
capture storage failure still fails the gate. Success creates no failure
archive. Module selection, timeouts and tests remain unchanged. The October27
repair fixes a reproduced diagnostic-loss mechanism; the discarded failure's
underlying cause remains unknown and owned for the next attributable failure.
The October30 pre-checkpoint review confirms the current seven retention controls
pass and the later scheduling/native-C selection changes preserve capture. It
also reviews retained failure diagnostics against their separate repair records;
those archives cannot identify an earlier discarded result. Successful checks
print their captured scheduling summary without creating a failure archive.
This focused review is not a complete checkpoint result. Details:
`docs/decisions/2026-10-27_first-script-control-failure-retention.md`.

A fast Rust syntax/format check may gate a local implementation-only feature;
type checking and runtime qualification remain explicitly pending for the later
batch. This does not claim behaviour was tested. The Rustdoc link is labelled as
the last generated snapshot while private implementation changes accumulate;
current behaviour is described in this book. Refresh the reference/source views
with the later documentation batch. New public contracts must still be described
in the book as they are implemented.

The broad checkpoint started that day was deferred during its binary build at
the director's request. Its partial build cache and full logs are preserved;
there is no completed full-CI result. Feature work resumes before the later
verification and push batch. The complete local suite remains the pre-push
boundary, and remote results are consumed afterwards.

The October 25 checkpoint repair now requires the pinned browser before the
full owned PG/demo collection and the complete linked reference at its final
step. The original public step identifiers retain their names, including `08-book`,
so saved resume commands and receipts keep their names. The two repaired entries
are:

```text
04-pg-demo: python3 -B scripts/project_env.py python3 -B scripts/ci_browser.py --timeout 5400 -- bash scripts/run_pg_tests.sh --demo
08-book: make docs
```

Actual configured-command controls exercise both delegates against local tool
spies, including browser/reference refusals stopping the checkpoint. All five
pass; the unchanged original has four intended failures and its compatibility
control passes. This is component qualification, with no fresh native browser,
PG or complete-CI result. The due full local run and subsequent remote results
remain separate work before the next push. Original inputs and source history
are in `docs/tasks/artifacts/peer-collab/checkpoint_2026_10_25/README.md`; repair
controls and scope are in
`docs/tasks/artifacts/peer-collab/checkpoint_repair_2026_10_25/README.md`.

Ordinary slices run focused checks and commit. The normal push cadence is
about 500 commits. Before a push, the scheduled checkpoint also runs workspace
format, strict lint and tests, the full owned PostgreSQL
collection with explicit `--demo`, the multi-peer mailbox and coordinator
suites, Python runner/environment controls, doctrine checks, fresh dependency
checks, redacted Git-history scanning and the complete linked book/API reference.
The local `04a-multi-peer-mailbox` and `04b-multi-peer-coordinator` steps run
the same credential-free targets as PostgreSQL CI. Each step retains its own
checkpoint log and receipt.
The December 15 run on `cb7635e4e` passed both multi-peer suites and the
doctrine gate. It stopped at the dependency gate on three advisories for the
locked `serde_json` release. The lockfile now selects `serde_json` 1.0.157
and replaces the yanked Serde 1.0.229 family with 1.0.230. `make deny` passes
with the current advisory data. The static guest-action review verified the
lockfile was its only changed input. Both focused guest request and metadata
tests passed. The complete checkpoint on `ca1415de2` passed all ten steps,
including both multi-peer suites, the dependency gate, the redacted Git
history scan, and the linked book and API reference. This verifies the
local run on that exact revision. The authenticated Sonnet probe is separate.
The dependency check runs again in the normal pre-push hook. The December 4
preview detects fresh notices even though the workspace had passed earlier
builds and tests. The Rustix, URL and MCP SDK upgrades clear their notices.
The Gitoxide dependency path uses the source-only Faster Hex patch to clear
its Heapless notices. The Gix date source patch selects Jiff 1.1.0 for the
workspace and uses Gitoxide's Apache-2.0 distribution option.
The A2A facade builds the verified `a2a-lf 0.3.0` source with a local Time
patch. The JSON task status and list filter still write UTC `Z` with 0, 3,
6, or 9 fractional digits. For example, `2026-12-04T11:30:00.1+01:00`
serializes as `2026-12-04T10:30:00.100Z`. Generated JSON-RPC error metadata
keeps its `+00:00` suffix. The focused facade suite verifies local messages,
IDs, errors, invalid timestamp delimiters and both ends of the A2A timestamp
range. No A2A transport route is currently exposed.
The licence gate checks the workspace's dual grant and
the tracked licences of each source patch. The SQLite driver patch selects
the fixed bundled SQLite release. The workspace timestamp migration removes
Chrono from the lockfile. Rust callers construct the shared `UtcTimestamp`
from a wire string or checked Unix seconds and nanoseconds. PostgreSQL uses
the SQLx Time codec for stored dates. The normal `make deny` gate passes
advisories, bans, licences and sources after this change.
The PDF extractor builds `lopdf` with its Rayon and Time
features explicitly. The extractor uses Quick XML with encoding support and
Time for Atom feeds. Its dependency graph has no Chrono package. The workspace
uses `pin-project-lite 0.2.19`, which clears the yank warning. A focused native
mailbox wait test verifies that the rebuilt CLI reconnects and reads queued mail.
The one-time history authorization applies solely to the audited generated
blob versions.
Build the worker binaries first and inspect test output: a missing browser or
extraction worker can cause an early return, and offline database skips do not
qualify live database behavior. Ignored Codex/Claude provider runs require separate
live-provider qualification; the schema-golden writer is deliberate regeneration.

Discover the current execution inventory from the tools rather than carrying
historical counts as live constants:

```bash
python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py --list
python3 -B scripts/project_env.py cargo metadata --format-version 1 --no-deps --locked --offline
```

Suite registration and Cargo test-enabled targets are inventories, not passing
assertion counts. The earlier census in
`docs/tasks/artifacts/signoff_review/ci-checkpoint-census.md` describes its named
historical revision. Current commands and qualification limits are in docs/ci.md.

CI now has a shared setup launcher:

```bash
python3 -B scripts/ci_env.py --rust -- cargo fmt --all -- --check
```

It establishes repository stores before optional pinned compiler installation and
execs the command from the checkout root. Installed rustup is read-only; new
compiler files stay under .project-data/installed-toolchains. Installer failure,
timeout or terminal cancellation prevents dispatch and consumes child cleanup.
CI clears inherited database/provider/scanner and selected compiler overrides;
ordinary developer project_env behavior is unchanged. Explicit output paths still
need their command's storage checks. Eight focused and eighteen adjacent controls
pass, using an instrumented installer. Later exact521c9c30 workflows actually
install the pinned1.98.0 Linux compiler through the launcher and pass their
mandatory execution checks. The original controls alone were not that proof. The exact contract and evidence are in
`docs/tasks/artifacts/signoff_review/ci-environment.md`.

Scanner installation now has an explicit verified path:

```bash
python3 -B scripts/project_env.py python3 -B scripts/ci_scanners.py cargo-deny --verify-only
python3 -B scripts/project_env.py python3 -B scripts/ci_scanners.py gitleaks --verify-only
```

These commands verify pinned release bytes, bounded executable extraction and the
actual version; they do not run security gates. Omit --verify-only when the full
checkpoint reaches actual dependency/history scanning. Each invocation owns a
directory under target/ci-scanners. It retains logs, redacted reports and a
scanner.json receipt; read both scope and exit_code. The later local receipt
correction records last_child.state=reaped and native exit_code after supervised
wait/group cleanup, before exit/archive/version interpretation. For example,
curl7 still gives global failed/driver2, while the child records reaped/7;
checksum refusal after curl0 retains native0. Exceptions or interruption before
confirmed command return retain started without a native exit, not fabricated
completion or proof a process remains alive. Thirteen focused controls pass;
full/remote of this changed scanner source remains owned by16.9.2. A completed operation can
still have a nonzero scanner result. Successful consumed setup/execution retires
only its archive and executable; failed setup retains diagnostic files and its
last recorded child identity for inspection.

Thirteen focused controls and final affected controls pass. All eight pinned
Linux/macOS architecture archives pass identity/layout checks; actual version
execution is verified on aarch64 macOS. The native probe caught and corrected a
Gitleaks version-format mismatch that instrumented tests missed, with the original
failure retained. Workflow wiring is complete; full local/remote gates remain pending.
See `docs/tasks/artifacts/signoff_review/ci-scanners.md` for exact versions,
limits and evidence. Installation integrity does not complete release qualification.

## CI requires its runtime prerequisites

All six project command jobs enter the local launcher. Rust checks pin Chrome for Testing,
build the workspace binaries and verify executable extraction/browser workers
before tests. Missing prerequisites fail instead of supplying apparent coverage.
The PostgreSQL job validates installed version-16 tools, discovers every Python
control module and runs the full owned collection with explicit `--demo`. The book
job installs pinned mdBook 0.5.4 into .project-data/cargo using a local build tree,
checks its version and builds this book. Strict shell errors and bounded jobs
preserve failures. Provider tests remain separately authorized qualification.

The supply-chain jobs run the actual pinned scanner gates. CI retains their
receipts, version/check logs and redacted Gitleaks JSON report; binaries and archives
are excluded. A real synthetic-history probe detected one deliberately unissued
value and fully redacted it from report and output. The initial alphabet example
was excluded by the scanner's example filter; its result was investigated before
correcting the fixture. No repository-wide secret-free claim follows.

The normal Git pre-push hook also runs `cargo deny check` against the lockfile.
The current security update selects `rustls 0.23.46`, `rustls-webpki 0.103.16`,
`tokio 1.53.3` and `zip 9.3.0`. ZIP still disables default features and explicitly
enables deflate. The archive reader preserves named refusals when ZIP entry-name
decoding fails. Focused compatibility checks can be run with:

```bash
python3 -B scripts/project_env.py cargo deny check
python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-extract the_pdf
python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-extract the_zip
python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-server --test mtls
```

These checks do not replace a complete checkpoint. The director's November 4, 2026
one-time pre-push CI exception retains the normal dependency hook and remote-CI
obligation. It is consumed by the accepted ordinary main push of `7e64a44f` at
2026-11-04T23:58:43Z (November 5 locally), with the dependency hook passing and
the exact remote hash confirmed. All three workflows start for that revision;
supply-chain/doctrines/book pass while Rust/PG/rollback fail. Diagnosis and
browser-download native qualification were pending at that publication. Later
full local131d9f6f and actual remote521c9c30 outcomes are qualified above.
Subsequent pushes require complete local CI again; the one-time exception
itself establishes no full local checkpoint pass.

Three YAML workflows, six shell command blocks, five deliberate omission controls
and fifty Python tests pass locally, including actual PostgreSQL ownership checks.
GitHub's managed checkout/artifact transport and installed OS tools are explicit
platform dependencies; project stores and artifact temporary paths derive from the
checkout. Workflow, publisher/browser and compiler-artifact prerequisites are now
complete. Those original local controls alone were not full/remote proof;
exact521c9c30 later passes mandatory Rust/security/remote gates as recorded
above. Later local receipt/census corrections remain focused-only pending
16.9.2/16.10.2 before their next source publication. See
`docs/tasks/artifacts/signoff_review/ci-workflows.md` for commands and exact evidence.

## External dependency revalidation

Roadmap7.4's ledger lives in docs/dependencies/external-ledger.yaml. Shape and
lock agreement are gated; ages are reported without an invented expiry horizon.
Fresh primary-source/profile checks remain required at exposed release gates.

```bash
python3 -B scripts/project_env.py python3 -B scripts/census_external_ledger.py --check
python3 -B scripts/project_env.py python3 -B scripts/census_external_ledger.py --stale
# Optional preparation of locked public sources, outside the census:
python3 -B scripts/project_env.py cargo fetch --locked
python3 -B scripts/project_env.py python3 -B scripts/census_external_ledger.py --triggers
```

The MCP trigger selects the crates.io SDK version in Cargo.lock, one matching
canonical cached public Cargo.toml and the owned server's declaration. It reads
the known direct zero-major base64 declaration lines, without fetching or
resolving a graph. Old/unrelated/foreign cached packages do not enter that pair.
Missing, ambiguous, malformed or unsupported inputs report UNKNOWN/exit2,
including an unprepared clean CI checkout. Alternative cache layouts or version
ranges need explicit revalidation; absence cannot announce convergence.

For example, the copied current lock plus one unrelated cached0.22 requirement
previously printed that both transports were unblocked despite missing SDK
input. It now reports UNKNOWN. Prepared current inputs report server0.22 and
rmcp3.2.0's0.23. Matching selected lines only request fresh SDK/profile build and
supply-chain revalidation; they prove no complete feature-graph compatibility
and authorize no transport. Ledger dates are not refreshed by this observation.
This local correction has35 focused controls passing. Full/remote is separately
owned by16.10.2 before the next source publication; published521c9c30 does not
qualify the later code.

## Historical scanner exceptions

The history scanner retains its normal rules. Two exact fingerprints in
`.gitleaksignore` identify predictable literals used only by historical local
metadata tests. Source and data-flow inspection establish that they were never
issued credentials or used for connections. Each exception names the immutable
commit, file, rule and line; it does not exclude the file or future changes.

Five native controls verify that removing either entry restores that finding,
using both gives a clean configured history result, and committing identical
content again still produces both findings. An alternate ignore path does not
replace the source-root policy in the pinned scanner, so omission checks use an
isolated copy of the exact history. Requalify these boundaries when changing the
scanner version or exceptions. The full configured history scan still runs before
push; it does not scan uncommitted files or prove that every possible secret is
absent. See `docs/tasks/artifacts/signoff_review/history-fixture-fingerprints.md`.

## Retained fixtures keep their receipts, not their payload

Periodic maintenance records its latest timestamp and disposition in
`docs/ARTIFACT_CLEANUP.md`. Inspect retained proof references before the guarded
sweep: these tools protect names cited by tracked files, so a cluster referenced
only by an ignored proof record needs a direct tracked citation before cleanup.
The 2026-10-21 sweep preserved all294 retained directories and their receipts,
removed no bytes, and kept all38 whole PostgreSQL payload fixtures. Cache bins
remain build inputs; their filename extension alone does not make them disposable.

Both suites retain a workspace when a run fails, deliberately: the retained
directory is the diagnostic evidence. The browser harness keeps a fixture under
`target/browser-lifetime-controls/case-*` whenever a control failed or a browser
group outlived it, and `scripts/run_pg_tests.py` removes its cluster under
`target/pg-tests/run-*` only on success. Neither had a retirement rule, so both
grew without bound: measured at 1,896,248,619 bytes across 37 fixtures, of which
**99.93 % was reproducible payload** and 1.34 MB was the evidence.

One rule covers both populations — **keep the receipt, drop the reproducible
payload** — and `scripts/census_retained_fixtures.py` applies it:

```bash
python3 -B scripts/census_retained_fixtures.py                    # the census
python3 -B scripts/census_retained_fixtures.py --retire --confirm # reduce
python3 -B scripts/census_retained_fixtures.py --population pg    # one population
python3 -B scripts/census_retained_fixtures.py --population pg --retire --confirm
```

A *retired* fixture is still there. Reduction never deletes a fixture and never
deletes anything a reader acts on: every log, receipt and configuration file
stays, and a `retired.json` records exactly which directories were dropped, how
many files and bytes each held, and that they are reproducible by re-running the
control. What goes is the Chrome profile and cache for a browser fixture, and the
PGDATA storage directories for a cluster — in one measured fixture, 56,394,675 of
56,546,450 bytes were `profile/`, 36.7 MiB of that a single machine-learning model
Chrome had downloaded.

Which bytes count as evidence is decided by measurement, not by extension. The
browser worker writes `owner.json` and `completion.json` — carrying the browser
group and whether cleanup was confirmed — *inside* the workspace directory, so
those and any crash dump are kept while their sibling `profile/` is dropped. For
a cluster, every directory under PGDATA is reproducible storage and every plain
file at its root (`postgresql.conf`, `pg_hba.conf`, `PG_VERSION`,
`postmaster.opts`) records what the failing cluster actually ran with, so it stays.

Reduction refuses, and keeps the fixture whole, when any of these holds: the
receipt does not parse; a cluster's receipt does not say `state: stopped`; any
process id or browser process group the fixture records is still in use; the
directory is not a real directory on the repository's own volume; a tracked file
names it, which makes it cited evidence; or it is younger than `--min-age-hours`
(default 1). Every check is re-run immediately before the fixture is touched,
because a census is minutes old by the time anyone confirms it.

The instrument never signals a process. A recorded id is only ever asked whether
it exists, because a numeric id from an old receipt may since have been recycled
by an unrelated process. An id that is in use therefore keeps a fixture rather
than removing one: being wrong costs disk, never evidence.

## Compiler caches retire through an exact file plan

Compiler maintenance can retire unshared, uncited build outputs while preserving
working binaries, referenced artifacts and every shared file. The current dated
recipe is `docs/tasks/artifacts/peer-collab/cleanup_2026_11_24/README.md`, reusing
the November 5 selective predicates. It freezes exact files beneath legacy
debug deps/incremental and launcher-declared Cargo debug/release intermediates,
retains cited files/subtrees, all hardlinks and their ancestors, logs and unknown types, and
binds source/HEAD/citation premises. Full identity validation and native process/
handle checks precede removal. No-follow directory handles recheck each removal;
exact residue and protected byte hashes must qualify afterward. This is a
quiescent maintenance operation, not a Cargo lock or automatic cleaner.

Use a fresh owned operation and output namespace for each cleanup. Completed
historical actions and receipts must never be rerun or overwritten. No blanket
Cargo clean, global-cache deletion or other-repository/submodule write is used.
The original conservative controls remain, and selective controls prove cited/
shared/log/unknown preservation, including a deliberately failing pin omission.

The December 2 legacy compiler operation scopes
`target/debug/deps/` and `target/debug/incremental/`. Its separate
receipt namespace and review commands are in
`docs/tasks/artifacts/peer-collab/cleanup_2026_12_02/README.md`.
The December 3 review retained all entries. Shared filesystem links,
the exact cited artifact and files outside the compiler predicates
account for every regular file. The current Cargo intermediates stay
available for publication verification.

On November 5, 2026 this removed 32,168 compiler files and 3,797 empty directories,
102746692070 logical bytes. The two single-pass allocated measurements observe:

| Surface | Before (GiB) | After (GiB) |
| --- | ---: | ---: |
| Repository | 268.837 | 173.223 |
| target | 265.865 | 170.252 |
| Local dependency/data stores | 2.791 | 2.791 |

These are dated observations. Logical lengths, allocated blocks and global
volume availability are different quantities; APFS sharing and other activity
prevent claiming exclusive physical recovery. The exact retained entries and
protected hashes match, and retained server/node help commands still load.
Future builds can regenerate the discarded cache. Source, pinned inputs,
managed worktree and fixture evidence remain. PostgreSQL's guard finds no
eligible cluster. The browser/console census also finds no remaining reproducible
payload: all 40 fixtures contain retained evidence only. This maintenance does
not qualify full local or remote product CI.

## Publisher verification owns its directories

The offline publisher tests create private, exclusive directories under
`target/publisher-tests`, after checking the parent components remain directories
on the repository volume. They never remove a preexisting directory to start a
test. A directory collision refuses. Repository readers and handles close before
explicit cleanup, which checks the original directory identity and confirms its
removal. An assertion failure or unfinished fixture retains its data and prints
its location for diagnosis. Inspect the owning test/process before removing it;
old `pub-N` directories may belong to historical work.

The old counter-based helper was reproduced in two isolated processes: the second
removed the first process's witness while that owner was still running. The new
helper's two-process control preserves both witnesses; finishing one owner removes
only its own directory. Fixture isolation improves verification reliability; it
does not change production publication or qualify its broader governance gates.
Exact checks and their results are tracked in
`docs/tasks/artifacts/signoff_review/publisher-fixtures.md`.

## Browser verification bounds its workers and origins

The browser integration harness gives each command a private on-volume fixture
under `target/browser-lifetime-controls`, including temporary, profile/cache and
bounded diagnostic data. Each worker starts in its own process group. Input,
stdout, stderr and exit share a deadline; each output stream has a 2 MiB ceiling
plus one byte to detect overflow. After any result the harness consumes the worker
and confirms group absence, escalating bounded shutdown if needed. Failed tests
or unconfirmed cleanup retain their directory and receipt for inspection.

A native macOS control shows that a group containing an exited, unreaped child
can transiently refuse inspection with `EPERM`. The harness waits only within a fixed bound and requires
an actual absence observation; persistent denial stays an error. Refused signal
requests never qualify cleanup. The initial eight-control harness qualification passed with strict focused lint;
the original failed fixture is retained with its unconfirmed receipt.

Local HTTP origins have explicit graceful shutdown; the serving task is consumed
before successful fixture removal. Budget admission always runs, even without a
browser. The render test reports an absent browser as unqualified; an explicitly
configured invalid browser is an error. The CI workflow requires browser presence.

The original worker left a real renderer running after it returned. The production
worker now owns Chrome before its first asynchronous launch wait, uses private
per-invocation storage and consumes process/task shutdown before returning a
successful result. The harness independently verifies browser-group absence; its
own emergency cleanup still cannot count as production-owned shutdown. Exact
baseline and controls are in
`docs/tasks/artifacts/signoff_review/browser-production-lifetimes.md`.

The earlier combined qualification passed fifteen integration controls with unchanged
production worker bytes, alongside the separately recorded five production unit
controls. Two real renders succeed across a same-volume runtime-root rename; the
original directory identity and a witness survive, while completed invocation
storage is removed. A linked parent refuses before Chrome startup and preserves
its target. Overlap is held by an explicit origin gate until both live groups and
profiles are observed, including a deliberately delayed second launch.

Origin shutdown is checked by identity. A native control demonstrates that a new
listener can reuse a closed listener's port and even its numeric file descriptor;
a later successful connection does not prove the original listener survived. The
harness consumes the original socket's close receipt as well as its serving task.
The original failed connection's peer was not captured, so its exact cause remains
unstated. All twenty-six final worker/browser groups are independently absent;
the nine earlier failed fixtures remain preserved — see the retirement rule below
for what "preserved" means once a fixture has been retired. Exact results and remaining
boundaries are in `docs/tasks/artifacts/signoff_review/browser-combined-qualification.md`.

### Browser timing and the selected test runtime

The later full checkpoint found that two timing assumptions were too short for
real startup: the navigation deadline could fire before any request reached the
origin, and the overlap test could abandon its second launch. Navigation now has
an explicit arrival witness and a response that remains gated until the worker
returns. For example, a six-second startup delay must still reach the origin before
a thirty-second render deadline; cleanup must finish before the refusal returns.
Overlap keeps worker one's response gated, delays worker two four seconds after
its arrival, and proves both distinct profiles/groups are live before release.
Missing requests, early responses and unconfirmed cleanup still fail qualification.

That stronger deadline witness exposed a separate runtime boundary. Desktop Chrome
started crash reporting/update helpers outside its process group; native pipe
observations showed them retaining stderr after that group stopped. The worker
returned cleanup-unconfirmed rather than claiming success. The observed helpers
later exited naturally. A dedicated repository-local Chrome for Testing 153.0.8010.36
passes the delayed navigation/overlap witnesses and all sixteen integration controls
with the unchanged production worker. The archive and extracted bytes are verified;
this testing build has an ad-hoc linker signature, not verified Developer ID signing.

The result qualifies these trusted loopback fixtures. The pinned launcher below
now supplies the local/CI browser prerequisite under .11.4.3.1.2.5.
Untrusted-content isolation, detached
process containment and aggregate resource limits remain .7.3.2. The source-7e01097
attempt did not pass workspace tests or start PostgreSQL/demo. Exact
results, retained failures and scope: `docs/tasks/artifacts/signoff_review/browser-checkpoint-timing.md`.

### Reproduce tests with the selected browser

`make test` builds the workspace binaries with the lockfile and runs the workspace
tests using Chrome for Testing **153.0.8010.36**. `make check` runs format and strict
lint first. The Rust CI job uses the same browser launcher. Linux and macOS on
x86-64/ARM64 have exact archive size/SHA-256 pins; other platforms refuse.

Both workspace runs pass `--no-fail-fast`. Cargo's default stops at the first
failing test binary, which reached 11 of 94 here and left four crates unmeasured;
`--no-fail-fast` reaches all 94. A command whose job is to report the workspace's
state cannot report it from 11 binaries. A crate-scoped run during development
keeps the default early stop.

Both also build the test targets with `cargo test --all --locked --no-run`
*before* entering the browser launcher, and give the launcher `--timeout 5400`.
The launcher's deadline should bound test **execution**, not a compile: a cold
tree once spent so long compiling inside it that the run was cut off at 78 of 94
binaries, while the same work on a warm tree executes in **1,816.78 seconds**.
The launcher's own default stays 3600 seconds, which is the right bound for the
crate-scoped invocations below — those finish in about 31 seconds.

A completed workspace run under the pinned runtime measures **103 suites, 816
passed, 0 failed, 3 ignored** across 94 test binaries and 9 doc-test targets, in
`real 30m15.757s`. Acquiring the browser is 55.27 seconds of that — download
51.54 s for 191,016,009 bytes, extraction and the binary's SHA-256 0.63 s, the
version check 1.86 s — about 3% of the run, which is why each call keeps its own
verified download rather than a cache.

```bash
# Verify download, installation and version only.
python3 -B scripts/project_env.py python3 -B scripts/ci_browser.py --verify-only
# Exercise only the real browser integration tests after building workers.
python3 -B scripts/project_env.py cargo build --workspace --bins --locked
python3 -B scripts/project_env.py python3 -B scripts/ci_browser.py -- cargo test -p reasonbraid-browse --test browser_roundtrip --locked -- --nocapture
```

Each call requires network access to the official pinned archive. The launcher
creates a private `target/ci-browser/<platform>-*` directory on the repository
volume, verifies the download before extraction, validates internal framework
links and checks the executable's exact version before dispatch. It overrides
ambient `R3_BROWSER_BIN`; there is no desktop fallback. Direct Cargo commands
bypass this setup and do not establish pinned-runtime coverage by themselves.

That last sentence is now enforced rather than advised. The browse test support
reads `R3_BROWSER_BIN` and nothing else, so a Cargo command that names no runtime
**skips** the six real-browser controls instead of qualifying them against
whatever browser the host happens to have installed. Each skip prints one line
naming what went unqualified and the command that qualifies it, through a channel
the test harness does not capture, so a skipped control cannot be mistaken for a
passing one. The remaining eleven controls in that suite — including the injected
escaped-writer refusal and the stalled-launch deadline — need no browser and
always run.

The production worker's own discovery is unchanged: a deployment runs the browser
its host provides. Only the test harness refuses to guess.

Downloads use at most three attempts of300 seconds each. Incomplete transfers,
timeouts and receive failures (curl18/28/56) resume the private regular partial
archive at its exact length after1s/2s waits. Nonretryable errors and refused
ranges abort. A completed transfer still needs the exact pinned size and SHA256;
corrupted resumed bytes never reach extraction or execution. The receipt records
each attempt's offset, limit and exit status, and each child group is consumed
before retry. These recovery paths pass22 focused fault controls. A fresh official mac-arm64
setup also passes on the first attempt, verifying the unchanged archive/layout/
version and consuming both children. This version-only acquisition does not
exercise native retries or qualify rendering/PG/demo. Full checkpoint
qualification remains pending.

Version waits stay bounded to30 seconds; the command default is one hour. For a shorter selected run, insert `--timeout 120` before `--` for a two-minute
command deadline. Shutdown is consumed afterward. The receipt and version log
remain; successful invocations retire their own archive/runtime, while failed
invocations preserve them. Inspect `browser.json` for the selected executable's
root-relative path, archive/executable hashes and exact child phases. A `started`
phase without a consumed result requires inspection, never an assumption of success.

Setup verification is distinct from real rendering. Archive integrity is distinct
from vendor signing, and this test runtime does not establish production isolation
for hostile pages. Full bounds, refusal behavior and qualification evidence:
`docs/ci.md` and `docs/tasks/artifacts/signoff_review/ci-browser-runtime.md`.

### Current checkpoint and database fixture ordering

The later **b0cddfe** checkpoint passes nine local gates, including workspace tests
with the pinned browser, Python controls and both scanners. Its live PostgreSQL
run passes thirteen suites, then fails during `identity_store` fixture cleanup:
a certificate left by node-work tests still references the node being deleted.
The following twenty-six commands and the crash/reconnect demo do not run.
The stopped failed database and its logs are retained; no full checkpoint or
remote-CI success is claimed.

The identity fixture now removes `node_certificates` before `nodes`. A regression
first proves that the real foreign key refuses deleting a referenced node, then
checks that fixture cleanup removes the complete identity hierarchy. All four
identity tests pass both on a fresh database and after all eight node-work tests.
The deployment CA remains intact. Production constraints and API behavior are
unchanged.

These two commands exercise different preconditions:

```bash
# Fresh database: all four identity tests.
python3 -B scripts/project_env.py bash scripts/run_pg_tests.sh identity_store
# Same owned database: real node-work residue, then the identity tests.
python3 -B scripts/project_env.py bash scripts/run_pg_tests.sh node_work identity_store
```

A fresh-only pass missed the original defect. The initial node-plan census found
MCP-listener gaps in fourteen fixtures and a CLI spend-breaker gap. The expanded
census finds dependency candidates in twenty of twenty-five explicit cleanup
plans. Actual producer/consumer tests reproduce listener-state, spend-breaker and
incarnation failures. These are concrete fixture failures; the source/catalog
edge count is not a count of independently reproduced product defects.

A shared test-only checker now validates the entire declared table plan before
any deletion. For example, an otherwise complete tenant cleanup must name its
listener-state dependency even when that table is empty. Dependent tables must
precede parents, including existing cascading/null/default effects. Unsupported
table shapes, cross-schema dependencies and cycles refuse; unrelated rows stay
outside the declared plan. Callers must use the existing ownership-verified pool
and exclusive fixture access. A later SQL error retains its cause and may leave
earlier deletes committed; this helper does not promise atomic rollback.

```bash
# Five live plan controls plus the three existing ownership controls.
python3 -B scripts/project_env.py bash scripts/run_pg_tests.sh pg_guard
```

All eight checks pass. Fourteen node-fixture plans now use the checker, including
the identity and CLI fixtures. They name `mcp_listen_state` before `tenants`; the
CLI also names `spend_breakers`. Existing resource cascade effects are now explicit:
`claim_assessments` and `derivations` precede `evidence_snapshots`, which precedes
`resource_references`. Each fixture keeps its prior table order and unrelated
state policy, including the identity fixture's preserved deployment CA.

```bash
# Real listener residue followed by the repaired identity fixture.
python3 -B scripts/project_env.py bash scripts/run_pg_tests.sh mcp_listen identity_store
```

The real listener→identity and selected spend-breaker→CLI sequences pass. The
broader caller run exposed a separate application defect: participant removal
returned 403 for an authorized administrator because the handler supplied a thread
target to the tenant-administration action. The exact original fixture reproduced
that refusal on a fresh database. `SIGNOFF-REPAIR.11.4.3.1.2.8` now corrects the
server target; all six invitation tests and adjacent authority/command tests pass.
The companion CLI scope correction is `.2.10`: removal requests administrative
scope while ordinary thread delegation stays narrow. The historical fixture census
is preserved: all fourteen cleanup callers completed and twelve whole suites passed;
no complete affected-suite or full-checkpoint pass is claimed. Profiles exposed
a separate fixture-clock failure: its fixed expiry date preceded newly created
snapshots, so the expected tombstone was not due. Original-fixture reproduction
and database-time predicates confirmed that mistake. The `.2.9` repair derives
cutoffs from recorded creation times, as described below. The six partial plans
under `.2.7.3` now declare their required dependency tables explicitly. Remaining
adoption/coverage `.2.7.4` precedes the full checkpoint.
The MCP producer above is an internal durable-state test, not MCP-wire or agent
qualification. Native executable startup delays have separate diagnostic ownership
under `.11.2`. Evidence: `docs/tasks/artifacts/signoff_review/identity-fixture-cleanup.md`,
`docs/tasks/artifacts/signoff_review/fixture-cleanup-plan-check.md` and
`docs/tasks/artifacts/signoff_review/node-fixture-cleanup.md` and
`docs/tasks/artifacts/signoff_review/participant-removal-authority.md`.

The six formerly partial fixtures are cards, quota, classification, mcp_listen,
federation and quarantine. For example, removing a role requires first removing
incarnations that reference it; removing a node requires its certificate, key and
lease children first. Each fixture now names those required dependencies, keeps
its original table order and leaves the deployment CA outside its deletion list.
The checker verifies the whole declared plan before the first deletion; it does
not silently add tables to the requested scope.

The source census covers the original 25 literal-array DELETE plans. All 25 now
use checked cleanup, including regions, allowlist, rls, mcp_write and the MCP
crate's internal fixture. Four of these final five plans already deleted resource
evidence through CASCADE; they now explicitly name claim_assessments, derivations
and evidence_snapshots before resource_references. Their existing deployment-CA
deletion policy stays intact. RLS keeps its five-table event/outbox scope; it does
not gain tenant or node deletion. Every original feature assertion stays intact.
Other direct SQL shapes and relationships without FKs are outside this census.
The helper is test-only, including its MCP import; this does not qualify MCP wire
transport or an AI agent workflow. Reproduction and coverage evidence:
`docs/tasks/artifacts/signoff_review/fixture-plan-coverage.md`.

For example, exercise the final consumers against actual predecessor residue:

```bash
python3 -B scripts/project_env.py bash scripts/run_pg_tests.sh node_work rls regions allowlist mcp_write mcp
```

The runner uses an owned disposable database. Its cleanup validates each fixture's
explicit scope even when dependent tables are empty. Keep a failing database and
its receipts for diagnosis; a passing selected run does not replace the complete
pre-push checkpoint. Earlier partial-plan failure baselines remain recorded in
`docs/tasks/artifacts/signoff_review/partial-fixture-cleanup.md`.

### Retention fixture time

The retention/freshness test uses each snapshot's stored creation time. It no
longer assumes a fixed calendar date lies beyond a newly created row's lifetime.
The existing retention behavior exercised in the disposable database is:

| Class | Automatic expiry threshold measured from creation |
| --- | --- |
| temporary | More than one day; exactly one day remains live. |
| standard | More than thirty days; exactly thirty days remains live. |
| audit | No automatic TTL in the current implementation. |

For example, a temporary snapshot created at instant T remains live when the
fixture submits T + one day. Submitting one microsecond later tombstones that row;
repeating the same expiry request changes no rows. The standard snapshot remains
live until its own thirty-day threshold is passed. Audit state remains unchanged
through both finite expiries and the later observation.

A tombstone retains the snapshot metadata and records its deletion reason.
The existing same-content replay updates refreshed_at while retaining created_at;
it does not reset retention age. A replay only ever lands on a live row: the same
content acquired after its row was tombstoned is a new row, with a new retention
age (see *What a tombstoned snapshot refuses*). The freshness horizon is separate from
retention, and it is each tenant's own (see *A tenant's own freshness horizon*). The
focused fixture preserves its freshness-list, license and replay assertions and
checks exact rows/counts at expiry boundaries.

Run these controls in the owned disposable PostgreSQL environment:

```bash
python3 -B scripts/project_env.py bash scripts/run_pg_tests.sh profiles
```

The boundary controls above drive the sweep directly rather than over HTTP,
because the caller's clock is no longer a wire field: expiry authority, scope and
the caller clock were repaired under SIGNOFF-REPAIR.7.4.3 and are described in
"Who may run the retention sweep" below. Every assertion these controls make is
the one they made through the route. A re-acquisition refreshes the citing
tenant's own freshness horizon (*A tenant's own freshness horizon*, below).
Retiring a stored object whose snapshot row was never written remains open
under SIGNOFF-REPAIR.7.4.12. Evidence:
`docs/tasks/artifacts/signoff_review/retention-fixture-clock.md`.

## Public repository and publication checks

This project is public and must remain public. The director confirmed that the
earlier private-repository instruction was wrong; README, ADR-001 and their
companion guidance now reflect the correction. No visibility change is needed.
Name/package/domain and release qualification remain separate requirements.

Repository commits, branches, issues and pull requests are public. Confidential
security reports and pre-disclosure work require a separate private channel or
workspace arranged with the accountable owner; see `SECURITY.md`. Do not rely on
public Git to provide an embargo or make this repository private for that purpose.

The December 4 publication audit found 515 generated blob versions across
six paths in the unpublished range. The checkout tip is source-only. Those
older objects would still become reachable after a normal fast-forward.
The director instructed us to preserve history and authorized one fast-forward
with the audited legacy blobs. The pre-push hook checks the exact authorized
prefix and scans subsequent commits for generated artifacts, including files
removed before the tip. The December 6 fast-forward to `e8c7e202` consumed the
authorization. Both follow-ups used the ordinary hook and complete local
checkpoint. GitHub passed every check on `c5ce8880`.
[GitHub publication check](https://github.com/rdje/reasonbraid/actions/runs/47674502025)

The December 4 checkpoint on `eb91c5cd` built the workspace and stopped at strict
Clippy on the node's source cleanup predicate. The repair preserves the same
custody decisions and uses a `matches!` expression. The next checkpoint on
`9f3ab05b` reached test targets and surfaced further strict lint failures.
The test repairs preserve the assertions and the publisher fixture's wait.
The full workspace lint command passes after these repairs. The clean checkpoint
on `b2f8f237` then reached the full Rust test suite. Its 15 failures have focused
repair tasks, beginning with fresh journal tests that still expect schema 19.
The current journal applies schema 20. After these repairs, `38256606` passed
all 132 Rust targets and stopped at the Python collector comparison. The
focused repair checks the source-only baseline and original repair guards
against their reviewed revisions. The complete checkpoint and schema export
passed before the December 6 fast-forward.

The visibility question is resolved. The earlier checkpoint's format/dependency
passes, two redacted history-scan findings and deliberately interrupted Clippy
result retain their historical status. Later commits repaired the remaining
history-scan and browser prerequisites. The ordinary follow-up qualification
is recorded above. See
`docs/decisions/2026-09-09_public-repository-policy.md` and
`docs/tasks/artifacts/signoff_review/publication-precondition.md`.

## Permanent status and dated history

The repository's `LIVE_STATUS.md` starts with its permanent **Current status**
section and complete progress table. Add each dated repair entry below that
section. Older dated entries may rotate into named Git history; the current
snapshot remains in the file. Recoverable history alone does not preserve a
current status page.

For example, inspect the layout and the derived retirement before writing:

```bash
python3 -B scripts/rotate_changelog.py --ledger live-status --check
# Supply the same owning leaf for preview and apply.
python3 -B scripts/rotate_changelog.py --ledger live-status --plan YOUR-TREE.1
python3 -B scripts/rotate_changelog.py --ledger live-status --apply YOUR-TREE.1
```

A missing, duplicated or misplaced Current status section/table produces
`LEDGER-STATUS: REFUSED` and leaves the file untouched. Restore the authoritative
section or move its complete bytes above all dated entries, then check again;
keep every area and its evidence unchanged unless the owning task has qualified
a status change. Apply also checks that its candidate preserves the complete
section before writing. Size ceilings and the derived runway remain unchanged.

Freeze and verify the rotation before adding its new dated maintenance entry.
The footer names the exact authored blob with
`git --no-replace-objects cat-file blob BLOB # LIVE_STATUS.md`, alongside its
full SHA-256, byte, newline and dated-record counts. Use the checked reader
described in [About this book](about.md) to verify those facts before emitting
the original bytes. Legacy commit notices remain readable through their declared
blob even when the old commit address is unavailable. Keep the frozen rotation
proof separate from the later entry, and check runway again after adding it.

The producer captures HEAD once and resolves the regular committed ledger entry
from that immutable commit. It reads the selected blob as raw UTF8 bytes,
preserving newline bytes, and checks object type, complete size and Git content
identity before deriving the notice's SHA-256/line/record facts. Source reads
share the reader's 2 MiB bound and fixed read-only Git commands; failed,
unavailable or corrupt sources refuse before a plan or write proceeds. A later
HEAD advance cannot mix one object's address with another object's bytes.

Plan and apply require their explicit owning task-tree leaf. Omitting it returns usage
status2 before history lookup or any write; no historical task is silently
assigned as the new rotation's owner. The owner's text contributes to the
rendered footer size, so use matching source, history metrics and ownership
when comparing preview with apply.

Every byte being retired must occur in the named predecessor, including record
bodies, intervening prose, the replaced old notice and newline bytes. Matching
headings alone are insufficient. Edited records may stay in the retained prefix;
if an edited older record or notice would be removed, plan and apply refuse with
`complete retired source bytes` and keep the file unchanged. Commit the authored
edits before trying their rotation.

The changelog follows the same ordering: `--plan LEAF` and `--apply LEAF` select
it unless another ledger is named. Both use the complete new notice, including
ordinal, predecessor identity, record counts, owner and final newline. Planning
chooses the first whole-record cut whose rendered output meets the derived
target; growth can require another record and shrinkage can allow an earlier
stop. The reported byte size and headroom match apply for the same inputs.
An impossible target refuses with `actual rendered headroom`, preserving the
source and newest entry. Apply independently rechecks the projection and target
before writing. Preserve the whole-file reconstruction proof before adding the
maintenance entry.

The focused controls cover failed inputs, ordinal continuation, source/target
refusals and a valid whole-section/whole-file reconstruction.
The guard validates placement and preservation; the status values themselves still
need their recorded evidence. For a real rotation, independently compare
retired records against the named Git predecessor and reconstruct the whole
precurrent file. A ledger with zero or one dated record refuses plan/apply with
`LEDGER-ROTATION: REFUSED`: rotation needs an older record to retire while keeping
the newest entry. Its valid current snapshot can still pass the ordinary check.
Details: `docs/decisions/2026-10-06_live-status-is-permanent-rotation-content.md`
and `docs/decisions/2026-10-06_small-ledgers-refuse-unsafe-rotation.md`.

## Finding project decisions

Search `KNOWLEDGE_MAP.md` for question keywords, then follow its record link:

```bash
rg -n -i 'documentation|workflow' KNOWLEDGE_MAP.md
```

Decision records and promoted knowledge notes can declare searchable questions
with an inline field:

```text
answers: Why does this command use the local launcher?
```

Or use a contiguous indented list, including in a metadata front matter block:

```text
---
answers:
  - Which workflows preserve existing commands?
  - How are documentation failures reported?
---
```

Deeper continuation lines join the preceding question. A blank line ends the
list; older prose sections and records without question metadata keep their
filename links. Edit and stage the source record; the commit hook regenerates
the entries from staged content. The curated subsystem description in
`knowledge-map/subsystems.md` also comes from the index, with its HTML comments
stripped. Staged content can render before a physical working file exists;
unindexed working sources are omitted. Stage those source changes before
regenerating the map.

## Persistent diagnostics and handoff

Before selecting another task or ending a session, consume verification jobs
and close any owned persistent diagnostic runtime through its documented
lifecycle. Run the repository's native process census afterward:

```bash
bash scripts/check_no_background_jobs.sh
```

A read-only query can leave a live runtime behind. In the qualified October 21
case, four idle computer-use kernel/workers remained after a UI inventory and
made the unchanged census refuse handoff. The tool's reset lifecycle closed all
four, left no replacement runtime and restored `handoff: OK`. No app/tab-close
command, blanket signal or checker exclusion was used; the committed source
and verification evidence stayed exact. Establish ownership before retiring a
helper, preserve a failed census, and recheck closure with native visibility.
Method: `docs/decisions/2026-10-21_read-only-diagnostics-still-need-runtime-closure.md`.

An empty classification establishes handoff only when inspection works. The
checker requires successful process and open-file reads, its own process row
and a known open repository file before accepting an empty result.

| Exit | What to do |
| --- | --- |
| `0` | No blocking project work was found by the qualified census. |
| `1` | Consume or close the identified owned jobs, then recheck. |
| `2` | Correct the command usage; `--help` describes the options. |
| `3` | Inspection is **UNVERIFIED**. Job state is unknown; rerun with authorized process visibility before declaring handoff. |

For example, a restricted context that cannot run `ps` now returns `3` and
prints `handoff: UNVERIFIED`, even if its failed read produced no processes.
An actual project file holder still returns `1`; after that holder is reaped,
a qualified empty census returns `0`. The self-test closes its owned probes
even when inspection fails. No permission or host-policy change is automatic.

The repair passes12 focused controls and the real-process self-test. The same
final controls expose10 intended failures on the original checker. Native and
restricted observations also bracket one actual holder: native blocks it,
restricted execution returns `3`, and native clears after it exits. The census
retains its documented user/handle/command scope; consume known job outcomes
before checking. Reproduction, the historical false-green and evidence limits:
`docs/decisions/2026-10-22_handoff-census-requires-process-visibility.md`.

## Periodic compiler artifact cleanup

The director's October 25 disk-note review retires a qualified subset of compiler
output. It removes 172,669 single-link files under debug/deps, totaling
124,117,564,844 logical bytes. Exact residue retains 2,903,536 entries. Before/after
protection agrees on 128,407 identities and 119,588 regular-file hashes, including
the pinned extraction worker, retained diagnostics, current references and native
evidence. The managed Git worktree remains clean and registered.

At the measured checkpoint, debug's allocated size falls from 233,731,928 to
112,177,540 KiB, a 115.9 GiB decrease. This is distinct from logical file lengths
and exclusive physical recovery. Seven retained roots have unchanged allocated
totals: incremental, release, the mutation worktree, gateway probes, PG evidence,
dependency stores and the API-reference cache. Observed available volume space
increases from 2,292,000,000 to 2,412,000,000 KiB; shared APFS space and other
activity prevent attributing that entire delta to this operation.

Keep the entire incremental tree and shared deps files: the first attempted
incremental freeze correctly refused hardlinks. A native same-device/inode pair
confirms the two roots overlap, so separately measured subtree totals cannot be
added as recoverable space. The checkpoint uses accepted cold-cache rebuilding,
full frozen-manifest validation and a fresh native inactivity census; it is not
a general automatic cache cleaner. Fourteen filesystem controls, five native
wrapper controls and thirteen actual receipt faults qualify the bounded operation.
Failed preparations and original unknown outer exits remain separately preserved.
Commands, exact custody and limits are in
`docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/README.md`.

Review generated artifacts about once per day. Check `release`,
`debug/incremental`, and `debug/deps` in both the current `target/cargo-build`
layout and the legacy `target` layout. Include top-level `target` logs and
binaries and Python bytecode under `scripts/` and `deploy/`. Record a
zero-removal review when no verified deletion candidates remain. Find the
latest result in
`docs/ARTIFACT_CLEANUP.md`.

The December 14 review removed 33,525 uncited single-link compiler files
and 425 empty directories. The removed files total 56.72 GB in logical
size. Native allocation scans counted 56.47 GB less across the checkout,
including the operation's retained local output. This measurement reports
checkout allocation. Physical recovery on the shared APFS volume can differ.

The running mailbox binary stayed outside the selection. The guard pinned
that exact executable and required every eligible parent handle and all
compiler processes to clear before removal. Verification checked 4,541,916
retained entries, 339,584 protected identities and 326,065 protected file
hashes. The live mailbox remained ready with its original executable.
The owning record is `GENERATED-ARTIFACTS.5.8.14.1`.

The December 13 review removed six disposable host app preparation test
directories containing 15 files. The previously approved watcher app and
both compiler layouts were preserved.

An empty diagnostic file qualifies only when its producer is known, the
fixture is complete, the file has no open handles, and no retained record
cites it. Verify the selected files are gone and nearby evidence is intact.
For Python bytecode, verify that each selected file is ignored and has a
tracked source in this checkout. Check that the selected files are gone
and regenerate a representative cache file under a disposable `target/`
directory.

The December 7 sweep removed reproducible data from 32 stopped PostgreSQL
fixtures, three pinned Chrome archive and runtime copies, and 141 duplicate
mdBook success logs. The affected directories and files accounted for 3.53 GB
less allocated space. The selected fixtures' retained evidence verified exactly.

The same day, a separate guarded compiler sweep removed 58,340 files and 389
empty directories from the current Cargo debug tree. The removed files total
58.44 GB in logical size. Identical native allocation scans recorded 58.55 GB
less space in `target/` during that pass. Across both passes, `target/` went
from 423.36 GB to 361.47 GB of allocated space.

The compiler sweep checked every selected path's absence, 4,370,141 retained
entries and the bytes of 313,216 protected files. It kept the shared compiler
files, mutable VM disks and registered worktree. The owning record is
`GENERATED-ARTIFACTS.5.8.7`.

The December 6, 2026 compiler review removed 101,162 unshared compiler files and
939 empty directories, totaling 210.95 GB in logical file size. Identical
native allocation measurements put `target/` at 530.63 GiB before and
334.19 GiB afterward, a 196.44 GiB decrease. The verification checks every
selected path's absence, 4,260,802 retained entries and the bytes of 349,456
protected files. The local publication checkpoint and schema manifest
remain available. The owning record is `GENERATED-ARTIFACTS.5.8.4`.

The existing removal guard uses a shared compiler-free window for its final
validation and unlink. Peers can continue other work and resume their compiler
jobs as soon as removal exits. In the December 6 run, the process reached
815 MiB maximum resident memory. Residue and allocation measurements continued
after release.

The November 24, 2026 director-requested compiler cleanup covers six declared
legacy/current deps and incremental roots. It removes 40,593 uncited single-link
compiler files and 402 empty directories, totaling 85,586,574,763 logical bytes.
The same single-traversal allocated-size scan observes target fall from
374,650,156 to 291,265,732 KiB (357.3 to 277.8 GiB), a 79.5 GiB decrease.
This includes local operation-output overhead; exclusive APFS recovery is not
claimed. Keep logical lengths and allocated blocks distinct.

Exact residue preserves 3,690,792 entries. Named protection agrees before/after
on 319,994 identities and 307,094 file hashes. Current controls pass 27 top-level
tests plus 13 nested refusals; a fresh native guard observes no compiler or
legacy/current cache handle before identity-checked removal. Cited files and
subtrees, hardlinks, logs, unknown types, protected evidence, runtime/assets and
the registered worktree remain. The public dry guards retain all 407 PostgreSQL
and 40 browser/console fixtures. This first operation is compiler-only; the
separate browser reduction below completes the requested bounded review.

The exact outcomes belong to `GENERATED-ARTIFACTS.5.5.1`; commands and boundaries
are in `docs/tasks/artifacts/peer-collab/cleanup_2026_11_24/README.md`.
The overwrite-only clock is `docs/ARTIFACT_CLEANUP.md`; raw reports stay ignored
on the repository volume. Subsequent affected Cargo builds recreate cold outputs
through the canonical locked commands and need fresh RAM admission.

The same day's remaining-payload review reduces eleven uncited, completed
`ci-browser` workspaces. Each selected archive matches the current public pin;
every runtime member byte, mode and internal symlink matches the validated ZIP,
with no extra file. One actual public extraction regenerates all 680 entries.
Fresh native checks find no recorded ID in use or workspace handle before
no-follow, identity-checked removal. The 3,872 removed file/link entries and
3,630 empty payload directories total 6,233,694,797 logical bytes.

Original receipts and version logs remain byte-for-byte, all 115 workspace names
stay, and nine cited plus three historical running payload roots stay whole.
Browser allocation falls from 10,860,120 to 4,760,268 KiB (5.8 GiB). The final
whole-project scan observes target at 285,164,764 KiB (272.0 GiB), an 85.3 GiB
decrease across the two operations, including operation-output overhead. These
are allocated-size observations, not exclusive physical recovery on APFS.

Large mailbox and Worker fixtures retain writable post-run guest disks, original
journals and diagnostics; current/cited gateway artifacts and the registered
worktree also remain. The cleanup does not establish an immutable source for
that state. Commands and limits remain in the dated recipe above; actual results
are recorded under `GENERATED-ARTIFACTS.5.5.2`. No browser execution, new network
acquisition, provider/VM test, full CI or historical replay is claimed.

Daily review uses the guards in
`docs/tasks/artifacts/peer-collab/cleanup_2026_11_08/README.md`. The current
cleanup clock and receipt pointer live in `docs/ARTIFACT_CLEANUP.md`.

The December 15 review retired two private loopback stores left by a
failed shutdown test. The saved fixture bindings identified both stores.
The cleanup verified the original launcher and listener departures, all
four closed ports and the absence of file handles before removal. Both
store paths are now absent. See `GENERATED-ARTIFACTS.5.8.14.3`.

At the December 14 stopped handoff, `target/` allocation went from 359.92 to
79.73 GiB. The cleanup removed verified Rust compiler output and 167 synthetic
mailbox test disks, plus rebuildable browser and PostgreSQL test payloads. Each
retired compiler hardlink group was fully accounted for. The registered mutation
worktree, cited evidence, test inputs and retained service database were preserved.
Subsequent builds regenerate compiler output through the standard Cargo commands.
Fresh mailbox test preparations regenerate the scratch disks from their fixture
inputs. See `GENERATED-ARTIFACTS.5.8.14.2` for the checks and measurements.

The December 16 cleanup reduced `target/` allocation from 189.34 GiB to 76.53 GiB.
It removed verified compiler outputs from the checkout and its registered mutation
worktree, four inactive browser payloads and two stopped PostgreSQL payloads.
The installed `rb`, retained instance storage and cited fixtures passed their
preservation checks. `.project-data/` measured 3.75 GiB before and after. The
normal locked Cargo build regenerates the removed compiler outputs. See
`GENERATED-ARTIFACTS.5.8.14.4.2` for the allocation and residue results.

The December 3 review found no eligible legacy compiler files or reducible
browser and console payload. The scoped PostgreSQL reducer removed 12,616
PGDATA files totaling 411,092,175 logical bytes from eight stopped fixtures
in the main checkout. All eight directories remain. The logs, runner
receipts, and configuration were among 99 preserved files verified by SHA-256.
Each fixture now has a `retired.json` listing its removed payload. The
follow-up dry run found zero eligible fixtures in the main checkout.

The October 31, 2026 director-requested deps-only compiler
retirement removed 10,830 single-link compiler files, totaling 14,224,731,881
logical bytes. Native single-pass allocated-size scans observed target fall from
223.5 to 210.4 GiB, a 13.16 GiB decrease. Logical lengths and allocated blocks
are different quantities; exclusive physical recovery on APFS is not claimed.

Exact residue preserved 3,078,983 entries. Before/after named protection matched
238,833 identities and 228,056 regular-file hashes, including both October30/31
mailbox evidence families and the pinned worker. Seven measured retained roots
have unchanged allocated totals: incremental, release, the registered worktree,
gateway probes, PostgreSQL evidence, dependency stores and the API-reference cache.

The public PostgreSQL dry census reports44 eligible clusters and321 protected
clusters. This compiler-only operation retained all365 fixtures, including the
eligible failed-run evidence. It found no strays within its documented depth2
main/worktree scan. Required Rust roots contain10334 incremental `.bin` files,
all retained; release/deps contain no `.bin` or `.log` matches. All2610 top-level
log/bin entries were retained as well.

Nineteen focused filesystem/binding controls passed. The fresh native guard
observed zero compilers and debug handles before unlinking. An overlapping
read-only residue check correctly refused the shared operation lock; its later
serialized retry passed, with the refusal preserved. Size and residue scans ran
independently after deletion; no second retirement occurred. No blanket Cargo
clean or other-repository write occurred. The owning record is
`PEER-COLLAB.4.4.11.1`; commands, custody and limits are in
`docs/tasks/artifacts/peer-collab/cleanup_2026_10_31/README.md`.

The earlier October 25, 2026 sweep
found no eligible PostgreSQL retirement: all 303 retained clusters were cited
evidence or already reduced to receipts. Independent before/after inventories
and preserved input hashes agreed, so zero paths and zero bytes were removed.
The current adjudication proof and complete archived API/book also retained all
2,472 protected identities, including 2,201 regular-file hashes. Six legacy
input hashes and FIFO metadata stayed unchanged without reading FIFO contents.
Independent inventories agreed on 10,777 incremental compiler `.bin` components
and 2,608 top-level logs; these were kept without a qualified deletion disposition.
The later deps-only retirement above preserves the entire incremental tree.

Keep diagnostics and failed-run fixtures until their owning task has established
a safe disposition. An old
`.bin` file alone is not disposable evidence: incremental compiler sessions contain
related cache components and may be in use or shared by hard links.

The checkpoint cleanup qualified the exact installed macOS compiler, preserved
every newest finalized session and excluded young, partial, working, hard-linked
and evidence-dependent data. Native controls verified both shared and exclusive
cache locks against actual compiler collection and successful later execution.
Only a frozen, identity-checked set of whole obsolete sessions was removed under
exclusive locks, after a native inactivity census.

That operation removed 645 sessions / 1,984 files / 5,116,558,334 logical bytes.
Immediately after removal, the remaining cache metadata and 3,545 inspected
source/diagnostic hashes were unchanged. Zero-byte session locks remain for the compiler to collect. Logical
bytes do not establish physical disk space recovered on a cloning filesystem.
This was a qualified maintenance operation, not a general automatic deletion
command. Recheck compiler/platform locking before repeating or broadening it.
See `docs/tasks/artifacts/signoff_review/compiler-artifact-disposition.md` for
selection, refusal conditions, native controls, exact residue and workflow evidence.

## Extraction test input ownership


The **ec8df08** checkpoint next stops at two PDF tests: zero chunks instead of
one, and a JavaScript-bearing fixture unexpectedly accepted. Eight other gates
pass; PostgreSQL/demo never start. An unchanged extractor rerun receives another
test's outer.zip. The exact old helper then reproduces three native-clock filename
collisions among 32 simultaneous writers. Original checkpoint paths are missing;
passing isolated/instrumented reruns do not erase the failures. Exclusive
repository-local unit/stdio inputs are repaired under .11.4.3.1.2.12, with all
original parser assertions preserved. All twelve selected tests, strict lint/format
and three independent locality cases pass. The analogous server input risk has concrete
next repair owner .7.3.3 before checkpoint resumption. See
`docs/tasks/artifacts/signoff_review/extraction-fixture-ownership.md`.

From the repository root, run the extraction controls:

```bash
python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-extract --all-targets -- --nocapture
```

Each fixture owns an exclusively created 0600 file under `target/extract-tests`.
The helper derives that path at runtime, checks its parent directories stay on the
repository volume, and never falls back to a home or system temporary directory.
An existing candidate is skipped without changing its bytes. Tests keep inputs
through their assertions, remove successful inputs only after checking identity,
and print a repository-relative retained-input path on panic. If an input path
has been replaced, cleanup refuses to remove the successor. Investigate retained
failures before any exact, ownership-proven artifact retirement.

For example, two concurrent PDF fixtures must retain separate paths and exact
source bytes until both owners finish. A pre-existing file or symlink must survive
a candidate collision. The permanent controls also cover 32 simultaneous owners,
assertion failure and a replaced path. These are fixture guarantees in a controlled
repository workspace. They do not qualify hostile concurrent directory changes or
the server's still-pending production R2 input/worker isolation boundary.
