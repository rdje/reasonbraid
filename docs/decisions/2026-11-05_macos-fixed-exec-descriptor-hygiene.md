---
answers:
  - How do fixed macOS children avoid unrelated parent file descriptors?
  - Does fixed exec hygiene weaken Python startup descriptor checks?
  - Which native inheritance observations require requalification?
---
# macOS fixed exec descriptor hygiene

Owner: PEER-COLLAB.4.4.13.4.2.2.2.2.1.2; REASONBRAID-REPAIR-1216.

R1215 captures a read-only OS trust-settings file, opened without close-on-exec,
in fixed children during the real concurrent workspace target. The unchanged
Python fixed-stdio predicate refuses it; Node then receives startup EOF. The
opening stack is not captured. Native-root TLS is present in the workspace
feature union, but that fact alone does not attribute the opener.

The shared fixed host/source/raw-helper spawn now prevents ambient inheritance
on macOS. Before spawn, it reads descriptor names from `/dev/fd` to bound existing
slots even after a lowered soft limit. In the forked child, after standard stdio
setup, it marks descriptors at or above 3 close-on-exec. It neither closes them
itself nor changes the parent's flags, file contents or ownership. Stdio 0/1/2
and Rust's already-close-on-exec spawn-error channel remain usable. Builder
custody on error and the original Child/direct-wait ownership are unchanged.

The child bound is the maximum of the parent's observed descriptor bound and
the child's current `_SC_OPEN_MAX`. Invalid, unavailable or greater-than-1048576
bounds refuse exec. The measured host limit is 4096. The post-fork callback uses
integer operations, raw `sysconf`/`fcntl`, and allocation-free OS errors: no
directory iteration, locks, allocation, Python or destructor work. Empty slots
are ignored only on EBADF; EINTR retries and other errors propagate.

The public [Rust CommandExt contract](https://doc.rust-lang.org/std/os/unix/process/trait.CommandExt.html#tymethod.pre_exec)
requires async-signal-safe operations after fork. Apple's
[signal manual](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/sigaction.2.html)
lists `fcntl` and `sysconf`; its
[fcntl manual](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/fcntl.2.html)
defines descriptor flags and close on successful exec. Actual selected native
controls, rather than documentation alone, own launch and error-path evidence.

This adds a launch proof obligation to the accepted original data-control pipe
plan. It adds no role, remapping, receive-time sweep or numeric close authority.
Original startup-rights adoption, data-only pipes, source clocks and fixed Python
inventory remain unchanged. Linux keeps its existing launch path; this is no
Linux qualification or TLS-policy change.

The old R0899/R0906 inherited-canary observations are historical evidence for the
earlier launcher. R1217 under sibling `.1.3` passes original broker/source
exclusion, three managed preparations and two cancellation arms, unchanged parent
canaries, and the positive original Node/VM/source/TLS exchange. The selected
native checks retain original custody, direct waits and full outer charges.
Direct Python stdio-only/actual inherited-file controls also pass acceptance and
refusal. These selected synthetic observations do not qualify the remaining
native corpus or other hosts. Raw fixed entrypoints still refuse an actually
inherited unexpected handle. The scoped source-premise
map remains a static review alarm, never a new native profile receipt or permit.
Full clean checkpoint, remote Linux outcomes and trusted adapter opt-in retain
their separate owners. Actual RED/GREEN and focused results live in the task leaf.
