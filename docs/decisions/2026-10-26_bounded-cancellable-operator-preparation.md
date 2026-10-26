---
answers:
  - Can protected operator profile and asset preparation honor cancellation and a deadline?
  - Do expired preparation limits prevent metadata checks or cleanup of held resources?
  - Does protected profile qualification authorize a VM or provider request?
---
# Bounded cancellable operator preparation

Owner: PEER-COLLAB.4.3.2.2.2.4.2.1; REASONBRAID-REPAIR-0824.
Context: cleane0c47b0e/R0823, hooksa8c8ba/post211952 precede ownership.
Original protected QualifiedProfile/PinnedAsset sourcef44c7b/ed6479, roadmap14/
17.4/16.12 and relevant guest/launcher book reviewed. Existing read-only operator
qualification is not bounded-work permission; launcher preparation needs an
optional cooperative cut around input hashing before composing live resources.

Decision: additive keyword-only deadline=None/cancel=None on QualifiedProfile
and PinnedAsset. A module-local guard avoids circular dependencies with conversion
and runtime code that already imports profile primitives. Supplied deadline must
be an exact int/float, finite and unexpired against monotonic time; cancellation
must be callable and unset. Default None preserves existing read-only behavior.
Guard before profile I/O, after bounded profile read, before/after asset chunks,
EOF/finalization and successful preparation return. Original partial asset FD and
previous profile resources close on refusal. Existing root/path/private owner/
mode/ACL/pin/source metadata checks and supported-host policy stay unchanged.

This is cooperative preparation control, not preemption of a blocking filesystem
call or a hard real-time limit. Limits are not retained as a lease on subsequent
metadata check/receipt/close: original resources stay inspectable/closable after
expiry/cancellation, and those calls grant no fresh work. Profile qualification
still declares launch/runtime dependencies false and starts no VM/provider.

Firstcfbb26 exit1/full:5fixture setup errors, before feature observations.
The test's two-chunk+17 byte asset exceeds create_file's default65536 bound;
public contract71ff6c confirms explicit maximum=len(body) is required. Corrected
test only, production unchanged after initial launch. Failure log/receipt kept
under target/profile_preparation_2026-10-26/run-1.

Final2c8bcb exit=0/full: python3 -B scripts/project_env.py python3 -B -m unittest
discover -s scripts/tests -p test_harness_profile_preparation.py;5tests/0failure/
0error in0.020s. No source changes after run-2. Actual protected small files and
synthetic publisher pins/supported-host seam cover invalid/expired/pre-cancel
refusal before root open, original cancellation or expiry during first actual
asset read with partial FD closed, valid bounded/default full pin and snapshot
behavior, late metadata/receipt/close after cancellation. No native-host/image/
large bank, OS child, VM, provider, actual issuer, full CI or live route qualified.
Actual logs/receipts target/profile_preparation_2026-10-26/run-1 and run-2.

Normal affected SCRIPT-CONTROLS remain active. Protected original session/config/
fresh attempt ownership4.2.2 and consuming execution/structured result4.2.3 follow;
actual native3.3.4/38.3 gates remain. Book/live/task/INDEX align; README/objective/
layout/commands, wire/schema/SDK/macros stable. No general lesson or authority
promoted from data; this record owns the additive preparation contract.

Final pages0ac512/bookb06662/cached API8b85e4 exit=0 sequentially, no
fresh Rustdoc or broader bank.
