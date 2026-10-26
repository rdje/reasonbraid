---
answers:
  - How does the fixed worker accept exactly one preparation-matching dispatch frame?
  - Who reads parent EOF while a protected provider invocation is running?
  - Do a dispatch dictionary or worker exit prove Node authority or measured usage?
  - What happens to protected inputs if a dispatched child still needs cleanup?
---
# Single private worker dispatch frame

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.3.1; REASONBRAID-REPAIR-0814.

Clean9bb926de/e0b2de precedes selection and ownership5bf524. Original prepared
call, source/session/parent reader and Node marker contracts read27d10f/e39780/
c2e899/2f05ff; roadmap14/17.4 and book bounds retained. A second consuming reader
would race EOF detection, so one owned watcher remains the sole socket reader.

harness_worker_parent.ParentWatch starts before protected session preparation.
Input observed before arming refuses. The main thread arms one absolute<=5s
wait within the original lifetime before announcing readiness, avoiding a race
with an immediate Node reply. The watcher reads at most a four-byte prefix plus
4096B and one overflow sentinel. Zero/oversized length, trailing/second data,
EOF or socket error cancels the same lease Event, including during provider I/O.
A partial frame never grants; lifetime/grant deadlines cancel without renewal.
After publishing one immutable frame it keeps watching; no second frame is read
as a new command. Main thread alone validates and invokes the original call.

validate_dispatch accepts exactly protocol1/kind dispatch, original scope/call
and positive strict-integer request_bytes/output_tokens/response_bytes matching
all three protected PreparedFixtureCall extents. Unknown/duplicate fields,
foreign identity/caps, booleans and opaque program/key/model/endpoint/authority
selectors refuse. The session and original unused protected call are rechecked
immediately before that same instance consumes itself and calls the existing
fixed transport once. No caller-selected body, result, process or replacement
lease/runtime can be supplied. This assumes trusted host Python/source admins.

Frame dictionaries alone confer no Node authority. Original fixed launch/channel
plus future fresh Node marker/grant writer sibling.2 remain required. Node has no
grant-writing API yet, and no live route is enabled. Worker labels/CLI exit0
(after parent EOF or provider helper return) are lifecycle data, not a Node
completion receipt, measured usage, known unused work or refund. Private provider
body/key/response never enters stdout or labels. The response object remains
inside the existing protected transport; Node result/accounting integration is
separate. Parent cancellation is sampled/cooperative, not a hard OS guarantee.

All exits retain the enclosing FixtureWorkerSession through pending original
child cleanup before closing source/key/work. The watcher is joined only after
session cleanup, then the channel closes; no daemon/reaper job is introduced.
No automatic retry follows grant refusal, transport failure or cleanup uncertainty.

734426 exit=0/full: python3 -B scripts/project_env.py python3 -B -m unittest
discover -s scripts/tests -p test_harness_fixture_worker.py;14tests/0fail,2.835s.
The back-to-back-frame assertion was then tightened for stream timing; final
focused rerun4f9912 exit=0/full14tests/0fail,2.895s. No code changed afterward.
Actual protected files/Unix sockets/threads, synthetic
runtime/transport/child verify one exact original call and closed inputs; foreign/
cap/type/selector/duplicate/malformed/partial/zero/oversized refusals and at most one invocation for
back-to-back frames;
parent EOF/second frame during blocked invocation cancels the original held lease;
absolute grant deadline/single arm; pending cleanup consumes the exact synthetic
child with all scopes still open; readiness/parent cancellation/lifetime and
joined reader controls. Two actual CLI refusal processes remain consumed.
No actual model/TLS POST/provider/VM/server/PG/full CI/fresh Rustdoc run. Real
Node fresh marker/writer.2 and final-source native3.3.4/38.3 precede activation.

Book/live/tree/INDEX align; README objective/layout/standard commands, macro
statuses and Rust8/Python7/SDK1/server8/7/journal10 unchanged. No generic lesson
promoted; this is the fixed fixture worker protocol, not a new SDK command.

A stream may split adjacent frames: the first invocation can begin before extra
input is observed. The invariant is at most one protected invocation with
cooperative cancellation, never a claim of atomic packet-boundary refusal.

Pages e26316/book41f00a/cached API7198ec exit=0, sequential; no fresh Rustdoc.

Follow-up R0815 implements the separate fresh Node marker/grant writer; see
2026-10-26_fresh-node-marker-before-private-grant.md. Its selected native checks
qualify marker/write custody, with actual completion/terminal still pending.

Follow-up R0816 publishes sanitized original completion counts after protected
session cleanup; see 2026-10-26_protected-completion-after-session-cleanup.md.
Original Node decoder/durable settlement remains separately owned.
