---
answers:
  - How do public diagnostics keep work alive when cleanup remains pending?
  - Are commands or successful query qualification retried after cleanup uncertainty?
  - Can interruption leave an unreaped child outside its work scope?
  - Is the R0805 diagnostic-caller adoption still pending?
---
# Public diagnostics retain cleanup custody

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.2.2.4; REASONBRAID-REPAIR-0806.
Supersedes the caller-adoption status in the R0805 helper record. P1 helper and
caller implementation repair complete; actual native fault qualification stays
3.3.4/38.3 before live activation. No production orphan was observed.

Baseline d8da42 exit=1/full: actual Executable.query propagates the pending
exception before cleanup is consumed,0pass/1error,0.003s. Fault injection uses a
synthetic child with real anonymous pipes and no actual process. Source ec7054
recovers the seven direct probe work scopes plus the executable query interface.

New diagnostic_command delegates original arguments/work/deadline/cancellation/
output cap exactly once to bounded_command. Normal success is unchanged. If
cleanup remains pending, it keeps the original work/child/pipes in that call,
finishes only cleanup, and absorbs interruption while still unreaped. Cleanup
pauses cannot unwind the live caller work scope. Once late cleanup succeeds,
the original diagnostic still refuses; no uncertain result becomes qualified.
Reaped group uncertainty propagates refusal with no further PID signal.

This synchronous ownership guard can outlive the public command deadline. That
deadline stops command work; it cannot justify abandoning cleanup or a hard
realtime promise. If the OS cannot resolve cleanup, the diagnostic remains
running and owned until that blocker is resolved. Responsive future workers may
use the raw bounded API and retain its explicit pending owner themselves.

All seven direct probes now import diagnostic_command under their existing
bounded_command name; Executable.query calls it too. AST scope6069f5 exit=0
finds7 probe imports,1 query delegation,zero direct raw probe imports. It covers
apk_to_newc, codex_to_newc, initramfs_contract, iso_stream, newc_stream,
preparation_limits and tar_to_newc. No public probe command/receipt format changes.

Final ef5cb3 exit=0/full: python3 -B scripts/project_env.py python3 -B -m unittest
 discover -s scripts/tests -p test_harness_diagnostic_cleanup.py;4tests/0fail,
0.004s. Actual query exercises original child/work/open pipes through late
cleanup then refusal; other controls preserve exact successful tuple/bounds,
repeated unreaped failure and wait interruption, no command retry, reaped group
uncertainty/no second signal, pipe closure and valid live work after cleanup.
Children are synthetic and pipes real. Actual uncertain native-child, VM,
provider or full suite/central/PG qualification is not implied. Normal affected
SCRIPT-CONTROLS still run during commit.

Book/live/tree/INDEX retain the contract and later native owner. Held Python
runtime/fixed worker/source/descriptor origin/fresh Node grant and producer
coupling remain next, gated before live admission. README objective/layout/
commands, versions/schema/macros unchanged; no generic lesson promoted.
