---
answers:
  - Why does HeldBytes need a native file owner?
  - What builds and validates the private harness file owner?
  - Does the native file owner change mailbox source permissions?
---
# Native ownership before private-file publication

Owner: PEER-COLLAB.4.4.9.4; REASONBRAID-REPAIR-1532.

The original `HeldBytes` constructor published a raw `os.open` result into a
Python field. Deterministic native-descriptor controls reproduce leaks both
before that publication and after constructor return before context registration.
An additional Python wrapper only moves the unowned integer boundary. Ordinary
pathname FileIO opening does not preserve this interface's descriptor-relative
no-follow and nonblocking flags.

Use the project-owned CPython extension in `scripts/harness_native_owned_fd.c`.
Allocate the native object before `openat`, then hold the successful result in
its C field before signal checking or Python return. Keep fixed read-only,
nonblocking, no-follow and close-on-exec flags. The native object owns cleanup
when an unregistered `HeldBytes` is lost. Explicit close claims its slot first;
neither explicit nor automatic cleanup retries an ambiguously closed number.
Preserve the original constructor error and a separate cleanup error together.
Do not promise collection while references/tracebacks remain, or universal
success when the OS close itself fails.

`scripts/project_env.py` prepares the helper before child execution through
`scripts/build_native_owned_files.py`. Runtime acquisition never invokes a
compiler. Only authored inputs are tracked; ABI/source-specific outputs and all
build stores stay ignored under `target/native-owned-files/` on the repository
volume. The installed C compiler and matching CPython headers are necessary
read-only external dependencies. The fixed loader validates current source,
ABI, closed metadata and output bytes through existing file/ACL checks. This
is a trusted-host integration, not native-code confinement against its owner.

Both source-review walkers include the complete declared native/build closure.
Only the reviewed loader's three exact extension-load calls are admitted;
general dynamic execution remains refused. Node accepts the single fixed C
source as source data, with the same count/byte/namespace limits and original
Python entrypoints. This supplies no source-use grant, paid-start authority,
runtime qualification renewal or new wire contract.

Actual reproduction, repaired focused results and their limits are recorded
once in the owning change record in `docs/tasks/PEER-COLLAB.md`. Build commands
and platform qualification limits are in `docs/book/src/annex-building.md`;
the file lifetime contract is in `docs/book/src/messages.md`.
