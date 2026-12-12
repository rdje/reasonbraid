# Current qualification and corrective work

## In short

What has been checked and repaired, what is still not true, and where the
product departs from its plan on purpose. The deployment this project claims is a
development one or a trusted local network; exposure to the Internet is not
claimed. Each area below states what holds and what does not, the limits deferred
for later are listed with what would reopen each, and the records behind it all,
clause by clause, are [Annex D](annex-review.md).

## About the review

The startup source review is complete. It read the roadmap, all tracked code and
all book sources before changes. Runner cleanup, process-creation races and test-side
database ownership now have runtime controls and fixes. Missing ownership refuses
before public tables are created; forged proof and replacement connections are
covered. Foreign-tenant grant and boundary revocation, and the repeated-revoke
epoch defect, are now reproduced and corrected under `.3.1`; 34 focused tests pass. `docs/tasks/SIGNOFF-REPAIR.md` owns the repairs and their verification.

The corrective review met its bug bar on 2026-09-29. Subsequent engine work and
new findings retain their task-tree owners; the engine-first decision is recorded
in `docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`.
The live status table records qualification with its remaining limits, alongside
historical phase exits and that dated review closure.

Historical test results in this manual describe the assertions exercised at those
commits. They do not establish current production qualification. Internet exposure
remains gated by G6/G7; binding governance and quality-lift claims retain their
existing restrictions. Current progress is in `LIVE_STATUS.md`.

## Desktop mailbox lifecycle

The official macOS Desktop `0.2.2-rc.5` app passed explicit release through
its session menu and automatic return when the exact enrolled conversation
became visible and ready. A normal app quit and `SIGTERM` emitted the same
public plugin disposal callback. `PEER-COLLAB.7.3.1.9.7.4.5.3.5.2.2.3.2.4`
reopens when the vendor publishes a supported confirmed-quit cause that can
be distinguished from cancellation, hiding, a signal, an update and host
shutdown. Use the [session-menu controls](harness-events.md#manage-the-mailbox-listener-in-dsh-desktop)
for explicit release on the tested build.
[Official macOS feed](https://download.deepseek.com/dsh-desk/feeds/mac-arm64/nightly-mac.yml),
[Tagged Desktop quit contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/apps/desktop/README.md#closing-the-window-and-quitting).

The same signed app retained a paired native `CONTENT_REFUSED` report
after process exit. The isolated renderer opened the exact conversation in
the visible window, and the listener status matched its native terminal
turn and code. Use the
[native DSH status probe](harness-events.md#compare-dsh-native-interruption-events)
to reproduce the interruption check.

The upstream development branch now describes a dedicated Desktop owner
identity. `PEER-COLLAB.7.3.1.9.7.4.5.3.5.2.2.3.2.5` requires a stock test of
that transport before upgrading. The existing controls authenticate the
browser owner from the tested release.
[Development Desktop authentication contract](https://github.com/deepseek-ai/deepseek-harness/blob/da0d9842537f4ce472691d53ad9467eaa5a0b0a8/apps/desktop/README.md#application-overview).

## DSH Web mailbox lifecycle

Stock DSH Web `0.2.2-rc.5` with the project-pinned Chrome `153.0.8010.36`
restored the exact listener when the enrolled conversation became visible.
The authenticated panel also released a listener after its worker exited
while the supervisor was held. Exact return recovered the queued message.
Background history and a minimized browser preserved the retained exit.
The probe closed the browser after the return and confirmed the restored
listener survived. The protected return route refused other sessions,
untrusted requests and independent API owners. An operator stop stayed in
force. Use the [mailbox panel](harness-events.md#manage-the-mailbox-listener-in-dsh-web) for
explicit release. The remaining Web lifecycle work in
`PEER-COLLAB.7.3.1.9.7.4.5.3.5.2.2.4` is native departure. Its child
`PEER-COLLAB.7.3.1.9.7.4.5.3.5.2.2.4.2` reopens when DSH publishes an
authenticated owner signal.

## macOS wake evidence across worktrees

The owning supervisor and dispatcher each passed a native macOS login-job
restart check with isolated mailboxes. The owning supervisor refreshed wake
evidence for existing and later enrollments and kept an explicitly stopped
listener stopped. The dispatcher preserved the exact grant and delivery
receipt while reading a fresh private registry sample.

The [combined qualification](deployment.md#how-the-host-coordinator-admits-work)
used separate fixture worktrees and three registered macOS login jobs.
The owning supervisor published a ready listener to the private registry.
The dispatcher reported it for the exact held grant and original delivery
receipt. Both processes were replaced by launchd. The replacement supervisor
published a fresh sample and the replacement dispatcher preserved the grant.
After removal of the owning supervisor, its sample aged out while grant
custody and the original receipt stayed intact. The trusted launcher
subsequently completed the work and the dispatcher granted the next request.
All fixture jobs and registration files were removed. The test establishes
listener observation and grant continuity for this local path. Production
rollout, whole-host reboot and already-open stock Kimi wake remain pending.
[Process map](deployment.md#reasonbraid-process-map)

For routine integration checks on macOS, run the same cross-worktree
runtime path with three foreground child processes and the rebuilt `rb`.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_host_coordinator_mailbox.py --foreground-owner-registry
```

The foreground check uses an isolated coordinator queue, two fixture
worktrees, the actual host-pressure reader and a loopback mailbox.
It checks process replacement and sample expiry while retaining the
same grant and receipt. It leaves Login Items untouched. Use the native
qualification mode when you need to verify macOS login registration.

## macOS mailbox ownership across remount

An isolated native APFS remount under a different device number preserved
the exact mailbox owner, intentional stop and saved session. A launchd
login job and its replacement preserved that stop until the matching
session returned. Whole-host reboot and fleet activation remain pending.

`PEER-COLLAB.7.3.1.9.7.4.1.13.3.3.8.2.3.3.2.3` reopens at a macOS
disk-image tooling update or when the working compatibility command
becomes unavailable. The verified probe uses the compatibility attach
path because the current `diskutil image attach` command timed out.

## Current local monitored-host scope

On 2026-11-10 the actual macOS27.2.1/arm64 public counters and eight fixed
monitored controls pass. Exact production support now includes27.2.1 alongside
27.0/27.0.1. The candidate run kept production admission closed, used actual
children and public observations, then joined all nine children with closed
pipes and empty private cache lookup. Parent-only diagnostic imports originally
consumed the short worker startup budget; fixed worker dispatch now precedes
those imports, with the same workloads, guards and acceptance conditions.
Seventeen focused monitor controls and three candidate custody/refusal controls
pass. Unknown nearby patches still refuse. This calibrates trusted direct-worker
observations, not hard caps, whole-tree accounting or other workloads. The full
mailbox TLS probe has now passed its own actual native run: complete input/raw
request/full response, one synthetic TLS1.3 POST and all three child/input/
fixture cleanup scopes consumed. Original Node/source/grant/VM/accounting and
full-feature qualification remain separate. Historical results keep their scope. Evidence:
`docs/decisions/2026-11-10_current-monitored-host-qualification-gap.md`.

The 2026-10-26 fixed-worker attempt found macOS27.0.1 beyond the exact27.0
profile. R0813 subsequently calibrated current public counters and eight native
monitored outcomes before adding exact27.0.1 support. Nine focused controls keep
unsupported hosts closed; actual configured Node readiness and parent EOF/reap
now pass through the real guard. Historical27.0 results retain their scope.
This qualifies monitored trusted-direct-process/preparation behavior, with sampled
overshoot and unknown whole-tree/peak usage. That calibration alone
establishes no fresh grant/model/VM/TLS/provider/server permission. Subsequent
selected original source/VM/TLS controls, including R0964's actual serial two-call
success/later tool refusal and R0967's early final with unused slots, are scoped in `docs/book/src/adapter-boundary.md`.
Remaining serial faults, broader server/other-host qualification and
trusted operator enablement remain separately gated. Other native diagnostics'
historical profile labels are owned by `PEER-COLLAB.4.3.2.2.2.3.3.4.2` before
current-host use or broader verification. Details:
`docs/decisions/2026-10-26_exact-macos-patch-monitored-calibration.md`.

The 2026-11-10 source review adds a P1 loaded-source restriction for fixed
Python launchers. A retained native cache counterexample shows that `-B`
prevents writes while timestamp-valid cached helpers can still override current
reviewed source bytes. The fixture, guest and raw-read launchers now retain
exclusive private empty cache lookup directories and pass their derived prefix
before Python's script argument. Focused native controls pass: stale adjacent
cache versus current source, identity/permission/content refusal, and original
raw-read/fixture/guest cleanup. These do not establish full loaded-source/runtime
qualification. The original mailbox source handle now retains the installed
interpreter and an exclusive mailbox work/private cache environment, with
focused physical and original SQL-wait/alias/cancellation controls passing.
The original environment also retains creator-owned channels, with focused
once/alias/canceled SQL check and post-wait flag-refusal controls passing. The
original channel also retains the fixed builder and its stdin. Focused original
alias/cancellation and native failed-spawn ownership controls pass. The
physical channel now also retains the same terminal source/environment guards
without a Host/startup backreference; focused identity/lifetime controls pass. The
mailbox worker remains unselected. Its internal physical owner now passes native
fixed-child spawn, failed-spawn custody and direct EOF/wait/Drop controls,
including cleanup after the actual first cut. Original async startup now passes
actual claim/alias/current-check and native startup/cleanup-future cancellation
controls with retained thread joins and unchanged full hold/first cut. Actual
original bootstrap/exact mailbox clock now passes focused native one/eight-slot,
wrong-preface and original alias/current-check controls. A reproduced poisoned
job wait now joins before returning failure, and cleanup requires joined jobs.
The original full-input sender now passes focused write/claim/alias/current and
canceled-send/cleanup job controls with full hold/first cut preserved. Those
checks use private missing profiles and establish no reader acceptance or Ready.
Actual original Ready now passes focused bounded receipt/scope/current/alias
checks and real pinned file-preparation positive/provider-profile refusal, with
exact original input/owner readbacks, unchanged full hold/first cut and consumed
native jobs/direct wait. Fresh private files, synthetic certificate and a
read-only installed QEMU handle establish file preparation only: no TLS,
credential open, QEMU query/VM/provider start or accounting permission. The route
remains unselected. Attachment-only incomplete startup cleanup now passes
focused original canceled profile/source SQL and native start/cleanup cancellation
controls, preserving the same owners/first cut/full hold and actual joins.
Registration closes before resources can appear; Joined DATA leaves retained
file guards and accounting untouched. Other factory/final-wait/cut faults,
Call/credential/producer/composed controls and full loaded-source/runtime
qualification remain pending. The actual Call receiver now passes a focused
pending-read cancellation control after real pinned Ready: original claim/job
retained, no complete alias/retry, transport cancellation refusal preserved,
every native job/direct wait consumed with original hold/cut unchanged. A first
fixture EOF expectation was diagnosed and corrected to the actual transport
closed-flag refusal; no production defect was inferred. The fixed main now
receives matched Execute and coordinates its original Python Call, answer and
lifecycle. The separate unchanged-main pinned VM/firmware/SDK diagnostic passes
with full input/request/answer and actual native joins. Its parent EOF/extra-byte
controls also pass while the source reply stays held through worker exit,
preserving canceled output/final-CPU uncertainty. Actual private-response EOF/
foreign Call/incomplete declared-body refusal controls also pass while keeping
parent input open through worker exit. Current-request name replacement with
identical bytes and same-inode equivalent-JSON rewrite also pass actual native
refusal controls with a valid matching reply and consumed cleanup. These remain
scoped request-file diagnostics. Current original Rust
publication/refusal/cancellation revalidation passes. Original Rust Call reception
and request/operator custody now pass the actual pinned VM/SDK full-body control,
including above-original-output-cap refusal, alias/current policy/canceled SQL
and first-cut refusal after SQL wait, with actual joins and no credential read.
Original budget/credential/source/grant/producer/composed/terminal and full
qualification remain separately owned. See the [fixed-main native diagnostic](messages.md#exercise-the-unchanged-fixed-main-with-the-pinned-vm-and-sdk)
for commands and the precise limits; the public route stays unselected.
Original startup now retains selected private runtime/provider files with
focused actual claim/alias/canceled-current-SQL and native file/name/schema/
privacy controls passing. The shared reader's explicit private mode rejects
parent drift while its ordinary protected mode remains compatible. Referenced
attempts/assets/certificates/keys remain unopened by this API; remaining composed
namespace/credential/budget-call association and source-use qualification remain pending.
Request-source factory is implemented and type-compiled with five physical
mailbox namespace/request controls and four existing task-file controls passing.
Its actual original-Call factory, concurrent claim, complete alias/handle loss,
current policy/canceled SQL and first-cut-after-SQL controls now pass through the
actual Node/fixed child/pinned VM/SDK. Independent raw request/input comparison
agrees; foreign/composed controls remain owned by the following leaves.
No physical file fixture manufactures a Call owner. The original budget call
now retains a once source-preparation binding and immutable call cut captured
before reservation waits. Focused original concurrent/alias/canceled SQL/factory
and expiry-after-SQL checks pass, with full hold/first cut unchanged. An exposed
expanded test-stack overflow was diagnosed with native crash/disassembly and
repaired using joined separately polled control tasks, preserving actual owners,
assertions and stack settings. Source-input request/budget/private certificate
association is now implemented and type-compiled. Four physical certificate
controls and actual original terminal budget once/maxima/current/expiry controls
pass; real Ready/pending Call cancellation/direct-join regression also passes.
The native received-Call/request control exercises the complete-header lifetime
cut without SQL renewal. Original request/budget/private-certificate association
now also passes actual pinned VM/SDK full-body positive and canceled-factory
controls, foreign-original refusal before claims, once/alias/current policy/
canceled SQL/first-cut expiry and consumed native joins. The two actual original
journals retain full holds and per-call maxima; rows grant no custody or credit.
Actual fixed source/producer composition remains separately owned. Complete bounded closed
provider validation is now integrated before source-input certificate open:
four DATA/Python-agreement controls and one actual protected request-file gate
control pass, including the sole wider original text and matching-input remote
reference/tool refusal. Private credential preparation/close and registered-cell
cleanup are now implemented/type-compiled: five physical synthetic key/file/cell
controls, the corrected isolated provider Unicode prerequisite and native
pending-reader cleanup pass. Original credential factory/registered-key drain
now also passes three actual Node/pinned VM/SDK controls: once/alias/current
policy/canceled SQL and initial-factory cancellation, native stdin borrowing
through first-cut expiry, exact earlier SQLite-busy refusal, and actual root
drain of complete/incomplete cells. Same-thread close retains the live loan;
all50 consumer files and untouched fixed environment prepare without source
launch. The synthetic key remains private. No fixed source-child/key-transport,
source-use/provider/paid permission or zeroization claim is introduced. Terminal key-cell borrowing now
passes seven physical controls, including actual native borrow/close threads,
storage held after private-slot loss, closing refusal, expiry without renewal
and poison preserved after joined unwind. Those earlier physical controls retain
their scope; actual provider-key transport still awaits original source/producer
composition. The Python consumer's physical mailbox request/key
validator now preserves exact raw request bytes, full-input/Call digest/extent/
model/output binding and a separate canonical credential-reflection shadow.
Seven focused physical request/key controls and nine existing credential controls
pass. Full bounded mailbox SSE/completion and once fixed synthetic TLS transport
are implemented with eight focused DATA/physical controls, three diagnostic
grading/selector controls and legacy defaults preserved. After exact27.2.1
calibration, the unchanged original diagnostic passes actual native TLS with
413136-byte input,481991-byte raw request and1181558-byte complete response.
All three child handles, pipes, held descriptors, anonymous credential stdin
and fixture threads close/join; a repeated dispatch refuses. Source FD matching,
actual original consumer/grant and composed full qualification remain pending.
The generic request subset stays bounded as before.
The actual Node/Ready now retains
once execution publication with fresh central/local/source gates, captured
channel/token/epoch fence and original cut/frame/native write custody. Focused
actual publication, foreign Node, concurrent/alias/current/canceled SQL,
post-server revocation and joined direct-cleanup controls pass. The unchanged
EOF-only worker rejects published execution bytes with exit1, so this establishes
no worker acceptance, VM/Call/source/paid/accounting proof. A separate original
startup receiver now checks one actual post-Ready publication against its held
scope/full raw input, first cut and live source files. Five focused controls/
18 isolated native cases pass; the shared reader claim, active cancellation/
FD retention and no slot/VM use are checked. Original Rust source/host custody
also passes with reviewed83-file closure. This API is not activated by the fixed
main. A separate original source-input endpoint factory now retains the exact
per-Call physical pair before post-checks/SQL waits; four actual pair/cut/alias/
closed-channel controls and the original Rust source/host control pass. The
factory is type-checked. A separate mailbox-only read-only received/opened FD
matcher now passes seven actual SCM_RIGHTS/identity/raw-input/reflection controls;
the five unchanged generic matcher controls pass with native permissions. It
opens no key or runtime and provides no endpoint/Node/grant/cut authority.
Successful original Call preparation, endpoint/consumer/key/cut coupling and
consumer/grant/producer qualification remain pending. The terminal key cell now
retains native custody without blocking independent current file checks. The
real-key liveness control is red before repair and passes afterward; eight
cell/stdin controls and one actual private-key FD regression pass. One-shot
anonymous stdin preparation exposes no public key/FD getter and grants no
consumer use. Original fixed consumer/job registration, source coupling and
join-before-key-retirement remain separately owned before activation. Refusal/cancellation
sends none and closes with exit0. Broader qualification stays pending.
The separate mailbox source bootstrap now passes21 isolated native ownership/
refusal/cleanup cases and the existing pipe-control regression. It adopts exact
control read/write/key-header read roles under the shared once claim and actual
startup import ledger, reads no material and remains unselected. A measured
Darwin feedback witness confirms that different pipe pins do not prove independent
pairs or key provenance. Original launcher/key/cut binding, header validation,
fixed source main, consumer jobs/joins and fresh grant remain later owners.
Original source clock/preparation now passes three focused controls, including13
isolated native I/O cases, and the21-case bootstrap regression. The lifetime is
anchored before bootstrap; delays, once claims and pending read/write custody
are checked. This reads no header and supplies no Ready/grant or original Call
proof. Matched anonymous header preparation now passes22 isolated native cases,
with zero material reads on wrong sources/expiry, exact syntax/EOF/reflection,
once/alias lifetime, blocked I/O and concurrent cleanup checks. The13-case
preparation and21-case bootstrap regressions pass. No key file is opened, and no
legacy key lease is reconstructed. The source main and actual original
consumer/grant remain pending. The separate private
stdin/native scope now passes11 isolated controls with four actual monitored
children consumed, including cancellation and unconfirmed-cleanup recovery.
Nine legacy stdin controls and the original Rust source/host89-file custody
control pass. The exact separate engine family preserves legacy key-file checks;
root cancellation/pending cleanup retains material through actual child joins.
Static closure89/selected465 inputs are reviewed, with original qualification
identifiers unchanged; no renewed runtime/TLS/Node qualification follows.
The separate fixed source-call/response/completion API now passes16 physical/
DATA controls and the original Rust91-file custody control. The separate actual
isolated-source full synthetic TLS diagnostic now passes on macOS27.2.1: full
413136-byte input/481991-byte request/1181558-byte response, one exact TLS1.3
POST, strict once refusal, zero source key-file opens and all four actual native
children/pipes/source inputs/material/parent fixture threads consumed. The
parent retains the actual key through the source join; the source retains its
actual three-/eight-role imports and uses unchanged production guards. Three
focused diagnostic DATA/selector controls also pass; they provide no native
proof themselves. Actual wrong-trust/TLS1.2-only/raw and escaped JSON value/key
reflection refusals now also pass through the same isolated source, plus the
full positive. Failed handshakes send zero HTTP; reflected responses finish one
POST but refuse at stream admission, create no accepted response file and retain
actual row/cause/capture observations. All25 actual native children/pipes and
source/parent/fixture scopes are consumed; three refusal and three positive DATA/
selector controls pass. Actual held-POST EOF and parent read-failure cancellation
now pass too: eight native children/two watchers/fixture and source/key scopes
consumed, actual cancelled curl exit-15/zero output, root finish retains active
native borrow, no accepted response/known-unused/refund. A P1 premature parent
source-signal path is reproduced safely and repaired to revoke via original EOF
and retain source/key/inputs until source exit before final signals/direct reap.
The actual nested native sessions are separate; direct red/green helper and real
parent read-failure joins verify the repair. Seven focused DATA/ownership controls
and the directly affected full positive/five refusals pass, all25 children/six
watchers consumed. Actual controlled uncertain-cleanup recovery now also passes:
one real full TLS POST, first cleanup refused before reap, exact pending Child/
root/input/material/cause retained through real recovery, all4 children/pipes/
watcher/fixture scopes consumed. Original cleanup_unknown row keeps unconfirmed
group/reap and null exit; separate actual recovery observes child exit0/reap,
source still refuses with first causes/once state and no accepted response.
Three focused DATA/selector controls and directly affected positive/five refusals/
two cancellations pass with all33 children/eight watchers joined. This closes the
bounded synthetic header/transport component only. Original source-main/Node/
consumer/grant/VM/composed/full proof remains separate; no old cause is attributed.
Source-call-derived once Ready/dispatch pipe methods now pass25 isolated physical
cases, including fragmentation/current-source changes, exact full labels, expiry,
buffered reply/EOF/partial/extra input and pending selector custody. The13-case
preparation regression and original Rust92-file source/host custody control pass.
These I/O cases control runtime qualification DATA and execute no runtime/HTTP;
they establish no Node grant or original consumer. Fixed closure92/834663 bytes
and selected468 source premises are reviewed with original qualification IDs
unchanged. That92-file I/O snapshot is historical. Private source publication now
passes25 isolated actual pipe cases, including full1181558-byte answer/exact2MiB
ceiling, partial writes, independently null/zero reported usage, changed-source
final refusal, shared cut, cancellation/first error and pending selector custody.
It derives only the actual call-retained result and original request, publishes
body before completion while inputs are current and still requires parent source/
native joins. Source transport16 and reply-owner4 controls pass. These cases
control runtime results and run no native/HTTP. The publication snapshot fixed93/
844394 bytes and selected469 source premises preserves original qualification IDs. Isolated main,
original Rust consumer/fresh Node grant/producer/VM/composed/full remain pending.
Pending runtime-version query cleanup now retains executable/work until the
actual child/pipes are consumed. Four controlled-query physical child/FD cases
reproduce the prior early close and pass after repair, preserving original
unknown DATA/first causes and one query. Sixteen ordinary fixture controls and
one directly affected actual full TLS positive pass, all four native children/
watcher/fixture scopes consumed. The pending rows in those four controls are
controlled DATA, not sampled runtime qualification or historical-cause evidence.
The query-repair snapshot fixed93/845249 bytes/namespace295 and selected469
retains original profile/program/qualification identifiers. The separate fixed
source main is now implemented with focused received-input integration:11 physical
parent-reader cases and2 main controls (3 pipe-peer flows plus actual entrypoint
flag/argument/stdio refusals) pass with controlled runtime results, runtime/HTTP0
and all actual peer children/readers joined. Root retains the actual reader before
thread start and refuses cleanup until its join; uncertain starts/joins stay inside
input lifetimes. A peer closing after reading completion correctly triggers final
current-check refusal; it now retains its writer through actual source cleanup.
The original Rust94-file source custody control passes. Current fixed94/851425
bytes/namespace297 and selected470 review the parent library/root/golden changes;
the main is namespace-only, unselected, and needs its actual closure reviewed by
the original factory. No profile/program/qualification ID renewal. Actual fixed-
main TLS/refusal/cancel/pending, original consumer/Node/fresh grant/producer/VM/
paid/accounting/composed/full proof remain pending.
The next actual unchanged-main full TLS positive now passes: real fixed stdio/
three/eight imports/clock/Ready/dispatch, exact TLS1.3 POST with413136-byte original
input/481991-byte raw request, full1181558-byte body and matching original Call/
SHA/extent/completion/1-1 reported usage. Actual source exit0 precedes parent
group signals/key retirement; both parent-created native children/pipes/fixture/
held scopes are consumed, key current through join and files/cache unchanged.
Source-internal child counts/rows are not exported by this protocol and remain
null/unobserved, not copied or inferred. Three DATA/selector controls pass.
Fixed94/851425 bytes and selected470 sources unchanged; namespace297->298 adds
only the reviewed diagnostic, no profile/program/qualification renewal. Main
protocol/TLS/reflection refusals, cancel/pending, original consumer/Node/fresh
grant/producer/VM/paid/accounting/composed/full remain separately owned.
Actual unchanged-main pre-dispatch EOF, zero frame, foreign Call and expired
original wait-cut cases now pass too. All publish matching Ready, then no POST/
private response; EOF exits0 without error, invalid/expired cases exit1 with
actual private traces. All8 parent-created native children/pipes/stdio/fixture/
key/input scopes consumed, key current through source exit-before-signals.
Source-internal rows/counts remain unknown and missing usage stays null; no
known-unused/refund authority inferred. Three new and three affected DATA/selector
controls pass, plus one actual full TLS positive. Namespace298->299 adds only
the protocol diagnostic; whole94/851425-byte and selected470 source premises/
qualification IDs unchanged. Real TLS/reflection, cancel/pending-main and original
consumer/Node/grant/producer/VM/paid/accounting/full proof remain later.
Actual unchanged-main wrong-trust/TLS1.2-only/raw-key/escaped-value/escaped-key
refusals now pass too. Two distinct actual certificate/key pairs establish wrong
trust; first two cases HTTP0/write0, reflection cases each one exact authorized
TLS1.3 POST/fixture response write. All source exit1/no private accepted body/
completion, actual private protected-response traces. All11 parent-created native
children/pipes/stdio/fixture/key/input scopes consumed with key current through
source exit-before-signals. Source-internal statuses/capture sizes/rows/counts
stay unknown, not copied from earlier diagnostics. Three new/six affected DATA
controls and actual full positive pass. Namespace299->300 only; whole94/851425-
byte/selected470 premises/qualification IDs unchanged. Main positive/protocol/
TLS-reflection component closed, held-POST cancel/read-failure/pending recovery
and original consumer/Node/grant/producer/VM/paid/accounting/full stay separate.
Actual unchanged-main held-POST cancellation now passes: original control EOF
and separate first parent reply-read failure each follow one exact authorized
TLS1.3 full POST. Paired events hold the fixture response through actual source
exit before parent signals, then release/consume fixture threads. Both source1/
no accepted body/private live-root guard traces/null usage, exact first parent
exception identity preserved after cleanup, all4 observed parent-created native
children and key/input/pipe scopes consumed. Fixture write1 after release is not
source acceptance. Twelve focused DATA/selector controls and actual full positive
pass. Source-internal native telemetry stays unknown. Namespace300->301 only;
whole94/851425-byte and selected470 premises/qualification IDs unchanged. Pending
native recovery through main, original consumer/Node/grant/producer/VM/paid/
accounting/composed/full remain separate; no no-use/refund/retry credit.
Actual main pending native cleanup now passes through a separate fixed fault
wrapper calling unchanged main(). Exactly one POST cleanup refusal yields actual
original Pending Child/header/stdin/reader/work/eight-input retention, then one
public recovery reaps that same Child0/closes pipes. Main1/no accepted body/null
usage, root/reader/native scopes consumed; original pending cause/first group and
cleanup_unknown process row unchanged beside separate later actual joins. Both
actual source-native and both parent-created children joined. Fifteen focused
DATA/selector controls and actual literal-main full TLS positive pass. This
instrumented wrapper observes original objects; literal-main protocol still
exports no internal rows/counts. Namespace301->303 only, whole94/851425-byte/
selected470 premises/qualification IDs unchanged. Bounded source protocol/main
component closes; original consumer/source closure/key/cut/jobs/coupling/Node
grant/producer/VM/paid/accounting/composed/full remain separate, main unselected.
Original credential inputs now claim/retain actual consumer-main source files
before waits and recheck current original inputs/cut after awaits. Fixed separate
consumer record50/369906 bytes/namespace303; old preparation94/851425 bytes/
namespace303 unchanged,49 shared hashes identical. Native read-only file custody
and record substitution/expiry plus existing replacement/flags/namespace controls
pass in a focused5-case Rust bank;7 Python source-record controls pass. Public
original-input APIs type-check, no original Call/Child/grant/dispatch activation.
Selected470 changes exactly3 reviewed Rust hashes, preserving all other premises/
profile/program/eight qualification IDs. Environment, registered source/native
jobs/key retirement, actual consumer/clock/coupling/grant/producer/composed/full
remain separately owned; main still unselected.
Original consumer environment preparation now retains actual terminal program/
private work/fresh lookup and untouched fixed source-main Command before final
SQL waits. Once claims/current rechecks/no public command or selectors; no native
Child. Three focused physical source/preparation/builder/cache/cut controls pass
and original-input APIs type-check. Both fixed source records94/851425 and
50/369906 bytes/namespace303 unchanged; selected470 exactly5 reviewed Rust hashes,
other premises/profile/program/qualification IDs preserved. Source/native jobs
and key storage retirement, actual consumer/clock/coupling/current Node grant/
producer/composed/full remain separate; main is still unselected.
Original key admission stop is now separate from waiting/storage retirement.
The no-argument atomic stop keeps actual key/stdin loan and file storage held
while typed current checks refuse; separate close waits for actual native loan
return before draining. Actual paused-loan/two-thread join proof and all9 focused
cell/loan controls pass; prior same-thread/expiry/slot-loss/poison behavior remains.
No source signal/Child/job join or storage drain from stop alone. Actual job/Child
registry/root EOF-before-join-before-key retirement remain before activation.
Both source records unchanged; selected470 exactly2 reviewed Rust hashes,
profile/program/qualification IDs preserved. No original Call/Node/grant/full
qualification or zeroization claim.
Native source3-role/header publication now reaches the unchanged fixed main's
exact clock; generic2 roles and duplicate publication refuse. Both actual source1/
EOF/direct waits consumed before actual key loan/file/source guard retirement;
private reply empty, no Call/capsule/POST/grant/Node qualification. Actual native
proof1 and six directly affected two-pipe controls pass. A P2 in the older probe
was actually reproduced: adjacent stale bytecode executes under -I/-B/-S, despite
changed same-size/same-mtime source. Durable native red/green confirms the private
fresh prefix fix; product main already fresh, no historical cause attribution.
Both source records unchanged; selected470 exactly7 reviewed Rust hashes, profile/
program/qualification IDs preserved. Actual terminal process/Child/jobs/registry/
root EOF-join-key ordering and original consumer/grant/producer/full remain next.
Independent same-source stop now ends the original bootstrap/writer while the
publisher owns mutable startup state and actual key loan paused. Real source1/
EOF/direct join completes before publisher release with loan/storage held;
then actual publisher joins/key closes. No reader/key/source/root/job backref,
cloned FD or new pair. Native2 and old pipe/cache6 focused controls pass clean;
stop does not supply joined/unused/refund permission. Both source records unchanged,
selected470 exact5 reviewed Rust hashes, other premises/qualification IDs preserved.
Actual terminal Child/jobs/registry/root integration and original consumer/current
grant/producer/composed/full remain next.
A controlled legacy counterexample also reproduces old response
facts rebinding to another valid request through a mutable lease field. The lease
and stream now pin original request identity;10 response/9 completion/9 credential
controls pass. This repairs primitive origin association, with no historical
provider/billing/runtime-cause attribution. Static closure91/selected467 records
are reviewed without renewing qualification; original source main/grant/producer
and composed/full proof remain pending.
Ownership and the
retained diagnostic are under `docs/tasks/PEER-COLLAB.md` and
`docs/tasks/artifacts/peer-collab/mailbox_bytecode_2026_11_10/README.md`.
No historical runtime cause is attributed or closed by this counterexample.

The same review found a distinct P1 verification-input defect. In a fresh
controlled fixture, the actual canonical project environment and unittest runner
reported one test/OK/status0 from timestamp-valid cached passing bytecode even
though the current test source asserts `1 == 2`. A private empty cache prefix
makes the same actual runner execute current source and report its immediate
failure/status1. This is an observed synthetic false-green condition, not a
wrong historical receipt or attributed runtime cause. Canonical local/CI child
environments and normal commit verification now allocate fresh private lookup;
the actual counterexample reports the current failure and32 focused controls
pass. Actual loader prefix/flags enter receipt identity. The CI entrypoint now
sets private lookup before project-helper imports with a stdlib-only bootstrap.
Corrected explicit adjacent-cache controls reproduce old helper import before
the fix and pass after it; unsafe-parent pre-import refusals and original
installer/lifecycle behavior pass (21 focused CI/environment controls).
Earlier after-captures used the parent's redirected compiler cache and retain
that placement limit; corrected captures explicitly preserve adjacent bytecode.
The P1 implementation repairs are complete with focused checks; no full
checkpoint/remote result or historical cause/receipt attribution follows. Native
captures, current source hashes and the retained procedure are described in
`docs/tasks/artifacts/peer-collab/verification_bytecode_2026_11_10/README.md`.

## Shared registry authority

The former adapter and region handlers accepted a tenant-admin grant from any tenant
and omitted enrollment-boundary validation in that check. An owned live reproduction
confirmed shared writes by two distinct tenant admins, including adapter and region
writes after tenant-boundary revocation. Those historical success tests did
not prove site isolation or administrative freeze after revocation.

The accepted repair requires explicit **site-operator grants**, issued through
protected deployment tooling. Tenant enrollment cannot issue them. Mutations must
check the grant's actual boundary and commit with an attributable audit record,
serialized with revocation. The separate [site-authority service](site-authority.md)
now implements that contract under `.3.2.1`; ten live controls and strict focused
lint pass. The `rb-site` operator CLI passed its live controls under `.3.2.2`,
including the documented operator privileges and bounded audit walk. HTTP routing
now uses the site service under `.3.2.3`; the affected fixtures use explicit site
grants. All eight HTTP controls pass, including invalid wire-input refusals and both
revocation orders. The selected security run passed 58 tests; the final corrected HTTP/registry run
passed 12. Both owned clusters were stopped and removed.

| Scenario | Required repaired behavior |
| --- | --- |
| A tenant administrator declares a region | Refuse: tenant administration grants no site mutation authority. |
| An explicitly authorized site operator declares a region | Apply only within the live grant and boundary; record the audit. |
| An operator grant or its boundary is revoked | Refuse subsequent writes, preserving previously committed history. |
| A mutation races revocation | Transaction order decides; a revocation committed first fences the mutation. |
| A tenant administrator inspects its frozen tenant | Preserve the approved tenant-scoped administrative read behavior. |

## When the corrective work ends

The corrective tree used to end when *every* census finding was closed or
refuted. That bar could not be met: each area reviewed turns up real defects, and
on 2026-09-24 seventeen leaves were closed while seventeen were opened. It now ends
at a **bug bar** (`docs/decisions/2026-09-25_the-corrective-tree-ends-at-a-bug-bar.md`),
the release rule security and reliability programmes use: a finding's class is set
by its impact on what the project claims today, a dev / trusted-LAN deployment.

A finding **blocks** the return to the roadmap when it lets one tenant read,
change, spend against or deny service to another; when it silently loses or
corrupts stored state, money, evidence or a publication; when the book or a
qualification statement says something the code does not do; or when a gate the
commit or push relies on lies. Anything else is **deferred with a trigger**: it
keeps an owner, a condition that reopens it (switching on a gated pack, claiming
Internet exposure, the first signed release), and a limit stated here.

The roadmap resumes when every blocking leaf is closed with evidence, every
deferred leaf names its trigger, the full CI passes on a pushed commit, and this
chapter matches measured behaviour.

✅ **The bar was met on 2026-09-29.** The full CI passed on a pushed commit for
the first time since 2026-09-20 (all three workflows green at `ad1c5b97`), the
open-leaf census counts no blocking leaf, every deferred leaf names its trigger and
its limit is stated in the section *Deferred, and what reopens each* below, and the
review records are all classified. The last parent's closing census found one more
blocking defect, a cancelled transaction start that could lose a later write, and
it was reproduced and repaired before the bar was declared. The commits after
`ad1c5b97`, that repair among them, passed the local broad run (586 tests, the
demonstration green) and are confirmed remotely by the next batch push.

The 65 open leaves on 2026-09-25 triage as follows. A first count said 50; it
missed 16 leaves that record their state in an older form, which is why counting
open leaves now gets its own instrument.

| Class | Count | Examples |
| --- | --- | --- |
| Closed by a closing check: every child done, parent never closed | 8 | evidence integrity, evaluation evidence, policy publication, acquisition safety |
| Closed as a duplicate | 1 | the pre-push stall's twin |
| Blocking | 25 | the shared resolver registry, policy registration authority, publication reviews and deployment digests, decision rules the close cannot count, console rendering, operational scripts, subprocess adapters, a fuzz baseline whose trigger fired, the bootstrap client's recovery, the full CI checkpoint, the review records not yet routed |
| Deferred with a trigger | 12 | the gated browser and credential packs, release certification, the introspection proposal, Internet exposure, the rare pre-push stall, four items already deferred |
| Structural: close when their children do | 19 | the section and chain parents, and the requalification leaf itself |

The rows below give each surface's current state.

## Other findings under repair

These are source observations and test limitations except for the explicitly
measured revocation controls above. Each row has executable repair ownership rather than an inert issue list.

| Surface | Current limitation identified in source | Repair leaves |
| --- | --- | --- |
| Authority and administration | Foreign grant/boundary mutation and shared site-registry authority are corrected with matched controls. Core subject serialization is reproduced and corrected with direct/enclosing and live compatibility controls; bound evaluation passes core/evaluator controls, 32 live authority/command API tests and strict lint. Actual-parent command selection passes 37 live tests, six evaluator controls and strict lint; frozen-read eligibility passes 40 live tests, ten pure controls and strict lint. Provenance and strict record/selector decoding passes 51 core units, seven metadata/subject controls, 44 live authority/HTTP/upgrade tests and strict lint; all results consumed and the owned cluster removed. Seven HTTP inspection receipt producers pass 45 live authority/API tests, ten pure evaluator controls and strict lint, including audit/query failure recovery; all results and shutdown consumed. Exact scoped receipt lookup passes 18 live authority tests and 30 HTTP tests with strict lint; all results/shutdown consumed. The `.3.3.4.1` census maps guard/effect integration children. `.3.3.4.2` qualifies the primitive guard/connection owner and migration delivery: 35 controls (34 live / one pure), 28 directory rebuild/cache checks and four-crate strict lint pass. Cancelled-BEGIN pooling and a stale embedded-migration executable are reproduced and repaired; all results/shutdown consumed and owned clusters/probes removed. Seven checker controls also correct nested-evidence owner selection, with broader doctrine accuracy still open. Grant error classification `.3.3.4.3.1` passes 56 live authority/HTTP/card controls and focused strict lint: storage causes survive, malformed active data returns safe 500, genuine structural 400s and exact failure/recovery effects are verified. All results/shutdown consumed; four owned clusters absent. Standalone writer/status integration `.3.3.4.3.2` now passes 85 selected controls (84 live / one pure), focused strict lint and book checks: five guarded paths, live parent issuance, preserved malformed status, public commit uncertainty and exact race/failure/recovery controls. The old contention fixture now verifies the observed target→guard dependency. All results/shutdown consumed; three owned clusters absent. Typed rollback support `.3.3.4.3.3.1` passes 89 selected controls (88 live / one pure), focused strict lint and rendered book checks: domain errors roll back provisional rows/new anchors, existing anchors remain, deferred anchor faults cannot replace refusals, and SQL causes/deadlines/commit uncertainty survive. All results/shutdown consumed; both owned clusters absent. Complete enrollment `.3.3.4.3.3.2` passes 97 selected controls (96 live / one pure), final focused strict lint and rendered book checks: one exclusive transaction before replay through every write, database-time liveness, honest concurrent replay, complete rollback and preserved commit phase. All results/shutdown consumed; three owned clusters absent. Bootstrap uncertainty `.3.3.4.3.3.3.1` is now runtime-confirmed: a 500 commit-uncertain response can precede the original committed tenant, and a repeated no-key request creates a distinct tenant. All 25 selected controls (24 live / one pure), focused strict lint and book checks pass; all results/shutdown consumed, owned cluster absent. Server bootstrap recovery `.3.3.4.3.3.3.2` passes 73 selected controls (72 live / one pure), the final eleven-control fixture rerun, three-crate all-target strict lint and final fixture lint. Canonical RequestId, complete guarded outcomes, exact conflicts, concurrent rollback/replay, actual commit/response-loss recovery, malformed-storage refusal and one shared deadline are qualified. All results/shutdown are consumed and four owned clusters are absent. StateFile storage `.3.3.4.3.3.3.3.1.1` passes twelve selected controls, all-target CLI strict lint and rendered book checks. Linked-target overwrite, changed open-reader snapshots and ignored process exclusion are repaired; strict bounded preservation and synchronized replacement are qualified on the native macOS repository volume. All results are consumed and unique fixtures are absent. Whole CLI writer integration `.3.3.4.3.3.3.3.1.2` passes nineteen selected controls, final all-target CLI strict lint and book checks: pre-dispatch exclusion, fresh actor/merge, both overlap orders, process-loss release and preserved real-server flow/denials. All results/shutdown are consumed; unique fixtures and the owned cluster are absent. Recovery schema `.3.3.4.3.3.3.3.2.1` passes twenty-four selected controls, all-target CLI strict lint and book checks: strict pending/completed records, preserved legacy wire shape, guarded multi-publication continuity and zero-dispatch refusal while pending. All results are consumed and unique fixtures absent; the interrupted pre-main launch and unchanged-binary successful retry are preserved honestly. Keyed CLI/explicit recovery `.3.3.4.3.3.3.3.2.2` passes thirty-three selected controls, final output-window rerun and strict CLI lint: durable matching request before dispatch, original-byte complete reply checks, same-key failure recovery, historical local receipt recovery without HTTP and deliberate distinct fresh tenant creation. The actual unread-output interruption retains its original result; all results/shutdown consumed, unique fixtures and owned cluster absent. Completion-capacity preflight `.3.3.4.3.3.3.3.2.3.1` passes thirty-one selected controls, final fresh/pending/exact-fit matrix and strict CLI lint: an oversized completion refuses before HTTP with exact snapshot/pending preservation, while the exact-limit case succeeds. All results consumed and unique fixtures absent; sizing samples never become outcome evidence and physical disk reservation is not claimed. HTTP waits are bounded and a timed-out bootstrap keeps its key (`.3.3.4.3.3.3.3.2.3.2`). The ordinary writers check the server's reply against their request before saving it (`.3.3.4.3.3.3.3.2.4.1`). The CLI chapters describe this recovery in the present tense, and a test decodes their JSON examples through the real decoders (`.3.3.4.3.3.3.3.2.4.2`). Recovery across a server restart is qualified live (`.3.3.4.3.3.3.3.3.1`); so is a writer killed while a descendant holds its lock, whose successors refuse until the descendant exits (`.3.3.4.3.3.3.3.3.2`), and a real SIGKILL at each point between the CLI's own writes, after which the same command recovers the same request (`.3.3.4.3.3.3.3.3.3`). Power-loss survival is not claimed. Ordinary no-key behavior remains intentionally distinct. The final administrative effect representation is defined under `.3.3.4.7.1`: a closed set of operations — fourteen then, sixteen since `node_attempt_adjudicate` and `node_command_replay_possible_duplicate` joined — each carrying a caller-supplied target that exists at refusal as well as at success, and a closed `applied`/`no_op`/`refused` outcome whose refusal names one of three codes. `.3.3.4.7.3` corrects that last field: `.7.1` typed it against the §9.8 registry, and its first consumer found the registry has no `not_found` — a census showing 10 of the 19 codes the product emits are absent from it, routed out as `.11.7`. The three are what the fourteen administrative handlers actually refuse an admitted operation with. The fourteen were measured from the 27 guarded-admission call sites rather than chosen, and the four other tenant_admin mutations are deliberately outside it because other leaves own their gates. 10 representation controls, 68 core tests and strict core lint pass; the object-only control is falsified against a permissive decoder. `.3.3.4.7.2` then gives it durable storage: migration 0058's `administrative_effects`, keyed by the admission's own id, with a composite foreign key so an effect cannot cite another tenant's admission; a writer that runs on the caller's already-guarded transaction so evidence and mutation share one commit and an evidence failure rolls the protected write back; and an exact own-tenant reader that filters before it decodes. 8 live controls pass, and the fixture-plan blast radius (26 plans) was censused before the constraint was written. `.3.3.4.8` then makes grant and boundary revocation its FIRST producer: one exclusive-guard transaction holding the admission, the tenant-bound target selection, the status change, the epoch bump and the effect record, with the two superseded revocation services deleted rather than left as a second unordered path. 16 live controls pass; falsified 11/5, where restoring the pre-`.8` two-transaction shape lets a revocation APPLY after the caller's own administration ended while it queued (`left: 200, right: 403`). Two documented wire changes: the reason gains a 1 024-byte/control-character contract, and both responses carry an `x-reasonbraid-authorization` receipt. `.3.3.4.9` adds the SECOND family, spend-breaker arm and reset — previously the weakest administrative path, admitting under a shared guard and then mutating **on the pool** with no transaction, no guard and no record. Both verbs now run one exclusive-guard transaction; the exclusive mode is measured rather than copied, because classifying an arm against a row that may not exist cannot be done under a row lock, and because the reservation path holds the shared guard. Status codes, messages and success bodies are byte-unchanged; the one addition is the receipt header. The `409` that has always collapsed "no breaker armed" and "armed but untripped" still does, and the effect record distinguishes them as `refused`/`invalid_transition` against `no_op`. Neither verb takes a reason, so neither invents one, and neither advances the revocation epoch. 25 live controls pass (16 from `.8` plus 9 new); the affected set passes 5 suites / 94 tests. Falsified against the exact pre-`.9` handlers: **17 passed / 8 failed**, where 8 of the 9 new controls go red and an arm APPLIES while another operation holds the tenant's authority guard. ⚠️ That falsification also corrected the controls themselves: an EXCLUSIVE-holder fixture could not discriminate the repair, because the superseded admission took a SHARED guard and waited behind it too — the shared-holder fence is what turns the ordering control red. `.3.3.4.10` then censused the five node administrative routes before splitting them, and measured that **four of the five mutations carry no tenant predicate at all** — three inbox verbs and the certificate revocation select rows by `node_id` alone, the latter's tenant-bound existence probe being a separate pool query outside the mutation's transaction. That finding is annotated at `.3.5`, which owns real target ownership; `.3.3.4.10` owns putting the verification inside the mutating transaction. Its first child `.10.1` puts enrollment-token issuance onto the shape: one transaction under the tenant's **shared** guard — shared rather than exclusive because the refusal is decided atomically by one insert that does nothing on conflict, same-node contention is already settled by the partial unique index, and issuance touches nothing the reservation path reads. 11 live controls pass; the affected set passes 6 suites / 84 tests. Falsified 7/4 against the exact pre-`.10.1` handler, where a token COMMITS although its evidence could not be written (`left: 200, right: 500`). ⚠️ A shared-guard repair cannot be falsified by a lock-holding fixture in either mode, because the superseded admission took the shared guard too; the discriminator is atomicity, and the ordering property is labelled a regression control rather than presented as proof. ⚠️ Reproduced and routed to `.3.5`, not introduced here: the one-unused-token index is global rather than per tenant, so one tenant's outstanding token both reveals itself to, and blocks, another tenant's administrator for the same node identity. `.10.2` then puts node certificate revocation onto the shape, taking the **exclusive** guard — the opposite answer from `.10.1` one commit earlier, and derived: this advances the tenant's revocation epoch, so it is a revocation in the sense the guard contract means. Its superseded shape ran the tenant-bound existence probe as a separate pool query and then mutated on `node_id` alone, so the check and the act read two different snapshots; both are now one transaction with the tenant predicate in the writing statement. The reason is persisted rather than discarded and gains the 1 024-byte/control-character bounds; `revoked_at` is the transaction's own database time; the single 409 now distinguishes a repeat (`no_op`) from a node that never had a certificate (`refused`) in the record only. 30 live controls pass; the affected set passes 5 suites / 74 tests. Falsified 25/5 against the exact pre-`.10.2` handler, where the request COMPLETED while a shared holder held the tenant's guard. `.10.3` closes the parent by putting the three inbox verbs on the shape, and it is the most consequential of the three children: `node_inbox` has carried a `tenant_id` column since migration 0003 and **none of the three verbs used it**. A probe run before the repair measured an administrator of one tenant quarantining (200) and replaying (200) another tenant's inbox row, and pruning its inbox with `{"deleted":2,"before":2,"after":0}` — destroying both of the other tenant's rows. Three of the project's own fixtures depended on that defect, seeding into one tenant and administering from another, and are corrected rather than deleted with every original feature assertion intact. All three verbs now select bound to the admitted tenant under the shared guard, with the prune's before/after counts bound too, and each records its outcome. 7 live controls pass; the affected set passes 6 suites / 72 tests. Falsified 3/4 against the exact pre-`.10.3` handlers, where the foreign row comes back carrying a fresh `quarantined_at` and the prune deletes two rows while reporting success with unwritable evidence. Effect auditing for `.11` and `.12` and other caller/target paths remain. Deferred with a trigger (`.11.38`): the CLI's text output prints a list that a malformed server reply left out as an empty one (for example `tenant …'s grants (0):`), where it should refuse the reply; `--json` prints the reply as received. It becomes a defect to fix once the CLI is claimed to work against a server of another version, or a text-mode output is documented as machine-readable. Deferred with a trigger (`.11.67`, found 2026-09-29 by tranche 7): the database's row-level security binds nothing in the shipped profile, because the server connects as a superuser and superusers bypass it. Tenant isolation rests on each query's own tenant predicate, which the repairs above measured. The non-superuser application role that would make row-level security a second layer was deferred when the layer was built, and this chapter did not say so. | `.3.1`–`.3.5`, `.11.38`, `.11.67` |
| Node recovery and budgets | **Reopened** on 2026-09-28 by the review-record census (tranche 5a), whose one blocking finding was repaired the same day, and **again on 2026-09-29 by tranche 6a**, whose blocking finding was repaired the same day. ✅ Repaired (`.11.62`): a result whose usage left a token count unknown settled its tokens as nothing spent, and both real adapters report no counts when the provider's receipt has no usage block, so the token hold returned to the pool and a thread's token ceiling never ran out; a negative count settled the same way, and wrapped on the node. At that review point, completed unknown usage was charged at the hold while known failure still charged no tokens. R0773–R0776 subsequently implement conservative failure receipts/charging and historical recovery; their bounded journal/restart evidence and pending central/version qualification are stated in the budget and node-journal chapters. R0786 now implements the8/7 window, with native HTTP/accounting and old-journal upgrade qualification still pending before live use. R0795 advances the Rust worker to8 with counted ordinary reports and saved7 replay; its selected HTTP-stub controls do not qualify the real server or historical upgrade, and trusted host activation/conservation remain separately owned. The node's local headroom lives in the node process and a restart empties it; the [budget chapter](budget.md) now says so, and names the server's ceiling as the durable bound. What remains is deferred with a trigger. It was complete on 2026-09-24. ✅ Repaired (`.11.52`): after a total machine loss the lost node's in-flight work was replayed without the authorization a possible duplicate needs, because the fact that its outcome was unknown died with the machine; measured, the provider ran on both machines. A plain replay of work an earlier incarnation received is refused now, and the possible-duplicate replay holds the original reservation. Deferred with a trigger: every call over a quota writes a denial row that nothing prunes, and the quota window has no upper bound in time (`.11.49`; the trigger is admitting a principal the owner does not control); a recorded run names the role's incarnation current when its result folded, not necessarily the one that ran it, because a result does not say (`.11.48.1`). Narrowed rather than repaired (`.11.48`): the runs listing said it named the incarnation that ran the attempt. What held on 2026-09-24: a result survives a crash between being journaled and being sent; channel calls time out and back off; an attempt's deadline and output size are enforced; a retry whose outcome is unknown needs an administrator's authorization, and an operator's verdict settles its budget hold. The budget ledger cannot overflow, admission serializes on the ceiling, quota and breaker it decides against, a machine cannot settle another tenant's hold, and a breaker watches only what it names. Machine certificates never outlive their authority, and the authority renews itself with an overlapping trust set. Each repair in that dated review was observed failing first and falsified by deliberate mutants. Deferred with a trigger: the server outbox's runner, until its first consumer (`docs/decisions/2026-09-24_the-server-outbox-has-a-producer-and-no-consumer.md`). Deferred with a trigger (`.11.68`, found 2026-09-29 by tranche 7): no constraint ties a node's tenant to its host's. Enrollment always creates both in the token's tenant, so no product path builds a mismatched pair, but the schema would hold one. | `.4.1`–`.4.6`, `.11.48.1`, `.11.49`, `.11.62`, `.11.68` |
| Directory and recruitment | **Reopened** on 2026-09-28 by the review-record census (tranche 5a), and its blocking findings resolved the same day; **reopened again on 2026-09-29 by tranche 7.** ✅ Repaired (`.11.66`, class 1, measured the same day): the match surface read a candidate's declared concurrency and cost/latency class as stored, not as visible to the reader. Another tenant's match found a role at `min_concurrency: 7` and not at `8`, and its reasons said *"declared concurrency 7 meets 7"*, though the owner showed its availability to its own tenant only. Both are read from the reader's view now, a hidden one is unknown, and the latency explanation no longer says *"matches"* at a score of 0. The presence state and hold kind stay shared, as the presence listing already shows them. ✅ Repaired (`.11.65`): an automatic thread was admitted on its declared confidentiality class and created `general`, so a thread declared `internal` was handled as general content; it carries the class now, failing closed to `confidential` for any class but `general`. The declared money budget is stated as what it is: a check against the admitting grant's spend limit, with the thread bounded by its ceiling, since no ledger meters money. What remains is deferred with a trigger. Before tranche 7, what remained was deferred with a trigger. ✅ Repaired (`.11.45`): an imported agent card kept whatever confidence its claims stated, so a card edited to say `certified` ranked as certified; every imported claim lands `self_asserted` now, and the card's origin stays unauthenticated beyond the agreement, as the profiles chapter states. ✅ Repaired (`.11.47`): the initiator closed its call on a name comparison, so one whose grant had been revoked still closed it; the close re-runs the open's invitation authorization now. Narrowed (`.11.46`): the view another tenant reads was called the network pseudonym and carries the role's own id; measured, the id takes that tenant no further than the view, so the word is corrected. Deferred with a trigger (`.11.46.1`): identifiers pseudonymous toward other tenants, which the roadmap allows for, are not built. Before `.5.1`–`.5.3`, candidates were classified by the reader's own class, a call could name a thread that was not a real one of its tenant, and automatic creation reused one key per role and tenant. Now each candidate is judged by the reader's relation to its tenant, a call must name a real thread of its own tenant (`404 scope_hidden` otherwise), and each automatic initiation carries its own key under a per-initiator quota. ⚠️ Signed agreement bundles stay deferred beyond v1 (`PHASE-8.1.5`). Complete recruitment open coordination (`PEER-COLLAB.4.3.2.2.2.3.14.3.2.2`) passes179 actual profiles controls/zero warnings: complete guards, fresh post-wait policy, atomic admission/effects/refusals and scope/audience/RLS/error boundaries. The additional alias control qualifies pre-existing inconsistent thread storage/replies/refusal targets, now corrected to the checked canonical identity. Corrected canonical identity control passes;265 qualified PG controls, strict all-target lint0 and library293/four declared ignores. Source-identical adjacent reuse after fixture-only module unification is explicit. Legacy stored identifier qualification .3.14.5 remains P2 before live rollout. Actual global actor-cap baseline `.3.14.4.1` qualifies two authorized cross-tenant opens returning200/200 and five calls under cap4:181 PG passes/exact1 desired failure/zero warnings, sequential429/distinct-actor positives pass, full frozen/replay/raw/native evidence retained. Actor-first/tenant-second repair `.3.14.4.2` now passes183 profiles plus86 freshly executed adjacent PG controls (269 total), with no failures, ignores, filters or compiler warnings. Its actual race returns200/429/global4; unrelated actors both reach INSERT and succeed. Counts/guard order and historical negative remain intact. Strict all-target lint consumes0; library293 pass/four declared default ignores (three manual schema writers and the environment-driven Git probe), zero warnings/filters. Closing-principal retirement `.3.18` follows. | `.5.1`–`.5.3`, `.11.46.1`, `.11.65`, `.11.66` |
| MCP and A2A | ✅ **Complete** except the deferred A2A build (2026-09-26). MCP reads run the HTTP handlers' own authorization, because they call it (`.6.1.1`). The write seam takes the authority the handler needs rather than enrollment (`.6.1.2`) and indexes a typed body (`.6.1.3`), the quota's admission is tested by a control that exercises it (`.6.1.4`), the policy registry's scope is decided and its lifecycle reads are bound over HTTP and MCP alike (`.6.1.5`), and listen deduplication keeps the right window and cursor (`.6.2`). The A2A facade records every semantic loss and its response keeps the peer's task id (`.6.3.1`). A2A qualification demonstrates serialization rather than an independent transport peer: nothing in the product accepts an A2A message yet, so no local grant authorizes one. Deferred with a trigger until a surface does (`SIGNOFF-REPAIR.6.3.2`). | `.6.1`–`.6.3`, `.6.3.2` |
| Resource acquisition | A resolver the server cannot execute no longer silences a resolution: the first executable ranked resolver acts, and the others are named (`.7.1.3`). Adding a row to the site-global resolver registry takes the `resolver_register` site capability, so a tenant administrator can no longer add one (`.7.1.3.1`). Each tenant's citation of a URL is read and resolved by what that tenant declared, not by the first tenant to cite it (`.7.1.4`), and a tenant's first citation no longer tells it that another tenant cited the same URL (`.7.1.4.1`). ✅ Repaired (`.7.1.5`): ranking is deterministic on a tie. The ungated R2 extraction's own clauses are classified when `.7.3` closes, and what is open under it is deferred with a trigger. Deferred with a trigger: the browser and credential packs, which are off unless `RB_ENABLE_R5R3RX=1` and are not qualified. Narrowed (`.11.59`, found 2026-09-29 by tranche 6a): the agent-mediated pack (RX) sits behind the same switch and does less than this manual said. It publishes an acquisition call, and nothing receives an agent's answer, so its second-verifier rule is checked nowhere; the manual now says so where it said the lane ships. A record that omits whether the original was inspected is refused, where it read as inspected. Deferred with a trigger: the answer half, until the first consumer of an agent's answer (`.11.59.1`). The browser pack's Chrome also connects to Google services on its own (time, accounts, the component updater, messaging registration), measured on 2026-09-25; those connections are not the page's, so they are not on the render receipt and no destination class is applied to them (`.7.3.7`). ✅ Repaired (`.11.50`): the git pack followed a redirect to a literal IPv6 address without classifying it, and reached loopback in the measurement; the IPv6 check refused a list of ranges and admitted the rest. A redirect is now classified whatever form its address takes, it keeps the request's scheme and port, and only global unicast outside the special-purpose blocks counts as public. Deferred with a trigger (`.11.51`): the git pack's walk of its own downloaded files skips a file it cannot read, and counts a directory it cannot read as empty. ✅ Repaired (`.11.54`): the extraction pack advertised RSS feeds and refused every RSS 2.0 feed, and it recognised a nested archive only by the entry's name; it reads RSS 2.0 now, and knows an archive by its content. | `.7.1`–`.7.3`, `.11.50`, `.11.51`, `.11.59`, `.11.59.1` |
| Evidence and evaluation | Checked clause by clause on 2026-09-25 (`.7.4`). ✅ Repaired: a deleted (tombstoned) snapshot no longer accepts derivations or supports assessments, each refused with the tombstone's reason, and acquiring the same content again makes a new snapshot instead of silently re-citing the deleted one (`.7.4.6`). A tombstone retires one acquisition, not the content: the same bytes acquired later are live evidence until that row is tombstoned too, and blocking content wherever it appears would be the quarantine gate's job, which does not exist. ✅ Repaired: an assessment's author is the principal that submitted it; a body naming an author or a verifier is refused (`.7.4.7`). Deferred: a verifier, which the roadmap describes as a second party's act, is not recorded, because nothing performs that act yet (`.7.4.13`). ✅ Repaired: resubmitting an assessment with a different excerpt, selector, rationale or quality indicator is refused, naming what differs, where it used to be reported as stored and silently dropped; an identical resubmission still returns the same assessment (`.7.4.8`). ✅ Repaired: a re-acquisition now refreshes the freshness horizon, and the horizon is each citing tenant's own, kept on its citation. It used to sit on the shared row, where a replay's horizon was discarded and the first tenant to acquire the bytes decided every other tenant's stale list (`.7.4.9`). Holding: an excerpt must appear in the snapshot's bytes, and its presence does not prove the claim; expiry uses the server's clock and a tenant cannot delete evidence another relies on. Evidence quarantine does not exist (deferred, `.7.4.10`). Evaluation (`.8.2`, checked the same day): gates refuse a missing or non-numeric measurement, bind their corpus, and calibrations refuse ineligible runs, all behind the site-operator gate; ✅ repaired, a trial refuses a repeated arm or case id, where a repeated arm used to bias its seeded assignment silently, and the harness's refusals say what is wrong instead of reading as a digest error (`.8.2.6`); deferred, a stored gate baseline that were corrupt would be reported as a refusal of the caller's request rather than a server fault, unreachable while baselines are validated on write (`.8.2.8`); ✅ repaired, thread creation records its routing audit row inside the create command, after authorization, so a refused create or a replay leaves no row; before, the row was written first, whatever happened next (`.8.2.7`). ✅ Repaired (`.11.53`): a snapshot could be submitted with any retention class, and one the expiry sweep did not know was never expired; the class is one of three now, refused otherwise at the submit and in the store, and the chapter on evidence says an expired snapshot's bytes are kept. | `.7.4`, `.8.2` |
| Deliberation and governance | Policy publication checked clause by clause on 2026-09-25 (`.9.2`): its filesystem target, approval and projection binding, Git object checks, compare-and-swap, reference verification, reconciliation and reproducible commit all hold, except where tranche 6a found otherwise on 2026-09-29. ✅ Repaired (`.11.60`): publishing answered a store failure while loading its projection, or a missing projection, as *already exists*, the caller's `400`, and wrote the bundle without hashing it against the projection digest. A store fault is now the server's `500`, a projection that is missing or does not match its own record is `409 publication_conflict`, and the bundle is hashed before the first Git object is written. Narrowed (`.11.61`): the reconciler recovers and reports the publications the database records, and a publication written into a repository with no record is never looked for, so §15.8's no-record row cannot fire; the [publication store chapter](publication-store.md) says so. Deferred with a trigger: that scan (`.11.61.1`). Manifests are unsigned, so there is no signature to verify yet. Tranche 6b found three more. Narrowed (`.11.63`): a verdict's target and a synthesis's cited sources are recorded as given, and nothing reads either afterwards; the [decision rules chapter](decision-rules.md) says so and no longer calls the verdict a judgement of a claim. Deferred with a trigger: checking them, once what a verdict's target names is settled (`.11.63.1`). An invitation that expired cannot be offered again, because re-inviting reads the stored state and expiry is only derived when read (`.8.1`). A revision is accepted from any participant, not only the challenged contribution's author (`.8.1`). ✅ Repaired (`.11.64`, found by tranche 6c): a policy decision was still two unlocked statements, the shape `.11.55.1` repaired for approvals. Two concurrent decisions on one proposal both landed, a failed stage write left a decision behind, and a store failure on the decision or proposal insert read as a duplicate. A decision is now one transaction holding its proposal, like an approval; ✅ Repaired: a publication's final transition now writes only while the publication is still staged, so two at once cannot both succeed and an effective publication cannot be flipped to failed; the loser is told the stage it found (`.9.2.2`). ✅ Repaired: the proposal, decision, approval and staging routes answer a database failure as the server's (`500`), where fifteen lookups answered it as a missing record or an invalid proof (`.9.2.3`). Policy registration and resolution were checked the same way the same day (`.9.1`). Tenant scoping, the owning authority's liveness and action, and write-once rows all hold. ✅ Repaired: a registrar must now hold the grant it names as a policy's owner, where a site operator could name any other principal's (`.9.1.2`). ✅ Repaired: the server now computes a policy's digest from the document, where it used to store whatever the caller declared, and every read says whether a stored digest still matches (`.9.1.3`). ✅ Repaired: a projection's `policy.lock` is now written by the server from the registry, one line per policy the request named, where it used to publish whatever rows the caller wrote; the projection examples in the policy lifecycle chapter now run and are sent by a control (`.9.1.4`). ✅ Repaired: a selector is now exactly a layer and a target, and a malformed one is refused at registration and fails a resolution closed, where it used to match every target (`.9.1.5`). ✅ Repaired: a dependency must apply at the exact version it names, a precedence cycle of any length is refused, and a set naming a policy twice is refused as such (`.9.1.6`). Decided rather than changed: a policy's lifecycle label is its registrar's one-time declaration, a policy is put in force by approval and publication, and the label is shown in each resolved clause rather than acted on. Label transitions are deferred with binding use (`.9.1.8`). ✅ Repaired: the registry's refusals say what happened, a store that cannot answer is a `500` rather than a refusal, and a version is SemVer 2.0.0 (`.9.1.7`). ✅ **`.9.1` is closed**: every blocking clause is repaired, and the rest is deferred with a trigger. Deferred until binding policy use is claimed (`.9.1.8`): resolution checks that each owner's grant is live but not that it covers the target, models no effective interval, takes precedence from what each policy declares about itself rather than from the charter, names a requested waiver without applying it, and has no lifecycle transitions (a version's label is set once at registration). Repeated challenge resolution and supplied attribution need correction; policy authority, lifecycle and Git reconciliation need stronger binding. The publish verb no longer takes its repository location from the request body (`.9.2.1.1`): the deployment declares one root, the caller names a location inside it, and `..` and a symlink out of it are refused by the same canonicalized containment test. An undeclared root closes the verb (`503 publication_repository_unconfigured`) and an unusable declared root refuses the boot before the migrations run. Five live legs and seven offline arms pass, each observed red first. `.9.2.1.3` then closes the second half: `mark_effective` recorded whatever Git object ids the caller declared and nothing opened a repository, and **three of this project's own fixtures drove the transition with ids that resolve to nothing** — the suite meant to qualify it was proving it with `abc123`. Every declared id must now name an object that exists in the named repository, checked per id in the core both publish verbs go through; the three fixtures are re-seeded with ids read back from a real repository rather than relaxed. `repo_path` becomes required on the effective verb, which is a change to a shipped request shape. Four offline arms and two live legs pass. ⚠️ An object is proved to EXIST, not to be this publication's own — binding the ids to its refs needs the repository recorded with the row. `.9.2.1.2` closes the last of the three: both verbs admitted any enrolled principal, and now require an `owning_authority` the caller HOLDS, checked by one definition both call before the path is resolved or the publication loaded. 🔴 **It was not the last of the three verbs, only of the three findings, and the difference cost a live hole**: a publication has a THIRD transition, `/failed`, which kept admitting on enrollment alone until `.9.2.1.2.1` — while the server comment beside the repair asserted three call sites and there were two. That transition is terminal, so it is the one that permanently takes a publication off the table. A shared helper binds the callers that call it, never the sibling that never did. Six live legs over two tenants pass, including naming another principal's real active grant — refused — beside the matched pair where only the holder differs and the request is admitted. ⚠️ **A held grant is effectively tenant-wide for these verbs**: no grant action and no target selector can name a publication, so holding is stronger than enrollment and is the best the model expresses; `.9.3.4` owns the narrowing. Deferred with a trigger (`.8.1.1.4.1`): `role_weighted` and `human_committee` are refused at thread creation until they are designed, a schema for the charter's weights and a §13.3 bar for the committee; a roadmap phase or a tenant asking to decide under one picks the design up. Deferred with a trigger (`.8.1.1.6.1`): recusal, role replacement, incarnation attribution and amendment after voting starts are not built. A counted rule takes the narrowest reading, and each reading is what the code does: no member is recused, a ballot belongs to the principal that cast it (under delegation, the caster), and a ballot is final. ✅ Repaired (`.11.55`): the checks that prove a policy registration, approval, correction, deployment or publication step, and resolution's owner check, read the grant but not its enrollment boundary; an approval under a boundary the owner had just revoked was accepted in the measurement. The boundary is part of liveness now. ✅ Repaired (`.11.55.1`): an approval was an unlocked read and two separate writes, so two at once were both recorded and a failed stage write left its approval behind; it is one transaction holding its proposal now. Deferred with a trigger (`.11.55.2`): the policy verbs record their acts in their own rows and write no authorization record. | `.8.1`, `.8.1.1.4.1`, `.8.1.1.6.1`, `.9.1`–`.9.3`, `.11.55.2`, `.11.60`, `.11.61`, `.11.61.1`, `.11.63`, `.11.63.1`, `.11.64` |
| What this manual covers, measured | ✅ **Complete** (`.11.4.6.3`–`.11.4.6.8`). Every surface the product ships is listed and judged one by one, rather than described in a sentence. There are **48**: 34 families of HTTP route, 3 routes the web console serves for itself, and 11 programs. **45 are covered** by a chapter, **3 are deliberately internal** and say why, and **none is a gap**. When first measured there were 43, 17 of them gaps, each handed to a repair leaf; the largest were the evaluation harness, whose seven endpoints appeared nowhere, and the policy lifecycle. ⚠️ The earlier, simpler measure was too kind: asking only *does some chapter mention this?* made 21 of 30 route families look covered, but asking whether the manual actually documents **each endpoint** of a family leaves 14. Seven families the simple measure called covered are missing endpoints — usually the reads are written down and the actions an operator performs are not, including three revocations and the node quarantine, replay and revoke verbs. ⭐ The measure was also too harsh in one place, which is why a judgement is recorded rather than a count: the console page at `/` scores as a bare mention and in fact has a whole chapter. A check runs on every commit and refuses the build if a surface is added that nobody has judged, if a judgement outlives the thing it judged, or if what a judgement was based on has since changed. It does not claim any judgement is *right* — only that it is still about the facts it was made from | `.11.4.6.3`–`.11.4.6.8` |
| Adapters and console | The Claude and Codex adapters were checked clause by clause on 2026-09-25 (`.10.1`). Holding: the supervisor bounds an attempt's output, a failed spawn is reported before any dispatch, and the Claude adapter ends its options before the prompt. ✅ Repaired: the Codex adapter now ends its options with `--` before the prompt, where a prompt starting with `-` used to reach the provider CLI's option parser, and a doctrine pins exactly one separator for both adapters (`.10.1.1`). ✅ Repaired: both adapters read their streams as bytes, with a 2 MiB line bound tied to the supervisor's at compile time, a stderr drain that keeps the last 8 KiB and never stops early, and a tail cut on a character boundary (`.10.1.2`). The old drain stopped at invalid UTF-8, and the provider was then killed by `SIGPIPE`; an earlier reading had called that a stall. ✅ Repaired: every terminal path settles and reaps the child, and dropping an attempt releases and stops it, where the adapter used to keep every child and the success path reaped none (`.10.1.3`). ✅ Repaired: an attempt ended by a signal, a cancel included, now has no verdict (`outcome_unknown`), where it used to be reported as a known provider failure (`.10.1.4`). ✅ **`.10.1` is closed.** Deferred with a trigger: the usage mapping has been checked against the providers' documentation only, never a real receipt (`.10.1.5`). Certification evidence has source-review findings. Three of them make the conformance verdict itself untrue, measured on 2026-10-02: every passing report checks three invariants and says six passed, a run that failed was certified as completing, and an adapter that never stops streaming keeps the check from ever finishing. The compatibility gate relies on that verdict, so these three are repaired before it is judged (`PHASE-8.6.7.1`–`.3`). ✅ Repaired: a run that fails is now refused as a completion, with the provider's reason (`PHASE-8.6.7.1`). ✅ Repaired: the check now finishes on any adapter that pauses while it waits: every call and stream has a time limit, a stream has limits on events and bytes, and going past one is refused by name; an adapter that spins without pausing still cannot be interrupted (`PHASE-8.6.7.2`). ✅ Repaired: one record now certifies an adapter over all its scenarios, names every check each scenario ran, and passes only when all seven checks passed somewhere; a set that misses one is refused by name (`PHASE-8.6.7.3`); the rest is about signing releases and waits for the first one (`.10.2`). The console was checked the same day (`.11.1`): no view can run data as script. ✅ Repaired: the Timeline view failed for every thread that had events, because a number reached a function that only accepted text or page elements; any value now renders as text (`.11.1.1`). A browser check now runs the console in the pinned Chrome over a real server and database, compares the Timeline and Audit cell by cell with the server's answer, and confirms that markup in thread content stays text and runs nothing; it failed on the old page with the exact error an operator saw. ✅ Repaired: a slow answer no longer lands in a later view; each view draws into its own space, and the presence and inbox panels keep only the latest click's answer (`.11.1.2`). Four browser runs hold one answer back on purpose and check that it changes nothing when it arrives. ✅ **`.11.1` is closed.** | `.10.1`–`.10.2`, `PHASE-8.6.7`, `.11.1` |
| Verification and operations | The supported launcher and disposable runner now localize stores and validate test connections. All five core live documents are now bounded, each refusing oversize input by naming its own file. The registry that routes overflow away from the landing page is now checked for what its rows CLAIM, not only for whether they are well-formed. It had been possible for a row to state a control that nothing performed, and one did for months. A census first established what could be checked at all — fourteen of the twenty rows make a claim a machine can evaluate and six are narrative — and each of those rows now carries its claim in a form a checker reads, beside the sentence a person reads. Every commit evaluates them and refuses a false one by name. The three faults the census found are repaired rather than recorded: the task-tree index named a governing rule that does not exist under that name, a frozen companion claimed it had not changed since a moment nothing could resolve and had in fact changed three days after it, and the decision-record directory's rule was true only by care. The claims are not read out of the prose, which was measured and found wrong more than a quarter of the time in both directions; a row states its terms deliberately, and the check refuses both a term quietly dropped and a term invented that the sentence never made. Measured against the external standard this discipline was adopted from, the contract is now met: a reader can load a small bounded current view, follow one exact pointer that is itself checked, retrieve any retired history deterministically, and run one gate that rejects every undeclared or oversize path — without loading a monolith. One requirement of that standard is still unmet and owned: two of the bounded surfaces refuse at their limit with no earlier warning, where the three rotating ones warn while there is still room to act. ✅ Repaired (`.11.40`): the check that every code change is owned by a task-tree leaf could not see a commit that only deleted or renamed code, or only changed a database migration or a git hook, so any of those could land with no leaf. It now counts every kind of staged change, shares one definition of code with the acceptance check, reads that definition from what the commit carries, and has no bypass; no earlier commit relied on the gap. Remaining direct-entrypoint storage, artifact cleanup, script checks and historical claim accuracy require correction. ✅ Repaired (`.11.4.7.2.1.1`): the fuzz baseline Phase 1 deferred until *"the first untrusted parser"* did not exist, although Phase 4's packs fired that trigger. It exists now. A seeded mutation harness runs over the in-repo parsers of untrusted bytes, which `scripts/census_untrusted_parsers.py` derives from where such bytes enter: the extraction worker's five format parsers, the fetcher's decoder and sniffer, certificate and hex decoding, the LFS check and the principal header. It runs in every test run and was seen failing on planted defects. It is unguided (no coverage feedback) and catches panics, not hangs (`docs/decisions/2026-09-29_the-fuzz-baseline.md`). ⚠️ Deferred (`.11.2.14`): a browser control has failed with a worker deadline and no output on either stream (four of eighteen on 2026-09-21, cleanup confirmed each time). It has not recurred, including on the green remote run of 2026-09-29, and its cause is not proved; the next occurrence reopens it. | `.11.2`–`.11.4`, `.11.2.14`, `.11.40`; completed prerequisite evidence in `.2.1`–`.2.2`, `.11.4.7.2.1.1` |

Full records: `docs/tasks/artifacts/signoff_review/INDEX.md`. The corrective tree
must give every finding a reproducible fixed or refuted disposition before its
requalification leaf closes. Store-and-forward within the site, verified
export and import, and the independent implementation exercise have since been
built, and the G8 gate record says Phase 8's exit is met on the local guard of record, its remote run and signature pending (`docs/decisions/2026-10-02_phase8-gate-record.md`).


## Where the build departs from the plan on purpose

The plan, `ROADMAP.md` v0.4.1, is frozen: it states targets and is not edited.
Where the product deliberately does something other than what the plan says,
the decision that chose it is recorded, and the difference is listed here, so
the plan, the code and this book can be read together. This table is about
choices; what the plan promises and is not built yet is counted separately (the
roadmap promise census, below).

| The plan says | The product does instead | Decided in (`docs/decisions/` or `docs/adr/`) |
| --- | --- | --- |
| §19.1: version JSON Schema artifacts beside the code | Version authored contract sources, generators and conformance tests; generate schemas into ignored local storage. Current core, server command/read and current channel exports are migrated; historical replay and distribution remain owned work. Strict vocabulary and compatibility windows are unchanged | `2026-11-18_source-only-contract-generation.md` |
| §9.5: *"Readers ignore known-safe additive fields and preserve opaque extensions where required"*; §9.1's example envelope speaks `reasonbraid/0.4` | Current command/request and Rust node response readers enforce strict core vocabularies. Current8 enrollment/rotation response schemas now forbid extra core fields; enrollment validates raw text before returning its original JSON. Frozen7 retains its original permissive publication flags; only those two root flags differ in the complete current-envelope comparison ([response contract](protocol.md#the-two-protocols)). Optional data rides one `extensions` slot of namespaced keys, and none is preserved yet. A server serves its own protocol version and the previous one (`reasonbraid/0.5` and `0.4`, channel8 and7), with no negotiation step; the current channel transition still needs its owned native qualification ([the published protocol](protocol.md)) | ADR-036 |
| §16.12: *"Internet-capable deployment is blocked until all of these pass"*, an externally reviewed threat model and a penetration test among them | Two gates: an owner-only profile opens on this project's own evidence; opening the network to anyone else still needs all of §16.12 | `2026-09-25_the-internet-gate-opens-owner-only-first.md` |
| §9.3: the node channel is an *"authenticated streaming HTTP/2 or gRPC profile"* | Plain HTTP/1 with JSON: the node polls and sends heartbeats; no streaming transport ([the node channel](node-channel.md)) | ADR-006 |
| §13.5: moderators may *"enforce format/length"* | Declined: a moderator classifies, requests clarification, proposes a close, drafts a summary and identifies unanswered claims ([moderating a thread](moderation.md)) | `2026-09-22_the-moderator-is-a-role-boundary-not-a-feature-and-five-of-its-six-acts-already-ship.md`, ADR-030 |
| §13.8: a correlated result leads to *"recruit a different capability, acquire evidence, or escalate"*, and diminishing returns to *"stop and report current state"* | The routing table sends `correlated` to an independent panel and `diminishing` to quick advice, and the case class is given by the caller, not derived | ADR-031 |
| §16.3: a delegated request carries an *"issuer chain"* and *"proof references"* | One hop: the request names one delegated subject, a purpose and a scope, with no chain and no proof, trusted inside one tenant ([authority](authority.md)) | ADR-009 |
| §16.8: *"Tenant ID is part of every aggregate key, authorization decision, object-store namespace"* | Evidence snapshots, their stored objects, deployment targets and the policy library are site-wide rows with no tenant column; what a tenant can read of them is bound to the tenant | `2026-09-16_evidence-is-shared-the-read-is-tenant-bound.md`, `2026-09-19_the-policy-library-is-shared-the-lifecycle-is-its-tenants.md` |
| §6.3: large evidence bytes go to a *"Content-addressed object store; PostgreSQL stores digest and metadata"* | The bytes are stored in PostgreSQL behind the object-store contract; a store outside PostgreSQL waits for its size trigger ([evidence snapshots](evidence.md)) | `2026-09-22_the-publication-store-is-built-and-the-gap-is-that-nothing-reads-or-operates-it.md` |
| §16.2: *"Certificate identity, durable principal ID, agent role ID, and agent incarnation ID remain separate"* | A node's id is the id of the one role it serves: one node, one role. Each incarnation still records the node it ran on | `2026-09-07_node-channel-wiring.md`, `2026-09-23_the-node-to-role-binding-is-a-ledger-fact-not-a-registry-before-g9.md` |
| §9.8: twenty typed error codes | The server emits 27 codes: 16 that §9.8 does not list (`not_found` where §9.8 has `scope_hidden`, `quota_exceeded`, `invalid_extensions` among them), while 9 of §9.8's are never emitted. Every code it emits is in [Errors and reason codes](errors.md), and `scripts/census_reason_codes.py` re-derives the two lists | `2026-09-20_the-nine-unregistered-reason-codes-recommended-per-code.md` |
| §15.6: *"One thread may yield multiple decisions"* | One decision per thread: a thread has one counted close, so it yields one result, and a policy proposal takes one decision | `2026-09-22_a-policy-decision-is-its-threads-counted-close-and-an-approval-copies-it.md` |
| §4.1: *"Charter changes are themselves governed at the highest applicable class"* | Registering a charter is a site operator's act ([the governance charter](governance-charter.md)) | `2026-09-22_a-charter-is-content-addressed-and-registering-one-is-a-site-act.md` |
| §16.10: *"sign binaries, images, manifests, and policy-compiler releases"* | A release signs its manifest, and each binary is verified through its digest in that manifest rather than signed on its own ([deployment](deployment.md)) | ADR-027 |

⚠️ The plan was amended in place once: §10.2 lists `held` as a seventh presence
state, written into `ROADMAP.md` with the decision that built it
(`2026-09-23_a-policy-held-role-reads-held-and-presence-has-seven-states.md`).
The plan and the product agree there; the plan's text is not exactly the v0.4.1
that was frozen.

## Deferred, and what reopens each

The corrective work ends at a bug bar, so a limit outside the blocking classes is
deferred rather than fixed: it keeps an owner, a condition that reopens it, and a
statement here of what is not true meanwhile. The rows above state some of them.
These are the rest. A row leaves this table when its leaf closes.

| What is not true today | What reopens it | Leaf |
| --- | --- | --- |
| Git acquisition uses a source-only Faster Hex patch with Heapless 0.9.4. The workspace verifies that patch and its MIT licence during normal checks. | A published replacement provides the fixed Heapless path within the current dependency policy and passes the focused Git controls. | `GENERATED-ARTIFACTS.6.15.1` |
| The SQLx 0.8 journal driver uses a source patch to select bundled SQLite 3.54.1. | A published SQLx 0.8 driver supports the fixed SQLite, or an audited SQLx 0.9 migration verifies dynamic queries and both database drivers. | `GENERATED-ARTIFACTS.6.16.1` |
| The current Gitoxide release uses a local Gix date patch with Jiff 1.1.0. | A compatible published date driver or a qualified Gitoxide upgrade selects Jiff 1 and passes the focused Git controls. | `GENERATED-ARTIFACTS.6.17.3.1.1` |
| The A2A facade uses a local timestamp patch on the published `a2a-lf 0.3.0` core. | A compatible official core without Chrono passes the supported serialization controls, or the dedicated A2A qualification selects a new SDK pin. | `GENERATED-ARTIFACTS.6.17.4.1` |
| The focused-check evidence matcher misses valid `cargo --config … test` commands, so an actual native pass can be refused. The current slice retains its real native command/result and a separately executed formatting check; the matcher itself remains unrepaired | P2 engineering-owned repair at the next affected acceptance-instrument work, or before `PEER-COLLAB.4.4.9` activation, whichever comes first; preserve checked-bullet/owner and negative controls | `PEER-COLLAB.4.4.6.4.3.4.3.4.5.3.2.3.1.1` |
| Pinned rustfmt1.9.0 on rustc1.98.0 can return format0 and then fail its own check on the retained parser input. R0988 rechecks0/1,0/0,unchanged0/0; the project input is mitigated and its final formatting check passes. This does not repair the external formatter or waive the final check | any proposed repository toolchain pin update, or a candidate upstream fix selected for evaluation; qualify the retained counterexample and normal project checks before adoption | `PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.2.2.6.5` |
| Of the nine operator surfaces §18.5 lists, one is not served: the audit chain's checkpoint age, because no audit checkpoint is produced to measure. The other four the census found missing are served now | the first non-loopback deployment, or the G7 operations gate (ADR-022) | `.4.6.1`, `.4.6.1.3` |
| No trace exists and no telemetry leaves the process: there is no OpenTelemetry exporter, collector or span. Logs are JSON lines on stderr and metrics are pulled from `GET /v1/admin/metrics`. At one process on loopback a trace would hold one process | `rb-server` binds a non-loopback `--host`, or a second control-plane process is deployed | `PHASE-2.5.4` |
| There is no point-in-time recovery: a restore returns the database to its last `pg_dump`, and everything written since is lost. No write-ahead log is archived, no base backup is taken, and no recovery point or recovery time is measured. The roadmap promised it (§17.5, §20.4) | a profile above the Developer profile is about to be deployed, the owner-only Internet profile included | `PHASE-2.4.4` |
| A deletion request cannot be honoured. Evidence content is deleted only when its retention class falls due, and its tombstone keeps the metadata and digest; nothing deletes a tenant, its threads, events or grants on request, and no crypto-erasure exists. A tenant that exports and leaves (`docs/runbooks/tenant-exit.md`) is copied, and stays at the site it left. The roadmap promises both (§16.8) | a profile admits a tenant that is not the site owner's own (the public-enrollment profile), or the first deletion request arrives | `.11.72.2` |
| Database backups are plaintext: `scripts/backup.sh` writes an unencrypted `pg_dump`, which §17.5 asks to be encrypted | a profile above the Developer profile is about to be deployed, the owner-only Internet profile included | `PHASE-2.4.5` |
| A tenant holding a `confidential` thread cannot be exported: the classification's export control (§16.8) is not built, so the export refuses the tenant (`confidential_unexportable`) rather than carry the thread as `general` | a profile needs a tenant with `confidential` threads to leave a site: the instance of `.11.72.4`'s trigger that this promise would meet | `.11.72.4` |
| Of the roadmap's 1,302 promises, 94 have nothing built and 159 more are built only in part: each is listed, with its section and the searches that found nothing, in `docs/decisions/2026-09-30_the-roadmap-promise-census.md` and `docs/evidence/2026-09-30_roadmap-promise-census.tsv` | a phase, a profile or a claim in the book relies on one of them; the census is re-run for it | `.11.72.4` |
| Semantic introspection and autonomous diagnostic workflows are not assessed. This is a proposal, not a defect | the roadmap plans introspection | `.6.4` |
| The browser pack's worker is killed by the server-side spawner at its render deadline, which can interrupt the worker's own shutdown | the browser, credential or resource pack (`RB_ENABLE_R5R3RX`) is turned on in a claimed profile, or a gated pack becomes a default | `.7.3.1` |
| Retained browser storage has no aggregate quota, and a detached browser descendant is not contained by anything stronger than its process group | as above | `.7.3.2` |
| A browser invocation that failed or was not confirmed keeps its workspace, with no rule that ever retires it | as above | `.7.3.4.1` |
| In the credential broker, naming a binding is enough to select it: a tenant that types another tenant's binding name reaches that credential, and no authorization precedes the selection. No operator-granted binding exists yet | as above; the broker is part of the gated credential pack | `.11.14.3.10.1` |
| Declaring a decision rule on a thread stays optional, so a thread without one closes on the closer's word | no boundary in the deployment names a charter that does not exist (the orphan-charter query returns 0) | `.8.1.1.5.1` |
| The certificate authority issues node certificates, and no listener requires one: the server accepts plain loopback connections | the first non-loopback bind, or G6/G7 | `.11.4.7.2.1.5.2` |
| Node enrollment's development grant is neither signed nor recorded as an admitted administrative effect; enrollment is the development profile's unadmitted bootstrap | that bootstrap's replacement at the first non-loopback deployment, with mTLS | `.11.4.7.2.1.5.4.4` |
| A bound on an autonomous thread's side effects has no enforcement point: resolving a resource and submitting a snapshot carry no thread id | the first verb that attributes a side effect to a thread | `.11.4.7.2.1.5.3.2.3.4` |
| The adapter does not record its configured billing route, or which telemetry is actually observable (§14.5) | the adapter contract's next `SDK_VERSION` bump | `.11.4.7.2.1.5.3.2.4.1` |
| Store-and-forward works within a site only: work for an away node waits in its inbox and replays in order when it returns, but nothing holds or replays traffic between two sites, because there is one site and a second could reach it only through Internet exposure | a second ReasonBraid site, which needs non-loopback exposure (G6/G7) and the director's decision to federate across deployments | `PHASE-8.5.3.3` |
| Nothing crossing between two ReasonBraid deployments is signed: an agreement, a card or a receipt carries a digest, which suffices within one deployment and proves nothing to another | federation between independent deployments, which the roadmap places after v1 (§6.6) | `PHASE-8.1.5` |
| The MCP surface is the minimal profile: no advanced contribution fields or extended response kinds, no `ask_network` and no MCP resources, no dialler for the listen gateway, and no HTTP transport (stdio only). The MCP chapter lists each | each item's own event: an MCP client that needs a missing field or kind, opens a thread through MCP or reads by resource; an operator who must have the server dial an upstream MCP server; the workspace resolving to one `base64` version, then a client that cannot spawn a process | `PHASE-8.3.6` |
| Regions decide only where work may be sent: what a reader may see does not depend on region, and a tenant chooses no region of its own (the pairs are site-wide) | the first requirement that visibility depend on region, or the first tenant that must choose its own regions, such as a residency rule a profile or tenant states | `PHASE-8.5.5` |
| There is no OpenAPI document for the HTTP surface and no AsyncAPI one for the event streams. For the command protocol and the node channel, the published JSON Schemas and the protocol page stand in for them, held to the code by tests | an outside client that must call a route beyond the command protocol and the node channel, or a profile that publishes the HTTP API as a contract | `PHASE-8.6.9` |
| Adapter conformance is checked only for adapters written in Rust and run inside the node. Nothing checks an adapter or a resolver worker that runs as a separate program, because no protocol for one is published: a resolver's worker protocol is internal by decision, and a harness adapter is a Rust type. A node written in another language is checked separately, against the published node protocol (`INDEPENDENT-NODE`) | a resolver worker protocol, or any adapter contract carried over a wire, is published as an SDK surface | `PHASE-8.6.7.5` |
| Of the ten things §19.4 asks of an adapter, seven are not checked: its handling of provider rate limits, tool-call validation, policy projection into an adapter, typed provider error codes, whether `streaming: false` means one piece, the declared `provider_idempotency` (read by nothing), and secrets in what an adapter streams. The adapter chapter's *What §19.4 asks, item by item* shows each, and what does cover the rest | each item's own event, listed in that table and in the leaf: the first parseable rate-limit signal, the first tool-capable adapter, the first adapter declaring policy injection, the first failure a caller must tell apart by code, the first code acting on `streaming` or `provider_idempotency`, the first adapter declaring `provider_idempotency` true, the first adapter holding a credential | `PHASE-8.6.7.6` |
| A grant cannot narrow policy domains: no request, target or evaluator names a domain, so a boundary's permitted domains are compared to nothing | the first request, target or evaluator that names a domain | `.11.4.7.2.1.5.4.2` |
| A derivation's kind is not validated; any string is stored | anything branches on the kind, or the book documents a kind set | `.7.4.11` |
| A stored object and its snapshot are written by two statements, so a failure between them can leave an object no snapshot refers to | anything accounts for or collects snapshot objects, such as a storage quota or a sweep | `.7.4.12` |
| A node never marks its own dead-letter report delivered: the report stays pending in its journal and is sent again at the next reconciliation, which finds it already known | the first product reader of a node's pending outgoing events other than reconciliation (an operator surface, a count, a status line), which would show a delivered report as undelivered | `.4.4.11` |
| A deployment target's reporter, the one principal allowed to file its receipts, cannot be named or replaced after the target is registered, and a target registered before reporters existed takes no receipt; the failure is closed, a refused receipt | a target must take receipts from a principal other than the one it was registered with, or a target registered before reporters existed must take one | `.9.3.3.2.1` |
| A deployment assignment's `wave` is a label: nothing holds a later wave back until an earlier one succeeds, because the server records deployments and does not carry them out | the first code path that acts on a deployment assignment rather than recording it | `.9.3.3.4.1` |
| A pre-push gate failed once in fifteen runs and its evidence was lost; its instrument has seen no failure since, in 299 runs | the next occurrence, which the instrument captures unattended | `.11.26` |
| On Azure, the egress guard would let the fetcher reach the platform's host endpoint (`168.63.129.16`). Off Azure that address has nothing behind it | a cloud provider is chosen for the owner-only profile, or ReasonBraid runs on Azure | `.18` |
| Phase 3's storm tests ran at one server with one node per role, and only two storm controls were measured there: the open-call caps and call expiry. No churn or partition simulation, no multi-tenant storm test, no storm-grade circuit breaker, and no relevance or diversity evaluation of the ranking exist. Phase 3 closed without the subtraction record its last leaf required; it is written now, retrospectively (`docs/decisions/2026-09-30_phase3-subtraction-record.md`) | the public-enrollment profile (churn, partition and storm tests at scale), or the first measured under-selection on a non-loopback corpus (relevance and diversity evaluation) | `PHASE-3.7` |
| Internet exposure is not claimed. The exposure-profile candidate is built and frozen and has never been deployed, and G6's three external lines (an independently reviewed threat model, a penetration test, the prompt-injection action-boundary suite) cannot be produced by this project | the director's decision to open, then external judgement, never self-certified | `.14`, `.13.1` |

## Can this project still state its own release-gate position?

Five gate records exist — for G1–G2, G3, G4, G5 and G6–G7 — and between them they
count **35 verdict claims and 19 named deferrals**. Every one of those counts was
taken *before* the full source review. A sixth, G8's
(`docs/decisions/2026-10-02_phase8-gate-record.md`), was written on 2026-10-02,
after the review, from evidence the guard of record re-ran that day; the counts
above are the first five's.

⛔ **The records are not dishonest.** Each claims the evidence its test suites
carried at the time, and that is true. What none of them could know is whether
those suites *covered* the paths a later reading would find. That is the same
defect as a test whose name promises more than it exercises — one level up, at a
release gate.

The clearest case is G6–G7's line (2), *authenticated enrollment, rotation,
revocation and tenant-isolation tests*. Since it was counted as shipped, the
review has reproduced — live, against supported surfaces — five separate
cross-tenant defects inside that exact subject. All are repaired. The line has
not been re-counted.

**All five records have now been re-derived**, line by line, each verdict
carrying the command that produces it — G1–G2, G3, G4, G5 and G6–G7 — and
blocker C2 is closed. ⛔ No record's conclusion changed: G6–G7 remains *not met*
for Internet exposure and G3 remains blocked as binding use.

Of G6–G7's seven shipped lines, **three must be re-earned, two are narrowed and
two stand** — the [blockers page](blockers.md) carries the table, and the reasoning
is in `docs/decisions/2026-09-15_g6g7-shipped-lines-re-derived.md`. G3's seven
claims came out **three standing, one narrowed and three re-earned**; G4 must be
re-earned and G5's three stand. G4's last un-discharged strand — the R3 pack
advertising a `vm_container` sandbox it does not provide — is closed by the
correction described under [what a pack advertises](annex-acquisition.md#what-a-pack-advertises-and-what-is-actually-behind-each-line).

⛔ One of the seven turned out to be an **open defect** rather than a repaired
one. The product has two resource-acquisition packs, and they follow HTTP
redirects in opposite ways. The web fetcher refuses automatic redirects and
re-checks the destination at every hop. The Git pack checks the **first**
destination before it connects — including one written as a bare IP address — and
then follows up to five redirects automatically, with only a name-resolution hook
behind them. That hook never runs for a bare IP address, which the underlying
library states plainly in its own source.

So the gap was the **redirect hops alone**: a request the caller makes directly is
checked, and a hop that an origin sends it to was not. The exposure was therefore a
Git origin that redirects into a private address range, rather than a caller
naming one. The first published description of it overstated the gap by omitting
the pre-flight check, and was corrected the same day.

✅ **This one is repaired.** The Git pack's redirect decision now applies the same
destination policy the pre-flight applies, so a hop written as a bare IP address
is classified before anything connects, and a refused hop is named — the address
and the class it belongs to — instead of failing as a generic transport error. A
hop the policy allows is still followed, and the five-hop cap moved into the same
decision rather than being lost with the policy it replaced.

⚠️ **It was reproduced before it was repaired, and the reproduction is the part
worth trusting.** A local origin redirects to `0.0.0.0`, which classifies as a
reserved address and which the operating system routes to the local host — so the
same origin answers the redirected request and counts the hit. Against the
unrepaired client that counter read **one**: the refused destination was dialed and
replied. Against the repaired one it reads zero and the caller gets a named
refusal. A control that only checked for an error could not tell a classification
apart from a connection that happened to fail.

The same repair gave the name-resolution hook a voice: a host whose every address
is refused now says so, rather than returning an empty address list that surfaced
as an ordinary connection failure. That was never a safety gap — it failed closed —
but an operator could not tell it from an origin being down.

**A gate record's "shipped" count is a claim about the evidence available on its
date, not a current statement.** That was written while four of the five were
still un-re-derived; it stays because it remains the right way to read a dated
record, and because the re-derivations confirmed it — across the five, more
lines had to be re-earned or narrowed than stood unchanged.
