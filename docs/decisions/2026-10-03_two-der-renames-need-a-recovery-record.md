---
answers:
  - Can two atomic DER file replacements leave an unusable workload identity?
  - Does the current node reader detect a mismatched certificate and key?
  - Does the release rollback rehearsal test identity crash recovery?
  - Why is a durable identity recovery record proposed while retaining DER files?
---
# Two DER renames need a recovery record

- **Type:** `finding`
- **Date:** `2026-10-03`
- **Status:** `active` — repair scheduled under `PEER-COLLAB.4.2.2.2` and
  previous-reader qualification under `.4.2.2.3`.
- **Owner / source:** `PEER-COLLAB.4.2.2.1`; synthetic pair probe on `6939d38a`.

`scripts/probe_identity_pair.py` generates two valid synthetic identities,
constructs the current writer's two-rename sequence, kills it after replacing
the certificate and grades the supplied real `rb-node` reader separately.
The old and new coherent pairs each verify; the mixed pair fails signature
verification. The shipped reader nevertheless attempts a handshake with it.
The root is two independent publications followed by two independent reads;
the reader validates the private-key encoding but not its match to the cert.

This is not a fault injected into the production writer. The raw result and
reader failure are in
`target/identity-pair-probe/1fdd9d9a-bac3-4a3d-b536-775233d19eb4/`.
Two tracked probe controls distinguish valid/mixed pairs and require an actual
handshake transport error before reporting that the reader loaded the pair.

The local repair experiment and its interruption, privacy, concurrency and
previous-reader limits are specified once in
`docs/adr/037-local-workload-identity-recovery.md`. Recovery remains unbuilt.
The release rehearsal currently qualifies journal migration rollback from an
already coherent identity; it cannot substitute for the planned identity
interruption and offline-preparation controls.
