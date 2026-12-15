# Makefile — standard commands. `make gate` = the doctrine enforcer; `make check` = Rust.
SHELL := /usr/bin/env bash
PROJECT_RUN := python3 -B scripts/project_env.py
# Serial schema generation uses conservative test compilation.
SCHEMA_TEST = $(PROJECT_RUN) cargo test --locked -j 1 \
	--config profile.test.codegen-units=4 \
	--config profile.test.package.reasonbraid-server.codegen-units=2 \
	--config profile.test.package.reasonbraid-core.codegen-units=2

.PHONY: help gate check fmt clippy test test-multi-peer test-multi-peer-native test-multi-peer-shutdown test-multi-peer-live-claude test-multi-peer-dsh test-multi-peer-codex-action test-multi-peer-coordinator test-multi-peer-codex-coordinator test-multi-peer-pi-coordinator deny secret-scan book docs schemas demo start start-service reload install-cli dev showcase release hooks bootstrap update-scaffold

help:
	@echo "make gate            - run the doctrine enforcer (scripts/check_doctrines.sh)"
	@echo "make check           - format + strict lint + workspace tests (pinned browser)"
	@echo "make fmt             - cargo fmt --all"
	@echo "make clippy          - cargo clippy --all-targets --all-features -- -D warnings"
	@echo "make test            - build workers + locked tests with pinned browser"
	@echo "make test-multi-peer - round-trip mail between separate worktrees on an isolated PostgreSQL server"
	@echo "make test-multi-peer-native - add stock Codex and Claude Code automatic wakes with fixture models"
	@echo "make test-multi-peer-shutdown - stop real instances with Kimi, stock Pi and stock DSH recoveries in flight"
	@echo "make test-multi-peer-live-claude - verify Sonnet 5.5 wakes and same-session history with an isolated login"
	@echo "make test-multi-peer-dsh - add stock DSH automatic wakes with a fixture model"
	@echo "make test-multi-peer-codex-action - verify authenticated Codex reads and acknowledges its own test mail"
	@echo "make test-multi-peer-coordinator - test recurring peer grants against PostgreSQL with controlled pressure"
	@echo "make test-multi-peer-codex-coordinator - test authenticated Codex coordinator requests through native wakes"
	@echo "make test-multi-peer-pi-coordinator - test authenticated Pi coordinator requests through native wakes"
	@echo "make deny            - cargo deny check: advisories/bans/licenses/sources (requires cargo-deny)"
	@echo "make secret-scan     - gitleaks detect (secret scan; requires gitleaks)"
	@echo "make book            - build the mdBook (requires mdbook)"
	@echo "make docs            - build the book and linked Rust API reference"
	@echo "make schemas         - export current and historical JSON contracts (ignored local files)"
	@echo "make demo            - the two-host crash/reconnect demo (ephemeral PG + evidence bundle)"
	@echo "make start           - start local ReasonBraid and keep enrollments and messages across restarts"
	@echo "make start-service   - start local ReasonBraid independently of this terminal"
	@echo "make reload          - apply a prepared local server build without restarting the service"
	@echo "make install-cli     - make the prepared rb command available on your PATH"
	@echo "make dev             - one-command dev environment: ephemeral PG + rb-server (Ctrl-C cleans up)"
	@echo "make showcase        - try it live: two answering agents + a local page (ask, progress, feedback)"
	@echo "make release         - build workspace binaries and verify the signed release manifest"
	@echo "make hooks           - install the git hooks (core.hooksPath=.githooks)"
	@echo "make bootstrap       - first-time project bootstrap"
	@echo "make update-scaffold - pull the latest ReasonBraid spine (set URL=<reasonbraid-repo>)"

gate:
	$(PROJECT_RUN) scripts/check_doctrines.sh

check:
	$(PROJECT_RUN) cargo xtask check

fmt:
	$(PROJECT_RUN) cargo fmt --all

clippy:
	$(PROJECT_RUN) cargo clippy --all-targets --all-features -- -D warnings

test:
	$(PROJECT_RUN) cargo xtask test

# Supply-chain checks (wired into .github/workflows/supply-chain.yml — see docs/ci.md).
deny:
	$(PROJECT_RUN) cargo deny check

secret-scan:
	$(PROJECT_RUN) gitleaks detect --source . --redact

book:
	$(PROJECT_RUN) python3 -B scripts/build_book_pages.py
	$(PROJECT_RUN) mdbook build docs/book

docs:
	$(PROJECT_RUN) cargo xtask docs

# The sources are versioned; generated schema files never enter Git.
schemas:
	$(SCHEMA_TEST) -p reasonbraid-core --lib envelope::tests::write_schema_goldens -- --ignored --exact --test-threads=1
	$(SCHEMA_TEST) -p reasonbraid-core --lib envelope::v0_4::write_historical_envelope_schemas -- --ignored --exact --test-threads=1
	$(SCHEMA_TEST) -p reasonbraid-server --lib threads::published_schemas::write_command_schemas -- --ignored --exact --test-threads=1
	$(SCHEMA_TEST) -p reasonbraid-server --lib api::published_read_schemas::write_read_schemas -- --ignored --exact --test-threads=1
	$(SCHEMA_TEST) -p reasonbraid-server --lib node_channel::published_schemas::write_node_channel_schemas -- --ignored --exact --test-threads=1
	$(SCHEMA_TEST) -p reasonbraid-server --lib node_channel::schema_history::v8_tests::channel_8_preservation_write_historical_channel_8_schemas -- --ignored --exact --test-threads=1
	$(SCHEMA_TEST) -p reasonbraid-server --lib node_channel::schema_history::v7_tests::write_historical_channel_7_schemas -- --ignored --exact --test-threads=1
	$(SCHEMA_TEST) -p reasonbraid-server --lib node_channel::schema_history::v6_tests::write_historical_channel_6_schemas -- --ignored --exact --test-threads=1
	$(SCHEMA_TEST) -p reasonbraid-server --lib node_channel::schema_history::v5_tests::write_historical_channel_5_schemas -- --ignored --exact --test-threads=1

# The WP6 two-host demonstration (.6.2): the full crash/reconnect scenario with
# real kill points and a grep-verified acceptance bundle. Runs the server suites +
# CLI e2e first; the evidence lands under target/demo/<run-id>/.
demo:
	RB_DEMO=1 $(PROJECT_RUN) bash scripts/run_pg_tests.sh

# Try it live (SHOWCASE.1, the director's request): a disposable system with two
# answering agents and a local page to ask, watch progress and leave feedback.
# Ctrl-C tears everything down. `python3 -B scripts/showcase.py status` needs no server.
showcase:
	python3 -B scripts/showcase.py up

# The prepared instance stops on exit and keeps its database.
start:
	@bash scripts/dev.sh --prebuilt --retain-data \
		--port "$${REASONBRAID_LOCAL_PORT:-4310}" --pg-port "$${REASONBRAID_LOCAL_PG_PORT:-55432}"

start-service:
	@python3 -B deploy/start_local_service.py

reload:
	@python3 -B deploy/request_local_reload.py

install-cli:
	@python3 -B deploy/install_local_cli.py

# `bash scripts/dev.sh --check` verifies the development loop.
dev:
	$(PROJECT_RUN) scripts/dev.sh

# Real loopback server and PostgreSQL, with independent client worktrees.
test-multi-peer:
	$(PROJECT_RUN) python3 -B deploy/probe_multi_peer_mailbox.py --faults --restart
	$(PROJECT_RUN) python3 -B deploy/probe_local_instances.py

test-multi-peer-native:
	$(PROJECT_RUN) python3 -B deploy/probe_multi_peer_mailbox.py --codex-wake --claude-wake --faults --restart
	$(PROJECT_RUN) python3 -B deploy/probe_local_instances.py --claude-shutdown
	$(PROJECT_RUN) python3 -B deploy/probe_local_instances.py --codex-shutdown

test-multi-peer-shutdown:
	$(PROJECT_RUN) python3 -B deploy/probe_instance_recovery_shutdown.py

test-multi-peer-live-claude:
	$(PROJECT_RUN) python3 -B deploy/probe_multi_peer_mailbox.py --live-claude --faults --restart

test-multi-peer-dsh:
	$(PROJECT_RUN) python3 -B deploy/probe_multi_peer_mailbox.py --dsh-wake --faults --restart

test-multi-peer-codex-action:
	$(PROJECT_RUN) python3 -B deploy/probe_codex_mailbox_action.py

test-multi-peer-coordinator:
	$(PROJECT_RUN) python3 -B deploy/probe_coordinator_multi_peer.py --notice-restart

test-multi-peer-codex-coordinator:
	$(PROJECT_RUN) python3 -B deploy/probe_native_coordinator_actions.py --harness codex

test-multi-peer-pi-coordinator:
	$(PROJECT_RUN) python3 -B deploy/probe_native_coordinator_actions.py --harness pi

# The local/LAN deployment package (PHASE-1.7.2): the four self-contained
# binaries (migrations + the console embed at compile time). The LAN runbook
# is deploy/README.md; the release-built proof is
# `bash scripts/demo_two_host.sh --database-url ... --release`.
# The `.2.3` signing step (ADR-027): the per-binary digest manifest + the
# Ed25519 signature — the release identity key generates on first use (the
# dev placement: the releaser's local file, gitignored).
#
# ⛔ THE SIGNED SET IS DERIVED, NOT LISTED (`SIGNOFF-REPAIR.6.8.1`). This target
# used to carry `--bin rb --bin rb-server --bin rb-node --bin rb-journal` — FOUR
# — while the line above it built TEN, and nothing could notice: the six it
# omitted landed in the same directory and were named by no manifest. Two of
# them are the acquisition workers `rb-server` SPAWNS, and
# `extraction::worker_path` resolves those from `current_exe().parent()` — this
# very directory. The flags now come from `.doctrine/release_binaries.tsv`,
# which carries every binary with a disposition and a reason, and
# `scripts/census_release_binaries.py --check` is the registered gate that
# refuses a workspace binary the ledger does not adjudicate.
#
# The census EMITS the flags rather than make parsing the ledger itself: one
# parser, asked by name. The first attempt had make run its own awk over the
# TSV and failed immediately for a reason worth keeping — make strips `\043` as
# a comment inside `$(shell ...)`, so the awk program's own skip-comments rule
# truncated the call.
# ⛔ `=` and NOT `:=` (`SIGNOFF-REPAIR.6.8.1.1`). A simply-expanded `:=` is
# evaluated when the Makefile is PARSED, so every `make` invocation — `gate`,
# `check`, `hooks` — spawned this census, and a broken or missing script
# printed an error on targets that have nothing to do with releasing.
# Recursive expansion evaluates it only where it is used, which is once, in
# the recipe below.
RELEASE_BIN_FLAGS = $(shell python3 -B scripts/census_release_binaries.py --release-flags)

release:
	$(PROJECT_RUN) cargo build --release --bins
	@ls -l target/release/rb target/release/rb-server target/release/rb-node target/release/rb-journal
	@$(PROJECT_RUN) bash -c 'test -f release-key.pk8 || ./target/release/rb-release-manifest keygen'
	$(PROJECT_RUN) ./target/release/rb-release-manifest generate --bin-dir target/release \
		$(RELEASE_BIN_FLAGS) \
		--out target/release/release-manifest.json
	$(PROJECT_RUN) ./target/release/rb-release-manifest verify --bin-dir target/release \
		--manifest target/release/release-manifest.json \
		--sig target/release/release-manifest.json.sig
# The identity a verifier needs (`SIGNOFF-REPAIR.11.24.1.4.1`). Until this step
# existed, `verify` derived the public key from the PRIVATE one, so the only
# party who could check a release was the party who signed it. The export is
# skipped when the file is already there, because `pubkey` refuses to overwrite
# a published identity; a RE-KEY therefore writes a new file under a new name,
# which is what docs/runbooks/signing-key-incident.md says to do.
	@$(PROJECT_RUN) bash -c 'test -f target/release/release-identity.pub || \
		./target/release/rb-release-manifest pubkey \
		--out target/release/release-identity.pub'

hooks:
	$(PROJECT_RUN) git config core.hooksPath .githooks
	@echo "git hooks activated (core.hooksPath=.githooks)"

bootstrap:
	$(PROJECT_RUN) scripts/bootstrap.sh

update-scaffold:
	$(PROJECT_RUN) scripts/update_scaffold.sh $(URL)
