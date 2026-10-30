---
answers:
  - How much verification should follow each feature?
  - Must every Rust feature run strict clippy and the full library suite?
  - Why was the October25 checkpoint stopped?
  - When will full verification resume?
---
# Focused feature checks and later batch verification

Owner: PEER-COLLAB.4.3.2.2.2.3.38.3.1; REASONBRAID-DOC-0313.
Authority: director instructions of 2026-10-25, explicitly approved repeatedly:
"The doctrines shall help not hinder"; "Following a feature addition, just do a
small check and postpone full verification for way later"; the goal is 100%
feature completeness and faster implementation.

Implement coherent roadmap features, run one small relevant check and commit.
Strict lint, whole-library/adjacent integration suites, broad replay audits and
full CI are a separately scheduled later batch. Repeat checks when relevant
inputs change, a failure appears or a concrete concern remains. Keep normal
hooks, task ownership, relevant book updates and recoverable commits. Use short
live summaries pointing here; avoid duplicated audit prose and new forensic
instruments for routine changes. Maintenance serves delivery or a due obligation.

The Rust commit gate now accepts focused test/check/clippy evidence instead of
requiring strict clippy on every Rust commit. Broad strict lint remains in the
full checkpoint. The initial two default-policy controls exercised a focused
test and refusal of build-only evidence; the follow-through below broadens the
small-check choices. No safety gate is silently bypassed.
Full local CI still precedes a push; the push/verification batch follows feature
work rather than interrupting it merely because the approximate cadence is due.
Remote CI is consumed after the eventual push.

The actual clean8e201395 native checkpoint ran its first workspace build for
4714.8s before the director-requested deferral. The verified owned process group
received SIGINT; actual01-build receipt-2, driver exit1, no later gate started.
Native090c0b confirms the group is absent. This is an interruption, not a product
test failure or a full pass. All logs and completed build cache remain under
target/full_checkpoint_2026-10-25 and the named target/checkpoint run.

The existing release rehearsal reuses a fixed worktree and previous-prefix
binary outputs; current earlier evidence exists at that prefix. Local-spy
experiments reproduce overwrite/removal/collision risks, and an isolated
per-run proposal passes its exploratory controls. Production is unchanged and
the native rehearsal was not invoked. PEER-COLLAB.4.3.2.2.2.3.38.5 owns the
bounded preservation repair before that later batch rehearsal. Exploratory raw
records remain in the current evidence directory; they are not production
qualification. The book's stale live inventory constants are replaced with
public discovery commands, avoiding another maintained numeric copy.

Follow-through2026-10-30: REASONBRAID-REPAIR-1062 under .38.5 implements that
preservation repair with exclusive local run namespaces and compatible sibling
receipts. Original six spies reproduce five failures; final twelve focused
controls pass. Failed setup retains only its own new worktree, completed runs
remove only theirs, and cleanup refusal remains nonzero. Native rehearsal is
still deferred to .38.3 and remote qualification to .38.4. This repair does not
activate a broad checkpoint between feature slices.

Direction remains durable, agent-agnostic collaboration. Existing local node
and caller-coordination proofs keep their limits; the product-level standard
is repeatable real-agent cooperation on a concrete task. Feature delivery now
resumes at profile20.7.2 with scoped checks; the separate broad baseline20.7.1
is deferred to that later verification batch. Internet/security and stable-release
qualification remain open; the fourteen macro status rows do not change.

The focused acceptance-control run also exposed a fixture assumption: macOS Git
had already created xcrun_db in scratch before the checker ran. The fixture now
requires no new scratch entries relative to its pre-invocation baseline, while
the checker logic stays unchanged. The affected module passes15 controls after
that correction, including both new default-policy cases.

Follow-through during the first feature: cold crate compilation also proved too
costly as a per-feature gate. Fast Rust syntax/format checks may therefore gate
local implementation-only commits, with type and runtime checks explicitly
pending in the later batch. A running compiler can continue as background cache
work while implementation proceeds; it is not claimed to qualify later edits.
The rule accepts focused test/check/build/format evidence and rejects diff-only
hygiene as the sole Rust check. Normal commit hooks remain enabled.
The book's current behaviour descriptions are updated per feature; unchanged
public Rustdoc/source views are labelled as the last generated snapshot until
the later documentation refresh. No release or behaviour qualification is implied.
