---
answers:
  - Which guards does enrollment-token issuance retain for a foreign calling role?
  - Does token issuance still use Shared target mode for Human and Role callers?
  - What remains unchanged when token issuance refuses a retired caller before admission?
---
# Token issuance retains its caller's coordination

- **Type:** token-only implementation and native qualification
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.20.6.2
- **Work unit:** REASONBRAID-REPAIR-0748
- **Date:** 2026-10-06
- **Named original:** 8cc3979378f7a32db5eed228ec7ac71ba6a5c161
- **Custody:** target/peer_admin_token_repair_v2_proof.json (v1 and interrupted proofs retained)

## Original public defect and scope

R0747's archived original token branch has live/fresh-retired positives but two
actual caller-retirement failures. An action queued behind A's target guard
applies200 after real B retirement200; an earlier admitted A action fails to
hold B retirement while its own effect INSERT is held. A's independently
issued finite grant/parent survive unchanged; B local grant/epoch/retirement
are read independently. The preliminary router read runs before handler waits,
and the original writer retained only A's Shared target guard. Original seven-
kind observations and42614B producer remain immutable in
docs/decisions/2026-10-06_node-administration-caller-retirement-baseline.md.
This leaf repairs token issuance alone; no node-revoke/inbox/attempt change.

## Retained writer contract

A Human keeps the original direct target Shared acquisition. For a Role, minimal
routing under target Shared discovers only its identity/retirement tenant IDs.
The final transaction acquires complete sorted/deduplicated scopes in Shared
mode, including the target, and retains them through commit. Fresh routing must
preserve enrollment and require no new unheld scope; retirement is checked after
those waits, before admission. Binding changes refuse409, retired callers403;
neither invents an admission/effect/receipt. This is separate from a live caller
whose node TARGET serves a retired role: its existing admitted409 remains.

Routing and the final transaction share one15-second operation budget; remaining
lock/statement/total limits are shortened, never reset. A private TokenIssueError
retains the canonical transaction/storage/deadline/unconfirmed-commit mapping
and separates these pre-admission principal refusals. No public Rust or HTTP
request/result type is widened. The confirmed admitted outcome still carries
its actual x-reasonbraid-authorization receipt.

The original8239B postguard issuance body/suffix is byte-exact (SHA256
ace5d34e2953975094cec787d24131ee671b591f106664d5f2d9a15e1f0666c2):
atomic one-outstanding-token INSERT, generated id/nonce, actual issued-under
admission, bounded TTL from postguard database time, owning-tenant expired-token
supersede, retired-target check, ordinary allowed/denied/refused effects and no
A epoch change. The body’s source identity is not a substitute for runtime
qualification of its new retained scope. The small effects-suite header comment
now states its original historical stage and appended current public coverage,
instead of incorrectly saying no production route writes effects.

## Ordinary controls and historical verification

Only the four archived token controls are promoted into
crates/reasonbraid-server/tests/support/admin_token_retirement.rs. Owned backend
holders, actual blocker edges, A-only scoped effect trigger, independent committed
source/parent/target/retirement/grant/epoch/admission/effect snapshots and consumed
HTTP/holder tasks retain the original premise. Additional Human and same-tenant
Role controls require issuance to finish with a compatible living Shared holder,
then bind the actual token/receipt/grant/effect/epoch. They falsify accidental
Exclusive widening without changing issuance authority.

Archived initial verification notes (2026-10-06; superseded by the final
qualification below):

Named366 original explicit own source/build/test/schema/runner inputs and all14
historical producer pins are frozen before edits; revised367 includes the new
ordinary module. Original8239B body is exact, fmt0. No complete transitive compiler
identity is claimed. Native PG81074 runs administrative_effects, node_enrollment,
retirement, authority, authority_transaction, command_api, command_ordering and
mcp_write without filters. Strict19109 runs
python3 -B scripts/project_env.py cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings.
Library28264 runs the server library with required localhost fixture access.
V1 strict19109 actually consumes101: three needless &path borrows after the
promoted token path became an &str (lines384/389/417). Complete1916B raw is pinned
before interpretation; frozen367/original366/history14/body/sibling rechecks
and28 observed strict IDs/one group closure pass. Library28264 actually consumes0:
293 pass/four unchanged ignores/45.41s, full24666B raw read/pinned, source recheck
and four observed IDs/group closed. PG81074 completed commands1/2:52 effect
controls in54.77s (same46 old names/six token controls) and26 node enrollment
controls in66.91s. Complete325287B first-command raw is pinned before
interpretation; own advanced receipt closes it. Four bounded parsed readbacks
qualify live200/fresh403, queued403/noAD/no-effect/no-receipt after actual B
retirement and earlier actual B guard wait until A finishes; both compatible
Shared controls pass. Own postgres81287/ancestry/receipt binds
target/pg-tests/run-vi6mwff3/64395; remaining suites continue. Consume PG before
correcting those borrows and freezing separate v2. Complete raw/source/native
closure and final candidate qualification remain pending.

V1 subsequently closes:210 PG passes across all eight unfiltered suites
(52/26/34/22/16/46/7/7), complete463292B outer and eight exact command replays;
293 library passes/four unchanged ignores and rooted strict101 remain separate.
All71 observed IDs/23 groups are absent,64395 refuses61, successful workspace/
postmaster.pid gone. Entire v1 proof and source bank are preserved before edits.
Exactly three needless test borrows are corrected in one module, separately
frozen v2 has367 inputs and fmt0. Final PG19070/strict12361/library5409 run;
own postgres81255/ancestry/receipt binds target/pg-tests/run-n0u5sj_7/50588.
Current proof: target/peer_admin_token_repair_v2_proof.json. No v1 strict pass
or final-candidate signoff is invented.

Permanent5279B live-status snapshot and G6/G7/G8 stay unchanged. Final evidence
and book/live/canonical/replay/task lockstep bind this leaf's separate commit.
Only a clean completed handoff can select node-revoke .20.6.3 next.

Routine LIVE rotation38 qualifies complete53878B dirty input:22 retired/23 kept,
37426B immediate output; retained prefix plus named8cc39793 Git suffix reconstruct
every byte. Git show/cat-file agree, omission/truncation falsifiers fail equality,
permanent5279B snapshot exact. Full rotation input/output/pins remain in custody.

## Final frozen-v2 qualification — 2026-10-09

`REASONBRAID-REPAIR-0748` completes token-only caller coordination. Issuance
retains complete sorted target/principal Shared scopes through commit, rechecks
binding/retirement after waits before admission, and shares one 15-second budget.
Human direct Shared acquisition, canonical errors, the original 8239-byte issuance
body and 54849-byte node-admin sibling suffix remain exact.

Frozen-v2 recovery qualifies 210 PG passes in eight unfiltered suites
(52/26/34/22/16/46/7/7), strict all-target Clippy exit=0 with -D warnings,
293 library passes/four unchanged ignores and formatting exit=0. All 46 original
effect names plus four matched token orders/two compatible Shared controls pass.
Queued retired caller: 403/no admission/effect/receipt; earlier issuance holds
actual B retirement until A commits. Independent bounded readbacks agree.
Complete 462238-byte outer/eight exact command replays are pinned;
72 observed IDs/46 groups absent, own port 51270 refuses with errno 61,
successful workspace/postmaster.pid absent. Original366/frozen367/history14
and original body/suffix rechecked exact. Full debug-dump inspection and
complete transitive compiler identity are not claimed.

V1's strict101/three needless test borrows and both later interrupted launches
remain preserved; recovery changes no frozen source. LIVE rotation38 remains
lossless and its permanent 5279-byte snapshot unchanged; G6/G7/G8 unchanged.
Canonical: docs/decisions/2026-10-06_token-issuance-retains-its-callers-coordination.md.
Custody: target/peer_admin_token_repair_v2_proof.json.
Stop after this leaf's committed clean handoff at the director's 2026-10-08
request. Node-revoke .20.6.3 remains pending and is not activated.


Reproduce the final ordinary controls through the tracked producer and runner:

```bash
python3 -B scripts/project_env.py cargo clippy -p reasonbraid-server --all-targets --locked -- -D warnings
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib --locked
RB_DEMO=0 bash scripts/run_pg_tests.sh administrative_effects node_enrollment retirement authority authority_transaction command_api command_ordering mcp_write
python3 -B scripts/project_env.py cargo fmt --all -- --check
```

Re-derivation: eight unfiltered summaries and every named result agree with
210 total; all46 original effect names remain present. Falsification: R0747's
unchanged archived original token controls reproduce the two broken orders at
named8cc39793; the promoted queued/earlier controls now pass. Human and Role
compatible living Shared holders falsify accidental Exclusive widening.
Durability: the six ordinary controls and production repair are committed;
R0747's source/patch remain historical. Raw/source banks/native observations
under target are local custody and are not a portable artifact.

The crashed run-n0u5sj_7 cluster retains its running receipt and stale
postmaster.pid. It is preserved as interrupted evidence, not assigned a test
outcome or manually retired through a census that refuses its state. Recovery's
successful cluster is separately receipt/ancestry/port-bound and removed by the
public runner. No source changed during the sequential recovery qualification.
Generic transaction controls cover commit failure/uncertainty; no token-specific
lost-ack injection or arbitrary routing-mutation qualification is claimed.

`git fsck --full` consumes0 after the crash, reporting only dangling objects;
no missing/corrupt object error is reported and those objects remain retained.
A later daemon restart leaves the same strict root13767 and its children alive,
reparented to1. The run is not duplicated: its retained shell captures the actual
child exit in the .rc file, with complete raw and observed native closure.
Frozen367/history14 recheck exact after that restart as well.

The optional one-second compiler sample completed collection but not symbol
processing. Its identity-verified group was terminated, actual exit143 consumed,
complete partial diagnostic pinned and both observed IDs/group verified absent.
No processed report exists; no stack, blocked file or whole-delay cause follows.
No required verifier was cancelled. Existing P2 .4.3.2.2.2.3.16 owns native delay
investigation; this recovery does not expand that scope.

The final library wrapper recorded its own root before launch and returned actual
zero through unified exec and its retained shell rc. It completed during context
compaction before a live ancestry snapshot; no sampled library child/group closure
is claimed. The recorded wrapper root is absent, and the final public handoff
census independently checks for remaining project work.

## Final documentation checks and routine ledger rotation

Book build, derived pages, renderer anchors and intra-book links consume0.
The final runway check initially refuses DEV_NOTES at 3515 bytes headroom
against its historically measured p90 of 3527. The public dev-notes plan/apply
rotates whole committed records with full dirty-input custody and exact
reconstruction; no threshold is increased.

DEV_NOTES rotation34 qualifies the complete 72485-byte dirty input:
12 retired/14 kept, 38708-byte immediate output. The retained 37186-byte
prefix plus the named 8cc39793 Git suffix reconstruct every input byte;
git show/cat-file agree and omission/truncation falsifiers refuse. The
public plan/apply consume0; threshold76000/p90-derived target35270
remain unchanged. Full before/prefix/Git-suffix/immediate-output custody:
target/peer_admin_token_repair_recovery_dev_rotation_proof.json.
