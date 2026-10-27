---
answers:
  - How does the original guest parent consume an execution grant before a call notice?
  - Does parsing execute_guest grant VM or provider authority?
  - How are duplicate grants and early call transitions refused?
---
# Original parent execution grant slot

Implementation update: R0893 in `docs/tasks/PEER-COLLAB.md` composes this slot
with fixed source-main startup, arming before readiness and consuming the same
original Inputs before VM/broker work. Positive original Node/VM qualification
remains under native4.4; the controls below do not acquire a broader claim.

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.4.1; REASONBRAID-REPAIR-0877.
Parent 2d7aeef8. The execution/reply activity is split before code: parent
receipt, fresh original Node publication, protected response, actual VM/broker
join, then bounded outer host observations. No preparation CLI opts into VM work.

GuestNoticeParent remains the sole reader. arm_execution(inputs) requires the
actual GuestBrokerInputs, its original cancellation Event bound method, exact
borrowed control object and absolute cut, checked protected preparation and an
unarmed live parent. No copied labels or replacement channel/deadline can arm it.
The owner calls this before publishing readiness in the later coordinator.

One bounded length-prefixed frame must contain exactly protocol=2,
kind=execute_guest and the original scope_id. Strict JSON rejects duplicate keys,
unknown fields, booleans/floats in protocol, invalid identifiers and non-byte or
oversized input. The parser returns only scope data; parsing has no origin or
fresh admission authority. Commands, ports, new lifetimes, allowance and usage
are not fields. Fresh Node publication is the next leaf, not inferred here.

After actual receipt execution_available wakes the owner. take_execution(inputs)
rechecks the exact original binding and live protected preparation and consumes
once, returning no transferable permit. Only then may the same original Inputs'
Call arm its notice slot. The same reader, root cut and Event remain; there is no
new deadline, reset, new process or resource close. The existing notice-only
library flow is unchanged and supplies no execution permission. The fixed broker
still uses its preparation-only loop and never arms or consumes this new slot.

Malformed/foreign frames, duplicate grants, early consumption, duplicate arm or
take, and attempting a call before consumption cancel conservatively. EOF and
partial frames remain bounded by the original root and five-second frame cut.
Original Call/input FDs remain held through explicit owner cleanup. Notice
refused/unknown still cancels and is taken once, not a usage or cleanup fact.

Focused command through project_env: python3 -B -m unittest discover -s
scripts/tests -p test_harness_guest_notice_parent.py -v,1837b5/db6090 exit=0/full:
12 tests in5.833s. Raw output/native result:
target/guest_execution_grant_2026-10-27/parent-1. Five new controls plus seven
existing controls exercise actual anonymous sockets, protected input files,
FIFOs and joined original readers. Positive execution→notice preserves reader,
Event, absolute cut, exact Inputs and live FDs. Negative controls preserve
resources without Call publication, reset or synthetic permission. The peer is
synthetic; runtime qualification helpers are simulated. No actual Node fresh
grant, provider, key read, VM or native lifecycle qualification follows.

Native4.4 still owns actual startup/process trees/issuer and the P1 cross-process
clock-origin qualification before trusted opt-in. Full CI/fresh API38.3 and
remote38.4 remain later. Scope contract promoted here; no general lesson.
Core live docs, tree/frontier/index and book are synchronized. README objective,
layout and standard commands, public product wire/SDK/schema/macros are unchanged.
