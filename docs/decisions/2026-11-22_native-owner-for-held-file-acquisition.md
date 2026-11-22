---
answers:
  - Why does HeldBytes need a native file owner?
  - What builds and validates the private harness file owner?
  - Does the native file owner change mailbox source permissions?
---
# Native ownership before private-file publication

Owners: PEER-COLLAB.4.4.9.4 / REASONBRAID-REPAIR-1532 and
PEER-COLLAB.4.4.9.11 / REASONBRAID-REPAIR-1537.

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

The helper's own source/cache validation also opens directories. Separate actual
`HeldBytes` controls reproduced directory leaks during publication and context
registration; the regular-file owner could not close these distinct resources.
Internal native ABI2 adds directory acquisition with fixed read-only, directory,
no-follow and close-on-exec flags. Every successful directory open enters its
native owner before Python publication. Validation drains all acquired owners,
retaining the exact primary and separate cleanup exceptions.

Bootstrap first verifies the fixed source/ABI/build record and actual library
bytes using native-owned FileIO. Retain that verified open image and load only
through its read-only OS `/dev/fd/` alias. This necessary OS read interface is not
project storage. Before exposing any usable acquisition, repeat complete source,
output, directory, ownership and ACL validation with the new native directory
owners. Public pre-child build/cache inspection retains its full original
validation. Initialization is locked, one source/image is retained per interpreter,
source changes require a new interpreter, and shutdown closes the retained image.
The compiler still runs only before child entry. This scoped repair does not
qualify every private-store constructor or reader.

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
