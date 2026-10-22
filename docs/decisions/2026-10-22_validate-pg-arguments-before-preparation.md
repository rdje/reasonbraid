---
answers:
  - Why did PostgreSQL runner help or invalid input request a workspace build?
  - Does the PostgreSQL wrapper still prepare the required workspace binaries?
  - What happens when PostgreSQL test preparation fails or is interrupted?
  - Does argument validation qualify faster preparation for selected suites?
---
# Validate PostgreSQL arguments before preparation

- **Type:** qualified verification-entrypoint repair
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.26.1
- **Work unit:** REASONBRAID-REPAIR-0751
- **Date:** 2026-10-22
- **Named original:** 2e7f056119eba3cd68be00197758497762b2df4a
- **Custody:** target/peer_pg_arguments_r0751/

## Reproduced behavior

The shell wrapper built all workspace binaries whenever its first argument was
not `--list`. Consequently `--help`, `authority --list`, unknown suites/options
and invalid or missing ports requested a build before Python parsed them.
Compiler failure could replace the intended metadata or argument diagnostic.

Eight ordinary controls run the exact unchanged wrapper and project environment
against a same-volume local compiler spy. The spy records the actual
`cargo build --workspace --bins --locked` request and returns 43; it never runs
a compiler. Seven controls fail precisely on that unwanted request, while
first-position `--list` passes. The consumed test exit is 1, with eight tests
and seven failures. Cluster names and directory identities remain unchanged.
The frozen wrapper is 1329 bytes, SHA256
b2f3606c335ea41c7aadd4938e5ed1e3e4f99011b210e97b5759d076d6cea5e0.

## Retained preparation and lifecycle

The wrapper explicitly requests preparation from the Python runner. The runner
handles help/list and validates execution arguments first. A valid request then
supervises the unchanged workspace-bin build before discovering PostgreSQL tools
or creating a cluster. Preparation stays outside the suite command list. A direct
Python invocation without the wrapper's explicit request keeps its previous
unprepared behavior.

SIGNOFF-REPAIR.11.34 and original repair b5f40b6c require workspace binaries for
consumers such as profiles' extraction worker. Their published rationale and
original wrapper diff were reviewed. This repair preserves the full build for
every valid wrapper run, locally and in CI; it neither narrows preparation nor
weakens the missing-worker assertion. The earlier concern about silently adding
a build to the mocked runner's command list is addressed by the explicit wrapper
request and separate preparation controls.

Signal handlers are installed before preparation. The existing child publication,
process-group cleanup and reaping primitive supervises that build too. A failed
build preserves its positive exit status, or maps a signal result to the shell
status, without creating a cluster. Interruption returns 130 after owned-child
cleanup. Cargo output is inherited directly rather than suppressed. Successful
preparation preserves suite deduplication/order, default collection, requested
port and explicit/default demonstration policy.

The existing repository environment bootstrap still applies to metadata commands;
this is a no-build/no-cluster contract, not a promise to work without the installed
toolchain inputs that bootstrap checks.

## Qualification and limits

R0752 subsequently narrows preparation for the reviewed ten-suite group while
retaining R0751's metadata/refusal and supervised lifecycle contracts. That change
is still in native qualification; its current scope and remaining proof are in
`docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md`.
The full-build statements in this record describe the original R0751 checkpoint.

All 29 focused Python controls pass with consumed exit 0: 15 original lifecycle
controls, nine real-wrapper controls and five preparation controls. The original
eight wrapper controls retain identical method ASTs. The ninth proves a valid
wrapper request reaches the required full Cargo build and propagates the spy's
43 before creating a cluster. Successful preparation and selected/default/demo
command populations are qualified by mocks. A real owned child sends SIGTERM
during preparation; the runner returns 130, restores handlers and proves its
child reaped and process group absent.

The unchanged SCRIPT-CONTROLS gate consumes exit 0 for all five derived modules:
test_ci_browser.py, test_ci_env.py, test_ci_scanners.py, test_pg_runner.py and
test_pg_runner_live.py. The last exercises real PostgreSQL lifecycle boundaries.
Shell/Python syntax controls also pass. These are script and lifecycle results,
not a new Rust integration-suite result.

Falsification replays the same current nine wrapper controls against isolated,
byte-exact original wrapper/runner/environment sources: seven failures and two
passes, consumed exit 1. The same seven premature-build assertions fail; the
existing list and valid-build controls pass. No production source is reverted.
baseline_verified.json, original_falsifier_verified.json and
fixed_controls_result.json bind the raw outputs and producers.

Of R0750's 505 frozen inputs, exactly the two intended wrapper files differ;
the other 503 inputs, including Rust/product/migrations, and three historical
producers remain exact. The control module has its own frozen original/current
pins. An initial overbroad all-input identity assertion correctly reported those
two wrapper changes; source_continuity.json records the corrected explicit
expectation. R0750 remains the previous product qualification, not a claim that
these changed wrapper bytes were present in its run.

This repair removes preparation requests from metadata/refusal paths. It makes
no timing claim for valid runs. Separately owned .26.2 subsequently qualifies
scoped preparation, the unchanged 286-test population and the protected worker
presence/absence contract; see
docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md.

## Ordinary reproduction

```bash
python3 -B scripts/project_env.py python3 -B -m unittest scripts.tests.test_pg_runner
bash scripts/run_pg_tests.sh --help
bash scripts/run_pg_tests.sh authority --list
# Refuses with an argument diagnostic and exit 2, before build/cluster:
bash scripts/run_pg_tests.sh not_a_real_suite
```

For the original falsifier, use the named original's wrapper/runner/project_env
and rust-toolchain.toml in an owned repository-volume workspace, with the repair's
unchanged current test module. Select `PgWrapperArgumentTests` only. The retained
isolated replay under custody performs this combination without a real compiler
or PostgreSQL start; seven of nine controls must fail on the recorded build
request. Never reinterpret that intentionally red original replay as the repaired
ordinary suite.
