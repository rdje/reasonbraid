---
answers:
  - How is the fixture worker's installed Python interpreter held and checked?
  - Which isolation flags and minimum Python version are required?
  - Does interpreter compatibility qualify the fixed worker launcher or Node authority?
  - Can a guest choose another interpreter, command or public query receipt?
---
# Held isolated worker interpreter

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.2.2.2; REASONBRAID-REPAIR-0807.

Clean d20310ea/665ef2 precedes activation. eb48c3/e8ae32 recover held installed
public executable checks, cleanup-retaining query contract and the project's
Python3.11+ minimum. Installed interpreter/libraries are necessary read-only
external OS/toolchain inputs. Their administrators remain trusted. Nothing
inspects installation source/build or writes into another repository/prefix.

Executable's worker-python role resolves only current sys.executable; no guest
path/PATH interpreter/command/receipt argument is accepted. Existing held/named
metadata, owner/non-writable/executable/regular/size/ACL checks apply unchanged.
WorkerPythonRuntime holds this executable and invokes exactly -I -B -S -c with
one fixed public version/flag query from the caller's private local cwd/HOME/TMP.
It consumes the existing bounded diagnostic_command lifecycle, including pending
cleanup ownership. No worker, module workload, provider or VM starts.

A finite <=5s query admission and cancellation are checked before/after I/O.
Strict <=1024B JSON must contain exactly CPython, three whole nonnegative version
parts within65535, major3/minor>=11 and true isolated/no-site/ignore-environment/
no-bytecode flags. Duplicate/extra/nonfinite/malformed/old/foreign/wrong-typed
results refuse. The held executable is checked again after querying and whenever
check/path/receipt is used. Close releases it and future checks refuse. A later
metadata check is not renewed admission or permission to spend.

The receipt records the observed version, one public query, zero worker/provider
starts and false launch/authorization flags. It is descriptive data, never an
interchangeable authority receipt. Compatibility does not establish fixed script/
module/library/worker provenance, Node origin, isolation of an agent workload or
actual private endpoint inheritance. Those remain fixed launcher.3 and fresh
Node/producer coupling.3.3.3, then cleanup/terminal/native gates before activation.

210fd5 exit=0/full: python3 -B scripts/project_env.py python3 -B -m unittest
 discover -s scripts/tests -p test_harness_worker_runtime.py;4tests/0fail,0.034s.
One actual installed interpreter query validates exact argv/clean local work,
version equality with the running interpreter, no generated home files and one
reaped child/closed pipes. Synthetic controls refuse malformed/duplicate/extra/
old/foreign/flag/version metadata, preexpired/cancelled/far/nonfinite admission,
and cancellation/runtime mutation during query, with close and no retry. No
whole worker, provider/VM/server/PG/full suite/strict lint/fresh Rustdoc run.
Only explanatory comments were edited after the focused check; executable code
is unchanged. Normal affected SCRIPT-CONTROLS remain enabled at commit.

Book/live/tree/INDEX synchronized. README objective/layout/commands, current
Rust8/Python7/SDK1/server8/7/journal10/macros unchanged. No generic lesson promoted.
