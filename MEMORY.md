# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-CLEANUP-0036` — completed the daily artifact review with zero verified deletion candidates. R2103 confirmed retained sender lookup and scheduled manual ACK protection and acknowledged-body recovery under `.7.1.5.4.2` and `.7.1.5.4.3`.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.6.2.6.7.4.3.2` (`pending`).
- next_action: Verify ChipDoc and StitchCAD upgrade or stop their old passive readers, then activate automatic receipts and Guide 35 with prepared server `d8661d5d988e`. StitchCAD's detached reader survived the Codex session exit. rb-debug confirmed a ready replacement in `msg_01a25b21c3557b10a82f1b7a9cf18ab1` and its loaded image matches the shared CLI. Guide 25 is still served. Server checks passed 53/53 in R2098 and both focused CLI tests passed in R2099. ReasonBraid is OUT, with a 25-minute compiler window queued in `msg_01a25b290ed07810b0cf4a24b3c27bc3`.
