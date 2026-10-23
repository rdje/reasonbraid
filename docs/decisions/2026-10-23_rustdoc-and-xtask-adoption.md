answers: How are Cargo xtasks invoked without leaving the repository volume? What is the rustdoc and gradual xtask adoption plan?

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

The next slice measures actual library inventory and rustdoc diagnostics before
choosing warning fixes. Cargo's generated documentation accumulates between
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
