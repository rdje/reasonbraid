---
answers:
  - How is typed guest input staged before credential access and Node grants?
  - Which provider model and private work does guest request staging select?
  - Does canonical guest request staging prove FIFO origin or spending authority?
---
# Protected canonical guest request staging

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.1; REASONBRAID-REPAIR-0836.
Context: clean6a097079/R0835 hooksf15e17/postc3d1e5 before activation72a684.
Broker/typed body/VM882f3e, original protected profile/request/prepared contracts
b38c16/ee2e84 and real helpers053ba9, roadmap11/17.4/book reviewed before code.
Current synthetic diagnostic Broker remains separate from production admission.

Decision: GuestRequestInput is a synchronous original host input owner. It
borrows the exact QualifiedProviderProfile and reuses ValidatedRequest's model/
route/schema/canonical request bounds before any new work/key I/O. Fresh
exclusive700 call-UUID4 work is created under that original profile's held private
attempts, bounded by canonical paths and original finite deadline/cancel guards.
Collisions never adopt, repair or delete earlier data. Canonical request.json is
created exclusively, then original HeldBytes keeps its read-only FD/name/content
association. Original profile identity, work name, body/work pointer and encoded
bytes stay checked. No separate input-policy implementation is introduced.

Immutable request extent/output-bound/work data and checked original request/
body/work views have static private repr and refuse copy/pickle/reinit/subclass/
attribute replacement. Trusted caller retains the borrowed profile. close closes
only owned body/work descriptors, keeps private files and original caller profile;
metadata/byte checks remain usable after expiry for inspection/cleanup, no new
work allowance. No credentials, runtime query, provider, endpoint/command/FD/
work-base selector, Node scope/hold/grant/usage or transport is created. Data
staging authenticates no original FIFO or guest source and cannot authorize spend.
Host Python remains trusted; no sandbox against adversarial host code is claimed.

Verification: python3 -B -m unittest discover -s scripts/tests -p
test_harness_guest_request.py, actual867cd9 exit=0/full, four tests0.074s.
Raw/result target/guest_request_staging_2026-10-26/run-1. Actual protected
profile/private files with credential absent, key-open tracker0/runtime spy0;
canonical unique private work/body identity/immutable views/owned FD close and
caller profile preservation. Malformed/foreign model/endpoint/tool/type/expired/
cancelled input creates no attempt. Identical-byte named replacement refuses,
original/replacement bytes remain after close. Forced collisions preserve earlier
bytes and directory without adoption/deletion. Existing profile/validator/
HeldBytes/session/transport code unchanged, normal SCRIPT-CONTROLS applies.
No actual FIFO/VM/provider/Node broker/grant/usage/full-CI qualification inferred.

Consequences: original GuestSession FIFO ownership/read-close coordination2
follows, then actual original Node per-call maxima/grant/producer fact and guest
execution/broker reply/outer join. Actual native qualification remains4.4.
Book/live/task/INDEX/pointer aligned; no normal README command/default route/
public wire/schema/SDK/macro qualification change. No general lesson promoted.

Final pages27c688/bookf1b858/diff88060a exit=0; historical cached API restored
separately, fresh reference/full bank later. Source unchanged after focused
check; generated book pages staged with source before next clean selection.
