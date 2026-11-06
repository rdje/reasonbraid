answers: how is macOS RAM usage measured; why was the 95.9 percent memory claim withdrawn; what memory metric controls checkpoint launch

# macOS RAM usage excludes reclaimable cache

- **Date:** 2026-11-05
- **Owner:** PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.1 (REASONBRAID-REPAIR-1231).
- **Status:** accepted; measurement defect repaired, original test causes remain open.

## Context

The first diagnostic guard subtracted `top`'s rounded unused-memory display
from installed physical RAM. That measures non-free memory, including cache
that macOS can reclaim. It does not establish Activity Monitor's Memory Used
or prove that the director's RAM ceiling was crossed. Checking the display's
binary units did not check this semantic distinction.

The director challenged the reported 95.9% rise. Retained original input proves
only the old calculation's 95.85%, not the correct usage at that historical
instant: cache categories and an Activity Monitor observation were not captured.
The earlier ceiling-breach claim is withdrawn. Neither original native test
failure is attributed to RAM by this correction.

## Decision

The guard uses the installed Apple `meminfo` tool's CSV byte counters, with
physical capacity from `sysctl hw.memsize`:

```text
available = free + cached_files + anonymous_purgeable
used = physical_capacity - available
used_percent = 100 * used / physical_capacity
```

This is a conservative cache-excluding physical-use metric. Reserved/carved-out
and unaccounted physical RAM remain used. Anonymous inactive pages are not
subtracted. The physical compressor remains used; logical uncompressed size
and on-disk swap are not added to RAM. Purgeable pages are a subset of anonymous
memory, rather than an extra physical category. `meminfo`'s aggregate CSV
`total` is not substituted for installed capacity.

The current host's `meminfo(1)` manual defines these categories and CSV byte
units; `vm_stat(1)` recommends `meminfo` for physical-memory inspection. These
are necessary read-only installed OS inputs, not project data or a foreign
repository dependency. The CSV output uses the child's standard-output device;
all retained evidence stays under the repository's `target/` directory.
Missing tools, malformed/ambiguous samples or impossible counters refuse;
there is no fallback to the old `top` calculation.

The guard separately reads the native memory-pressure state. Apple's
[kernel query](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_memorystatus_notify.c)
converts it to dispatch levels, whose constants the installed public dispatch
header defines:1 normal, 2 warning, 4 critical. Unknown/unavailable levels refuse.
R1235 applies the director's superseding trend policy. The guard records three
preflight observations, then keeps a rolling window of three during execution.
Only three consecutive samples strictly above90%, each higher than its
predecessor, refuse launch or stop running owned work. Exact byte fractions
are compared without display rounding. The nominal interval is one second;
OS queries retain their own timeouts. The receipt names policy
`above90_three_increasing_v1` and the interval.

An isolated spike, flat or falling readings, and pressure flags alone are
recorded without intervention. The former80% preflight/86% stop and critical-
flag stop no longer apply. A rising above90% stop promptly uses the existing
held-group kill/reap path. Unavailable/invalid observation and user interruption
still consume owned work and retain actual errors. This is sampled trend
intervention, not a guarantee of an instantaneous physical-memory ceiling.

### Cooperative shutdown refinement — 2026-11-06

The clean e3d83370 checkpoint's RAM stop reaped its root but left the PG driver
running in its own session. The urgent path bypassed cooperative interruption
and immediately terminated the root group, which can kill a wrapper before it
forwards stop to its owned command. The exact driver was subsequently
interrupted, its cluster stopped/retained and native handoff verified.

R1268 now uses the existing bounded SIGINT path for RAM stops too, before final
held-PID TERM/KILL/reaping. The cooperation bound remains0.5s; non-cooperation or
a refused interrupt still reaches forceful cleanup, with the original error
retained. `cooperative_stop_attempted` records an attempt, not descendant
completion. The RAM trend, observation interval and thresholds are unchanged.

This is trusted-wrapper cooperation, not hostile whole-tree containment. A
native no-background census remains required at handoff, and unexpected
remaining owned processes require actual cleanup. Restart after a memory stop
aims for stable80% or less and sufficient headroom under the director's RAM
policy; that restart decision is distinct from the generic trend detector.
Evidence and focused separate-session/refusal controls:
`PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.6`.

This metric is not a byte-exact API for Activity Monitor's asynchronous display,
nor a guarantee that every cached page can be reclaimed without I/O. Pressure
is a separate signal; the percentage printed by `memory_pressure -Q` is not
inverted into RAM usage. Apple's [Activity Monitor guide](https://support.apple.com/en-sa/guide/activity-monitor/actmntr1004/10.14/mac/15.0)
distinguishes cached files from memory used and explains pressure's broader inputs.

## Evidence and consequences

The owning leaf retains the before/after control and native/UI observations.
The cache-heavy regression fails the original guard's launch decision and
passes the repair; the owned-child stop/reap controls remain active. Fresh
native readings after host load changes are about 43%, with normal pressure;
Activity Monitor independently displays 10.29 GB/24 GB, about 42.9%. These are
nearby observations of a changing host, not identical atomic snapshots.

The premature quiet-window request is withdrawn when real headroom is adequate.
The already authorized complete checkpoint still gets a fresh safe preflight,
continuous monitoring and original command receipts. A real future headroom
constraint requires a new quiet-window request. No original failure is closed
and no publication permission is created by a corrected memory reading.

Raw evidence and controlled outputs:
`target/checkpoint-retry_2026-11-05/memory-review-t5zwy45f/`.
Reproduction and exact limits:
`docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/README.md`.

## macOS 27 warning interpretation amendment

Owner: PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.1 (R1233).
Installed read-only tools identify macOS27.0.1/build26A434, Darwin27.0.0.
The clean457d5c09 run ends solely on one raw warning2 at82.1166%, below86%.
The earlier rule added an abort beyond the director's numeric RAM policy;
that policy decision is corrected without changing the cache-excluding metric.

The installed public dispatch header defines normal1/warn2/critical4. Apple's
published kernel source converts this masked sysctl to those levels, but is
not a verified source match for this exact OS build or a public Activity
Monitor API. A raw warning does not establish duration, visible graph color,
or sustained host pressure. No contemporaneous graph is retained and the fresh
UI observation tool fails to start; no current visual cross-check is claimed.
Apple's [Activity Monitor pressure guide](https://support.apple.com/en-ca/guide/activity-monitor/actmntr34865/mac)
explains the distinction between usage and pressure. We do not infer graph
smoothing or the cause of a transient signal from the missing observation.

The owning leaf retains the old-rule RED/new-rule GREEN, unchanged numeric/
critical/cleanup controls, actual stopped checkpoint receipts and five fresh
native samples. Both original P1 causes and full publication verification
remain open. No pressure stress allocation, simulation or unrelated-job signal
is used to investigate this correction.

## Superseding director trend directive (implemented by R1235)

During the clean72f7eed0 attempt, the director says to observe the trend and
raise a situation when use crosses90% and keeps increasing, with no reaction
to an isolated spike. This supersedes the earlier fixed runtime86/90 response.
The current run's source stays unchanged, and its guard does not interrupt.
PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.3 implements and checks
the precise rule above at the next clean boundary. The16 focused controls
pass after the former guard fails the non-rising cases. This does not equate
usage with pressure. Raw counters,
separate pressure evidence, same-volume data and owned-child cleanup persist.
