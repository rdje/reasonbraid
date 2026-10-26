---
answers:
  - How does the fixed fixture worker receive its private preparation configuration?
  - What happens on parent EOF, extra grant-like bytes, deadline or watcher failure?
  - Can this bootstrap dispatch a model or accept spending authority?
  - What does its CLI exit status prove and which Node-origin evidence remains pending?
---
# Fixed private fixture bootstrap

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.2.2.3.2; REASONBRAID-REPAIR-0809.

Clean efb0bbd2/6a6422 precedes selection. ac0502 recovers exact readiness,
anonymous channel shape and protected session lifetime. The fixed internal
script harness_fixture_worker.py accepts no CLI configuration/program selectors.
CLI requires isolated/no-site/ignored-environment/no-bytecode execution and an
unnamed connected Unix stream on stdin. Source imports derive from the script's
runtime directory, not work/peer/module paths. This is not a standard operator
command or a live worker route; actual Node launch remains sibling.3.

The private preparation protocol, separate from Rust channel8, accepts one
four-byte big-endian size plus1..4096B strict JSON within an absolute<=5s input
deadline. Exact fields: protocol1, kind prepare, scope_id/call_id bounded labels,
operator-relative profile/work, integer port1..65535, lifetime_ms1..30000. Unknown,
duplicate, wrong-typed, noncanonical path, oversized/partial/EOF/deadline input
refuses. A PrepareOffer is data; labels/configuration/socket possession provide
no authenticated Node/worker origin, guest-selected command or spending grant.

Shared prepare_channel checks/makes the exact anonymous connected stream
nonblocking/noninheritable for both sender and reader. ParentWatch starts before
session construction. EOF, any extra byte or watcher failure sets the same
cancellation Event used during protected runtime/input preparation. A ready
session announces once, then waits for parent loss or its bounded lifetime.
There is no dispatch call or grant parser. Extra bytes resembling a grant cancel
instead of starting work. All paths close the channel and join the watcher after
protected session cleanup. Uncertain cleanup retains original scopes as R0808.

Parent EOF/extra data can race the sender's final protected check after bytes
were written. If that check refuses with a recorded parent_closed/unexpected_input
cancellation, bootstrap retains that stopping label while leaving session cleanup
intact. It never re-announces or qualifies readiness/accounting from that label.
Other refusal still propagates. Exit0 means preparation lifecycle cleanup after
parent EOF, not a complete readiness frame, agent/model completion, measured
usage, known unused work or refund. Extra input/deadline/error refuses. Node must
consume actual original frames and child custody; exit status alone is no proof.

First f14bc8 exit=1/full,5pass/2fail,1.420s: EOF/extra data race returned readiness
refusal instead of lifecycle labels. Targeted trace86aa67 exit=1/full confirms
cancel_set True, lease_closed False, provider_call_used False. Handle only those
recorded stopping labels, preserving no dispatch/retry. f12729 exit=0/full,
7tests/0fail,1.379s. Then fail-closed watcher-error handling/control added; final
30903b exit=0/full: python3 -B scripts/project_env.py python3 -B -m unittest
 discover -s scripts/tests -p test_harness_fixture_worker.py;8tests/0fail,1.322s.
No executable code changed after this final run.

Actual Unix/thread/protected-file controls with synthetic runtimes verify
readiness then EOF, grant-like extra bytes, lifetime expiry, blocked setup
cancellation, joined watcher/error, strict malformed/selector/duplicate/path/
field/type/extent/partial/deadline refusal and no provider dispatch. Two actual
fixed CLI processes refuse pipe stdin or missing isolation before preparation,
with empty stdout/coarse stderr/no private value or traceback. All return/reap;
no valid configured worker-process/Node source/descriptor origin, actual runtime
qualification, provider/VM/server/PG/full CI or fresh Rustdoc is established.

Sibling.3 owns actual fixed Node launch/source/runtime/original descriptor/child
custody. Fresh grant/producer admission.3.3.3, terminal/local settlement.2.4 and
native3.3.4/full CI38.3 remain before activation. Book/live/tree/INDEX aligned;
README objective/layout/standard commands, SDK/versions/schema/macros unchanged.
No generic lesson promoted, remote/private protocol not advertised as authority.
