# AGENTS.md — harness-neutral entrypoint

Generated artifacts must never be Git tracked or committed. Read
`GENERATED_ARTIFACTS.md`, the canonical source-only policy (director, 2026-11-18).
It supersedes older instructions to commit generated views, snapshots or proof.

Different AI harnesses auto-read different bootstrap files (`CLAUDE.md`, `AGENTS.md`,
`.cursorrules`, `GEMINI.md`, …). They all point to the same place.

ReasonBraid's host processes write only to storage owned by this repository.
A peer-owned runner starts the peer workload under that peer's permissions,
from the peer's own worktree. The coordinator owns grant and process records.

**→ Read [`CLAUDE.md`](CLAUDE.md) first.** It is the canonical agent bootstrap and is not
Claude-specific — the name is just the file one common harness auto-loads. Every rule in
it applies to any agent.

The discipline this repo enforces (durable memory, task-tree ownership, strict commits,
mechanical doctrine gates) is defined in `MEMORY_ARCHITECTURE.md`, `TOOLBOX.md`,
`DOCTRINE_ENFORCEMENT.md`, and `COMMIT.md`, and is enforced by git hooks + CI — so it
binds you regardless of which harness you are.
