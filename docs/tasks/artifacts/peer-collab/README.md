# Recruitment baseline producers

These are historical test inputs, owned by
`PEER-COLLAB.4.3.2.2.2.3.9.2.1`. They preserve the actual temporary controls
without adding known-failing baseline assertions to the ordinary test suite.
Apply each patch separately to its named base in a task-owned checkout of this
repository. Retrieve the patch from the commit that added this record before
switching to the older base; keep all checkouts and outputs on the repository's
volume. The normal task ownership and commit rules still apply.

| Producer | Base | Question |
| --- | --- | --- |
| `docs/tasks/artifacts/peer-collab/recruitment_revocation_baseline.patch` | `12b487f03772803912169a89151933d60a7f1c93` | Does either public direction writer wait for a foreign join held at its post-read response INSERT? |
| `docs/tasks/artifacts/peer-collab/recruitment_close_guard_baseline.patch` | `be63ef180567d175963e7bd7ea1e00cb43ac2ecb` | Does public close acquire its authority guard before the call row, on panel success and minimum refusal? |

For either producer, first check and apply the selected patch, then use the
published PostgreSQL runner. For example, from the named close-baseline base:

```bash
git apply --check docs/tasks/artifacts/peer-collab/recruitment_close_guard_baseline.patch
git apply docs/tasks/artifacts/peer-collab/recruitment_close_guard_baseline.patch
RB_DEMO=0 bash scripts/run_pg_tests.sh profiles
```

These controls require actual PostgreSQL. An offline skip is not qualification.
The revocation baseline yielded 110 passes and two desired-order failures,
with no ignored or filtered tests; both writer-first controls and the live
control passed. The close baseline's desired assertions require a NOWAIT
call-row probe to succeed while the public handler waits on the test-owned
canonical tenant guard. Both holder and HTTP jobs are consumed before those
assertions. The actual close run yielded 107 passes and two desired-order failures,
with no ignored or filtered tests. Both probes returned `55P03`; panel success
and minimum refusal retained the two admissions and their late-response behavior.
The closing task and decision record preserve the observed backends and effects;
no future-patch deadlock is inferred.

The public patch check and application have been exercised on project-local
copies of both exact base files. Each reconstructed test source matches its
frozen baseline hash. This verifies producer identity; it does not rerun the
historical database observations. Full local logs and receipts remain under
`target/peer_recruitment_revocation_proof.json` and
`target/peer_recruitment_close_guard_proof.json`. Those outputs are machine-local
evidence, while these tracked producers and the task/decision records survive
clone or session loss. The complete guarded implementation and its ordinary
green controls remain owned by `.3.9.2.2`.
