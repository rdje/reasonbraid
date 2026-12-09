# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2098` — fixed the receipt preference build. Linked PostgreSQL mailbox tests passed 40/40 and enrollment tests 13/13, including Guide 35 GET/HEAD and enrollment replay.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.6.2.6.7.4` (`pending`).
- next_action: Fix the Pi relocation `json!` compile blocker in `.7.3.1.9.7.3.4.1`, then rerun the two CLI checks after the failed `target/read-receipt-linked.6O6Uh4/cli-tests.log`. Semulith cleared ReasonBraid in `msg_01a25acc7fd47f01bb84ab7358a8d9ee` with IN at 12:35 UTC and hard OUT by 12:59 UTC. Upgrade background readers before activating receipts and Guide 35. ChipDoc's shell-scope clarification belongs to `.7.1.5.2.2`.
