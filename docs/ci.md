# CI and supply-chain checks

Phase 0 deliverable `PHASE-0.0.7` (roadmap backlog 8). This documents the automated
checks available beyond the discipline-spine baseline, and draws the line between a *skeleton*
and a *release claim*.

## What runs where

Three GitHub Actions workflows fire on every push and pull request:

| Workflow | Purpose | Local equivalent |
| --- | --- | --- |
| `rust` (job `check`) | local pinned compiler, required Chrome, strict format/lint, locked workspace worker build and tests, then source-driven schema exports/upload; database suites skip here and run live in pg-tests | worker build + `make check` + `make schemas` |
| `rust` (job `pg-tests`) | Python controls, owned PostgreSQL 16 tests and crash/reconnect demonstration, then multi-peer mailbox and coordinator trials. The pinned browser runs the PostgreSQL-backed console controls. | Python unittest discovery, `python3 -B scripts/ci_browser.py -- bash scripts/run_pg_tests.sh --demo`, `make test-multi-peer`, `make test-multi-peer-coordinator` |
| `rust` (job `rollback-rehearsal`, on push only) | the release this push replaced (`github.event.before`) built in a worktree and rehearsed against this one: the restore path always, and rollback by binary for the server and the node whenever that release has the rollback window and nothing was contracted since (`PHASE-8.6.6.5`); the first exact7e64a44f run failed cold-cache setup; exact8695f5b8 now passes all required restore/server/node rehearsals and owned worktree cleanup | `python3 -B scripts/project_env.py python3 -B scripts/rehearse_release.py [--previous REV]` |
| `rust` (job `book`) | pinned local mdBook 0.5.4 plus strict workspace library reference and rendered local-file checks; complete linked documentation artifact | `make docs` with the matching installed renderer |
| `doctrines` | the full doctrine registry; the local pre-commit hook selects its conservative fast schedule | `make gate` |
| `supply-chain` | `cargo deny` (advisories/bans/licenses/sources) + `gitleaks` secret scan | `make deny` / `make secret-scan` |

The first two are the discipline spine; `supply-chain` is what `.0.7` added.

The workflows select checkout v5 and upload-artifact v6 on Node24. Their
minimum runner is2.327.1; the first publication used2.338.2. Parsed contract
checks preserve all commands, permissions, credential settings and artifact
inputs. Exact521c9c30 establishes actual checkout/upload success and paginated
annotation review finds no Node20 deprecation. Future workflow changes still
need their own actual remote qualification.

Release rehearsal reruns reserve exclusive output/worktree namespaces and write
unique sibling receipts matching the existing `target/rehearse-release/*.json`
artifact glob. Prior output and the legacy fixed worktree are untouched. Failed
setup after run reservation keeps its worktree and a setup_failed receipt with
stage/native status and complete captured diagnostics (raw bytes use base64).
Each revision uses its own local Cargo build/cache path with normal online
fallback. Git must support `worktree add --relative-paths`.
Cleanup failure records its native status and returns2 with `held: false`.
The preservation repair has focused local controls. Actual8695f5b8 remote
rehearsal and downloaded receipt now pass all three required paths with
held=true and worktree_cleanup_exit=0; local focused spies remain separate
from this runner evidence. See the book's migration section.

The `book` job enters `scripts/ci_env.py --rust` before Cargo, installs the
pinned renderer under `.project-data/cargo`, then runs `cargo xtask docs`.
After a successful build it uploads only `docs/book/book/` as
`reasonbraid-documentation`, including hidden generated files such as Rustdoc's
empty `.lock`. Missing output fails the upload. Download and extract the whole
artifact, then open `index.html`; the API reference is at `api/index.html` with
its scripts, styles and source pages. Build caches and stores are outside this
upload. This is a review artifact, not a deployment. The exact7e64a44f book job and its upload step passed on the first publication.
That observed revision does not qualify later changes; consume the next actual
remote result as well. Local command controls and a complete local checkpoint
remain separate evidence.

The `check` job exports current and historical contracts with `make schemas`
and uploads only the two schema directories as `reasonbraid-schemas`; missing
output fails the upload. These are ignored generated files, outside Git. Select
the artifact for the exact implementation revision. The nine current writers
produce 98 current and historical contract files, including all three
channel-9 mailbox contracts in the root node-channel directory. The November 19
cold regeneration recorded 79 files for that earlier revision. Separate
recipes can add the three byte-identical version-9 aliases in a local checkout.
Compare the files written by the current `make schemas` run with the
hosted bundle. Separately generated aliases can remain in the local
directories. GitHub published all 98 canonical files for `30b1fbf6`.
The downloaded artifact matched each file's path and SHA-256 digest.
[Hosted Rust workflow](https://github.com/rdje/reasonbraid/actions/runs/49657350249)

Before pushing, run `make schemas` on the same clean revision as the complete
checkpoint, then consume the actual remote export and download as well.
See `docs/runbooks/git-push-preparation.md` for the audited source-only history
boundary and the ordinary fast-forward requirements.

The December 4 checkpoint on `eb91c5cd` passed the workspace build and stopped
in strict Clippy at `02-check`. `GENERATED-ARTIFACTS.6.3` repairs the boolean
custody match. The next checkpoint on `9f3ab05b` stopped at strict lint for a
mailbox listener test. `GENERATED-ARTIFACTS.6.4` follows the remaining test-target
warnings through `cargo clippy --all-targets --all-features -- -D warnings`,
which passes. The next clean run on `b2f8f237` passes the build, format and
strict lint. Its Rust test command finishes with 2,245 passed, 15 failed and
223 ignored. The repair owners for journal expectations, channel examples and
version windows, schema preservation, tenant transfer grants and PostgreSQL
fixture selection are `GENERATED-ARTIFACTS.6.5`–`.6.9`. The focused repairs now
cover all 15 failures. Four macOS arm64 context-capture cases explicitly skip
with the database unset and pass against an owned PostgreSQL fixture.
`38256606` passes all 132 Rust targets. The Python stage completes 2,155 tests
with one failure and three errors from the same collector comparison.
`GENERATED-ARTIFACTS.6.10` records the focused repair and updated source check.
`f68530ce` passes all Rust targets and all 2,155 Python cases. Its live
PostgreSQL stage exposes two node-work controls still sending retired channel 7.
`GENERATED-ARTIFACTS.6.11` repairs the controls. Clean `73942c78` passes Rust,
Python and all 29 live node-work cases, then stops at the composed mailbox
transaction control's stale tenant transfer table count.
`GENERATED-ARTIFACTS.6.12` verifies the private custody bundle with the new
broadcast receipt table and the separate populated receipt transfer. The
complete checkpoint and schema export remain due on the next clean run.

The database preview passes the remaining suites and all 34 crash/reconnect
demonstration checks after the transfer fixture repair. On clean `83ff0e01`,
the full doctrine gate, secret scan, linked documentation and nine schema
writers pass. The dependency check reports 16 advisories affecting six packages.
`GENERATED-ARTIFACTS.6.13` clears the Rustix and URL notices with focused
extraction and URL checks passing. `.6.14` clears three MCP notices with stdio
and live PostgreSQL checks passing. `.6.15` clears the nine Heapless notices
through the source-only Faster Hex patch and passes all dependency bans.
`.6.16` clears the SQLite notice with bundled SQLite 3.54.1 and 31 focused
database tests passing.

On December 6, `5b8217cd` removes Chrono from the workspace. The normal
dependency gate passes. The clean checkpoint at `52c11fdf` builds the
workspace and stops in strict Clippy at a redundant UTC conversion in the
broadcast receipt path. `GENERATED-ARTIFACTS.6.27` repairs that call and passes
focused Server library lint. The next clean run at `61c58b79` passes the
workspace build and stops in the Node journal lifecycle test's strict lint.
`GENERATED-ARTIFACTS.6.28` removes the two fixture identity conversions
reported across all targets. The strict workspace lint command passes again.

The clean `e8c7e202` revision passed all eight checkpoint stages and the serial
export of 98 canonical schemas before the December 6 fast-forward. GitHub's
supply-chain, doctrine and book jobs passed. The downloaded book includes the linked API
reference for all nine libraries. The downloaded rollback receipt records
successful restore, Server rollback and Node rollback from the exact previous
revision `521c9c30`.

The Linux Rust check on `e8c7e202` stopped before schema export. Strict Clippy
reported an unused JSON type import in the Node CLI context tests. The type
belongs to the macOS arm64 synthetic enrollment recorder.
`GENERATED-ARTIFACTS.6.29` scopes it to that fixture and passes focused strict
Node CLI lint on macOS arm64. The repair revision requires its own complete
local checkpoint, schema export and GitHub results.
[Linux Rust check](https://github.com/rdje/reasonbraid/actions/runs/47616197374/job/145976751565)

The Linux PostgreSQL job for the same revision stopped during Python discovery.
The host monitor refused to start on Linux, so live TLS material, native stdin
use and successful source handoff could not reach their test assertions.
`GENERATED-ARTIFACTS.6.30` selects those controls only on qualified macOS arm64
profiles. Early TLS refusals, portable stdin custody cases and partial export
refusal still run on Linux. The follow-up GitHub job establishes Linux coverage.
[Linux PostgreSQL job](https://github.com/rdje/reasonbraid/actions/runs/47616197374/job/145976751307)

That job also timed out in the FIFO backpressure control. Its fixture now
ends the filler read at EOF and verifies that the observed bytes consist
only of the original filler. The focused run passes with the original
deadline and no-write assertions.

Two historical test classes also failed during setup because the freshly
checked-out runner lacks the original local proof. The authored-source and CLI
controls now run independently. The classes that replay the retained proof
report a skip when its original population is absent. If the population is
present, ordinary identity and custody checks apply. The cold worktree passes
all five portable controls and reports both skips. The local checkout with valid
originals passes all fourteen controls.

On `5b3b00c8`, the complete local checkpoint passed. The ordinary fast-forward
passed the outgoing source and dependency checks. GitHub passed strict Linux
Clippy and then found three queued raw-frame test timeouts and two SQLite
fixture lock errors. The test job stopped before its schema upload. The
published linked book, PostgreSQL, both supply-chain checks and all three
rollback rehearsals passed.
[Follow-up Linux Rust job](https://github.com/rdje/reasonbraid/actions/runs/47651977476/job/146089872400)

The queued raw-frame tests use the controller's existing five-second limit.
The same absolute cut covers the length prefix and the rest of the frame,
including the isolated helper reads. Dedicated tests still exercise expired,
short and out-of-range deadlines.

The SQLite mailbox-cycle fixtures install the deliberate report-write
trigger before starting the retained observer. They acquire a write
transaction explicitly for trigger changes, check the exact injected
error message, and still exercise cancellation and retry of the original
report. [SQLite write transactions](https://www.sqlite.org/lang_transaction.html)

The `c5ce8880` Linux Rust job passed all five repaired cases and completed its
workspace check with 2,263 passes and 84 ignored. Its published archive contains
exactly 98 canonical schemas, each byte-identical to the clean local export.
The three aliases produced by explicit local recipes are optional.
[Linux Rust job](https://github.com/rdje/reasonbraid/actions/runs/47674502025/job/146161039094)

All three hosted workflows passed on `c5ce8880`. The PostgreSQL job ran 2,149
Python tests with 28 skips, passed 893 live Rust database tests and passed all
34 crash-and-reconnect demo assertions. The linked mdBook, rollback rehearsal,
doctrine gate and both scanner checks passed on the same revision.
[GitHub publication check](https://github.com/rdje/reasonbraid/actions/runs/47674502025)

The December 16 publication of `825e6ee3` passed all ten local stages and the
serial schema export. GitHub passed the Linux Rust check, doctrine and
supply-chain workflows, linked book, and all three rollback rehearsals. The
downloaded archive matched all 98 canonical schema paths and byte digests.
[GitHub publication check](https://github.com/rdje/reasonbraid/actions/runs/49889276411)

The hosted PostgreSQL job ran 2,205 Python cases with 40 skipped, passed 900
Rust database tests and passed the retained two-peer mailbox round trip. It
then timed out waiting for the local instance probe's direct listener, worker
and supervisor to exit. The combined timeout leaves the surviving process
unknown. `PEER-COLLAB.4.6.2.7.6.8.13` owns the Linux replay and adds exact
attachment and process observations to the maintained probe.
[Hosted PostgreSQL and peer job](https://github.com/rdje/reasonbraid/actions/runs/49889276411/job/153745565256)

The focused Ubuntu 24.04.5 ARM64 replay reproduced the published timeout.
Both mailbox streams were ready before launcher attachment, and none of the
three original processes held the attachment descriptor at shutdown. The
maintained probe's verified-attachment prerequisite passed three real
two-instance runs in the same QEMU guest. The exact hosted x86-64 rerun is
still due. The pinned image, commands and scope are recorded under
`PEER-COLLAB.4.6.2.7.6.8.13.2`.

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

## Commands

- `make check` — delegate to xtask for formatting, strict all-target/all-feature
  lint and the workspace test sequence.
- `make test` — delegate to xtask to build workspace binaries and locked tests,
  then execute them through the pinned browser launcher below. The setup may need
  network access to the official archive.
- `python3 -B scripts/project_env.py cargo xtask check` and `cargo xtask test`
  through the same launcher run those sequences directly. The direct command
  reports the first failing stage's exit status.
- `make gate` — the doctrine enforcer (`scripts/check_doctrines.sh`).
- `make schemas` — serial, locked export of current/historical JSON contracts
  and the operation catalogue, using authored source types. No database or
  browser is needed. The protocol guide names the paths and individual recipes.
- `make deny` — `cargo deny check` against `deny.toml`. **Requires** `cargo-deny`
  (`python3 -B scripts/project_env.py cargo install --locked cargo-deny --version 0.20.2`).
  Policy: advisories, duplicate/wildcard versions, source allow-list and reviewed licenses
  with the narrow exceptions explicitly recorded in deny.toml.
- `make secret-scan` — `gitleaks detect --source . --redact`. **Requires** `gitleaks`
  as an installed read-only tool. This command scans Git history; it does not establish
  a scan of uncommitted working-tree files. `--redact` redacts secret values from output;
  findings and their metadata can still be reported.
  `.gitleaksignore` contains four exact immutable fixture fingerprints. The
  initial two cover PostgreSQL metadata fixtures, and the later two cover
  historical idempotency key fixtures. The exceptions bind commit/file/rule/line.
  The file and rule remain
  scanned, including the same content in a new commit. Removal controls recover
  each finding. The pinned scanner also loads the source-root ignore file when
  another ignore path is supplied; use an isolated history without that file for
  omission checks. Requalify on scanner/exception changes. Evidence:
  `docs/tasks/artifacts/signoff_review/history-fixture-fingerprints.md`.
- `bash scripts/run_pg_tests.sh authority command_api` — focused suites in a new
  supervised PostgreSQL 16 cluster; caller DATABASE_URL is ignored. `--list`
  lists names. At the REPAIR-0033 census, no names runs 38 server suites, MCP and CLI
  tests (40 runner commands), then the
  demonstration (`RB_DEMO=0` omits it). Suites are serialized. Success removes
  only the stopped owned workspace; failure preserves diagnostic data under
  `target/pg-tests/run-*`. See `docs/book/src/deployment.md` for recovery and
  `--port`/`--demo` examples. Requires PostgreSQL 16; the demo also needs `jq`.
- `make test-multi-peer` connects the prepared checkout CLI from two disposable
  Git worktrees to a loopback server and its own PostgreSQL. It checks send
  replay, exact delivery and listener continuity through two one-sided
  stream interruptions. The relay uses HTTP chunked responses. Each
  interruption cuts the active transfer before its terminating chunk,
  and the receiver must reconnect under the original registration.
  A real arrival hint is relayed twice, and retrying an
  acknowledgement after a lost response preserves the original timestamp.
  A retained server and PostgreSQL restart checks the original enrollments,
  queued mail, and durable acknowledgements.
  The target also launches two retained instances and enrolls one peer
  under the same name on both. From one worktree and state store, it
  verifies two simultaneous subscriptions, exact replies and acknowledgements
  on both, and continued delivery on the second after stopping the first
  listener. While the first server is temporarily suspended, the probe
  starts both a direct listener and a detached supervisor on that instance.
  They must keep their registrations as the server resumes and then all
  owned listener processes must exit when the probe suspends the server
  again and runs `rb instance stop`. The command refuses an unrelated
  service on the retired port.
  A failing direct listener reports its exit code and stderr in the
  test output. The CLI lifetime controls also hold the identity reply
  until the verified launcher closes. They require a clean listener
  stop and continued refusal of an explicit recovery against that launch.
  A retained restart recovers an exact queued message on the original role.
  A deliberately held attachment yields an unconfirmed shutdown with the
  runtime diagnostics still present and the sibling still serving.
  The local instance probe also checks both explicit ports together and
  each with an automatic counterpart. It verifies the live inventory,
  refusal of invalid, equal and occupied ports, and preservation of a
  stopped retained store at a requested port.
  The checkpoint command tests check both mailbox probes in order. A
  local instance probe failure produces a failed mailbox stage receipt
  and stops the checkpoint before the coordinator bank.
  The `pg-tests` job runs it after preparing the workspace binaries. The separate
  `make test-multi-peer-native` target also requires stock Codex and Claude Code
  on `PATH` and uses fixture model responses. It verifies an exact detached
  Claude recovery surviving worker replacement and departing at instance
  shutdown. The sibling instance and an independent Claude session keep
  working. It also checks the same lifetime boundary for a stock Codex
  App Server, its managed wrapper and a test descendant while a separate
  App Server completes an ordinary turn. `make test-multi-peer-dsh`
  exercises the stock DSH worktree-root wake path with another fixture
  model. It also checks that an inactive pairing times out while its
  mailbox stays available and that the corrected profile wakes the exact
  pending message. These targets require `jq` and the same PostgreSQL tool
  selection as the development launcher.
- `make test-multi-peer-shutdown` keeps one sibling inbox live through three
  automatic local instance shutdowns with Kimi, Pi and DSH recoveries in flight.
  It uses stock Pi and DSH with fixture models and an ACP fixture for Kimi.
  Each stop verifies exact instance and recovery process departure, a fresh
  delivery and acknowledgement on the sibling during teardown, and recovery
  of the original queued message after retained restart. Install `pi` and
  `dsh` on `PATH` for this target.
- `make test-multi-peer-live-claude` adds authenticated Sonnet 5.5 at
  medium effort. It uses the dedicated `target/multi-peer-claude-auth`
  Claude Code profile and a disposable work directory under `target/`.
  The same native session settles seven distinct wakes during repeated
  mail, stream faults and a retained restart. A final ordinary turn
  recalls a marker supplied only in the first turn. This option uses
  synthetic mail and the regular Claude Code provider. The PostgreSQL CI
  job continues to use the credential-free target.
- `make test-multi-peer-coordinator` uses three independent saved roles, a
  private PostgreSQL server, the recurring dispatcher and the trusted
  workload launcher. The `pg-tests` job runs it alongside the mailbox
  trial. Controlled clock and memory samples test repeated fitting
  grants during prolonged queue protection, warning pressure, a stale
  sample and dispatcher restart. The fixture keeps nonzero swap
  constant and checks every grant against the physical cap, then verifies
  its exact notice, original request acknowledgement and workload release.
  The same trial queries request status through the peer's saved mailbox.
  Its relay withholds a committed status reply receipt while another
  peer withdraws a request and receives a grant for later work. After a
  dispatcher restart, retry confirms the original snapshot and the
  peer uses a new query to observe the verified release.
  A second scenario withholds a committed grant receipt and verifies
  sibling progress while the original reservation still counts. It
  restarts the retained PostgreSQL server and dispatcher, then checks
  the original grant notice, verified releases and all three listeners.
  The Python operator-selection control supplies a fixture volume UUID and
  still checks the exact queue directory, rejects a different fingerprint,
  and preserves another peer's protected turn. The queue-upgrade command
  control separately exercises the native volume lookup.
- `make test-multi-peer-codex-action` runs the authenticated stock Codex
  mailbox action probe. Its private stdio tool adapter delegates reads and
  acknowledgements to the saved role's checkout CLI. The probe verifies
  exact sender, kind, body, reply target and acknowledgement for five
  notifications from two peers in a compiler handoff, including a one-sided
  outage and retained restart. The original conversation uses per-arrival
  wake receipts. This target uses the local Codex login with GPT-6 Luna at
  medium effort.
- `make test-multi-peer-codex-coordinator` uses that same authenticated
  stock harness and a fixture tool adapter restricted to its own role
  and coordinator. It verifies five native wakes as Codex submits,
  queries and withdraws a held request, then receives the grant for a
  replacement request. Another pair exchanges mail while the dispatcher
  is stopped. The driver checks the original grant and verified release
  through the isolated PostgreSQL coordinator.
- `make test-multi-peer-pi-coordinator` runs the same scenario with stock
  Pi and live DeepSeek Flash. The private extension restricts the tool
  selection to the test role's mailbox, identifies each wake in its
  prompts and requires a fresh initial inbox read. The check verifies
  five exact native wakes and ordinary closure of the original session.
  Supply the local Pi installation and DeepSeek credentials.
  Run `deploy/probe_native_coordinator_actions.py --harness pi --ordinary-wake`
  through `scripts/project_env.py` to check the production prompt with
  ordinary default tool choice. The provider trace matches the newest
  prompt to its exact wake receipt.
- `python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py message_transactions`
  — exact private server-library send/quota/ACK composition control in an owned
  cluster, also registered in the default full PG bank. Its tracked wrapper
  rejects zero/ignored/skipped/wrong-case or absent completion-witness success;
  native Cargo exit and qualification are distinct retained fields. No new
  workspace-preparation exemption or public Rust test seam is introduced. The PG
  job's always-upload `mailbox-transaction-control` artifact retains this wrapper's
  logs/receipts; remote execution/upload remains subject to post-push monitoring.
  The same owned path registers `mailbox_reservations` for the private finite
  recipient/root service, with a separate fixed exact case and completion witness.
  Select it by replacing `message_transactions` in the command above. Its
  selected native PostgreSQL control passes; broader feature verification is
  deferred to the mailbox feature-completion task. Python registry/wrapper
  controls qualify selection, while the native case checks reservation behavior.
  `mailbox_admissions` selects the separate private atomic root/lineage/logical
  admission case and its own completion witness. It shares the same qualification
  and retained-evidence rules; its selected native admission control passes.
  `mailbox_private_release` adds a fixed exact original private-operation
  release case and witness, with the same zero/skip refusal and separate native
  status. It joins the default bank without a workspace-preparation exemption.
  The selected native release control passes; remote execution/upload still needs
  post-push monitoring.
- The WP3 node journal tests and the WP4 adapter suites need no service at all:
  SQLite is a file and the fake/stub adapters are in-process, so the journal
  kill-point sweep, the `rb-journal` CLI tests, and the adapter/ supervisor tests run
  inside plain `cargo test --all` (`make check`) and the `rust` workflow above. The
  PG-backed suites require the owned `run_pg_tests.sh` environment. Live Codex and
  Claude qualification remain ignored and explicitly gated by RB_LIVE_CODEX and
  RB_LIVE_CLAUDE respectively. They dispatch to real providers and spend tokens;
  ordinary verification does not request them. The ignored core schema-golden writer
  is a deliberate regeneration tool, not a runtime gate.

The same dependency and history gates run in CI (`.github/workflows/supply-chain.yml`)
through the verified pinned scanner driver below, with no prior scanner installation
required. Receipts/logs and the redacted JSON report are retained as CI artifacts. The `pg-tests` job now invokes the supervised runner with the full local suite
list. It uses installed PostgreSQL 16 tools and provisions the pinned Rust
toolchain under `.project-data/installed-toolchains`. The workflow was reviewed
and syntax-checked locally; GitHub execution remains part of the next push.
Direct database-backed tests require the runner receipt; DATABASE_URL alone
refuses before fixture writes. See
`docs/decisions/2026-09-09_disposable-test-pool-ownership.md`.

## Scheduled pre-push checkpoint

The normal source publication cadence is about 500 commits. Each push
requires the full local checkpoint on a clean revision and verification
of the resulting remote workflows. The exact commit and publication
workflow is in `COMMIT.md`.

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
implementation; it does not inherit521c9c30 qualification. The 300-commit
cadence in effect at the time resumed after the green remote acceptance.

Four historical unknown causes retain P1 affected-runtime production gates.
No activation, release, hostile-tree guarantee or zero-defect claim follows.
The existing search-index size warning stays P2 owner38.6 without an inferred
search failure/latency. Current resume action is in MEMORY.md.

### Required local and remote evidence

The director's 2026-10-25 feature-first instruction sets the execution order:
implement features with one small relevant check each, then run broad verification
in a separately scheduled later batch. Ordinary features do not trigger full
workspace/PG/browser/strict-lint collections or repeated artifact/source audits.
The clean8e201395 run was deliberately interrupted during its workspace build;
its logs/cache remain as historical evidence, not a full pass. Current full
qualification and the outstanding repair publication are recorded above.
Feature work resumes after actual repaired remote CI is consumed. A fast
Rust syntax/format check is sufficient for an explicitly implementation-only
local slice; compilation and runtime validation remain pending for the later
batch. This is not a behavioural qualification. Public behaviour stays current
in the book, and generated Rustdoc/source views are labelled snapshots until
that later refresh.

The director's current startup directive §16 requires **complete local CI before
every push**. Ordinary commits use focused checks. Run the complete checkpoint
below on a clean revision, with no skipped steps or dirty override, and consume
its actual command receipts and full logs. Required browser admission and the
complete linked API reference are part of that local collection.

Remote CI must also pass and be consumed after the push. Local results do not
qualify Linux bootstrap, remote upload or other platform/service-specific behavior.
The historical reasoning in
`docs/decisions/2026-09-12_checkpoint-gate-authority.md` remains relevant to that
venue distinction. Its older cheap-local-only procedure is superseded by the
current full-local-CI requirement; cheap focused checks are not a substitute.
Full local CI is a push/milestone instrument, not an every-commit requirement.

### Existing GitHub authentication under project-local stores

An authorized native gh login can be hidden by project_env's isolated XDG
configuration. Reuse that profile only as a read-only input for the specific
GitHub operation, with writable caches/temp/state kept local and transport
credential get only. See
`docs/decisions/2026-11-08_native-github-auth-is-read-only-input.md` and the owning
publication leaf's actual separating probe/push receipts. This adds no build
or runtime dependency on a user-home path and grants no new account authority.

### Director-requested push checkpoint and PNT continuation — 2026-11-02

The director requests a push at the next safe opportunity. The later instruction
at10:27Z revokes the pause-after-push request: finish this checkpoint and required
remote monitoring, then continue PNT. Stop for a real blocker or a needed clean
exit. The R1190 firmware-v2 slice is
committed with focused checks; full physical mailbox delivery remains pending.
PEER-COLLAB.4.4.13 owns a new complete clean checkpoint and publication boundary.
The earlier interrupted8e201395 run above is historical, not a current full pass.
No skipped/resumed/dirty run qualifies this push. Local command receipts, tested
revision and actual remote results must be named, with any later documentation-only
handoff delta distinguished. The first clean run on f4545690 stops at02-check:
workspace build passes2036.1s, formatting passes, strict node Clippy reports three
constant-chunk errors and one large enum variant; make returns2 after5663.5s and
the native driver returns1. Steps03–08 do not run. Complete receipts/logs are in
target/checkpoint/20261102T090829Z-f4545690-bmngf_pa. Immediate repair owner is
PEER-COLLAB.4.4.13.2.1; R1192 strict node lint,11 small controls and one scoped
native retained-Worker constructor control pass. Its reviewed constructor pin
is refreshed only after exact source comparison and that native requalification;
unchanged action-boundary production/negative controls pass.
The fresh complete clean run is owned by PEER-COLLAB.4.4.13.2.2 and is required
before publication; the stopped run and focused repair supply no full-CI pass.

The next clean run on aaed2cfe also stops at02-check: build0/126.8s, formatting
passes, then server-library Clippy reports18 redundant connection dereferences
and one complex policy row tuple. Make returns2/813.9s; native driver1, no
steps03–08. Evidence: target/checkpoint/20261102T123014Z-aaed2cfe-5u25vs6m.
R1193 under PEER-COLLAB.4.4.13.2.2.1 fixes only those sites and passes focused
strict server-library Clippy. Full workspace/runtime/PG/demo verification stays
pending in the new complete clean checkpoint PEER-COLLAB.4.4.13.2.2.2.

The third clean run on2cb2fb49 also stops at02-check: build0/107.6s, formatting
passes, then server test targets report16 diagnostics (four duplicate support
modules, one generic borrow, twelve redundant dereferences and two row tuples).
Make2/810.1s/native1; no03–08. Evidence:
target/checkpoint/20261102T132948Z-2cb2fb49-xmjbagwr. R1194 under
PEER-COLLAB.4.4.13.2.2.2.1 fixes those sites, passes strict server all-target/
all-feature Clippy and one metadata-only ownership preflight test. No live PG
pass is implied. A new full clean checkpoint is required under
PEER-COLLAB.4.4.13.2.2.2.2 before publication and actual remote CI13.3.

The fourth clean run on9693010f passes workspace format/strict all-target lint
(28m34s) and compiles every test (27m56s), but the drained no-fail-fast test/
doctest run finds one failed host_budget target: its newly seeded generic event
has current context8 while an R0794 assertion still expects7. Build0/105.3s,
make2/5007.0s/native1; no03–08. Evidence:
target/checkpoint/20261102T144052Z-9693010f-_1ahz12t. R1195 under
PEER-COLLAB.4.4.13.2.2.2.2.1 follows current writer context and checks the entire
saved event after refused terminal collision; exact existing control1passed/
0failed/0ignored. New full clean checkpoint13.2.2.2.2.2 remains required. The
messages book's superseded pause paragraph is corrected to existing PNT override. One tracked test premise hash is reviewed/refreshed after its exact positive; product hashes and qualification scope remain unchanged.

### What the checkpoint costs, and why

The fifth clean run on227144d3 stops at02-check after draining all workspace
tests and doctests: build0/1.2s, make2/1524.0s, native driver1. Formatting and
strict workspace lint pass;131 result summaries report1939passed/2failed/
112ignored. Serial-bootstrap peer EOF and legacy guest startup are separately
owned under PEER-COLLAB.4.4.13.2.2.2.2.2.1–.2. R1196 fixes the serial test's
early socket release; five focused controls and two actual rebuilt-binary
repetitions pass. R1197 retains startup refusal diagnostics and fixes the shared
missing-input fixture's one-second startup race within the existing caller5s
bound. The original target passes65/0/99 after reproducing three TimedOut cases;
the first legacy error had been discarded, so exact historical attribution is
unavailable. Production/explicit expiry limits are unchanged. New full clean
run3 remains required. Steps03–08 did not run; no full pass or push. Evidence:
target/checkpoint/20261103T214644Z-227144d3-_46kbclp and
target/checkpoint_serial_bootstrap_2026-11-03. The director repeats immediate
push priority before further features. The dated outgoing-pack estimate is
17,276,582bytes against remote mainad1c5b97, confirmed with native ls-remote;
actual push negotiation remains separate.

The sixth clean run on0abc2912 stops at02-check: build0/1.2s, make2/1840.3s,
native driver1. All131 summaries drain1940passed/1failed/112ignored; sole
failure is serial EOF despite R1196 producer retention. R1197's original
worker_delivery target passes65/0/99. No03–08 runs. R1198 instead retains the
original slot publisher copies through actual receiver control I/O; scoped
workspace-graph startup controls, ten exact repetitions, the original node
library target167/0/3 and original Node startup caller1/0/0 pass. Full clean
checkpoint PEER-COLLAB.4.4.13.2.2.2.2.2.3.1 remains mandatory before push.
Evidence: target/checkpoint/20261103T223806Z-0abc2912-kfoy05v_ and
target/checkpoint_serial_bootstrap_2026-11-03. No full-CI/remote/VM pass inferred.

The next clean run on efa6e75c passes build0/74.0s and make0/3457.9s:
131 Rust summaries contain1941passed/0failed/112ignored. Both original serial
and startup failures pass. Python discovery then stops the checkpoint with
one error among1147tests: a workflow control slices the secret-scanner block
using a removed B3 comment. R1199 selects the actual top-level shell block;
the original three-control module passes. Production scan behavior is unchanged.
No04–08 runs, and a fresh complete clean checkpoint remains required under
PEER-COLLAB.4.4.13.2.2.2.2.2.3.1.2 before immediate main publication. Full
actual logs/reviews: target/checkpoint/20261103T233750Z-efa6e75c-euxxeajq;
focused repair: target/checkpoint_workflow_gate_2026-11-04.
Direct selector readback also exposes why the normal script-change hook missed
that drift: its filename token drops dotted prefixes. Actual workflow subjects
contain project.sh, and staging check_doctrines.project.sh asks no module.
R1200/PEER-COLLAB.4.4.13.2.2.2.2.2.3.1.3 preserves complete dotted basenames.
Its13 selector cases pass, including the four cases that fail with the old
token; actual project-script selection now runs both real modules,7plus3 tests
passing. This is focused gate evidence, not a full checkpoint pass. The new
complete clean child2 remains before publication.

The clean-at-start cb56a25d run stops02-check: build0/1.4s, make2/2037.0s,
native driver1. All131 Rust summaries finish1940passed/1failed/112ignored.
The producer-input custody fixture reserves an original call after unrelated
foreign Node setup has spent its20s root cut. Retained read-only scope rows show
foreign admission10.300386s beyond the original deadline; production refusal is
correct. R1201 moves that unrelated setup earlier, retaining an actually reserved
foreign pending through later setup without extending either cut. Its actual
rebuilt original concurrent target passes65/0/99; the isolated364eb2e3 graph is
recorded separately from the original a3 graph. No03–08 ran. Next complete clean
checkpoint: PEER-COLLAB.4.4.13.2.2.2.2.2.3.1.2.2 before immediate publication.
Full evidence: target/checkpoint/20261104T005625Z-cb56a25d-uj80s8cx and
target/checkpoint_producer_input_2026-11-04. No full/remote/VM pass inferred.

The next clean run on65e4be89 passes build0/1.3s, make0/1753.1s
(Rust1941/0/112 across131summaries) and Python0/318.5s (1147tests OK).
Owned PG stops101/523.4s: guard8/atomic6/outbox7 pass, node_channel61/1.
The capacity fixture omitted R0777's required finalized physical outcome; its
uncapped arm had also pre-offered the third row. R1202 retains raw-only capacity,
isolates the bounded fixture arm, then verifies finalization frees one slot.
The named owned node_channel suite passes62/0/0; its successful cluster is
stopped/removed and full output retained. Auxiliary package-test compilation
warms the same graph and runs no tests. No demo/05–08 ran. New full clean owner:
PEER-COLLAB.4.4.13.2.2.2.2.2.3.1.2.2.2 before immediate publication.
Evidence: target/checkpoint/20261104T015322Z-65e4be89-o27bzexv and
target/checkpoint_node_capacity_2026-11-04. No complete checkpoint/remote pass.

Clean ec2dc390 passes build0/1.1s, make0/1772.2s (Rust1941/0/112,
131summaries) and Python0/243.4s (1147tests/242.586s OK). Step04 stops2/300.3s
before PostgreSQL starts: the pinned browser download receives131380806 of
191016009bytes, then curl returns28 at its existing300s limit. The child is
reaped; no browser version, PG/demo or05–08 ran. A setup-only retry returns2
after9.419s/curl56 connection reset. Bounded public HEAD/range responses confirm
the expected archive and identical prefix under HTTP/2 and HTTP/1.1; those
partial reads do not qualify an archive or identify a protocol remedy.
The final unchanged setup retry passes0/226.859s: complete pinned bytes/hash,
layout and exact version verified, both children reaped and payload retired.
This is one setup success, not a permanent network remedy or test qualification.
PEER-COLLAB.4.4.13.2.2.2.2.2.3.1.2.2.2.1 records the recovery diagnosis without
changing timeout/pin/checksum/cache/skip policy; child2 owns the next complete
clean run before publication. Evidence: target/checkpoint/20261104T030759Z-ec2dc390-kx2tgss9
and target/checkpoint_browser_network_2026-11-04. No full checkpoint/push pass.

The new clean be672a81 run also stops on a browser download reset, now at02:
build0/1.0s, make2/139.9s; formatting/strict lint/test compilation pass, but no
Rust test or03–08 starts. Download child52724 is reaped56 after136670ms; no
version runs. One prior setup success did not establish reliable connectivity.
Complete evidence: target/checkpoint/20261104T035915Z-be672a81-107avspx and
target/ci-browser/mac-arm64-ay7m0cac. Current recovery/full-checkpoint owner is
PEER-COLLAB.4.4.13.2.2.2.2.2.3.1.2.2.2.2.2; publication remains blocked on
connectivity recovery or an explicit director change to the full-CI requirement.
No exception, full checkpoint, push or remote pass is assumed. The main-only
size preview is16.55MiB at be672a81; transfer size does not explain this blocker.

The director then explicitly authorizes one ordinary main publication before
complete local CI, retaining normal hooks and requiring browser-download repair
afterward. The first attempt on5c1931b4 returns1/2.016s before upload: the normal
dependency hook identifies10 advisories across rustls/webpki/tokio/ZIP. R1203
updates to0.23.46/0.103.16/1.53.3/9.3.0 and adapts ZIP's fallible name API without
inventing stricter filename-encoding validation. Focused native81494 passes
deny0/1.009s, ZIP2/0/0 in53.099s and product mTLS1/0/0 in978.104s, with stable
source inputs. Earlier failed candidates and a corrected test premise remain
recorded. These are focused checks, not complete local/Linux/remote qualification.
The November 5 full-PNT startup resumes that repair checkpoint. Publication
PEER-COLLAB.4.4.13.3.2.2 validates the complete candidate pack and pushes
`7e64a44f` with normal hooks; actual remote main confirms the exact hash.
Acceptance at 2026-11-04T23:58:43Z (November 5 locally) consumes the one-time
exception. The exact-revision workflows finish: supply-chain, doctrines and book pass;
Rust check exits101, PG exits1 and rollback exits2. Their public annotations lack
root diagnostics;13.3.3.1/.3/.4 own diagnosis and repair through authorized logs.
Browser13.4.1 implements at most three300s transfer attempts, resuming a bounded
private partial file on curl18/28/56 with all pinned-byte/extraction checks still
required. Its22 focused child controls pass. Native13.4.2.1 official mac-arm64 setup
passes on its first attempt with the unchanged pin; rendering/PG/demo and full
clean13.4.2.2 remain pending. Authorized existing-CLI logs now name the remote
Rust import, empty rollback cache and Python3.12 tar option failures; separate
FIFO interrupt and source-bridge raw-read errors remain under diagnosis.
Subsequent pushes require complete local CI. No full local or remote pass is
claimed. Evidence: target/publication_2026-11-05; COMMIT.md records authority.

At historical source `165cb3a`, `02-check` took 3,922 s while Cargo summaries
accounted for 813 s compilation and 127 s test execution. That controlled profile
measured approximately 21.9 s first-execution validation per newly written
executable on the repository volume, with zero process CPU while blocked.
The same historical comparison measured approximately 0.15 s on the boot volume;
Linux's corresponding cold run took 444 s. These are observations of that source
and environment, not a permanent per-binary cost for future checkpoints.

A separate November 5 clean a08c9be9 checkpoint is deliberately interrupted in
01-build after 3,669.1 s, with no completed steps. Actual rustc stack/descriptor
inspection locates dependency-search enumeration in target/debug/deps, which
contains about 3.16 million object entries. The launcher now selects Cargo's
public separate intermediate root target/cargo-build while final artifacts
retain target/debug and target/release locations. Focused native Cargo/locality
and shared worker-path controls pass. A new complete clean checkpoint remains
required before push; the stopped run is not a partial pass. Detailed evidence,
source review and qualification limits belong to PEER-COLLAB.4.4.13.4.2.2.1.
The new complete clean c1d46220 attempt builds binaries in 136.4 s, passes
strict lint and Rust tests (1,950 passed, 0 failed, 112 ignored) in 612.1 s, and
passes all 1,158 Python tests in 224.5 s. It then stops at 04-pg-demo with exit
101 after 267.7 s: eleven PG targets pass before node_work reports 25 passed and
4 failed. Those fixtures retain retired version 6, legacy-field and older
known-failure expectations. The owned cluster is stopped and retained; browser children are
reaped. No demo or steps 05–08 run. R1214 owns current-contract fixture repair and a
fresh complete clean child run; native rehearsal, push and remote CI still follow.
Evidence: target/checkpoint/20261105T043856Z-c1d46220-bn74ir25.

The next clean d6057598 run stops at 02-check: build passes in 0.7 s, then
Rust reports 1,949 passed, 1 failed and 112 ignored; check exits 2 in 370.6 s.
No Python, database or later gates run. An unmodified concurrent worker-delivery
repetition reproduces the broker launch EOF. Diagnostic-only capture identifies
an inherited read-only macOS system trust-settings file without close-on-exec;
the fixed startup inventory correctly refuses it. Instrumented success is not
qualification. R1215 records the diagnosis; R1216 repairs shared fixed macOS
exec with child-only close-on-exec marking, and R1217 passes selected original
broker/source/managed exclusion and positive VM/source/TLS controls. Sources and
reproduction: docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/README.md.

Clean d21eccd0 then passes build (12.3 s), strict lint/Rust (537.7 s;
1,952 passed, 0 failed, 112 ignored) and Python (316.7 s; all1,158 tests).
It stops in04-pg-demo after325.2s: node_work29/0/0 passes, then
node_enrollment25/1/0 finds the stale6/7 enrollment window. Fourteen PG targets
pass before that failure. No demo or05–08 runs. Browser children are reaped;
the stopped failed cluster and browser evidence are retained. R1218 aligns the
enrollment fixture with current7/8, preserves refusal/token/key checks and passes
all26 focused live cases. A NEW complete clean checkpoint remains mandatory;
this stopped run is failed. Evidence:
target/checkpoint/20261105T063951Z-d21eccd0-vm404_8y and
target/ci-repair_2026-11-05/checkpoint-d21eccd0-review.json.

Clean0ffa85dd passes build0/1.0s, strict/Rust0/368.5s (1,952/0/112), and
Python0/312.6s (all1,158). PG stops101/387.2s at messages31/1/0, after
node_work29/0/0 and enrollment26/0/0 pass. The lineage schema fixture inserts an
identity already stored by public reply inheritance, getting duplicate-key23505
instead of its intended foreign-key23503. R1219 measures the existing depth1
row, prepares the structural reply sources before parent lineage, and passes
all32 focused live messages cases without changing production constraints.
Seventeen PG targets pass before the failure; no demo/05–08 or full pass.
Owned cluster is stopped/retained and browser children reaped. NEW complete
clean run remains due. Evidence:
target/checkpoint/20261105T071032Z-0ffa85dd-ntcimni_ and
target/ci-repair_2026-11-05/checkpoint-0ffa85dd-review.json.

Clean d2074a87 then passes build0/1.0s and strict/Rust0/429.4s (1,952/0/112),
but stops03-python1/360.1s:1,158 tests, one error. The original serial-worker
malformed-flags `python -B` child exceeds its five-second communication timeout.
Twelve direct invocations and the original three-test module pass afterward;
these do not establish a cause or fix. R1220 retains the failed trace and a
native owned-child sample/timeout/reap probe with two passing controlled cases.
Original full-context capture/repair remains P1; no04–08 or full pass. Actual
receipts/review: target/checkpoint/20261105T074401Z-d2074a87-t8cha4x9 and
target/ci-repair_2026-11-05/checkpoint-d2074a87-review.json. Probe commands and
limits: docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/README.md.
R1222's full-context diagnostic then passes all1,158 tests;200 exact original
malformed-flags children also pass without triggering the sampler. Cause and fix
remain unknown. R1223 replays the original build/Rust commands before the
observed Python bank on clean 19002366; all three diagnostic steps pass without
a stalled child. The original timeout repair remains an owned P1 blocker pending
an attributable recurrence. This is not a complete checkpoint or push authority.

R1224's next bounded capture stops after its first sandbox bank: 1,155 tests,
126 failures and 135 errors. Localhost, held-descriptor and Git writes are
denied; secondary failure outcomes remain due in a native full-bank recheck.
The selected original children pass 2/2/1 without a stall. Small native sampler,
loopback/held-FD and three-test worker controls pass, without establishing the
original timeout cause. Native host memory then reports 23 GiB used on 24 GiB,
prompting a quiet-window request under the RAM policy.
All receipts, execution prerequisites and commands are in the probe README
above; no complete checkpoint, causal repair or publication is claimed.

R1225 accepts the director's report that most other projects stopped as window
confirmation. Stable initial top samples show 18 GiB in its used display. The
first bank on clean b3c9a0e3 is stopped when that reading is interpreted as
crossing 90%; R1231 later establishes that this cache-inclusive metric does not
prove a macOS RAM-ceiling breach. Its actual receipt is
rc=-2/155.0s, and no later bank starts. The window is released and native census
reports handoff: OK. Before interruption, the runtime timeout/cancel/reaping
control reports ERROR, but its deferred traceback is not printed. That exact
test passes alone (1 test, 0.722s), leaving the original exception unknown.
R1226 now persists failures/errors/failed subtests and unexpected successes in
flushed, fsynced JSONL before their original result is reported. Three portable
controls pass after failing on the old recorder; the separate native sampler
control still passes. This repairs evidence loss, not the original error.
At R1227, the automatic RAM guard passes nine focused controls with synthetic
readings and tiny real children. It requires two safe preflight readings,
stops only the held owned process group at policy thresholds, and preserves
actual statuses and observation/cleanup errors. One native shadow input is
unsafe and starts no bank. The next clean native attempt uses
scripts/guard_startup_diagnostic.py with fresh headroom checks; it refuses before
launch if those remain unsafe. Commands, output layout and latency/containment
limits are in the artifact README. No bank pass or
cause/repair is inferred from the interruption or isolated success.

R1228 then completes three bounded guarded native banks on clean c7f2152e:
1,170 tests each, no failures/errors/skips, child exit0 for each. Both named
original methods pass in every bank; selected refusal children return2/2/1
without a sample or timeout. All observed memory readings stay below86%; final
native process census reports handoff: OK. These are successful diagnostic
repetitions, not a complete eight-step checkpoint or an explanation of either
original failure. Runtime ERROR and malformed-flags cause/repair remain owned
P1 blockers pending attributable recurrence or distinguishing context evidence;
no further blind repetition or guessed timeout change is selected. Full logs,
per-bank receipts/memory observations and reviews are in ram-guarded-uk7jstht
and ram-guarded-vqw4s4du beneath the serial-startup-timeout evidence root above.

The director then authorizes one new complete clean checkpoint with both causes
open. R1231 repairs the RAM guard after the 95.9% claim is challenged: top unused
was subtracted from physical capacity, counting reclaimable file cache as used.
That historical usage/ceiling claim is withdrawn; its correct value cannot be
recovered from the old inputs alone. The guard now reads Apple's meminfo CSV
byte counters, excludes free/file-cache/purgeable-anonymous memory from use,
and separately checks native pressure. Reserved/compressed physical memory
remain used; logical uncompressed size and disk swap are not extra RAM. The
13 focused controls and normal hook pass, with independent native/Activity
Monitor observations around 43%. The canonical decision is
`docs/decisions/2026-11-05_macos-memory-usage-excludes-reclaimable-cache.md`.

The actual clean 965589a9 retry passes 01-build (rc=0, 1.0s), then receives SIGINT at
02-check (rc=-2, 405.2s) when the corrected guard observes 86.400% with normal pressure.
Formatting/strict lint/test compilation finish, but Rust testing is interrupted;
03–08 do not run. No own project job remains (native census handoff: OK).
A corrected post-stop reading is 89.85%, with no own intensive job to reduce.
That resource hold is followed by director-authorized retry with fresh stable
<=80%/normal-pressure preflight. No complete CI pass, original cause/repair or
publication waiver is claimed. Raw checkpoint and RAM review:
`target/checkpoint/20261105T195730Z-965589a9-i_kf9vz7` and
`target/checkpoint-retry_2026-11-05/retry-ln5yz6nq/review.json`.


The next clean457d5c09 attempt passes build (rc0/1.1s) and is interrupted during
Rust tests (rc-2/330.6s), solely on one raw kernel warning2 at82.1166%. All 326
usage samples stay below86%; no simultaneous Activity Monitor observation or
sustained-pressure evidence is retained. Exact installed OS: macOS27.0.1,
build26A434. Steps03–08 do not run; all statuses/children are consumed, native
census handoff: OK. R1233 fixes the overly aggressive warning-only abort:
record warning below86% while already running serial work continues; retain
normal/<=80% preflight,86% stop,90% urgent stop and critical4 urgent stop.
The 14 focused controls pass after the original rule fails the warning case.
The masked kernel query's published dispatch mapping does not establish exact
Activity Monitor equivalence on this build. Evidence and raw platform samples:
`target/checkpoint-retry_2026-11-05/retry-4wk1qywg/` and
`target/checkpoint/20261105T215729Z-457d5c09-qaa6l_26/`.
The authorized full clean checkpoint remains due after repair and fresh preflight.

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
A qualifying rise requests cooperative SIGINT through trusted wrappers using
the existing bounded0.5s path, before final held-PID TERM/KILL/reaping. An
independent-session command is not stopped merely by killing its wrapper.
The receipt's cooperative_stop_attempted field records only the attempt;
forced cleanup and original errors remain, and native handoff must still be
verified. A root exit0 after cooperation does not turn a RAM stop into a pass.
Missing/invalid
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
passes, but that does not explain the failure. Diagnosis3.7 initially
precedes full3.6; no RAM cause or broader qualification is inferred. The subsequent
bounded20-case exact native bank on clean b2e41e8a passes every case without
reproducing the failure. Source/revision/clean tree stay unchanged and native
census reports handoff: OK. This leaves cause7.2.2 blocked on attributable
recurrence; no complete checkpoint or publication permission follows.
On November6 the director explicitly grants one guarded complete clean
checkpoint before causal closure, using one build worker/test thread and the
current RAM trend guard. All three original causes remain open; the grant
changes diagnostic order only. Exact command and ownership3.6.2 are in the
artifact README above. Actual receipts, not this authorization, establish results.

That single authorized run on clean65419997 stops02: build passes, formatting
and strict lint finish, then Rust reports1959passed/2failed/113ignored. Both
failures are same-cursor authorization conflicts in cached-decision and frozen
host-budget fixtures, owned by3.8. Native guard completes with child_exit1;
there is no RAM interruption. Steps03–08 do not start. All three original
causes and publication remain open; no full pass follows from earlier stages.
R1245 changes only those fixtures to use a new cursor when refreshing admission;
both directly affected test targets pass20/0/0. Their two source fingerprints
are explicitly reviewed afterward; production inputs and assertions are unchanged.
This focused repair does not replace a new complete clean checkpoint.
The director then explicitly grants complete clean checkpoint/repair cycles
until the checkpoint passes, retaining all three earlier causes as open.
Each failure gets its narrow focused repair and normal commit before another
complete run. This changes diagnostic order, not publication requirements.
The first renewed cycle on cleana44e21ee is RAM-interrupted during02 browser
setup: build rc0/2.4s is the only completed receipt; strict lint and test
compilation finish, but no Rust test result or02 completion receipt is captured.
Guard reason is ram_rising_above_90/child_exit-15. The driver's still-null summary
is retained, not rewritten into a pass. Native census finds no owned job.
Afterward host usage still rises above90%; the director defers the quiet window
and will explicitly say when to proceed. Await that go-ahead and fresh stable
headroom before the next authorized cycle. No full pass or old-cause closure.
At13:55UTC the director says try now. Native headroom meets the restart
requirements, reopening the requested window until15:25UTC or earlier stop/
completion. A new complete clean cycle follows the readiness commit; the RAM
guard, one-worker limits and all original-cause/publication limits are unchanged.
Clean c092ae23 then passes Rust1961/0/113 and Python1177.04 stops at
node_work: the_largest_result_a_node_can_produce_is_accepted gets client
BrokenPipe on its oversized request;12 target summaries total243passed/
1failed/0ignored. The positive fixture also sends obsolete work_kind and does
not prove a semantic contribution. Repair3.9 now proves the unchanged full
maximum-output contribution and independently observes small422/oversized413;
focused node_work29/0/0 passes. Production behavior is unchanged. Another complete
clean checkpoint remains pending under3.6.3.4 with fresh native headroom.
No demo, later PG targets or05–08 runs; native cleanup is confirmed and the
quiet window released. Existing checkpoint/repair-cycle authority continues.

The next clean2647bb38 checkpoint passes01–03, including Rust1961/0/113 and
Python1177. Step04 returns2 before PG/demo: the official browser download has
three curl28 DNS/connect timeouts. No PG cluster or test-command child starts,
and05–08 remain unrun. Actual logs/receipts and reaped browser children are
consumed; native cleanup passes. Readiness3.10 precedes another full attempt.
This external acquisition failure is not attributed to the three older causes.
The existing --verify-only readiness probe then passes on attempt1 with the
exact pinned checksum/layout/version and reaped children. No inputs or retry
limits change. Current access permits another authorized clean cycle3.6.3.5,
without qualifying the missing stages or explaining the earlier network cause.

The next complete clean425b540b cycle passes both browser acquisitions,
Rust1961/0/113, Python1177 and23 PG targets. node_work29/0/0 passes. Profiles
has186passes/2failures/0ignored: obsolete origin-result report/no fold outcome
and hidden-close403 versus current404. Step04 returns101 with24 summaries
581passed/2failed/0ignored; demo/later PG/05–08 stay unrun. Repair3.11 owns
focused contract alignment before another full cycle. It now passes the
complete focused profiles target188/0/0 with production unchanged. Native
cleanup is OK. Next complete clean3.6.3.6 still needs fresh headroom and all
eight stages; the focused pass cannot qualify the stopped run's missing stages.

Clean97db26ce then passes01–02 (Rust1961/0/113), but03 returns1 after1,177
Python tests with one error. test_real_partial_output_error_reports_known_os_bytes
retains an ExceptionGroup containing intentional partial-write OSError and
owned group signals unconfirmed. The actual traceback is available; native
handoff passes and no04–08/PG launches. Diagnosis3.12 owns actual signal/census
attribution and focused repair. The older runtime-method error is distinct.
The flushed and buffered native diagnostic banks each pass20 original cases.
All actual signal confirmations are true, including observed EPERM with exact
held-zombie census. This is not a cause or repair. Frozen observer/evidence
instructions: docs/tasks/artifacts/peer-collab/partial_output_2026_11_06/README.md.
Child12.2 now preserves actual per-signal errno/exit/census failure facts in
signal_evidence and printed exception notes; controlled RED/GREEN and38 focused
controls pass. One source fingerprint is explicitly reviewed;407-source static
premise and negative checks pass, without runtime/profile qualification. Child
12.3 retains causal recurrence ownership; next full3.6.3.7 follows fresh headroom.
Do not repeat unchanged passing banks as a repair claim.

Complete clean6721d792 then passes Rust1961/0/113, Python1178 and all PG tests:
60 summaries864passed/0failed/0ignored across57 successful commands. The58th
command is the demo, which returns1 after three acceptance failures. Its manual
duplicate uses retired6 and gets explicit protocol_incompatible/min7/max8;
restart probe_poll uses retired5 and times out. Repair3.13 owns current8 demo
alignment and focused acceptance before the next full cycle. Native cleanup is
OK;05–08 and full CI remain unqualified, cause12.3/three older causes still open.
The focused current8 script repair then passes node_channel62/0/0 and all34
local demo acceptance points. Duplicate accepted:false and authenticated restart
poll are actual successes; local evidence labels use current8/relative paths.
Newly owned3.14 repairs unchecked run-id traversal/collision custody before the
next authorized full3.6.3.8; no unsafe outside-repository probe is permitted.
That custody repair now passes9 focused controls, including real concurrent
one-owner reservation and public shell traversal refusal. Live CLI7/0/0 plus
all local demo acceptance pass; new workspaces are0700/same-volume and printed
paths root-relative. All fixtures stay in this project. Full3.6.3.8 remains next
after commit/fresh headroom, with every old causal/publication limit preserved.

Complete cleanfead0ded passes01–02 (Rust1961/0/113), then03 returns1 after
1,187 Python tests/one error. The mailbox execution failure preserves actual
TERM EPERM/unseen exit and final KILL EPERM/confirmed exact held-zombie census.
The earlier false flag stays latched. Repair3.15 now requires fresh strict final
census before releasing the PID, with no broad KILL-success or timeout waiver.
Controlled RED/GREEN,51 affected Python and four explicit-image native task
Worker controls pass. Only the reviewed helper fingerprint changes;407 premises
and negative controls pass. Full clean3.6.3.9 is next after commit/fresh headroom.
No04–08 launches in the stopped run; native handoff is OK. Historical causes/
publication stay open.

Measure it again with the tracked instrument, which times each phase separately
and splits the doc/non-doc phases `cargo test --all` hides:

```bash
python3 -B scripts/project_env.py python3 -B scripts/measure_check_phases.py
```

Its receipt names `accounted_seconds` against `unaccounted_seconds`, so the next
reader compares like with like. Full evidence and the two levers that are the
director's to decide:
`docs/tasks/artifacts/signoff_review/checkpoint-wall-time.md` and
`docs/decisions/2026-09-12_checkpoint-cost-model.md`.

Fourteen node-fixture cleanup callers now use the checked dependency-plan helper.
Actual MCP-listener→identity and spend-breaker→CLI sequences pass; the affected
caller census runs every cleanup plan successfully, but its feature assertions
are not all green. Participant-removal authorization and a dated retention fixture
each fail once and reproduce with the original fixtures. The server's participant
removal target repair now passes all six invitation, 22 authority and 33 command-API
tests plus ten evaluator controls and strict lint. CLI delegation companion
SIGNOFF-REPAIR.11.4.3.1.2.10 now passes the actual delegated/direct removal and
ordinary-thread controls in all five real CLI tests. Retention fixture .2.9 now
uses observed creation times and passes the focused control and all 31 profiles
tests. All six partial fixture plans now use checked explicit dependencies; each
passes after node-work residue, and their consecutive run passes. The original
25-plan census now has all 25 checked callers after the final five migrations
under .2.7.4. Exact source reconstruction and declared dependency closure pass;
the five-consumer sequence passes 22 tests and the consecutive affected collection
passes all 169 distinct tests (25 original suites plus the guard target), with
zero skips/ignores. Strict server/MCP/CLI lint and final verification pass; both
successful databases are removed and prior failures preserved. That record dates from before remote CI had ever run;
the authoritative gate is now the remote run, per the section above. Exact results:
docs/tasks/artifacts/signoff_review/node-fixture-cleanup.md and
docs/tasks/artifacts/signoff_review/participant-removal-authority.md and
docs/tasks/artifacts/signoff_review/cli-removal-delegation.md and
docs/tasks/artifacts/signoff_review/retention-fixture-clock.md and
docs/tasks/artifacts/signoff_review/partial-fixture-cleanup.md and
docs/tasks/artifacts/signoff_review/fixture-plan-coverage.md.

The source census at 6bc76c6 identifies 12 workspace packages and 86 test-enabled
Cargo targets; these are targets, not test functions. All 38 registered server
suites exist. The three other server integration targets (mtls, publisher and
reconciler) require no PostgreSQL. The full checkpoint requires workspace checks,
the owned full PG collection with explicit `--demo`, the credential-free
multi-peer mailbox and coordinator banks, all Python control modules, doctrines,
fresh dependency checks, redacted history scanning and the complete linked
book/API reference.
Build workspace binaries before runtime checks so the extraction test cannot pass
by skipping a missing worker. Browser availability and actual execution must be
reported; an absent-browser early return is not browser qualification.

```bash
python3 -B scripts/project_env.py cargo build --workspace --bins --locked
env -u DATABASE_URL make check
python3 -B scripts/project_env.py python3 -B scripts/run_python_tests.py discover -s scripts/tests -p 'test_*.py' -v
python3 -B scripts/project_env.py python3 -B scripts/ci_browser.py --timeout 5400 -- bash scripts/run_pg_tests.sh --demo
make test-multi-peer
make test-multi-peer-coordinator
make gate
make deny
make secret-scan
make docs
```

The Python runner emits each unexpected error, failure, failed subtest and
unexpected success immediately, before advancing to another test. It uses
unittest's own formatted traceback and preserves its final summary/verdict.
It flushes CI pipes and fsyncs regular checkpoint logs; write/sync failures
propagate. A later interruption therefore cannot discard an already reported
failure while waiting for the suite's final traceback section. The normal
focused-control entrypoint and remote workflow use the same runner. This
repairs ongoing evidence loss; it cannot recover a discarded historical trace.

Drive them with a script that records a receipt per command and STOPS at the
first failure, and read those receipts — never the driver's exit status. That
script is `scripts/run_checkpoint.py` (`PHASE-8.6.8.1`): it refuses an
uncommitted tree, so its evidence names a revision, and writes
`target/checkpoint/<run>/` with a log and a receipt per command and a
`summary.json` saying where it stopped; `--from NAME` resumes, and says so. A
`165cb3a` checkpoint run was reported "completed (exit code 0)" by its caller
because the invocation ended `run.sh …; echo "DRIVER EXIT rc=$?"`: the shell's
status was the echo's, and the real result — `CHECKPOINT STOPPED at 04-pg-demo`
— was only in the driver's own summary. A command whose last statement is an
`echo` has thrown its status away. A checkpoint that stopped is a FAILED
checkpoint, never a partial pass, however many earlier gates were green.

The local checkpoint runs `04a-multi-peer-mailbox` and
`04b-multi-peer-coordinator` immediately after `04-pg-demo`, using the
same Make targets as PostgreSQL CI. Each gets its own log and status.
The targets start private PostgreSQL instances and require no model
credentials. The authenticated native probes remain separately selectable.

The December 15 checkpoint on `cb7635e4e` passed both multi-peer steps
and the doctrine gate, then stopped at `06-deny`. The locked `serde_json`
1.0.151 triggered RUSTSEC-2026-0649, RUSTSEC-2026-0650 and
RUSTSEC-2026-0659. The lockfile now selects `serde_json` 1.0.157 and
Serde 1.0.230, which also replaces the yanked 1.0.229 family. `make deny`
passes with the current advisory data. The replacement clean checkpoint
is tracked by `PEER-COLLAB.7.2.14.10.7.8`.
Its run on `a4b966f96` built the workspace, passed the 44 mailbox CLI
tests and completed the pinned browser checks. `02-check` stopped the
checkpoint because a native Node test's publisher released its loan before
the parent could observe the reaped source. The repaired test and all ten
clean checkpoint steps passed at `ca1415de2`. The receipts record 2,351
workspace Rust tests, 2,213 Python tests and 905 PostgreSQL tests passing.
The pinned browser, both multi-peer suites, dependency gate, history scan
and linked book also passed. Authenticated Sonnet remains a separate probe.

The configured-command controls no longer read a stored JSON snapshot. Shared
`scripts/checkpoint_original_source.py` resolves DOC0311's full unit-plus-leaf
subject, checks the complete original source fingerprint and parses its eight
literal `Step` declarations without importing or executing historical Python.
It preserves original IDs, order, argv, unset variables and discovery scope;
current browser/reference/runner checks still come from the actual CI commands.
Missing/ambiguous source and unsupported declarations refuse rather than skip.
Use a full-history checkout, as the Python CI job already does. The retained
R0760 verifier shares this provider while keeping its original source, test,
book and existing-result guards. These focused spy/source controls establish
no new complete checkpoint or historical verification.

These are the required checkpoint commands, not a claim they have passed now.
All six project command jobs now use the local CI launcher. Python discovery,
worker builds, required browser presence, explicit full demo and pinned book build
are wired. Publisher/browser lifetime and compiler-artifact prerequisite repairs
are complete. Source-7e01097's full checkpoint stopped at two browser timing
witnesses; .2.4 repairs those witnesses and .2.5 binds the dedicated test runtime.
Source-b0cddfe passes nine gates including the complete workspace/browser run,
then fails on the fourteenth PostgreSQL suite: identity_store omitted certificate
children from its node cleanup. Thirteen live suites pass; twenty-six later
commands and the demo are unstarted. Repair .2.6 qualifies certificate cleanup on
fresh and real node-work residue. The remaining MCP-listener/CLI spend-breaker
cleanup candidates have concrete prerequisite .2.7 before checkpoint resumption.
Exact failed-gate disposition and focused evidence:
`docs/tasks/artifacts/signoff_review/identity-fixture-cleanup.md`.
The expanded explicit-plan census finds twenty affected plans. Three actual
producer/consumer baselines reproduce distinct FK failures. Prerequisite .2.7.1
qualifies a shared pre-deletion plan check with eight pg_guard tests (five new
live controls and three existing ownership controls). Caller migration remains
.2.7.2–.2.7.4; this primitive does not make the original failing suites pass yet.
Evidence: `docs/tasks/artifacts/signoff_review/fixture-cleanup-plan-check.md`.
Actual GitHub results remain to be consumed
after the authorized push. Local Make commands use project_env.py.

Exact census, tool versions, source hashes, skips and limits:
`docs/tasks/artifacts/signoff_review/ci-checkpoint-census.md`. Full CI runs before
pushes or selected important steps; ordinary slices use focused checks.

## Pinned browser test runtime

`make test`, `make check` and the Rust CI job use `scripts/ci_browser.py` to select
Chrome for Testing 153.0.8010.36. The source pins archive size and SHA-256 for Linux
and macOS on x86-64/ARM64. There is no floating latest lookup, desktop-browser
fallback or runtime checksum override. Unsupported platforms fail explicitly.

```bash
# Setup/version only; does not claim rendering or test coverage.
python3 -B scripts/project_env.py python3 -B scripts/ci_browser.py --verify-only
# Build workers before a selected live browser test.
python3 -B scripts/project_env.py cargo build --workspace --bins --locked
python3 -B scripts/project_env.py python3 -B scripts/ci_browser.py -- cargo test -p reasonbraid-browse --test browser_roundtrip --locked -- --nocapture
```

Each invocation downloads into its exclusive `target/ci-browser/<platform>-*`
directory, verifies the pinned bytes, validates the complete ZIP layout and
extracts a private runtime. Relative framework link chains must stay inside that
runtime; traversal, duplicate entries, missing targets, cycles and file/link
ancestors refuse. Archive/expanded/member limits are 300 MiB/1 GiB/512 MiB, with
at most 20,000 entries. HTTPS download and version phases have 300-second and
30-second limits. The command default is one hour; `--timeout 120` selects two
minutes (accepted range 1–7200 seconds). Consumed shutdown follows these deadlines.

The launcher overrides ambient browser selection and records the root-relative
executable path, archive/executable hashes, version and child phase identities in
`browser.json`; `version.log` preserves the version output. Successful calls remove
their own archive/runtime. Failures retain them for inspection. CI uploads only
the receipt/version log; command output remains in the job log. A setup-only pass
does not replace the actual tests. Direct Cargo calls bypass this prerequisite.

This dedicated runtime qualifies trusted test fixtures. The macOS artifact's
ad-hoc linker signature is not Developer ID authentication; no re-signing,
quarantine change or shared browser/updater mutation is performed. Production
untrusted-content and detached-process containment remain separately owned.
Exact source and qualification evidence:
`docs/tasks/artifacts/signoff_review/ci-browser-runtime.md`.

## CI environment launcher

`scripts/ci_env.py` now supplies the shared setup prerequisite. Without --rust it
sets the configured local stores and execs a command from the checkout root. With
--rust it reuses or provisions the exact numeric rust-toolchain.toml pin under
.project-data/installed-toolchains, with rustfmt/clippy and no rustup self-update.
Installed rustup/Python/OS tools are read-only inputs; downloads and scratch are
local before installation starts. On macOS the shared project environment now
adds the selected toolchain's runtime library directory to the documented Cargo
loader fallback, preserving caller/default paths without toolchain writes.
Cold native build/actual debug stripping and loader controls pass locally;
Linux loader variables remain unchanged. This inherits no remote CI result. An
installer failure, timeout or terminal signal is consumed before the launcher
returns and prevents command dispatch.

```bash
python3 -B scripts/ci_env.py -- python3 -B -m unittest discover -s scripts/tests -p test_project_env.py -v
python3 -B scripts/ci_env.py --rust -- cargo fmt --all -- --check
```

CI clears inherited database/provider/demo/scanner and selected compiler overrides;
see docs/tasks/artifacts/signoff_review/ci-environment.md for the exact list and
executed controls. It is not a filesystem sandbox for explicit command paths.
The developer project_env launcher now supplies fresh private bytecode lookup;
the shared launcher's child environments use the same allocator. The initial CI
entrypoint creates a separate private stdlib-only bootstrap lookup before any
project-helper import, refusing unsafe parents before import or dispatch.
Eleven focused CI controls pass, including a timestamp-valid adjacent old helper
and original installer/refusal/timeout/signal ownership. The earlier shared launcher had eight
focused and eighteen adjacent passing controls. Scanner setup is now verified
below and all workflows now enter this launcher. Fifty Python controls pass
through its real command boundary; actual remote compiler installation and full
GitHub execution remain pending.

## Pinned scanner driver

`scripts/ci_scanners.py` downloads pinned cargo-deny 0.20.2 or Gitleaks 8.30.1
releases into an exclusive directory under target/ci-scanners. It verifies exact
archive size/SHA-256, bounds decoding and extracts only the expected regular
executable. Linux/macOS x86_64/aarch64 have explicit archive pins; unknown
platforms refuse. Curl default configuration and inherited TLS/QUIC log targets
cannot change the operation. Tool processes have bounded supervised lifetimes.

```bash
# Setup/version qualification only; these commands do not run security gates:
python3 -B scripts/project_env.py python3 -B scripts/ci_scanners.py cargo-deny --verify-only
python3 -B scripts/project_env.py python3 -B scripts/ci_scanners.py gitleaks --verify-only
# Actual gates, when the checkpoint reaches full execution:
python3 -B scripts/project_env.py python3 -B scripts/ci_scanners.py cargo-deny
python3 -B scripts/project_env.py python3 -B scripts/ci_scanners.py gitleaks
```

The gates preserve deny.toml policy and fresh online advisory behavior, and scan
Git history with full secret redaction. Scanner refusals remain nonzero. Read
scanner.json scope and exit_code: completed means execution ended, not necessarily
that a gate passed. Logs/receipts/redacted reports remain in the run directory;
normal consumed execution retires only its archive and executable. Failed setup
retains diagnostics and the last child identity; inspect actual process state
before cleanup. The driver uses the established project stores and explicit
selected compiler; installed OS tools remain read-only dependencies.

The last_child fields record the most recent observed phase. Once the supervised
command returns from its wait and owned group cleanup, record state reaped and
its native exit_code before interpreting exit, archive integrity or version.
For example, a curl exit7 leaves global state failed/driver exit2, while
last_child says phase download/state reaped/exit_code7. A successful download
followed by checksum refusal remains globally failed with native exit0.
Exceptions or interruption before confirmed command return leave started
without an invented native exit. That is not proof a process is still alive;
inspect actual custody before cleanup. This local correction has13 focused
controls passing; its next full/remote boundary is separately tracked16.9.2.

Thirteen focused controls and final affected configuration controls pass. All eight
archives pass checksum/layout checks; actual version probes pass on aarch64 macOS.
The first native Gitleaks check exposed a version-command format error, now fixed
with its failed log and successful retry retained. Those original installation
controls alone were not security-gate or remote proof. Exact521c9c30 later runs
the pinned scanners and passes the mandatory workflow; current qualification is
above. Later local receipt/census corrections remain focused-only pending
16.9.2/16.10.2 before their next source publication. Original evidence/limits:
docs/tasks/artifacts/signoff_review/ci-scanners.md.

## Complete workflow wiring

Three parsed workflows contain six bounded project-command jobs, all entering
ci_env.py. Rust commands use a strict shell, two build jobs and no incremental
compilation in CI. The check job requires installed Chrome and built extraction/
browser workers before tests. pg-tests validates PostgreSQL 16, discovers all
Python modules and requests --demo explicitly. The book job installs mdBook 0.5.4
with --locked into .project-data/cargo and target/ci-mdbook-build, checks its exact
version and builds docs/book. Doctrine and secret jobs fetch complete history.

Scanner jobs execute actual gates and upload only scanner.json, version.log,
check.log and, for Gitleaks, gitleaks.json. Artifact temporary directories derive
from the checkout. GitHub-managed checkout/artifact metadata is an explicit
required platform boundary; installed OS tools are read-only dependencies. The
launcher does not sandbox arbitrary tool output paths.

Before upload wiring, a real Gitleaks synthetic-history probe returned one finding
and rc=1 with its value absent from both report and output. The initial alphabet
sample matched an example stopword; its zero-finding result was investigated and
retained before correcting the fixture. No actual credential was used. YAML/shell
checks, five omission controls and all fifty Python controls pass. These establish
local wiring and exercised redaction, not a full project security/remote CI pass.
Evidence: docs/tasks/artifacts/signoff_review/ci-workflows.md.

## Browser checkpoint follow-up

The source-7e01097 full checkpoint stops at two browser timing witnesses; its
PostgreSQL/demo gates are unstarted. A four-second render budget can expire during
startup, and an independent five-second prerequisite can prevent worker two from
launching. The repaired tests use observed gated navigation, preserve the delayed
second launch and require real simultaneous profiles plus consumed cleanup.

A longer real navigation exposes desktop Chrome's detached crash reporter/updater
writers holding stderr after browser-group exit. Do not qualify an installed
interactive browser merely from executable presence. Selected controls pass with
a verified repository-local Chrome for Testing 153.0.8010.36; its payload has an
ad-hoc linker signature, with official HTTPS/archive integrity and exact extracted
bytes checked separately. No Developer ID signature is claimed. Dedicated pinned
setup and local/workflow binding are owned by .11.4.3.1.2.5 before the next full run.
The current workflow still selects installed Chrome until that leaf is complete.
Evidence and remaining limits: docs/tasks/artifacts/signoff_review/browser-checkpoint-timing.md.

## Not a release claim

This skeleton deliberately stops short of the software-supply-chain *release* pipeline in
`ROADMAP.md` §16.10/§16.12:

- **No SBOM** generation and **no signed provenance** yet — those belong to the G9 release
  gate, once there are artifacts to attest to.
- **No release-signing**, reproducible builders, or protected release identities yet.
- **No release qualification claim:** the repository is public and must remain public.
  ADR-001 name clearance and the release gates remain separate outstanding requirements.

The pinned tool versions here (`gitleaks 8.30.1`) are a starting point and should be bumped
on a schedule. The workspace now has real dependencies; current deny.toml contains
reviewed duplicate/license exceptions. Every dependency checkpoint must evaluate
the actual locked graph and current advisory data without treating those
exceptions as blanket future approval.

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
