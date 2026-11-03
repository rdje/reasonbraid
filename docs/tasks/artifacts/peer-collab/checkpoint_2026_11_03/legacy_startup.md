# Shared startup-fixture diagnosis — November 3, 2026

Owner: `PEER-COLLAB.4.4.13.2.2.2.2.2.2` / R1197.
Results and acceptance live once in its change record. Historical output custody:
`target/checkpoint_legacy_startup_2026-11-03/`. Do not overwrite prior attempts.

The original checkpoint's legacy case discarded its launch error. Its retained
fixture cannot recover that cause. The unchanged binary's exact isolated repeat
passed, and the 15 related cases passed with diagnostics alone. Rerunning the
original integration target reproduced three real TimedOut launch refusals in
cases using the same one-second missing-input fixture. This establishes the
shared fixture race; it does not reconstruct the first legacy error.

The fixture now allows5000ms, matching its callers' existing five-second startup
window. It tests ownership and missing-input refusal, not a one-second startup
performance guarantee. Production startup/work/root cuts, explicit expired-startup
cases and separate1000ms codec/golden fixtures are unchanged. The original launch
assertion now retains io::Error and actual started state, preserving future causes.

Focused commands, from the repository root:

```bash
python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-node --test worker_delivery guest_control:: -- --nocapture
python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-node --test worker_delivery -- --nocapture
```

The second command is justified by the concrete failure under that target's
normal concurrency after its smaller family passed. It is not a repeated full
workspace gate. Actual runtime cases remain65, with99 explicitly ignored native/
provider cases; no ignored case is enabled. Read actual logs and native receipts.
`diagnostic-group` failed compilation because the diagnostic match first landed
in a sibling function; the scoped correction is in `diagnostic-group-2`. That
authoring error never supplied product-failure or verification evidence.

Only the test and its single reviewed static-premise fingerprint change. Installed
Python/native process APIs are required external read-only inputs; generated
fixture/work/log data stays on the repository volume. No source/private provider
query, submodule or foreign-repository write is part of this repair.
