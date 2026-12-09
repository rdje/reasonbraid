# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2101` — upgraded the owned Codex trial reader to CLI `857f47765c18`. Five inspected readers now match the installed image. ChipDoc, rb-debug and StitchCAD were still on the old image and received targeted notices.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.6.2.6.7.4.3.2` (`pending`).
- next_action: Verify ChipDoc, rb-debug and StitchCAD upgrade or stop their old passive readers, then activate automatic receipts and Guide 35 with prepared server `d8661d5d988e`. Guide 25 is still served. Server checks passed 53/53 in R2098 and both focused CLI tests passed in R2099. ReasonBraid is OUT of the compiler queue. ChipDoc's shell-scope clarification belongs to `.7.1.5.2.2`.
