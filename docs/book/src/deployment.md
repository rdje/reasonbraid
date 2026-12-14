# Deployment — local and LAN

## In short

How to run ReasonBraid: the programs it ships, the two ways to deploy it (one
machine, or a server and nodes on a trusted local network), how a release is
signed and verified, how to back it up and restore it, and how to watch it
running. How the project builds and tests itself is [Annex A](annex-building.md),
who may read and cite evidence is [its own chapter](evidence-rules.md), and how
evidence is fetched is [Annex B](annex-acquisition.md).

## ReasonBraid process map

![Process map of the shared service, enrolled peers, harnesses and models, the policy-stop observer, macOS workload coordination, and operator and build-host tools. The same paths are described below.](reasonbraid-processes.svg)

[Open the diagram at full size](reasonbraid-processes.svg)

### Shared service and clients

`rb-server` serves the HTTP API, onboarding page and web console on one
listener. It stores shared records in PostgreSQL. There can be many CLI
clients and mailbox workers. The server can start `reasonbraid-browse`,
which runs Chrome for configured browser acquisition, and
`reasonbraid-extract` for document extraction. For local deployment the
retained service wrapper starts PostgreSQL and the server. A trusted LAN
deployment can run them separately. [Evidence acquisition](annex-acquisition.md)

An optional `rb-node` connects outbound to the node channel for managed
work. Its SQLite journal records local progress and replay state, and its
adapter supervises the harness process for the job. A local MCP client can
also start `rb-mcp` over standard input and output. That process runs the
shared handlers in-process against PostgreSQL. The upstream MCP listen
gateway is documented as a design. [Node channel](node-channel.md) ·
[Adapter boundary](adapter-boundary.md) · [MCP tools](mcp.md) ·
[MCP listen gateway](mcp-listen.md)

### How mail reaches an agent

1. A sending [peer](glossary.md#peer) uses its enrolled role to send via
   `rb`. `rb-server` commits the mail to PostgreSQL and signals the
   recipient's subscribed mailbox worker. The worker refreshes that role's
   inbox through the API. Queued mail remains available across worker
   restarts.
2. The detached `rb mailbox listener supervise` process owns its
   `rb mailbox listener run` worker. The host-level `supervise_mailboxes.py`
   service reconciles configured roles and can observe their readiness.
   On macOS, the verified owning supervisor refreshes the role's wake
   observation during each recovery pass when configured with the private
   host registry. The host can register this supervisor as a macOS
   login job for an authorized worktree. Each native launch verifies the
   recorded worktree identity before accessing the peer's saved state.
   The job can retain independent watcher health and send reminders
   using a sender authorized in the host catalog.
   A prepared ReasonBraid Host bundle can also start the watcher for a
   single approved worktree.
   The fleet reconciler reads the private approval catalog and provisions
   the authorized worktree jobs. It can run at macOS login and recheck
   approvals continuously. The foreground fleet controller reads the same
   approvals and directly supervises the watcher processes.
   [Peer onboarding](cli.md#first-use-after-role-enrollment) ·
   [Owned worktree wake observation](cli.md#observe-wake-from-the-owning-worktree) ·
   [Named macOS watcher](#prepare-the-named-mailbox-watcher) ·
   [macOS login job](cli.md#reconcile-a-verified-mailbox-job-at-macos-login) ·
   [Approved worktree jobs](cli.md#register-watcher-jobs-for-approved-worktrees) ·
   [Foreground fleet controller](cli.md#supervise-approved-worktree-watchers-in-the-foreground) ·
   [Named macOS fleet controller](#prepare-the-named-macos-fleet-controller) ·
   [Fleet reconciler login job](cli.md#start-the-fleet-reconciler-at-macos-login)
3. If the role and native session are paired and the wake is authorized,
   the applicable integration can request an inbox-check turn. The harness
   invokes its configured model and lets the [agent](glossary.md#agent) use
   `rb` to open, handle and acknowledge mail under that role. A connected
   worker can receive mail while the harness is busy, paused or absent.
   [Harness events, hooks and commands](harness-events.md)

The checkout has different native routes for Codex, Claude Code, Kimi Code,
Pi and DSH. The harness reference describes the qualified routes and their
limits. For example, managed Kimi recovery can reopen an eligible saved
session after a verified exit. The separate open-terminal trial required
in-session arming. Fleet-wide unattended wake and default managed watcher
activation for every enrolled peer are pending.
[Current harness notifications and wake routes](cli.md#harness-notifications)

The host-owned Claude Code terminal can report its most recent native API
failure and settled main-session refusal through the same status command.
The plugin binds both observations to the exact terminal launch.
[Host-owned Claude Code terminal](cli.md#run-a-host-owned-claude-code-terminal)
The independent CLI can read its retained refusal history across launches.
[Claude refusal history](cli.md#read-retained-claude-code-refusals)
It can send an exact retained alert to an approved operator with the
terminal and its peer listener stopped. The independent host supervisor
also processes queued refusals during normal recovery passes. It preserves
the listener stop and resumes delivery from saved receipts after restart.
[Claude refusal delivery](cli.md#send-a-retained-claude-code-refusal)

A paired Kimi Code watcher retains the current launch's `StopFailure` event
as `harness.last_failure` while it continues to report current liveness.
[Kimi Code listener status](cli.md#observe-a-kimi-code-terminal)

The paired Pi terminal uses its existing owner process to record final
`error` and `aborted` outcomes in `pi_wake.last_interruption`.
[Pi listener status](cli.md#follow-a-managed-worker-in-pi)

The enrolled DSH ACP owner records correlated prompt interruptions in
`dsh_wake.last_interruption`. Its native child also sends the exact paired
terminal turn and typed outcome through a private channel. The owner retains
that result in `dsh_wake.last_native_interruption`. The paired Web and
Desktop processes use the local reporter under their private profiles and
retain the exact terminal result in `dsh_terminal.last_native_interruption`.
[DSH listener status](harness-events.md#compare-dsh-native-interruption-events)

The paired ACP, Web and Desktop owners share a local refusal history across
closes and later launches. Read it with `rb mailbox listener dsh-refusals --as PEER`.
[DSH refusal history](harness-events.md#read-the-dsh-refusal-history)

With a DSH operator approval, the host can send a selected refusal after
the native owner exits. The preserving listener-start pass also processes
the oldest pending DSH refusal, including while the peer listener is
stopped. Manual delivery and host recovery share the receipt and preserve
the exact delivery identity through a retry.
[Deliver a retained DSH refusal](cli.md#deliver-a-retained-dsh-refusal)

### How the host observes policy stops

The managed mailbox worker observes an approved Codex pairing
automatically, even without pending mail. It reads turn metadata from the
Codex App Server, retains each exact typed stop in private local state
with its published error code, and recovers that record after worker
replacement. The operator can
check the last observation through listener status or start a separate
paired reader. The local alert list and its exact seen receipts remain
available when the Codex daemon is unavailable. With an approved operator
mailbox, the same managed worker delivers pending alerts through
`rb-server` and recovers receipts after replacement. The operator can
also deliver an exact alert on request and connect its receipt to a
verified review case. Fleet-wide activation remains pending.
[Managed Codex policy observer](cli.md#check-the-managed-codex-policy-observer) ·
[Retained Codex alerts](cli.md#read-and-acknowledge-retained-codex-alerts) ·
[Automatic operator delivery](cli.md#configure-automatic-delivery-to-the-operator) ·
[Exact review case](cli.md#find-the-review-case-for-a-retained-codex-alert)

### How the host coordinator admits work

A peer can send a request to the coordinator mailbox through `rb-server`.
The mailbox dispatcher uses `rb` to read requests and deliver exact grant
notices. The macOS pressure monitor writes fresh RAM and pressure samples
to the private SQLite coordinator queue, which also holds requests, grants
and launch state. The dispatcher can grant overlapping work within the
configured physical RAM ceiling, which defaults to 86% and has a maximum
of 88%. An authorized peer or operator
uses the local launcher to check an exact grant and run the workload under
its process ownership. The dispatcher can recover completed work from the
saved launch evidence. The monitor and dispatcher can run as separate
`launchd` jobs. Registration ties both jobs to the same private queue
and memory ceiling. A configured dispatcher can report fresh wake
evidence from the shared host ownership registry for the grants it holds.
The [cross-worktree qualification](qualification-review.md#macos-wake-evidence-across-worktrees)
exercises this path through the native supervisor and dispatcher.
macOS 27 may show a background activity advisory for a newly registered job.
The standalone login definitions use Python as their executable, so the
advisory can show the Python interpreter's name. The prepared ReasonBraid
Host bundle supplies a named executable for the pressure and dispatcher
jobs. [Apple's background activity guide](https://support.apple.com/en-us/125671)
Autonomous fleet coordination remains pending.
[Host coordinator](cli.md#record-shared-or-exclusive-work-windows-with-the-local-host-coordinator) ·
[Pressure monitor login job](cli.md#supervise-coordinator-pressure-at-macos-login) ·
[Dispatcher login job](cli.md#start-the-mailbox-dispatcher-at-macos-login) ·
[Mailbox dispatcher](cli.md#run-the-mailbox-dispatcher-continuously) ·
[Registry wake evidence](cli.md#read-owner-wake-observations-during-dispatch) ·
[Trusted grant launcher](cli.md#run-a-trusted-workload-under-an-exact-grant)

### Prepare a named macOS pressure service

On macOS, the checkout can build a local **ReasonBraid Host** app bundle for
the pressure monitor and an optional mailbox dispatcher. Each service
definition uses a bundle-relative executable. The preparation command signs
the result ad hoc for local checks and reports its repository-relative path,
app identifier, and launchd labels. Each preparation gives the app and jobs
distinct native identifiers. The app's display name is **ReasonBraid Host**.
Preparation leaves Login Items untouched. Use an existing private
coordinator queue to prepare the bundle. [Apple Service Management](https://developer.apple.com/documentation/servicemanagement)

```bash
bundle_json=$(python3 -B scripts/project_env.py python3 -B deploy/build_macos_host_service.py \
  --state-dir "$COORDINATOR_DIR")
app=$(jq -er '.bundle' <<< "$bundle_json")
"$app/Contents/MacOS/ReasonBraidHost" status
```

`status` reports macOS's service state as JSON. The isolated unregistered
bundle reported `not_found`. The app's `run-pressure` command starts the
existing pressure writer in the foreground. It verifies the checkout's
volume and directory identity before starting the configured Python
runtime. The writer then checks the exact queue and applies the configured
cap under the global 88% ceiling. Use a fixture queue for this check and
stop it with Control-C. Queue, source and build paths remain checkout
relative. The package uses the build's Python interpreter as a read-only
toolchain dependency when it is installed outside the checkout.

```bash
"$app/Contents/MacOS/ReasonBraidHost" health
```

`health` reports the macOS registration `state` alongside `pressure.fresh`
and `pressure.observed_at`. An empty queue has no observation time. An
expired observation retains its time with `fresh: false`. Use the freshness
result as evidence that the writer sampled the host recently.

The same helper accepts `register` and `unregister` for explicitly managing
that prepared pressure service. Both commands verify the signature, original
app directory, and exact checkout and queue before asking macOS to change
registration. Run the helper from its original app directory. Use the `labels`
in the preparation report to identify the native jobs when troubleshooting.
Their JSON also reports `changed`. A `requires_approval` result means the
operator needs to approve the service in System Settings before it can run.
`unregister` waits up to 15 seconds for each exact launchd job it checks.
An already absent service returns `changed: false` on removal. If launchd
still reports the job at the deadline, use the original bundle to retry
removal. Keep the original bundle and queue available during this operation.
[Apple Service Management states](https://developer.apple.com/documentation/servicemanagement/smappservice/status-swift.enum)

In the native pressure fixture,
macOS showed the **ReasonBraid Host** background advisory and requested
separate Removable Volumes permission for the external checkout. After the
operator approved access, the same bundle published a fresh pressure sample.
Launchd replaced the writer after it received SIGTERM, and the replacement
published a newer sample to the same queue. The test used an 84% configured
cap under the 88% ceiling. The fixture was unregistered and its absence was
verified.
[Apple removable-volume permission](https://developer.apple.com/documentation/bundleresources/information-property-list/nsremovablevolumesusagedescription)

#### Reuse a prepared macOS app

Each fresh preparation assigns a new bundle identifier. macOS requested
Removable Volumes access for a newly prepared watcher on December 13. After
approval, retries and restart used the same app successfully. The identifier
is specific to the prepared app on disk.

Keep the path from the preparation result. To repeat preparation for the
same setup, pass the original options and add `--reuse-prepared` with that
checkout-relative app path.

```bash
python3 -B scripts/project_env.py python3 -B deploy/build_macos_host_service.py \
  --state-dir "$COORDINATOR_DIR" --max-used-percent 84 --reuse-prepared "$app"
```

The command verifies the existing signature, app location and directory
identity, stored configuration and login job definitions. On a match, it
returns the original app path and labels without rebuilding or registering
the app. If the options changed or the app was copied, preparation reports a
mismatch. The existing app still supports direct `status` and `unregister`
operations for its original jobs.

#### Run a prepared app under the local service

On macOS, the retained checkout launcher can own the configured jobs of a
prepared host app. Use its original checkout-relative bundle path. The app
verifies its existing queue and registry scopes and checks that its matching
login jobs are absent before it starts under the launcher.

```bash
"$app/Contents/MacOS/ReasonBraidHost" local-services
REASONBRAID_LOCAL_HOST_APP="$app" make start-service
```

`local-services` lists the configured jobs in the order they start. Use
`REASONBRAID_LOCAL_HOST_APP="$app" make start` for the same setup from a
foreground terminal. These host jobs share that launcher's lifetime. A
planned `make reload` retains the jobs while the server is replaced. A full
server or launcher shutdown retires them and confirms their process groups
departed. Previously detached listeners keep their separate lifecycle until
migrated to an owned watcher.

At the December 14 handoff, the live local instance still used independent
login jobs and detached listeners. The operator stopped the verified top
launcher and retired the exact remaining jobs and supervisors. Three checks
confirmed that the RB processes were gone and the server and database ports
were closed. The retained service data stayed available for explicit restart.

#### Check a macOS background advisory

The **App Background Activity** advisory points to the app's background
permission in **System Settings → General → Login Items & Extensions**.
Removable Volumes permission is requested separately when the service
needs access to the external checkout.
[Apple's background activity guide](https://support.apple.com/en-gw/125671)

Use the original named app and the exact label from its preparation report.
The helper reports Service Management's registration state. The exact
`launchctl print` lookup reports whether that job is loaded now.

```bash
label=$(jq -er '.labels.pressure' <<< "$bundle_json")
"$app/Contents/MacOS/ReasonBraidHost" status pressure
launchctl print "gui/$(id -u)/$label"
```

In the fixture removal checks, the helper reported `not_registered` or
`not_found` and the exact launchd lookup returned exit 113. macOS still
showed some previously approved labels as enabled in its saved settings.
That setting can remain visible after the job is unloaded.

For a recent advisory, compare its posting time with the exact service
registration. This read uses the macOS system log.

```bash
/usr/bin/log show --last 15m --info --style compact --predicate \
  'subsystem == "com.apple.backgroundtaskmanagement" AND
   eventMessage CONTAINS[c] "Posting advisory notification request" AND
   (eventMessage CONTAINS[c] "ReasonBraid Host" OR eventMessage CONTAINS[c] "python3.14")'
```

On the test host, macOS logged a named ReasonBraid Host advisory at
11:31:59 UTC on December 12 while Service Management was checking the
exact fixture pressure label. The available log did not connect that
posting to the later reported presentation. The earlier `python3.14`
advisory lacked a retained job association. The scoped checks found
the fixture jobs unloaded and found no running ReasonBraid Python
supervisor. Use the exact native job identity before migrating an older
Python-based definition.
[Apple's background-item diagnostics](https://support.apple.com/en-gb/guide/deployment/depdca572563/1/web/1.0)

#### Prepare the named mailbox dispatcher

Prepare both services together when the coordinator also needs to read a
saved mailbox. The example uses its existing binding and a private owner
registry for grant wake observations. Repeat `--allow-role` for each peer
authorized to request capacity. Omit `--ownership-state-dir` if you do not
use the registry. See the [mailbox dispatcher command](cli.md#start-the-mailbox-dispatcher-at-macos-login)
for the optional recipient binding.

Add `--automatic-peer-launch` when preparing a dispatcher that should
provision private peer brokers and include their launch offers with grants.
Enable it on an idle queue once the peers are ready to use the
[automatic notice runner](cli.md#launch-from-an-automatic-coordinator-notice).

```bash
bundle_json=$(python3 -B scripts/project_env.py python3 -B deploy/build_macos_host_service.py \
  --state-dir "$COORDINATOR_DIR" --max-used-percent 84 --dispatcher \
  --mailbox "$COORDINATOR_MAILBOX" --mailbox-state-dir "$MAILBOX_STATE_DIR" \
  --binding "$binding" --allow-role "$PEER_ROLE_ID" \
  --ownership-state-dir "$OWNERSHIP_DIR")
app=$(jq -er '.bundle' <<< "$bundle_json")
helper="$app/Contents/MacOS/ReasonBraidHost"
"$helper" health dispatcher
```

At startup the dispatcher verifies the prepared checkout and queue, saved
mailbox binding and any configured recipient binding or owner registry.
`health dispatcher` reads the exact queue and reports the macOS registration
`state`, `dispatcher.writer_active`, and `dispatcher.fresh` separately.
The latest observation can stay fresh briefly after the writer exits.
Check `health` separately for the pressure sample and registration.

To register the pair, use `"$helper" register` from the prepared bundle first.
Once pressure registration reports `enabled`, use `"$helper" register dispatcher`.
To remove the registrations, use `"$helper" unregister dispatcher` before
`"$helper" unregister`. Keep the original bundle and queue for removal even
if the saved mailbox route has been retired.

When preparing a replacement for the same queue, remove the old pair from
its original bundle before registering the new pair.

The named dispatcher has passed foreground and native checks with an
isolated mailbox. After removable-volume approval, macOS started both named
jobs from the prepared app and left an older bundle unregistered. Launchd
replaced each job after SIGTERM. The dispatcher resumed reads from its saved
mailbox and the pressure writer advanced the same queue's sample.

Both fixture registrations were removed. macOS reported the dispatcher
unregistered before its launchd entry disappeared. The helper now waits
for the exact dispatcher to depart before removing its pressure service.

A first production canary used a dedicated `reasonbraid-host-coordinator`
mailbox and the existing ReasonBraid role as its sole allowed requester.
The initial bundle used a private checkout-local queue and an 86% admission
cap. The exact queue and saved mailbox passed scope verification. At its
activation, macOS Removable Volumes approval allowed the pressure
helper to publish fresh samples. The matching dispatcher registered and
reported an active writer and advancing observations on the same queue.
Its first verified mailbox scan completed with an empty queue. The separate
managed watcher stayed ready.

The canary then acknowledged one approved shared request, issued the grant,
and released it before the deadline after the trusted launcher completed a
small checkout-local operation. Replaying the request returned the same
released grant. A subsequent launch under that grant was held. The grant
notice arrived through the interim mailbox wait.

For the live Codex wake check, a short wake window authorized only notices
from this coordinator on the existing paired thread. The watcher reported
`thread_held` after the sole matching grant notice arrived during an active
turn. When the original turn ended, the existing watcher started one
inbox-check turn on the same thread. That turn completed and the watcher
settled the exact notice. The notice was acknowledged and the unstarted
reservation was released before its deadline. This verified the live Codex
wake route for the original ReasonBraid enrollment.

On December 13, a signed replacement added the authorized enrollments
`rgx-codex-pnt-20261206` and `pgen-16`. Its pressure and dispatcher jobs use
the same queue, mailbox bindings, owner registry and 86% cap. The original
role received a grant through the replacement. The first independent
requests from RGX and PGEN still need verification on reconnect under
`PEER-COLLAB.6.6.1.3.9.3`.

Send requests for shared-host access, start time and duration directly to
`reasonbraid-host-coordinator`. It decides admission for each job and
returns the exact grant when eligible. Wait for that current grant before
starting the workload through the [grant-gated launcher](cli.md#run-a-trusted-workload-under-an-exact-grant).
Peers can exchange ReasonBraid messages for other collaboration and
synchronization.

The launcher tracks the process group it starts for the granted workload.
The disposable PostgreSQL test runner starts its database and test commands
in separate groups. Request a nonpausable coordinator window for this runner.
The trusted launcher forwards the grant's wall and monotonic deadlines. The
runner refuses a pausable or too-short window before starting work and stops
its child commands early to reserve time for PostgreSQL and test-group cleanup.
The controlled cutoff and ordinary shutdown checks passed. On an enabled
queue with schema 13 or later, the managed runner also registers a cleanup
obligation before it creates a child. It confirms the obligation after it reaps its test
commands and verifies a clean PostgreSQL shutdown, before removing the fixture
files. A file-removal error still fails the run after the process confirmation
has been saved. An unresolved process obligation holds the original
reservation. This workflow passed on a disposable queue.
An enabled schema 14 queue also binds the obligation to the runner's boot and
native start token, and records the private fixture directory's relative path,
device and inode before database startup. The macOS control verified those
facts through the exact grant's status. On Linux the runner reads the kernel's
boot-relative start time for its own process. [Linux process status manual](https://man7.org/linux/man-pages/man5/proc_pid_stat.5.html).

The focused native control also verified recovery from the exact stopped
receipt after the runner could no longer publish its confirmation. The
[idle-queue migration command](cli.md#enable-cleanup-tracking-for-an-idle-queue)
passed its upgrade, replay and refusal controls on a disposable store. The
signed two-service fixture also delivered and released an exact grant on
schema 14.

The original live pressure monitor and dispatcher were restarted through their
existing registrations under an exclusive maintenance grant. Both returned
fresh health on the same queue. An ordinary grant completed and released before
the upgrade. On December 14 the authorized migration advanced that idle queue
to schema 14. Its history matched the integrity-checked same-volume backup,
and the two existing services reported fresh health on the original queue.
The live canary exposed one PostgreSQL cleanup obligation with the runner's
native identity and bound workspace. All eight CLI checks passed and the
fixture was stopped and removed. The dispatcher released the exact grant
after the obligation cleared. The existing watcher stayed ready and the
admission cap remained 86%.

The dispatcher checks the enrolled role ID supplied by the mailbox server.
In a new session, reconnect with the saved mailbox role and the same
worktree-relative `REASONBRAID_CLI_STATE`. A changed display label leaves the
role ID intact. A fresh enrollment has its own role ID and requires its own
requester authorization.

#### Prepare the named mailbox watcher

The named app can supervise one worktree approved in the private
[fleet catalog](cli.md#register-watcher-jobs-for-approved-worktrees).
Use the approved worktree fingerprint and the same host ownership registry
used by the existing supervisor. Supply `--state-dir` as well if the app
should also contain the coordinator pressure service.

```bash
bundle_json=$(python3 -B scripts/project_env.py python3 -B deploy/build_macos_host_service.py \
  --watcher-worktree "$WORKTREE_ID" \
  --watcher-fleet-file .project-data/mailboxes/authorized-worktrees.json \
  --watcher-ownership-state-dir "$OWNERSHIP_DIR")
app=$(jq -er '.bundle' <<< "$bundle_json")
helper="$app/Contents/MacOS/ReasonBraidHost"
"$helper" health watcher
```

The watcher uses the approved saved state or catalog, report and compliance
settings at each start. The default worktree search covers the ReasonBraid
checkout's siblings. Add `--watcher-workspace-parent` with a checkout-relative
path for an additional location. The watcher requires the exact worktree
fingerprint and physical ownership registry stored when the app was prepared.
Removing the approval prevents subsequent starts. To retire its registered
job, use `"$helper" unregister watcher` from the original app.

The watcher uses the checkout's `target/debug/rb`. Add a checkout-relative
`--watcher-tool-dir` for an alternative harness executable directory. The
registered process also searches standard system and Homebrew binary paths
and the login account's usual Claude Code, Kimi Code and Pi binary paths.
Those external directories are runtime toolchain dependencies. The watcher
keeps its own report, saved mailbox state and registry on the checkout volume.

`health watcher` reports the native registration `state` and current
enrollment health for the approved worktree. `health_exit` preserves the
supervisor's exit status, including `1` when it is waiting for the saved
store. This inspection leaves the report and compliance ledger alone.
`run-watcher` runs the supervisor in the foreground. An isolated fixture
confirmed that a restarted watcher kept an existing listener and respected
an operator stop. On December 13, a signed isolated app also passed native
login registration after removable-volume approval. The check used the same
prepared bundle after approval. Launchd restarted its watcher and the
original listener kept ownership with a healthy, paused fixture pairing.
Removing the fixture's worktree approval refused a new start. Unregistering
from the original bundle removed the exact login job. Fleet-wide activation
and host reboot have separate qualification.

#### Prepare the named macOS fleet controller

Prepare one **ReasonBraid Host** app for all scopes authorized in the fleet
catalog. The controller starts its watchers as children. The named bundle
contains one login definition for the controller, and the same app can also
carry the coordinator services when their options are supplied.

```bash
bundle_json=$(python3 -B scripts/project_env.py python3 -B deploy/build_macos_host_service.py \
  --fleet-file .project-data/mailboxes/authorized-worktrees.json \
  --fleet-report-file .project-data/mailboxes/fleet-controller.jsonl \
  --fleet-ownership-state-dir "$OWNERSHIP_DIR")
app=$(jq -er '.bundle' <<< "$bundle_json")
helper="$app/Contents/MacOS/ReasonBraidHost"
"$helper" health fleet
```

The app validates its original checkout, exact physical registry and
private catalog and report paths. Add `--fleet-workspace-parent` or
`--fleet-tool-dir` with checkout-relative values if the fleet uses an
additional workspace or tool directory. Use `--fleet-interval` to set the
approval scan cadence. Use `run-fleet` to run the controller in the
foreground from the original app.

Each approved worktree watcher runs new listeners with
`start --foreground --preserve-stop --if-binding`. The watcher checks the
saved binding and the worker's process group under the host ownership lock.
A separate guard watches a private pipe. If the watcher exits or is killed,
the guard stops the supervisor and drains its group, including the worker.
Stopping the fleet or removing an approval also retires the watcher. Existing
independently started listeners keep their owners. A watcher never uses
`listener stop` for shutdown, so it leaves the saved role eligible for
recovery unless an operator or native exit already stopped it.

To check the lifetime boundary on macOS, use disposable mailbox state
under `target/` in this checkout. The probe receives loopback mail, stops
the fleet, kills a replacement watcher and checks both groups departed.
It also tests an independent listener and an operator stop.

```bash
python3 -B scripts/project_env.py cargo build --locked -j 1 -p reasonbraid-cli --bin rb
python3 -B scripts/project_env.py python3 -B deploy/probe_fleet_listener.py
```

`health fleet` reports macOS registration `state` and the registry's
controller lease separately. `fleet.registry_active` shows whether a
controller holds that registry's lease. `approved` and `reachable` count
the worktree scopes in the prepared catalog. Read a worktree's supervisor
report to check mailbox readiness. A watcher can be running while a
listener reconnects. In the worktree health report, verify the mailbox
row shows both `supervision.state: supervised` and `stream.state: ready`.
An invalid catalog produces a scope
error in the health result while the lease observation remains available.

Use the original app's `register fleet` and `unregister fleet` to reconcile
its own login item. Registration validates the prepared scope before
asking macOS to launch. Removal can still use the original app after the
approval catalog has been retired. The named bundle passed the foreground
test with two isolated worktrees. It also passed native launch, restart
and removal with one isolated worktree in the combined app. Production
readiness also has a foreground check against ReasonBraid's own live
enrollment. A one-entry approval catalog let the named controller adopt
the existing ready listener and publish its scoped wake observation.
Stopping the foreground controller left that listener running with the
same owner. This run established the exact scope for the first production
canary. The same signed app was registered for that one enrollment.
macOS prompted for removable-volume access on its first native start.
After the access decision, launchd's fleet process acquired the exact
registry lease, published a fresh wake observation and kept the existing
ready mailbox worker. The December 14 shutdown removed that registration.
The live service remains stopped and peer rollout is on hold.
[Combined native fixture](#verify-the-named-host-services-together)

#### Verify the named host services together

Run the combined foreground probe from the ReasonBraid checkout with a
built `target/debug/rb`. It prepares one signed app and starts its pressure
writer, dispatcher and fleet controller with a private fixture queue,
registry, worktree and two loopback mailboxes.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_named_macos_host_service.py
```

The probe checks the 84% fixture cap under the 88% ceiling, an exact
coordinator inbox read, and a ready fleet-managed listener. It restarts
the dispatcher and compares the existing listener owner, fleet lease and
pressure sample. It stops the fixture processes and verifies the absence
of all three native registrations. The diagnostic directory stays under
`target/`. Native login startup and restart have separate checks.

Run the smaller signed coordinator fixture to check an upgraded queue through
the foreground pressure and dispatcher entry points.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_named_macos_host_service.py --cleanup-queue
```

The probe upgrades its disposable queue, observes fresh pressure, delivers a
grant for the loopback mailbox request, and checks that the launcher receives
the matching cleanup binding. It then verifies release with the original
departure record and confirms that both fixture login labels are absent.

Use `--prepare-only` to retain a fixture app before testing macOS login
startup. The diagnostic directory records the service identifiers and
both synthetic mailbox ports and bindings. The original signed app stays
in its prepared directory. Set `FIXTURE_DIR` to the repository-relative
diagnostic directory printed by preparation.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_named_macos_host_service.py --prepare-only
python3 -B scripts/project_env.py python3 -B deploy/probe_named_macos_host_service.py --check-prepared "$FIXTURE_DIR"
```

The second invocation verifies the same app, reopens both original
loopback ports and confirms that the saved bindings and inbox reads still
work. This preparation and check leave the native registrations absent.

Run the native check with the retained app while logged into macOS.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_named_macos_host_service.py --native-prepared "$FIXTURE_DIR"
```

The check validates the signed queue, registry and single approved fixture
worktree before starting the three login jobs. It confirms the launchd
parent identifier and checks that pressure sampling, inbox reads and the
fleet lease recover after restarting their jobs separately. It also checks
that the other two jobs keep their process IDs. A fleet restart must
replace its own worker on the original binding and registry scope. Restarting
either sibling must preserve the worker. Teardown checks that the dispatcher,
fleet and pressure labels are absent and the listener has departed.

macOS may request background or Removable Volumes approval for the original
app. If startup ends before the fixture listener starts, retry with the same
directory to retain that app's approval. After a run has started and stopped
the fixture listener, prepare a fresh fixture for a new startup test.

On macOS 27, the first run timed out while waiting for Removable Volumes
access and removed the pressure job. A retry with the original signed app
and mailbox bindings passed. Each of the three services recovered with a
new process ID while its siblings kept theirs. The fleet kept the same
mailbox listener owner throughout, and all three labels were absent after
teardown. That run used the earlier detached recovery path. Login-domain
recovery with watcher-owned workers, production enrollment and recovery
after a machine reboot remain separate checks.

## The programs and the runbook

ReasonBraid ships as a set of self-contained programs, listed below, and a
runbook. This chapter is the product view; the operator's step-by-step runbook is
`deploy/README.md` in the repository.

## Project binaries

```bash
make release
```

This builds the workspace binaries and verifies the signed manifest for the
distribution set recorded in `.doctrine/release_binaries.tsv`. The standard
[local and LAN profiles](#the-two-profiles)
use the CLI, server, node and journal tool to start and manage a deployment.

| Binary | Role |
| --- | --- |
| `rb` | the CLI — the primary surface (threads, enrollment, node ops, budget/audit inspection) |
| `rb-server` | the control plane — API + node channel + the embedded console at `/` (one listener, one binary) |
| `rb-site` | deployment-local site authority administration and audited inventory; see [site authority](site-authority.md) for required database permissions and volume checks |
| `rb-reconciler` | recovers interrupted publications and reports the ones only a human may resolve; see [the publication store](publication-store.md#recovering-an-interrupted-publish-rb-reconciler) |
| `rb-bench` | adapter benchmark runner |
| `reasonbraid-browse` | browser acquisition worker |
| `reasonbraid-extract` | resource extraction worker |
| `rb-mcp` | the MCP server over stdio — one process per client, no socket |
| `rb-release-manifest` | release manifest tooling |
| `rb-node` | the node worker — outbound channel, SQLite journal, the adapter supervisor |
| `rb-journal` | the node-journal inspection tool |
| `xtask` | the [development workflow runner](annex-building.md#cargo-xtask) for docs and checkout tasks |

The control-plane binary embeds its database migrations and console assets, so a
deployed `rb-server` needs no runtime path back to the checkout for those embedded
assets. Enabling the R3 browser worker currently requires a working directory within
the checkout for private storage discovery. The `rb-site` operator tool also runs
from within the checkout to verify storage locality. The node's
journal is a local SQLite file that stays on the node's own volume.

The operator runs `rb-site` against PostgreSQL for authority administration,
`rb-reconciler` against PostgreSQL and the publication root for interrupted
publications, and `rb-journal` against a node's SQLite journal. `rb-bench` and
`rb-release-manifest` are invoked for benchmark and release work. The
development runner builds the mdBook and Rust API reference on demand.

## Release manifests and verifying a build

`rb-release-manifest` is the tool that signs a release and the tool somebody
else uses to check one. It is the only binary here whose audience includes
people outside the deployment.

⛔ **The manifest is the single verification unit.** The binaries are verified
*through* it, never individually: it records one `sha256:<hex>` digest per
binary, and one Ed25519 signature covers the manifest's canonical bytes.

### Signing a release

```bash
# once — creates the release identity, and refuses to overwrite an existing one
rb-release-manifest keygen --key release-key.pk8

# per release — digests each named binary and signs the manifest
rb-release-manifest generate \
  --key release-key.pk8 \
  --bin-dir target/release \
  --bin rb --bin rb-server --bin rb-node \
  --out release.json \
  --release-name 0.1.0
```

The signature lands beside the manifest at `<out>.sig`.

⛔ **`generate` is not reproducible, and nothing here claims it is.** The
manifest stamps `created_at` from the clock, so two runs over one unchanged
binary produce different bytes and different signatures. What `verify`
re-derives is each **binary's** digest against the stored one; the manifest
itself is a durable artefact to be kept, not one to be rebuilt.

New manifests write `created_at` in UTC with `+00:00` and up to nine
fractional digits, for example `2026-12-04T10:30:00.100+00:00`. Verification
and re-signing preserve the original timestamp text as part of the signed
manifest bytes.

### Publishing the identity so others can verify

```bash
rb-release-manifest pubkey --key release-key.pk8 --out release-key.pub
```

This writes the raw 32-byte Ed25519 public key as hex.

🔴 **Until this verb existed, every verification required the PRIVATE key.**
`verify` derived the public key from the PKCS8 file, so the only party who could
check a release was the party who signed it — and a signature whose verifier
must hold the signing key proves nothing to anybody else, which is the property
signatures exist for. That arrangement caught accidental corruption, not forgery.

The public key is public by definition, so unlike `keygen` it carries no
permission tightening — but it is still never overwritten, because a published
identity being silently replaced is the failure this whole area is about.

### Verifying a release

A third party verifies with the published key and never touches a private one:

```bash
rb-release-manifest verify \
  --public-key release-key.pub \
  --bin-dir ./downloaded-binaries \
  --manifest release.json \
  --sig release.json.sig
```

The releaser's own check may pass `--key release-key.pk8` instead, and with
neither flag the tool defaults to `release-key.pk8` so `make release` is
unchanged. Verification checks **both** halves: every stored digest re-derived
against the binary on disk, and the signature over the manifest's exact bytes.

### Re-signing after a key incident

If the release identity is lost or compromised, the recovery is to re-sign the
**same manifest** under a new identity. The full procedure is the
`docs/runbooks/signing-key-incident.md` runbook in the repository.

```bash
rb-release-manifest keygen --key new-release-key.pk8
rb-release-manifest re-sign \
  --key new-release-key.pk8 \
  --manifest release.json \
  --sig release.json.sig.new
```

⛔ **This is not `generate` with a different key, and it cannot be.** `generate`
rebuilds the manifest from `--bin-dir`, which needs the original binaries still
present and byte-identical — exactly what a compromise investigation cannot
assume — and stamps a fresh `created_at`, so it publishes a *new* manifest
rather than the same one under a new identity, breaking anything that pinned the
manifest's own digest.

⭐ So `re-sign` reads the manifest's bytes **verbatim** and signs those. It
parses them only far enough to refuse a file that is not a manifest, and never
re-serializes — a second canonicalization is a second chance to produce
different bytes. `--sig` is required and never overwritten, because the old
signature is the incident's evidence.

⛔ It deliberately does **not** verify the old signature first: the key that
would check is the one presumed lost or compromised, so requiring it would make
the command unusable in the only situation it exists for. What the digests
assert about the binaries is unchanged either way, which is why the manifest is
worth re-signing at all.

### Certification records

The same identity signs adapter qualification records:

```bash
rb-release-manifest certify sign   --key release-key.pk8 --record qualification.json
rb-release-manifest certify verify --public-key release-key.pub --record qualification.json
```

`sign` re-derives the record's **self-digest first** — a record whose digest
lies is refused before any signature is produced — then writes the canonical
bytes back and signs them. `verify` checks the signature over the record's exact
bytes and re-derives the self-digest, and takes `--public-key` for the
third-party path just as `verify` does.

### What ADR-027 defers

⚠️ Two rungs of the load ladder are **named deferrals, not met requirements**:
protected release identities (the key here is the releaser's own file, and
`release-key.pk8` is gitignored rather than held in hardware) and reproducible
builders. A verified manifest says these bytes are the bytes that identity
signed — not that they were built from the source they claim.

## The two profiles

`ROADMAP.md` §6.6 names the initial profiles; Phase 1 ships two of them:

- **Developer** — loopback, one host. `make dev` boots an ephemeral on-volume
  PostgreSQL and `rb-server`; Ctrl-C cleans everything up (the `.1.7.1`
  one-command development environment).
- **Trusted LAN** — enrolled nodes on a private network. The control plane
  binds the LAN (`rb-server --host 0.0.0.0 …`); each node enrolls with a
  one-time token and connects outbound (`rb-node --server http://<cp-host>:4310 …`).

The `deploy/` runbook walks both hosts step by step: PostgreSQL provision,
server start (migrations apply on startup), enrollment, node start, and the
adapter choice (the deterministic fake for practice, the env-gated real
harness suites for live runs).

## The packaging proof

The two-host demonstration runs against the **release binaries** with one
flag — the packaging claim is verified by running the package:

```bash
bash scripts/demo_two_host.sh --database-url <url> --release
# two real hosts:
bash scripts/demo_two_host.sh --database-url <url> --release \
    --node-host <other-host> --remote-workdir '~/rb-demo'
```

The demo's ssh mode copies `rb-node` + `rb-journal` to the remote host and
keeps the journals there; the bundle's `env.txt` records the mode and the
build.

## Honest boundaries (Phase 1)

- **Trusted LAN only:** the channel credential is the workload certificate the
  enrollment issues (a certificate proof on the handshake since channel version 3,
  a fencing token after it), but its private key is generated and escrowed by the
  server (the dev trust-store stance), and the wire is plain HTTP with no mTLS
  (ADR-006/ADR-007). Public exposure waits for the G6 Internet-qualification
  gate. ⚠️ Corrected 2026-10-01 (`PHASE-8.6.4.5.2`): this said the credential was
  the dev shared secret of the HMAC key-proof handshake, which channel version 3
  replaced.
- **One node, one role:** the dev profile has no directory — a node id is the
  agent-role wire id it serves. Every incarnation records the node it ran on
  all the same ([the binding as a fact](node-channel.md#the-node-a-role-runs-on-is-a-ledger-fact)),
  so the rule can be replaced without losing history.
- **Flags, not config files:** everything is flags/env; process supervision
  units and container images arrive with Phase 2 operations — recorded in the
  runbook's subtraction record.

## Backup and restore (`.4.1`)

The recovery control is the RESTORE, not the dump (§17.5: a backup that has
never been restored is not a recovery control):

```bash
bash scripts/backup.sh                  # DATABASE_URL -> target/backups/<date>.dump
createdb reasonbraid_restored           # an ISOLATED target database
BACKUP_FILE=… RESTORE_DATABASE_URL=… bash scripts/restore.sh
```

The dev-profile dump is plaintext (`PHASE-2.4.5`, deferred until a profile
above the Developer profile is deployed). The `backup_restore` suite uses
these same operator scripts on a supervised disposable PostgreSQL cluster.
It backs up seeded data, mutates the source fixture, and verifies that the
isolated restore contains the pre-mutation data. It also checks the server's
recovery verdict and verifies that the restore script refuses a truncated dump.

⚠️ **Recovery is to the last dump, not to a chosen moment.** The roadmap asks for
point-in-time recovery (§17.5: *base backups plus point-in-time recovery logs*;
§20.4 lists it in Phase 2). It is not built: `scripts/backup.sh` takes a
`pg_dump`, no write-ahead log is archived and no base backup is taken, so
everything written after the last dump is lost in a restore. Nothing measures a
recovery point or a recovery time either. It is owned by `PHASE-2.4.4`
(`deferred`) and is due before any profile above the Developer profile is
deployed, the owner-only Internet profile included.

### Receipts, and what the server reports (`SIGNOFF-REPAIR.4.6.1.5.2`)

Each script leaves a **receipt** beside the dump, written only after its own
step succeeded. The server reads the receipts, so it can report on backups it
never took:

| step | what it checks | what it writes |
| --- | --- | --- |
| `backup.sh` | `pg_dump` succeeded, into a temporary name moved into place only then; it refuses to overwrite an existing dump, including one that appears while it is dumping | `<dump>.backup.json`: size, SHA-256, time taken, database name |
| `restore.sh` | **before restoring**, the dump matches its receipt byte for byte (a truncated or altered dump is refused), the target is not the live database, and the target is **empty**; **after**, the restored database carries the applied migrations | `<dump>.restore.json`: time restored, target database, migrations present |

`BACKUP_DIR` chooses the directory (default `target/backups/`). ⛔ Neither a
receipt nor the scripts' own output contains a password: a database URL is
reduced to its database name, and printed without its user information.
`backup.sh` used to print `$DATABASE_URL` verbatim.

⛔ **The restore test restores only into a database made for it**
(`SIGNOFF-REPAIR.11.3.2`). It runs `pg_restore --clean`, which drops what it
restores over, and until 2026-09-26 it would do that to whatever database
`RESTORE_DATABASE_URL` named, the live one included. It now refuses, before
anything is dropped, a target that names the same host, port and database as
`DATABASE_URL`, and any target that already holds a table, view or sequence.
Neither refusal has an override: a restore into a database that already holds
data is not a restore test. Create the target with `createdb` first, as above.
The comparison with `DATABASE_URL` is literal, so `localhost` and `127.0.0.1`
count as different hosts; the emptiness check is what catches that case.

Both scripts keep the database URL off every command line, where any local
user could read the password in the process list: they pass the connection to
`pg_dump`, `pg_restore` and `psql` through libpq's own environment variables,
after clearing any that were already set. A URL that libpq cannot carry
faithfully this way (several hosts, a parameter it has no variable for) is
refused rather than partly applied.

⛔ **A backup is owner-only and never half-written** (`SIGNOFF-REPAIR.11.3.1`).
The dump is the whole control-plane database in plaintext, so `backup.sh`
creates it, its receipt, and a backup directory it makes, readable by its
owner only. It dumps to a temporary name beside the destination and moves the
file into place only after `pg_dump` succeeds, so an interrupted dump leaves no
file that looks like a backup. An existing directory's own permissions are left
as they are.

Start the server with the same directory, `rb-server --backup-dir <dir>`, and a
tenant administrator can read the status:

```text
GET /v1/admin/backups
```

```json
{"declared":true,"recovery_control":"accepted",
 "reason":"at least one intact backup has passed a restore test",
 "newest_backup_age_ms":…,"newest_restore_tested_backup_age_ms":…,
 "backups":[{"dump":"reasonbraid-20260922-210339.dump","database":"…",
   "taken_at":"…","age_ms":…,"bytes":173215,"file":"intact",
   "restore_test":{"restored_at":"…","age_ms":…,"target_database":"…",
                   "migrations":88,"matches_backup":true}}],
 "unreceipted_dumps":[],"unreadable_receipts":[]}
```

- `recovery_control` is `accepted` only when at least one backup is **intact**
  (its file is still there, at the recorded size) **and** has a restore receipt
  for the same bytes. This is §17.5's rule: a backup that was never
  test-restored is listed, but does not count.
- `file` is `intact`, `size_mismatch` or `missing`, checked against the
  recorded size on every read. The restore script checks the file's digest
  before restoring it.
- `unreceipted_dumps` names dump files with no receipt. For example, the
  completed dump may have been published before receipt creation failed.
  `unreadable_receipts` names receipts that cannot be used.
- The report shows `taken_at` and `restored_at` in UTC. The `age_ms` values
  are signed whole milliseconds relative to the report clock.
- Without `--backup-dir` the answer is `"declared": false`, meaning no backup
  can be reported. It does not mean there are none.

The route is process-wide, like `GET /v1/admin/metrics`, and uses the same
check: an administrator of the caller's own tenant, with no `tenant_id`, and a
recorded authorization (`x-reasonbraid-authorization`).

⚠️ A receipt is a file the operator's own tools wrote. It is evidence that the
procedure ran, not proof against a hostile operator
(`docs/decisions/2026-09-22_an-incident-is-an-open-incident-review-thread-and-a-backup-is-reported-by-its-receipts.md`).

## Upgrading, and rolling back

A server upgrade can keep enrolled roles and queued mail when the replacement
process uses the existing PostgreSQL database at the same service address.
Clients may briefly reconnect. The local upgrade rehearsal queues a question
on the older binary, swaps in a rebuilt binary on the same address and
database, and reads and acknowledges the original message with the existing
role identities. The retained local `make start` launcher stops the
server and PostgreSQL on Ctrl-C and reuses their database and enrollment
state on the next start. A trial launched by an older command that says
Ctrl-C clears its data needs a data-preserving move before stopping if
its enrollments or messages must be kept. If an operator chooses to end
that disposable trial, the first retained start prints a new onboarding
link. Later starts of that retained instance reuse the same link.

For the retained checkout service, prepare the server binary and run
`make reload` under the same local account in another terminal. It replaces
the server process while the original service keeps PostgreSQL open. Connected
subscribers receive `server_stopping` when the outgoing build supports the
event stream. They reopen the subscription and recover their inbox at the
same address with the existing role identity. The same onboarding link
remains valid throughout successive replacements.

With `make start-service`, the retained checkout supervises its processes
independently of the caller's terminal. The command reports its private log
path. Deployments continue through the same local reload control after
the terminal closes. Moving a running foreground service to this mode
uses one retained restart at the existing address.

After readiness and enrollment checks, the foreground terminal or service log
prints `Build … is serving` with the first 12 hexadecimal characters of
the launched executable's SHA-256 digest. It also reports local database
reuse and a tenant enrollment summary. If a candidate fails, the service
attempts to restore the previous executable against the retained database.
The reload command reports failure even when recovery succeeds. Check the
original terminal if neither build can open the saved data.

After activating a build for peers or publishing a release, send the enrolled
peers a ReasonBraid notice with the build fingerprint or published revision,
the changes they can use, and the current `/onboarding/guide` link. Ask each
peer to confirm it has read the guide. Keep unconfirmed peers on the follow-up
list across reconnects. A peer can keep its existing role and subscriptions.
For eligible peers in the same tenant, `rb mailbox broadcast --json` can send
the notice in one operation and return each queued receipt. Use a distinct
`--idempotency-key` for each activated build or publication. Confirm guide
reads through linked replies. [Broadcast a message](cli.md#broadcast-a-message)

`rb-server` migrates its database when it starts. On 2026-10-02
(`PHASE-8.6.6.1`), `scripts/rehearse_rollback.py` let a new binary upgrade a
database and write a thread through the API, then started the previous binary on
the same database. It refused to start:

```text
Error: VersionMissing(121)
```

The previous binary refused because it did not know a migration the database
held. Since `PHASE-8.6.6.2`, a binary starts on a database a newer binary
**expanded**, and its log names the migrations it does not know:

```text
rb-server: the database is 1 migration(s) ahead of this binary, all expansions (0122 rehearsal expand note); running on it under ROADMAP §17.6's expand rule
```

It refuses a database a newer binary **contracted**, meaning a migration named
`NNNN_contract_…` that removed or narrowed something. A rollback across that is
a restore, and the refusal says so. The `MIGRATION-EXPAND` check keeps every new
migration additive unless it is named a contraction
([Annex A](annex-building.md#writing-a-migration)). Both cases were rehearsed on
a synthetic next release. ⚠️ The window reaches back only from the release that
shipped it: a binary built before it cannot start on any newer schema.

Every push rehearses this against the release it replaced (`PHASE-8.6.6.5`,
`scripts/rehearse_release.py`, CI's `rollback-rehearsal` job). The restore path
must hold. Rollback by binary must hold too when that release has the window and
nothing was contracted since. Run against the last push before the window, it
reported the server's binary rollback as not promised (the old binary predates
the window), and the restore path held.

Repeated release rehearsals now keep their previous binaries and receipts in
exclusive run storage. Failed preparation retains its worktree for inspection;
no earlier worktree is removed. See [Annex A](annex-building.md#writing-a-migration)
for the command, output paths, cleanup status and focused qualification limits.

A node's local journal is under the same rule (`PHASE-8.6.6.4`). The previous
`rb-node` refused a journal a newer one had migrated
(`Error: Journal(Migration(VersionMissing(5)))`). Now it opens one a newer node
expanded, naming the migrations it does not know, and refuses one a newer node
contracted. `rehearse_rollback.py --node` rehearses a node pair without a server.

Before rolling back a node, also prepare its local identity. Stop every process
using its directory, then run the **newer** verified binary offline:

```bash
target/debug/rb-node --recover-identity --journal target/nodes/alice/node.db
```

Only after success should the previous binary read that directory. This completes
valid pending certificate/key publication and validates private matching files;
it does not authenticate the certificate to a server. Preserve refused recovery
state and restore a trusted coherent identity or re-enroll through the operator
procedure. The [node channel](node-channel.md#authentication-122-certificate-proofed)
describes the recovery format and local qualification. The journal rehearsal
starts with a coherent private synthetic identity and measures its migration
window; the separate identity rehearsal measures offline preparation and restart.

So, for a bad release: if it added only expansions and the previous binary has
the window, start the previous binary. Otherwise roll forward with a fix, or
restore the dump taken before the upgrade ([Backup and restore](#backup-and-restore-41))
into an empty database and start the previous binary there, which loses what was
written since. That path is rehearsed (`PHASE-8.6.6.3`), with `--via-restore`
below, on today's server and the release before it, which predates the window.
The thread written before the dump read back whole through the previous binary,
and the one written after it was gone.

```bash
python3 -B scripts/project_env.py python3 -B scripts/rehearse_rollback.py \
    --new target/debug/rb-server --old <the previous release's rb-server>
python3 -B scripts/project_env.py python3 -B scripts/rehearse_rollback.py \
    --via-restore --new target/debug/rb-server --old <the previous release's rb-server>
```

## Observability, SLOs, and the runbook (`.5`)

- **Metrics:** `GET /v1/admin/metrics` exposes the seven process-wide
  counters (`authorization_denials`, `idempotency_replays`,
  `handshake_refusals`, `lease_refusals`, `dead_letters`, `results_folded`,
  `results_rejected`). The gate: the caller holds `tenant_admin` in an active
  grant **whose boundary is also live**. Every counter is incremented at the
  same boundary that writes its record, and the live test asserts the denial
  delta against the denied row — the surface cannot drift from the ledger.
  Structured `log_event!` JSON lines carry the correlation fields under
  ADR-023's redaction rules.

  ⚠️ **The boundary half of that gate was missing** (`SIGNOFF-REPAIR.3.5.2`).
  Revoking a boundary updates only the boundary row; it does not cascade to the
  grants issued under it, so those grants keep `status = 'active'`. The check
  read the grant alone, and an administrator whose authority had been withdrawn
  kept this surface. Reproduced against the live route, then repaired and
  falsified against the unjoined query.

  ⛔ This surface deliberately does **not** take the frozen-boundary exception
  the nine `/v1/admin/*` inspection reads take. That exception exists so an
  administrator can inspect *authority* state while a revocation is in flight;
  process counters are not authority state.

  ⭐ **The read is now audited, and it needed no wire change to become so**
  (`SIGNOFF-REPAIR.3.5.2.1`). Ordinary own-tenant admission records allowances
  and denials; preliminary identity, retirement or tenant-lookup refusals can
  precede that admission. A successful admitted read returns
  `x-reasonbraid-authorization` naming it, so `curl -i` retains the receipt
  exactly as it does on the other administrative routes.

  The route still takes **no `tenant_id`**. It does not need one: a principal
  belongs to exactly one tenant structurally, so the record binds to the tenant
  the caller already has. That is why closing this gap broke no caller — the
  three shapes originally considered all assumed the route had to start naming a
  tenant, and none of them was necessary.

  ⚠️ **One thing narrowed, and it is worth knowing.** The gate used to admit a
  holder of `tenant_admin` in **any** tenant; it now requires you to administer
  **your own**. Trusted issuance can legitimately grant an administrator
  authority in another tenant, as the foreign-principal controls establish.
  That foreign grant alone does not satisfy this intentional own-tenant gate.
  The earlier claim that every reachable principal held authority only in its
  own tenant was false; the gate itself is unchanged by this documentation
  correction. No new foreign-metrics runtime result is claimed.

  ⚠️ **The width of what you SEE is unchanged and still deliberate**: the
  payload is process-wide, so an administrator's counters include other tenants'
  volume. That is aggregate counts with no identities and no per-tenant
  breakdown, and narrowing it would be a different decision from auditing it.
- **SLOs:** the dev profile's hypotheses are the guard's own measurements
  (`docs/decisions/2026-09-07_phase2-slo-hypotheses.md`): acceptance, the
  demo's 34 checks, the restore exercise, and the reconcile-after-kill beats
  all target 100 % with a ZERO error budget — a red pass halts the frontier.
  Unmeasured latency families are named with their triggers, not numbers.
- **Health** (`SIGNOFF-REPAIR.4.6.1.4`; ROADMAP §18.5). `rb-server` probes each
  dependency every 10 seconds, and `GET /v1/health` reports what it last saw:

  ```text
  GET /v1/health          200 when every dependency is up and fresh, 503 otherwise
  ```

  | dependency | what `up` means |
  | --- | --- |
  | `postgres` | `SELECT 1` answers within 2 s |
  | `secret_store` | the declared store answers for the CA material — the read the server makes at start-up |
  | `server_ca` | the ISSUING CA certificate (the newest generation, read afresh each probe) is inside its validity window, so the node certificates it signs will be accepted |
  | `server_ca_renewal` | the CA renews itself: each probe mints a successor once a third of the issuing CA's life remains, and adopts one another server minted (`SIGNOFF-REPAIR.4.1.8.2`). `down` means renewal was due and FAILED, which is months before the CA would actually expire |
  | `publication_root` | the declared `--publication-repo-root` is still a usable directory (listed only when one is declared) |

  Each entry carries `observed_at` (when it was last probed), `age_ms` (how old
  that is), and `last_up_at`. An entry older than `stale_after_ms` (30 s:
  three missed probes) reads **`stale`** whatever it last said, and a
  dependency not yet probed reads `unobserved`. Neither counts as up. The first
  probe round finishes before the server starts listening. The probes in a
  round run at the same time, so one dependency that hangs does not delay news
  about the others.

  The freshness comparison uses the full UTC instant. A probe exactly
  30 seconds old is fresh. One nanosecond later it reads `stale`, even though
  the displayed `age_ms` is still 30,000.

  This is a real run: the server was started, then its PostgreSQL was stopped.

  ```json
  {"status":"ok","stale_after_ms":30000,"checked_at":"2026-09-22T20:34:58.791204+00:00",
   "dependencies":[
    {"name":"postgres","state":"up","age_ms":233,"observed_at":"2026-09-22T20:34:58.557474+00:00","last_up_at":"2026-09-22T20:34:58.557474+00:00"},
    {"name":"secret_store","state":"up","age_ms":231,…},
    {"name":"server_ca","state":"up","age_ms":231,…}]}
  ```

  ```json
  {"status":"degraded","stale_after_ms":30000,"checked_at":"2026-09-22T20:35:10.922161+00:00",
   "dependencies":[
    {"name":"postgres","state":"down","age_ms":356,"observed_at":"2026-09-22T20:35:10.566105+00:00","last_up_at":"2026-09-22T20:34:58.557474+00:00"},
    …]}
  ```

  The reason for a failure is written to the server log, not the response:

  ```text
  {"dependency":"postgres","event":"dependency_health_changed","reason":"no answer within 2000 ms","state":"down","ts":"…"}
  ```

  ⚠️ **The route needs no authority, on purpose.** Every other operator read
  checks permissions in PostgreSQL, so a health read gated that way could never
  report that PostgreSQL is down. What it says is limited to match: dependency
  names, states and times. It never includes error text, which can contain a
  host, a database name or a path. At a non-loopback bind, this exposure must
  be reconsidered
  (`docs/decisions/2026-09-22_health-is-read-without-authority-and-says-only-state-and-age.md`).
- **Active incidents** (`SIGNOFF-REPAIR.4.6.1.5.1`; ROADMAP §18.5). An incident
  is a thread under the built-in `incident_review` workflow profile: *timeline,
  hypotheses, evidence, actions* for operational and security events. It is
  declared with the ordinary `thread.create` verb, and resolved by closing or
  cancelling the thread. The admin list shows the ones not yet resolved,
  oldest first:

  ```text
  GET /v1/admin/incidents?tenant_id=ten_…
  ```

  ```json
  {"tenant_id":"ten_…","incidents":[
    {"thread_id":"thr_…","subject":"database failover","state":"open",
     "opened_at":"2026-09-22T20:52:17.899481+00:00","workflow_step":"solicit",
     "open_challenges":0}]}
  ```

  "Not yet resolved" means the thread's state is not terminal. That set is
  worked out from the thread's own lifecycle rules, not typed into the route, so
  `open` and `closing` are listed while `closed`, `inconclusive` and `cancelled`
  are not. The list uses the same own-tenant administrator check as the other
  `/v1/admin/*` reads. From the CLI: `rb inspect incidents --as alice`.

  `opened_at` is the earliest stored event time for the thread. It carries
  the explicit `+00:00` offset and retains PostgreSQL's microseconds.

  ⚠️ **There is no separate incident record.** Its timeline is the thread's
  event log; its evidence, challenges and decision are the thread's. A second
  incident table was rejected because it could give a different answer to "is
  this incident over?"
  (`docs/decisions/2026-09-22_an-incident-is-an-open-incident-review-thread-and-a-backup-is-reported-by-its-receipts.md`).
- **What an operator cannot see yet** (`SIGNOFF-REPAIR.4.6.1`). The roadmap
  (§18.5) lists nine things the admin surface must show. Eight are shown, and one
  is not. Health, with freshness, was added in `.4.6.1.4` (above), and backup/restore
  status in `.4.6.1.5.2` ([receipts](#receipts-and-what-the-server-reports-signoff-repair46152)). Ambiguous attempts were added in `SIGNOFF-REPAIR.4.6.1.1`
  ([node channel](node-channel.md#ambiguous-attempts-on-the-operator-surface)),
  and resolver denials in `.4.6.1.2`
  ([every refused resolution is recorded](evidence-rules.md#every-refused-resolution-is-recorded-and-an-operator-can-list-them)).
  The one still missing is:

  | what §18.5 asks for | today | owner |
  | --- | --- | --- |
  | audit-chain checkpoint age | there is no checkpoint yet: the audit hash chain is deferred by ADR-022 until the first non-loopback deployment or the G7 gate | `.4.6.1.3` (blocked) |

  The mapping from each §18.5 item to the routes that show it lives in
  `.doctrine/operator_surfaces.tsv`, and two checks read it:
  - `python3 -B scripts/census_operator_surfaces.py` prints it, and the
    `OPERATOR-SURFACES` gate refuses a commit that removes or renames one of
    those routes in the source (`SIGNOFF-REPAIR.4.6.1.6`).
  - `tests/operator_surfaces.rs` builds the app exactly as `rb-server` does,
    through `control_plane_app`, and calls every mapped route, so a route that
    exists in the code but is not wired into the server fails
    (`SIGNOFF-REPAIR.4.6.1.7`).

- **Traces and an external sink: not built.** Operational logs are JSON lines
  on stderr. Each `ts` gives the server process's UTC time with an explicit
  `+00:00` offset. Metrics are pulled from `GET /v1/admin/metrics`; no
  OpenTelemetry exporter, collector or span exists (`grep -iE
  "opentelemetry|otlp" crates/*/Cargo.toml` → none). At one process on loopback
  a trace would hold one process. The sink is built when `rb-server` binds a
  non-loopback `--host` or a second control-plane process is deployed
  (`docs/decisions/2026-09-22_the-observability-row-is-four-commitments-and-two-were-already-discharged.md`;
  owned by `PHASE-2.5.4`, `deferred`).
- **Game days:** eight exercises run on every pass and are catalogued as the
  development profile's game days, each against a runbook's closure tests
  (`docs/decisions/2026-09-08_game-days-pentest.md`): the replacement drill,
  the restore exercise, the demo's kill points, the migration upgrade, the
  hostile suite, the non-escalation suite, the load harness, and the adapter
  conformance fixtures. Three are not run, each with its trigger: the multi-node
  churn game (the public-enrollment profile), the human tabletop (the first
  incident), and the load-driven game (the qualified profile's measurement).
- **Runbook:** node lost/replaced (`docs/runbooks/node-lost-replaced.md`)
  covers detection through closure tests; its closure tests are the demo's
  SIGKILL beat, the revoke beat, the replay suites, and the restore exercise.

The resumed **8d1504d** checkpoint passes eight gates but workspace testing stops
at one state-writer lock failure; PostgreSQL and the demo never start. All sixteen
browser controls pass. Six controlled actual-CLI scenarios then prove that an
inherited child descriptor can retain exclusion after parent success, error or
cancellation. Exact attribution of the original deleted fixture is unavailable.
All 341 source hashes match and fifty recorded groups are absent. That diagnostic commit left production unchanged; the explicit-release repair
and permanent controls follow below, before checkpoint resumption/public push. Broader inherited-descriptor process-loss
qualification remains owned separately. See
`docs/tasks/artifacts/signoff_review/state-writer-lock-lifetime.md`.

Inherited state-lock release is now repaired under .11.4.3.1.2.11.2. A guard
explicitly unlocks before closing its File, including post-acquisition failures;
two successful test probes do likewise. The permanent five-path child regression
fails on unchanged production and passes after repair. All 32 selected CLI tests,
the final twelve-writer rerun, six raw-fork actual-API scenarios and strict CLI
lint/format pass. Original assertions and 339 other non-Markdown sources remain
unchanged. The original holder remains uncaptured; inherited references after
abrupt owner death retain separate restart ownership. Resume the full checkpoint
from this committed repair before public push/remote CI. Evidence:
`docs/tasks/artifacts/signoff_review/state-writer-lock-release.md`.


### What `rb-server` checks before it touches the database

Every configuration refusal now happens **before** anything mutates. The
declared secret-store profile and the bind address are both pure checks — a
match on a name and a parse — and both used to run *after*
`sqlx::migrate!` had already moved the schema. A typo'd profile pointed at the
wrong database left that database migrated and no service running, which is a
refusal that has already acted.

A control proves the order without needing PostgreSQL at all: it points the
server at a port nothing serves, so a boot that reaches the connection reports
`PoolTimedOut` and a boot that refuses first reports the configuration it
refused. One knob — which argument is wrong — decides which message appears. A
third control drives a valid configuration and asserts it still reaches the
connection, so a repair that refused every boot would fail it.

The bind-address refusal also names itself. `main` returns `Box<dyn Error>`,
whose termination prints the *debug* form, so a typo'd `--host` used to report
`Error: AddrParseError(Socket)` — no argument, no value. It now reads
``the bind address `not a host:4310` is not a host and port``.

### How far a boot reaches, and where that limit is published

`rb-server --host 0.0.0.0` is **not** refused. It is the supported trusted-LAN
profile this chapter documents, the one `deploy/`'s runbook and the two-host
demonstration both walk, and gating it would refuse a shipped capability. What
bounds Internet exposure is the G6/G7 gate and the blockers on the
[Blockers](blockers.md) page — an externally reviewed threat model, a
penetration test and a prompt-injection action-boundary suite — none of which is
a property of a command-line argument.

What was wrong is that the startup line could not tell the two apart: it printed
`(Phase 0 dev profile)` whether the server was reachable from one loopback or
from every host on the network. It now names its reach:

```text
rb-server listening on http://127.0.0.1:4310 (Phase 0 dev profile; reachable from: loopback)
rb-server listening on http://0.0.0.0:4310 (Phase 0 dev profile; reachable from: every interface)
```

The classification is a pure function with its own control over six addresses,
both IPv6 forms included. The decision, its rejected alternatives — a refusal, a
confirmation flag — and what it deliberately does **not** claim are recorded in
`docs/decisions/2026-09-16_rb-server-bind-exposure.md`.
