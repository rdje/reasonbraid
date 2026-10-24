answers: How are Cargo xtasks invoked without leaving the repository volume? How are fresh Rust API references generated safely through Cargo xtask? Which library APIs and executable examples are verified, and what remains to generate? Why does standalone make book render without going through Cargo? Where does the standalone book link to the Rust API reference? How does make docs produce one complete linked book and API artifact? Why does a successful documentation build still require rendered navigation verification? How does the book source gate reject existing files outside its publication? How does CI retain the complete linked documentation? Which workflow migrates into xtask next and when?

# Rustdoc reference and gradual xtask adoption

- **Type:** decision
- **Date:** 2026-10-23
- **Status:** active
- **Owner:** director authorization; DEV-TOOLING

## Authorization and scope

The director explicitly requested both rustdoc API reference generation and
gradual xtask adoption after the earlier discussion-only exchange. R0756's
parent closed at clean1abad7ea before DEV-TOOLING started. This is contributor
tooling; the frozen roadmap's product and qualification scope stays unchanged.

Rustdoc describes Rust library APIs. The mdBook remains the narrative entry
point, and schemas and HTTP/MCP/node-channel contracts retain their independent
authority. Reference generation and CI are owned by DEV-TOOLING.2 and
DEV-TOOLING.3 respectively; neither is claimed complete by the first slice.

## Small tool, existing environment

`crates/reasonbraid-xtask` began as a dependency-free workspace package with the
development-only binary `xtask`. TOOLING0003 reuses the already locked serde_json
for Cargo metadata; only that tool's dependency edge changes, with no version or
source movement. The release ledger classifies it as a tool;
it is not distributed. `.cargo/config.toml` adds the locked Cargo alias.
This follows the project-binary pattern described by the
[primary cargo-xtask specification](https://github.com/matklad/cargo-xtask)
and [Cargo's alias configuration](https://doc.rust-lang.org/cargo/reference/config.html#alias).

The supported entry is `python3 -B scripts/project_env.py cargo xtask <task>`.
The launcher must precede Cargo: putting setup only in the task binary would
leave the compilation of that binary outside the local-store contract.
Root discovery uses current-directory ancestors and repository markers at
runtime, never a compile-time checkout path or an ambient storage base.

## First delegation and next steps

`cargo xtask book` delegates to the same local-environment mdBook invocation
previously used by `make book`; Make now calls that task. Standard streams are
inherited and the child status is propagated, including signal-derived status
on Unix. Unknown tasks or extra arguments return2 before launching work.

The initial slice measures library inventory and rustdoc diagnostics before
warning fixes. Cargo's generated documentation accumulates between
invocations, so the reference workflow must own a fresh output strategy while
preserving the build cache; see the
[cargo-doc manual](https://doc.rust-lang.org/cargo/commands/cargo-doc.html).
Doctests and navigation checks accompany examples. Existing Make/script
interfaces stay available as workflows move one at a time.

## Verification

DEV-TOOLING.1 qualifies final strict all-target Clippy0, formatting0 and crate
tests2/zero failures, ignores or filters. Actual alias help and make book both
consume0. Public-command controls verify refusal2, child37/streams, signal143,
nested-directory runtime root and real local Cargo/temp stores; their fixture is
removed. Ten direct source/build/environment pins remain exact. Book rendering
checks694 headings/zero missing anchors, spelling42 and links pass. The initial
README route refusal is resolved by routing contributor commands to Annex A.
Raw evidence is retained under target/dev_tooling/xtask/.

The first focused test command reaches its newly built empty test harness but
initially prints no harness result. Native PID13451 retains0:00.00 CPU across
observations. A bounded native sample completes0 with86 main-thread samples
at `_dyld_start+0`, without binary image descriptions; its diagnostic process
is reaped and the target identity unchanged. This is one launch observation,
not a whole-delay root cause or evidence identifying an OS/security component.
The existing P2 owner PEER-COLLAB.4.3.2.2.2.3.16 retains the investigation after
the P1 engine repairs, or sooner if it becomes a hard blocker. The test command later consumes0 with both command tests passing. Full raw
custody stays local; this does not strengthen the sampled cause claim.

The first commit hook correctly refuses a missing book-surface adjudication for
xtask. After re-reading the complete dispatcher and Annex A, the binary is
judged covered by that chapter, witnessed by its exact help invocation; the
public surface census returns0. The Rust verification inputs stay unchanged.

## Library reference baseline — qualified original

After clean80f99e4c, DEV-TOOLING.2.1 joins Cargo's actual locked/offline
workspace metadata to an independent tracked src/lib.rs inventory. All nine
targets agree:

| Package | Rust library target |
| --- | --- |
| reasonbraid-a2a | reasonbraid_a2a |
| reasonbraid-adapter | reasonbraid_adapter |
| reasonbraid-cert-spike | reasonbraid_cert_spike |
| reasonbraid-cli | reasonbraid_cli |
| reasonbraid-core | reasonbraid_core |
| reasonbraid-mcp | reasonbraid_mcp |
| reasonbraid-node | reasonbraid_node |
| reasonbraid-policy-compiler | reasonbraid_policy_compiler |
| reasonbraid-server | reasonbraid_server |

This includes implementation libraries and the certificate experiment; it is
not a declaration that every crate is a stable external SDK. The baseline
selects all nine libraries explicitly, with Cargo's default feature selection,
`--no-deps` and no inherited documentation flags. It does not request private
items or additional features. There are308 recorded direct tracked Rust/
manifest/lock/toolchain/alias/local-environment inputs, not an exhaustive
transitive input census. All308 inputs remain exact at the completed baseline.

The previously absent target/api-reference-build is now an explicitly marked,
owned generated cache. Native argv places compiler intermediates under
target/debug/deps and documentation under target/api-reference-build/doc.
No Cargo clean is used. The baseline alone does not establish strict-warning
qualification, fresh reference publication or complete navigation. Custody:
target/dev_tooling/rustdoc_baseline/.

An isolated compiler-policy control invokes the pinned rustdoc with
`--deny warnings`. A deliberately missing public intra-doc target returns1
with its unresolved-link diagnostic; the valid target returns0 and produces
its HTML page. Both complete logs and source hashes are retained, only the
exclusive fixture is removed, and all308 baseline input hashes still agree.
These are one positive/one deliberate compiler fault, not project doctests or
proof of Cargo environment-flag propagation.

## DOC-0295 durable checkpoint

The baseline finishes before the preparation checkpoint commits. Native68065
and public cargo83641 both consume0 after4176.742 seconds. All nine generated
entry pages are present, with their expected titles and full byte/hash identities
retained. The308 direct source inputs and47 schema-tree JSON files, including15
frozen versions, remain exact. No source edit precedes this completed baseline.

The complete11688B raw log has SHA256
`a8c2899288041f5d61d7599bc47b32583b405b270db3eadfb5dd9db01bcc0e1f`.
Diagnostic counting by source location independently agrees with Cargo's summaries:

| Library | Warnings |
| --- | --- |
| reasonbraid-core | 8 |
| reasonbraid-cli | 1 |
| reasonbraid-server | 12 |
| Other six libraries | 0 |

Core links to four private modules, a disabled fixture module, a nonexistent
AuthorizationRecord and two unqualified lifecycle variants. CLI links to the
run_* wildcard. Server links to private modules/helpers and a disabled test.
DEV-TOOLING.2.1.2 owns all21 fixes before strict rustdoc qualification. Exact
messages and source locations, actual exits, source/schema identities and all
nine entry-page hashes are in baseline_verified.json. Four copied parser faults
(duplicate/missing warning, wrong exit and missing page) refuse. These controls
are not additional native project tests. Native public handoff returns0 after
completion. The earlier six-page/in-flight observation is superseded.

The baseline source classifiers qualify only leading introductions and three
explicit inline link replacements; copied positives and code/undeclared-doc
faults qualify the classifiers, not project test outcomes. All47 published-tree
JSON files are pinned. Existing canonical schema rules remain in force: current
descriptions may move only with their actual generators/checks, and archived
versions stay exact. Current protocol schemas contain neither the
ProviderAttemptState name nor its lifecycle description; actual schema checks
still follow the edits. The next leaf must explicitly extend the source proof
for the server documentation sites before changing them. No private item will
be made public to silence a documentation warning.

The PROGRAM index also contains stale execution/resume routing. DEV-TOOLING.4
owns its small P2 repair after the tooling foundation; current work continues.

DOC0295 also owns the required eightieth changelog rotation: actual0,34 records
retired/46 kept at74268B with21732B runway. An independent byte proof recovers
all95152 working bytes using the retained prefix and a22390B suffix, including
the old notice, occurring once in the actual93276B Git predecessor80f99e4c.
Git show/cat-file agree; three copied byte/truncation faults refuse. Later
owned entry edits are checked separately against the frozen rotation output,
and DEV/LIVE history plus the14-row permanent status section remain exact.
Evidence: target/dev_tooling/rustdoc_baseline/changelog_rotation/.

## TOOLING-0002 verified library documentation

After cleanaeefae20, the candidate changes14 Rust documentation files: five
crate introductions and12 explicit inline doc-link substitutions. Typed-ID
roundtrip, compile-time brand refusal and a deterministic fake stream provide
three new executable examples. Public Rust visibility and the remaining source
bytes are unchanged; all47 schema-tree JSON files, including15 frozen versions,
remain exact under the independent byte proof.

The extended source classifier first refuses its own faulty synthetic mutation:
it handled item-doc prefixes but left module-doc prefixes unchanged at two
sites. The initial helper and actual1 are retained. After handling both forms
and requiring the mutation to change its copy, all12 copied positives/code
faults/undeclared-doc faults qualify before production source edits. These are
classifier controls, not native project tests. Baseline evidence is unchanged.

Serial QA38687 starts with strict rustdoc child66826, then affected-crate strict
all-target/all-feature lint, core/server library and schema checks, and doctests
for all nine libraries. Source308/schema47/four instrument inputs are frozen;
strict rustdoc consumes0 after1523.489 seconds with -D warnings. Its independent
reader confirms no warning/error diagnostics and all nine titled entry pages;
the1513B raw log has SHA256
`6d0b700d692c1f2c6e303cae777f51b68ed585b4aeb64d3b9f093979ef702307`.
The first reader fails1 on a malformed regular expression, and a progress edit
prematurely labels it successful. The corrected retained byte-prefix reader
actually consumes0, rejects three copied diagnostic/completion faults, and
repeats0 after context recovery. This corrects the bookkeeping without changing
the actual compiler result or any frozen input. Strict Clippy then consumes0
after2300.906 seconds for all targets/features of the five changed crates,
with warnings denied. Core library tests consume0 after363.680 seconds:
85 passed, one intentionally ignored schema-writing helper, zero failures or
filters; the actual schema synchronization check passes. The independent reader
joins all86 named outcomes to the harness/summary, binds the6722B raw log/
e84db3e6 and actual receipt, verifies all359 frozen inputs, and refuses five
copied name/outcome/summary/exit faults.

The initial server invocation consumes101:274 pass,19 denied loopback listener
binds and four declared ignores. The driver was mistakenly launched in the
restricted context; it stops before doctests. All19 failure diagnostics and all
297 names are bound to the full32580B raw/101c1c84 and actual exit; four copied
reader faults refuse. Two failed reader attempts are retained and corrected
(unbounded header capture, then omitted credential-origin wording).
The same bounded bind control fails1/errno1 in the restricted context and
succeeds0 natively; both listeners close. No production input changes.

Native recovery97582 runs only server and the unrun doctests. Server consumes0
after156.016 seconds:293 passed, four declared ignores, zero failures/filters.
All297 names match; exactly19 denied-bind failures become ok. The24501B raw/
b1723804, actual receipt, pinned recovery producer and all359 inputs qualify;
six copied name/outcome/summary/exit faults refuse. Published read/channel/
command type/description checks pass, as does the version6/version5 comparison;
no schema is regenerated. Three manual schema writers remain intentionally
ignored, and the fourth ignored Git probe is driven by its passing parent.
All-nine-library doctests then consume0 after5056.700 seconds, with -D warnings:
three passed, one existing ignored fixture illustration, zero failures/filters.
All9 groups match the inventory, and all three predeclared new source fences
join actual ok outcomes, including compile-time brand rejection. The complete
2824B raw has SHA256
`869a6c739b7ce224d8eaea2cdfcd8585259ca128429996765d575b97deb16312`.
Seven copied name/library/outcome/summary/exit/flag faults refuse. Native driver0,
producer identity and all359 frozen inputs qualify; native public handoff0
confirms closure. Original restricted101 and native recovery0 remain separate.

Final byte proof preserves all remaining recorded source bytes beyond14
explicitly permitted documentation paths/12 inline substitutions, and all47
schema JSON files/frozen15. Formatting and strict lint pass. Book renderer695/
zero missing anchors, spelling42 and links0 qualify the scope/examples and
derived index. All14 macro status values and G6/G7/G8 restrictions stay exact.
At the TOOLING0002 boundary, fresh output/index and integration were next;
that commit qualified documentation and examples only. TOOLING0003 below owns
the subsequently completed generator.
Custody:
target/dev_tooling/rustdoc_repair/. The original baseline does not qualify this
candidate; its own completed checks will supply the final result.

## TOOLING-0003 qualified fresh reference

After clean217ca048/271 ahead, DEV-TOOLING.2.2 owns cargo xtask api. Cargo's
[versioned metadata interface](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html)
supplies workspace membership, library target kinds/names and package selectors.
The candidate refuses incomplete, escaping or colliding inventories and derives
the index instead of maintaining another crate list. All library kinds listed
by Cargo are handled; binaries/examples/tests/build scripts are excluded.

The existing marker-owned target/api-reference-build cache is reserved for the
task. An exclusive file lock spans metadata, generation and publication; its
cleanup verifies the held file identity and preserves a replaced successor.
Only doc is refreshed, after recursive type/device/Git-boundary checks. Marker,
compiler intermediates and historical raw/source/schema evidence stay intact.
The task forces -D warnings, requires every library entry page and atomically
publishes its derived index last. It forwards child diagnostics and failure
status. Metadata failure preserves previous output; generation failure creates
no task index. The Unix/native layout is explicit. This qualifies cooperating
task invocations, not hostile concurrent filesystem replacement.

Instrumented public-command fixtures use the real project_env and a separately
selected local toolchain control: the launcher prepends compiler PATH, so a
plain PATH override would not instrument Cargo. Fixtures are project-owned
data without Git repositories. Frozen candidate inputs comprise310 direct
source/build/environment files and47 schema files, not a transitive census.
Focused driver3526 consumes0: strict all-target Clippy, eight tests (2 unit,
4 API commands,2 legacy commands), and formatting; zero failures/ignores/filters.
An independent reader binds all eight names and full1450B raw/a6cd4409; five
copied test-result faults refuse. Independent rg enumeration agrees with all310
Git-based source inputs; three copied missing/hash/count input faults refuse.
All357 recorded candidate files remain exact.

Real-Cargo control74886 consumes0 in a marked synthetic workspace without a Git
repository. Both rlib and procedural-macro pages/index qualify at positive0;
deliberate broken-link101 explicitly denies warnings despite inherited plain/
encoded/build allow flags. Full positive650B raw/70c980bd and negative912B/
4d9ef576, actual exits, source/page/producer/binary identities are retained in
tiny_control-1. Stale pages disappear, no failed task index appears, the compiler-
area sentinel/owner marker remain exact and the lock is removed. The marked
workspace remains a reproducible synthetic input; these controls are not extra
ReasonBraid native tests.

Actual project driver30564 and the supported cargo xtask api alias consume0
after2510.921 seconds. Nine titled entry pages and nine relative index links
match an independent metadata/tracked-library inventory. Full1878B raw SHA256
`bf5436afeafd3605825a96dfd4ba7e772f5efaaac085222f3fb24268af6a4189`;
1400B index SHA256
`a622ee15df76251cc5ea694dc089267132cf446eed865814d87de8f7224782c6`.
The owned stale probe is absent, compiler sentinel/marker exact, lock removed
and optional core fixture absent. All357 recorded files remain exact, including
all47 schema JSON files/frozen15; no engine or wire change.

Final reader0 binds exits/raw/page/index/producer identities and refuses four
copied missing/duplicate-link, wrong-page and wrong-exit faults. Independent
os.walk/rg inventories agree on1890 generated files. None embeds the current
checkout root; an injected copy is refused by the same detector and gate, and
all output hashes reconsume. This is a current-root byte scan, not a claim to
classify every possible external path. Native public handoff0 confirms closure.
Book695/zero missing anchors/spelling42/links0, live/task/canonical alignment and
unchanged14 macro statuses qualify the slice. Combined navigation and the owned
standalone-book queue repair are DEV-TOOLING.2.3; CI is DEV-TOOLING.3.
Custody: target/dev_tooling/api_reference/.

### Final filenames and pending artifact refresh

The first TOOLING0003 commit refuses at POSITIONAL-REF: adding two api.rs files
makes existing historical server citations ambiguous. Unique api_reference.rs
and api_reference_commands.rs names repair resolution (883 occurrences, gate0),
without changing either body; main changes only its private module binding.
An independent inverse proof and three copied body/binding faults qualify that
claim. Final-name strict all-target Clippy0/native8/fmt0, full1442B test raw/
765c3f8a, independent357-input reader and eight copied faults qualify again.
Real compiler valid0/broken101 also passes with forced strict flags, no failed
index and preserved compiler data. Source/library/schema inputs remain exact.

The complete generation numbers above belong to the pre-rename run. Their raw,
producers and sources remain immutable. Final-name custody is the separate
final_names/ subtree. Actual project driver55649/alias79950 is still pending.
DEV-TOOLING.2.2.1 commits the verified implementation first, per the director's
continuity rule; .2.2.2 owns consumption, complete artifact verification and its
follow-up commit before another implementation slice. No final exit is inferred.

## TOOLING-0004 final-name artifact closure

After implementation43ee1537, final-name driver55649 and supported cargo xtask api
consume0 after1547.660s. Nine titled entry pages and nine relative links match
independent metadata/tracked library roots. Full1406B raw SHA256
`8c5ea1d2375b4d68f6a62d24bd8afbb101540e2d473ebbb37b242840a34e31ff`;
index1400B/a622ee15 matches the pre-rename index exactly. All357 recorded direct
inputs/schema47/frozen15 remain exact; no transitive input claim is added.
Stale probe absent/compiler sentinel and owner marker exact/lock removed/core
optional fixture absent. Final reader0 binds actual exits/raw/pages/producers,
refuses four copied artifact faults and reconsumes all generated identities.
Independent walk/rg manifests agree on1890 regular files/no current checkout-root
bytes; the same detector/gate refuses an injected copied root. Focused native8,
real compiler valid0/broken101 and repeated invocations remain separate scopes.

A bounded one-second/10ms read-only native sample of a current Rustdoc descendant
times out after20s while processing symbols; no report is produced. Its sampler
is killed/reaped; required generation stays untouched and later completes0.
The observed target has unchanged13.24s CPU between elapsed21:51 and22:11, with
parent identity exact. This supplies no whole-delay cause. Existing PEER P2
build-cost ownership remains. Raw/receipts are retained with final-name custody.

DEV-TOOLING.2.2.2 closes its parent .2.2 after full consumption; no Rust/schema
change here. Book clarifies rendering examples versus executing doctests. Native
closure and final documentation gates precede commit. Combined navigation and
standalone book queue repair follow in .2.3, CI/artifact in .3, PROGRAM routing
in .4, then the PEER P1 work. All14 macro values/G6G7G8 stay unchanged; no push.

## Standalone book queue — owned by DEV-TOOLING.2.3

A bounded concurrent probe observes cargo xtask book waiting for the shared
build-directory lock for10 seconds during QA38687. The probe's separate process
group is terminated/reaped-15 and absent; required QA is untouched. Direct
local-environment mdbook rendering succeeds0 during the same Cargo gate.
This is a measured queue delay, not a completed book failure or another native
project test. Raw probe outputs and receipt are in
target/dev_tooling/rustdoc_repair/.

The first delegation introduced this coupling. DEV-TOOLING.2.3 will restore
direct rendering for standalone make book so the narrative remains available
during Rust builds. Cargo xtask book stays available, and the combined reference/
book workflow remains an xtask command. Verify concurrent standalone rendering
and command/output parity before closing that leaf; the fix is owned and
scheduled before foundation closure.

## TOOLING-0005 standalone book repair

Make book now invokes mdbook build docs/book directly through project_env.
Optional cargo xtask book remains supported. This keeps narrative rendering
out of Cargo's build-directory lock while preserving the local environment,
renderer diagnostics and failure result; no Rust/API/schema behavior changes.

Native controlled driver50189 qualifies the before/after on the same active
Cargo holder: the old actual make route waits10s with Cargo's public lock
message. Only its diagnostic group is terminated/reaped-15 and proved absent.
After one recipe change, actual make book0 completes while the holder remains
active. A direct renderer0 produces identical80-file output. The full snapshot
is retained before book prose changes, and an independent os.walk enumeration
agrees with the manifest/all identities. Renderer37 preserves stdout/stderr and
Error37; Make returns2 and the existing artifact remains exact.

The owned synthetic holder uses Cargo's public manifest/build-script interface,
not a private lock file. Runtime cwd locates its data, and its wait is bounded.
After release it deliberately exits42, so Cargo101 is the expected control
outcome; its group is absent. Fixtures never create another Git repository.
Independent reader0 joins all raw/exits/producer identities and refuses four
copied workflow faults. Full Makefile inverse proof and unrelated-change copied
fault qualify the single-line scope. All357 recorded Rust/schema inputs exact,
including47 schemas/frozen15. These controls are not project Rust tests and do
not establish a general rendering-time speedup. Custody:
target/dev_tooling/book_standalone/. Combined navigation remains .2.3.2.

## DOC-0296 live-ledger maintenance

Before the next implementation, DEV-TOOLING.5.1 performs the forty-first
LIVE_STATUS rotation:12 older records retired/13 kept, frozen33296B/headroom21704
against derived21220. Source is exact Git107ee896/52706B; independent show and
cat-file agree. Retained31794B prefix plus20912B named Git suffix (including old
notice) reconstruct every source byte. Complete14-row status section stays
byte-exact; four copied corruption/object faults refuse. Full identities,
producers and raw receipts are retained under target/dev_tooling/live_status_rotation/.
Own maintenance entry follows the frozen proof, then final composition/runway
are rechecked. Existing rotation/containment contracts remain authoritative;
this is per-run maintenance, with no code or qualification change. The book
clarifies that ordering. Question-retrieval repair remains .5.2, then combined
reference/navigation and CI before PEER P1 resumption.

## TOOLING-0008 standalone API landing

Annex A links api/index.html. The static page describes the existing cargo xtask
api command and target/api-reference-build/doc/index.html, with links back to
the book and the API documentation section. A source-owned31B publication marker
is copied beside it for the upcoming guarded combined publisher. No combined
command is advertised before implementation.

Actual make book rc=0 copies the1205B HTML and marker byte-for-byte. Independent
verification checks regular same-volume files, source/output identity, both
relative target pages, the API heading anchor and the Annex route. Three copied
command/link/anchor faults refuse independently; source identity is checked
outside those gates so it cannot short-circuit their negative controls. The
initial weaker reader and its output are retained with full final identities in
target/dev_tooling/api_landing/. No Rust/schema/interface change. Combined
publication remains DEV-TOOLING.2.3.2.2; all14 qualification values are unchanged.

## TOOLING-0009 combined builder

`make docs` runs the environment-wrapped `cargo xtask docs`. The API generation
callback retains its exclusive writer lock through book rendering and copying.
Existing file/device/Git guards preflight the whole book output; only a matching
publication owner permits clearing its old API subtree. The renderer restores
the source-owned instruction landing. All fresh API assets copy exclusively,
then a derived API index with a relative book backlink replaces the landing last.
The API cache's raw index remains unchanged. Compiler cache contents outside
`doc` survive; direct `make book` remains outside Cargo's queue.

Book-output writers run sequentially; independent make book during publication
is outside the qualified workflow. There is no deployment or atomic live-site
replacement claim. API generation failure leaves the previous book; other
failures return no newly qualified artifact. Source-owned fallback instructions
now describe the combined command and the separate API-only command.

Corrected strict xtask Clippy, native11 (2/7/2, no fail/ignore/filter) and format
pass on359 direct inputs. The first run's three fixture failures were caused by
missing fake-renderer PATH selection; a launcher diagnostic proves it and the
original raw/source/receipts remain. Corrected controls explicitly select the
fixture bin. The independent reader derives names from Rust source and refuses
eight copied faults. Real Cargo/rustdoc/mdBook0.5.4 qualifies a two-library
combined artifact/all63 API files. A deliberately broken doc link returns101
and preserves the published book byte-for-byte; five independent copied faults
refuse. This compiler/renderer population is separate from native11.
Custody: target/dev_tooling/combined_docs/.

Commit the qualified implementation before the full-project artifact wait.
Actual nine-library combined output remains pending DEV-TOOLING.2.3.2.2.2;
CI/artifact integration follows in .3. All14 macro qualification values remain
unchanged; there is no product or schema change.

## TOOLING-0010 actual publication baseline (2026-10-24)

Actual make docs and native driver8423 return0 after2002.371s. All nine library
entry pages exist; the independent source1890/published1891/book1971 file graph
matches exactly, including hidden .lock. Stale probes disappear, compiler cache
sentinel survives, owners match and the API writer lock is removed. This is
compiler/copy evidence; full artifact navigation is NOT qualified.

The rendered checker refuses. Its original363 candidates omit Rust-like URL
schemes and include a root-normalization error. The corrected historical reader
separates72 escaping book references (36 source occurrences repeated in print),
288 inherited dispatcher URLs,1152 malformed Rust-scheme links, and two missing
implementation-script targets still awaiting diagnosis. These1514 occurrences
are not1514 distinct defects. The original source gate returns0 because each
repository citation exists in the checkout even though it is outside the book.
The generated404 site-root URL is tracked separately from relative targets.

DOM counts and independent raw href/source counts agree. Four copied missing,
duplicate, wrong-family and exit faults refuse. A scheme control distinguishes
an HTTPS URL from super::Subscriber. Whole failing artifact, raw logs/receipts,
reader revisions and manifests remain under
`target/dev_tooling/combined_docs/project_run/navigation_baseline/`.
All408 source/book inputs match exact Gitc9698dd3; the final reader checks those
Git objects and reconstructs raw API bytes from the retained publication/index,
so later source/cache changes cannot reinterpret this baseline. No Rust/schema
change. Prior native11 and real compiler/renderer controls remain separate.

Book citations/source-gate repair is owned by DEV-TOOLING.2.3.2.2.2.2; inherited
Rustdoc links and missing script diagnosis by .2.3.2.2.2.3; final complete artifact
signoff by .2.3.2.2.2.4. CI integration waits. Public tracing documentation
confirms the borrowed subscriber/default-dispatcher context:
[dispatcher documentation](https://docs.rs/tracing/latest/tracing/dispatcher/)
and [WithSubscriber source documentation](https://docs.rs/tracing/latest/src/tracing/instrument.rs.html).
No dependency source, pin or public Rust API has changed.

The read-only runtime sample collected but symbol processing stalled; only the
identified sampler was terminated143 and native absence/no children/same Rustdoc
parent verified. No usable sample or whole-delay cause is claimed. Disk/memory
snapshots are retained without process attribution; the existing P2 host/build
cost owner remains PEER-COLLAB.4.3.2.2.2.3.16. Cleanup record remains within24h
at the director's reminder, next due2026-10-24T06:03:45+02:00; no deletion or
record refresh is claimed. All14 qualification values remain unchanged.

## TOOLING-0011 book citations stay inside the publication (2026-10-24)

The source gate resolves each Markdown target and requires containment beneath
`docs/book/src` before checking existence. This rejects an existing repository
record, a parent file outside the configured source and a symlink to an outside
file. A parent path that normalizes inside the source remains valid. Existing
CLI and extraction behavior stay supported; external URLs are not fetched.

Seven public Bash controls use a virtual worktree with this same project's Git
directory read-only. No new Git repository or index is created; every case guards
the real index. Identical5115B/5f90790c tests change original three intended
failures/four passes (exit1) to repaired seven passes (exit0). The copied actual
book with35 existing record targets returns0 on the original script and1 with36
escape diagnostics on the repaired script. Legacy eight extraction self-checks
and Bash syntax pass separately.

Only36 archived escaping Markdown citations in adapter-boundary/about become
labels plus repository-relative inline paths. Inverse reconstruction recovers
every original byte and all35 canonical target hashes remain unchanged. The
actual renderer removes72 escaping href occurrences (including print) to0.
An independent reader checks2593 narrative relative page/asset occurrences with
no missing targets, binds named test outcomes/raw/exits/source identities and
refuses six copied result/HTML faults. All359 original direct Rust/build/schema/
Make pins and the full historical1971-file failing artifact remain exact.

Book source links, rendered anchors697/zero missing, spelling42 and source gate
pass. The current standalone82-file rendering is retained as a complete manifest
plus50 changed/new files against the immutable baseline. Evidence and producers:
`target/dev_tooling/book_link_boundary/`. Python7, legacy8 and copied controls
are separate populations; no new native Rust run or product/schema/API change.
Inherited Rustdoc links and two missing implementation scripts remain owned by
DEV-TOOLING.2.3.2.2.2.3. Full artifact qualification and CI still wait. All14
qualification values remain unchanged; cleanup timing/retention is unchanged.

## DOC-0297 changelog runway before API repair (2026-10-24)

The eighty-first public rotation retires16 older records/keeps41 from57 in the
91425B exact Gitdbb94b2d predecessor (blob00cb526814aac9a3ff2ad2839c69e77dd3e1ffc6).
Independent show/cat-file equality and70385B retained prefix+21040B named Git
suffix reconstruct every byte, including the previous notice. Five copied
source/prefix/seal-hash/seal-commit/count faults refuse. An independent historical
blob reader selects60 positive non-rotation deltas and reproduces the defined
upper p902286B/median1385B and22860B derived target. No cap or policy changes.

The plan estimates71891B using the previous footer. Apply's regenerated footer
is5B shorter, independently explaining actual frozen71886B/headroom24114. The
new maintenance entry follows that frozen proof and is checked separately;
final composition/runway and normal book/native/commit checks precede closure.
Source/raw/producer/history/reader/entry banks remain at
`target/dev_tooling/changelog_rotation_2026-10-24/`. The read-only donor guide
still matches21327B/SHA2568f77fa39c9bcb9cfc43166259a627a6ced64682030088400b727dccc5d674a53;
this is an application of the existing contract, not broader adoption work.
All14 macro values and G6G7G8 remain unchanged. No code, generated-artifact
cleanup, dependency or product change. Inherited Rustdoc repair follows this
commit; complete artifact/CI and PROGRAM then precede PEER P1 resumption.

## TOOLING-0012 native Rustdoc fallbacks and publication checks (2026-10-24)

The raw reference's1442 broken occurrences have two proven causes. Rustdoc
imports tracing blanket-implementation summaries without resolving all their
links. Its [public manual](https://doc.rust-lang.org/rustdoc/write-documentation/linking-to-items-by-name.html)
states that failures imported from another crate produce no warning; strict
warnings alone therefore cannot qualify navigation. The native compiler refuses
`--extern-html-root-url` without unstable options. No unstable override or pin
change is authorized or needed. Actual borrowed headers have plain trait names,
without a namespace/source URL; guessing an external destination is avoided.

The project-owned standard-library Python helper recognizes only the pinned
registry tracing0.1.44 Instrument/WithSubscriber method/href/label shapes in
borrowed implementation summaries without source links. It unwraps those broken
anchors to their unchanged labels. Unknown versions, ambiguous lock records,
changed contexts and other invalid targets refuse. This compatibility fallback
preserves signatures and visibility. Complete upstream documentation stays an
explicit external reference rather than a fabricated destination.

The native std-only trait probe separates empty/private implementation lists
from populated/public lists: Rustdoc emits an absent async trait.impl JS loader
for the former and real data for the latter. Actual AttemptStream implementors
are private, while ListenUpstream's implementation is test-only. Only an absent
async loader immediately after an exact empty list is omitted; existing scripts
and implementation data remain exact. No JavaScript ABI is fabricated.

Before any compatibility write, all proposed HTML is validated for local
href/src file targets and known URL schemes. Edits use offsets, preserving every
unselected byte. Parent-held PID lock/cache owner and regular same-volume trees,
ancestors, Git boundaries and special-file guards apply. Exclusive same-parent
temporary writes/fsync/rename follow full validation. The Rust API command calls
preparation before its index; the combined publisher checks the rendered book
read-only after copying and before replacing the instruction landing. Index
publication is still last, with the existing writer lock held throughout.

The first controls found an HTMLParser field-name collision. Its source/raw and
failed fixtures remain retained; the fix renames the method and makes tracebacks
fail expected-refusal controls. Real mdBook then exposed its root404 base href=/;
the gate permits exactly that single hosting fallback on root404 and rejects
other base elements. A second tiny run correctly rejected its incomplete Annex
fixture. Completing that fixture changes no production code. A positive root
parent-directory control also exposed an accidental leading slash; appending the
index component before joining repairs ordinary and encoded trailing slashes.
The identical final positive control refuses the prior helper. Superseded native
checks are recorded separately and cannot qualify the final frozen candidate.

Final helper copied-native proof independently reconstructs every changed byte:
1889 existing files excluding the deliberately unpublished root index,290 HTML
files changed,1440 anchor wrappers removed (288 current,288 Span,576 Subscriber,
288 default) and two absent loader elements omitted. Every other byte matches
raw native output. A flat parser checks27256 remaining local references with
zero missing/invalid targets; original1442 occurrences and five deliberately
corrupted copies distinguish the fix from a false-pass checker. This is copied
native output qualification, not a fresh full-project build or fragment/browser
qualification. Root404 hosting and remote availability remain explicit limits.

Custody: `target/dev_tooling/rustdoc_links/`, including initial sources/logs,
exact stop census, probe output, all tiny attempts, copied actual output and
independent reader. Final focused checks and commit closure are recorded in the
owning leaf. Fresh all-nine-library make docs confirmation remains
DEV-TOOLING.2.3.2.2.2.4, before CI and gradual migration follow-up. No product,
schema, public Rust API, dependency source/pin or macro qualification change.

Final strict all-target Clippy, native11 groups2/7/2 and formatting consume0 on
361 frozen direct inputs. The independent source-name/raw/exit/input reader
refuses eight copied faults. Final Python7 pass. Tiny-4 real compiler/mdBook
qualifies a70-file API tree. Valid, broken-book and broken-Rustdoc commands
return0,1 and101 respectively. The mixed1971-file composition passes read-only
checks with fallback and final index separately.
Book renderer697/zero missing anchors, spelling42 and source gates pass. All
superseded results are consumed and separate; final full-project confirmation
still follows the implementation commit. The existing P2 delay owner remains;
no process snapshot establishes a whole-delay cause.

## Fresh complete-project qualification — TOOLING0013

The actual public make docs command and its driver consume0 after2184.309s
on committed2fd68ad0. All361 recorded direct code/schema/build inputs plus49
publication inputs match Git before/after, without claiming a transitive census.
All nine libraries agree with the independent tracked src/lib.rs inventory.
Complete source1890/publication1891/book1971 file graphs, owners/cache/sentinel/
stale/lock checks pass. Independent navigation checks29859 local href/src file
references with zero invalid/missing targets and ten deliberate copied faults.

The first cross-run byte oracle correctly refuses. Native reversed crate-order
controls reproduce help/settings selected-crate metadata. A private-type
signature control reproduces absent versus empty detailed signature encodings;
no public visibility or dependency pin changes. The actual shared search chunks
contain a15-ID path permutation and three exact zero-detail signature forms,
not discarded search data. The complete12503-ID decoded columns, every reference,
function/type/inverted membership and31 recorded ordered query tables match
under that explicit bijection/equivalence. Seven semantic/four shared-resource
faults refuse; every asset is bound to its per-run decoded manifest. All other
common native files are byte-exact. An initial observer's incorrect assumption
of zero inverted memberships refuses and is corrected; each of the three rows
has one membership, preserved. Failed observers/full native output stay retained.

The official tagged rustdoc1.98.0 search-test helper is read-only input, pinned
to SHA256427b891c0fdc2b90617a35ce4fe5abc95af8ced9c721b47dc5c251be81f92231.
Its adapter only omits CLI execution and exposes the existing loader/decoded
object. The unmodified CLI separately passes ten expected cases on both corpora
and refuses a wrong expectation. Node26.8.1 is a diagnostic runtime; normal
builds acquire no Node/browser dependency. Tracked source instruments and replay
preconditions live in docs/tasks/artifacts/dev-tooling/. This proves the stated
search-engine controls, not full DOM/browser behavior or cross-run bitwise
reproducibility. Keep a build's complete assets together.

Only after frozen qualification, the book note is updated/rendered separately
and composed under exclusive writer lock with the unchanged1891 API files.
The final1971 files reconstruct exactly from the original plus49 changed files;
independent note verification refuses five faults and checks the same29859 local
references,361 direct inputs and final49 publication inputs. Only Annex changes,
with bounded inverse proof. Complete original/delta/manifests/raw/input banks
remain at target/dev_tooling/docs_confirmation/. Book697 headings/zero missing
anchors, spelling42/source links pass. CI integration remains .3; macro/product,
remote URL/all-fragment, stable SDK, deployment and host-delay cause claims stay
unchanged. No generated evidence is deleted or tracked in Git.

## CI artifact and gradual migration — TOOLING0014

The existing rust workflow's book job now runs cargo xtask docs after the same
ci_env --rust bootstrap and pinned local mdBook0.5.4 installation. It puts local
CARGO_HOME/bin on PATH for the task's renderer lookup. The timeout increases
from45 to90 minutes for the expanded cold build; this is no observed Linux
runtime claim. Other jobs and action versions stay exact. Successful completion
uploads only docs/book/book/ as reasonbraid-documentation, with hidden generated
files included and missing output an error. The whole extracted artifact opens
at index.html and preserves the relative api/index.html route. No deployment.
The [official v4 upload contract](https://github.com/actions/upload-artifact/blob/v4/README.md)
specifies directory paths, hidden-file opt-in and missing-file error behavior.

The tracked local qualifier parses the actual YAML, checks Bash syntax and runs
its extracted inner body using instrumented Cargo/renderer tools. Positive0,
installer37, version1 and task101 prove order, renderer PATH and failure
propagation. This does not execute Linux CI, install a compiler or contact the
artifact service. Existing native ci_env8/reference-helper7 controls pass;
actual book/pages/renderer697/zero missing anchors/spelling42/source links pass.
Initial derived-index check1 is resolved by normal regeneration. Make help's
missing --all-features is corrected with byte-exact remainder/actual dry-run
parity; docs/ci.md's stale13-doctrine label now points to the registry instead.
Custody: target/dev_tooling/documentation_ci/, source qualifier under the tracked
artifact-instrument directory. Remote result remains pending next push; full
local CI precedes that push and the new remote job must be consumed.

DEV-TOOLING.7.1 owns opt-in cargo xtask check delegation of existing make check,
activated after PEER P1 prune/adjudication (.20.6.4.4/.5) close, subject to any
new P1 integrity chain. DEV-TOOLING.7.2 then owns moving orchestration into one
Rust owner with Make compatibility, without recursion or duplicated steps.
Each re-reads current contracts and proves ordered commands/flags, local stores,
streams, failure/signal status and browser/database ownership/deadline parity.
They are scheduled work, not implemented commands. Fast standalone book and
pre-Cargo environment setup remain direct; no wholesale Python rewrite or
speedup claim. Macro/product qualification values remain unchanged.
