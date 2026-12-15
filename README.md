# ReasonBraid

**Working name** (not legally cleared — `docs/adr/001-uncleared-working-name.md`).
This repository is **public** and must remain public. Do not assume crate,
domain, or handle names are obtainable.

ReasonBraid is an agent deliberation and governance platform: authorized humans
and agents can ask a durable network a question without knowing who is online.
Rust — not an LLM — enforces identity, authorization, ordering, budgets, and
publication. Model output stays untrusted until deterministic rules accept it.

## Status

Corrective verification has closed at its bug bar, and delivery resumes.
Current progress and qualification limits: [`LIVE_STATUS.md`](LIVE_STATUS.md).
Execution and repair ownership: [`docs/TASK_TREE.md`](docs/TASK_TREE.md).

## Quick start

Requires CPython 3.11+ and headers, a C compiler, pinned Rust and curl; mdBook builds the book.

```bash
git config core.hooksPath .githooks
make check    # fmt, lint, browser tests
make test-multi-peer  # dedicated PostgreSQL and separate mailbox peers
make gate     # doctrine enforcer
make book     # mdBook (make docs includes the Rust API reference)
make start    # foreground launch (make start-service runs independently)
make reload   # apply a prepared server build (make install-cli puts rb on PATH)
```

Builds, schema exports, Cargo xtasks and local storage: `docs/book/src/annex-building.md`.

## Where to read more

| Need | Canonical home |
| --- | --- |
| Product docs | `docs/book/` |
| Site operator setup | `docs/book/src/site-authority.md` |
| Architecture / gates | `ROADMAP.md` |
| Phase 0 execution | `KICKOFF.md` |
| Agent bootstrap | `CLAUDE.md` / `AGENTS.md` |
| Claim checks | `docs/CLAIM_VERIFICATION.md` |
| Security reporting / support | `SECURITY.md` |

This landing page is governed by [`README_POLICY.md`](README_POLICY.md) and
capped by `README-STABILITY`. Update the shared repository tooling with
`./scripts/update_scaffold.sh <reasonbraid-url>`.

## Non-negotiables

- Nothing changes without a **task-tree leaf** first.
- Record durable facts in `docs/decisions/`.
- Commit per `COMMIT.md`; hooks + CI enforce doctrines.
- Keep **roadmap ↔ code ↔ docs** in lockstep.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option — the Rust ecosystem convention, matching every crate manifest here.
