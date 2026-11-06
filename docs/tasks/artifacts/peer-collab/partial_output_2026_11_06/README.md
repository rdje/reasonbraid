# Native partial-output cleanup diagnosis

Owner: `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.12`.
The single change record for these observations is child12.1/R1256.

The full clean97db26ce checkpoint stops in the original partial-output control
with an ExceptionGroup containing intentional partial-write OSError and generic
owned-group signal refusal. Its actual failure remains under
target/checkpoint/20261106T161346Z-97db26ce-ts0pkm99/03-python.log.

`observe_case.py` delegates the native calls used by the unchanged original
control. It records signal errno, held waitid results and actual Darwin group
census return/errno/PIDs. The final observer buffers disk writes until each
case finishes. It runs at most20 original cases and stops at the first failure.
Observation overhead can change scheduling; passing cases prove no repair.

Invoke through the project environment and the existing native RAM guard, with
a fresh exclusive repository-relative output directory as its sole argument:

```text
python3 -B docs/tasks/artifacts/peer-collab/partial_output_2026_11_06/observe_case.py <owned-output-directory>
```

Do not repeat the unchanged passing banks to reconstruct discarded history.
The first flushed bank original-c6hcrku4 and final buffered bank
buffered-makrcxl3 both pass20 cases. The latter also observes TERM EPERM twice,
confirmed by the exact held-zombie census. All actual confirmation results are
true; the original failure has not recurred. Raw logs, receipts and consumed
length/hash review live under target/partial-output-diagnosis_2026-11-06/.
One preflight refused before starting tests; a subsequent fresh preflight
permitted the single buffered bank. Native handoff is OK.

Child12.2 owns the separate source-proven diagnostic loss: current cleanup
combines TERM/KILL booleans and discards errno/census state before raising its
generic refusal. Child12.3 owns actual recurrence attribution and causal repair.
The original cause, three older causes and publication stay open. No production
or original-control source changes occur in these banks.

The native group census reads macOS's `/usr/lib/libproc.dylib`, the necessary
read-only operating-system dependency already used by the owned-child helper.
Every generated log, snapshot and fixture stays on the repository volume.
