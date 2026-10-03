---
answers:
  - Does setting native CPU or memory limits qualify host preparation bounds?
  - What did the local Darwin resource-limit experiment actually show?
  - How is an unqualified preparation limit kept from becoming launch readiness?
  - Who owns replacing the failed preparation limit premise?
---
# Native limit declarations do not prove enforcement

- **Type:** `finding + experiment`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.1.1`, DOC-0270.
- **Status:** tested preparation limit premise refused; launch false.

## Premise and actual counterexamples

Before trusting a prepared-image worker, measure the proposed native resource
limits. `ROADMAP.md` §§11.7 and 14 require truthful limits and unknown dimensions,
not a successful setter relabelled as enforcement. No existing production
preparer used this premise; the conditional guest profile remains unqualified.

`scripts/probe_harness_preparation_limits.py` runs serial fresh trusted children
with private repository-derived cwd/HOME/TMP, no parent environment inheritance,
16 KiB combined pipe bounds and a five-second deadline per child. No guest,
provider, key, submodule implementation or foreign Git write is involved.
Installed Python/OS libraries and public SDK header are necessary read-only
external inputs; all evidence and fixtures remain on this repository volume.

The paired controls ask for a fixed 128 MiB byte allocation and touch every
16 KiB native page, and for 3.2 seconds of process CPU. The limited variants
request 48 MiB address-space soft/hard limits and one-second CPU soft/hard
limits. On this actual local Darwin host:

| Observation | Actual final result |
| --- | --- |
| Unlimited memory positive | 134,217,728 bytes allocated, 8,192 pages touched |
| Python 48 MiB address-space setup | ValueError; limit stays unlimited, allocation is not attempted |
| Public native C ABI same memory setup | return -1, errno 22 (EINVAL); observed limit unchanged |
| CPU positive | 3.2 process seconds complete, child exits 0 |
| Python CPU declaration | getrlimit reads [1, 1], yet 3.2 process seconds complete, child exits 0 |
| Public native C ABI CPU declaration | return 0/errno 0, getrlimit [1, 1], 3.2 process seconds complete, child exits 0 |

The CPU worker's independent rusage total exceeds 3.2 seconds (3.237 in the
final Python positive/native C samples; 3.236 in the Python limited sample,
including startup). SIGXCPU
handler is default and unblocked, and no SIGXCPU is pending after completion.
A first shorter 1.4-second test also completed; increasing to 3.2 falsifies a
short-test-only explanation. The final tests run natively outside the tool
sandbox too; the result is not classified from a sandbox-only refusal.

This establishes that these tested declarations cannot qualify binding limits
for this worker/profile. It does not establish that every Darwin limit/value
or enforcement API is ineffective, nor assert a kernel defect or universal
OS timing guarantee. The rejected memory setup is not an allocation-denial
success. An accepted CPU setting is not a measured one-second ceiling.
`ru_maxrss_raw` is retained without reinterpreting its platform-specific units
as a production peak-memory or cost number.

## Independent binding check and strict judge

The installed public SDK `sys/resource.h` declares uint64 rlim_t, the two-field
rlimit structure, RLIMIT_CPU 0, RLIMIT_AS 5 and its RSS alias. Native workers use
those public C ABI signatures through ctypes with explicit widths/errno; no
private POSIX flags or upstream implementation/build reconstruction is used.
The [Apple public manual](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/getrlimit.2.html)
is archived API context, not contemporary enforcement evidence. The local
header plus actual independent native outcomes are the evidence here.

The [Python resource contract](https://docs.python.org/3/library/resource.html)
supplies setter/query and process-usage APIs. Both bindings reproduce the
counterexample, separating the result from a Python-only conversion assumption.
Actual signal state is observed, not guessed. No broad native resource
capability is inferred from the header or these samples.

The judge requires complete living positives and actual allocation refusal/CPU
termination negatives, exact typed limits, bounded elapsed values, direct child
reaping and no VM/provider/launch promotion. It rejects declared-but-completed
CPU overruns, setup errors, missing admission, forged qualified summaries,
booleans masquerading as numbers, malformed structures and incomplete page
coverage. It therefore returns false on the actual final report; CLI exit 1 is
the expected honest refusal, not a passing resource qualification.

The first diagnostic assumed an admission file existed and raised on startup
failure, losing that worker's classification. Correct it to retain missing
admission as unknown and capture bounded private stderr for these known
synthetic workers only. That first underlying startup failure was not reproduced
by the paired direct replay; it remains unclassified, rather than called a
resource-enforcement result. Subsequent startup uncertainty stays a refusal,
with reproducible diagnostic ownership; raw stderr never becomes guest/provider
output. No such capture is added to credentialed inference.

## Reproduction, controls and owned repair

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_preparation_limits.py
```

Actual final receipt: `target/peer_harness_preparation_limits_native_final.json`,
with private producer receipt and six per-case admission/completion records.
Every direct child is consumed/reaped, no background result remains. All six
actual child exits are 0, while the overall judge/CLI correctly refuses the
premise; the successful CPU completion is exactly the negative result. Earlier
native/sandbox samples and independent ABI receipts are retained under
`target/peer_harness_preparation_limits_*`.

Three judge/setup controls pass, zero fail/skip; they use synthetic qualification
fixtures and do not manufacture a successful native resource demonstration.
`target/peer_harness_preparation_limits_controls_first.log`. Book builds. No
Rust, adapter/node behavior, release/security gate or overall status changes.

The priority repair is owned by `.4.3.2.2.2.1.3.1.2`: actual parent CPU/footprint
supervision with positive/denied/cancelled/missing-metric controls and bounded
cleanup. Its capability must state strength, sampling precision and overshoot;
a polling monitor is not a hard OS ceiling. Any request requiring an unavailable
hard cap must refuse before worker/VM launch. A supported enforcement alternative
needs its own actual proof. Only after that do `.4.3.2.2.2.1.3.2` and `.1.3.3`
implement/qualify bounded streaming preparation and actual guest regression.
No native limit declaration silently enables the node or settles a resource
budget. This finding changes the proof obligation, never the director's scope.
