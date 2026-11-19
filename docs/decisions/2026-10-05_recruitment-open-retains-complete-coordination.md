---
answers:
  - How does an open retain invitation, principal and directory coordination together?
  - Which namespaces does the advertisement evaluate and when is its time sampled?
  - Which open refusals commit admission and which failures roll everything back?
  - What actual controls qualify the complete open implementation?
---
# Recruitment open retains complete coordination

- Owner: `PEER-COLLAB.4.3.2.2.2.3.14.3.2.2`, REPAIR-0730.
- Base: `0747058c71890ee719d925d6d74e71e7629bfbc1` (chosen R0729 contract).
- Status: implementation/runtime/focused qualification complete; R0730 commit
  follows final staged admission review and doctrine hooks. Historical draft
  states below retain their original qualification width.
- Requirements: ROADMAP §§4,6.6,8.3,10.5,10.7, ADR-015, corrected ADR-026 and
  `docs/decisions/2026-10-05_complete-open-coordination-contract.md`.
- Local evidence: `target/peer_recruitment_open_integration_proof.json`.

## Implementation and source review

The thin HTTP handler delegates to private
`crates/reasonbraid-server/src/api/recruitment_open.rs`. Its first
bounded context holds the target's Shared guard and reads minimal principal
tenant IDs and current potential partner IDs from the target's own directory
directions. It evaluates no foreign counterpart, profile or retirement policy.
Historical revoked, disabled and expired directions do not consume the bound;
a live potential partner counts even when it has no current subscriber.

After releasing that routing context, the canonical owner acquires the complete
deduplicated sorted target/principal/partner Shared set before the opens advisory
lock. Both contexts spend one15s operation budget, with remaining whole-millisecond
limits capped at5s for locks and10s for statements. The canonical owner retains
its own COMMIT deadline/outcome distinction. There is no encompassing timeout,
guard upgrade, automatic routing retry or independent effect transaction.

The final connection rechecks principal binding/retirement and selects/records
fresh `ThreadInvite` authority. The own thread projection is tenant/thread/type
bound under the transaction-local RLS claim; the initiating grant lookup includes
the target tenant. An absent initiating row is distinguished from an existing
unbounded row, and foreign or missing sources receive one binding refusal before
audience decoding. The grant-only role case retains its existing authorization
contract without adding an enrollment gate.

Source review caught a draft ordering error before signoff: scope overflow was
checked ahead of the own thread projection. That could change an authorized
hidden404 to400 in a nine-scope directory. The own projection/audience/minmax
checks now precede scope-limit refusal. The corrected177-pass second native
attempt includes the actual nine-scope hidden-target control, selected final
source witnesses and finite invitation expiry controls, with zero warnings.
No completed production commit contains that draft ordering error.

## Scoped advertisement and fresh time

The third native attempt qualifies one defect in the uncommitted draft:
177 controls pass and the held invitation INSERT scope-clock control fails,
answering stale400 where current two-scope routing requires409. Its actual
admission time precedes seven finite own-direction expiries; database time
passes them before release, and an explicit fresh request succeeds with two
offers. The pre-effect recheck had reused admission time. It now samples current
database time immediately before partner routing, independently of the earlier
authorization decision. The corrected fourth profiles attempt passes this control; final adjacent/lint/library qualification remains required.

The stopped failed workspace `target/pg-tests/run-r3__y6j6` is protected evidence;
PG4100/cargo4141 are absent and port52508 refuses61. Complete unique original
logs remained intact throughout; a terminal progress tail preceded secondary
copies, which were pinned before detailed failure analysis. Saved outer63992B
SHA-256 `6e1dac09249b8623b4efc28462b507e498d0b1eb8319c7f76e41bdbc03f41157`
and command63731B SHA-256
`22d8e12af78331452b6f70d9190237724a39414c44d7f7b7c572472f2587b10f`
are recorded in the integration master. Frozen330/375 inputs and six producers
match before the fresh-time correction; no completed production commit contains
this draft defect.

After call INSERT returns, sample current database time and re-read the target's
potential partner routes. A newly uncovered route escapes as a typed error,
rolling back the call and provisional invitation rather than committing a
partial call or inventing a missing recipient. The accepted advertisement uses
that same sampled instant for routing and bilateral directory expiry. It is
sampled after preceding guard/advisory/admission/call waits, not cached at BEGIN.
Policy validity refers to this evaluation instant rather than HTTP delivery or
commit acknowledgment.

Materialized inputs restrict subscriber, directory and retirement namespaces
before the outer profile-interest/retirement/consent predicate. Boolean WHERE
order alone cannot supply that boundary: PostgreSQL may reorganize conditions.
Its `MATERIALIZED` option prevents folding the scoped CTE into its parent. Source
review applies those documented rules to this logical policy-evaluation boundary.
([Expression evaluation](https://www.postgresql.org/docs/16/sql-expressions.html#SQL-EXPRESSIONS-EVALUATION-RULES),
[CTE materialization](https://www.postgresql.org/docs/16/queries-with.html#QUERIES-WITH-CTE-MATERIALIZATION))

API export review corrects the draft's claim that `offer_to_subscribers` was a
published Rust utility. `crates/reasonbraid-server/src/lib.rs` declares `recruitment` privately and exports
only its two cap constants; open was the helper's sole caller. The now-unused
internal wrapper is removed, with no new export or lint suppression. Actual
published APIs remain intact. One private scoped SQL producer accepts validated
namespaces and time from the complete HTTP core. No presence/card/node/origin/panel eligibility is added to open.
Directory visibility and recruitment remain independent consent flags, and an
offer remains an advertisement without an automatic seat or imported grant.

## Atomic results and independent owners

Applicable business refusals are callback values that commit their invitation
evidence. Both fan-out caps keep their old counts and429 wire shape. A borrowed
storm recorder shares the final connection, so its typed refusal and admission
commit together without a call. Other storm callers keep the pool wrapper and
the single existing error-code producer.

SQL, record, offer and post-write binding failures escape the owner and roll
back provisional records/domain writes. Deferred fixture errors must still
answer `commit_outcome_unconfirmed`; observing their particular rollback is
not proof that every COMMIT error rolls back. No receipt or success is fabricated.

The maximum is eight distinct scopes, including a separate principal tenant.
Initial oversized routing uses only a bounded target/principal refusal context;
own live authority and target validation precede an authorized400. If routes
shrink but remain uncovered by that context,409 requires a fresh explicit request.
Unauthorized callers get their normal403 without scope-count disclosure.

Global initiator-cap coordination remains P1 `.14.4`: Shared principal guards
order retirement but do not serialize simultaneous opens across call tenants.
Closing-principal retirement remains source-only P1 `.3.18`. These separate
owners retain their required actual qualification and fixes.

## Qualification in progress

Original369 inputs, the prior qualified324 compiler bank and six immutable
producer pins were verified before source mutation. The final fourth attempt
freezes330 compiler/375 broad inputs and54 ordinary controls: invitation5,
directory clock6, direction writers5, principal retirement4 and boundaries34.
The178 actual profiles pass with zero failures, ignores, filters or warnings in
93.11s after18m23 compilation. Full63249-byte outer log is archived SHA-256
`0a29c0e477687a3e37c1d82a7d0e611c3eb5eb45c7dfbd3d19ef6eb765a3441a`
before final parsing. Frozen330/375/six producer pins match; actual PG48529,
cargo48564/compiler48656/profiles14835 are absent, port53950 refuses61 and the
successful workspace is removed. The held scope-clock control returns409 with
one committed admission and no domain rows; fresh200 supplies two offers. The first176-pass attempt and
corrected177-pass second attempt are consumed with verified teardown; the third
177-pass/exact1 desired failure independently qualifies the fresh scope-time
correction described above. The fourth attempt changes only that production
time sample. Eight adjacent native PostgreSQL suites pass86: cards12, federation6,
MCP write7, retirement8, authority22, authority transaction16, issuance14 and
RLS1, all with zero failures, ignores, filters or warnings. Together with
profiles, nine suites pass264. Full12403-byte outer log is archived SHA-256
`aea0cdc51a94e56ec5ee14c54599882a8bc99be1a8038ce01f920f9fa9ea19ed`
before final parsing. Compiler330 and six producers remain exact; the only
broader deltas are owned recruitment/qualification/derived-index updates after
profiles qualification. All eight observed native process IDs are absent,
port55392 refuses61, and the successful adjacent workspace is removed.
Strict all-target lint20399 consumed101 with one `clippy::duplicate_mod`
fixture error: the new boundary controls load the transaction source already
loaded by recruitment_guards. Test-only visibility and module reuse remove the
duplicate without suppression; a fresh strict result is still required. Library
and final documentary/staged checks remain required before signoff. Complete raw results,
frozen bank verification and native teardown are retained per attempt in the
integration master; a successful runner removes its original command file and
cluster, so no nonexistent original-command hash is invented.

The four historical families now assert provisional invitation invisibility
during held INSERT, selected final authority after commit, and actual writer
waits. The immutable producers remain byte-identical. Additional controls cover
eight/nine scopes, principal duplication/separation, historical and empty partners,
public routing changes, offered-role retirement, post-wait expiry, RLS/projection/
audience binding, both caps and immediate/deferred record/call/offer/refusal faults.

The first public shared self-check passes44/45, with its sole expected live
baseline mismatch. The owned refresh changes exactly one write label:
`POST /v1/calls` pool authorize→guarded transaction, with the same site-global
offer reach. Two read rows rename the profile reader; all31 table/derivation
identities and29 other rows remain exact. Precise parent helper paths allow the
published lexical writer walk to reach the borrowed storm producer; no project
helper remains unresolved. The final shared self-check passes45/45, write/read/
fixture checks pass, and unchanged22 precise/9 identity/10 tables/0 residue/31
read identities are reviewed across all named restating documents. Actual
staged admission review, final runtime qualification and book/live synchronization
remain required; lexical source labels are not runtime guard proof.

The first compiler progress observations show a live33502 child of cargo32650
with little CPU time. Optional sampler38169 completed collection but exceeded
its12s bound in symbol processing, was killed/reaped, and produced no report.
Its exact group and all native sample/atos processes are absent. No current
compiler stack, blocking file or whole-elapsed cause is qualified by that result;
the repeated diagnostic limit remains owned by P2 `.16` after the P1 repairs.

The actual app-RLS control uses a non-superuser role and a one-connection pool:
unclaimed aggregate reads hide rows, open succeeds under its own transaction
claim, and the pooled claim resets afterward. This qualifies the open core's
projection behavior in that fixture. It does not deploy the deferred production
non-superuser profile (`SIGNOFF-REPAIR.11.67`). Existing ordinary PG suites use
the runner's privileged owner.

## Accepted identifier spelling qualification

Source review found that open validates a typed ThreadId for admission and own
projection, then stores and echoes the raw request spelling and uses it in storm
audit targets. This behavior predates R0730: R0729 used typed projection lookup
followed by raw INSERT fields. Core `id.rs` accepts the UUID parser's alternate
spellings and Display/Serialize produce the canonical spelling (ROADMAP §8.3).
No downstream budget impact is established by this review. The owned native
attempt5 collects actual canonical/uppercase/compact HTTP replies, stored
tenant/thread IDs, own aggregate joins and a cap-refusal target before any
production correction. It adds core identifier source/export to the declared frozen bank
(332 compiler/377 broad); this is a scoped bank, not a claim of complete
transitive core coverage. It consumes101:178 pass and exactly one desired alias failure, zero warnings/
ignores/filters,100.33s after6m45s compilation. Canonical positives join the
real own aggregate; uppercase/compact calls answer200 but store/echo aliases
and their literal joins fail. The compact cap refusal answers429 and stores
the alias target. Five allowed admissions/four calls/four offers/one refusal
are actually recorded. Full outer65759B SHA-256
`cf9e8625abb5c3d4db66da035a3e477594742f3ec58c26aaf9eab1b5099a4d3e`
and command65498B SHA-256
`32aa835b663fd5e6c7d856bb2c157fe845c312e057da9f39854f2101bf6b6365`
are archived before interpretation;332/377/six pins remain exact.
Stopped `target/pg-tests/run-r6ya7mzq` is protected evidence, all four observed
processes absent/57799 refused61/no postmaster.pid. The checked canonical
thread spelling is now reused for projection/call/refusal/reply; fresh final
qualifiers remain required. Six historical producers remain immutable.

## Final corrected profiles — 2026-10-05

Attempt6 freezes332 declared compiler/377 broad inputs with55 ordinary controls
(35 boundary controls plus the prior20). Its completed profiles command passes
179/zero failures/ignores/filters/warnings in90.58s after1m14s compilation.
The complete64700B command log is saved/pinned before interpretation, SHA-256
`9641d0d31cd8edd106dbf3ac9bf2771bcd3f7768a99b366a450dc5aebd15b6a1`.
All compiler pins match. Canonical, uppercase and compact requests return the
canonical thread ID and store the same own identity; all four literal aggregate
joins resolve, and the429 storm target is canonical. The unchanged counts are
five allowed admissions/four calls/four offers/one refusal. The eight adjacent
suites continue on this same frozen correction; fresh strict lint/library and
final raw/pins/native teardown remain required. Book-only deltas during this
run are explicit, and the compiler bank remains frozen.

## Final nine-suite qualification — 2026-10-05

Attempt6 consumes0:265 PostgreSQL controls across nine suites, zero failures,
ignores, filters or compiler warnings. Profiles179 plus cards12/federation6/
MCP write7/retirement8/authority22/transaction16/issuance14/RLS1 all use the
same final332 declared compiler inputs. Full77179-byte outer log is saved and
pinned before final interpretation, SHA-256
`fb25238845ee2ada363d77b1ba1183ba6cc44fdd207a48f45098d1ebd61a48bc`.
All332 inputs and six historical producers match; exactly three owned book
updates are the broad-bank deltas (recruitment/qualification/derived index).
All18 observed process IDs are absent, port58998 refuses61 and the successful
workspace is removed. Strict all-target lint93584 is in flight; library and
final documentary/staged/hook checks still gate signoff.

The additional1997B replay producer
`docs/tasks/artifacts/peer-collab/recruitment_open_identity_baseline.patch`
(SHA-256 `f5981f7c7819ce6bd08b277967bf822aa45e46eeac050983125ee697973d77e8`)
reverses only checked spelling reuse. Its public check/apply/reverse on an
isolated project-local copy reconstructs full negative13582B source
SHA-256 `a521c70bbc2e5a3b1b47995e8cd6974b03e34d4b6da89533aad9206ee1f77944`,
exactly the actual failed attempt5 pin, and restores full final13620B source
SHA-256 `bd81d00f569a1239e47f6cebd9a51ea598bd2282cdcd2ddd90741612e6092a7a`.
No Rust/worktree mutation occurs in this replay verification. This generated
patch is now untracked; its authored source recipe reconstructs it directly
from the R0730 core and an explicit five-site spelling transformation:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_identity_recipe.py target/FRESH-recruitment-identity/identity.patch
```

The source-only migration reproduces all three complete identities above with
the archive absent and six standalone Git mechanics returning zero. Its local
receipt preserves source identities and commands. This is no new Rust/native
PostgreSQL qualification; historical build/schema provisioning and a separately
owned live replay remain necessary for a fresh runtime result. Other historical
producers retain their independently owned migrations.

## Legacy stored rows remain separately owned

The correction canonicalizes new opens and does not rewrite older stored calls.
The actual negative bank contains uppercase/compact values with false literal
own-aggregate joins. Source `inspect_call` serializes the stored string, while
`admit_close` parses the thread as a typed identifier; no legacy close failure
or production-data population is established. P2 `PEER-COLLAB.4.3.2.2.2.3.14.5`
owns actual legacy inspection/offered/respond/close/join qualification and any
required compatible read/data repair after the P1 cap/closing/profile repairs
and before live peer rollout. This current leaf retains new-open scope and its
frozen strict qualification; the replay evidence remains protected.

## Final fixture module correction — 2026-10-05

Strict93584 consumes101 with the same699B duplicate_mod failure as strict20399
(SHA-256 `56c342b90d8fa71a005abd604c2fa5f10226b76dd5e6e8d4e4843bce242387d7`).
Full raw is saved before interpretation;332/six historical pins match. The first
correction removed the boundary copy, but the full profiles module graph also
loads the source through the role-retirement fixture. That fixture now reuses
recruitment_guards' canonical module too. There is exactly one source declaration,
no new suppression and no production change. Attempt7 refreshes332/377 with
only this fixture delta; fresh strict84543 and profiles179 are required. The
qualified nine-suite265 bank remains historical and exact, rather than being
misreported as the final fixture bank. Adjacent86 reuse requires explicit
production/eight-target source/dependency equality; library/final docs/staging
still gate completion.

## Strict final lint and adjacent reuse — 2026-10-05

`python3 -B scripts/project_env.py cargo clippy --locked -p reasonbraid-server --all-targets -- -D warnings`
consumes0 (job84543,7m11s). Full182B raw is archived before interpretation,
SHA-256 `72bb91697772e076b44506398a9984406f8a348c91086119fbbf298e4bb80709`;
final332 declared compiler inputs match. No suppression is added. Fresh
profiles74449 confirms the final single-loader fixture bank; library remains
required afterward. The eight adjacent targets' compiler `.d` files exclude
the sole changed role-retirement fixture, and all other declared source inputs,
including production and each target's sources, match the qualified attempt6.
Their86 passing results are explicitly reused on that evidence. This does not
claim that the earlier whole332 bank equals the final fixture bank. Exact
dependency file identities are pinned in the integration master.

## Final fixture-bank profiles — 2026-10-05

Attempt7 consumes0:179 pass/zero fail-ignore-filter-warnings in90.69s. Full
64981B outer is saved before interpretation, SHA-256
`f00f56b18dba9e11b1867b685c2a4b8dc6a6f58f2bb4bdeec0b7f76a517364e5`.
All332 compiler/377 broad inputs and six historical producers match. All three
observed IDs are absent,61918 refuses61 and the successful workspace is removed.
This final fixture bank has strict all-target lint0 and profiles179; the adjacent
86 are reused only through the explicit exact-source/dependency evidence above,
yielding265 qualified PostgreSQL controls. Library69166 is now in flight;
final documentary/staged/hook completion remains required. No source changes
will occur during that final frozen library qualifier.

## Final library verification — 2026-10-05

`python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-server --lib`
consumes0 (job69166):293 pass/0 fail/4 declared default ignores/0 filtered/
0 warnings,45.66s after33.50s compilation. The ignores are the three published
schema writers and the Git environment probe driven by its owning control;
these schema shapes/operation bodies are unchanged. Full24611B raw is saved
before interpretation, SHA-256
`4b611978a2d4924da169aa1acade87fd13b0fa4af3a95b8b19be74203e53f458`;
final332 input pins match. All native runtime qualifiers are now consumed;
final documentary/staged/hook completion remains before the clean R0730 commit.

## Final documentary and containment checks — 2026-10-05

Shared/read/fixture census checks, final fmt, rendered book, generated pages,
page check, book links and document paths consume0 with full logs pinned in the
integration master. All16 standing raw rows/14 areas remain exact; G6/G7/G8 do
not advance. The new development entry leaves1255B below76000, less than its
measured p90 next entry2413B. The owned public dev-notes rotation retires26 whole
records/keeps22 at its thirty-second transition, leaving51570B/24430B runway.
Both exact Git show/cat-file predecessor retrievals agree, and retained bytes
plus the exact predecessor suffix reconstruct all74745 input bytes SHA-256
`d4a99b4dcb7415f86079d86438a4d610c9a299b314aaf9be88e218726a3d6280`.
The76000 threshold stays fixed; no changelog/live rotation occurs. Final runway
check consumes0. These are transition capture sizes, not evergreen current-size
claims. Actual public staged admission census consumes0 and reconciles against
HEAD:140 route identities/73 mutating routes stay exact. Only POST /v1/calls
changes gate (pool authorize→guarded transaction); four existing storm callers
add one reachable borrowed helper, without changing their admission categories.
Guarded23/pool-authorize5 replace22/6; all other gate totals stay exact. Raw
JSON banks remain in target/peer_recruitment_open_integration_admission_{head,staged}.json.
Commit hooks still follow before handoff.

First commit-hook attempt consumes1: accepted evidence was mislabeled
CAUSE/requirements rather than the configured ROOT CAUSE family; a prose
active_work_unit also failed the pointer self-test’s live parser control. An ambiguous short lib.rs source reference also fails positional checking. All
are corrected to the existing accepted forms, without changing gate scripts or
qualified Rust inputs. Fresh hooks remain required.
