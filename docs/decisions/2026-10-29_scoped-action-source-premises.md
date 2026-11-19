---
answers:
  - What causes scoped guest action qualification to require source review?
  - Do matching source fingerprints authorize an operator or prove confinement?
  - Which runtime and corpus sources does the premise check inspect?
---
# Scoped action source premises are review alarms

Owner: PEER-COLLAB.4.3.2.3.4.1; REASONBRAID-REPAIR-1011.

The selected action controls have actual native evidence, but that evidence
cannot silently survive changes to its required inputs. A mandatory project
hook compares current sources with a reviewed source baseline. The original
generated JSON map has been superseded by authored review metadata in
`.doctrine/source_reviews.toml` under the director's source-only policy.
There is no automatic update/bless CLI.
A changed input requires its owning task, review of affected contracts and
appropriate focused checks before a new review marker is assigned. Its source
baseline is derived from the commit introducing that marker; a new staged marker
requires its new owning change record and binds only the exact indexed sources.
Full history is required, and missing provenance refuses. The original generated
inventory can be exported under ignored target/source-reviews/ for diagnostics,
but is never an input to the check. Method and limits:
`docs/decisions/2026-11-19_authored-source-review-baselines.md`.

Python roots are the original action/serial brokers, source-bound fixture worker and
owned TLS test fixture. Static flat local imports are followed without executing
modules, including conditional imports and helper imports. Direct dynamic
execution/import calls, relative imports, local packages, untracked dependencies,
source symlinks and off-volume inputs refuse review. All owned node Rust files,
including tests/build.rs, embedded journal migrations and named interface,
manifest/lock/toolchain files are also compared. No submodule implementation is
inspected. Node build.rs explicitly identifies the embedded migrations; omitting
those data files would miss a real build input.

The record fixes profile/serial-actions labels and scoped qualification owners.
It is data, not a receipt, authenticated certificate, root, dispatch permission
or runtime sandbox. This is not full Python reflection, Rust dependency analysis,
reproducible-build proof or external native/OS dependency qualification. Source
formatting/comment changes also require review. Runtime configuration/artifact
identity and protected selection remain separate original-owner checks.

R1012 adds a distinct trusted-host `prepare_guest_actions_fixture_sdk` factory
and held fixed action entrypoint. The action path requires the reviewed exact
initramfs size/SHA-256 against actual fully hashed original input descriptors
before readiness or VM disk creation. Kernel/driver pins and original ownership,
causal clocks, fresh admission and joined cleanup stay required. The generic
internal fixture path remains separate. No SDK request field chooses this mode.
An equal variant label over another image does not qualify it; even another
build of that variant needs explicit pin review and native qualification.

The source map now also follows the actual action entrypoint. It grants no
runtime permission and cannot substitute for original image validation.
R1013 passes the remaining five selected native controls through the same fixed
action path and unchanged pinned image, closing only the supported synthetic
scope. The source record names selection/final-qualification owners and remains
review data. Detailed case limits and actual receipts live in the owning leaf.
Operator/default selection, real providers and full/API/remote/central/restart/
release gates remain separate. Actual controls and limits live in the task leaf.
