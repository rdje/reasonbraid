---
answers:
  - How does Node launch the fixed fixture worker with its original private endpoint?
  - Who owns the direct child after preparation or readiness fails?
  - Does EOF reaping prove unused work, a refund or descendant cleanup?
---
# Fixed Node fixture process custody

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.2.2.3.3.2.2; REASONBRAID-REPAIR-0812.

Clean d35a7c6d/8d9141 precedes ownership and implementation. PreparedHostFixture
now consumes into HostFixtureWorker, retaining original control/config/source/
private work, held installed interpreter and exact direct Child. Only literal
python3 from absolute trusted operator PATH entries can be selected. The installed
binary is held read-only with owner/mode/ACL/regular/executable/size/stamp checks;
its installed libraries and trusted OS/toolchain administrators remain necessary
read-only external inputs. No other repository is written or inspected internally.

Launch checks original source/config and an absolute startup deadline <=5s, then
uses fixed -I -B -S, fixed scripts/harness_fixture_worker.py and original endpoint
as stdin. It clears the environment, sets absolute filtered PATH/LANG and private
work as HOME/TMPDIR/cwd, discards stdout/stderr and creates its own process group.
The original prepare offer is sent once. receive_ready reads only that owned
channel under the original deadline, rechecking source/work/interpreter before
and after; failure closes the controller. Readiness remains data, not a grant.

HostFixtureProcessError returns the exact owner, including any started child.
finish and Drop close control to request EOF and wait/reap the original direct
child; only interrupted waits retry. Unrecoverable wait loss prevents another
wait or PID operation. There are no PID/group signals or hidden reaper jobs.
A blocking owner must stay on a blocking turn thread. Cleanup can outlive a
deadline; errors are not cleanup certificates. StoppedHostFixture preserves the
original hold, readiness and direct status without inferring descendant cleanup,
unused work, measured usage, model completion, spending permission or a refund.
No grant/dispatch, journal/event/fact/local-budget mutation is added.

2aece5 exit=0/full: cargo test -p reasonbraid-node --test worker_delivery
bound_host_fixture_process --locked; 1pass/0fail/1ignored/16filtered,
32.31s compile/0.21s test, zero warnings. No code changed afterward. Native
process/check/result remain in target/host_fixture_process_2026-10-26/run-2.
The ordinary control starts the actual fixed child, verifies missing-profile
refusal and reaping with original held custody/no new facts/events/refund, then
checks prestart expired-deadline refusal with exact not-started custody retained.

The explicit configured readiness control was attempted first: 8c1c68 exit101,
1pass/1fail/16filtered; UnexpectedEof and a test-name warning. Public query
dd3597 and constructor tracing d65e2a identify current macOS27.0.1 versus the
monitored profile's exact27.0 guard, before key acquisition or dispatch. This is
an unqualified host, not successful configured readiness. Test-only naming and
conditional-import corrections precede the ordinary final check. The positive
stays explicitly ignored pending PEER-COLLAB.4.3.2.2.2.3.3.4.1; see
2026-10-26_monitored-host-patch-qualification-gap.md. No provider POST/TLS/model/VM/central/PG/full CI/fresh Rustdoc runs.

Actual configured origin and other native faults remain 3.3.4/38.3 before
activation. Fresh Node-bound grant/producer coupling remains .2.3.3.3; terminal/
local settlement follows. Book/live/tree/INDEX align; macro statuses, README
objective/layout/commands and Rust8/Python7/SDK1/server8/7/journal10 unchanged.

Pages9e8de4/book583ca8 exit=0; labelled cached API155915 exit=0 follows
book. No fresh API graph or Rustdoc qualification is claimed.
