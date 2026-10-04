---
answers:
  - Why do lifecycle tests no longer signal their recorded PIDs?
  - How does a held endpoint keep cancellation assertions meaningful?
  - What cleans up an offline stub when a test assertion panics?
---
# Lifecycle tests retire stale PID signals

- **Type:** `test defect + repair + actual offline lifecycle qualification`
- **Date:** `2026-10-04`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.3.5.2`, REPAIR-0717.
- **Status:** repair verified; all95 offline adapter tests and strict lint pass.

## Root cause and scope

The REPAIR-0715 native passing run exposes No such process from an unconditional
external kill on recorded PIDs after cancellation. REPAIR-0716 still reproduces
that stderr while separately qualifying an owned endpoint guard. Source census
finds three external kill blocks: Codex and Claude abandonment fallback, plus
Codex shared-operation cleanup. Both old stub branches busy-loop indefinitely,
so deletion alone could strand a failing test. No actual foreign-process signal
is measured; the defect is addressing a numeric identity after its ownership
has ended.

REPAIR-0716 qualifies a private test-held FIFO. Adopt it per attempt in both
abandonment controls and the shared-operation control. Retire the two unused
infinite-loop branches after enumerating every caller in the adapter test tree.
The shared OnceLock still writes all scripts before any spawn. The helper's
private runtime root/same-volume/held identity behavior and test-support dev
feature stay unchanged. Production adapters, SDK version and packages do not
change.

## Assertions and failure cleanup

Each guard stays live through the actual termination assertions. Abandonment
must stop and reap the child after handle Drop. In the shared-operation case,
observe both children live, drop the first, require it stopped/reaped while the
second stays live, then cancel the second through the adapter, drain its stream
and require reaping before either guard closes. An EOF from guard closure cannot
make those assertions pass. PIDs are only for read-only ps observations.

Both adapter PID readers now have a five-second startup bound. A synthetic
never-answering AttemptStream exercises that failure through a consumed Tokio
task; it creates no child. A separate actual controlled-unwind test keeps the
adapter handle live outside catch_unwind, drops its guard during a panic, then
requires guard:eof, stream end and reaping. Core Fixture deliberately retains
that panic fixture; it is owned diagnostic evidence, not an orphaned process or
a leftover open endpoint. Ordinary successful fixtures remove themselves.

The mechanism remains trusted test machinery for measured Darwin and documented
Linux FIFO profiles, with the actual Linux outcome left to remote CI. It does
not qualify whole-tree containment, production adapter behavior, provider
completion, spend authorization or guest accounting authority.

## Verification

Diff review catches an overbroad first edit before any runtime test: selecting
from abandon through the default case removes97 lines, including unrelated
fixture cases. Retain that9282B candidate as
`target/peer_harness_adoption_stubs_edit_first.rs`, SHA256
`721a79fb8ba6802b42319493c326042c86ea785c31acccd7f895e1dedba2c4c6`.
Prepare the correction from committed HEAD, removing each abandon branch only
through its own first terminator:13 lines/13137B final candidate, SHA256
`1b3b9da24197c0b391d596a146e2f5c9a23f53b6c734a6bdd81be2c29bb98980`.
All other cases stay byte-preserved. First lint consumed rc0/9m07s; it does not validate shell case completeness.
The rejected-input log remains `target/peer_harness_adoption_clippy_first.log`.
Apply the13-line correction and restore the neighboring Claude test comment;
all final lint/runtime verification uses corrected frozen inputs.


Final actual offline suite consumed rc0:95 passed/zero failed/zero ignored across
11 result blocks, including24 Codex and14 Claude tests. Both adopted abandonment
paths and shared-operation isolation/cancel/reaping pass. Controlled unwind and
silent-startup controls pass; the Codex target takes5.00s, including the actual
five-second synthetic timeout. No old kill stderr remains. Final source/book
hashes are unchanged from the frozen compile inputs; two book-embedding targets
run against the final prose.

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-adapter --locked --no-fail-fast
python3 -B scripts/project_env.py cargo clippy -p reasonbraid-adapter --all-targets --locked -- -D warnings
python3 -B scripts/project_env.py cargo fmt --all -- --check
```

All consumed rc0; full tests use native ps observation permission with unchanged
assertion strength. Strict final lint takes30.40s. Formatting/book/derived pages/
docpaths/ledger checks pass. Complete8537B test log
`target/peer_harness_adoption_adapter_tests_final.log`, SHA256
`94dff9b807ace305dd75c198e9f7ce8cb8a152986e3fd955d216f58992a98714`.
Strict lint184B log `target/peer_harness_adoption_clippy_final.log`, SHA256
`696e95e206830cf44a4043d49e09d4251f7b0a3d9cb2ed07212613b66105ec4e`.
Source/log/retention pins are in `target/peer_harness_adoption_final_proof.json`;
original compiled inputs are in `target/peer_harness_adoption_compile_inputs.json`.

The only retained lifetime fixture is the controlled-panic diagnostic:
`target/adapter-lifetimes/codex-unwind-01a10656-2b72-7a80-b422-9abd3e10072c/lifetime.fifo`.
The directory is mode0700; the single-link FIFO is mode0600 on the repository
volume with the same owner. Its endpoint is closed and actual child reaping is
verified before the test returns. Every ordinary successful fixture is removed.
Metadata is retained in `target/peer_harness_adoption_retained_fixture.json`;
FIFO contents are never opened/read/hashed for evidence.

After this repair, close the test-cleanup parent and resume bounded actual host
response ID/usage/completed admission `.4.3.2.2.2.3.2`, then trusted aggregate
accounting/journal/integration. No real provider dispatch or VM starts here.
