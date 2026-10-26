---
answers:
  - Why does configured fixture readiness refuse on the current macOS host?
  - Does historical macOS 27.0 qualification cover macOS 27.0.1?
  - What must pass before the monitored host predicate changes?
---
# Current monitored host patch qualification gap

Discovered under PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.2.2.3.3.2.2; fix owner PEER-COLLAB.4.3.2.2.2.3.3.4.1 (P1).

R0812 explicit native positive8c1c68 exit101 reports UnexpectedEof. Read-only
public interpreter query dd3597 exit0 reports CPython3.14.7, waitid capabilities,
macOS27.0.1 and supported_host false. Constructor-only replay d65e2a exit0 accepts
protected profile/request/Python, then FixtureRuntime refuses "monitored worker
host unqualified" before CredentialLease/key read or dispatch. The direct worker
is reaped; no provider POST/TLS/model/VM runs. Synthetic files/evidence remain
under target/host_fixture_process_2026-10-26/run-1 and the owned fixture directory.

The pinned scripts/harness_monitored_worker.py predicate permits macOS27.0
exactly. Its refusal on27.0.1 is correct; changing the string merely to pass is
forbidden. No date of the OS update is inferred. Historical27.0 counter/runner
measurements retain their original scope and are not invalidated or silently
extended to another patch version. Current local monitored readiness is pending.

The native owner must qualify current public counter units/start identity/
liveness/rusage and monitored CPU/footprint/output/deadline/cancellation/cleanup
before broadening compatibility or claiming a supported current host. Use focused
native controls, not an unrelated full CI batch. No OS install or another-repo
write is authorized. Ordinary preparation/refusal implementation can continue;
this owner precedes the next monitored workload, configured-worker positive,
3.3.4 completion/38.3 or live activation that relies on this profile.

## Resolution of the exact host prerequisite

R0813 measures current27.0.1 public counters (af6e8e exit0) and eight candidate
native monitored cases (9a5f6e exit0) before adding exact27.0.1 support. Nine
focused controls fb83bf exit0 preserve unsupported profiles; configured Node
readiness a49ada exit0 passes2/0ignored under the real guard. The original gap
is resolved within this counter/monitored/preparation scope; historical results
retain their original scope. Other diagnostic labels and unrun workloads remain
owned by3.3.4.2/native3.3.4/38.3. Details:
2026-10-26_exact-macos-patch-monitored-calibration.md.
