---
answers:
  - Which public Darwin counters can a preparation watchdog truthfully observe?
  - How are resource counter units and process identity qualified?
  - Does a sampled footprint or CPU counter establish a hard resource ceiling?
---
# Owned process metrics need unit and liveness controls

- **Type:** `finding + qualification`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.1.2.1`, DOC-0271.
- **Status:** actual direct-child counters calibrated; supervisor/launch still due.

## Public ABI, actual units and living controls

DOC-0270 refused the native resource setter premise. Before the parent watchdog
uses counters, qualify the public installed OS ABI through a finite trusted
child. No production preparer, VM, provider, key or foreign repository is used.
Public OS headers/libraries and installed Python are necessary read-only external
inputs; every writable fixture, home, temporary directory and receipt is local.

The public libproc header declares proc_pid_rusage for a live process or zombie,
returning 0 on success and -1 on failure. The installed sys/resource.h version-0
structure contains a 16-byte UUID and ten uint64 fields, 96 bytes total. The
ctypes binding uses that public layout and signature; no implementation, private
flavor or private flags are consulted. The public Mach timebase structure is two
uint32 fields. [Apple's Mach time units note](https://developer.apple.com/library/archive/qa/qa1398/_index.html)
explains conversion through the numerator/denominator ratio. Public
[rusage structure documentation](https://developer.apple.com/documentation/kernel/rusage_info_v0)
is API context; actual counters and independent clocks establish the units here.

An initial diagnostic interpreted the raw CPU counter as nanoseconds. Its judge
refused: the living allocation comparison succeeded but raw CPU was about 0.0097
seconds against the worker's 0.4035 seconds. Applying the actual Mach ratio 125/3
calibrates CPU against independent process_time and rusage totals. Do not infer
units from a field name. The first phase comparison also selected a sample taken
before the completion marker and a post-exit zero footprint; compare the first
baseline marker sample with the first done marker sample while the child still
holds its data. The API's current footprint may drop, including to zero at exit.
It is not a lifetime peak. [Apple's memory profiling talk](https://developer.apple.com/videos/play/wwdc2022/10106/)
uses the public resource API for footprint and distinguishes peak counters.

Final native Darwin 27.0/arm64 receipt, outside the tool sandbox:
`target/peer_harness_process_metrics_native_qualified.json`; private producer
`target/harness-gateway-probes/process-metrics/375e2aaa8d7740709d756e10a7cde7b1/receipt.json`.

| Re-derived observation | Final actual value |
| --- | --- |
| Independent process CPU / rusage delta | 0.404002 / 0.403991 seconds |
| Converted public CPU delta | 0.404435167 seconds |
| Fixed held allocation / page touches | 67,108,864 bytes / 4,096 pages of 16,384 bytes |
| Living footprint increase | 67,174,448 bytes |
| Timebase numerator / denominator | 125 / 3 |
| Observations / requested interval | 50 / 0.02 seconds |
| Largest observed sample gap / query span | 0.022057 / 0.000015708 seconds (rounded) |
| Child exit / reaped / stderr | 0 / true / empty |

The gaps/query spans describe this one experiment, not guaranteed scheduler or
OS call latency. The fixed worker holds a 64 MiB allocation and runs 0.4 process
CPU seconds, under a five-second parent deadline. Combined markers and private
stderr are bounded; stderr or missing completion refuses qualification. Parent
TERM/KILL and direct child reaping are consumed. All samples retain raw Mach
counter, converted nanoseconds, current footprint/resident bytes, start token,
monotonic observation time and query span. No raw private bytes become a prompt.

## Binding and refusal

`scripts/harness_process_metrics.py` binds a caller-owned Popen and samples before
poll/wait reaps it, preventing PID reuse during observation. A stable nonzero
start token and monotone CPU/time additionally guard identity/counter changes.
The trusted host supplies the child object; no public input selects another PID.
Missing API/query, reaped child, unsupported platform, invalid/nonmonotone metric,
changed start identity or wrong Mach conversion refuse. Current footprint may
fall; monotonic footprint is not required. The version-0 counters report this
process's own usage, not children, total group usage or lifetime memory peak.
A later consumer must keep the child unreaped while taking its final sample.

The strict diagnostic judge requires independent clocks, complete page touch,
living footprint increase, correct raw-to-converted CPU, unchanged identity,
finite bounded query spans, typed outcomes and zero VM/provider/launch promotion.
It ignores a forged summary and rejects missing/malformed/dead sample comparisons.
Six portable controls pass, zero fail/skip; they test ABI shape, conversion and
refusal logic with fixtures, without claiming native Linux qualification.
`target/peer_harness_process_metrics_controls_qualified.log`. Earlier failures and
receipts remain under `target/peer_harness_process_metrics_*`.

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_process_metrics.py
```

## Owned next step and limits

`.4.3.2.2.2.1.3.1.2.2` now owns the monitored runner: actual positive/CPU/footprint
refusal, cancellation/missing-metric, bounded output/time and consumed group
cleanup. Report sampling precision, observed overshoot and unknown dimensions;
never call polling a hard OS ceiling. A hard-cap or whole-tree-metering requirement
that this candidate cannot satisfy refuses before launch. The qualification is
local to the tested public ABI and host; other platforms/changed runtimes need
actual revalidation. Streaming preparation and guest regression remain later.
No Rust/node path, release/security gate or overall status changes.
