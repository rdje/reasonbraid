---
answers:
  - How does a retirement writer retain its administrator's liveness?
  - Which guards does a foreign administrator's role retirement acquire?
  - How are pre-admission retirement refusals mapped without a forged receipt?
---
# Role retirement retains its administrator's coordination

- Date: 2026-10-06
- Work unit: REASONBRAID-REPAIR-0738
- Owner: `PEER-COLLAB.4.3.2.2.2.3.20.2`
- Status: bounded writer repair qualified:309 PostgreSQL tests, strict all-target lint and library verification pass; remaining writer/settlement census separately owned.
- Base: `181645a142093fa7bc8e169557dcb732f0beb2bc` (R0737).
- Requirements: ROADMAP4.1–4.5/8.1/10.5/10.7, ADR015 and canonical tenant-authority transaction order.
- Qualified original defect: `docs/decisions/2026-10-06_role-retirement-can-outlive-its-foreign-administrator.md`.

## Retained writer contract

Minimal principal routing moves from the API-local recruitment module to
`crates/reasonbraid-server/src/authority/principal.rs`. It retains the two
identity-only queries for a role's enrollment and recorded-retirement tenants,
and the complete target/enrollment/retirement scope set. It decodes no foreign
policy. Open, close and role retirement share it; storage failures remain typed
guard errors and retain their database cause through the API mapping.

For a Role caller, the retirement writer first reads those IDs under the target's Shared guard.
It then opens a new complete context with the target Exclusive and each other
principal scope Shared. The canonical owner sorts and merges strongest modes
before domain locks or authority evaluation. Target and principal coincide for
self-retirement, so Exclusive remains the final mode. At most three distinct
scope IDs are collected here, within the canonical eight-scope ceiling.

Both contexts spend one 15-second operation budget, including pool acquisition,
waits and each commit acknowledgment. Each context's lock/statement ceilings
remain bounded by the canonical 5/10-second limits and its remaining total.
There is no guard upgrade, automatic retry or enlarged authority.

Under all retained final guards the writer freshly reads the route, refuses an
enrollment change or newly uncovered scope, and checks role retirement before
TenantAdmin admission. Fresh database time is sampled after those waits. An
earlier A action retains the caller's B Shared guard until its own commit, so
B's Exclusive retirement orders behind it. A queued A action freshly refuses
the already retired caller before admission.

Private `RoleRetireError` distinguishes retired principal, changed routing and
canonical transaction failures. The first two abort with403 unauthorized or409
invalid_transition, without an authorization receipt or effect. The API uses
the same retired-principal response as its early middleware. Transaction errors
keep their original storage/deadline and unconfirmed-commit mapping; a failed
commit acknowledgment is never described as rollback and is never retried.

Existing committed results keep their contracts: authority denial records its
admission, reason validation follows eligible admission, missing/foreign targets
share404 and a refused effect, repeated retirement returns409/no-op, and a new
retirement atomically records retirement, tenant-bound grant/certificate revocation,
waiting-work quarantine, one epoch increment and its coupled applied effect.
Human principals preserve their direct, single-context target Exclusive writer;
no implicit membership requirement
is added for principals whose role route is absent.

## Controls and qualification boundaries

Four R0737 controls are promoted to ordinary
`crates/reasonbraid-server/tests/support/admin_role_retirement.rs`. The queued
control now holds A Shared: the initial routing context can finish, while the
final Exclusive writer must wait after middleware. It therefore exercises fresh
liveness in the complete final context. The earlier-action control retains its
scoped actual A administrative-effect INSERT and actual B-writer blocker check.
The immutable original producer remains unchanged at its named older base.

Two additional ordinary controls exercise strongest-mode same-tenant
self-retirement (including revocation of the selected admin grant), and blank,
oversized and control-character reasons that each commit only the eligible
admission. All six new controls and the eight existing retirement tests now
pass in the final actual PostgreSQL harness. All ten final PG suites pass309;
strict all-target lint and library verification also pass, as recorded below.
Results are not inferred from source.
The existing retirement tests cover target privacy, repeat/no-op, absent admin
authority, node/certificate/work behavior and normal post-commit settlement.

The controlled foreign roles have no thread seats or pending invitations.
Qualification of the administrative commit does not establish the principal's
lifetime through later thread settlement. `.20.3` owns that path and the remaining
administrative writer/caller census. Changed-routing rejection is conservative
source behavior; no runtime route-mutation qualification is claimed here.
Missing-route compatibility is preserved in source, not promoted to a new
public issuance guarantee. G6/G7/G8 and the standing status do not advance.

## Evidence custody and historical checkpoints

The following attempt and progress records describe what was known at each
checkpoint. They retain negative and incomplete results; the final corrected-source
qualification below states the current result. A historical pending checkpoint
is not a current claim that its already-consumed runner remains alive.


Master: `target/peer_admin_role_repair_proof.json`. Before actual verification,
362 scoped compiler inputs are frozen in
`target/peer_admin_role_repair_source_bank` for attempts1/2, including the new shared router and
ordinary fixture; ten historical qualified producers remain byte-exact. This
does not claim a complete transitive dependency bank. Full captures are saved
and pinned, with declared input/producers comparisons, before interpretation.
The installed toolchain is a read-only OS/toolchain input; generated stores,
test clusters and diagnostics derive the repository root on its volume.
Actual results and native teardown must be consumed before closing this leaf.

The first bounded compiler sample consumes wrapper0/child-15 at its six-second
ceiling, with no complete stack file. Its125B diagnostic says symbol processing
was pending, not what blocked compilation. Exact raw and receipt remain in the
repair master; P2 `.16` retains the whole-delay root-cause owner.

A second bounded sample also consumes its child with -15 after30s, without a
complete report. A narrowly filtered OS-log query returns only its own invocation.
The installed documented target-only/noText spindump refuses77 because live
sampling requires root; no report is produced and no root authority is obtained.
Full compiler FD census captures its open displaydoc artifact and mapped
serde_derive; this does not identify a blocked syscall or its operand. No
automatic approval-review rejection occurred. Those diagnostic tool sessions are consumed; the later LLDB helper correction
below documents its separate group. The actual PostgreSQL/compiler job remains
in flight.

Attempt1 is interrupted and consumed130 after15m at the compiler boundary.
The final109B command contains only the compile line: no runtime qualification.
All362 source inputs and ten producers remain exact;420B full outer/327B receipt
are pinned. Native13 observed PIDs and12 groups are absent,51710 refuses61 and
no postmaster.pid remains. Stopped `target/pg-tests/run-7b1qtuf2` is retained.
Full custody: `target/peer_admin_role_repair_attempt_1_proof.json`. One identical
native retry follows without source, permission-mode or compiler-option change.

Attempt2 native descriptor state maps additional macro libraries and exposes
FD9/schemars_derive rather than attempt1's displaydoc. This establishes a later
loading state, not the blocked syscall/operand or a retry-induced cause. A
bounded LLDB child times out at attachment (-15), with no attach/backtrace/detach
acknowledgment; its PID/group are absent and the compiler is S, with no stopped
T state observed. No init scripts, external symbol lookup or off-volume module
cache were used. Native thread/FD censuses consume0 and are pinned; the thread
output supplies no symbolic wait channel. Runtime results remain pending.

## Bounded debugger cleanup correction

A second scoped OS-log query identifies helper94753 attempting task_for_pid on
this compiler90155. Native observation shows the helper still live after17m,
parent1/group94753, with the actual `debugserver --native-regs --setsid --fd=7`
argv. The temporary wrapper terminated LLDB's group94752 and wrongly assumed
its helper shared that group. The first parent-group absence check did not
establish helper absence. This finding is owned and corrected in `.20.2`.

After checking the exact native helper argv and group again, SIGTERM is sent
only to group94753. Native PID/group absence is proven; no helper exit code is
invented because it is no longer a direct child. The compiler remains S at
23:06; it and system services receive no signal. Full cleanup custody:
`target/peer_admin_role_repair_attempt_2_debugserver_cleanup.json`. Future
bounded debugger probes must record their helpers' groups while the parent
is alive and close all of those owned groups. This is a qualified per-probe
cleanup correction, not a general debugger or handoff-checker census.

The same retry compiler's FD9 subsequently changes from schemars_derive to
time_macros, with additional mappings and a complete36289B snapshot. This
confirms loading progress between observations, without identifying the blocked
syscall or whole cause. Scoped source362/ten producers remain exact. The
repository volume capacity observation reports available space; it supplies
no attribution of the loader delay. The existing P2 `.16` owns that cause.

## Attempt2 retirement checkpoint — adjacent checks then pending

Attempt2 builds the retirement target in24m51 and runs14 tests in90.88s:
14 passed,0 failed/ignored/filtered, with no compiler warning. Complete23419B
capture `target/peer_admin_role_repair_attempt_2_retirement_saved.log` has
SHA256 `d886a284f0583622c3e9c6a893a0424f5beb8a4f7db8d5f86602a2c0fcbabb88`.
All362 declared inputs and ten producers match before interpretation.

Queued A's final Exclusive guard backend40286 waits behind Shared holder40176.
B retirement finishes200 while that wait is held; there is no committed A
admission/effect. After release A returns403 unauthorized, with no target
retirement or A epoch change. The selected A foreign grant's nine captured
fields remain unchanged and active.

Earlier A's actual administrative-effect INSERT backend40337 waits behind
holder40297. B writer40339 then waits at its canonical Exclusive guard behind
40337, and has not finished. Neither retirement/admission/effect is committed
during the hold. Release yields A200 then B200, each tenant's own selected
grant revocation and one corresponding epoch increment, and two joined allowed
TenantAdmin/applied effects. The foreign A admin grant remains unchanged across
its nine captured fields. The two additional controls pass their snapshot
assertions; their complete snapshots are not separately printed.

The same runner has advanced to profiles. Its binary has launched but has no
test results yet; that is not a passing adjacent suite or a whole-delay cause.
Strict lint, library results and final native teardown remain required before
this leaf closes.

## Adjacent failure and human-path correction

Attempt2 consumes101: retirement14 pass, profiles187 pass and one failure,
with no ignored/filtered tests or compiler warnings. The remaining eight suites
are not executed. Complete110192B outer SHA256
`4691934f93644cc0e3e75bbc993a27a1910f241b3ff00bab8c2e2dd2ee882fdb`
and86434B profiles SHA256
`fd2b88442fe1cf0ffa1a0d7cf55393780bb02dfb0679678ca52d5a2d0cb2bdb3`
are retained with the full receipt in
`target/peer_admin_role_repair_attempt_2_proof.json`. Source362/ten producers
remain exact. Native17 observed PIDs/14 groups are absent,52123 refuses61,
no postmaster.pid remains, and stopped `target/pg-tests/run-l95ic6md` is protected.

The original queued-decline regression control fails at its owned reply-wait
assertion, not at a fabricated expected retirement result. Actual native waits
show retirement36548 and reply36549 both Shared behind holder36527. The draft
had routed Human callers through an unnecessary Shared transaction, removing
the original direct Exclusive writer's exclusion of later Shared users. A
human has no role route to discover. The correction uses the empty route
without a routing transaction for Human; Role keeps both bounded contexts.
The original regression control remains byte-unchanged. This draft defect is
owned and repaired here; final runtime qualification is pending.

Attempt3 freezes362 declared inputs in
`target/peer_admin_role_repair_attempt_3_source_bank`; only principal.rs and
role_admin.rs differ from attempt2. Ten historical producers remain exact.
Native runner8655 uses `target/pg-tests/run-iyt6scnk`, port54064, for the same ten
suites. Full captures and native closure, then strict/library, remain required.

## Attempt3 retirement checkpoint — remaining checks then pending

Attempt3 retirement passes14/0 failed/ignored/filtered, with no compiler
warning, in80.10s after1m38 build. Complete23418B capture
`target/peer_admin_role_repair_attempt_3_retirement_saved.log` has SHA256
`fce6dbe4a7651f4d7b1f831f72e424837974c4ddd09abce6b724fd0bc26b5c8a`.
All362 current and bank inputs/ten producers match before interpretation.

Its queued final Exclusive backend88855 waits behind Shared holder88740;
B finishes200 during the hold and A returns403 after release, with no A
admission/effect/retirement/epoch change. Earlier A effect INSERT88915 waits
behind88866; B's Exclusive guard88868 waits behind88915 and has not finished.
Release yields A200 then B200 with the exact eligible admission/applied effects,
local grant revocations and each own epoch increment. The A foreign grant's
nine captured fields remain unchanged and active in all four controls. Both
extra snapshot-assertion controls and all eight original tests pass. Profiles
now compiles; remaining adjacent/strict/library/final teardown are pending.

Corrected-source profiles passes188/0 failed/ignored/filtered, with no compiler
warning, in188.79s after1m10 build. The original queued-decline HTTP/MCP control
passes with its complete support file byte-unchanged. Full profiles capture:
`target/peer_admin_role_repair_attempt_3_profiles_saved.log`,
85634B SHA256 `67be7226310fcc9032d256d6b4ca10a374b687b182c1a6024434d6fd44f068ee`.
The same runner advances to authority; remaining eight suites and lint/library
are not yet qualified. No earlier failed-run result is replaced.

The first two adjacent suites complete: authority22 in0.36s and canonical
transaction16 in4.45s, zero failures/ignores/filters/compiler warnings. Complete
captures are pinned under adjacent_captures in the repair master before
interpretation. Final-source total so far240; issuance, five other PG suites,
strict lint, library and final teardown are pending.

## Complete corrected-source PostgreSQL qualification

The same native runner8655 consumes rc=0 after all ten suites. Results:

| Suite | Passed |
| --- | ---: |
| retirement | 14 |
| profiles | 188 |
| authority | 22 |
| authority_transaction | 16 |
| authority_issuance | 14 |
| command_ordering | 7 |
| administrative_effects | 26 |
| enrollment_transaction | 9 |
| federation | 6 |
| mcp_write | 7 |
| Total | 309 |

Every suite has0 failed/ignored/filtered tests and no compiler warning. Complete
129095B raw `target/peer_admin_role_repair_attempt_3_outer_saved.log` has SHA256
`b10228c02aa3d0807eba38883ab967fc8c56dd4dea4a8caf14421869bcb38acd`.
All362 current and bank inputs/ten historical producers match before final
interpretation. Final native33 observed PIDs/18 groups are absent,54064 refuses61,
and successful `target/pg-tests/run-iyt6scnk` is removed. This census reports
observed identities, without inventing unobserved short-lived phase PIDs.

The protected failed/interrupted attempts and their exact phase/output/closure
records remain part of this qualification history.

## Final Rust verification and closure

`python3 -B scripts/project_env.py cargo clippy --locked -p reasonbraid-server
--all-targets -- -D warnings` consumes rc=0 in33m44, with no diagnostics.
Complete183B raw `target/peer_admin_role_repair_clippy_3_saved.log` has SHA256
`73fc2c2ab1b56f05b4c7965b0e3785c6444717e03be00c7af5225680594588f7`. All54 observed lint PIDs
and their one group are absent after consumption.

`python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-server
--lib` consumes rc=0:293 passed/0 failed/4 unchanged default ignores/0 measured
or filtered,42.76s after1m13 build. The four ignores are the existing three
schema writers and the environment probe driven by its ordinary parent control;
this repair introduces none. Complete24611B raw
`target/peer_admin_role_repair_library_3_saved.log` has SHA256
`84162a65be9e3bf7f08e5e281e0b4dd309cc87294621956c976f665113318046`. All three observed library
PIDs and their one group are absent. Final-source fmt and fmt --check consume0.

For each complete check, all362 declared current/bank inputs and ten historical
producers are byte-exact before output interpretation. Native observed identities
are not a claimed complete population of unsampled short-lived descendants. No
compiler-delay cause, post-commit foreign settlement or all-writer safety claim
is added by these results.

## Documentary verification and routine rotation

Generated book pages, their public check, mdBook build, links and docpaths
consume rc=0. The first runway check consumes1 as intended: DEV_NOTES has1543B
headroom against derived p90 2768B. Public plan/apply then consume0, continuing
its thirty-third rotation:16 records retired/15 kept,41887B immediate output.
The complete74457B dirty input is frozen before mutation, SHA256
`211240848b5e3cf23c1378d803a375582fa815683dadac2a4ba0f853849889ec`.
The retained40367B prefix plus exact34090B suffix from predecessor
`181645a142093fa7bc8e169557dcb732f0beb2bc:DEV_NOTES.md` reconstructs every
original byte. Git show/cat-file identities agree for predecessor blob
`d0f83a388af66eca50fe23c9f72dbd76629fc26e`; predecessor71883B SHA256
`eb6e145dab319e6440d096cb23f0685b30c6f8cbd7af09e6207c64e931d6e842`.
An initial verification helper used a guessed footer marker and refused1; it
is corrected to the observed public marker before the successful complete
reconstruction, without editing or restoring the ledger. The immediate output
41887B SHA256 `344d281c53e1f3fab0c6c3316b3f3b9ce90007bf1dc0596aa37705bf3b246be9`
is a transition capture, not the later live size after these final notes.
Full identity/reconstruction record:
`target/peer_admin_role_repair_dev_notes_rotation_verified.json`.

The subsequent public runway check consumes0. The entire5279B permanent
LIVE_STATUS section, including all16 raw table rows and trailing newline, stays
byte-exact: SHA256 `c5580beda67ebcc98ab3a7a8881d411afa03447099a5378aa620a94b954dd9ae`.
G6/G7/G8 and standing progress values do not advance.

## Subsequent source census — R0739

The qualified administrative commit remains bounded as above. The closed17-kind
writer/caller population and concrete pending sibling/settlement owners are now
recorded in `docs/decisions/2026-10-06_the-administrative-writer-retirement-census.md`.
Foreign and self-admin later settlement remains runtime-unqualified under .20.4;
no prior test result or qualification limit is broadened by the source census.
