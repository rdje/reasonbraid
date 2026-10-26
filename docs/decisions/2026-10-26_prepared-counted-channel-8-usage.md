---
answers:
  - How can a future host report multiple provider calls without losing the count?
  - Does adding call accounting require a channel version or an extension key?
  - What do missing, invalid, zero or overrun call counts mean?
  - Are channel8 types already served or is SDK1 changed?
---
# Prepared counted channel8 usage

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.1; REASONBRAID-REPAIR-0784.

ADR036 defines accounting-affecting data as strict core, not an ignorable extension,
and requires a new version for an added field. SDK1 NormalizedUsage and current
channel7 usage lack calls; current outer-attempt charge fixes calls1. A future
multi-call host must retain independent known/unknown call facts through local
and central settlement rather than lose them in a legacy conversion. This slice
prepares separate WorkReportV8, WorkResultV8, WorkFailureV8 and WorkUsageV8.
The existing7/6 definitions and current server7/6, node7, SDK1 and schema
publications remain unchanged. No route, negotiation or provider launch activates.

WorkUsageV8 adds optional measured calls alongside input/output tokens and active
seconds. dimensions() uses the existing whole-count reader independently for
all four dimensions. Missing/null/non-whole calls stays None, to be charged at
the actual parent's hold; no one-call default is introduced. Known zero remains0
while time/tokens retain their own values. A known overrun, including u64::MAX,
is preserved instead of clamped. These are data facts, not receipt authentication
or authority to choose a reservation. No implicit conversion into legacy
WorkResult/WorkUsage is supplied because that would discard calls. Physical
command/attempt/reason identity and strict unknown-field refusal stay explicit.

Selected cargo test -p reasonbraid-core --lib work_v8 --locked returns0/77d810,
full output consumed:2pass/0fail/91filtered,57.14s compile/0.00s test. No Rust
source changed after launch. target/counted_usage_contract_2026-10-26/run-1
retains process/complete log/native receipt. Counted success/failure round trips,
old7/6 reader refusal of calls, forged authority fields, missing/null/negative/
float/string/bool/object calls, zero/ordinary/overrun/u64::MAX and independently
unknown token dimensions are covered. No server/PG/provider/VM/full suite/lint
or fresh Rustdoc run; native integrated conservation remains separately owned.

Next .3.3.3.1.2 wires server8/7 strict parsing and counted settlement for success
and failure, freezing7 publications and retaining each requested version's shape.
Remaining6 nodes must advance during the existing7 window before server8 rollout;
then the server precedes8 nodes. Local aggregate charge/reporting .1.3 must
separate conservative held charge from measured usage, with unknown left unknown.
Focused conservation .1.4 and actual issuer/producer .3.3.3.2 follow; broader
native3.3.4/38.3 qualification remains later before live admission. Historical
G8/current macro statuses are unchanged. No generic lesson promoted.

R0785 subsequently wires shared server decoding and typed count-preserving
settlement while the served7/6 gate remains unchanged. Its fast syntax/format
result and explicitly pending type/native controls are separate from the core
runtime evidence above. See
docs/decisions/2026-10-26_count-preserving-server-report-decoder.md.

R0786 subsequently implements8/7 and freezes exact7/publishes8. The focused
core publication check passes, while server type/runtime/HTTP/PG and operational
upgrade qualification remain pending. Current7 nodes and SDK1 stay compatible;
actual local counted reporting/issuer is still gated. See
docs/decisions/2026-10-26_server-8-window-and-publication.md.
