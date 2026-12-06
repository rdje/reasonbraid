# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-CLEANUP-0032` — retire verified unused compiler output.
- active_work_unit: `GENERATED-ARTIFACTS` → frontier leaf: `.6.30` (`active`).
- next_action: Repair the published Linux Python failures in `.6.30`–`.6.32`. The Rust import repair is committed. Run the exact clean checkpoint and serial schema export, push through the ordinary source-only gate, and consume actual Linux jobs and schema bytes. Remaining guarded cleanup follows CI.
