---
answers:
  - How can guest uncertainty survive a failed write followed by actual guest cleanup?
  - Why is returning only the active turn insufficient for frozen guest recovery?
  - What proves that uncertainty transfer preserves the first reason and timestamp?
---
# Original stopped-guest uncertainty transfer

Owner: PEER-COLLAB.4.3.2.2.2.5.4.3.2.2.2.1; REASONBRAID-REPAIR-0999.

The actual guest worker stores its original `UncertaintyIntent` in a private
OnceLock. Borrowed recovery can record it while source loans remain live, but
the original stopped API exposed only the recorded flag and `into_turn()`.
That method returns the actual active root and leaves the in-memory intent in
the consumed worker. Recreating an uncertainty after a failed first write would
replace its original frozen reason/time. The new full execution entry needs
an actual ownership transfer after native guest cleanup, including when that
first storage attempt has not succeeded.

`StoppedHostGuest::into_uncertain()` now transfers both the exact private intent
and actual active turn into `UncertainHostTurn`. It accepts no reason, timestamp,
scope, provider data or receipt. The private constructor cannot be called with
public copied data. Recorded and unrecorded intents keep their original flag;
recording remains an explicit existing same-owner operation. A stopped guest
without an intent returns the same stopped owner untouched.

The selected actual local fixture control completes one original source, then
freezes guest uncertainty while its source loan is still held. An owned SQLite
trigger rejects the unknown transition after bound closure. Actual guest finish
consumes direct cleanup, and the new transfer returns the unrecorded original
intent/root. After removing that trigger, record uses the first frozen time and
reason, producing one unknown edge. Repeating record changes neither evidence
nor history. The original no-intent/fact-retry control also passes. Full receipts
live under `target/guest_original_uncertainty_transfer_2026-10-29/native-1/` and
are recorded once in the owning task leaf.

This is original recovery custody, not provider status lookup, a known outer
goal, cleanup of an unconfirmed guest, or settlement. The stopped type already
requires actual direct finish. Lost waits remain with their original process
error, not this constructor. The full outer charge remains held and no terminal
report is produced. Other hosts, storage/power-loss/restart matrices, real
providers, full verification and operator opt-in retain their later owners.
