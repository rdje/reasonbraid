---
answers:
  - How does fixed source-broker startup hold its dedicated stdio bridge safely?
  - When is the source bridge marked noninheritable relative to watcher and runtime startup?
  - Does the new Python source entrypoint enable Node call or provider execution?
---
# Fixed source-bridge broker bootstrap

Implementation update: R0893 (`docs/tasks/PEER-COLLAB.md`) wires the source main
to its original matching execution slot and retained VM/broker coordinator.
The historical preparation-only controls below retain their stated scope.
The source main now requires the explicit grant, keeps the same stdio0/1/2
roles and emits no diagnostics to read-only2. Standalone broker/protocol1 guest
preparation and the separate native4.4 qualification gate remain unchanged.

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.2.1; REASONBRAID-REPAIR-0861.
Context: cleanb4b3eede/R0860 completes bounded capsule library/source comparison.
Bridge parent split before code: Python fixed bootstrap1; original Node-created
pair/explicit source family/retention2; original once producer-end handoff under
turn/call loans3. No producer entrypoint/call/VM/provider route enabled here.

New fixed harness_guest_source_broker_worker.py accepts no arguments, requires
-I -B -S/ignore-environment/no-bytecode, wraps only stdin0 control and stdout1
source publication bridge, never duplicates either or accepts an FD selector.
stdout's existing FileIO remains the physical owner. Main always detaches its
borrowed source socket wrapper, including error paths, and closes control using
the original socket object. Only fixed value-free diagnostics go to stderr.
A wrong stdout pipe/socket or control alias refuses before input preparation.

Shared run_preparation has an explicit optional source_bridge argument for this
fixed flow; the existing main supplies none. Capture the earliest started time
before bridge validation or first read. prepare_bridge requires the main Python
thread/no other live Python threads, distinct actual control/bridge kernel
identities, and the existing connected anonymous Unix stream privacy check.
Mark source bridge noninheritable/nonblocking before ParentWatch or inputs can
start queries/children. Shape/possession authenticate no Node/peer; that comes
from the later original fixed launcher. No claim against arbitrary native/in-
process host code or universal OS inheritance behavior follows from this guard.

The borrowed bridge stays outer to protected GuestBrokerInputs construction and
exception-aware cleanup. Only after input cleanup and sole watcher join/control
close does the flow shut down the bridge; caller retains physical descriptor.
The fixed main then detaches its wrapper. Preparation still accepts protocol2
prepare/readiness only, with original first-read/lifetime cuts, EOF/expiry/extra
input cancellation, no execution grant, call exchange/export, key or VM/provider.
Source bridge remains available in the preparation scope for later execution
wiring; this entrypoint alone creates neither Node endpoint nor source-origin,
cleanup, usage, dispatch or refund authority. Legacy protocol1 and existing
protocol2 fixed main behavior are unchanged.

Focused command through project_env: python3 -B -m unittest discover -s
 scripts/tests -p test_harness_guest_source_*.py.622652/97ec97 exit=0/full,
6tests1.078s. Raw/result target/guest_source_bridge_2026-10-27/python-1.
Actual bridge initially inheritable becomes noninheritable before protected
input construction, stays open/private before and after original input cleanup,
then peer sees EOF while caller physical bridge remains open. Actual parent
EOF/watcher is joined; small protected guest sources/runtime evidence synthetic.
Alias and actual duplicated-control aliases, wrong socket family and nonstartup
thread refuse; that helper thread is joined. Fixed clock control charges prelude/
first-read time once and refuses before watcher/inputs when expired.

Six actual CLI children cover required flags/wrong stdout pipe, bad flags, extra
argument, separate real stdio sockets plus missing protected provider, legacy
frame refusal and real same-socket stdin/stdout alias. Each is reaped, no source
bytes/rights emitted, no exit-time stdout120/error traceback, static diagnostic
where socket flow is reached. Missing provider prevents actual runtime query/VM.
An injected main flow binds actual same-FD socket wrappers (no duplicate) and
checks detach on success/refusal: original physical socket still carries test
bytes. That last control is lifecycle injection, not native Node origin proof.
No broad manual suite, repeated unchanged collection, native VM/provider or Node.

Book/canonical/INDEX/live/tree/pointer sync; README objective/layout/commands,
product wire/SDK/schema/macros unchanged. Scoped stdio/source-clock/cleanup facts
promoted, no general lesson. Node pair/source-mode2 and original producer-end
handoff3 remain pending; fresh hold/fixed producer/native4.4/full CI/fresh API38.3
and remote38.4 remain separate. Historical API cache is not fresh qualification.

Pages80ebf6/book43a542/cache899e5b exit0; post-build API indexd0de0a matches the
historical cache, not fresh API qualification. First normal hook9ac5c2/06763b
exit1: DEV_NOTES runway alone,358B <836B p90. Public dev-notes rotation
80fb14/bc52a6 exit0: forty-second,13 retired/87 kept,66,980B,9,020B headroom
>=8,360B target; Git retrieval retained. No threshold/code/feature-check change;
retry normal hooks with maintenance owned in this leaf.
