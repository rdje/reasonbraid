---
answers:
  - How are actual protected producer input handles matched to the received original sources?
  - Where does source comparison happen before runtime queries or credential reads?
  - Can equal body bytes and hashes substitute for original opened-file identity?
---
# Actual producer input comparison before key and queries

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.2.2.3; REASONBRAID-REPAIR-0860.
Context: clean145637f3/R0859 implements original source publication and receiver
custody through final shutdown. This closes capsule-library1 under its bounded
contract; original Node bridge2, fresh hold3, fixed producer entrypoint4 and actual
positive Node/VM/provider/native qualification4.4 remain separate, not enabled.

OpenedInputCapsule.match_inputs accepts actual QualifiedProviderProfile,
Directory, HeldBytes body/CA, ValidatedRequest and GuestCallOffer objects. The
matching helper returns None, never a budget/dispatch/cleanup token. Validate
the offer schema even when constructed directly as a dataclass. Retain the
capsule's original lock across actual source checks/comparison so lease close
cannot invalidate descriptors during inspection. Require exact profile/request/
body/CA/work associations and fixed request.json/certificate.pem names, original
attempt-root placement and protected namespace checks. Compare all8 actual kernel
source pins with the received leases, including file identities/versions. Match
scope/sequence/work/canonical extent/output limit/SHA-256 only in addition to
those objects; labels/hash agreement alone establishes no source binding.
Recheck protected sources after comparison without recapturing a changed version.
The helper reads protected metadata/body, starts no key/query/process/VM/provider
and returns no source-origin or execution authority.

FixtureWorkerSession now has explicit paired input_capsule/call_offer options.
Both absent preserves the fixture path. A partial pair or wrong concrete types
refuses before input construction. In source-bound mode, check after actual
profile/work/body/CA open and before WorkerPythonRuntime or FixtureRuntime
construction, then again after their preparation and before CredentialLease.
Later session.check repeats binding before runtime/call checks. A lease closed
during runtime preparation therefore refuses before key access; a later closed
lease refuses session use. The Session borrows/retains the capsule and never
adds a callback closing it. The trusted caller retains capsule and original
broker Call/Inputs outer to actual producer cleanup. Existing pending query/
transport cleanup order and original exception/child owner remain unchanged.

This optional library mode does not alter either fixed worker CLI or select a
new source family. Its source trust still needs the original Node-created bridge;
an arbitrary anonymous peer and dataclass labels authenticate no launcher. No
Node pending hold, fresh Dispatch marker, permission, usage, outcome, cleanup or
refund follows. Constructor docstring now explicitly states that successful
fixture preparation reads its key, rather than implying only queries happen.

Focused command through project_env: python3 -B -m unittest discover -s
 scripts/tests -p test_harness_guest_input_match.py. aebaeb/67b72a exit=0/full,
5tests4.145s; raw/result target/guest_input_capsule_2026-10-27/match-1.
Positive case receives actual original source rights, opens actual producer
protected sources and compares dev/ino for all8. It reads one actual local
synthetic key after matching (not zero reads); interpreter/tool query results
are injected, no actual runtime query/provider dispatch/VM. Exact matched call
remains unused and all Session FDs close while outer capsule/Call stay valid.

Independent same-byte counterfeit work directory and profile-file copies leave
original received source versions unchanged. Even adjusted work labels and equal
canonical bytes/counts/hash cannot make different opened producer sources pass.
Mocked interpreter/runtime/credential constructors remain uncalled. Foreign
scope/sequence/bool/work/byte/output/hash labels, closed capsule and partial/
foreign arguments likewise refuse before those constructors. Runtime-preparation
closure and later Session closure controls verify both later checks. An injected
original pending-query child/reaper proves capsule, broker Call and producer
work/interpreter remain live through consumed cleanup, then owned resources
close; original fake child streams are drained. This is synthetic lifecycle
control, not actual process-tree/native cleanup qualification. No helper threads.

Focused controls only plus normal hooks; no repeated unchanged broad collection.
Canonical/INDEX/book/live/task/pointer sync; README objectives/layout/commands,
product wire/SDK/schema/macro status unchanged. Scoped source-binding/ordering
facts promoted, no general lesson. Complete local CI/fresh API38.3 and remote38.4
remain later owners; historical cached API pages establish no fresh qualification.

Book pagesb72842/book16b359/cache34f07f exit0. First normal commit03f956/e3c631
exit1: LEDGER-RUNWAY alone, live-status314B headroom <836B p90. Standard public
rotate_changelog.py --ledger live-status --apply2f23fc/dc79f2 exit0: forty-ninth,
12 retired/52 kept,46,368B with8,632B headroom >=8,360B target; permanent current
snapshot and historical Git retrieval preserved. No threshold or code/check
change; retry normal hooks with rotation owned by this leaf.
