---
answers:
  - How are fixed guest entrypoint sources held and rechecked?
  - Does guest source preparation authenticate imported modules or grant a turn?
  - Can guest source preparation choose an arbitrary script?
---
# Fixed held guest entrypoint preparation

Owner: PEER-COLLAB.4.3.2.2.2.4.3.2.2.1; REASONBRAID-REPAIR-0830.
Context: clean22b0f606/R0829 hooksdd3f09/postffb01e before activationdca146.
Existing source3390a4/programa6225b/old source integrationc2118d/core Fixture3650f0,
roadmap11/17.4 and book reviewed before code. Real guest parser now exists.

Decision: HostGuestConfig.prepare_sources consumes operator labels into
GuestWorkerSources, a nonclone/nonserialized owner with static Debug, immutable
config view and check(). It holds the actual fixed scripts/harness_guest_worker.py
entrypoint and root. It accepts no script/path/descriptor override and opens no
profile or artifact inputs. Those configuration paths remain data until original
protected session construction. No active turn, interpreter, child, VM, grant or
budget fact is created by this source preflight.

Extract shared WorkerSource from existing fixture WorkerFiles: private fixed
Fixture/Guest selection only, same runtime-derived root/held file and metadata
stamps, same-volume owner/single-link/nonempty bounded regular source, no-follow,
noninherit, protected directory/ACL/nested-Git rules. check rediscovers current
protected names and compares root/source to original held objects. Fixture
WorkerFiles retains its own private work and checks that original directory too.
The fixture script selection and validator rules remain unchanged; source opens
now precede work opens. Guard is entrypoint-only, explicitly not import-graph or
worker-origin authentication; parsing library imports do not become trusted by
this metadata guard. Later source/control/process/native owners must retain the
qualification boundary.

Verification: cargo test -p reasonbraid-node --lib --test worker_delivery
sources_keep_original --locked, actualc3343f exit=0/full; two library/one existing
Node integration pass, zero warnings, compile1m32s/tests0.00/0.11s. Native output/
result target/guest_source_preparation_2026-10-26/run-1. Actual fixed guest source
preflight/private labels, synthetic held-source identical replacement/mode/
symlink refusal and unchanged fixture selection covered. Existing Node/SQLite/
local/stub source/private-work control passes original custody/refusals/retained
root. Formattingb4211c/diff0cf8b3 exit=0, no Rust edits after launch. No actual
guest process/VM/import-graph qualification. Final pages1a997a/bookf9eed0 exit=0;
cached historical API restored separately, fresh API/full bank remains later.

Consequences: next2.2.2 consumes original control and this held preparation with
fixed installed interpreter, preserving original owner on refusal. Bootstrap
readiness/process, actual Node per-call broker and native qualification remain
pending. No default route, macro/schema/wire/SDK or README command change.
