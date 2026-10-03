---
answers:
  - How are installed guest runtime versions and capabilities checked?
  - Which bounds apply to public runtime dependency queries?
  - Why do installed Homebrew binaries remain read-only external inputs?
  - Why did the first ARM chardev-help query refuse?
---
# Public runtime queries are bounded prerequisites

- **Type:** `implementation + qualification`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.2.2`, REPAIR-0684.
- **Status:** actual local public queries qualified; VM/launch remains false.

## Native query boundary

`scripts/harness_runtime_dependencies.py` requires the protected profile/assets
from REPAIR-0683 and probes only the installed public QEMU/curl dependencies.
The fixed candidate requires exact QEMU 11.1.1, OS curl 8.7.1, advertised HVF,
pipe and ARM virt secure/virtualization properties. It never falls back to TCG,
a different curl or broad host access. Curl resolves from the OS command search,
not the Homebrew curl earlier in the ambient toolchain PATH. QEMU is selected
from the trusted host operator's installed toolchain; peers do not supply paths.

Installed public executables have held read-only metadata snapshots: bounded
regular file, root/effective-user ownership, executable/non-writable mode,
native ACL refusal, unchanged name/descriptor identity/size/times before/after
query. This is an operator-trusted OS/toolchain dependency, not a signed binary
attestation or race guarantee against its administrators. QEMU's installed
libraries are required external read-only inputs, outside project data locality;
all generated command HOME/TMP, working directories and receipts stay under the
protected repository-derived attempt root on its volume. No installed binary,
source, build procedure, package state or foreign Git file is modified.

The installation prefix itself is a Homebrew Git checkout. An initial blanket
Git-ancestor classifier therefore refused the published installed Python/QEMU
binaries. That is the wrong boundary for necessary read-only tool inputs. The
corrected tool invokes fixed published version/help flags from private local
cwd/HOME/TMP and never invokes a source/build/Git mutation. Actual installation
Git status is byte-identical before/after final qualification, using
[Git's no-optional-locks mode](https://git-scm.com/docs/git) to avoid optional
index refresh writes. The witness retains only status digest/unchanged fact:
`target/peer_harness_runtime_dependency_external_readonly_final.json`.
This snapshot comparison is not a global filesystem-write tracer.

## Bounded command lifecycle

A trusted public-command runner supplies only PATH, LANG, HOME and TMPDIR,
closes stdin, starts a separate process group, and reads both pipes nonblocking
through [selectors](https://docs.python.org/3/library/selectors.html).
Combined retained stdout/stderr never exceeds 16 KiB. A finite monotonic total
query deadline and cancellation are checked before launch and while reading;
the CLI sets ten seconds for all five queries. Pre-expired/cancelled admission
starts no child. Nonzero, oversized, missing or unexpected diagnostics refuse
with fixed messages, not raw host stderr. A declared cleanup uncertainty also
refuses, while pipes close.

Every outcome terminates the owned group, consumes the direct child's result
and closes its pipes, including when the leader has exited but a descendant
holds a pipe. TERM grace is 0.2 seconds and final direct-child wait is bounded
at one second after KILL. The actual controls observe both direct child reaping
and descendant disappearance. A child that enters an OS state where cleanup
cannot be confirmed must refuse, never become launch readiness. The
[subprocess contract](https://docs.python.org/3/library/subprocess.html) notes
that initial OS process creation itself may not be interruptible by its timeout;
these controls are configured query/output/cleanup bounds, not a hard realtime
OS guarantee. Preparation CPU/memory/storage bounds have their next owner.

The first environment assertion incorrectly equated supplied keys with all
keys observed after interpreter/OS startup. Actual native child adds LC_CTYPE
and __CF_USER_TEXT_ENCODING; [Python locale coercion](https://docs.python.org/3/using/cmdline.html#envvar-PYTHONCOERCECLOCALE)
explains the former. Controls now verify the exact supplied four-key dictionary,
absent synthetic parent canary and only those observed extra keys. No parent
credential value is inspected or emitted. The profile fixture's global
sys.platform spoof also changes the shared native store's ABI choice; a dedicated
host-admission helper/mock isolates that test from actual filesystem OS semantics.
The alias witness is retained, and no native Linux qualification is fabricated.

## Actual refusal, repair and qualification

The first actual chardev query fails: ARM QEMU has no default machine, so
`-no-user-config -chardev help` exits 1 with the public no-machine diagnostic.
Native `-no-user-config -machine virt -chardev help` exits 0 and advertises pipe;
the fixed query is implemented and its offline fixture requires that explicit
machine. Retain the first refusal in
`target/peer_harness_runtime_dependency_actual_first_refusal.json`.

Final actual local qualification executes five public queries, every result
consumed. QEMU 11.1.1, curl 8.7.1, HVF/pipe and virt properties pass; installation
status stays unchanged. `target/peer_harness_runtime_dependency_actual_final.json`
references its private producer receipt. It explicitly records five public
queries, zero VM workload starts/provider requests and launch false. Advertised
HVF is not a new VM or hypervisor permission proof; the actual DOC-0268 guest
completion remains separate.

```bash
python3 -B scripts/project_env.py python3 -B scripts/harness_runtime_dependencies.py \
  .project-data/harness/profile.json
```

This requires an existing protected operator profile, not a peer-provided file.
Fifteen controls pass, zero fail/skip: eight native dependency runner/metadata/
version/capability controls and seven repaired profile controls. The former
include real oversized/nonzero/error, preflight zero-child, TERM-ignoring timeout,
midflight cancellation, exited-leader descendant cleanup, environment boundary
and explicit uncertainty refusal. Log:
`target/peer_harness_runtime_dependency_controls_qualified.log`; earlier failed
logs retained. Book builds. No Rust/node dispatch changes. Protected profile and
public dependency admission are complete; bounded image preparation, trusted
launcher, credentials/TLS/host spend, adapter/actions/node budgets and bounded
live provider qualification remain due. This enables no real-node option.
