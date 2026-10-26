---
answers:
  - How does a worker prepare exact protected fixture inputs without dispatching a provider?
  - Which profile, attempt directory, filenames, request and runtime can a worker session use?
  - How are key, stdin, request and work scopes retained through pending child cleanup?
  - Does a protected worker session grant Node authority or activate a live route?
---
# Protected fixture worker session

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.2.2.3.1; REASONBRAID-REPAIR-0808.

Clean ed228fea/d98612 precedes selection. Source6429f0/f0e5d1 recovers protected
profile/attempt storage, canonical request, original credential/stdin and actual
monitored pending-child handoff. Worker construction needs one resource owner
before a fixed bootstrap can safely announce readiness or handle parent EOF.

FixtureWorkerSession reads operator-relative profile/work configuration. Endpoint
must be the fixed synthetic fixture and existing private work must be below the
original profile's attempts directory. Fixed request.json and certificate.pem
are read and held without writing files. The request must already match its
ValidatedRequest canonical bytes; CA must have the fixture PEM prefix. Existing
profile/file/directory identity, locality, private permissions and key reflection
rules remain. No guest-selected endpoint/model/program/source or process receipt
can replace these inputs. Relative paths remain host configuration, not a grant.

The session holds current Python compatibility and fixed provider runtime, then
the original key lease, anonymous credential stdin and one PreparedFixtureCall.
Optional provider-runtime deadline/cancel arguments now follow the session's
finite guard; omitted arguments preserve the existing six-second query default
and original limits/version/backend. Python and provider initialization execute
only their fixed public queries. Session construction never calls a provider.

The existing pending cleanup owner gains finish_before_unwind, sharing R0806's
same retention loop with diagnostics. On monitored pending cleanup during
construction or context exit, session resources remain open while the original
child is consumed. Its receipt dictionary is not interpreted as proof. Only
cleanup retries, never a query/provider request. Success closes all owned scopes;
uncertain transport/preparation still refuses. Reaped group uncertainty never
signals again. Unresolved cleanup can outlive the work deadline and keeps the
operation owned. Callers must use the context and retain exclusive child custody.
No unused/refund/known usage or agent completion is inferred.

First focused run5eae41 stalled after three controls: the transport test's reaper
mock ended before outer session cleanup. OS identity19e0ac identifies only the
owned test interpreter88808/parent94696. Independent context probe9967b4 exit=0
confirms outer cleanup sees the real reaper restored. An earlier probe import
failed (436880); it supplies no successful diagnostic evidence. The exact owned
synthetic test interpreter was terminated, original session796b0d exit=143
consumed. All fixture runtimes/children were synthetic, so no real child bypass
or process-group signal occurred. Failed fixture artifacts remain retained.
Keep mocks through the outer context exit; no production retention change.

Final a3ba2b exit=0/full: python3 -B scripts/project_env.py python3 -B -m unittest
 discover -s scripts/tests -p test_harness_worker_session.py;6tests/0fail,0.130s.
Actual protected files verify original call/lease/request/stdin and final FD
closure, outside-attempt/wrong-endpoint/malformed/missing inputs, reflected key,
cancellation, and pending runtime/transport cleanup while original work/key/body/
CA remain held until the synthetic child is consumed. No new files/dispatch on
reflection refusal. Runtime/child evidence is synthetic; no actual public query,
provider/VM/worker launch, central server/PG/full suite/fresh Rustdoc is qualified.
Only blank-line formatting followed this focused result; executable code stable.

Fixed private bootstrap/readiness/parent EOF remains sibling.2, actual Node
launcher/source/original descriptor/child origin sibling.3, fresh real dispatch
admission/caps/cancellation/grants.3.3.3, terminal/local settlement.2.4 and native
3.3.4/full CI38.3 before activation. Protected preparation confers no Node grant.
Book/live/tree/INDEX aligned; README objective/layout/commands, SDK/versions/
schema/macros unchanged. No generic lesson promoted.
