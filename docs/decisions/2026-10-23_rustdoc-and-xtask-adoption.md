answers: How are Cargo xtasks invoked without leaving the repository volume? What is the rustdoc and gradual xtask adoption plan? Which library APIs and executable examples are verified, and what remains to generate?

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

`crates/reasonbraid-xtask` is a dependency-free workspace package with the
development-only binary `xtask`. The release ledger classifies it as a tool;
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
Fresh output/index, combined navigation/book queue repair and CI are still the
next owned slices; this commit qualifies documentation and examples only.
Custody:
target/dev_tooling/rustdoc_repair/. The original baseline does not qualify this
candidate; its own completed checks will supply the final result.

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
