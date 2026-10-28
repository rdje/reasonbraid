---
answers:
  - Can a failed spawn and dropped builder be treated as immediate peer EOF?
  - Was the serial pool EOF failure caused by its new resource ownership?
  - What does the native failed-spawn EOF probe establish and leave unknown?
---
# Failed-spawn peer EOF is an observation, not an immediate receipt

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.2.2.2; REASONBRAID-REPAIR-0941.

The new unselected pool test initially assumed that dropping a failed Command
would make its source socket readable as EOF immediately. On the selected
Darwin host that assertion returned WouldBlock. Capacity/claim checks, independent
second-slot I/O and builder-held writer checks had already passed.

Diagnosis isolated the assertion rather than normalizing its failure:

- The exact pool case sometimes reached EOF on its first observation.
- A bounded original-bridge versus pooled comparison reproduced initial
  WouldBlock on both unchanged original and pooled paths, then actual socket/
  pipe EOF. Spawn errors were raw ENOENT, without custom error payloads.
- The independent public C posix_spawn probe reproduces without Rust or the
  pool. All16 controlled failures returned ENOENT and left PID output at -1.
  Exact original parent writer descriptors returned EBADF before the first
  peer read. Both peers initially lacked EOF, then reached EOF at the next
  observation after a nominal10ms sleep. This is not a latency guarantee.

This identifies the new test's incorrect synchronization assumption at the
native spawn-error boundary. It does not establish the OS implementation cause,
prove absence of hostile descendants, or make failed spawn/Drop a cleanup receipt.
The new pool logic required no change. The test now observes actual EOF under
its bounded cleanup-observation cut; that cut grants no work time or admission.
Unexpected data/errors and failure to observe EOF still fail. Original resource
owners remain held; no guessed PID/FD is signaled, waited on, adopted or drained.
Actual child handles elsewhere still require their exclusive original wait.

The retained interface-only probe is `scripts/tests/native_failed_spawn_eof.c`.
It inspects only exact descriptors it created and closed, never a live global
FD table. Its PID output on error is diagnostic data and is never used as a
process handle. The original failed and comparative/native logs and commands
live once in R0941's task record. The installed Rust source was unavailable and
pinned online source could not be retrieved; no standard-library implementation
claim is inferred from an unmatched version or the observed delay.

To reproduce from the repository root using the installed read-only C toolchain:

```bash
python3 -B scripts/project_env.py python3 -B - <<'PY'
from pathlib import Path
import json, subprocess, tempfile
root = Path.cwd()
work = Path(tempfile.mkdtemp(prefix='failed-spawn-eof-', dir=root/'target'))
commands = [
    ['cc', '-std=c11', '-Wall', '-Wextra', '-Werror',
     'scripts/tests/native_failed_spawn_eof.c', '-o', str(work/'probe')],
    [str(work/'probe'), str(work/'known-missing-program')],
]
for label, command in zip(('compile', 'native'), commands):
    with (work/f'{label}.log').open('xb') as log:
        result = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT)
    (work/f'{label}.json').write_text(json.dumps({'returncode': result.returncode})+'\n')
    print((work/f'{label}.log').read_text(), end='')
    print(label, 'returncode:', result.returncode)
    if result.returncode:
        raise SystemExit(result.returncode)
print('retained', work.relative_to(root))
PY
```

The probe is a supported-host measurement, not a production adapter command,
spawn replacement or general cleanup mechanism. Broader/all-host qualification
and actual serial source integration retain their separate task owners.
