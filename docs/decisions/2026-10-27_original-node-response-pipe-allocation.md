---
answers:
  - When does the original Node allocate and retain its response pipe?
  - Which actual response-pipe roles and flags are checked before startup?
  - Does pipe allocation enable broker receipt, VM work or prove inheritance safety?
---
# Original Node response-pipe allocation

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.2.1; REASONBRAID-REPAIR-0883.
Current scope: R0886 later wires original paired ends into matching fixed
roles, and R0939 qualifies actual original Node/source/VM pipe binding and
teardown on the selected native profile. The allocation-only statements and
checks below record R0883's landing stage; allocation itself grants no work or
inheritance guarantee. Broader/full/operator limits remain separate.

Parent4fe2baf5/R0882 disqualifies socket reply reads on the selected runtime.
Original pipe work is split before code: allocation/check/custody here; exact
fixed-role/Command transfer next, coordinated with actual Python binding. No
stdio role changes or unusable reader/publisher switch occurs in this slice.

GuestSourceBridge::create now allocates one std::io::pipe alongside its original
Node-created source socket pair. HostGuestWorker::start stores the whole actual
bridge before fresh startup admission and child spawn. Private GuestReplyPipe
owns the actual typed reader and writer, no Clone/serde/FD-based or caller
constructor. Nothing returns a raw endpoint or changes existing source sockets.
Both pipe ends remain with that original bridge, including pending startup,
startup failure and original owner cleanup. Existing stop_and_wait drops the
bridge only after direct-child cleanup succeeds and original loans end; no new
root/control/child or detached cleanup owner is invented.

Allocation sets NONBLOCK using existing pinned rustix fs fcntl API, then checks
both actual ends: CLOEXEC, NONBLOCK, read-only/writer-only access role and FIFO
file type. GuestSourceBridge::check includes these held pipe checks with existing
source socket flags. A closed peer is not an origin/liveness proxy; these checks
inspect original owned objects. An allocation/flag-check error drops partial
local resources through their owned types and refuses before child startup.
No maximum, time, allowance, readiness or source creator is inferred from data.

Published API consulted: std::io::pipe is stable since1.87, below project toolchain
1.98.0; the selected compiler/type check confirms the actual API. Documentation:
https://doc.rust-lang.org/std/io/fn.pipe.html.
The existing rustix1.1.4 fcntl_setfl fs API supports this status setting:
https://docs.rs/rustix/1.1.4/rustix/fs/fn.fcntl_setfl.html.
Do not use rustix pipe_with on Apple; its published availability explicitly
excludes Apple (https://docs.rs/rustix/1.1.4/rustix/pipe/fn.pipe_with.html).
No dependency/Cargo/submodule changes or implementation inspection were needed.

This is allocation/custody only. Pipe ends are not yet transferred into stdio2,
read by a broker or used by a source publisher. Existing fixed entrypoints and
candidate socket publisher remain unchanged; running broker still prepares only.
Actual transfer/failed Command retention and coordinated Python pipe roles are
next. Native4.4 keeps unexpected-rights/inheritance, clock-origin and current
profile gates before opt-in. CLOEXEC checked after creation is not an atomic
creation or actual concurrent-spawn inheritance qualification. No VM work,
provider grant, usage, known-unused proof, root settlement or refund follows.

Focused cargo fmt --all144529/ea5367 exit=0. Command through project_env:
cargo test -p reasonbraid-node --lib guest_source_bridge_ -- --nocapture,
d22839/f828d1 exit=0/full:2pass75filtered0.00s/25.95s compile. Raw/native:
target/guest_reply_pipe_2026-10-27/allocation-1. Actual source-socket once moves,
local held checks and EOF still pass. Actual pipe roles/FIFO/flags pass; clearing
NONBLOCK or CLOEXEC and swapping expected access roles refuse, restoring original
flags restores checks. Empty nonblocking read gives WouldBlock, actual bounded
write/read preserves bytes and dropping actual writer yields EOF. These are
transport/owned-FD controls, not manufactured Node readiness or a child/VM test.
No key/runtime/provider/VM child, no native lifecycle/inheritance promotion.

Scoped original allocation/flags/custody facts promoted; no extra general policy.
Canonical+INDEX/book/core live docs/tree/frontier/index/pointer synchronized.
README objective/layout/commands, public product wire/SDK/schema/macros unchanged.
Full CI/fresh API38.3 and remote38.4 stay later, no broad manual unchanged suite.

Required live-status rotation: runway preflight b23eab exit=1 measured671B
headroom below852B p90. Public rotate_changelog.py --ledger live-status --apply
87f7e3/da9b82 exit=0:51st rotation retires11 records, keeps53,46126B with8874B
headroom against8520B derived target. Core qualification table and Git retrieval
remain intact; thresholds unchanged. Docs-only rotation, no Rust input changed
and no manual code check repeated.
