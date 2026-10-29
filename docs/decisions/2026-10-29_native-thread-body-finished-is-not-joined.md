---
answers:
  - Can JoinHandle::is_finished prove that native thread cleanup has ended?
  - Why must an asynchronous observer not automatically join a body-finished thread?
  - How does the fixture start component distinguish a hint from an actual join result?
---
# Native thread body completion is not a consumed join

Owner: PEER-COLLAB.4.3.2.2.2.5.4.2.2; REASONBRAID-REPAIR-0995.

R0995's in-flight observer checked `std::thread::JoinHandle::is_finished()` and
then called blocking join under a method documented as nonblocking. Review found
that this combined a body-finished hint with a stronger cleanup claim. This
version was not committed or exposed through a node route.

A bounded native probe on the pinned Rust1.98.0
(`88d9e12ae`,2026-08-18) installs a thread-local value whose destructor signals
entry and waits on an independently owned release channel. After observing that
actual destructor entry, the parent reads the native flag while retaining the
release sender. The probe prints:

```text
finished_while_tls_drop_blocked=true; actual_release_then_join=consumed
```

It releases the original barrier and consumes actual join before exiting0.
Compiler and native receipts are retained under
`target/guest_sdk_original_start_thread_2026-10-29/tls-join-1/`.
This establishes the local counterexample, not a cleanup latency or other-host
qualification. The owned unit control uses the same real TLS-destructor barrier
and is retained in `guest_adapter/execution.rs`.

The mechanism is sufficient to reject the old implication: the thread's main
body has returned while actual thread-local cleanup is still blocked. Calling
join at that point may wait. A readiness hint therefore cannot make a native
join nonblocking or serve as a cleanup/result receipt.

The corrected fixed start component exposes `body_finished()` as a diagnostic
only. `joined_result()` observes an already consumed native join and never
initiates one. Explicit `join()`/`into_result()` retain actual handle/result
custody and belong off an async reactor while execution may still be pending.
Canceling a polling observation retains the original execution owner. The
actual join, rather than the hint, precedes result transfer or any cleanup claim.

The narrow source search finds this native flag only in the new fixture capsule
within the node/adapter implementation paths reviewed here. No existing SDK
contract or adapter cancellation/settlement behavior is changed. Re-run the
barrier control when changing this observer, the native join wrapper or the
pinned compiler/host qualification. The task leaf owns final focused receipts;
this record does not substitute for Node/VM/provider lifecycle evidence.
